//! What is typed to go to a line, and what is said about it.

use super::said::{Said, SaidKey, count, failed, said, said_with, scanning};
use crate::view::LineState;

#[derive(Debug, Default)]
pub(crate) struct LineBar {
    pub text: String,
    /// What was typed is no number.
    is_wrong: bool,
}

/// The number typed; nothing when it is none. Spaces and separators of thousands are let pass.
pub fn typed_line(typed: &str) -> Option<u64> {
    let is_separator = |character: &char| character.is_whitespace() || ".,'".contains(*character);
    let digits: String = typed.chars().filter(|each| !is_separator(each)).collect();
    let is_number = (1..=15).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    let line: u64 = digits.parse().ok().filter(|_| is_number)?;
    Some(line.max(1))
}

impl LineBar {
    /// The line to go to; that nothing usable was typed is said.
    pub(crate) fn line(&mut self) -> Option<u64> {
        let line = typed_line(&self.text);
        self.is_wrong = line.is_none();
        line
    }

    pub(crate) fn end(&mut self) {
        self.is_wrong = false;
    }

    pub(crate) fn outcome(&self, state: &LineState) -> Option<Said> {
        if self.is_wrong {
            return Some(said(SaidKey::TypeNumber));
        }
        match state {
            LineState::Unknown => None,
            LineState::Counting(progress) => Some(scanning(
                *progress,
                SaidKey::CountingLines,
                SaidKey::CountingLinesAt,
            )),
            LineState::Found { lines, .. } => {
                lines.map(|lines| said_with(SaidKey::Lines, [("lines", count(lines))]))
            }
            LineState::Stopped => Some(said(SaidKey::Stopped)),
            LineState::Failed(why) => Some(failed(SaidKey::CountFailed, why)),
        }
    }
}
