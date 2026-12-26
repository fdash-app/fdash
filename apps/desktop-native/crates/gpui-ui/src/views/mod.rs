//! The parts of the window. Each takes the view values of the app model and gives elements; what the user does goes
//! back as events through [`Root::on`].

mod bars;
mod dialog;
mod header;
mod image;
mod jobs;
mod list;
mod menu;
mod panel;
mod root;
mod screen;
mod text;

pub use root::Root;
pub use screen::ScreenView;
