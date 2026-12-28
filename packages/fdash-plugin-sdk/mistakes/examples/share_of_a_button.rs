//! Only rows, columns and details have a size.
//~ error: no method named `shares` found for struct `Button<S>` in the current scope
//~ method not found in `Button<Note>`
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
        ui.button("On").on_press(|this| this.is_on = true).shares(2);
    }
}

fn main() {}
