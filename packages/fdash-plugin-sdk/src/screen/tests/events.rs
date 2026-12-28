//! What happens beside the elements, and what the user interface asks again.
use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use super::page::{Page, bare, hear, heard, press, shown, shown_with};
use crate::screen::testing::{Options, TestSession, file};
use crate::screen::{PlanState, Screen, Task, TaskStatus};

#[test]
fn plans_and_settings_are_told_and_paths_go_on_as_they_came() {
    let films = file("media", ["films", "Dune.mkv"]);
    let path = films.path.clone();
    let options = Options::default().files([films]);
    let mut screen = shown_with(options, move |_, ui| {
        let path = path.clone();
        ui.button("Show").on_press(move |_| {
            let path = path.clone();
            Page::work(async move |cx| cx.open_in_viewer(&path).await)
        });
    });
    screen.plan("p", PlanState::Closed);
    screen.change_setting("other", 1);
    screen.press("Show");
    assert_eq!(heard(), ["p Closed", "settings"]);
    let call = &screen.calls()[0];
    assert_eq!(call["name"], "showFile");
    assert_eq!(
        call["path"],
        json!({ "rootId": "media", "segments": ["films", "Dune.mkv"] })
    );
    assert_eq!(call["open"], true);
}

#[test]
fn a_task_that_nobody_knows_any_more_has_ended() {
    let task: Rc<RefCell<Option<Task>>> = Rc::default();
    let followed = Rc::clone(&task);
    let mut screen = shown(move |_, ui| {
        ui.button("Follow").on_press({
            let followed = Rc::clone(&followed);
            move |_| {
                let followed = Rc::clone(&followed);
                Page::work(async move |cx| {
                    let task = cx.follow_task("j", "Importing");
                    hear(format!("{:?}", task.status()));
                    followed.replace(Some(task));
                    Ok(())
                })
            }
        });
        if let Some(task) = &*followed.borrow() {
            ui.progress(task);
        }
    });
    screen.press("Follow");
    assert_eq!(heard(), ["Queued"]);
    let task = task.borrow();
    let task = task.as_ref().unwrap();
    assert_eq!(task.status(), TaskStatus::Unknown);
    assert!(!task.is_running());
}

#[test]
fn a_call_without_an_answer_goes_out_again_when_the_user_interface_lost_it() {
    let mut session = bare(|_, ui| {
        ui.button("Add").on_press(|_| {
            Page::work(async |cx| {
                hear(cx.choose_files("").await?.len().to_string());
                Ok(())
            })
        });
    });
    // Those since the last look.
    let mut known = 0;
    let mut asked = |session: &TestSession<Page>| -> Vec<Value> {
        let updates = &session.host.0.borrow().updates;
        let new = updates
            .iter()
            .skip(std::mem::replace(&mut known, updates.len()));
        let calls = new
            .filter_map(|update| update["calls"].as_array())
            .flatten();
        calls
            .filter(|call| call["name"] == "chooseFiles")
            .cloned()
            .collect()
    };
    let button = {
        let updates = &session.host.0.borrow().updates;
        let mut elements = updates[0]["elements"].as_array().unwrap().iter();
        let button = elements.find(|one| one["type"] == "button").unwrap();
        button["id"].as_str().unwrap().to_owned()
    };
    session.say([press(&button)], 30);
    let first = asked(&session);
    assert_eq!(first.len(), 1);
    session.say([json!({ "type": "repeat" })], 30);
    assert_eq!(asked(&session), first);
    let answer = json!({ "type": "answer", "call": first[0]["id"], "result": { "files": [] } });
    session.say([answer], 30);
    assert_eq!(heard(), ["0"]);
    session.say([json!({ "type": "repeat" })], 30);
    assert_eq!(asked(&session), Vec::<Value>::new());
}

#[test]
fn a_dialog_is_on_its_way_out_while_its_handler_works() {
    let options = Options::default().on_call(|call| {
        hear(call["name"].as_str().unwrap());
        None
    });
    let mut screen = shown_with(options, |page, ui| {
        if !page.is_on {
            ui.dialog("Sure?", |_| ()).on_close(|_| {
                Page::work(async |cx| {
                    cx.open_settings().await?;
                    cx.update(|page| page.is_on = true);
                    Ok(())
                })
            });
        }
        ui.text("Below");
    });
    let id = screen.id("dialog", "Sure?");
    screen.dismiss("");
    let updates = screen.updates();
    let was_busy = updates.iter().any(|update| {
        let elements = update["elements"].as_array().into_iter().flatten();
        elements
            .into_iter()
            .any(|one| one["id"] == *id && one["busy"] == true)
    });
    assert!(was_busy);
    assert!(!screen.texts().contains(&"Sure?".to_owned()));
}
