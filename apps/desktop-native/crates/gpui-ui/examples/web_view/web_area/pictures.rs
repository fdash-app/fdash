//! Linux: the pictures of the page as a part of the drawing.

use std::sync::Arc;
use std::time::{Duration, Instant};

use fdash_web_view::{Picture, Place};
use gpui::{
    App, Bounds, Context, Corners, FocusHandle, Pixels, RenderImage, Window, point, px, size,
};
use image::{Frame, RgbaImage};

use super::WebArea;

/// What the area has on Linux only.
pub struct Own {
    pub focus: FocusHandle,
    pub picture: Option<Arc<RenderImage>>,
    /// The picture was not on the screen yet.
    pub is_new: bool,
    pub cursor: String,
    pub caret: Option<Place>,
    pub is_held: bool,
    pub is_inside: bool,
    pub scale: f32,
    pub counted: (u32, Instant),
}

impl WebArea {
    pub fn own(_: &Window, cx: &App) -> Own {
        Own {
            focus: cx.focus_handle(),
            picture: None,
            is_new: false,
            cursor: String::new(),
            caret: None,
            is_held: false,
            is_inside: false,
            scale: 1.0,
            counted: (0, Instant::now()),
        }
    }

    pub(super) fn forget_picture(&mut self, cx: &mut Context<Self>) {
        self.own.caret = None;
        self.own.cursor.clear();
        if let Some(old) = self.own.picture.take() {
            cx.drop_image(old, None);
        }
    }

    pub(super) fn pictured(&mut self, picture: Picture, cx: &mut Context<Self>) {
        if self.own.picture.is_none() {
            self.log(
                &format!("first picture, {} x {}", picture.width, picture.height),
                cx,
            );
        }
        let (count, since) = &mut self.own.counted;
        *count += 1;
        let took = since.elapsed();
        if took > Duration::from_secs(1) {
            let rate = f64::from(*count) / took.as_secs_f64();
            self.own.counted = (0, Instant::now());
            self.log(&format!("{rate:.0} pictures in a second"), cx);
        }
        // Blue comes first on both sides, whatever the type says.
        let Some(pixels) = RgbaImage::from_raw(picture.width, picture.height, picture.bytes) else {
            return;
        };
        let image = Arc::new(RenderImage::new(smallvec::smallvec![Frame::new(pixels)]));
        if let Some(old) = self.own.picture.replace(image) {
            cx.drop_image(old, None);
        }
        self.own.is_new = true;
        cx.notify();
    }

    /// Draws the last picture with its own size, pixel by pixel.
    pub(super) fn paint_picture(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &Context<Self>,
    ) {
        let Some(picture) = &self.own.picture else {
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
        let _ = window.paint_image(
            whole,
            whole,
            Corners::default(),
            Arc::clone(picture),
            0,
            false,
        );
        if std::mem::take(&mut self.own.is_new) {
            let area = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                let _ = area.update(cx, |area, _| area.view.as_ref().map(|view| view.drawn()));
            });
        }
    }
}
