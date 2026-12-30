//! What an undo takes back at once: a word with the blanks behind it, a line end, a paste, a composed letter. It follows from the
//! changes alone, not from the clock, so that it is the same for every keyboard and in every test.

use std::ops::Range;

use crate::letters::LINE_FEED;

/// The change that the next one may go on from.
#[derive(Debug, Clone)]
struct Last {
    group: u64,
    /// Where the cursor was after it.
    end: usize,
    is_blank: bool,
    is_deletion: bool,
    composition: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Groups {
    newest: u64,
    last: Option<Last>,
}

/// One change of the text, in units of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Change<'a> {
    pub(crate) start: usize,
    pub(crate) went: &'a [u16],
    pub(crate) came: &'a [u16],
    pub(crate) composition: Option<u64>,
}

impl Groups {
    /// `newest`: the highest number that a step has already.
    pub(crate) const fn new(newest: u64) -> Self {
        Self { newest, last: None }
    }

    /// A group for a change that stands alone. The next one begins another.
    pub(crate) const fn alone(&mut self) -> u64 {
        self.last = None;
        self.newest += 1;
        self.newest
    }

    /// What is typed next does not go on from what was typed before.
    pub(crate) fn end(&mut self) {
        self.last = None;
    }

    pub(crate) fn of(&mut self, change: Change<'_>) -> u64 {
        let Change {
            start,
            went,
            came,
            composition,
        } = change;
        // The one letter that came or went; nothing for a paste, a replacement and the like.
        let letter = match (went, came) {
            ([], letter) | (letter, []) => Some(letter).filter(|letter| is_one(letter)),
            _ => None,
        };
        let is_deletion = came.is_empty();
        let is_blank = letter.is_some_and(is_blank);
        let is_line_end = letter == Some(&[LINE_FEED]);
        let touched: Range<usize> = start..start + went.len();
        let goes_on = |last: &Last| {
            let is_same_composition = composition.is_some() && composition == last.composition;
            // Languages without blanks compose one word after the other.
            let is_next_composition = composition.is_some() && last.composition.is_some();
            let begins_word = is_next_composition || (last.is_blank && !is_blank);
            // A deletion goes on to the left from where the last one ended, or to the right.
            let is_beside = last.end == touched.start || last.end == touched.end;
            let is_typing = letter.is_some() && last.is_deletion == is_deletion && is_beside;
            is_same_composition || (is_typing && !begins_word && !is_line_end)
        };
        let group = match &self.last {
            Some(last) if goes_on(last) => last.group,
            _ => self.alone(),
        };
        self.last = (letter.is_some() || composition.is_some()).then_some(Last {
            group,
            end: start + came.len(),
            is_blank,
            is_deletion,
            composition,
        });
        group
    }
}

fn is_one(units: &[u16]) -> bool {
    let mut letters = char::decode_utf16(units.iter().copied());
    letters.next().is_some() && letters.next().is_none()
}

fn is_blank(letter: &[u16]) -> bool {
    let mut letters = char::decode_utf16(letter.iter().copied());
    letters.all(|letter| letter.is_ok_and(char::is_whitespace))
}
