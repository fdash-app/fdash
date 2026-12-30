//! The line ends of a file, which the text shows as line feeds.

use fdash_text_model::Charset;

use crate::encode::encode;
use crate::letters::{LINE_FEED, Letters};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnd {
    #[default]
    LineFeed,
    ReturnAndLineFeed,
    Return,
}

/// How often each kind is in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct LineEnds {
    line_feeds: usize,
    both: usize,
    returns: usize,
}

impl LineEnd {
    pub(crate) const fn characters(self) -> &'static [char] {
        match self {
            Self::LineFeed => &['\n'],
            Self::ReturnAndLineFeed => &['\r', '\n'],
            Self::Return => &['\r'],
        }
    }

    /// Which one some bytes are.
    pub(crate) fn of(bytes: &[u8], charset: &Charset) -> Option<Self> {
        let is = |end: &Self| {
            let mut own = Vec::new();
            for character in end.characters() {
                encode(*character, charset, &mut own);
            }
            own == bytes
        };
        [Self::LineFeed, Self::ReturnAndLineFeed, Self::Return]
            .into_iter()
            .find(is)
    }
}

impl LineEnds {
    /// `text` are the bytes of the letters, without a mark.
    pub(crate) fn count(letters: &Letters, text: &[u8], charset: &Charset) -> Self {
        let mut ends = Self::default();
        let units = letters.units();
        for (unit, byte, bytes) in letters.iter() {
            if units.get(unit) != Some(&LINE_FEED) {
                continue;
            }
            let own = text.get(byte..byte + bytes).unwrap_or_default();
            match LineEnd::of(own, charset) {
                Some(LineEnd::LineFeed) => ends.line_feeds += 1,
                Some(LineEnd::ReturnAndLineFeed) => ends.both += 1,
                Some(LineEnd::Return) => ends.returns += 1,
                None => {}
            }
        }
        ends
    }

    /// The one most lines have; a line feed in a file without any.
    pub(crate) fn most(self) -> LineEnd {
        if self.both > self.line_feeds && self.both >= self.returns {
            LineEnd::ReturnAndLineFeed
        } else if self.returns > self.line_feeds {
            LineEnd::Return
        } else {
            LineEnd::LineFeed
        }
    }

    pub(crate) fn is_mixed(self) -> bool {
        let kinds = [self.line_feeds, self.both, self.returns];
        kinds.iter().filter(|count| **count > 0).count() > 1
    }
}
