//! A key that is held must not answer a question or delete again and again.
//~ error: no method named `confirm` found for struct `screen::ui::button::HeldButton<S>` in the current scope
//~ method not found in `screen::ui::button::HeldButton<Note>`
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
        ui.button("Delete")
            .on_press(|this| this.text.clear())
            .repeats()
            .confirm("Delete it?");
    }
}

fn main() {}
