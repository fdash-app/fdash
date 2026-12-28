//! Cells that the user edits, one or many at once.
use serde_json::json;

use super::page::heard;
use super::rows::{Songs, say, songs};
use crate::screen::testing::Opened;

fn cells(screen: &mut Opened<Songs>, column: &str) -> Vec<String> {
    let table = screen.table("Songs");
    (0..4).map(|key| table.cell(key, column)).collect()
}

#[test]
fn a_paste_passes_over_headings_and_what_cannot_be_edited_and_is_told_once() {
    let mut screen = songs(true, false, Some(1));
    let locked = screen.table("Songs").row("1");
    assert_eq!(
        locked["cells"][0],
        json!({ "text": "Beta", "readOnly": true })
    );
    let lines = json!([["A", "1"], ["B", "2"], ["C", "3", "x"], ["D"], ["too many"]]);
    let columns = ["Title", "Year", "Key"];
    say(
        &mut screen,
        json!({ "type": "paste", "row": "0", "columns": columns, "lines": lines }),
    );
    assert_eq!(cells(&mut screen, "Title"), ["A", "Beta", "C", "D"]);
    assert_eq!(cells(&mut screen, "Year"), ["1", "2", "3", "2003"]);
    assert_eq!(heard(), ["edited 0 1 2 3"]);
}

#[test]
fn a_cell_that_is_refused_says_so_at_its_place() {
    let mut screen = songs(false, false, None);
    let lines = json!([["bad"], ["B"], ["C"]]);
    say(
        &mut screen,
        json!({ "type": "paste", "row": "0", "columns": ["Title"], "lines": lines }),
    );
    let refused = json!({ "text": "Alpha", "error": "Not this one", "refused": true });
    assert_eq!(screen.table("Songs").row("0")["cells"][0], refused);
    let lines = json!([["1"], ["x"]]);
    say(
        &mut screen,
        json!({ "type": "paste", "row": "0", "columns": ["Year"], "lines": lines }),
    );
    assert_eq!(
        screen.table("Songs").row("1")["cells"][1]["error"],
        "Not a number"
    );
    assert_eq!(heard(), ["edited 1 2", "edited 0"]);
}

#[test]
fn every_selected_row_gets_one_value() {
    let mut screen = songs(true, false, None);
    screen.table("Songs").select("group:old", true);
    let lines = json!([["1999"]]);
    say(
        &mut screen,
        json!({ "type": "paste", "row": "2", "columns": ["Year"], "lines": lines, "everySelected": true }),
    );
    assert_eq!(cells(&mut screen, "Year"), ["2000", "2001", "1999", "1999"]);
    assert_eq!(heard(), ["select 2 3", "edited 2 3"]);
}

#[test]
fn one_edited_cell_is_told_as_well() {
    let mut screen = songs(false, false, None);
    screen.table("Songs").edit(1, "Title", "B");
    screen.table("Songs").edit(1, "Title", "bad");
    assert_eq!(heard(), ["edited 1"]);
}
