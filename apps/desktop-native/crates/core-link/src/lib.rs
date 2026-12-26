//! The core as a child process (`fdash-server desktop`): the calls of the app model go out over its stdin, answers and
//! news come back over its stdout, both as the frames and messages of `fdash-contracts`. Two threads of its own read
//! and write, so a slow core never holds up the drawing.

mod direct;
mod environment;
mod exchanges;
mod frames;
mod link;
mod process;
mod texts;
mod trial;

pub use direct::{FileAnswer, FileRequest, RouteRequest};
pub use link::CoreLink;
pub use process::CoreSetup;
