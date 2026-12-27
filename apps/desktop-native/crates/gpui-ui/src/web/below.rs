//! Pages below what the app draws: the window lets them be seen, the drawing leaves their places free, and they go only
//! when the drawing without them is on the screen, or the desktop would be seen for a moment.

use std::rc::Rc;

use fdash_web_view::Place;
use gpui::{
    Bounds, Context, Hsla, IntoElement, Styled as _, Window, WindowBackgroundAppearance, canvas,
    fill, point, px, size,
};

use super::WebLayer;
use crate::views::Root;

/// The background of the window, but for the places of the pages that lie below it.
pub fn ground(root: &Root, color: Hsla, cx: &Context<Root>) -> impl IntoElement + use<> {
    let free = Rc::clone(&root.web.read(cx).free);
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let scale = window.scale_factor();
            let whole = super::over::place_of(bounds, scale);
            for part in around(whole, &free.borrow()) {
                #[expect(clippy::cast_precision_loss, reason = "pixels of a screen")]
                let [x, y, width, height] =
                    [part.x, part.y, part.width, part.height].map(|n| px(n as f32 / scale));
                let part = Bounds::new(point(x, y), size(width, height));
                window.paint_quad(fill(part, color));
            }
        },
    )
    .absolute()
    .size_full()
}

/// What is left of a place without `holes`, as places that do not overlap.
fn around(whole: Place, holes: &[Place]) -> Vec<Place> {
    let mut parts = vec![whole];
    for hole in holes {
        parts = parts.iter().flat_map(|part| beside(*part, *hole)).collect();
    }
    parts
}

fn beside(part: Place, hole: Place) -> impl Iterator<Item = Place> {
    let (right, bottom) = (part.x + part.width, part.y + part.height);
    let left = hole.x.clamp(part.x, right);
    let top = hole.y.clamp(part.y, bottom);
    let hole_right = (hole.x + hole.width).clamp(left, right);
    let hole_bottom = (hole.y + hole.height).clamp(top, bottom);
    let between = |x, y, right: i32, bottom: i32| Place {
        x,
        y,
        width: right - x,
        height: bottom - y,
    };
    let parts = [
        between(part.x, part.y, right, top),
        between(part.x, top, left, hole_bottom),
        between(hole_right, top, right, hole_bottom),
        between(part.x, hole_bottom, right, bottom),
    ];
    parts
        .into_iter()
        .filter(|part| part.width > 0 && part.height > 0)
}

impl WebLayer {
    /// The window is transparent only while a page is seen below it: text in a transparent window is smoothed in grey.
    pub(super) fn free_window(&mut self, window: &Window) {
        let mut browsers = self.browsers.values();
        let is_free = browsers.any(|browser| browser.is_below && browser.is_wanted());
        if self.is_window_free != is_free {
            self.is_window_free = is_free;
            window.set_background_appearance(if is_free {
                WindowBackgroundAppearance::Transparent
            } else {
                WindowBackgroundAppearance::Opaque
            });
        }
    }

    /// Called while a drawing is made; the next frame begins when it is on the screen.
    pub(super) fn leave_later(&self, window: &Window, cx: &Context<Self>) {
        let mut browsers = self.browsers.values();
        let is_leaving = browsers.any(|browser| browser.is_shown && !browser.is_wanted());
        if is_leaving || !self.leaving.is_empty() {
            let layer = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                let _ = layer.update(cx, |layer, _| {
                    layer.leaving.clear();
                    for browser in layer.browsers.values_mut() {
                        if browser.is_shown && !browser.is_wanted() {
                            browser.show(false);
                        }
                    }
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(x: i32, y: i32, width: i32, height: i32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn the_ground_is_everywhere_but_below_the_pages() {
        let whole = place(0, 0, 40, 30);
        let pages = [place(2, 5, 17, 20), place(20, 5, 20, 20)];
        let parts = around(whole, &pages);
        let is_in = |place: &Place, x, y| {
            (place.x..place.x + place.width).contains(&x)
                && (place.y..place.y + place.height).contains(&y)
        };
        for x in 0..40 {
            for y in 0..30 {
                let is_page = pages.iter().any(|page| is_in(page, x, y));
                let count = parts.iter().filter(|part| is_in(part, x, y)).count();
                assert_eq!(count, usize::from(!is_page), "at {x}, {y}");
            }
        }
    }

    #[test]
    fn a_page_outside_of_the_window_takes_nothing_from_the_ground() {
        let whole = place(0, 0, 40, 30);
        for page in [
            place(50, 0, 10, 10),
            place(-20, -20, 10, 10),
            place(0, 0, 0, 0),
        ] {
            let area: i32 = around(whole, &[page])
                .iter()
                .map(|part| part.width * part.height)
                .sum();
            assert_eq!(area, 1200, "{page:?}");
        }
        assert!(around(whole, &[place(-5, -5, 100, 100)]).is_empty());
    }
}
