//! A screen whose view a test writes by itself.
use std::cell::RefCell;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::screen::testing::host::TestHost;
use crate::screen::testing::{Opened, Options, TestSession, open_screen};
use crate::screen::{Area, Cx, Result, Screen, Shortcuts, State};

pub(super) type View = Box<dyn Fn(&Page, &mut Area<Page>)>;

thread_local! {
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
}

pub(super) struct Page {
    view: View,
    /// One more for each time that files are dropped.
    pub at: usize,
    pub is_on: bool,
    pub text: State<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    text: State<String>,
}

impl Screen for Page {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        cx.on_files_dropped(|page, _| page.at += 1);
        cx.on_plan(|_, plan, state| hear(format!("{plan} {state:?}")));
        cx.on_settings_changed(|_| hear("settings"));
        let Saved { text } = cx.saved_state();
        Ok(Self {
            view: VIEW.take().unwrap(),
            at: 0,
            is_on: false,
            text,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        (self.view)(self, ui);
    }

    fn shortcuts(&self, _keys: &mut Shortcuts<Self>) {}

    fn saved_state(&self) -> impl Serialize {
        json!({ "text": self.text })
    }
}

/// What the handlers of a test told.
pub(super) fn heard() -> Vec<String> {
    HEARD.take()
}

pub(super) fn hear(what: impl Into<String>) {
    HEARD.with_borrow_mut(|heard| heard.push(what.into()));
}

#[track_caller]
pub(super) fn shown(view: impl Fn(&Page, &mut Area<Page>) + 'static) -> Opened<Page> {
    shown_with(Options::default(), view)
}

#[track_caller]
pub(super) fn shown_with(
    options: Options,
    view: impl Fn(&Page, &mut Area<Page>) + 'static,
) -> Opened<Page> {
    HEARD.take();
    VIEW.set(Some(Box::new(view)));
    open_screen(options)
}

/// As it is without the harness, which answers every call.
pub(super) fn bare(view: impl Fn(&Page, &mut Area<Page>) + 'static) -> TestSession<Page> {
    VIEW.set(Some(Box::new(view)));
    let mut session = TestSession::open(TestHost::default(), &json!({}));
    session.pass(30);
    session
}

/// Why a screen with this view cannot be opened.
pub(super) fn refused(view: impl Fn(&Page, &mut Area<Page>) + 'static) -> String {
    bare(view).failed().unwrap().message().to_owned()
}

pub(super) fn press(id: &str) -> Value {
    json!({ "type": "press", "id": id })
}

pub(super) fn change(id: &str, value: &str) -> Value {
    json!({ "type": "change", "id": id, "value": value })
}

pub(super) fn dropped() -> Value {
    json!({ "type": "files", "files": [] })
}
