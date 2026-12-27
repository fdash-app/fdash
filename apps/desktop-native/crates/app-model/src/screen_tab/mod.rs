//! A described screen in a tab: its client with what only this app knows of it, as the place of the focus.

mod live;
mod stops;

pub use live::{LiveScreen, TableHold};
pub use stops::Spot;
