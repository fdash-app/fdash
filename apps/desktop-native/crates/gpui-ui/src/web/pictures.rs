//! Linux without a layer below the window: the pictures of a page as a part of the drawing.

use std::sync::Arc;

use fdash_web_view::Picture;
use gpui::{Bounds, Context, Corners, Pixels, RenderImage, Window, point, px, size};
use image::{Frame, RgbaImage};

use super::WebLayer;

/// The last picture of a page.
#[derive(Default)]
pub struct Shot {
    image: Option<Arc<RenderImage>>,
    /// It was not on the screen yet.
    is_new: bool,
}

impl Shot {
    /// It leaves the memory of the graphics card.
    pub fn forget(self, cx: &mut Context<WebLayer>) {
        if let Some(image) = self.image {
            cx.drop_image(image, None);
        }
    }
}

impl WebLayer {
    pub(super) fn pictured(&mut self, page: u64, picture: Picture, cx: &mut Context<Self>) {
        let Some(browser) = self.browsers.get_mut(&page) else {
            return;
        };
        // Blue comes first on both sides, whatever the type says.
        let Some(pixels) = RgbaImage::from_raw(picture.width, picture.height, picture.bytes) else {
            return;
        };
        let image = Arc::new(RenderImage::new(smallvec::smallvec![Frame::new(pixels)]));
        browser.hand.shot.is_new = true;
        if let Some(old) = browser.hand.shot.image.replace(image) {
            cx.drop_image(old, None);
        }
        cx.notify();
    }

    /// Draws the last picture with its own size, pixel by pixel.
    pub(super) fn paint_picture(
        &mut self,
        page: u64,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &Context<Self>,
    ) {
        let Some(shot) = self
            .browsers
            .get_mut(&page)
            .map(|browser| &mut browser.hand.shot)
        else {
            return;
        };
        let Some(picture) = &shot.image else {
            return;
        };
        let scale = window.scale_factor();
        let snapped = |length: Pixels| px((length.as_f32() * scale).round() / scale);
        let pixels = picture.size(0);
        #[expect(clippy::cast_precision_loss, reason = "a size on the screen")]
        let length = |pixels: i32| px(pixels as f32 / scale);
        let whole = Bounds::new(
            point(snapped(bounds.left()), snapped(bounds.top())),
            size(length(pixels.width.0), length(pixels.height.0)),
        );
        // It fails only for a picture without pixels.
        let _ = window.paint_image(
            whole,
            whole,
            Corners::default(),
            Arc::clone(picture),
            0,
            false,
        );
        if std::mem::take(&mut shot.is_new) {
            let layer = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                let _ = layer.update(cx, |layer, _| {
                    let browser = layer.browsers.get(&page);
                    browser.map(|browser| browser.view.drawn())
                });
            });
        }
    }
}
