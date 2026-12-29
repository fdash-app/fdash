//! A line is too low for a field, which goes into a bar.
//~ error: no method named `text_field` found for mutable reference `&mut fdash_plugin_sdk::screen::Line<Note>` in the current scope
//~ method not found in `&mut fdash_plugin_sdk::screen::Line<Note>`
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State};

struct Note {
    text: State<String>,
}

impl Screen for Note {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            text: State::new(String::new()),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.line(|line| {
            line.text("Your note");
            line.text_field("Note").bind(&self.text);
        });
    }
}

fn main() {}
