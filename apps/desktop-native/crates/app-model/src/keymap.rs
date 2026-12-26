//! Which command a key runs, depending on where the focus is.

use std::collections::HashMap;

use crate::chord::{KeyPress, canonical_chord, has_function_key};

/// Where the focus is when a key is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFocus {
    List,
    /// A text field.
    Text,
    /// A button or another control outside the lists.
    Control,
    Dialog,
    /// The jobs panel: a dialog in which the commands of jobs keep their keys.
    Jobs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAction {
    /// The key belongs to whatever has the focus.
    Ignore,
    /// Nothing happens, also not in the control with the focus.
    Block,
    Command(String),
    Type(String),
}

#[derive(Debug, Clone, Default)]
pub struct Keymap {
    commands: HashMap<String, String>,
    chords: HashMap<String, Vec<String>>,
}

impl Keymap {
    pub fn new(bindings: impl IntoIterator<Item = (String, Vec<String>)>) -> Self {
        let mut keymap = Self::default();
        for (command, chords) in bindings {
            keymap.bind(command, &chords);
        }
        keymap
    }

    /// Gives a command its chords, taking them from any command that had them.
    pub fn bind(&mut self, command: String, chords: &[String]) {
        for chord in self.chords.remove(&command).unwrap_or_default() {
            self.commands.remove(&chord);
        }
        let chords: Vec<String> = chords
            .iter()
            .filter_map(|text| canonical_chord(text))
            .collect();
        for chord in &chords {
            if let Some(before) = self.commands.insert(chord.clone(), command.clone())
                && let Some(held) = self.chords.get_mut(&before)
            {
                held.retain(|other| other != chord);
            }
        }
        self.chords.insert(command, chords);
    }

    pub fn command(&self, chord: &str) -> Option<&str> {
        self.commands.get(chord).map(String::as_str)
    }

    /// Every chord with its command, in no order.
    pub fn bound(&self) -> impl Iterator<Item = (&str, &str)> {
        let bound = self.commands.iter();
        bound.map(|(chord, command)| (chord.as_str(), command.as_str()))
    }

    pub fn chords(&self, command: &str) -> &[String] {
        self.chords.get(command).map_or(&[], Vec::as_slice)
    }

    /// The chord shown beside a command.
    pub fn hint(&self, command: &str) -> Option<&str> {
        self.chords.get(command)?.first().map(String::as_str)
    }

    /// What a press does. A text field keeps the keys that edit it; a disabled command still takes its key, except
    /// Tab and Escape, which mean something without it.
    pub fn action(
        &self,
        press: &KeyPress,
        focus: KeyFocus,
        is_enabled: impl Fn(&str) -> bool,
    ) -> KeyAction {
        let chord = press.chord();
        let bound = chord.as_deref().and_then(|chord| self.command(chord));
        let is_function = chord.as_deref().is_some_and(has_function_key);
        let is_of_jobs =
            |command: &&str| command.starts_with("jobs.") || command.starts_with("job.");
        if let Some(command) = bound.filter(is_of_jobs)
            && focus == KeyFocus::Jobs
        {
            return KeyAction::Command(command.to_owned());
        }
        if matches!(focus, KeyFocus::Dialog | KeyFocus::Jobs) {
            return if is_function && bound.is_some() {
                KeyAction::Block
            } else {
                KeyAction::Ignore
            };
        }
        if focus == KeyFocus::Text && !chord.as_deref().is_some_and(is_allowed_in_text) {
            return KeyAction::Ignore;
        }
        let is_escape = chord.as_deref() == Some("Escape");
        let is_plain = !press.ctrl && !press.alt && !press.meta && !is_function && !is_escape;
        if focus != KeyFocus::List && is_plain {
            return KeyAction::Ignore;
        }
        let character = press.character().filter(|_| focus == KeyFocus::List);
        let command = bound.or_else(|| character.and_then(|text| self.command(text)));
        if let Some(command) = command {
            let passes = matches!(chord.as_deref(), Some("Tab" | "Shift+Tab" | "Escape"));
            if passes && !is_enabled(command) {
                return KeyAction::Ignore;
            }
            return KeyAction::Command(command.to_owned());
        }
        match press.typed() {
            Some(text) if focus == KeyFocus::List => KeyAction::Type(text.to_owned()),
            _ => KeyAction::Ignore,
        }
    }
}

/// Only Escape runs from a text field, and the field takes it first.
fn is_allowed_in_text(chord: &str) -> bool {
    chord == "Escape"
}
