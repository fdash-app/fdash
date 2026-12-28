//! Only a `State` can be bound.
//~ error: mismatched types
//~ expected `&State<bool>`, found `&bool`
//~ expected reference `&State<bool>`
//~    found reference `&bool`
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
        ui.checkbox("On").bind(&self.is_on);
    }
}

fn main() {}
