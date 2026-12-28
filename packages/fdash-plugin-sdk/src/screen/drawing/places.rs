//! Where a message belongs in a drawing.
use serde_json::Value;

use super::Drawing;
use crate::screen::session::Place;

/// A property that is a text; empty when it is none.
pub(crate) fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// What would be lost when it did not count, so the user has to hear of it.
pub(crate) fn is_input(kind: &str) -> bool {
    matches!(
        kind,
        "change" | "submit" | "press" | "edit" | "paste" | "open"
    )
}

/// The text the user would lose when a message does not count. A choice is none: the message has only its key.
pub(crate) fn typed_in<'a>(message: &'a Value, drawing: Option<&Drawing>) -> &'a str {
    let element = drawing.and_then(|drawing| drawing.element(text(message, "id")));
    let is_choice = element.is_some_and(|one| matches!(text(one, "type"), "select" | "filter"));
    match text(message, "type") {
        _ if is_choice => "",
        "change" | "edit" => text(message, "value"),
        _ => "",
    }
}

/// Where the handler of a message belongs, when the reason why it fails can stand there.
pub(crate) fn place_of(message: &Value, drawing: &Drawing) -> Option<Place> {
    let owned = |name: &str| message.get(name).and_then(Value::as_str).map(str::to_owned);
    let id = text(message, "id");
    let place = |in_row: Option<&str>, is_button| Place {
        id: id.to_owned(),
        row: in_row.and_then(|_| owned("row")),
        in_row: in_row.and_then(owned),
        is_button,
        is_enter: text(message, "type") == "submit",
    };
    match text(message, "type") {
        "press" if message.get("row").is_some() => Some(place(Some("action"), true)),
        "edit" => Some(place(Some("column"), false)),
        _ => match text(drawing.element(id)?, "type") {
            "button" => Some(place(None, true)),
            "textField" | "checkbox" | "select" => Some(place(None, false)),
            _ => None,
        },
    }
}
