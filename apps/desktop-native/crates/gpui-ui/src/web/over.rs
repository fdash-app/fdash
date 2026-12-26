//! What lies over a page. Above the drawing of the app it has holes for that, and is a picture below a dialog. Below the
//! drawing on Windows it has holes too, for the mouse of a message or the jobs beside it, but none is seen; a menu and a
//! dialog take the whole mouse.

use std::cell::RefCell;
use std::rc::Rc;

use fdash_web_view::Place;
use futures::channel::oneshot;
use gpui::{
    AppContext as _, Bounds, Context, Div, IntoElement, ObjectFit, ParentElement as _, Pixels,
    Styled as _, StyledImage as _, Window, canvas, div, img,
};

use super::WebLayer;
#[cfg(target_os = "linux")]
use super::input::hand;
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
    let stage = div().size_full().child(place.absolute().size_full());
    #[cfg(target_os = "linux")]
    let stage = stage.child(hand(&root.web, page, root.focus_handle()));
    stage.children(picture.map(|picture| img(picture).size_full().object_fit(ObjectFit::Fill)))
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
    /// A drawing begins. Once it is done, the pages get the holes for what it put over them, and once it is on the
    /// screen those it no longer shows may go.
    pub fn drawing(&self, window: &Window, cx: &mut Context<Self>) {
        self.over.borrow_mut().clear();
        self.free.borrow_mut().clear();
        self.leave_later(window, cx);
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
            let is_whole = browser.is_below && self.is_covered;
            let holes = over.iter().filter(|_| !is_whole);
            let holes = holes
                .map(|place| place.within(own))
                .filter(|hole| is_inside(*hole, own));
            let holes: Vec<_> = if browser.is_below {
                holes
                    .flat_map(|hole| without_corners(hole, browser.stage.scale))
                    .collect()
            } else {
                holes.collect()
            };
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
            if !browser.is_shown || browser.is_below {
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

/// A hole takes the page away, also where a round corner lets it be seen, so the corners stay out of it.
fn without_corners(hole: Place, scale: f64) -> [Place; 2] {
    #[expect(clippy::cast_possible_truncation, reason = "a few pixels")]
    let corner = (CORNER * scale).ceil() as i32;
    let flat = Place {
        y: hole.y + corner,
        height: (hole.height - 2 * corner).max(0),
        ..hole
    };
    let narrow = Place {
        x: hole.x + corner,
        width: (hole.width - 2 * corner).max(0),
        ..hole
    };
    [flat, narrow]
}

/// The largest corner of the theme (`radius-lg`).
const CORNER: f64 = 7.0;

/// Whether a place from the corner of `outer` reaches into it.
fn is_inside(place: Place, outer: Place) -> bool {
    place.x < outer.width
        && place.y < outer.height
        && place.x + place.width > 0
        && place.y + place.height > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Themes;

    #[test]
    fn a_hole_leaves_out_the_corners() {
        let radius = Themes::shared().unwrap().light.sizes.radius_lg;
        assert!(radius.as_f32() <= 7.0 && CORNER >= 7.0);
        let place = |x, y, width, height| Place {
            x,
            y,
            width,
            height,
        };
        let holes = without_corners(place(10, 20, 100, 50), 1.5);
        assert_eq!(holes, [place(10, 31, 100, 28), place(21, 20, 78, 50)]);
        let tiny = without_corners(place(0, 0, 10, 10), 1.0);
        assert!(tiny.iter().all(|hole| hole.width * hole.height == 0));
    }
}
