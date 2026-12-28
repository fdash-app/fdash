//! The same with a method.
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
        ui.text_field("Text").on_change(Self::rename);
    }
}

impl Note {
    fn rename(&mut self, text: String) {
        self.text = text;
    }
}

fn main() {}
