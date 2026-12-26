//! What lies over a page: small things in holes of its web view, a dialog over its picture.

use std::cell::RefCell;
use std::rc::Rc;

use fdash_web_view::Place;
use futures::channel::oneshot;
use gpui::{
    AppContext as _, Bounds, Context, Div, IntoElement, ObjectFit, ParentElement as _, Pixels,
    Styled as _, StyledImage as _, canvas, div, img,
};

use super::WebLayer;
use crate::pictures;
use crate::views::Root;

pub(super) fn place_of(bounds: Bounds<Pixels>, scale: f32) -> Place {
    let [left, top, right, bottom] =
        [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()].map(|edge| edge.as_f32());
    Place::between(left, top, right, bottom, scale)
}

/// The place of a page in a panel. The web view follows it with every drawing.
pub fn stage(root: &Root, page: u64, cx: &Context<Root>) -> impl IntoElement + use<> {
    let layer = root.web.downgrade();
    let browser = root.web.read(cx).browsers.get(&page);
    let picture = browser.and_then(|browser| browser.picture.clone());
    let place = canvas(
        move |bounds, window, cx| {
            let scale = window.scale_factor();
            // Gone together with the window.
            let _ = layer.update(cx, |layer, _| layer.placed(page, bounds, scale));
        },
        |_, (), _, _| (),
    );
    div()
        .size_full()
        .child(place.absolute().size_full())
        .children(picture.map(|picture| img(picture).size_full().object_fit(ObjectFit::Fill)))
}

/// A part whose children lie over the pages, which leave these places free.
pub fn covering(root: &Root, cx: &Context<Root>) -> Div {
    let over = Rc::clone(&root.web.read(cx).over);
    div().on_children_prepainted(move |children, window, _| {
        let scale = window.scale_factor();
        let places = children.into_iter().map(|bounds| place_of(bounds, scale));
        over.borrow_mut().extend(places);
    })
}

impl WebLayer {
    /// A drawing begins. Once it is done, the pages get the holes for what it put over them.
    pub fn drawing(&self, cx: &mut Context<Self>) {
        self.over.borrow_mut().clear();
        let layer = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = layer.update(cx, |layer, _| layer.cut());
        });
    }

    fn cut(&mut self) {
        let over = RefCell::borrow(&self.over);
        for browser in self
            .browsers
            .values_mut()
            .filter(|browser| browser.is_shown)
        {
            let own = browser.stage.place;
            let holes = over.iter().map(|place| place.within(own));
            let holes: Vec<_> = holes.filter(|hole| is_inside(*hole, own)).collect();
            if holes != browser.holes {
                browser.view.cut(&holes);
                browser.holes = holes;
            }
        }
    }

    /// Below a dialog a page is a picture: the backdrop darkens it, and it gets no clicks.
    pub(super) fn cover(&mut self, cx: &mut Context<Self>) {
        for (page, browser) in &mut self.browsers {
            browser.picturing = None;
            if !self.is_below_dialog {
                if let Some(picture) = browser.picture.take() {
                    cx.drop_image(picture, None);
                }
                continue;
            }
            if !browser.is_shown {
                continue;
            }
            let page = *page;
            let (told, taken) = oneshot::channel();
            let asked = browser.view.picture(move |picture| {
                // Nobody waits once the dialog is gone.
                let _ = told.send(picture);
            });
            if asked.is_err() {
                continue;
            }
            let svg = cx.svg_renderer();
            browser.picturing = Some(cx.spawn(async move |layer, cx| {
                let Ok(Ok(bytes)) = taken.await else {
                    return;
                };
                let picture = cx.background_spawn(async move { pictures::decode(&bytes, svg) });
                let Some(picture) = picture.await else {
                    return;
                };
                let _ = layer.update(cx, |layer, cx| {
                    if let Some(browser) = layer.browsers.get_mut(&page) {
                        browser.picture = Some(picture);
                        browser.show(false);
                        cx.notify();
                    }
                });
            }));
        }
    }
}

/// Whether a place from the corner of `outer` reaches into it.
fn is_inside(place: Place, outer: Place) -> bool {
    place.x < outer.width
        && place.y < outer.height
        && place.x + place.width > 0
        && place.y + place.height > 0
}
