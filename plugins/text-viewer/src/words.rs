//! Numbers as the user writes and reads them, and names.
use fdash_plugin_sdk::TextEncoding;

const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];

/// "3.9 MiB"; one decimal below ten, as in the lists of fdash.
pub fn size(bytes: u64) -> String {
    let steps = std::iter::successors(Some(bytes), |value| Some(value / 1024));
    let unit = steps.take_while(|value| *value >= 1024).count();
    let unit = unit.min(UNITS.len() - 1);
    let name = UNITS.get(unit).copied().unwrap_or_default();
    let divisor = 1_u128 << (10 * unit);
    let bytes = u128::from(bytes);
    let tenths = (bytes * 10 + divisor / 2) / divisor;
    if unit == 0 || tenths >= 100 {
        let whole = u64::try_from((bytes + divisor / 2) / divisor);
        return format!("{} {name}", count(whole.unwrap_or(u64::MAX)));
    }
    match tenths % 10 {
        0 => format!("{} {name}", tenths / 10),
        tenth => format!("{}.{tenth} {name}", tenths / 10),
    }
}

pub const fn encoding(encoding: TextEncoding) -> &'static str {
    match encoding {
        TextEncoding::Utf8 => "UTF-8",
        TextEncoding::Utf16le => "UTF-16 LE",
        TextEncoding::Utf16be => "UTF-16 BE",
        TextEncoding::Windows1250 => "Windows-1250",
        TextEncoding::Iso88592 => "ISO-8859-2",
        TextEncoding::Windows1252 => "Windows-1252",
    }
}

/// "150,000".
pub fn count(number: u64) -> String {
    let digits = number.to_string();
    let mut said = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            said.push(',');
        }
        said.push(digit);
    }
    said
}

/// The number typed; nothing when it is none. Spaces and separators of thousands are let pass.
pub fn typed_line(typed: &str) -> Option<u64> {
    let is_separator = |character: &char| character.is_whitespace() || ".,'".contains(*character);
    let digits: String = typed.chars().filter(|each| !is_separator(each)).collect();
    let is_number = (1..=15).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    let line: u64 = digits.parse().ok().filter(|_| is_number)?;
    Some(line.max(1))
}

/// "Searching…", or "Searching, 40 %" once that is known.
pub fn doing(what: &str, percent: Option<u8>) -> String {
    percent.map_or_else(
        || format!("{what}…"),
        |percent| format!("{what}, {percent} %"),
    )
}
