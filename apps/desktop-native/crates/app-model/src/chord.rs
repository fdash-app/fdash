//! Key presses and the chords they are written as (`Ctrl+Shift+A`), by the physical key as browsers name it.

/// A press of a key. `code` is the physical key (`KeyA`, `F5`), `key` what it types or its name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyPress {
    pub code: String,
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Meta"];

const NAMED: [&str; 47] = [
    "Escape",
    "Tab",
    "Enter",
    "Space",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "ContextMenu",
    "Pause",
    "PrintScreen",
    "ScrollLock",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "Semicolon",
    "Quote",
    "Backquote",
    "Comma",
    "Period",
    "Slash",
    "IntlBackslash",
    "IntlRo",
    "IntlYen",
    "NumpadAdd",
    "NumpadSubtract",
    "NumpadMultiply",
    "NumpadDivide",
    "NumpadDecimal",
    "NumpadEnter",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
];

fn is_function_key(name: &str) -> bool {
    let number = name
        .strip_prefix('F')
        .and_then(|rest| rest.parse::<u8>().ok());
    number.is_some_and(|number| (1..=24).contains(&number) && name == format!("F{number}"))
}

fn is_named_key(name: &str) -> bool {
    let mut characters = name.chars();
    let single = characters.next().filter(|_| characters.next().is_none());
    single.is_some_and(|one| one.is_ascii_uppercase() || one.is_ascii_digit())
        || is_function_key(name)
        || NAMED.contains(&name)
        || matches!(name, "Numpad8" | "Numpad9")
}

/// A single character that is no letter, digit, mark or space: bound by what is typed, wherever the key is.
fn is_character(text: &str) -> bool {
    let mut characters = text.chars();
    let single = characters.next().filter(|_| characters.next().is_none());
    single.is_some_and(|one| !one.is_alphanumeric() && !one.is_whitespace() && !one.is_control())
}

/// The one way a chord is written, or `None` when no key press could match it.
pub fn canonical_chord(text: &str) -> Option<String> {
    if is_character(text) {
        return Some(text.to_owned());
    }
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let key = parts.pop().filter(|key| !key.is_empty())?;
    let mut held = Vec::new();
    for part in parts {
        let name = MODIFIERS
            .into_iter()
            .find(|name| name.eq_ignore_ascii_case(part))?;
        if held.contains(&name) {
            return None;
        }
        held.push(name);
    }
    let key = if key.chars().count() == 1 {
        key.to_uppercase()
    } else {
        key.to_owned()
    };
    if !is_named_key(&key) {
        return None;
    }
    let mut chord: Vec<&str> = MODIFIERS
        .into_iter()
        .filter(|name| held.contains(name))
        .collect();
    chord.push(&key);
    Some(chord.join("+"))
}

impl KeyPress {
    /// The physical key; for a press without one (a macro key) the one a US keyboard has for it.
    fn physical(&self) -> String {
        if !self.code.is_empty() {
            return self.code.clone();
        }
        match self.key.as_str() {
            " " => "Space".to_owned(),
            key if key.len() == 1 && key.is_ascii() && is_named_key(&key.to_uppercase()) => {
                key.to_uppercase()
            }
            key if is_function_key(key) || NAMED.iter().take(19).any(|name| *name == key) => {
                key.to_owned()
            }
            _ => String::new(),
        }
    }

    /// The press as a chord; `None` for a modifier alone and for an unknown key.
    pub fn chord(&self) -> Option<String> {
        let code = self.physical();
        let side = code
            .strip_suffix("Left")
            .or_else(|| code.strip_suffix("Right"));
        let is_modifier =
            side.is_some_and(|name| matches!(name, "Control" | "Alt" | "Shift" | "Meta" | "OS"));
        if code.is_empty() || is_modifier {
            return None;
        }
        let name = code
            .strip_prefix("Key")
            .or_else(|| code.strip_prefix("Digit"));
        let name = name.filter(|name| name.len() == 1).unwrap_or(&code);
        let held = [self.ctrl, self.alt, self.shift, self.meta];
        let mut chord: Vec<&str> = MODIFIERS
            .into_iter()
            .zip(held)
            .filter_map(|(name, is_held)| is_held.then_some(name))
            .collect();
        chord.push(name);
        Some(chord.join("+"))
    }

    fn is_plain(&self) -> bool {
        !self.ctrl && !self.alt && !self.meta
    }

    /// The character a binding may name, such as `*`.
    pub fn character(&self) -> Option<&str> {
        (self.is_plain() && is_character(&self.key)).then_some(self.key.as_str())
    }

    /// The text it types into a list: one character that is no space.
    pub fn typed(&self) -> Option<&str> {
        let types = self.is_plain() && self.key.chars().count() == 1 && self.key != " ";
        types.then_some(self.key.as_str())
    }
}

/// Whether a chord ends with a function key.
pub fn has_function_key(chord: &str) -> bool {
    chord.rsplit('+').next().is_some_and(is_function_key)
}
