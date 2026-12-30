//! The screen without fdash.
use fdash_plugin_sdk::screen::testing::{Opened, Options, Room, file, open_screen};
use serde_json::{Value, json};

use crate::editor::TextEditor;

const SHORTCUTS: [&str; 7] = [
    "save",
    "find",
    "previous",
    "matchCase",
    "replace",
    "line",
    "wrap",
];

fn options() -> Options {
    let path = file("media", ["note.txt"]).path;
    let options = Options::default().content(&path, "one\ntwo\n").file(&path);
    options.shortcuts(SHORTCUTS)
}

fn opened(options: Options) -> Opened<TextEditor> {
    open_screen(options)
}

fn edit(screen: &Opened<TextEditor>) -> Value {
    screen.element("textEdit", "note.txt")
}

#[track_caller]
fn says(screen: &Opened<TextEditor>, text: &str) {
    let texts = screen.texts();
    assert!(texts.iter().any(|one| one == text), "{text} in {texts:#?}");
}

/// What the screen did with the text, without the reading of it.
fn acts(screen: &Opened<TextEditor>) -> Vec<Value> {
    let calls = screen
        .calls()
        .iter()
        .filter(|call| call["name"] == "textView");
    calls.map(|call| call["act"].clone()).collect()
}

#[test]
fn the_header_has_the_name_and_what_saves_and_takes_back() {
    let screen = opened(options());
    says(&screen, "note.txt");
    for (label, show) in [
        ("Save", "always"),
        ("Undo", "always"),
        ("Redo", "always"),
        ("Find", "always"),
        ("Go to line", "never"),
        ("Find and replace", "never"),
        ("Change to UTF-8", "never"),
    ] {
        assert_eq!(screen.element("button", label)["show"], show, "{label}");
    }
    assert_eq!(screen.element("checkbox", "Wrap")["show"], "never");
}

#[test]
fn the_text_is_saved_without_the_preview_and_never_read_for_it() {
    let mut screen = opened(options());
    screen.shortcut("save");
    screen.press("Save");
    screen.press("Undo");
    screen.press("Redo");
    screen.press("Change to UTF-8");
    let directly = json!({ "do": "save", "directly": true });
    let acts = acts(&screen);
    assert_eq!(acts[..2], [directly.clone(), directly]);
    let rest: Vec<_> = acts[2..].iter().map(|act| act["do"].clone()).collect();
    assert_eq!(rest, ["undo", "redo", "toUtf8"]);
    assert!(screen.calls().iter().all(|call| call["name"] != "read"));
}

#[test]
fn the_line_below_says_the_encoding_the_line_ends_and_whether_it_is_saved() {
    let mut screen = opened(options());
    screen.see_edit("note.txt", json!({}));
    says(&screen, "UTF-8 · LF");
    says(&screen, "Saved");
    let news = json!({ "isChanged": true, "encoding": "windows-1250", "lineEnd": "crlf" });
    screen.see_edit("note.txt", news);
    says(&screen, "Windows-1250 · CRLF");
    says(&screen, "Changed");
    screen.see_edit("note.txt", json!({ "isChanged": true, "isSaving": true }));
    says(&screen, "Saving…");
    screen.see_edit("note.txt", json!({ "hasMixedLineEnds": true }));
    says(&screen, "UTF-8 · LF (mixed)");
    screen.see_edit("note.txt", json!({ "state": "tooLarge" }));
    let texts = screen.texts();
    assert!(
        !texts.iter().any(|one| one == "Saved" || one == "Changed"),
        "{texts:#?}"
    );
}

#[test]
fn a_text_is_searched_only_while_the_row_is_open() {
    for room in [Room::Wide, Room::Narrow] {
        let mut screen = opened(options().room(room));
        screen.press("Find");
        screen.enter("Find", "o");
        screen.shortcut("matchCase");
        assert_eq!(
            edit(&screen)["search"],
            json!({ "text": "o", "matchCase": true })
        );
        screen.see_edit("note.txt", json!({ "search": { "state": "notFound" } }));
        says(&screen, "Not found");
        screen.dismiss("Find");
        assert_eq!(edit(&screen).get("search"), None);
    }
}

#[test]
fn matches_are_replaced_from_a_second_row_that_a_switch_opens() {
    for room in [Room::Wide, Room::Narrow] {
        let mut screen = opened(options().room(room));
        screen.press("Find");
        screen.enter("Find", "o");
        assert_eq!(screen.element("button", "⇄")["name"], "Show replace");
        assert_eq!(edit(&screen)["search"], json!({ "text": "o" }));
        screen.press("⇄");
        assert_eq!(
            edit(&screen)["search"],
            json!({ "text": "o", "replacement": "" })
        );
        screen.enter("Replace with", "0");
        assert_eq!(edit(&screen)["search"]["replacement"], "0");
        screen.press("Replace");
        screen.submit("Replace with");
        screen.press("Replace all");
        let done: Vec<_> = acts(&screen).iter().map(|act| act["do"].clone()).collect();
        assert_eq!(done, ["replace", "replace", "replaceAll"]);
        screen.see_edit("note.txt", json!({ "replaced": 1200 }));
        says(&screen, "Replaced 1,200.");
        screen.press("⇄");
        assert_eq!(edit(&screen)["search"], json!({ "text": "o" }));
    }
}

#[test]
fn its_keys_open_the_search_with_the_second_row_and_the_keys_of_the_search_without() {
    let mut screen = opened(options());
    screen.shortcut("replace");
    assert_eq!(
        edit(&screen)["search"],
        json!({ "text": "", "replacement": "" })
    );
    screen.enter("Find", "o");
    screen.enter("Replace with", "0");
    screen.shortcut("replace");
    assert_eq!(edit(&screen)["search"], json!({ "text": "o" }));
    screen.shortcut("replace");
    assert_eq!(edit(&screen)["search"]["replacement"], "0");
    screen.dismiss("Find");
    screen.shortcut("find");
    assert_eq!(edit(&screen)["search"], json!({ "text": "o" }));
}

#[test]
fn a_line_behind_the_end_is_said_and_the_row_stays() {
    let mut screen = opened(options().on_call(|call| {
        (call["act"]["do"] == "goToLine").then(|| Ok(json!({ "line": 2, "lines": 2 })))
    }));
    screen.shortcut("line");
    screen.enter("Go to line", "9000");
    screen.press("Go");
    says(&screen, "The file has 2 lines.");
    screen.enter("Go to line", "two");
    screen.submit("Go to line");
    says(&screen, "Type the number of a line.");
}

#[test]
fn how_the_lines_wrap_is_remembered() {
    let mut screen = opened(options());
    assert_eq!(edit(&screen)["wrap"], true);
    screen.shortcut("wrap");
    screen.pass(1000);
    let again = opened(options().remembered(screen.remembered()));
    assert_ne!(edit(&again)["wrap"], true);
}
