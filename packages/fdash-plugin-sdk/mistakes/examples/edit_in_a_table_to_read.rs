//! Cells are edited in an `editable_table`.
//~ error: no method named `on_edit` found for struct `Column<'_, '_, Note, String, &String, ToRead>` in the current scope
//~ method not found in `Column<'_, '_, Note, String, &String, ToRead>`
//~ the method was found for `Column<'_, '_, S, Item, Shown, ToEdit<S, Item>>`
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen};

struct Note {
    text: String,
    names: Vec<String>,
}

impl Screen for Note {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            text: String::new(),
            names: vec![],
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.table("Names", &self.names, |name| name)
            .columns(|columns| {
                columns
                    .column("Name", |name| name)
                    .on_edit(|name, typed| *name = typed);
            });
    }
}

fn main() {}
