//! The rows under the header that search a text and go to a line of it.
use fdash_plugin_sdk::screen::{Area, Bar, FieldKind, KeyAct, Screen, State, TextSearch, Work};
use serde::{Deserialize, Serialize};

use crate::words;

/// The row that is open under the header.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Row {
    Find,
    Line,
}

/// What a row does beside its field, and what came of it.
pub struct Outcome<'a, S> {
    pub said: String,
    /// The work goes on, and `stop` ends it.
    pub goes_on: bool,
    pub stop: Option<&'a dyn Fn() -> KeyAct>,
    pub close: fn(&mut S) -> Work<S>,
}

/// The row with the field `find`; its shortcuts are `find`, `previous` and `matchCase`.
pub fn find_row<S: Screen>(
    ui: &mut Area<S>,
    text: &State<String>,
    match_case: &State<bool>,
    next: impl Fn() -> KeyAct,
    previous: impl Fn() -> KeyAct,
    outcome: Outcome<'_, S>,
) {
    let close = outcome.close;
    ui.panel("Find", |ui| {
        ui.bar(|bar| {
            bar.key("find")
                .text_field("Find")
                .bind(text)
                .kind(FieldKind::Search)
                .shortcut("find")
                .does(next())
                .repeats();
            bar.menu(S::menu(|menu| {
                menu.button("↑")
                    .does(previous())
                    .repeats()
                    .name("Previous")
                    .show(fdash_plugin_sdk::screen::Show::Always)
                    .shortcut("previous");
                menu.button("↓")
                    .does(next())
                    .repeats()
                    .name("Next")
                    .show(fdash_plugin_sdk::screen::Show::Always);
                menu.checkbox("Match case")
                    .bind(match_case)
                    .shortcut("matchCase");
            }));
            said_in(bar, &outcome);
        });
        said_below(ui, &outcome);
    })
    .on_close(close);
}

/// The row with the field `line`, whose shortcut is `line`; `go` goes to the typed one.
pub fn line_row<S: Screen>(
    ui: &mut Area<S>,
    text: &State<String>,
    go: fn(&mut S) -> Work<S>,
    outcome: Outcome<'_, S>,
) {
    let close = outcome.close;
    ui.panel("Go to line", |ui| {
        ui.bar(|bar| {
            bar.key("line")
                .text_field("Go to line")
                .bind(text)
                .shortcut("line")
                .on_submit(go);
            bar.button("Go").on_press(go);
            said_in(bar, &outcome);
        });
        said_below(ui, &outcome);
    })
    .on_close(close);
}

/// What came of a row, in its bar where there is room.
fn said_in<S: Screen>(bar: &mut Bar<S>, outcome: &Outcome<'_, S>) {
    bar.by_room(
        |bar| {
            bar.text(outcome.said.clone()).announce();
            if let Some(stop) = outcome.stop.filter(|_| outcome.goes_on) {
                bar.button("Stop").does(stop());
            }
        },
        |_| {},
    );
}

/// Else on a line of its own, which is always there, so that the text does not jump.
fn said_below<S: Screen>(ui: &mut Area<S>, outcome: &Outcome<'_, S>) {
    ui.by_room(
        |_| {},
        |ui| {
            ui.line(|line| {
                line.text(outcome.said.clone()).announce();
                if let Some(stop) = outcome.stop.filter(|_| outcome.goes_on) {
                    line.button("Stop").does(stop());
                }
            });
        },
    );
}

/// What came of a search, in words.
pub fn found(search: Option<TextSearch>) -> String {
    match search {
        None => String::new(),
        Some(TextSearch::Waiting) => "Press Enter to search".into(),
        Some(TextSearch::Searching { percent }) => words::doing("Searching", percent),
        Some(TextSearch::Found {
            number: Some(number),
            count: Some(count),
            ..
        }) => format!("{} of {}", words::count(number), words::count(count)),
        Some(TextSearch::Found {
            count: Some(count), ..
        }) => format!("{} found", words::count(count)),
        Some(TextSearch::Found {
            is_uncounted: true, ..
        }) => "Found, not counted".into(),
        Some(TextSearch::Found { percent, .. }) => {
            percent.map_or("Found".into(), |_| words::doing("Counting", percent))
        }
        Some(TextSearch::NotFound) => "Not found".into(),
        Some(TextSearch::Stopped) => "Stopped".into(),
        Some(TextSearch::Failed { reason }) => format!("Could not search: {reason}"),
    }
}
