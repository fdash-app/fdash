//! Inside, the parts are written with what the closure gets.
//~ error: cannot borrow `*ui` as mutable because previous closure requires unique access
//~ second borrow occurs here
//~ error: closure requires unique access to `*ui` but it is already borrowed
//~ closure construction occurs here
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
            row.column(|side| {
                side.text(&self.text);
                ui.text("outer");
            });
        });
    }
}

fn main() {}
