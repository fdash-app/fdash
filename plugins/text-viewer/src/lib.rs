//! The text viewer: one screen, which shows a text file of any size.
mod viewer;
mod words;

#[cfg(test)]
mod tests;

use fdash_plugin_sdk::screen::run;
use fdash_plugin_sdk::screens::{ScreenRequest, Screens};
use fdash_plugin_sdk::types::{CallInfo, PluginError};

struct Plugin;

impl fdash_plugin_sdk::Plugin for Plugin {
    const REQUIRES: &'static [&'static str] = &["screens", "files.read"];
}

impl Screens for Plugin {
    async fn run(call: CallInfo, request: ScreenRequest) -> Result<(), PluginError> {
        run::<viewer::TextViewer>(call, request).await
    }
}

fdash_plugin_sdk::export!(Plugin: screens);
