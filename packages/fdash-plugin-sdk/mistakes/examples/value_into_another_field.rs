//! The value goes into a field of another type.
//~ error: mismatched types
//~ expected `String`, found `bool`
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
        ui.checkbox("On")
            .value(self.is_on)
            .on_change(|this, is_on| this.text = is_on);
    }
}

fn main() {}
