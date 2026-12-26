//! Sizes and counts as text.

/// How sizes are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// `KiB` of 1024 bytes, else `kB` of 1000.
    pub is_binary: bool,
}

const BINARY: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
const DECIMAL: [&str; 6] = ["B", "kB", "MB", "GB", "TB", "PB"];

impl Sizes {
    #[expect(clippy::cast_precision_loss, reason = "shown with three digits")]
    pub fn size(self, bytes: u64) -> String {
        let (base, units) = if self.is_binary {
            (1024.0, BINARY)
        } else {
            (1000.0, DECIMAL)
        };
        let mut value = bytes as f64;
        let mut unit = "B";
        for next in units.into_iter().skip(1) {
            if value < base {
                break;
            }
            value /= base;
            unit = next;
        }
        if unit != "B" && value < 10.0 {
            let tenths = (value * 10.0).round() / 10.0;
            return format!("{tenths} {unit}");
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positive, and below the base or a number of bytes"
        )]
        let whole = value.round() as u64;
        format!("{} {unit}", count(whole))
    }
}

/// A number with its thousands apart: `1,234`.
pub fn count(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.char_indices() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
