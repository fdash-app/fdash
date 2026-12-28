//! The handler of a field gets the value.
//~ error: closure is expected to take 2 arguments, but it takes 1 argument
//~ expected closure that takes 2 arguments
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
        ui.text_field("Text")
            .value(&self.text)
            .on_change(|this| this.is_on = true);
    }
}

fn main() {}
