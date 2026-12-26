//! How large an image is drawn (`zoom.ts` of the plugin): fitted, or at a scale stepped through common levels.

use super::fit::{Extent, fit_scale};

/// The levels the buttons and keys step through; 1 is the image's own size.
const STEPS: [f64; 15] = [
    0.05,
    0.1,
    0.25,
    1.0 / 3.0,
    0.5,
    2.0 / 3.0,
    1.0,
    1.5,
    2.0,
    3.0,
    4.0,
    6.0,
    8.0,
    12.0,
    16.0,
];
const LEAST: f64 = 0.05;
const MOST: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Zoom {
    /// The whole image, never larger than itself.
    #[default]
    Fit,
    Scale(f64),
}

impl Zoom {
    pub fn scale(self, image: Extent, stage: Extent) -> f64 {
        match self {
            Self::Fit => fit_scale(image, stage),
            Self::Scale(scale) => scale,
        }
    }
}

/// The zoom of a stored scale; fitted when it is none.
pub fn saved_zoom(scale: Option<f64>) -> Zoom {
    match scale {
        Some(scale) if (LEAST..=MOST).contains(&scale) => Zoom::Scale(scale),
        _ => Zoom::Fit,
    }
}

/// The next level above or below the scale shown now.
pub fn step_zoom(current: f64, is_in: bool) -> Zoom {
    const SLACK: f64 = 1e-6;
    let mut steps = STEPS.iter().copied();
    Zoom::Scale(if is_in {
        steps.find(|step| *step > current + SLACK).unwrap_or(MOST)
    } else {
        let below = steps.rfind(|step| *step < current - SLACK);
        below.unwrap_or(LEAST)
    })
}

/// A scale as people read it: `45 %`.
pub fn percent(scale: f64) -> String {
    format!("{} %", (scale * 100.0 + 0.5).floor())
}
