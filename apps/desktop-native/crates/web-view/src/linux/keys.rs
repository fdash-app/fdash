//! Keys as WPE wants them: the X11 number of the sign and of the key. GPUI hands on neither, only names, so the number of
//! the key is that of an American keyboard (`KeyboardEvent.code` is wrong on others, `key` is right).

pub struct Known {
    pub sign: u32,
    pub code: u32,
    /// The number on Windows, by which the app names its keys. 0 when it is none of those it may want.
    pub windows: u16,
}

/// Name in GPUI, sign, key, number on Windows.
const NAMED: [(&str, u32, u32, u16); 31] = [
    ("escape", 0xff1b, 9, 0x1b),
    ("backspace", 0xff08, 22, 0x08),
    ("tab", 0xff09, 23, 0x09),
    ("enter", 0xff0d, 36, 0x0d),
    ("space", 0x20, 65, 0x20),
    ("alt", 0xffe9, 64, 0x12),
    ("control", 0xffe3, 37, 0x11),
    ("shift", 0xffe1, 50, 0x10),
    ("home", 0xff50, 110, 0x24),
    ("left", 0xff51, 113, 0x25),
    ("up", 0xff52, 111, 0x26),
    ("right", 0xff53, 114, 0x27),
    ("down", 0xff54, 116, 0x28),
    ("pageup", 0xff55, 112, 0x21),
    ("pagedown", 0xff56, 117, 0x22),
    ("end", 0xff57, 115, 0x23),
    ("insert", 0xff63, 118, 0x2d),
    ("delete", 0xffff, 119, 0x2e),
    ("menu", 0xff67, 135, 0x5d),
    ("f1", 0xffbe, 67, 0x70),
    ("f2", 0xffbf, 68, 0x71),
    ("f3", 0xffc0, 69, 0x72),
    ("f4", 0xffc1, 70, 0x73),
    ("f5", 0xffc2, 71, 0x74),
    ("f6", 0xffc3, 72, 0x75),
    ("f7", 0xffc4, 73, 0x76),
    ("f8", 0xffc5, 74, 0x77),
    ("f9", 0xffc6, 75, 0x78),
    ("f10", 0xffc7, 76, 0x79),
    ("f11", 0xffc8, 95, 0x7a),
    ("f12", 0xffc9, 96, 0x7b),
];

/// The rows of an American keyboard, each with the number of its first key.
const ROWS: [(&str, u32); 4] = [
    ("1234567890-=", 10),
    ("qwertyuiop[]", 24),
    ("asdfghjkl;'`", 38),
    ("zxcvbnm,./", 52),
];

pub fn of(name: &str, sign: Option<&str>, is_shift: bool) -> Known {
    if let Some((_, sign, code, windows)) = NAMED.iter().find(|(known, ..)| *known == name) {
        // Shift+Tab has a sign of its own.
        let sign = if name == "tab" && is_shift {
            0xfe20
        } else {
            *sign
        };
        return Known {
            sign,
            code: *code,
            windows: *windows,
        };
    }
    let code = ROWS.iter().find_map(|(row, first)| {
        let place = row.find(name).filter(|_| name.len() == 1)?;
        Some(first + u32::try_from(place).ok()?)
    });
    let typed = sign.unwrap_or(name).chars().next().map_or(0, u32::from);
    Known {
        // The signs of Latin 1 are their own numbers, all others lie above this one.
        sign: if typed < 0x100 {
            typed
        } else {
            typed | 0x0100_0000
        },
        code: code.unwrap_or(0),
        windows: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::of;

    #[test]
    fn signs_and_keys_have_their_numbers() {
        assert_eq!(
            (of("a", Some("a"), false).sign, of("a", None, false).code),
            (0x61, 38)
        );
        assert_eq!(of("r", Some("ř"), false).sign, 0x0100_0159);
        assert_eq!(
            (of("tab", None, true).sign, of("f10", None, false).windows),
            (0xfe20, 0x79)
        );
    }
}
