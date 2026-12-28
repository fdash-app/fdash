//! What is done with a view of a text does nothing until the handler answers it.
//~ warning: unused `KeyAct` that must be used
//~ nothing happens until a button has it with `.does(...)`, the handler answers it, or work has `.await?` after it
#![allow(dead_code)]
use fdash_plugin_sdk::open_text;
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, TextView, text_view};

struct Notes {
    view: TextView,
}

impl Screen for Notes {
    async fn open(_: Cx<Self>) -> Result<Self> {
        let view = text_view(&open_text("Milk"));
        Ok(Self { view })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text_view("Notes", &self.view);
        ui.button("End").on_press(|this| {
            this.view.go_to_end();
        });
    }
}

fn main() {}
