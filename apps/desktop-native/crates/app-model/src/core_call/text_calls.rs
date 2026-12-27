//! The options of the texts.

use fdash_contracts::{
    FormValueDto, Json, PluginSettingsPatchDto, PluginSettingsResponseDto, Wire as _,
};

use super::CoreReply;
use crate::text::{TextOption, TextOptions};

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
