//! Which viewer opens a file (web-core's `viewersFor`): by its extension and the MIME type of that. File types, which
//! plugins and the user may define, are not known here yet.

mod mime;

use std::cmp::Reverse;
use std::collections::HashMap;

use fdash_contracts::{
    PluginDto, PluginPermissionsFs, PluginSource, PluginStatus, PluginViewerDto,
};

use super::host::PageRights;
pub use mime::mime_type_of;

/// How specific a match is; more wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    MimeFamily,
    MimeType,
    Extension,
}

/// A page of an enabled plugin: a viewer, or one with a tab of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageOption {
    /// `text-viewer.text`.
    pub id: String,
    pub title: String,
    pub plugin_id: String,
    pub plugin_version: String,
    /// Relative to the plugin's folder.
    pub page: String,
    pub rights: PageRights,
    /// It is given a rendition of its file while it loads.
    pub uses_renditions: bool,
}

/// The viewers that open a file, the one that opens it by default first: the user's choice for the extension (`.log` to
/// a viewer's id), else the most specific match, then a plugin of the user before a built-in one.
pub fn viewers_for(
    plugins: &[PluginDto],
    name: &str,
    choices: &HashMap<String, String>,
) -> Vec<PageOption> {
    let mime_type = mime_type_of(name);
    let mut found = Vec::new();
    for plugin in enabled(plugins) {
        for (order, viewer) in plugin.viewers.iter().flatten().enumerate() {
            if let Some(rank) = rank_of(viewer, name, mime_type) {
                let is_builtin = plugin.source == PluginSource::Builtin;
                let place = (Reverse(rank), is_builtin, plugin.id.clone(), order);
                let page = (&viewer.id, &viewer.title, &viewer.page);
                found.push((place, option(plugin, page)));
            }
        }
    }
    found.sort_by(|(a, _), (b, _)| a.cmp(b));
    let mut viewers: Vec<PageOption> = found.into_iter().map(|(_, viewer)| viewer).collect();
    let choice = last_extension(name).and_then(|extension| choices.get(&extension));
    // A stable sort: the chosen one comes first, the others keep their order.
    viewers.sort_by_key(|viewer| Some(&viewer.id) != choice);
    viewers
}

/// The viewer a tab shows, unless its plugin is gone or off.
pub fn viewer(plugins: &[PluginDto], id: &str) -> Option<PageOption> {
    enabled(plugins).find_map(|plugin| {
        let viewer = plugin.viewers.iter().flatten().find(|each| each.id == id)?;
        Some(option(plugin, (&viewer.id, &viewer.title, &viewer.page)))
    })
}

/// The page of a plugin's own that a tab shows.
pub fn own_page(plugins: &[PluginDto], id: &str) -> Option<PageOption> {
    enabled(plugins).find_map(|plugin| {
        let page = plugin.pages.iter().flatten().find(|each| each.id == id)?;
        Some(option(plugin, (&page.id, &page.title, &page.page)))
    })
}

/// A screen that a plugin describes; it has a tab of its own as a page has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenOption {
    pub id: String,
    pub title: String,
    pub plugin_id: String,
    pub plugin_name: String,
    pub plugin_version: String,
}

/// The described screen that a tab shows.
pub fn own_screen(plugins: &[PluginDto], id: &str) -> Option<ScreenOption> {
    enabled(plugins).find_map(|plugin| {
        let screens = plugin.screens.iter().flatten();
        let screen = screens.into_iter().find(|each| each.id == id)?;
        let text = |text: &fdash_json::WireText| text.to_string_lossy().into_owned();
        Some(ScreenOption {
            id: text(&screen.id),
            title: text(&screen.title),
            plugin_id: text(&plugin.id),
            plugin_name: text(&plugin.name),
            plugin_version: text(&plugin.version),
        })
    })
}

fn enabled(plugins: &[PluginDto]) -> impl Iterator<Item = &PluginDto> {
    let is_on = |plugin: &&PluginDto| plugin.status == PluginStatus::Enabled;
    plugins.iter().filter(is_on)
}

type PageNames<'a> = (
    &'a fdash_json::WireText,
    &'a fdash_json::WireText,
    &'a fdash_json::WireText,
);

fn option(plugin: &PluginDto, (id, title, page): PageNames<'_>) -> PageOption {
    let has = |capability: &str| {
        let capabilities = plugin.capabilities.iter().flatten();
        capabilities.into_iter().any(|each| *each == capability)
    };
    let text = |text: &fdash_json::WireText| text.to_string_lossy().into_owned();
    PageOption {
        id: text(id),
        title: text(title),
        plugin_id: text(&plugin.id),
        plugin_version: text(&plugin.version),
        page: text(page),
        rights: PageRights {
            reads_files: plugin.permissions.fs == PluginPermissionsFs::Read,
            uses_settings: has("frame.settings"),
            runs_tasks: has("frame.tasks"),
        },
        uses_renditions: has("frame.renditions"),
    }
}

fn rank_of(viewer: &PluginViewerDto, name: &str, mime_type: Option<&str>) -> Option<Rank> {
    if ends_with_one(name, &viewer.extensions) {
        return Some(Rank::Extension);
    }
    let mime_type = mime_type?;
    let declares = |wanted: &str| viewer.mime_types.iter().any(|each| *each == wanted);
    if declares(mime_type) {
        return Some(Rank::MimeType);
    }
    let family = mime_type.split('/').next().unwrap_or_default();
    declares(&format!("{family}/*")).then_some(Rank::MimeFamily)
}

/// A name that is only the extension (`.gz`) is a hidden file without one.
fn ends_with_one(name: &str, extensions: &[String]) -> bool {
    let name = name.to_lowercase();
    let mut extensions = extensions.iter();
    extensions.any(|extension| name.len() > extension.len() && name.ends_with(extension.as_str()))
}

/// The extension that a choice applies to: the last part with its dot, in lower case. None when it holds more than
/// letters and digits.
pub fn last_extension(name: &str) -> Option<String> {
    let (before, extension) = name.rsplit_once('.')?;
    let is_plain = |character: char| character.is_ascii_lowercase() || character.is_ascii_digit();
    let extension = extension.to_lowercase();
    let is_kept = !before.is_empty()
        && (1..=32).contains(&extension.len())
        && extension.chars().all(is_plain);
    is_kept.then(|| format!(".{extension}"))
}
