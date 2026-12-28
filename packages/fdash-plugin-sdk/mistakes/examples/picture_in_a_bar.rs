//! A bar holds buttons and fields only.
//~ error: no method named `image` found for mutable reference `&mut Bar<Note>` in the current scope
//~ method not found in `&mut Bar<Note>`
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Picture, Result, Screen};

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
        ui.bar(|bar| {
            bar.text(&self.text);
            bar.image(Picture::asset("logo.svg"), "Logo");
        });
    }
}

fn main() {}
