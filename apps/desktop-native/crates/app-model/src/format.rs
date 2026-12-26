//! Sizes and times as text.

use fdash_text_model::Sizes;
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

impl Formats {
    pub fn size(&self, bytes: u64) -> String {
        self.sizes().size(bytes)
    }

    pub const fn sizes(&self) -> Sizes {
        Sizes {
            is_binary: self.is_binary,
        }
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
