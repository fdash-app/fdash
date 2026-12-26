//! Checks values of a page that may be any JSON (`packages/contracts/src/plugins/checked-json.ts`).

use fdash_contracts::{
    CHECKED_JSON_MAX_DEPTH, PAGE_DATA_MAX_BYTES, TASK_INPUT_MAX_BYTES, VIEW_STATE_MAX_BYTES,
};
use fdash_json::Json;

/// The value, or why it is refused, as a sentence.
pub type CheckedJson = Result<Json, String>;

pub fn check_view_state(state: Json) -> CheckedJson {
    check(state, VIEW_STATE_MAX_BYTES, "The view state")
}

pub(super) fn check_task_input(input: Json) -> CheckedJson {
    check(input, TASK_INPUT_MAX_BYTES, "The task's input")
}

pub(super) fn check_page_data(value: Json) -> CheckedJson {
    check(value, PAGE_DATA_MAX_BYTES, "The value")
}

fn check(value: Json, max_bytes: u64, name: &str) -> CheckedJson {
    if is_deeper(&value, CHECKED_JSON_MAX_DEPTH) {
        return Err(format!(
            "{name} is nested more than {CHECKED_JSON_MAX_DEPTH} levels deep"
        ));
    }
    let bytes = u64::try_from(value.to_text().len()).unwrap_or(u64::MAX);
    if bytes > max_bytes {
        return Err(format!("{name} has more than {max_bytes} bytes"));
    }
    Ok(value)
}

/// Whether more than `levels` lists and objects are inside each other. It goes no deeper than that itself.
fn is_deeper(value: &Json, levels: u64) -> bool {
    let is_deeper_inside = |child: &Json| {
        levels
            .checked_sub(1)
            .is_none_or(|levels| is_deeper(child, levels))
    };
    match value {
        Json::List(items) => levels == 0 || items.iter().any(is_deeper_inside),
        Json::Object(object) => {
            levels == 0 || object.iter().any(|(_, child)| is_deeper_inside(child))
        }
        _ => false,
    }
}
