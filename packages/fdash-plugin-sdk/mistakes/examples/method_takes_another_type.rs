//! A method that wants another type than the field has.
//~ error: type mismatch in function arguments
//~ expected due to this
//~ expected function signature `for<'a> fn(&'a mut Note, String) -> _`
//~    found function signature `fn(&mut Note, bool) -> _`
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
        ui.text_field("Text")
            .value(&self.text)
            .on_change(Self::turn);
    }
}

impl Note {
    fn turn(&mut self, is_on: bool) {
        self.is_on = is_on;
    }
}

fn main() {}
