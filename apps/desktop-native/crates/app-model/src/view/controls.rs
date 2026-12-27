//! What stands around the panels and over them: buttons, menus, the dialog, the message and the jobs.

use super::{ActionView, EditedText, MenuView, MessageView};
use crate::app::{App, MenuItem};
use crate::catalogue::MenuKind;
use crate::chord::KeyPress;
use crate::dialog::{Dialog, DialogPart, Purpose};
use crate::jobs::{JobTile, job_tile};
use crate::workspace::Side;

impl App {
    fn action(&self, command: &str, text: Option<String>, is_enabled: bool) -> ActionView {
        let known = self.catalogue.command(command);
        let plugin = self.plugin_command_title(command);
        let title = || known.map(|known| self.texts.get(&known.title_key));
        ActionView {
            command: command.to_owned(),
            text: text
                .or_else(title)
                .or_else(|| plugin.clone())
                .unwrap_or_default(),
            icon: known
                .map_or_else(
                    || plugin.map(|_| "plugin".to_owned()),
                    |known| Some(known.icon.clone()),
                )
                .unwrap_or_default(),
            hint: self.catalogue.keymap.hint(command).map(str::to_owned),
            is_enabled,
            is_checked: self.is_checked(command),
        }
    }

    /// A command as a button of its own, such as All jobs.
    pub fn button(&self, command: &str) -> ActionView {
        self.action(command, None, self.is_enabled(command))
    }

    pub fn function_keys(&self) -> Vec<ActionView> {
        let keys = self.catalogue.function_keys.iter();
        keys.map(|(command, label)| {
            self.action(
                command,
                Some(self.texts.get(label)),
                self.is_enabled(command),
            )
        })
        .collect()
    }

    pub fn menu(&self) -> Option<MenuView> {
        let menu = self.menu.as_ref()?;
        let title = match menu.kind {
            MenuKind::File => self.texts.get("menus.file"),
            MenuKind::Path => self.texts.get("menus.path"),
            MenuKind::App => self.texts.get("menus.app"),
            MenuKind::Sort => self.texts.get("menus.sort"),
            MenuKind::Screen => self.texts.get("screens.rowActions"),
            MenuKind::Tab => {
                let tab = menu.tab.as_deref().and_then(|id| self.workspace.find(id));
                let name = tab
                    .and_then(|tab| self.names_to(tab).pop())
                    .unwrap_or_default();
                self.texts.fill("tabMenu.title", &[("name", &name)])
            }
        };
        let locked = menu.tab.as_deref().and_then(|id| self.workspace.find(id));
        let item = |item: &MenuItem| {
            let command = match item {
                MenuItem::Command(command) => command,
                MenuItem::Screen {
                    text,
                    is_enabled,
                    is_checked,
                    ..
                } => {
                    return ActionView {
                        command: String::new(),
                        text: text.clone(),
                        icon: String::new(),
                        hint: None,
                        is_enabled: *is_enabled,
                        is_checked: *is_checked,
                    };
                }
            };
            let is_locked = locked.is_some_and(|tab| tab.locked);
            let text = (command == "tab.toggleLock").then(|| {
                self.texts.get(if is_locked {
                    "tabMenu.unlock"
                } else {
                    "tabMenu.lock"
                })
            });
            let is_enabled = self.is_enabled_for(command, menu.tab.as_deref());
            self.action(command, text, is_enabled)
        };
        Some(MenuView {
            title,
            items: menu.items.iter().map(item).collect(),
            focused: menu.focused,
        })
    }

    /// The panel an open menu belongs to.
    pub fn menu_place(&self) -> Option<(MenuKind, Side)> {
        self.menu.as_ref().map(|menu| (menu.kind, menu.side))
    }

    pub fn edited_text(&self) -> Option<EditedText> {
        if let Some(dialog) = &self.dialog {
            let field = dialog.field.as_ref()?;
            return Some(EditedText {
                key: field.label.clone(),
                label: field.label.clone(),
                selected: match dialog.purpose {
                    Purpose::Rename { .. } => 0..stem_length(&field.text),
                    _ => 0..field.text.len(),
                },
                text: field.text.clone(),
                is_focused: dialog.focus == DialogPart::Field,
                is_multiline: false,
            });
        }
        if let Some(text) = &self.path_edit {
            return Some(EditedText {
                key: "path".to_owned(),
                label: self.texts.get("panel.pathInput"),
                text: text.clone(),
                selected: 0..text.len(),
                is_focused: true,
                is_multiline: false,
            });
        }
        if let Some(text) = self.screen_text(&self.workspace.active_tab().id) {
            return Some(text);
        }
        let viewer = self.text_of(self.workspace.active)?;
        let (label, text) = viewer.text.field()?;
        Some(EditedText {
            key: label.to_owned(),
            label: label.to_owned(),
            text: text.to_owned(),
            selected: 0..text.len(),
            is_focused: viewer.text.is_field_used(),
            is_multiline: false,
        })
    }

    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    pub fn message(&self) -> Option<MessageView> {
        let message = self.message.as_ref()?;
        Some(MessageView {
            text: message.text.clone(),
            tone: message.tone,
            dismiss_label: self.texts.get("app.dismissMessage"),
        })
    }

    /// The jobs in the bar.
    pub fn job_bar(&self, now: u64) -> Vec<JobTile> {
        self.jobs
            .bar(now)
            .into_iter()
            .map(|job| job_tile(job, &self.texts))
            .collect()
    }

    /// All jobs, when their list is open.
    pub fn job_list(&self) -> Option<Vec<JobTile>> {
        let tiles = || {
            let jobs = self.jobs.newest_first(|_| true);
            jobs.into_iter()
                .map(|job| job_tile(job, &self.texts))
                .collect()
        };
        self.are_jobs_open.then(tiles)
    }

    /// Whether the app has a use for a key now; else it belongs to the drawing (moving the focus, for example).
    pub fn wants_key(&self, press: &KeyPress) -> bool {
        self.menu.is_some() || self.dialog.is_some() || press.chord().is_some()
    }
}

/// The bytes of a name before its extension.
fn stem_length(name: &str) -> usize {
    let dot = name.rfind('.').filter(|dot| *dot > 0);
    dot.unwrap_or(name.len())
}
