//! Work does nothing until the handler answers it.
//~ warning: unused `Work` that must be used
//~ work begins only when the handler answers it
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
        ui.button("Save").on_press(|this| {
            this.save();
        });
    }
}

impl Note {
    fn save(&mut self) -> Work<Self> {
        let text = self.text.clone();
        Self::work(async move |cx| cx.save_settings::<Value>(&text).await.map(drop))
    }
}

fn main() {}
