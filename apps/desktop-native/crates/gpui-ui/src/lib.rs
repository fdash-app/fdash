//! The drawing of the app with GPUI. It turns what the user does into events of the app model and draws the model's
//! views; what a key, a click or an answer means is not decided here.

pub mod assets;
mod fonts;
#[cfg(feature = "frame-times")]
pub mod frame_times;
mod keys;
mod kit;
mod pictures;
mod shell;
pub mod theme;
mod views;
mod web;

pub use fonts::ui_font;
pub use shell::{CoreAsk, Shell, StoredSession};
pub use views::{Root, ScreenView};
