//! What a user does with an image: stepping, zooming, moving it.

use super::fit::Extent;
use super::siblings::Step;
use super::viewer::{ImageStage, ImageViewer};
use super::zoom::{Zoom, step_zoom};
use crate::chord::KeyPress;

/// How far a drag goes sideways to be a swipe to the next image.
const SWIPE: f64 = 48.0;
/// How far an arrow key moves an image larger than the stage, as in a browser.
const ARROW: f64 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageTool {
    Previous,
    Next,
    ZoomOut,
    Fit,
    ActualSize,
    ZoomIn,
    Retry,
}

/// Something done to an image; distances are in pixels of the stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ImageAct {
    /// The room for it was measured.
    Sized(ImageStage),
    Tool(ImageTool),
    Pressed,
    DoubleClicked,
    /// The pointer moved with its button down.
    Dragged {
        x: f64,
        y: f64,
    },
    /// The button was let go, so far from where it was pressed.
    Released {
        x: f64,
        y: f64,
    },
    Scrolled {
        x: f64,
        y: f64,
    },
    /// A drawing decoded the picture of that number; without a size it could not.
    Decoded {
        number: u64,
        size: Option<Extent>,
    },
}

impl ImageViewer {
    pub fn act(&mut self, act: ImageAct) {
        match act {
            ImageAct::Sized(stage) => self.stage = Some(stage),
            ImageAct::Tool(tool) => self.press(tool),
            ImageAct::Pressed => {}
            ImageAct::DoubleClicked => self.zoom_to(match self.zoom {
                Zoom::Fit => Zoom::Scale(1.0),
                Zoom::Scale(_) => Zoom::Fit,
            }),
            ImageAct::Dragged { x, y } => self.move_by(x, y),
            ImageAct::Released { x, y } => {
                if !self.is_larger() && x.abs() >= SWIPE && x.abs() > y.abs() {
                    self.step(if x < 0.0 { Step::Next } else { Step::Previous });
                }
            }
            ImageAct::Scrolled { x, y } => self.move_by(-x, -y),
            ImageAct::Decoded { number, size } => self.decoded(number, size),
        }
    }

    fn press(&mut self, tool: ImageTool) {
        match tool {
            ImageTool::Previous => self.step(Step::Previous),
            ImageTool::Next => self.step(Step::Next),
            ImageTool::ZoomOut => self.zoom_by(false),
            ImageTool::Fit => self.zoom_to(Zoom::Fit),
            ImageTool::ActualSize => self.zoom_to(Zoom::Scale(1.0)),
            ImageTool::ZoomIn => self.zoom_by(true),
            ImageTool::Retry => self.retry(),
        }
    }

    /// Whether the key was for the image.
    pub fn key(&mut self, press: &KeyPress) -> bool {
        if press.ctrl || press.alt || press.meta {
            return false;
        }
        let is_larger = self.is_larger();
        match press.key.as_str() {
            "+" | "=" => self.zoom_by(true),
            "-" => self.zoom_by(false),
            "0" => self.zoom_to(Zoom::Fit),
            "1" => self.zoom_to(Zoom::Scale(1.0)),
            _ => match press.code.as_str() {
                "ArrowLeft" if is_larger => self.move_by(ARROW, 0.0),
                "ArrowRight" if is_larger => self.move_by(-ARROW, 0.0),
                "ArrowUp" => self.move_by(0.0, ARROW),
                "ArrowDown" => self.move_by(0.0, -ARROW),
                "ArrowLeft" | "PageUp" => self.step(Step::Previous),
                "ArrowRight" | "PageDown" | "Space" => self.step(Step::Next),
                "Home" => self.step(Step::First),
                "End" => self.step(Step::Last),
                _ => return false,
            },
        }
        true
    }

    fn zoom_by(&mut self, is_in: bool) {
        if let Some(scale) = self.scale() {
            self.zoom_to(step_zoom(scale, is_in));
        }
    }

    /// The point in the middle stays there.
    fn zoom_to(&mut self, zoom: Zoom) {
        self.forget_left();
        self.zoom = zoom;
        self.move_by(0.0, 0.0);
    }

    fn drawn_size(&self) -> Option<(Extent, Extent)> {
        let (natural, scale) = (self.natural()?, self.scale()?);
        let size = Extent::new(natural.width * scale, natural.height * scale);
        Some((size, self.stage?.size))
    }

    /// Whether the image is larger than the stage, so that there is something to move.
    pub(super) fn is_larger(&self) -> bool {
        self.drawn_size().is_some_and(|(size, stage)| {
            // A fitted image takes the stage exactly, but for rounding.
            size.width > stage.width + 0.5 || size.height > stage.height + 0.5
        })
    }

    /// Moves the image, not past its edges.
    fn move_by(&mut self, x: f64, y: f64) {
        let Some((size, stage)) = self.drawn_size() else {
            return;
        };
        let (across, down) = self.middle;
        self.middle = (
            middle(across, x, size.width, stage.width),
            middle(down, y, size.height, stage.height),
        );
    }
}

/// The part of the image in the middle of the stage after a move; an image that fits stands in the middle.
fn middle(at: f64, by: f64, size: f64, stage: f64) -> f64 {
    if size <= stage {
        return 0.5;
    }
    let edge = stage / 2.0 / size;
    (at - by / size).clamp(edge, 1.0 - edge)
}
