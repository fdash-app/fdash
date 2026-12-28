//! A button that does nothing is not taken for one.
//~ warning: unused `NewButton` that must be used
//~ a button does nothing without `.on_press(...)` or `.does(...)`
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
        ui.button("Save");
    }
}

fn main() {}
