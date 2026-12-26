//! What a drawing shows of an image.

use super::loading::Trouble;
use super::sources::Picture;
use super::viewer::{ImageStage, ImageViewer};
use super::viewer_acts::ImageTool;
use super::zoom::{Zoom, percent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageToolView {
    pub tool: ImageTool,
    pub text: &'static str,
    /// The accessible name, with its key the tooltip.
    pub label: &'static str,
    pub key: &'static str,
    pub is_enabled: bool,
}

/// Said beside the position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageNote {
    pub text: String,
    pub is_failure: bool,
    pub can_retry: bool,
}

/// A decoded picture and where it is drawn, in pixels from the top left of the stage.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPicture {
    pub picture: Picture,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageBody {
    pub name: String,
    /// `2 of 9 · name`
    pub position: String,
    pub zoom: String,
    /// The buttons to step, and those to zoom.
    pub steps: [ImageToolView; 2],
    pub zooms: [ImageToolView; 4],
    pub note: Option<ImageNote>,
    /// The room it counts with.
    pub stage: Option<ImageStage>,
    pub drawn: Option<PlacedPicture>,
    /// To be decoded; the drawing answers with [`super::ImageAct::Decoded`].
    pub awaited: Option<Picture>,
}

impl ImageViewer {
    pub fn body(&self) -> ImageBody {
        let name = self.names.get(self.at).map(ToString::to_string);
        let name = name.unwrap_or_default();
        let count = self.names.len();
        ImageBody {
            position: if count > 1 {
                format!("{} of {count} · {name}", self.at + 1)
            } else {
                name.clone()
            },
            name,
            zoom: self.zoom_text(),
            steps: [
                tool(
                    ImageTool::Previous,
                    "‹",
                    "Previous image",
                    "Page Up",
                    self.at > 0,
                ),
                tool(
                    ImageTool::Next,
                    "›",
                    "Next image",
                    "Page Down",
                    self.at + 1 < count,
                ),
            ],
            zooms: [
                tool(ImageTool::ZoomOut, "−", "Zoom out", "-", true),
                tool(ImageTool::Fit, "Fit", "Fit to window", "0", true),
                tool(ImageTool::ActualSize, "1:1", "Actual size", "1", true),
                tool(ImageTool::ZoomIn, "+", "Zoom in", "+", true),
            ],
            note: self.note(),
            stage: self.stage,
            drawn: self.placed().or_else(|| self.before.clone()),
            awaited: self.awaited().cloned(),
        }
    }

    /// A percentage only of the image's own size.
    fn zoom_text(&self) -> String {
        if self.size.is_none() {
            return String::new();
        }
        let shown = self.scale().filter(|_| self.source.is_some()).map(percent);
        match (self.zoom, shown) {
            (Zoom::Fit, None) => "Fit".to_owned(),
            (Zoom::Fit, Some(shown)) => format!("Fit · {shown}"),
            (Zoom::Scale(_), shown) => shown.unwrap_or_default(),
        }
    }

    fn note(&self) -> Option<ImageNote> {
        let failed = |text: String, can_retry| ImageNote {
            text,
            is_failure: true,
            can_retry,
        };
        match self.trouble() {
            Some(Trouble::NoKind) => Some(failed(
                "Images of this kind cannot be shown here yet.".to_owned(),
                false,
            )),
            Some(Trouble::Damaged) => Some(failed(
                "This image could not be shown: it is damaged or too large.".to_owned(),
                false,
            )),
            Some(Trouble::Token) => Some(failed(
                "This image could not be read: it has changed.".to_owned(),
                true,
            )),
            Some(Trouble::NotRead(why)) => {
                Some(failed(format!("This image could not be read: {why}"), true))
            }
            None => self.is_past_largest().then(|| ImageNote {
                text: "No sharper picture of this image can be shown here.".to_owned(),
                is_failure: false,
                can_retry: false,
            }),
        }
    }

    /// Where the decoded picture is drawn.
    pub(super) fn placed(&self) -> Option<PlacedPicture> {
        self.size?;
        let (natural, scale, stage) = (self.natural()?, self.scale()?, self.stage?.size);
        let (width, height) = (natural.width * scale, natural.height * scale);
        let (across, down) = self.middle;
        let picture = self.picture()?.clone();
        Some(PlacedPicture {
            picture,
            x: start(across, width, stage.width),
            y: start(down, height, stage.height),
            width,
            height,
        })
    }
}

const fn tool(
    tool: ImageTool,
    text: &'static str,
    label: &'static str,
    key: &'static str,
    is_enabled: bool,
) -> ImageToolView {
    ImageToolView {
        tool,
        text,
        label,
        key,
        is_enabled,
    }
}

/// Where the image begins: in the middle of a larger stage, else so that no edge stands inside.
fn start(middle: f64, size: f64, stage: f64) -> f64 {
    if size <= stage {
        (stage - size) / 2.0
    } else {
        (stage / 2.0 - middle * size).clamp(stage - size, 0.0)
    }
}
