//! A screen shows nothing.
//~ error: not all trait items implemented, missing: `view`
//~ missing `view` in implementation
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{Cx, Result, Screen};

struct Note {
    text: String,
}

impl Screen for Note {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            text: String::new(),
        })
    }
}

fn main() {}
