//! The images of a folder, one at a time: how large one is drawn, which picture of it the core is asked for, and the
//! step to the next. The rules are those of the web app's image viewer (`plugins/image-viewer`); `shared/vectors.json`
//! holds this side to its answers. Pictures are the core's renditions, never the files themselves.

mod fit;
mod loading;
mod show;
mod siblings;
mod sources;
mod viewer;
mod viewer_acts;
mod zoom;

pub(crate) use fit::fitted_edge;
pub use fit::{Extent, fit_scale};
pub(crate) use loading::Trouble;
pub use show::{ImageBody, ImageNote, ImageToolView, PlacedPicture};
pub use siblings::{Step, image_siblings, is_image_name, step_index};
pub use sources::{
    Offer, OfferState, Picture, PictureBytes, SizeLevel, ask_again, fitted_size, is_too_small,
    needed_edge, source_after,
};
pub use viewer::ImageStage;
pub(crate) use viewer::{ImageAsk, ImageViewer};
pub use viewer_acts::{ImageAct, ImageTool};
pub use zoom::{Zoom, percent, saved_zoom, step_zoom};
