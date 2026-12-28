//! Only a file that the screen opened, or a text of its own, stands in a view.
//~ error: a view cannot show this text
//~ not the text of a file that the screen opened
//~ open the file with `cx.open_file(&path)`, or take a text of your own: `open_text("...")`
#![allow(dead_code)]
use fdash_plugin_sdk::screen::{TextView, text_view};
use fdash_plugin_sdk::{OpenFile, open_text};

fn shown(file: &OpenFile) -> TextView {
    text_view(&open_text(file))
}

fn main() {}
