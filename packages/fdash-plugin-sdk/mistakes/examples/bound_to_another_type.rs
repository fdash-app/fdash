//! The type of the state is that of the field.
//~ error: mismatched types
//~ expected `&State<bool>`, found `&State<String>`
//~ expected reference `&State<bool>`
//~    found reference `&State<String>`
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State};

struct Note {
    text: String,
    wanted: State<String>,
}

impl Screen for Note {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            text: String::new(),
            wanted: State::default(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.checkbox("On").bind(&self.wanted);
    }
}

fn main() {}
