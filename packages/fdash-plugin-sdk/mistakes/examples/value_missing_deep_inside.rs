//! The message names the field, not what is around it.
//~ error: the field does not say what it shows
//~ write `.value(...)` before it
//~ or `.bind(&self.state)`, and no handler, where nothing is decided
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen};

struct Note {
    text: String,
}

impl Screen for Note {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            text: String::new(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.row(|row| {
            row.column(|side| {
                side.text_field("Text")
                    .on_change(|this, typed| this.text = typed);
            });
        });
    }
}

fn main() {}
