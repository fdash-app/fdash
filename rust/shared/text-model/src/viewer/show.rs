//! What is drawn around the lines of a text: what is said of it, and the bar of a large file.

use fdash_contracts::{
    TextBarViewDto, TextEncodingChoiceDto, TextEncodingViewDto, TextFrameDto, TextNoteViewDto,
};

use super::TextViewer;
use super::said::{
    ENCODINGS, Said, SaidKey, count, encoding_name, failed, said, said_with, scanning, size, text,
};
use crate::reader::{TextEncoding, WhyNotRead};
use crate::view::{MOST_COPIED, TopLine, ViewFailure, target_of};

fn unread(why: &WhyNotRead) -> Said {
    match why {
        WhyNotRead::Failed(why) => failed(SaidKey::ReadFailed, why),
        WhyNotRead::TooShort => said(SaidKey::ReadTooShort),
        WhyNotRead::ChangesTooFast => said(SaidKey::ChangesTooFast),
    }
}

fn numbered(line: TopLine) -> Said {
    match line {
        TopLine::Line(line) => said_with(SaidKey::Line, [("line", count(line))]),
        TopLine::Counting(progress) => {
            scanning(progress, SaidKey::CountingLines, SaidKey::CountingLinesAt)
        }
        TopLine::NotCounted => said(SaidKey::LinesNotCounted),
    }
}

fn choice_of(encoding: TextEncoding) -> TextEncodingChoiceDto {
    TextEncodingChoiceDto {
        encoding,
        name: encoding_name(encoding).into(),
    }
}

impl TextViewer {
    pub fn frame(&self) -> TextFrameDto {
        TextFrameDto {
            place: self.place_said(),
            note: self.note(),
            encoding: self.encoding_view(),
            number_columns: self.number_columns() as u64,
            bar: self.bar(),
        }
    }

    fn name_of(&self, position: f64) -> Said {
        let (byte, _) = target_of(position, self.text.start(), self.text.end_of_file());
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a position is from 0 to 1"
        )]
        let percent = (position * 100.0).round() as u64;
        let values = [("percent", count(percent)), ("size", size(byte))];
        said_with(SaidKey::Position, values)
    }

    fn place_said(&self) -> Vec<Said> {
        if !self.view().is_shown() {
            return Vec::new();
        }
        let place = (!self.text.is_small()).then(|| self.name_of(self.text.position(&self.key)));
        let parts = place
            .into_iter()
            .chain(self.view().top_line().map(numbered));
        parts.collect()
    }

    fn note(&self) -> Option<TextNoteViewDto> {
        let failure = self.view().failure().map(|failure| match failure {
            ViewFailure::Changed => said(SaidKey::Changed),
            ViewFailure::NotRead(why) => unread(why),
        });
        let failure = failure.or_else(|| self.follow.reason().map(unread));
        let is_failure = failure.is_some();
        let other = || self.follow.news().or(self.news).or_else(|| self.remark());
        let said = failure.or_else(|| other().map(|key| self.remarked(key)))?;
        Some(TextNoteViewDto { said, is_failure })
    }

    fn remarked(&self, key: SaidKey) -> Said {
        match key {
            SaidKey::TooMuchToCopy => said_with(key, [("most", size(MOST_COPIED))]),
            SaidKey::NotUtf8 => said_with(
                key,
                [("encoding", text(encoding_name(self.text.encoding())))],
            ),
            key => said(key),
        }
    }

    /// The choice of the encoding, where the user may want another one: not for UTF-8 without a broken byte, nor for one
    /// that a mark names. Once the user chose one it stays.
    fn encoding_view(&self) -> Option<TextEncodingViewDto> {
        let is_chosen = self.text.chosen_encoding().is_some();
        let is_unsure = self.view().is_shown()
            && (self.text.is_guessed() || self.text.is_binary() || self.view().has_broken());
        (is_chosen || is_unsure || self.is_encoding_open).then(|| TextEncodingViewDto {
            encoding: self.text.encoding(),
            chosen: self.text.chosen_encoding(),
            choices: ENCODINGS.map(choice_of).into(),
        })
    }

    /// What is to be known of the way the text is shown.
    fn remark(&self) -> Option<SaidKey> {
        if !self.view().is_shown() {
            None
        } else if self.text.is_binary() {
            Some(SaidKey::Binary)
        } else if self.text.is_guessed() {
            Some(SaidKey::NotUtf8)
        } else {
            self.view().has_broken().then_some(SaidKey::Broken)
        }
    }

    fn bar(&self) -> Option<TextBarViewDto> {
        let is_large = self.view().is_shown() && !self.text.is_small();
        let held = self.view().held();
        is_large.then(|| TextBarViewDto {
            position: held.unwrap_or_else(|| self.text.position(&self.key)),
            label: held.map(|position| self.name_of(position)),
        })
    }
}
