//! A handler answers nothing or work.
//~ error: a handler answers nothing, work or an act of a view, not `usize`
//~ answers `usize`
//~ end it with `;` when there is nothing to wait for
//~ answer `Self::work(async move |cx| ...)` for what takes time, and `Self::refuse("why")` for what does not count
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
        ui.button("Save").on_press(|this| this.text.len());
    }
}

fn main() {}
