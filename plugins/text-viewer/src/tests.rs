//! The screen without fdash.
use fdash_plugin_sdk::screen::Error;
use fdash_plugin_sdk::screen::testing::{Opened, Options, Room, file, open_screen};
use serde_json::{Value, json};

use crate::viewer::TextViewer;
use fdash_text_parts::words;

const SHORTCUTS: [&str; 7] = [
    "find",
    "previous",
    "matchCase",
    "line",
    "wrap",
    "numbers",
    "follow",
];

fn options() -> Options {
    let path = file("media", ["log.txt"]).path;
    let options = Options::default().content(&path, "one\ntwo\n").file(&path);
    options.shortcuts(SHORTCUTS)
}

fn opened(options: Options) -> Opened<TextViewer> {
    open_screen(options)
}

fn view(screen: &Opened<TextViewer>) -> Value {
    screen.element("textView", "log.txt")
}

#[track_caller]
fn says(screen: &Opened<TextViewer>, text: &str) {
    let texts = screen.texts();
    assert!(texts.iter().any(|one| one == text), "{text} in {texts:#?}");
}

#[test]
fn it_says_how_large_the_text_is_and_its_encoding() {
    let mut screen = opened(options());
    screen.see_text("log.txt", json!({ "size": 4_100_000 }));
    says(&screen, "3.9 MiB · UTF-8");
    screen.see_text("log.txt", json!({ "size": 8, "encoding": "windows-1252" }));
    says(&screen, "8 B · Windows-1252");
    screen.see_text("log.txt", json!({ "size": 8, "encoding": "iso-8859-2" }));
    says(&screen, "8 B · ISO-8859-2");
    let guessed = json!({ "size": 8, "encoding": "windows-1252", "hasGuessedEncoding": true });
    screen.see_text("log.txt", guessed);
    says(&screen, "8 B · Windows-1252 (guessed)");
}

#[test]
fn the_header_has_the_name_and_what_is_used_most() {
    let screen = opened(options());
    let header = screen.element("screen", "")["header"].clone();
    assert!(header.is_string(), "{header}");
    says(&screen, "log.txt");
    for (kind, label, show) in [
        ("button", "Find", "always"),
        ("button", "Go to", "always"),
        ("checkbox", "Wrap", "never"),
        ("checkbox", "Follow", "never"),
        ("checkbox", "Numbers", "never"),
        ("select", "Encoding", "never"),
    ] {
        assert_eq!(screen.element(kind, label)["show"], show, "{label}");
    }
}

#[test]
fn a_button_opens_its_row_and_closes_it() {
    let mut screen = opened(options());
    let is_open =
        |screen: &Opened<TextViewer>, label| screen.element("button", label)["open"] == true;
    screen.press("Find");
    assert!(is_open(&screen, "Find") && !is_open(&screen, "Go to"));
    screen.press("Go to");
    assert!(!is_open(&screen, "Find") && is_open(&screen, "Go to"));
    assert_eq!(last_focus(&screen), "line");
    screen.press("Go to");
    assert!(!is_open(&screen, "Go to"));
    assert_eq!(last_focus(&screen), "text");
}

#[test]
fn the_encoding_belongs_to_the_tab() {
    let mut screen = opened(options());
    assert_eq!(view(&screen)["encoding"], "automatic");
    screen.enter("Encoding", "windows-1250");
    assert_eq!(view(&screen)["encoding"], "windows-1250");
    screen.pass(1000);
    let again = opened(options().state(screen.state()));
    assert_eq!(view(&again)["encoding"], "windows-1250");
}

#[test]
fn the_look_is_remembered_and_the_rest_belongs_to_the_tab() {
    let mut screen = opened(options());
    assert_eq!(view(&screen)["wrap"], true);
    screen.shortcut("wrap");
    screen.shortcut("numbers");
    screen.shortcut("follow");
    screen.shortcut("find");
    screen.enter("Find", "two");
    let shown = view(&screen);
    assert_eq!(shown["lineNumbers"], true);
    assert_eq!(shown["follow"], true);
    let (state, look) = (screen.state(), screen.remembered());
    assert_eq!(
        Value::Object(look.clone()),
        json!({ "wrap": false, "numbers": true })
    );

    let again = opened(options().state(state).remembered(look));
    let shown = view(&again);
    assert_ne!(shown["wrap"], true);
    assert_eq!(shown["lineNumbers"], true);
    assert_eq!(shown["search"]["text"], "two");
}

/// Up to 0.13.1 the tab of a text kept only its place, `{ "byte": 40 }`.
#[test]
fn a_tab_of_the_viewer_before_it_opens_as_a_new_one() {
    let screen = opened(options().state(Some(json!({ "byte": 40 }))));
    let shown = view(&screen);
    assert_eq!(
        (&shown["wrap"], &shown["search"]),
        (&json!(true), &Value::Null)
    );
    assert_ne!(shown["follow"], true);
}

#[test]
fn long_lines_break_where_the_settings_say() {
    let screen = opened(options());
    assert_eq!(view(&screen).get("breakLinesAfter"), None);
    let mut screen = opened(options().setting("breakLinesAfter", "16"));
    assert_eq!(view(&screen)["breakLinesAfter"], 16 * 1024);
    screen.change_setting("breakLinesAfter", "2");
    assert_eq!(view(&screen)["breakLinesAfter"], 2 * 1024);
    // Settings that cannot be read keep no text from opening.
    let screen = opened(options().setting("breakLinesAfter", 16));
    assert_eq!(view(&screen).get("breakLinesAfter"), None);
}

#[test]
fn a_text_is_searched_only_while_the_row_is_open() {
    let mut screen = opened(options());
    screen.press("Find");
    screen.enter("Find", "o");
    screen.shortcut("matchCase");
    assert_eq!(
        view(&screen)["search"],
        json!({ "text": "o", "matchCase": true })
    );
    screen.dismiss("Find");
    assert_eq!(view(&screen).get("search"), None);
    screen.press("Find");
    assert_eq!(view(&screen)["search"]["text"], "o");
}

#[test]
fn what_came_of_the_search_is_said_in_any_room() {
    let outcomes = [
        (json!({ "state": "waiting" }), "Press Enter to search"),
        (json!({ "state": "searching" }), "Searching…"),
        (
            json!({ "state": "searching", "percent": 40 }),
            "Searching, 40 %",
        ),
        (json!({ "state": "found" }), "Found"),
        (json!({ "state": "found", "percent": 7 }), "Counting, 7 %"),
        (
            json!({ "state": "found", "isUncounted": true }),
            "Found, not counted",
        ),
        (json!({ "state": "found", "count": 1500 }), "1,500 found"),
        (
            json!({ "state": "found", "count": 1500, "number": 3 }),
            "3 of 1,500",
        ),
        (json!({ "state": "notFound" }), "Not found"),
        (json!({ "state": "stopped" }), "Stopped"),
        (
            json!({ "state": "failed", "reason": "Gone" }),
            "Could not search: Gone",
        ),
    ];
    for room in [Room::Wide, Room::Narrow] {
        let mut screen = opened(options().room(room));
        screen.press("Find");
        for (search, said) in &outcomes {
            screen.see_text("log.txt", json!({ "search": search }));
            says(&screen, said);
        }
    }
}

#[track_caller]
fn last_focus(screen: &Opened<TextViewer>) -> &Value {
    let focused = screen.calls().iter().rev();
    let mut focused = focused.filter(|call| call["name"] == "focus");
    &focused.next().unwrap()["field"]
}

#[test]
fn a_row_takes_the_focus_and_gives_it_to_the_text() {
    let mut screen = opened(options());
    screen.press("Find");
    assert_eq!(last_focus(&screen), "find");
    screen.dismiss("Find");
    assert_eq!(last_focus(&screen), "text");
    screen.shortcut("line");
    assert_eq!(last_focus(&screen), "line");
}

#[test]
fn a_line_is_gone_to_and_the_row_closes() {
    let mut screen = opened(options());
    screen.shortcut("line");
    screen.enter("Go to line", "1 200");
    screen.submit("Go to line");
    assert_eq!(last_focus(&screen), "text");
    assert!(!screen.texts().contains(&"Go".to_owned()));
}

#[test]
fn a_line_behind_the_end_is_said_and_the_row_stays() {
    // The harness finds every line.
    let mut screen = opened(options().on_call(|call| {
        (call["act"]["do"] == "goToLine").then(|| Ok(json!({ "line": 150_000, "lines": 150_000 })))
    }));
    screen.press("Go to");
    screen.enter("Go to line", "900000");
    screen.press("Go");
    says(&screen, "The file has 150,000 lines.");
    screen.see_text("log.txt", json!({ "counting": { "percent": 40 } }));
    says(&screen, "Counting lines, 40 %");
    screen.press("Stop");
}

#[test]
fn it_is_said_that_the_way_to_a_line_was_stopped() {
    let mut screen = opened(options().on_call(|call| {
        (call["act"]["do"] == "goToLine")
            .then(|| Err(Error::new("The view went elsewhere").with_code("CANCELLED")))
    }));
    screen.press("Go to");
    screen.enter("Go to line", "900000");
    screen.press("Go");
    says(&screen, "Stopped");
    screen.press("Go to");
    screen.press("Go to");
    assert!(!screen.texts().contains(&"Stopped".to_owned()));
}

#[test]
fn what_is_no_line_is_refused_where_it_was_typed() {
    let mut screen = opened(options());
    screen.press("Go to");
    screen.enter("Go to line", "two");
    screen.submit("Go to line");
    says(&screen, "Type the number of a line.");
}

#[test]
fn numbers_read_as_in_the_lists() {
    let sizes = [
        (0, "0 B"),
        (1023, "1,023 B"),
        (1024, "1 KiB"),
        (1536, "1.5 KiB"),
        (10_239, "10 KiB"),
        (20 * 1024 * 1024, "20 MiB"),
        (u64::MAX, "16,384 PiB"),
    ];
    for (bytes, said) in sizes {
        assert_eq!(words::size(bytes), said);
    }
    let counts = [
        (0, "0"),
        (999, "999"),
        (1000, "1,000"),
        (1_234_567, "1,234,567"),
    ];
    for (number, said) in counts {
        assert_eq!(words::count(number), said);
    }
    let typed = [
        ("0", Some(1)),
        (" 120 000 ", Some(120_000)),
        ("1.234,5'6", Some(123_456)),
        ("-3", None),
        ("", None),
        ("1234567890123456", None),
    ];
    for (typed, line) in typed {
        assert_eq!(words::typed_line(typed), line, "{typed}");
    }
}
