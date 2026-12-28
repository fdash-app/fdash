//! Screens of plugins that fdash draws from a description (ADR-0050).

mod files;
mod link;
mod sessions;

pub use files::{MAX_WATCHED_FILES, ScreenFiles};
pub use link::{ScreenLink, Sight};
pub use sessions::{
    MAX_SCREEN_UPDATE_BYTES, NewScreen, PluginScreens, PluginScreensDeps, SaidOnScreen,
};
