//! How a picture fits a place (`packages/contracts/src/plugins/rendition-fit.ts`).

/// The most device pixels a pixel of the page stands for: more is hardly seen and costs a lot.
const MAX_PIXEL_RATIO: f64 = 2.0;

/// A width and a height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Extent {
    pub width: f64,
    pub height: f64,
}

impl Extent {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub const fn longest(self) -> f64 {
        self.width.max(self.height)
    }
}

/// The device pixels per pixel of the page that a picture is chosen for.
pub fn pixel_ratio(of_screen: f64) -> f64 {
    if of_screen > 0.0 {
        of_screen.min(MAX_PIXEL_RATIO)
    } else {
        1.0
    }
}

/// The scale that shows the whole image; at most 1, so small images stay sharp.
pub fn fit_scale(image: Extent, stage: Extent) -> f64 {
    let is_empty = |size: Extent| size.width <= 0.0 || size.height <= 0.0;
    if is_empty(image) || is_empty(stage) {
        return 1.0;
    }
    (stage.width / image.width)
        .min(stage.height / image.height)
        .min(1.0)
}

/// The longest edge, in device pixels, of an image fitted to a stage; of the stage while the image's size is unknown.
pub fn fitted_edge(stage: Extent, of_screen: f64, source: Option<Extent>) -> u64 {
    let edge = match source {
        None => stage.longest(),
        Some(source) => source.longest() * fit_scale(source, stage),
    };
    whole_edge(edge * pixel_ratio(of_screen))
}

/// Whole pixels, at least one.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a whole number from 1 up, far below the limit"
)]
pub fn whole_edge(edge: f64) -> u64 {
    edge.ceil().max(1.0) as u64
}
