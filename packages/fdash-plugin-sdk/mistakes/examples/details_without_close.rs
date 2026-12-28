//! The user has to find the way back.
//~ error: no method named `shares` found for struct `NewDetails<S>` in the current scope
//~ method not found in `NewDetails<Note>`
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
        ui.row(|row| {
            row.details("On", &self.text, |ui| {
                ui.text(&self.text);
            })
            .shares(1);
        });
    }
}

fn main() {}
