//! Reads elements and rows from JSON the core has checked already: what is missing is as if it were empty.

use fdash_json::Json;

use super::element::{
    Card, Cell, Column, Element, FilterOption, ScreenButton, ScreenField, Table, TableRow, Tone,
};

const NOTHING: Json = Json::Null;

/// A JSON object that answers for every name.
#[derive(Clone, Copy)]
pub(super) struct Reader<'a>(pub &'a Json);

impl<'a> Reader<'a> {
    fn get(self, name: &str) -> Reader<'a> {
        Reader(
            self.0
                .as_object()
                .and_then(|fields| fields.get(name))
                .unwrap_or(&NOTHING),
        )
    }

    fn own_text(self) -> Option<String> {
        self.0
            .as_text()
            .map(|text| text.to_string_lossy().into_owned())
    }

    pub fn some_text(self, name: &str) -> Option<String> {
        self.get(name).own_text()
    }

    pub fn text(self, name: &str) -> String {
        self.some_text(name).unwrap_or_default()
    }

    pub fn is_true(self, name: &str) -> bool {
        *self.get(name).0 == Json::Bool(true)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the contract has whole numbers here"
    )]
    pub fn whole_number(self, name: &str) -> Option<u64> {
        self.get(name)
            .0
            .as_number()
            .map(|number| number.max(0.0) as u64)
    }

    pub fn count(self, name: &str) -> usize {
        self.whole_number(name)
            .and_then(|count| usize::try_from(count).ok())
            .unwrap_or_default()
    }

    pub fn list(self, name: &str) -> impl Iterator<Item = Reader<'a>> + use<'a> {
        let items = match self.get(name).0 {
            Json::List(items) => items.as_slice(),
            _ => &[],
        };
        items.iter().map(Reader)
    }

    pub fn texts(self, name: &str) -> Vec<String> {
        self.list(name).filter_map(Reader::own_text).collect()
    }

    fn is_there(self) -> bool {
        *self.0 != Json::Null
    }
}

fn tone(name: Option<String>) -> Option<Tone> {
    Some(match name?.as_str() {
        "success" => Tone::Success,
        "warning" => Tone::Warning,
        "error" => Tone::Error,
        "quiet" => Tone::Quiet,
        _ => Tone::Info,
    })
}

pub(super) fn element(json: Reader) -> Option<(String, Element)> {
    let children = || json.texts("children");
    let element = match json.text("type").as_str() {
        "screen" => Element::Group {
            children: children(),
        },
        "section" => Element::Section {
            title: json.text("title"),
            children: children(),
            actions: json.texts("actions"),
        },
        "split" => {
            let details = json.get("details");
            Element::Split {
                main: json.texts("main"),
                details: details
                    .is_there()
                    .then(|| (details.text("title"), details.texts("children"))),
                empty: json.some_text("empty"),
            }
        }
        "toolbar" => Element::Toolbar {
            children: children(),
        },
        "footer" => Element::Footer {
            children: children(),
        },
        "dialog" => Element::Dialog {
            title: json.text("title"),
            children: children(),
        },
        "text" => {
            let style = json.text("style");
            Element::Text {
                text: json.text("text"),
                is_quiet: style == "quiet",
                is_strong: style == "strong",
                tone: tone(json.some_text("tone")),
            }
        }
        "banner" => Element::Banner {
            tone: tone(json.some_text("tone")).unwrap_or(Tone::Info),
            text: json.text("text"),
            children: children(),
        },
        "progress" => Element::Progress {
            label: json.text("label"),
            share: share(json),
            can_cancel: json.is_true("cancellable"),
        },
        "button" => Element::Button(button(json)),
        "link" => Element::Link {
            label: json.text("label"),
            url: json.text("url"),
        },
        "textField" => Element::TextField {
            field: field(json),
            value: json.text("value"),
            placeholder: json.some_text("placeholder"),
        },
        "checkbox" => Element::Checkbox {
            field: field(json),
            value: json.is_true("value"),
        },
        "select" => Element::Select {
            field: field(json),
            value: json.text("value"),
            options: json
                .list("options")
                .map(|option| (option.text("key"), option.text("label")))
                .collect(),
        },
        "filter" => Element::Filter {
            label: json.text("label"),
            value: json.text("value"),
            options: json.list("options").map(filter_option).collect(),
        },
        "table" => Element::Table(table(json)),
        "cards" => Element::Cards {
            label: json.text("label"),
            items: json.list("items").map(card).collect(),
        },
        "facts" => Element::Facts {
            items: json
                .list("items")
                .map(|item| (item.text("name"), item.text("value")))
                .collect(),
        },
        _ => Element::Unknown,
    };
    Some((json.some_text("id")?, element))
}

#[expect(clippy::cast_precision_loss, reason = "a share of the work")]
fn share(json: Reader) -> Option<f64> {
    let total = json.whole_number("total").filter(|total| *total > 0)?;
    Some((json.whole_number("done")? as f64 / total as f64).min(1.0))
}

fn button(json: Reader) -> ScreenButton {
    let style = json.text("style");
    ScreenButton {
        label: json.text("label"),
        is_primary: style == "primary",
        is_danger: style == "danger",
        is_disabled: json.is_true("disabled"),
        is_busy: json.is_true("busy"),
        error: json.some_text("error"),
    }
}

fn field(json: Reader) -> ScreenField {
    ScreenField {
        label: json.text("label"),
        info: json.some_text("info"),
        error: json.some_text("error"),
        is_disabled: json.is_true("disabled"),
    }
}

fn filter_option(json: Reader) -> FilterOption {
    FilterOption {
        key: json.text("key"),
        label: json.text("label"),
        count: json.whole_number("count"),
    }
}

fn table(json: Reader) -> Table {
    let empty = json.get("empty");
    let title = empty.own_text().or_else(|| empty.some_text("title"));
    Table {
        label: json.text("label"),
        columns: json.list("columns").map(column).collect(),
        row_count: json.count("rowCount"),
        empty: title.map(|title| (title, empty.texts("children"))),
        follows_cursor: json.is_true("followsCursor"),
    }
}

fn column(json: Reader) -> Column {
    let width = json.text("width");
    Column {
        title: json.text("title"),
        is_number: json.text("kind") == "number",
        is_editable: json.is_true("editable"),
        is_wide: width == "wide",
        fits: width == "fit",
    }
}

pub(super) fn row(json: Reader) -> TableRow {
    TableRow {
        key: json.text("key"),
        cells: json.list("cells").map(cell).collect(),
        is_heading: json.is_true("heading"),
        opens: json.is_true("opens"),
        actions: json
            .list("actions")
            .map(|action| (action.text("id"), button(action)))
            .collect(),
    }
}

/// A text alone is short for a cell with that text.
fn cell(json: Reader) -> Cell {
    if let Some(text) = json.own_text() {
        return Cell {
            text,
            ..Cell::default()
        };
    }
    Cell {
        text: json.text("text"),
        info: json.some_text("info"),
        tone: tone(json.some_text("tone")),
        error: json.some_text("error"),
        was: json.some_text("was"),
    }
}

fn card(json: Reader) -> Card {
    Card {
        key: json.text("key"),
        title: json.text("title"),
        subtitle: json.some_text("subtitle"),
        text: json.some_text("text"),
        is_selected: json.is_true("selected"),
        facts: json.texts("facts"),
    }
}
