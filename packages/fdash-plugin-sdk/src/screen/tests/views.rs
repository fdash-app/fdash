//! What stands where when a handler or the view fails.
use serde_json::json;

use super::page::{hear, heard, press, refused, shown};
use crate::screen::testing::Opened;
use crate::screen::{Area, Error, Screen};

use super::page::Page;

const FAILURE: &str = "No such file";

fn names(page: &Page, ui: &mut Area<Page>) {
    let all: &'static [&'static str] = match page.at {
        0 => &["a", "b"],
        1 => &["a", "b", "a"],
        _ => &["a"],
    };
    ui.table("Names", all, |name| *name)
        .columns(|columns| {
            columns.column("Name", |name| *name);
        })
        .on_open(|_, _| Page::refuse(FAILURE));
    ui.button("Twice").on_press(|page| page.at = 1);
    ui.button("Once").on_press(|page| page.at = 2);
}

#[test]
fn a_failure_without_a_place_stays_until_the_user_puts_it_away() {
    let mut screen = shown(names);
    screen.table("Names").open("a");
    screen.pass(1000);
    assert_eq!(screen.element("banner", "")["text"], FAILURE);
    screen.change_setting("other", 1);
    assert_eq!(screen.element("banner", "")["text"], FAILURE);
    screen.send([press("failure.close")], 30);
    assert!(!screen.texts().contains(&FAILURE.to_owned()));
}

#[test]
fn a_refusal_above_the_screen_stays_until_the_user_does_something_that_had_seen_it() {
    let mut screen = shown(|page, ui| {
        ui.button("Hide").on_press(|page| page.is_on = true);
        ui.button("Other").on_press(|_| ());
        if !page.is_on {
            ui.button("Save").on_press(|_| ());
        }
    });
    let id = |screen: &Opened<Page>, label| {
        let id = &screen.element("button", label)["id"];
        id.as_str().unwrap().to_owned()
    };
    let is_told = |screen: &Opened<Page>| {
        let mut texts = screen.texts().into_iter();
        texts.any(|text| text.contains("did not count"))
    };
    let other = id(&screen, "Other");
    let all = ["Hide", "Save", "Other"].map(|label| press(&id(&screen, label)));
    screen.send(all, 30);
    assert!(is_told(&screen));
    screen.say(json!({ "type": "press", "id": other, "seen": 1 }));
    assert!(is_told(&screen));
    screen.press("Other");
    assert!(!is_told(&screen));
}

#[test]
fn a_failure_of_a_button_that_is_gone_stands_above_all() {
    let mut screen = shown(|page, ui| {
        if page.at > 0 {
            ui.text("Next");
            return;
        }
        ui.button("Import").on_press(|_| {
            Page::work(async |cx| {
                let (told, wait) = later(&cx);
                hear("waits");
                wait.await;
                drop(told);
                Err(Error::new("No space left"))
            })
        });
        ui.button("Go on").on_press(|page| page.at = 1);
    });
    let both = ["Import", "Go on"].map(|label| press(&screen.id("button", label)));
    screen.send(both, 0);
    assert_eq!(heard(), ["waits"]);
    assert!(!screen.texts().contains(&"No space left".to_owned()));
    screen.pass(1000);
    assert_eq!(screen.element("banner", "")["text"], "No space left");
}

/// Ends after half a second.
fn later(cx: &crate::screen::Cx<Page>) -> (crate::screen::Timer, impl Future<Output = ()> + use<>) {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::task::{Poll, Waker};
    let over = Rc::new((Cell::new(false), Cell::new(None::<Waker>)));
    let ends = Rc::clone(&over);
    let timer = cx.after(500, move |_| {
        ends.0.set(true);
        if let Some(waker) = ends.1.take() {
            waker.wake();
        }
    });
    let wait = std::future::poll_fn(move |context| {
        over.1.set(Some(context.waker().clone()));
        if over.0.get() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    });
    (timer, wait)
}

#[test]
fn a_view_that_fails_leaves_the_last_one_and_goes_on_when_it_can() {
    let mut screen = shown(names);
    screen.press("Twice");
    let problem = "The screen could not be drawn again: Two rows of the table 'Names' have the key 'a'; give each a `key` of its own";
    assert_eq!(screen.element("banner", "")["text"], problem);
    assert_eq!(screen.element("table", "Names")["rowCount"], 2);
    screen.press("Once");
    assert!(!screen.texts().contains(&problem.to_owned()));
    assert_eq!(screen.element("table", "Names")["rowCount"], 1);
}

#[test]
fn a_first_view_that_fails_ends_the_screen() {
    let rows: Vec<_> = (0..5000)
        .map(|at| if at == 4999 { 0 } else { at })
        .collect();
    let why = refused(move |_, ui| {
        ui.table("Many", &rows, |at| at).columns(|columns| {
            columns.column("Id", |at| *at);
        });
    });
    assert!(
        why.contains("Two rows of the table 'Many' have the key '0'"),
        "{why}"
    );
}
