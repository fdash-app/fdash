//! Views of texts: what a screen says of them, hears of them and does with them.
use serde_json::{Value, json};

use crate::screen::testing::{Opened, Options, file, open_screen};
use crate::screen::{
    Area, Cx, OpenScreenFile, Result, Screen, State, TextSearch, TextView, Work, text_view,
};
use crate::{OwnText, Text, TextEncoding, open_text};

struct Log {
    file: OpenScreenFile,
    text: Text<OpenScreenFile>,
    view: TextView,
    follow: State<bool>,
    said: String,
}

impl Screen for Log {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let file = cx.open_file(&file("media", ["log.txt"]).path).await?;
        let text = open_text(&file);
        Ok(Self {
            view: text_view(&text),
            text,
            file,
            follow: State::new(true),
            said: String::new(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.key("log")
            .text_view("Log", &self.view)
            .break_lines_after(16 * 1024)
            .follow(&self.follow);
        let text = &self.text;
        let flags = [text.is_binary(), text.has_broken(), text.is_small()];
        ui.text(format!("{:?} {:?} {flags:?}", text.encoding(), text.size()));
        let (place, problem) = (self.view.place(), self.view.problem());
        ui.text(format!("{place:?} {problem:?}"));
        let (search, selection) = (self.view.search(), self.view.selection());
        ui.text(format!("{search:?} {selection:?}"));
        ui.text(format!("{:?}", self.view.counting()));
        ui.text(self.said.clone());
        ui.button("Close").on_press(|this| this.file.close());
        ui.button("Go").on_press(Self::go);
        ui.button("Next").does(self.view.find_next());
        ui.button("Back").on_press(|this| this.view.find_previous());
        ui.button("Line 0").on_press(|this| this.view.go_to_line(0));
        ui.button("Far")
            .on_press(|this| this.view.select(0..1 << 53));
    }
}

impl Log {
    fn go(&mut self) -> Work<Self> {
        let view = self.view.clone();
        Self::work(async move |cx| {
            cx.focus("log").await?;
            view.go_to(3).await?;
            let there = view.go_to_line(7).await?;
            cx.update(|this| this.said = format!("{there:?}"));
            Ok(())
        })
    }
}

fn log() -> Opened<Log> {
    let path = file("media", ["log.txt"]).path;
    open_screen(Options::default().content(&path, "one\ntwo\n"))
}

#[track_caller]
fn says(screen: &Opened<impl Screen>, text: &str) {
    let texts = screen.texts();
    assert!(texts.iter().any(|one| one == text), "{text} in {texts:#?}");
}

#[test]
fn it_names_the_file_until_the_plugin_closes_it() {
    let mut screen = log();
    let element = screen.element("textView", "Log");
    let path = json!({ "rootId": "media", "segments": ["log.txt"] });
    assert_eq!(element["source"], json!({ "from": "file", "path": path }));
    assert_eq!(element["breakLinesAfter"], 16 * 1024);
    assert_eq!(
        (&element["key"], &element["follow"]),
        (&json!("log"), &json!(true))
    );
    screen.press("Close");
    let source = screen.element("textView", "Log")["source"].clone();
    assert_eq!(
        source,
        json!({ "from": "file", "path": path, "closed": true })
    );
}

/// A text that the plugin reads as UTF-16, whatever its bytes say.
struct Chosen {
    text: Text<OpenScreenFile>,
    view: TextView,
    lines: String,
}

impl Screen for Chosen {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let file = cx.open_file(&file("media", ["log.txt"]).path).await?;
        let text = open_text(&file).read_as(TextEncoding::Utf16le);
        Ok(Self {
            view: text_view(&text),
            text,
            lines: String::new(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text_view("Log", &self.view);
        ui.text(format!("{:?}", self.lines));
        ui.button("Read").on_press(Self::read);
    }
}

impl Chosen {
    fn read(&mut self) -> Work<Self> {
        let text = self.text.clone();
        Self::work(async move |cx| {
            let mut lines = text.lines();
            let mut all = String::new();
            while let Some(line) = lines.next().await? {
                all.push_str(&line.text);
            }
            cx.update(|this| this.lines = all);
            Ok(())
        })
    }
}

#[test]
fn the_lines_are_read_in_the_encoding_that_the_user_chose_else_in_that_of_the_plugin() {
    let path = file("media", ["log.txt"]).path;
    let mut screen: Opened<Chosen> = open_screen(Options::default().content(&path, "a\0b\0"));
    let source = &screen.element("textView", "Log")["source"];
    assert_eq!(source["encoding"], json!("utf-16le"));
    screen.press("Read");
    says(&screen, "\"ab\"");
    screen.see_text(
        "Log",
        json!({ "encoding": "utf-16be", "hasChosenEncoding": true }),
    );
    screen.press("Read");
    says(&screen, "\"\u{6100}\u{6200}\"");
    // The user chose that the bytes tell it.
    screen.see_text("Log", json!({ "encoding": "utf-8" }));
    screen.press("Read");
    says(&screen, "\"a\\0b\\0\"");
}

#[test]
fn it_tells_what_fdash_finds_out() {
    let mut screen = log();
    says(&screen, "None Some(8) [false, false, false]");
    let found = json!({ "state": "found", "count": 2, "number": 1 });
    screen.see_text(
        "Log",
        json!({ "place": 4, "size": 12, "encoding": "windows-1252", "hasBroken": true, "isSmall": true,
            "search": found, "selection": { "from": 4, "to": 7 } }),
    );
    says(
        &screen,
        &format!(
            "{:?} Some(12) [false, true, true]",
            Some(TextEncoding::Windows1252)
        ),
    );
    let found = TextSearch::Found {
        number: Some(1),
        count: Some(2),
        percent: None,
        is_uncounted: false,
    };
    says(&screen, &format!("{:?} Some(4..7)", Some(found)));
    screen.see_text("Log", json!({ "place": 4, "problem": "Gone" }));
    says(&screen, "Some(4) Some(\"Gone\")");
}

#[test]
fn it_tells_how_far_the_counting_of_lines_is() {
    let mut screen = log();
    says(&screen, "None");
    screen.see_text("Log", json!({ "place": 4, "counting": {} }));
    says(&screen, "Some(TextCounting { percent: None })");
    screen.see_text("Log", json!({ "place": 4, "counting": { "percent": 40 } }));
    says(&screen, "Some(TextCounting { percent: Some(40) })");
}

#[test]
fn work_waits_until_the_view_is_at_the_line() {
    let mut screen = log();
    screen.press("Go");
    let acts = screen.calls().iter().map(|call| call.get("act").cloned());
    assert_eq!(
        acts.collect::<Vec<_>>(),
        [
            None,
            Some(json!({ "do": "goTo", "byte": 3 })),
            Some(json!({ "do": "goToLine", "line": 7 }))
        ]
    );
    says(&screen, "TextLine { line: 7, lines: Some(7) }");
}

/// A text that the user can hide.
struct Hidden {
    view: TextView,
    is_shown: State<bool>,
}

impl Screen for Hidden {
    async fn open(_: Cx<Self>) -> Result<Self> {
        Ok(Self {
            view: text_view(&open_text("one\ntwo\n")),
            is_shown: State::new(true),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.checkbox("Text").bind(&self.is_shown);
        if self.is_shown.get() {
            ui.text_view("Log", &self.view);
        }
        ui.button("Go").on_press(|this| this.view.go_to(4));
        ui.button("Select").on_press(|this| this.view.select(4..7));
    }
}

#[test]
fn everything_that_waited_while_the_view_was_hidden_is_done_once_it_is_back() {
    let mut screen: Opened<Hidden> = open_screen(Options::default());
    screen.enter("Text", false);
    for label in ["Go", "Select", "Go"] {
        screen.press(label);
    }
    assert_eq!(screen.calls(), [] as [Value; 0]);
    screen.enter("Text", true);
    let acts: Vec<_> = screen
        .calls()
        .iter()
        .map(|call| call["act"]["do"].clone())
        .collect();
    assert_eq!(acts, ["goTo", "select", "goTo"]);
}

#[test]
fn a_button_can_do_without_the_plugin_what_needs_no_choice() {
    let mut screen = log();
    let act = screen.element("button", "Next")["act"].clone();
    assert_eq!(act, json!({ "view": 1, "do": "findNext" }));
    assert_eq!(screen.element("button", "Back").get("act"), None);
    screen.press("Back");
    let acts = screen.calls().iter().map(|call| call["act"].clone());
    let done = acts.collect::<Vec<_>>();
    screen.press("Next");
    assert_eq!(done, [json!({ "do": "findPrevious" })]);
    assert_eq!(screen.calls()[1]["act"], json!({ "do": "findNext" }));
}

#[test]
fn numbers_that_are_none_of_a_place_never_reach_fdash() {
    let mut screen = log();
    let mut error = |button: &str| {
        screen.press(button);
        screen.element("button", button)["error"].clone()
    };
    assert_eq!(error("Line 0"), "A line is a whole number from 1 on, not 0");
    let why = "A byte is a whole number from 0 on, not 9007199254740992";
    assert_eq!(error("Far"), why);
    assert_eq!(screen.calls(), [] as [Value; 0]);
}

/// Shows an own text in ways that are mistakes, once its button was pressed.
struct Mistakes {
    text: Text<OwnText>,
    view: TextView,
    other: TextView,
    mistake: &'static str,
}

impl Screen for Mistakes {
    async fn open(_: Cx<Self>) -> Result<Self> {
        let text = open_text("one\r\ntwo");
        Ok(Self {
            view: text_view(&text),
            other: text_view(&text),
            text,
            mistake: "",
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text_view("Own", &self.view);
        match self.mistake {
            "twice" => drop(ui.text_view("Again", &self.view)),
            "drawn" => drop(ui.text_view("New", &text_view(&self.text))),
            "short" => drop(ui.text_view("Short", &self.other).break_lines_after(1000)),
            "place" => ui.text_place(&text_view(&self.text)),
            _ => {}
        }
        for mistake in ["twice", "drawn", "short", "place"] {
            ui.key(mistake)
                .button(mistake)
                .on_press(move |this| this.mistake = mistake);
        }
        ui.button("large")
            .on_press(|this| this.text.set("é".repeat(128 * 1024 + 1)));
        ui.button("full")
            .on_press(|this| this.text.set("é".repeat(128 * 1024)));
    }
}

#[test]
fn a_mistake_leaves_the_screen_as_it_was_and_says_what_it_is() {
    for (button, why) in [
        ("twice", "A view of a text stands in one place"),
        ("drawn", "Make a view of a text in `open`"),
        (
            "short",
            "`break_lines_after` is 1000, and it has to be from 1024 to 16384",
        ),
        ("place", "Make a view of a text in `open`"),
    ] {
        let mut screen = open_screen::<Mistakes>(Options::default());
        screen.press(button);
        let texts = screen.texts();
        assert!(texts.iter().any(|text| text.contains(why)), "{texts:#?}");
        let source = screen.element("textView", "Own")["source"].clone();
        assert_eq!(source, json!({ "from": "own", "text": "one\r\ntwo" }));
    }
    let mut screen = open_screen::<Mistakes>(Options::default());
    screen.press("large");
    let why = "A text of the plugin's own has at most 256 KiB";
    assert_eq!(screen.element("button", "large")["error"], why);
    let source = screen.element("textView", "Own")["source"].clone();
    assert_eq!(source, json!({ "from": "own", "text": "one\r\ntwo" }));
    screen.press("full");
    assert_eq!(
        screen.element("textView", "Own")["source"]["text"]
            .as_str()
            .unwrap()
            .len(),
        256 * 1024
    );
}

#[test]
fn an_own_text_is_read_by_lines_as_a_file_is() {
    let text = open_text("one\r\ntwo");
    let read = async {
        let mut lines = text.lines();
        let first = lines.next().await.unwrap().unwrap();
        text.set("é").await.unwrap();
        (first.text, lines.next().await.unwrap().unwrap().text)
    };
    let mut waker = std::task::Context::from_waker(std::task::Waker::noop());
    let read = std::pin::pin!(read).poll(&mut waker);
    assert_eq!(
        read,
        std::task::Poll::Ready(("one".to_owned(), "two".to_owned()))
    );
    assert_eq!(
        (text.size(), text.encoding()),
        (Some(2), Some(TextEncoding::Utf8))
    );
}
