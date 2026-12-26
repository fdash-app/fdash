//! Which viewer opens a file: one of the app's own, or the page of a plugin.

use fdash_contracts::{PluginDto, PluginStatus};

use super::App;
use crate::page::{last_extension, viewers_for};
use crate::tab::FileView;

/// The plugins whose files the app draws itself.
const TEXT_VIEWER: &str = "text-viewer";
const IMAGE_VIEWER: &str = "image-viewer";

impl App {
    /// The viewer that opens a file. Texts and images are drawn here instead of by the pages of their plugins, images
    /// as far as the core makes renditions of them.
    pub(super) fn view_of(&self, name: &str) -> FileView {
        let plugins = &self.pages.plugins;
        let viewers = viewers_for(plugins, name, &self.pages.choices);
        let Some(viewer) = viewers.into_iter().next() else {
            return FileView::of(name);
        };
        match viewer.plugin_id.as_str() {
            TEXT_VIEWER => FileView::Text { place: 0 },
            IMAGE_VIEWER if has_renditions(plugins, name) => FileView::Image { scale: None },
            _ => FileView::Page {
                viewer: viewer.id,
                state: None,
            },
        }
    }
}

/// Whether a plugin makes renditions of files of this name.
fn has_renditions(plugins: &[PluginDto], name: &str) -> bool {
    let on = plugins
        .iter()
        .filter(|plugin| plugin.status == PluginStatus::Enabled);
    let mut made = on.flat_map(|plugin| plugin.renditions.iter().flatten());
    let extension = last_extension(name);
    extension.is_some_and(|extension| made.any(|made| made.extensions.contains(&extension)))
}
