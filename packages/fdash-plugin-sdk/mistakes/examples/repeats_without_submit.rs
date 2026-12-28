//! A held Enter needs something to do again and again.
//~ error: no method named `repeats` found for struct `Field<Find, Text, Bound>` in the current scope
//~ method not found in `Field<Find, Text, Bound>`
//~ the method was found for `fdash_plugin_sdk::screen::Field<S, screen::ui::kinds::Text, Submitted<How>>`
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State};

struct Find {
    wanted: State<String>,
}

impl Screen for Find {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            wanted: State::default(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text_field("Find").bind(&self.wanted).repeats();
    }
}

fn main() {}
