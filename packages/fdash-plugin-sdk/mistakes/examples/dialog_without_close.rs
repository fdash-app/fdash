//! A dialog that the user cannot close.
//~ warning: unused `NewPanel` that must be used
//~ the user cannot close it without `.on_close(...)`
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
        ui.dialog("Sure?", |ui| {
            ui.text(&self.text);
        });
    }
}

fn main() {}
