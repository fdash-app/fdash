//! Nothing of the state leaves `cx.update` but a copy.
//~ error: borrowed data escapes outside of closure
//~ `this` escapes the closure body here
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, Work};
use serde_json::Value;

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
        ui.button("Save").on_press(Self::save);
    }
}

impl Note {
    fn save(&mut self) -> Work<Self> {
        Self::work(async move |cx| {
            let mut text = &String::new();
            cx.update(|this| text = &this.text);
            cx.save_settings::<Value>(text).await.map(drop)
        })
    }
}

fn main() {}
