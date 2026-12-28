//! Work goes on after the handler, so it takes its own copy.
//~ error: borrowed data escapes outside of method
//~ `self` escapes the method body here
//~ argument requires that `'1` must outlive `'static`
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
        Self::work(async |cx| cx.save_settings::<Value>(&self.text).await.map(drop))
    }
}

fn main() {}
