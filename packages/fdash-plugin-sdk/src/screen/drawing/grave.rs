//! Which buttons nobody steps with, as they ask first or are dangerous.
use serde_json::Value;

use super::{Drawing, text};

fn is_grave(button: &Value) -> bool {
    button.get("confirm").is_some() || text(button, "style") == "danger"
}

fn actions(row: &Value) -> impl Iterator<Item = &Value> {
    let actions = row.get("actions").and_then(Value::as_array);
    actions.into_iter().flatten()
}

impl Drawing {
    /// A press of such a button; also of one of a row that is not known here.
    pub fn is_grave(&self, press: &Value) -> bool {
        let id = text(press, "id");
        let Some(row) = press.get("row") else {
            return self.element(id).is_some_and(|button| is_grave(button));
        };
        let rows = self.rows_of(id).map(|shown| shown.rows.as_slice());
        let mut rows = rows.unwrap_or_default().iter();
        let row = rows.find(|one| one.get("key") == Some(row));
        let mut actions = row.into_iter().flat_map(|row| actions(row));
        let action = actions.find(|one| one.get("id") == press.get("action"));
        action.is_none_or(is_grave)
    }

    /// The ids of all of them in what the user interface has, those in rows with the name of the button.
    pub fn grave_presses(&self) -> Vec<(&str, Option<&str>)> {
        let mut all = vec![];
        for (id, element) in self.elements() {
            if text(element, "type") == "button" && is_grave(element) {
                all.push((id, None));
            }
            let rows = self.rows_of(id).map(|shown| shown.rows.as_slice());
            for row in rows.unwrap_or_default() {
                let grave = actions(row).filter(|action| is_grave(action));
                all.extend(grave.map(|action| (id, Some(text(action, "id")))));
            }
        }
        all
    }
}
