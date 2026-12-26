//! Sizes, counts and times as text.

use jiff::Timestamp;
use jiff::tz::TimeZone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateStyle {
    /// `2026-12-20 09:15`
    Iso,
    /// `20/12/2026, 09:15`
    DayFirst,
}

#[derive(Debug, Clone)]
pub struct Formats {
    pub is_binary: bool,
    pub dates: DateStyle,
    pub zone: TimeZone,
}

const BINARY: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
const DECIMAL: [&str; 6] = ["B", "kB", "MB", "GB", "TB", "PB"];

impl Formats {
    #[expect(clippy::cast_precision_loss, reason = "shown with three digits")]
    pub fn size(&self, bytes: u64) -> String {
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

    pub fn date(&self, ms: i64) -> String {
        let Ok(instant) = Timestamp::from_millisecond(ms) else {
            return String::new();
        };
        let pattern = match self.dates {
            DateStyle::Iso => "%Y-%m-%d %H:%M",
            DateStyle::DayFirst => "%d/%m/%Y, %H:%M",
        };
        let zoned = instant.to_zoned(self.zone.clone());
        zoned.strftime(pattern).to_string()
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
