//! Numbers in fields and in cells: every digit is shown, and a cell with more to say is still one of a number.
use serde_json::json;

use super::page::{hear, heard, shown};
use crate::screen::testing::{Options, open_screen};
use crate::screen::{Area, Cell, Cx, Result, Screen, Tone};

#[test]
fn a_field_shows_every_digit_and_gives_it_back() {
    let mut screen = shown(|_, ui| {
        ui.number_field("Id")
            .value(9_007_199_254_740_993_u64)
            .on_change(|_, id| hear(id.to_string()));
        ui.number_field("Share").value(0.1_f32).on_change(|_, _| ());
        ui.number_field("None").value(f64::NAN).on_change(|_, _| ());
    });
    let value = |name: &str| screen.element("textField", name)["value"].clone();
    assert_eq!(value("Id"), "9007199254740993");
    assert_eq!(value("Share"), "0.1");
    assert_eq!(value("None"), "");
    screen.enter("Id", "9007199254740995");
    assert_eq!(heard(), ["9007199254740995"]);
}

struct Rated {
    rows: Vec<(String, u32)>,
}

impl Screen for Rated {
    async fn open(_: Cx<Self>) -> Result<Self> {
        let rows = [("Dune", 10), ("Emma", 9), ("Ulysses", 0)];
        let rows = rows.map(|(name, stars)| (name.to_owned(), stars)).into();
        Ok(Self { rows })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.editable_table("Books", &self.rows, |row| &row.0, |this| &mut this.rows)
            .columns(|columns| {
                columns
                    .column("Stars", |(_, stars)| {
                        let is_low = *stars == 0;
                        let cell = Cell::number(*stars).info("of 10");
                        let cell = if is_low {
                            cell.tone(Tone::Warning)
                        } else {
                            cell
                        };
                        cell.error(is_low.then_some("Rate it"))
                    })
                    .sort()
                    .on_edit(|row, stars| row.1 = stars)
                    .max(10);
            });
    }
}

#[test]
fn a_cell_with_a_number_and_more_is_edited_and_sorted_as_a_number() {
    let mut screen = open_screen::<Rated>(Options::default());
    let column = screen.element("table", "Books")["columns"][0].clone();
    assert_eq!(
        column,
        json!({
            "key": "Stars", "title": "Stars", "kind": "number", "sortable": true, "editable": true, "min": 0, "max": 10,
            "required": true,
        })
    );
    let table = screen.id("table", "Books");
    screen.send(
        [json!({ "type": "sort", "id": table, "column": "Stars", "descending": false })],
        30,
    );
    let mut books = screen.table("Books");
    let keys: Vec<_> = books.rows().iter().map(|row| row["key"].clone()).collect();
    assert_eq!(keys, ["Ulysses", "Emma", "Dune"]);
    assert_eq!(
        books.row("Ulysses")["cells"][0],
        json!({ "text": "0", "info": "of 10", "tone": "warning", "error": "Rate it" })
    );
    books.edit("Ulysses", "Stars", "11");
    assert_eq!(books.row("Ulysses")["cells"][0]["error"], "At most 10");
    books.edit("Ulysses", "Stars", "7");
    assert_eq!(
        books.row("Ulysses")["cells"][0],
        json!({ "text": "7", "info": "of 10" })
    );
}
