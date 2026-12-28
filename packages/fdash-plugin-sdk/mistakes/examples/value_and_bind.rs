//! A field is bound or has a value, not both.
//~ error: no method named `bind` found for struct `NewValue<S, K>` in the current scope
//~ method not found in `NewValue<Note, screen::ui::kinds::Text>`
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
        ui.text_field("Text").value(&self.text).bind(&self.wanted);
    }
}

fn main() {}
