//! Asynchronous code goes into `Self::work`.
//~ error: a handler answers nothing, work or an act of a view, not `{async closure body@handler_is_async.rs}`
//~ answers `{async closure body@handler_is_async.rs}`
//~ end it with `;` when there is nothing to wait for
//~ answer `Self::work(async move |cx| ...)` for what takes time, and `Self::refuse("why")` for what does not count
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
        ui.button("Save").on_press(async |this| this.is_on = true);
    }
}

fn main() {}
