//! The answers with the content of a file, and the options of the texts.

use fdash_contracts::{
    FormValueDto, Json, PluginSettingsPatchDto, PluginSettingsResponseDto, Wire as _,
};

use super::{ContentHead, CoreCall, CoreFailure, CoreReply};
use crate::image::PictureBytes;
use crate::text::{ContentAnswer, Reading as TextReading, ScanProgress, TextOption, TextOptions};

const WORD_WRAP: &str = "wordWrap";
const LINE_NUMBERS: &str = "lineNumbers";

pub(super) fn option_patch(option: TextOption, is_on: bool) -> Json {
    let value = (option.as_str(), Some(FormValueDto::Bool(is_on)));
    let values = [value].into_iter().collect();
    PluginSettingsPatchDto { values }.to_json()
}

pub(super) fn options_of(answer: PluginSettingsResponseDto) -> CoreReply {
    let is_on = |name: &str, usually: bool| match answer.values.get(name) {
        Some(FormValueDto::Bool(is_on)) => *is_on,
        _ => usually,
    };
    let usual = TextOptions::default();
    CoreReply::TextOptions {
        revision: answer.revision,
        options: TextOptions {
            word_wrap: is_on(WORD_WRAP, usual.word_wrap),
            line_numbers: is_on(LINE_NUMBERS, usual.line_numbers),
        },
    }
}

/// Content while it comes.
#[derive(Debug)]
pub(super) enum Reading {
    Text(TextReading),
    Picture(ContentHead, Vec<u8>),
}

impl Reading {
    pub fn of(call: &CoreCall, head: ContentHead) -> Self {
        match call {
            CoreCall::Range { from, to, .. } => Self::Text(TextReading::range(*from, *to, head)),
            CoreCall::Scan(ask) => Self::Text(TextReading::scan(&ask.question, head)),
            _ => Self::Picture(head, Vec::new()),
        }
    }

    pub fn take(&mut self, bytes: &[u8]) -> Option<ScanProgress> {
        match self {
            Self::Text(reading) => reading.take(bytes),
            Self::Picture(_, picture) => {
                picture.extend_from_slice(bytes);
                None
            }
        }
    }

    pub fn end(self) -> Result<CoreReply, CoreFailure> {
        match self {
            Self::Text(reading) => Ok(match reading.end()? {
                ContentAnswer::Range(answer) => CoreReply::Range(answer),
                ContentAnswer::Scan(answer) => CoreReply::Scan(answer),
            }),
            Self::Picture(head, picture) if head.status == 200 => {
                Ok(CoreReply::ImagePicture(PictureBytes(picture.into())))
            }
            Self::Picture(head, refused) => Err(head.refusal(&refused)),
        }
    }
}
