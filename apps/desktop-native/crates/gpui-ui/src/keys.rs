//! Keys of GPUI as the app model has them.

use fdash_app_model::KeyPress;
use gpui::Keystroke;

/// GPUI tells the key by its name on the layout in use, not its place on the keyboard: a letter's chord follows the
/// layout, where the web app's follows the place.
pub fn press_of(stroke: &Keystroke) -> KeyPress {
    let key = stroke.key.as_str();
    let code = match key {
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "home" => "Home",
        "end" => "End",
        "insert" => "Insert",
        "delete" => "Delete",
        "backspace" => "Backspace",
        "enter" => "Enter",
        "escape" => "Escape",
        "tab" => "Tab",
        "space" => "Space",
        "menu" => "ContextMenu",
        "-" => "Minus",
        "=" => "Equal",
        "[" => "BracketLeft",
        "]" => "BracketRight",
        "\\" => "Backslash",
        ";" => "Semicolon",
        "'" => "Quote",
        "`" => "Backquote",
        "," => "Comma",
        "." => "Period",
        "/" => "Slash",
        _ => "",
    };
    let code = if code.is_empty() {
        code_of(key)
    } else {
        code.to_owned()
    };
    let modifiers = &stroke.modifiers;
    KeyPress {
        code,
        key: stroke.key_char.clone().unwrap_or_else(|| key.to_owned()),
        ctrl: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        meta: modifiers.platform,
    }
}

fn code_of(key: &str) -> String {
    let mut characters = key.chars();
    match (characters.next(), characters.next()) {
        (Some(letter), None) if letter.is_ascii_alphabetic() => {
            format!("Key{}", letter.to_ascii_uppercase())
        }
        (Some(digit), None) if digit.is_ascii_digit() => format!("Digit{digit}"),
        // `f5`
        (Some('f'), Some(_)) => key.to_ascii_uppercase(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::press_of;
    use gpui::Keystroke;

    #[test]
    fn names_keys_as_the_keymap_does() {
        let chord = |text: &'static str| press_of(&Keystroke::parse(text).unwrap()).chord();
        for (stroke, expected) in [
            ("f5", "F5"),
            ("ctrl-shift-a", "Ctrl+Shift+A"),
            ("pagedown", "PageDown"),
            ("alt-1", "Alt+1"),
            ("backspace", "Backspace"),
            ("shift-f10", "Shift+F10"),
        ] {
            assert_eq!(chord(stroke).as_deref(), Some(expected));
        }
        let typed = press_of(&Keystroke::parse("a->á").unwrap());
        assert_eq!(typed.typed(), Some("á"));
    }
}
