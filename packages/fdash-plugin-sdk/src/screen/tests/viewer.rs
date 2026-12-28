//! The screen of a viewer: its file, those around it and the steps to them.
use std::cell::Cell;
use std::rc::Rc;
use std::task::Poll;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::samples::facts::Facts;
use crate::screen::testing::{Opened, Options, file, open_screen};
use crate::screen::{
    Area, Cx, FilePath, Neighbour, Result, Screen, Shortcuts, State, Viewer, Work,
};
use crate::types::PathSegment;

fn path(name: &str) -> FilePath {
    file("media", ["n", name]).path
}

fn paths<const COUNT: usize>(names: [&str; COUNT]) -> [FilePath; COUNT] {
    names.map(path)
}

fn four() -> Options {
    let all = [
        ("a.txt", "one"),
        ("b.txt", "two"),
        ("c.txt", "three"),
        ("d.txt", "four"),
    ];
    let options = Options::default().file(&path("b.txt"));
    all.into_iter().fold(options, |options, (name, text)| {
        options.content(&path(name), text)
    })
}

fn opened(options: Options) -> Opened<Facts> {
    open_screen(options)
}

#[track_caller]
fn says<S: Screen>(screen: &Opened<S>, said: &[&str]) {
    let texts = screen.texts();
    for text in said {
        assert!(
            texts.iter().any(|one| one == text),
            "no '{text}' in {texts:?}"
        );
    }
}

fn is_disabled<S: Screen>(screen: &Opened<S>, label: &str) -> bool {
    screen.element("button", label)["disabled"] == json!(true)
}

/// The names of the files that fdash was told are shown.
fn told<S: Screen>(screen: &Opened<S>) -> Vec<String> {
    let calls = screen
        .calls()
        .iter()
        .filter(|call| call["name"] == "showing");
    let names = calls.map(|call| call["path"]["segments"][1].as_str().unwrap().to_owned());
    names.collect()
}

fn asks<S: Screen>(screen: &Opened<S>) -> usize {
    let calls = screen.calls().iter();
    calls.filter(|call| call["name"] == "around").count()
}

#[test]
fn it_steps_through_the_list_that_the_user_sees() {
    let mut screen = opened(four().list(paths(["d.txt", "b.txt", "a.txt"])));
    says(
        &screen,
        &["b.txt, 3 bytes", "It begins with: two", "File 2 of 3"],
    );
    screen.press("Next");
    says(
        &screen,
        &["a.txt, 3 bytes", "It begins with: one", "File 3 of 3"],
    );
    assert!(is_disabled(&screen, "Next"));
    screen.shortcut("previous");
    screen.shortcut("previous");
    says(&screen, &["d.txt, 4 bytes", "File 1 of 3"]);
    assert!(is_disabled(&screen, "Previous"));
    assert_eq!(told(&screen), ["a.txt", "b.txt", "d.txt"]);
    // Once, however often the view asks.
    assert_eq!(asks(&screen), 1);
    assert_eq!(screen.log(), Vec::<String>::new());
}

#[test]
fn it_knows_the_files_around_its_own_in_its_first_drawing() {
    let screen = opened(four());
    let first = &screen.updates()[0];
    let elements = first["elements"].as_array().unwrap();
    let place = elements.iter().find(|one| one["text"] == "File 2 of 4");
    assert!(place.is_some(), "{elements:?}");
    // The later ones it has to ask for.
    assert_eq!(first["calls"][0]["name"], "around");
}

#[test]
fn what_was_saved_belongs_to_one_file() {
    let state = json!({ "note": "read it", "opened": 4 });
    let mut screen = opened(four().state(Some(state)));
    says(&screen, &["Opened before: 4"]);
    assert_eq!(screen.element("textField", "Note")["value"], "read it");
    screen.enter("Note", "again");
    screen.press("Next");
    screen.pass(1000);
    assert_eq!(screen.element("textField", "Note")["value"], "");
    // Nothing of the file before is saved for this one.
    let saved: Vec<Value> = saves(&screen);
    assert_eq!(
        saved
            .iter()
            .filter(|state| state["note"] == "again")
            .count(),
        0,
        "{saved:?}"
    );
    screen.enter("Note", "third");
    screen.pass(1000);
    assert_eq!(screen.state().unwrap()["note"], "third");
}

fn saves<S: Screen>(screen: &Opened<S>) -> Vec<Value> {
    let updates = screen.updates();
    let calls = updates
        .iter()
        .filter_map(|update| update["calls"].as_array());
    let calls = calls.flatten().filter(|call| call["name"] == "saveState");
    calls.map(|call| call["state"].clone()).collect()
}

#[test]
fn it_hears_of_another_list_and_a_file_that_left_it_keeps_its_place() {
    let mut screen = opened(four());
    screen.change_list(paths(["d.txt", "c.txt", "b.txt", "a.txt"]));
    says(&screen, &["File 3 of 4"]);
    screen.change_list(paths(["d.txt", "c.txt", "a.txt"]));
    screen.press("Next");
    says(&screen, &["a.txt, 3 bytes"]);
    screen.press("Previous");
    says(&screen, &["c.txt, 5 bytes"]);
}

#[test]
fn a_file_that_is_gone_is_a_step_too_and_is_heard_of_when_it_is_back() {
    let mut screen = opened(four().list(paths(["a.txt", "b.txt", "c.txt", "d.txt"])));
    screen.remove_file(&path("c.txt"));
    screen.press("Next");
    says(
        &screen,
        &["c.txt, 0 bytes", "Problem: notFound", "File 3 of 4"],
    );
    assert_eq!(screen.element("button", "Next").get("error"), None);
    screen.change_file(&path("c.txt"), "back");
    says(&screen, &["c.txt, 4 bytes", "It begins with: back"]);
    screen.press("Next");
    says(&screen, &["d.txt, 4 bytes"]);
    assert_eq!(told(&screen), ["c.txt", "d.txt"]);
}

/// Steps by keys and buttons, with what each of them became.
struct Steps {
    viewer: Viewer,
    from: Neighbour,
    ends: Vec<String>,
    /// Whether `repeats` stands at a button that asks.
    is_wrong: bool,
    note: State<String>,
}

impl Screen for Steps {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let viewer = cx.viewer()?;
        let file = viewer.file();
        let from = Neighbour {
            path: file.path().clone(),
            display_name: file.display_name(),
        };
        Ok(Self {
            viewer,
            from,
            ends: vec![],
            is_wrong: false,
            note: cx.saved_state(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let position = self.viewer.around().position.unwrap_or_default();
        ui.text(format!("{}, {position}", self.viewer.file().display_name()));
        ui.text(self.ends.join(" "));
        ui.button("Next").on_press(|this| {
            let next = this.viewer.around().next;
            this.go(next)
        });
        ui.button("Later").on_press(|this| {
            let file = this.viewer.file();
            Self::work(async move |_| {
                file.read(0, 1).await?;
                std::future::pending().await
            })
        });
        ui.button("Elsewhere").on_press(|this| {
            let to = Neighbour {
                path: file("media", ["other", "a.txt"]).path,
                display_name: "a.txt".to_owned(),
            };
            this.go(Some(to))
        });
        ui.button("Read twice").on_press(|this| {
            let file = this.viewer.file();
            Self::work(async move |_| {
                file.read(0, 1).await?;
                std::future::poll_fn(|_| match file.read_is_over() {
                    true => Poll::Ready(()),
                    false => Poll::Pending,
                })
                .await;
                file.read(0, 1).await?;
                Ok(())
            })
        });
        ui.text_field("Note").bind(&self.note);
        ui.button("Wrong").on_press(|this| this.is_wrong = true);
        if self.is_wrong {
            ui.button("Delete").on_press(|_| {}).danger().repeats();
        }
    }

    fn saved_state(&self) -> impl serde::Serialize {
        &self.note
    }

    fn shortcuts(&self, keys: &mut Shortcuts<Self>) {
        keys.on("next", |this| {
            let next = this.viewer.around().next;
            this.go(next)
        })
        .repeats();
        keys.on("previous", |this| {
            let previous = this.viewer.around().previous;
            this.go(previous)
        });
        keys.on("last", |this| {
            let last = this.viewer.around().last;
            this.go(last)
        });
        keys.on("back", |this| this.go(Some(this.from.clone())));
    }
}

impl Steps {
    fn go(&mut self, to: Option<Neighbour>) -> Work<Self> {
        let viewer = self.viewer.clone();
        Self::work(async move |cx| {
            let Some(to) = to else { return Ok(()) };
            let shown = viewer.show(&to).await;
            let end = match &shown {
                Ok(file) => file.display_name(),
                Err(error) => format!("{:?}", error.code),
            };
            cx.update(|this| this.ends.push(end));
            shown?;
            Ok(())
        })
    }
}

fn numbered(number: usize) -> String {
    format!("{number:02}")
}

/// The sixth of twenty files on a disk that answers when the test says so.
fn slow() -> Opened<Steps> {
    let options = Options::default().file(&path("05"));
    let options = (0..20).fold(options, |options, number| {
        options.content(&path(&numbered(number)), "")
    });
    let screen = open_screen(options);
    screen.host().0.borrow_mut().is_slow = true;
    screen
}

fn answer(screen: &mut Opened<Steps>) {
    screen.host().0.borrow_mut().is_slow = false;
    screen.pass(30);
    screen.host().0.borrow_mut().is_slow = true;
}

fn has_banner(screen: &Opened<Steps>) -> bool {
    let updates = screen.updates();
    let elements = updates
        .iter()
        .filter_map(|update| update["elements"].as_array());
    elements
        .flatten()
        .any(|element| element["type"] == "banner")
}

#[test]
fn steps_faster_than_the_disk_all_count_and_only_the_last_file_is_shown() {
    let mut screen = slow();
    for _ in 0..13 {
        screen.shortcut("next");
    }
    answer(&mut screen);
    let texts = screen.texts();
    assert_eq!(texts[0], "18, 19");
    assert_eq!(
        texts[1],
        format!("{}18", "ErrorCode::Cancelled ".repeat(12))
    );
    assert_eq!(told(&screen), ["18"]);
    assert!(!has_banner(&screen));
    assert_eq!(screen.log(), Vec::<String>::new());
}

#[test]
fn it_opens_with_a_file_that_is_gone_and_goes_on_from_there() {
    let list = paths(["a.txt", "gone.txt", "c.txt"]);
    let mut screen = opened(four().file(&path("gone.txt")).list(list));
    says(
        &screen,
        &["gone.txt, 0 bytes", "Problem: notFound", "File 2 of 3"],
    );
    screen.press("Next");
    says(&screen, &["c.txt, 5 bytes", "It begins with: three"]);
}

#[test]
fn it_shows_a_file_that_was_gone_when_it_opened_once_that_is_back() {
    let mut screen = opened(four().file(&path("gone.txt")));
    screen.change_file(&path("gone.txt"), "back");
    says(&screen, &["gone.txt, 4 bytes", "It begins with: back"]);
}

#[test]
fn the_files_around_are_known_still_when_the_shown_one_is_asked_for_again() {
    let mut screen = slow();
    screen.shortcut("back");
    screen.shortcut("next");
    answer(&mut screen);
    assert_eq!(screen.texts()[0], "06, 7");
}

#[test]
fn a_button_that_steps_is_ready_for_the_next_press_but_not_one_that_works() {
    let mut screen = slow();
    screen.press("Next");
    screen.press("Next");
    assert_eq!(screen.element("button", "Next").get("busy"), None);
    answer(&mut screen);
    assert_eq!(screen.texts()[0], "07, 8");
    screen.press("Later");
    assert_eq!(screen.element("button", "Later")["busy"], true);
}

#[test]
fn steps_go_there_and_back_before_the_first_is_done() {
    let mut screen = slow();
    screen.shortcut("next");
    screen.shortcut("previous");
    screen.shortcut("previous");
    answer(&mut screen);
    assert_eq!(screen.texts()[0], "04, 5");
    // The way back to the shown file ends the first step, and is done at once.
    assert!(screen.texts()[1].contains("05"), "{:?}", screen.texts());
    assert!(!has_banner(&screen));
}

#[test]
fn a_jump_that_was_taken_back_asks_for_the_files_around_again() {
    let mut screen = slow();
    screen.shortcut("last");
    assert_eq!(screen.texts()[0], "05, 20");
    screen.shortcut("back");
    assert_eq!(asks(&screen), 2);
    screen.shortcut("next");
    answer(&mut screen);
    assert_eq!(screen.texts()[0], "06, 7");
}

#[test]
fn the_same_file_asked_for_twice_is_one_step() {
    let mut screen = slow();
    screen.shortcut("last");
    screen.shortcut("last");
    assert_eq!(screen.host().0.borrow().looks, 1);
    answer(&mut screen);
    assert_eq!(screen.texts()[..2], ["19, 20", "19 19"]);
    assert_eq!(told(&screen), ["19"]);
}

#[test]
fn a_file_of_another_folder_is_refused_at_once() {
    let mut screen = slow();
    screen.press("Elsewhere");
    let error = screen.element("button", "Elsewhere")["error"].clone();
    assert_eq!(
        error,
        "A viewer shows only files of the folder it was opened in"
    );
    assert_eq!(screen.texts()[0], "05, 6");
    assert_eq!(told(&screen), Vec::<String>::new());
}

#[test]
fn nobody_is_told_that_a_read_of_the_file_before_ended() {
    let mut screen = slow();
    screen.press("Read twice");
    screen.press("Next");
    answer(&mut screen);
    assert_eq!(screen.texts()[0], "06, 7");
    let button = screen.element("button", "Read twice");
    assert_eq!((button.get("error"), button.get("busy")), (None, None));
    assert_eq!(screen.log(), Vec::<String>::new());
}

#[test]
fn it_asks_again_when_the_user_interface_lost_something() {
    let mut screen = slow();
    assert_eq!(asks(&screen), 1);
    screen.send([json!({ "type": "repeat" })], 30);
    assert_eq!(asks(&screen), 2);
}

#[test]
fn a_held_key_goes_on_only_when_the_step_before_is_done() {
    let mut screen = slow();
    let root = screen.updates()[0]["elements"].clone();
    let root = root
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["type"] == "screen");
    assert_eq!(root.unwrap()["repeats"], json!(["next"]));
    let held = || json!({ "type": "shortcut", "id": "root", "name": "next", "held": true });
    screen.shortcut("next");
    screen.send([held()], 30);
    screen.send([held()], 30);
    answer(&mut screen);
    assert_eq!(screen.texts()[0], "06, 7");
    screen.send([held()], 30);
    answer(&mut screen);
    assert_eq!(screen.texts()[0], "07, 8");
}

#[test]
fn a_held_key_does_nothing_without_a_word_at_the_end_of_the_list() {
    let mut screen = opened(four().list(paths(["a.txt", "b.txt", "c.txt"])));
    assert_eq!(screen.element("button", "Next")["repeats"], true);
    let id = screen.id("button", "Next");
    let held = json!({ "type": "press", "id": id, "held": true });
    for _ in 0..3 {
        screen.send([held.clone()], 30);
    }
    // Two within one message: the second is there before the first one is drawn.
    screen.send([held.clone(), held], 30);
    says(&screen, &["c.txt, 5 bytes"]);
    assert_eq!(screen.element("button", "Next").get("error"), None);
    assert!(
        screen
            .updates()
            .iter()
            .all(|update| !update.to_string().contains("banner"))
    );
}

#[test]
fn a_button_that_asks_must_not_repeat() {
    let mut screen = slow();
    screen.press("Wrong");
    let log = screen.log().join("\n");
    assert!(log.contains("'Delete' asks first or is dangerous"), "{log}");
}

#[test]
#[should_panic(expected = "The screen of a viewer was opened without a file")]
fn it_needs_a_file() {
    open_screen::<Facts>(Options::default());
}

#[test]
fn a_name_that_is_no_valid_text_is_shown_all_the_same() {
    let mut own = path("x");
    // "a", 0xFF, "é"
    own.0.segments[1] = PathSegment::Bytes("Yf/DqQ==".to_owned());
    let options = Options::default().content(&own, "").file(&own);
    let screen = open_screen::<Facts>(options);
    says(&screen, &["a\\xFF\u{e9}, 0 bytes"]);
}

#[test]
fn what_the_state_still_says_of_the_file_before_is_not_saved_for_the_next_one() {
    let mut screen = slow();
    let (note, next) = (screen.id("textField", "Note"), screen.id("button", "Next"));
    let typed = json!({ "type": "change", "id": note, "value": "of 05" });
    screen.send([typed, json!({ "type": "press", "id": next })], 30);
    answer(&mut screen);
    screen.pass(1000);
    assert_eq!(told(&screen), ["06"]);
    assert!(!saves(&screen).contains(&json!("of 05")));
    screen.enter("Note", "of 06");
    screen.pass(1000);
    assert_eq!(screen.state(), Some(json!("of 06")));
}

#[test]
fn what_was_typed_stays_when_the_shown_file_is_asked_for_again() {
    let mut screen = slow();
    screen.enter("Note", "of 05");
    // There and back before the disk has answered.
    screen.shortcut("next");
    screen.shortcut("previous");
    answer(&mut screen);
    screen.shortcut("back");
    answer(&mut screen);
    assert_eq!(screen.element("textField", "Note")["value"], "of 05");
    screen.pass(1000);
    assert_eq!(screen.state(), Some(json!("of 05")));
}

#[test]
fn what_is_typed_during_a_step_belongs_to_the_file_still_shown() {
    let mut screen = slow();
    screen.shortcut("next");
    screen.enter("Note", "of 05");
    screen.pass(1000);
    assert_eq!(screen.element("textField", "Note")["value"], "of 05");
    assert_eq!(screen.state(), Some(json!("of 05")));
    let before = saves(&screen).len();
    answer(&mut screen);
    screen.pass(1000);
    assert_eq!(told(&screen), ["06"]);
    assert_eq!(screen.element("textField", "Note")["value"], "");
    assert_eq!(saves(&screen).len(), before);
    assert_eq!(screen.log(), Vec::<String>::new());
}

/// A viewer that keeps all there is to keep.
struct Kept<T> {
    viewer: Viewer,
    of_file: T,
    look: Look,
    /// What it answers instead of what it got.
    other: Option<State<String>>,
}

#[derive(Default, Serialize, Deserialize)]
struct Look {
    wrap: State<bool>,
}

#[derive(Serialize, Deserialize)]
struct OfFile {
    line: State<u32>,
    marks: Marks,
}

#[derive(Default, Serialize, Deserialize)]
struct Marks {
    red: State<Vec<u32>>,
}

impl Default for OfFile {
    fn default() -> Self {
        Self {
            line: State::new(1),
            marks: Marks::default(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Plain {
    line: State<u32>,
    marks: PlainMarks,
}

#[derive(Default, Serialize, Deserialize)]
struct PlainMarks {
    red: Vec<u32>,
}

impl<T: Default + Serialize + serde::de::DeserializeOwned + 'static> Screen for Kept<T> {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            of_file: cx.saved_state(),
            look: cx.remembered(),
            viewer: cx.viewer()?,
            other: cx.files().map(|_| State::new("mine".to_owned())),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        ui.checkbox("Wrap").bind(&self.look.wrap);
        ui.text(json!(self.of_file).to_string());
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |_| {
                viewer.show(&next.unwrap()).await?;
                Ok(())
            })
        });
    }

    fn saved_state(&self) -> impl Serialize {
        match &self.other {
            Some(other) => json!(other),
            None => json!(self.of_file),
        }
    }

    fn remember(&self) -> impl Serialize {
        &self.look
    }
}

#[test]
fn only_what_is_about_the_file_begins_anew_with_the_next_one() {
    let state = json!({ "line": 7, "marks": { "red": [1, 2] } });
    let mut screen = open_screen::<Kept<OfFile>>(four().state(Some(state)));
    says(&screen, &[r#"{"line":7,"marks":{"red":[1,2]}}"#]);
    screen.enter("Wrap", true);
    screen.press("Next");
    screen.pass(1000);
    says(&screen, &[r#"{"line":1,"marks":{"red":[]}}"#]);
    assert_eq!(screen.element("checkbox", "Wrap")["value"], true);
    assert_eq!(saves(&screen), Vec::<Value>::new());
    assert_eq!(screen.log(), Vec::<String>::new());
}

#[test]
#[should_panic(expected = "but 'marks.red' is none")]
fn a_viewer_that_saves_something_else_than_states_does_not_open() {
    open_screen::<Kept<Plain>>(four());
}

#[test]
#[should_panic(expected = "but what it saves is none")]
fn a_viewer_whose_whole_state_is_no_state_does_not_open() {
    open_screen::<Kept<u32>>(four());
}

#[test]
fn a_viewer_that_saves_other_states_than_it_got_is_told_so_and_nothing_is_saved_for_the_wrong_file()
{
    let mut screen =
        open_screen::<Kept<State<String>>>(four().files([file("media", ["n", "b.txt"])]));
    screen.pass(1000);
    let before = saves(&screen).len();
    screen.press("Next");
    screen.pass(1000);
    assert_eq!(saves(&screen).len(), before);
    let log = screen.log().join("\n");
    assert!(
        log.contains("Answer the States that `cx.saved_state()` gave"),
        "{log}"
    );
}

/// Counts how often each file was looked at.
struct Looks {
    viewer: Viewer,
    looks: State<u32>,
}

impl Screen for Looks {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let looks: State<u32> = cx.saved_state();
        looks.set(looks.get() + 1);
        Ok(Self {
            viewer: cx.viewer()?,
            looks,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |cx| {
                viewer.show(&next.unwrap()).await?;
                cx.update(|this| this.looks.set(5));
                Ok(())
            })
        });
    }

    fn saved_state(&self) -> impl serde::Serialize {
        &self.looks
    }
}

#[test]
fn what_is_changed_right_after_a_step_is_saved_for_the_new_file() {
    let mut screen = open_screen::<Looks>(four());
    screen.press("Next");
    screen.pass(1000);
    assert_eq!(screen.state(), Some(json!(5)));
}

/// Reads what was saved and has no `fn saved_state`.
struct Forgetful {
    viewer: Viewer,
}

impl Screen for Forgetful {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let _: State<u32> = cx.saved_state();
        let viewer = cx.viewer()?;
        Ok(Self { viewer })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |_| {
                viewer.show(&next.unwrap()).await?;
                Ok(())
            })
        });
    }
}

#[test]
fn a_viewer_without_a_saved_state_is_told_only_that_it_is_missing() {
    let mut screen = open_screen::<Forgetful>(four());
    screen.press("Next");
    screen.pass(1000);
    let log = screen.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("has no `fn saved_state`"), "{log:?}");
}

#[derive(Default, Serialize, Deserialize)]
struct Skipped {
    line: State<u32>,
    #[serde(default, skip_serializing_if = "is_empty")]
    note: State<String>,
}

fn is_empty(note: &State<String>) -> bool {
    note.get().is_empty()
}

/// It has another variant, or nothing, once the user pressed "Off".
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Note(State<String>),
    Off,
}

impl Default for Mode {
    fn default() -> Self {
        Self::Note(State::default())
    }
}

#[derive(Serialize, Deserialize)]
struct Maybe {
    note: Option<State<String>>,
}

impl Default for Maybe {
    fn default() -> Self {
        let note = Some(State::default());
        Self { note }
    }
}

trait Noted: Default + Serialize + serde::de::DeserializeOwned + 'static {
    fn note(&self) -> Option<&State<String>>;
    fn off(&mut self) {}
}

impl Noted for Skipped {
    fn note(&self) -> Option<&State<String>> {
        Some(&self.note)
    }
}

impl Noted for Mode {
    fn note(&self) -> Option<&State<String>> {
        match self {
            Self::Note(note) => Some(note),
            Self::Off => None,
        }
    }

    fn off(&mut self) {
        *self = Self::Off;
    }
}

impl Noted for Maybe {
    fn note(&self) -> Option<&State<String>> {
        self.note.as_ref()
    }

    fn off(&mut self) {
        self.note = None;
    }
}

struct Noting<T> {
    viewer: Viewer,
    saved: T,
}

impl<T: Noted> Screen for Noting<T> {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            saved: cx.saved_state(),
            viewer: cx.viewer()?,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        if let Some(note) = self.saved.note() {
            ui.text_field("Note").bind(note);
        }
        ui.button("Off").on_press(|this| this.saved.off());
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |_| {
                viewer.show(&next.unwrap()).await?;
                Ok(())
            })
        });
    }

    fn saved_state(&self) -> impl Serialize {
        &self.saved
    }
}

#[test]
fn a_state_that_is_left_out_while_empty_is_not_saved_for_the_next_file_until_it_begins_anew() {
    let mut screen = open_screen::<Noting<Skipped>>(four());
    screen.enter("Note", "of b");
    screen.pass(1000);
    let before = saves(&screen);
    assert_eq!(before, [json!({ "line": 0, "note": "of b" })]);
    screen.press("Next");
    screen.pass(1000);
    screen.enter("Note", "of b and more");
    screen.pass(1000);
    assert_eq!(saves(&screen), before);
    let log = screen.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("'note' in `fn saved_state`"), "{log:?}");
    screen.enter("Note", "");
    screen.pass(1000);
    screen.enter("Note", "of c");
    screen.pass(1000);
    assert_eq!(screen.state(), Some(json!({ "line": 0, "note": "of c" })));
}

#[test]
fn a_state_that_is_left_out_while_empty_is_there_when_the_viewer_opens_again() {
    let state = json!({ "line": 0, "note": "of b" });
    let screen = open_screen::<Noting<Skipped>>(four().state(Some(state)));
    assert_eq!(screen.element("textField", "Note")["value"], "of b");
}

#[test]
fn another_variant_is_not_saved_for_the_next_file() {
    let mut screen = open_screen::<Noting<Mode>>(four());
    screen.press("Off");
    screen.pass(1000);
    assert_eq!(saves(&screen), [json!("off")]);
    screen.press("Next");
    screen.pass(1000);
    screen.press("Off");
    screen.pass(1000);
    assert_eq!(saves(&screen), [json!("off")]);
    let log = screen.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("what `fn saved_state` answers"), "{log:?}");
}

#[test]
fn a_viewer_opens_again_with_whatever_it_saved() {
    let mode = open_screen::<Noting<Mode>>(four().state(Some(json!("off"))));
    assert_eq!(mode.element("textField", "Note")["value"], "");
    let maybe = open_screen::<Noting<Maybe>>(four().state(Some(json!({ "note": null }))));
    assert_eq!(maybe.element("textField", "Note")["value"], "");
}

#[derive(Default, Serialize, Deserialize)]
struct Two(State<u32>, State<u32>);

#[test]
#[should_panic(expected = "what it saves is a list or a tuple, whose parts have no names")]
fn a_viewer_that_saves_a_tuple_is_told_what_to_write() {
    open_screen::<Kept<Two>>(four());
}

/// What the user likes, with States that are not written, or not there, when the screen opens.
#[derive(Default, Serialize, Deserialize)]
struct Liked {
    #[serde(default, skip_serializing_if = "is_empty")]
    search: State<String>,
    more: Option<State<String>>,
}

struct Liking {
    viewer: Viewer,
    liked: Liked,
    plain: State<String>,
}

impl Screen for Liking {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            viewer: cx.viewer()?,
            liked: cx.remembered(),
            plain: State::default(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |_| {
                if let Some(next) = next {
                    viewer.show(&next).await?;
                }
                Ok(())
            })
        });
        ui.button("More")
            .on_press(|this| this.liked.more = Some(State::default()));
        ui.text_field("Search").bind(&self.liked.search);
        if let Some(more) = &self.liked.more {
            ui.text_field("More of it").bind(more);
        }
        ui.text_field("Plain").bind(&self.plain);
    }

    fn remember(&self) -> impl Serialize {
        &self.liked
    }
}

#[test]
fn every_remembered_state_takes_what_was_typed_before_a_step() {
    let mut screen = open_screen::<Liking>(four());
    screen.press("More");
    screen.press("Next");
    for (label, shown) in [("Search", "late"), ("More of it", "late"), ("Plain", "")] {
        let id = screen.element("textField", label)["id"].clone();
        screen.say(json!({ "type": "change", "id": id, "value": "late", "seen": 3 }));
        assert_eq!(
            screen.element("textField", label)["value"],
            json!(shown),
            "{label}"
        );
    }
}

/// Stores a title until `Fill`, which refuses the one of the first file.
struct Checking {
    viewer: Viewer,
    is_full: Rc<Cell<bool>>,
}

impl Screen for Checking {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            viewer: cx.viewer()?,
            is_full: Rc::default(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |_| {
                if let Some(next) = next {
                    viewer.show(&next).await?;
                }
                Ok(())
            })
        });
        ui.button("Fill").on_press(|this| this.is_full.set(true));
        ui.text_field("Title").value("").on_change(|this, _| {
            let is_first = this.viewer.file().display_name() == "b.txt";
            let is_full = Rc::clone(&this.is_full);
            Self::work(async move |_| {
                std::future::poll_fn(|_| match is_first && is_full.get() {
                    true => Poll::Ready(()),
                    false => Poll::Pending,
                })
                .await;
                Err(crate::screen::Error::new("Disk full"))
            })
        });
    }
}

#[test]
fn a_refusal_that_comes_after_the_step_stands_above_and_not_in_the_field_of_the_next_file() {
    for typed_there in [false, true] {
        let mut screen = open_screen::<Checking>(four());
        screen.enter("Title", "of b");
        screen.press("Next");
        assert_eq!(told(&screen), ["c.txt"]);
        if typed_there {
            screen.enter("Title", "of c");
        }
        screen.press("Fill");
        assert_eq!(screen.element("textField", "Title").get("error"), None);
        assert_eq!(screen.element("banner", "")["text"], "Disk full");
    }
}

/// Saves a title until `Fail`, which refuses the save of "a".
struct Saving {
    viewer: Viewer,
    fails: Rc<Cell<bool>>,
}

impl Screen for Saving {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            viewer: cx.viewer()?,
            fails: Rc::default(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |_| {
                if let Some(next) = next {
                    viewer.show(&next).await?;
                }
                Ok(())
            })
        });
        ui.button("Fail").on_press(|this| this.fails.set(true));
        ui.text_field("Title")
            .value("")
            .on_change(|this, typed| {
                let fails = Rc::clone(&this.fails);
                Self::work(async move |_| {
                    if typed != "a" {
                        return Ok(());
                    }
                    std::future::poll_fn(|_| match fails.get() {
                        true => Poll::Ready(()),
                        false => Poll::Pending,
                    })
                    .await;
                    Err(crate::screen::Error::new("Conflict"))
                })
            })
            .on_submit(|_| ());
    }
}

#[test]
fn a_save_that_fails_after_a_newer_one_of_the_same_field_is_told_only_when_that_was_an_enter() {
    for (enters, steps) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut screen = open_screen::<Saving>(four());
        let id = screen.element("textField", "Title")["id"].clone();
        screen.say(json!({ "type": "change", "id": id, "value": "a" }));
        screen.say(match enters {
            true => json!({ "type": "submit", "id": id }),
            false => json!({ "type": "change", "id": id, "value": "ab" }),
        });
        if steps {
            screen.press("Next");
        }
        screen.press("Fail");
        let is_told = screen.texts().contains(&"Conflict".to_owned());
        assert_eq!(is_told, enters, "enters: {enters}, steps: {steps}");
    }
}

/// Everything but the step fails.
struct Failing {
    viewer: Viewer,
}

impl Screen for Failing {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            viewer: cx.viewer()?,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text(self.viewer.file().display_name());
        let next = self.viewer.around().next;
        ui.button("Next").on_press(move |this| {
            let (viewer, next) = (this.viewer.clone(), next.clone());
            Self::work(async move |_| {
                if let Some(next) = next {
                    viewer.show(&next).await?;
                }
                Ok(())
            })
        });
        ui.button("Save").on_press(|_| Self::refuse("Disk full"));
        ui.text_field("Title")
            .value("")
            .on_change(|_, _| Self::refuse("Disk full"));
    }
}

#[test]
fn an_error_that_the_user_has_not_seen_before_a_step_stands_above_and_one_they_have_goes() {
    for (kind, label) in [("button", "Save"), ("textField", "Title")] {
        for when in ["at once", "unseen", "seen"] {
            let mut screen = open_screen::<Failing>(four());
            let id = screen.element(kind, label)["id"].clone();
            let fails = match kind {
                "button" => json!({ "type": "press", "id": id }),
                _ => json!({ "type": "change", "id": id, "value": "x" }),
            };
            let mut next = json!({ "type": "press", "id": screen.element("button", "Next")["id"] });
            if when == "at once" {
                screen.send([fails, next], 500);
            } else {
                screen.send([fails], 500);
                if when == "unseen" {
                    next["seen"] = json!(1);
                }
                screen.send([next], 500);
            }
            assert_eq!(told(&screen), ["c.txt"]);
            assert_eq!(screen.element(kind, label).get("error"), None);
            let is_above = screen.texts().contains(&"Disk full".to_owned());
            assert_eq!(is_above, when != "seen", "{kind}, {when}");
        }
    }
}
