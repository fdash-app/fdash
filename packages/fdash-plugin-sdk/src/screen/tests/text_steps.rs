//! A viewer with a view of a text goes to the next file: nothing of the file before is said of the new one.
use serde_json::{Value, json};

use crate::screen::testing::host::TestHost;
use crate::screen::testing::{TestSession, file};
use crate::screen::{
    Area, Cx, FilePath, OpenScreenFile, Result, Screen, TextView, Viewer, Work, text_view,
};
use crate::{Text, open_text};

/// Its every file has a view of its own.
struct Reader {
    viewer: Viewer,
    shown: OpenScreenFile,
    text: Text<OpenScreenFile>,
    view: TextView,
    first: TextView,
    said: String,
}

impl Screen for Reader {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let viewer = cx.viewer()?;
        let shown = viewer.file();
        let text = open_text(&shown);
        let view = text_view(&text);
        Ok(Self {
            first: view.clone(),
            view,
            text,
            shown,
            viewer,
            said: "nothing".to_owned(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.button("Next").on_press(Self::next);
        ui.button("Go").on_press(Self::go);
        ui.button("Go in the first")
            .on_press(|this| this.first.go_to_line(3));
        ui.button("Next match").does(self.view.find_next());
        let (place, line, search) = (self.view.place(), self.view.line(), self.view.search());
        let is_small = self.text.is_small();
        ui.text(format!(
            "{}: {place:?} {line:?} {search:?} {is_small} {}",
            self.shown.display_name(),
            self.said
        ));
        ui.text_view("Text", &self.view);
        ui.text_place(&self.view);
    }
}

impl Reader {
    fn next(&mut self) -> Work<Self> {
        let viewer = self.viewer.clone();
        Self::work(async move |cx| {
            let Some(next) = viewer.around().next else {
                return Ok(());
            };
            let shown = viewer.show(&next).await?;
            cx.update(|this| {
                this.text = open_text(&shown);
                this.view = text_view(&this.text);
                this.shown = shown;
                this.said = "nothing".to_owned();
            });
            Ok(())
        })
    }

    fn go(&mut self) -> Work<Self> {
        let view = self.view.clone();
        Self::work(async move |cx| {
            let there = view.go_to_line(70).await?;
            cx.update(|this| this.said = format!("line {} of {:?}", there.line, there.lines));
            Ok(())
        })
    }
}

const NOTHING: &str = "b.txt: None None None false nothing";

fn path(name: &str) -> FilePath {
    file("test", ["n", name]).path
}

fn news(place: u64, count: u64) -> Value {
    json!({ "place": place, "line": 7, "size": 900, "encoding": "utf-8", "isSmall": true,
        "search": { "state": "found", "number": 1, "count": count } })
}

struct Opened {
    host: TestHost,
    session: TestSession<Reader>,
}

fn opened() -> Opened {
    let host = TestHost::default();
    for name in ["a.txt", "b.txt"] {
        let content = Some(name.as_bytes().to_vec());
        host.0.borrow_mut().files.write(&path(name), content);
    }
    let next = json!({ "path": path("b.txt").to_core(), "displayName": "b.txt" });
    let opening = json!({
        "file": { "path": path("a.txt").to_core(), "size": 5, "modifiedAt": 7 },
        "around": { "before": [], "after": [next], "index": 0, "count": 2 },
    });
    let mut session = TestSession::open(host.clone(), &opening);
    session.pass(30);
    Opened { host, session }
}

impl Opened {
    /// What was told last of each element, as the user has it.
    fn last(&self, is_it: impl Fn(&Value) -> bool) -> Value {
        let updates = self.host.0.borrow().updates.clone();
        let elements = updates
            .iter()
            .filter_map(|update| update["elements"].as_array());
        elements.flatten().rfind(|one| is_it(one)).cloned().unwrap()
    }

    fn button(&self, label: &str) -> Value {
        self.last(|one| one["type"] == "button" && one["label"] == label)
    }

    fn press(&self, label: &str) -> Value {
        json!({ "type": "press", "id": self.button(label)["id"] })
    }

    /// The numbers of the calls that go to a line.
    fn lines(&self) -> Vec<u64> {
        let updates = self.host.0.borrow().updates.clone();
        let calls = updates
            .iter()
            .filter_map(|update| update["calls"].as_array());
        let to_line = calls
            .flatten()
            .filter(|call| call["act"]["do"] == "goToLine");
        to_line.map(|call| call["id"].as_u64().unwrap()).collect()
    }

    #[track_caller]
    fn says(&self, text: &str) {
        assert_eq!(self.last(|one| one["type"] == "text")["text"], text);
    }

    /// The way to a line of the file before keeps no button busy, and nobody hears how it ended.
    #[track_caller]
    fn is_at_rest(&self) {
        let button = self.button("Go");
        assert_eq!(
            (&button["busy"], &button["error"]),
            (&Value::Null, &Value::Null)
        );
    }
}

#[test]
fn nothing_of_the_file_before_is_said_whatever_is_on_its_way() {
    let mut screen = opened();
    let told = json!({ "type": "textView", "view": 1, "news": news(40, 3) });
    screen.session.say([told], 30);
    let press = screen.press("Go");
    screen.session.say([press], 30);
    assert_eq!(screen.button("Go")["busy"], true);
    let call = screen.lines()[0];
    let press = screen.press("Next");
    screen.session.say([press], 30);
    screen.says(NOTHING);
    screen.is_at_rest();
    let view = screen.last(|one| one["type"] == "textView");
    assert_eq!(
        (&view["view"], &view["source"]["path"]["segments"][1]),
        (&json!(2), &json!("b.txt"))
    );
    assert_eq!(screen.last(|one| one["type"] == "textPlace")["view"], 2);
    assert_eq!(screen.button("Next match")["act"]["view"], 2);

    // Now what was on its way: matches, the place, the total of lines, and why the text was not read any more.
    let late = [
        json!({ "type": "textView", "view": 1, "news": news(80, 9), "problem": "Gone" }),
        json!({ "type": "answer", "call": call, "result": { "line": 70, "lines": 900 } }),
    ];
    screen.session.say(late, 30);
    screen.says(NOTHING);
    let told = json!({ "type": "textView", "view": 2, "news": news(0, 1) });
    screen.session.say([told], 30);
    let said = screen.last(|one| one["type"] == "text")["text"].clone();
    assert!(
        said.as_str().unwrap().starts_with("b.txt: Some(0) Some(7)"),
        "{said}"
    );
    assert_eq!(screen.host.0.borrow().log, Vec::<String>::new());
}

#[test]
fn also_when_the_way_to_a_line_begins_or_ends_while_the_next_file_is_opened() {
    for answer in [
        json!({ "result": { "line": 70, "lines": 900 } }),
        json!({ "error": { "code": "CANCELLED", "message": "The view went elsewhere" } }),
        json!({ "error": { "code": "IO_ERROR", "message": "It cannot be read" } }),
    ] {
        // The answer comes before the file is open, together with it, or after it.
        for order in 0..3 {
            let mut screen = opened();
            screen.host.0.borrow_mut().is_slow = true;
            let presses = [screen.press("Next"), screen.press("Go")];
            screen.session.say(presses, 30);
            let mut answer = answer.clone();
            answer["type"] = json!("answer");
            answer["call"] = json!(screen.lines()[0]);
            let is_told = order == 0 && answer["error"]["code"] == "IO_ERROR";
            if order == 0 {
                screen.session.say([answer.clone()], 30);
            }
            screen.host.0.borrow_mut().is_slow = false;
            if order != 1 {
                screen.session.pass(30);
            }
            if order > 0 {
                screen.session.say([answer], 30);
            }
            screen.says(NOTHING);
            screen.is_at_rest();
            // Why a line could not be read is told where it does not seem to be about the next file.
            let updates = json!(screen.host.0.borrow().updates).to_string();
            assert_eq!(updates.contains("It cannot be read"), is_told, "{order}");
        }
    }
}

#[test]
fn a_way_to_a_line_of_a_view_that_is_not_shown_any_more_ends_at_once() {
    let mut screen = opened();
    for label in ["Next", "Go in the first"] {
        let press = screen.press(label);
        screen.session.say([press], 30);
    }
    let button = screen.button("Go in the first");
    assert_eq!(
        (&button["busy"], &button["error"]),
        (&Value::Null, &Value::Null)
    );
}

#[test]
fn who_goes_elsewhere_is_told_nothing_but_why_a_line_cannot_be_read() {
    for (code, told) in [("CANCELLED", Value::Null), ("IO_ERROR", json!("Not there"))] {
        let mut screen = opened();
        let press = screen.press("Go");
        screen.session.say([press], 30);
        let error = json!({ "code": code, "message": "Not there" });
        let call = screen.lines()[0];
        screen.session.say(
            [json!({ "type": "answer", "call": call, "error": error })],
            30,
        );
        let button = screen.button("Go");
        assert_eq!((&button["busy"], &button["error"]), (&Value::Null, &told));
    }
}

#[test]
fn a_way_to_a_line_that_fdash_has_not_heard_of_waits_for_nothing() {
    let mut screen = opened();
    screen.host.0.borrow_mut().is_slow = true;
    let press = screen.press("Next");
    screen.session.say([press], 30);
    screen.host.0.borrow_mut().is_slow = false;
    let press = screen.press("Go");
    screen.session.say([press], 30);
    screen.says(NOTHING);
    // It was for the file before, or it is on its way in the new one: it never waits for the old one.
    let view = screen
        .host
        .0
        .borrow()
        .updates
        .iter()
        .filter_map(|update| update["calls"].as_array())
        .flatten()
        .filter(|call| call["act"]["do"] == "goToLine" && call["view"] == 2)
        .count();
    assert_eq!(screen.button("Go")["busy"] == true, view == 1);
}
