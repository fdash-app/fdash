//! Where a key goes: to an open menu, a dialog, a text being typed, or the lists.

use super::{App, MessageTone};
use crate::chord::KeyPress;
use crate::dialog::DialogOutcome;
use crate::keymap::{KeyAction, KeyFocus};
use crate::path_input::{NotAPlace, typed_place};

impl App {
    pub(super) fn key(&mut self, press: &KeyPress) {
        if self.menu.is_some() {
            return self.menu_key(press);
        }
        if let Some(dialog) = &mut self.dialog {
            match dialog.key(press) {
                DialogOutcome::Open => {}
                DialogOutcome::Closed => self.close_dialog(),
                DialogOutcome::Pressed(button) => self.dialog_answered(&button),
            }
            return;
        }
        let chord = press.chord().unwrap_or_default();
        if self.path_edit.is_some() {
            match chord.as_str() {
                "Escape" => self.path_edit = None,
                "Enter" | "NumpadEnter" => self.go_to_typed(),
                _ => {}
            }
            return;
        }
        if self.viewer_key(press, &chord) || self.filter_key(press, &chord) {
            return;
        }
        if chord == "Escape" && self.are_jobs_open {
            self.are_jobs_open = false;
            return;
        }
        let is_enabled = |command: &str| self.is_enabled(command);
        match self
            .catalogue
            .keymap
            .action(press, KeyFocus::List, is_enabled)
        {
            KeyAction::Command(command) => self.run(&command),
            KeyAction::Type(text) => self.filter(|query| Some(query + &text)),
            KeyAction::Ignore | KeyAction::Block => {}
        }
    }

    /// Whether a key is for the field in use, which edits with it, and not for the app.
    pub fn is_for_field(&self, chord: &str) -> bool {
        let is_used = self.edited_text().is_some_and(|edited| edited.is_focused);
        if !is_used || self.menu.is_some() {
            return false;
        }
        if self.dialog.is_some() || self.path_edit.is_some() {
            return !matches!(
                chord,
                "Escape" | "Enter" | "NumpadEnter" | "Tab" | "Shift+Tab"
            );
        }
        // The field of a text leaves the app its keys.
        let (held, key) = chord.rsplit_once('+').unwrap_or(("", chord));
        match key {
            "Backspace" | "Delete" | "ArrowLeft" | "ArrowRight" | "Home" | "End" => true,
            "A" | "C" | "V" | "X" | "Y" | "Z" if held == "Ctrl" => true,
            "Insert" => !held.is_empty(),
            _ => {
                let is_typed = key.chars().count() == 1 || key == "Space";
                is_typed && matches!(held, "" | "Shift" | "Ctrl+Alt")
            }
        }
    }

    /// The keys of a viewer: its own, and those of the app that mean something there. `true` when one has the focus.
    fn viewer_key(&mut self, press: &KeyPress, chord: &str) -> bool {
        let side = self.workspace.active;
        let tab = self.workspace.active_tab();
        if tab.folder().is_some() {
            return false;
        }
        let is_page = tab.is_page();
        if chord == "Escape" && self.are_jobs_open {
            self.are_jobs_open = false;
        } else if is_page {
            if !self.screen_key(press, chord) {
                self.key_beside_page(chord);
            }
        } else if !self.text_mut(side).is_some_and(|text| text.key(chord))
            && !self.image_mut(side).is_some_and(|image| image.key(press))
        {
            let bound = self.catalogue.keymap.command(chord);
            let command = match bound {
                _ if chord == "Escape" => Some("viewer.close"),
                // The key that opened it goes back and leaves it open.
                Some("entry.view") => Some("viewer.back"),
                Some(command) if is_for_viewers(command) => Some(command),
                _ => None,
            };
            if let Some(command) = command.map(str::to_owned) {
                self.run(&command);
            }
        }
        true
    }

    /// A key while a page has the tab and the app the focus: the page did not start yet, or gave the focus back.
    fn key_beside_page(&mut self, chord: &str) {
        let tab = self.workspace.active_tab();
        let id = tab.id.clone();
        let command = self.page_command(tab, chord);
        if matches!(chord, "Tab" | "Shift+Tab") && self.enter_page() {
            return;
        }
        if matches!(chord, "Enter" | "NumpadEnter" | "Space") && self.has_page_failed(&id) {
            self.retry_page(&id);
        } else if let Some(command) = command {
            self.run(&command);
        }
    }

    /// The keys that edit the typed filter. Everything else still moves through the narrowed list.
    fn filter_key(&mut self, press: &KeyPress, chord: &str) -> bool {
        let filter = self
            .view(self.workspace.active)
            .and_then(|view| view.filter.as_ref());
        if filter.is_none() {
            return false;
        }
        match chord {
            "Backspace" => self.filter(|mut query| {
                query.pop();
                (!query.is_empty()).then_some(query)
            }),
            "Space" => self.filter(|query| Some(query + " ")),
            _ => match press.typed() {
                // What a filter holds may have the characters that are commands without one.
                Some(text) => self.filter(|query| Some(query + text)),
                None => return false,
            },
        }
        true
    }

    fn go_to_typed(&mut self) {
        let text = self.path_edit.take().unwrap_or_default();
        match typed_place(&text) {
            Ok(place) => self.go(place, None),
            Err(NotAPlace) => {
                let text = self.texts.fill("panel.pathNotFolder", &[("path", &text)]);
                self.tell(text, MessageTone::Error);
            }
        }
    }

    /// Whether a text field is in use and takes what is typed.
    pub fn is_typing(&self) -> bool {
        self.path_edit.is_some()
            || self
                .dialog
                .as_ref()
                .is_some_and(|dialog| dialog.field.is_some())
    }

    pub(super) fn text_edited(&mut self, text: String) {
        if let Some(field) = self
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.field.as_mut())
        {
            field.text = text;
        } else if let Some(path) = &mut self.path_edit {
            *path = text;
        } else if self.active_screen().is_some() {
            self.screen_typed(&text);
        } else if let Some(viewer) = self.text_mut(self.workspace.active) {
            viewer.text.edited(text);
        }
    }
}

/// What the app still does while a viewer has the focus (`page-keys.ts` of web-core).
fn is_for_viewers(command: &str) -> bool {
    command.starts_with("tab.")
        || command.starts_with("viewer.")
        || matches!(command, "panel.focusOther" | "jobs.toggle")
}
