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
        if self.filter_key(press, &chord) {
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
        }
    }
}
