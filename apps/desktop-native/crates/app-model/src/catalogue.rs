//! What the app offers as data: its commands with their titles and icons, the default keys, the menus and the row of
//! function keys. The file is written from the web app's own lists (`tools/export-shared.mjs`).

use std::collections::HashMap;

use fdash_json::{Json, WireText};

use crate::keymap::Keymap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    pub title_key: String,
    /// The name of the icon in `shared/icons`.
    pub icon: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuKind {
    File,
    Tab,
    Path,
    App,
    Sort,
    /// Of a described screen, which says what is in it.
    Screen,
}

impl MenuKind {
    const ALL: [(Self, &'static str); 5] = [
        (Self::File, "file"),
        (Self::Tab, "tab"),
        (Self::Path, "path"),
        (Self::App, "app"),
        (Self::Sort, "sort"),
    ];
}

#[derive(Debug, Clone, Default)]
pub struct Catalogue {
    commands: HashMap<String, Command>,
    menus: HashMap<MenuKind, Vec<String>>,
    /// Command ids with the keys of their short labels.
    pub function_keys: Vec<(String, String)>,
    pub keymap: Keymap,
}

impl Catalogue {
    pub fn read(json: &Json) -> Self {
        let commands = items(field(json, "commands")).map(|command| Command {
            id: text(command, "id"),
            title_key: text(command, "titleKey"),
            icon: text(command, "icon"),
        });
        let menus = MenuKind::ALL.map(|(kind, name)| {
            let ids = field(json, "menus").and_then(|menus| field(menus, name));
            (kind, texts(ids))
        });
        let function_keys = items(field(json, "functionKeys"))
            .map(|key| (text(key, "commandId"), text(key, "labelKey")));
        let keys = field(json, "keymap").and_then(Json::as_object);
        let keys = keys.into_iter().flatten();
        Self {
            commands: commands
                .map(|command| (command.id.clone(), command))
                .collect(),
            menus: menus.into_iter().collect(),
            function_keys: function_keys.collect(),
            keymap: Keymap::new(keys.map(|(id, chords)| (owned(id), texts(Some(chords))))),
        }
    }

    pub fn command(&self, id: &str) -> Option<&Command> {
        self.commands.get(id)
    }

    pub fn menu(&self, kind: MenuKind) -> &[String] {
        self.menus.get(&kind).map_or(&[], Vec::as_slice)
    }
}

pub(crate) fn field<'a>(json: &'a Json, name: &str) -> Option<&'a Json> {
    json.as_object()?.get(name)
}

pub(crate) fn items(json: Option<&Json>) -> impl Iterator<Item = &Json> {
    let items = match json {
        Some(Json::List(items)) => items.as_slice(),
        _ => &[],
    };
    items.iter()
}

pub(crate) fn text(json: &Json, name: &str) -> String {
    let text = field(json, name).and_then(Json::as_text);
    text.map(owned).unwrap_or_default()
}

fn texts(json: Option<&Json>) -> Vec<String> {
    items(json).filter_map(Json::as_text).map(owned).collect()
}

fn owned(text: &WireText) -> String {
    text.to_string_lossy().into_owned()
}
