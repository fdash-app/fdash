//! `decisions/`: questions with one answer.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where something is wrong"
)]

mod support;

use fdash_contracts::{
    Contract as _, Json, ScreenColumn, ScreenElementSplitShare, ScreenRow, Wire as _,
};
use fdash_screen_model::arrange::{TableParts, details_border, fitting, shortcut_of, table_room};
use fdash_screen_model::{
    Id, RowClick, TablePlace, TableShape, TableStep, after_edit, pasted_cells, row_click,
    table_step,
};
use support::{Look, after, file, number, object, press};

fn place(json: &Json) -> TablePlace {
    TablePlace {
        at: json.get("at").whole(),
        column: json.get("column").whole().try_into().unwrap(),
    }
}

fn editable(columns: &Json) -> Vec<bool> {
    let columns = columns.items().iter();
    columns.map(|one| one.get("editable").is_true()).collect()
}

fn yes(is_so: bool) -> Option<Json> {
    is_so.then_some(Json::Bool(true))
}

fn step_json(step: Option<TableStep>) -> Json {
    let named = |name: &str, more: Vec<(&'static str, Option<Json>)>| {
        object([vec![("do", Some(Json::from(name)))], more].concat())
    };
    let Some(step) = step else {
        return Json::Null;
    };
    match step {
        TableStep::Move { to, extends } => named(
            "move",
            vec![
                ("at", Some(number(to.at.try_into().unwrap()))),
                ("column", Some(number(to.column))),
                ("extends", yes(extends)),
            ],
        ),
        TableStep::Open => named("open", vec![]),
        TableStep::Tick {
            is_selected,
            goes_on,
        } => named(
            "tick",
            vec![
                ("selected", Some(Json::Bool(is_selected))),
                ("goesOn", yes(goes_on)),
            ],
        ),
        TableStep::All { is_selected } => {
            named("all", vec![("selected", Some(Json::Bool(is_selected)))])
        }
        TableStep::Fill => named("fill", vec![]),
        TableStep::Clipboard => named("clipboard", vec![]),
        TableStep::Fold { is_collapsed } => {
            named("fold", vec![("collapsed", Some(Json::Bool(is_collapsed)))])
        }
        TableStep::Edit { text, composes } => named(
            "edit",
            vec![("text", text.map(Json::from)), ("composes", yes(composes))],
        ),
        TableStep::Menu => named("menu", vec![]),
        TableStep::Show => named("show", vec![]),
    }
}

#[test]
fn what_keys_do_in_a_table() {
    let keys = file("decisions/table-keys.json");
    for case in keys.get("cases").items() {
        let shape = case.get("shape");
        let get = |name: &str| shape.at(name).unwrap_or_else(|| keys.get("base").get(name));
        let row = get("row");
        let row = (*row != Json::Null).then(|| ScreenRow::parse(row.clone()).unwrap());
        let shape = TableShape {
            row_count: get("rowCount").whole(),
            columns: editable(get("columns")),
            page_rows: get("pageRows").whole(),
            cursor: place(get("cursor")),
            row: row.as_ref(),
            selects_rows: get("selectsRows").is_true(),
            has_selected: get("hasSelected").is_true(),
        };
        let step = step_json(table_step(&press(case.get("press")), &shape));
        assert_eq!(step, *case.get("step"), "{}", case.get("what").text());
    }
}

#[test]
fn where_the_cursor_stands_after_an_edit() {
    let cases = file("decisions/after-edit.json");
    for case in cases.get("cases").items() {
        let place = |name: &str| match case.get(name).items() {
            [at, column] => TablePlace {
                at: at.whole(),
                column: column.whole().try_into().unwrap(),
            },
            other => panic!("{other:?} is no place"),
        };
        let shape = TableShape {
            row_count: cases.get("rowCount").whole(),
            columns: editable(cases.get("columns")),
            page_rows: 1,
            cursor: place("from"),
            row: None,
            selects_rows: false,
            has_selected: false,
        };
        let now = after_edit(after(case.get("how")), &shape);
        assert_eq!(now, place("to"), "{}", case.to_text());
    }
}

#[test]
fn a_click_on_a_row() {
    for case in file("decisions/clicks.json").get("cases").items() {
        let keys = case.get("keys");
        let is_fine = case.get("input").text() == "fine";
        let click = row_click(
            is_fine,
            keys.get("ctrl").is_true(),
            keys.get("shift").is_true(),
        );
        let name = match click {
            RowClick::Nothing => "nothing",
            RowClick::Only => "only",
            RowClick::Toggle => "toggle",
            RowClick::Range => "range",
        };
        assert_eq!(name, case.get("click").text(), "{}", case.to_text());
    }
}

#[test]
fn shortcuts_of_a_screen() {
    for case in file("decisions/shortcuts.json").get("cases").items() {
        let shortcut = shortcut_of(&press(case.get("press")), case.get("typing").is_true());
        let shortcut = shortcut.map_or(Json::Null, |shortcut| Json::from(shortcut.as_str()));
        assert_eq!(shortcut, *case.get("shortcut"), "{}", case.to_text());
    }
}

#[test]
fn what_is_pasted() {
    let columns = ["a", "b", "c"].map(|key| {
        let column = object([
            ("key", Some(Json::from(key))),
            ("title", Some(Json::from(key))),
        ]);
        ScreenColumn::parse(column).unwrap()
    });
    for case in file("decisions/pasted.json").get("cases").items() {
        let row = object([
            ("key", Some(Json::from("r"))),
            ("cells", Some(Json::List(vec![]))),
            ("selected", Some(Json::Bool(case.get("selected").is_true()))),
        ]);
        let row = ScreenRow::parse(row).unwrap();
        let column = case.get("column").whole().try_into().unwrap();
        let text = case.get("text").text();
        let paste = pasted_cells(&Id::from("t"), &text, &row, &columns, column);
        let paste = paste.map_or(Json::Null, |paste| {
            let message = paste.message(1, 1).to_json();
            object(
                ["columns", "lines", "everySelected"].map(|name| (name, message.at(name).cloned())),
            )
        });
        assert_eq!(paste, *case.get("paste"), "{}", case.get("what").text());
    }
}

#[test]
fn which_buttons_stand_in_a_bar() {
    let cases = file("decisions/fitting.json");
    let [gap, menu] = ["gap", "menu"].map(|name| cases.get(name).as_number().unwrap());
    for case in cases.get("cases").items() {
        let widths = case.get("widths").items().iter();
        let widths: Vec<f64> = widths.map(|width| width.as_number().unwrap()).collect();
        let list = |name: &str| {
            let places = case.get(name).items().iter();
            places
                .map(|at| usize::try_from(at.whole()).unwrap())
                .collect()
        };
        let room = case.get("room").as_number().unwrap();
        let shown = fitting(&widths, room, (gap, menu), &list("always"));
        assert_eq!(shown, list("shown"), "{}", case.get("what").text());
    }
}

#[test]
fn the_columns_of_a_table() {
    let cases = file("decisions/columns.json");
    let columns = cases.get("columns").items().iter();
    let columns: Vec<_> = columns
        .map(|one| ScreenColumn::parse(one.clone()).unwrap())
        .collect();
    for case in cases.get("cases").items() {
        let width = case.get("width").as_number();
        let room = table_room(&columns, width, TableParts::default());
        let away = case.get("away").fields();
        assert_eq!(room.away.len(), away.len(), "{}", case.get("what").text());
        for (column, way) in away {
            let now = room.away.get(&column).map(|way| way.as_str());
            assert_eq!(
                now,
                Some(way.text().as_str()),
                "{}",
                case.get("what").text()
            );
        }
    }
    // Each has its least width from 320 to 1,600 px, and none comes back with less room.
    let parts = TableParts {
        ticks: true,
        actions: true,
        pictures: true,
    };
    let mut before = 0;
    for px in (320..=1_600).step_by(10) {
        let width = f64::from(px) / 16.0;
        let room = table_room(&columns, Some(width), parts);
        assert_eq!(room.least.len() + room.away.len(), columns.len());
        assert!(room.least.contains(&columns[0].key));
        let sum: f64 = room.least.values().sum();
        assert!(room.least.len() == 1 || sum <= width - 11.75, "{px} px");
        assert!(room.least.len() >= before, "{px} px");
        before = room.least.len();
    }
    assert_eq!(before, columns.len());
}

#[test]
fn where_the_border_to_the_details_stands() {
    for case in file("decisions/border.json").get("cases").items() {
        let share = case.at("share").map(Look::text);
        let share = share.and_then(|share| ScreenElementSplitShare::from_text(&share));
        let moved = case.get("moved").as_number();
        let border = details_border(case.get("width").as_number().unwrap(), share, moved);
        for (name, percent) in [
            ("ratio", border.ratio),
            ("min", border.min),
            ("max", border.max),
        ] {
            let rounded = (percent * 10.0).round() / 10.0;
            assert_eq!(
                Some(rounded),
                case.get(name).as_number(),
                "{}",
                case.get("what").text()
            );
        }
    }
}
