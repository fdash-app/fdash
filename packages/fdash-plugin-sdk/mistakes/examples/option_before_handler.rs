//! The handler comes first, then options.
//~ error: no method named `primary` found for struct `NewButton<S>` in the current scope
//~ method not found in `NewButton<Note>`
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen};

struct Note {
    text: String,
    is_on: bool,
}

impl Screen for Note {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            text: String::new(),
            is_on: false,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.button("Save")
            .primary()
            .on_press(|this| this.is_on = true);
    }
}

fn main() {}
