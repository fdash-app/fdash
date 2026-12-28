//! More than a screen can take.
use super::page::Page;
use super::page::{hear, press, refused, shown};
use crate::screen::Screen;

fn long(count: usize) -> Vec<String> {
    let long = "ž".repeat(900);
    (0..count).map(|at| format!("{at} {long}")).collect()
}

#[test]
fn the_screen_stays_as_it_was_and_the_user_hears_why() {
    let files = long(700);
    let mut screen = shown(move |page, ui| {
        ui.button("Move").on_press(|page| page.is_on = !page.is_on);
        ui.text("Music");
        for file in files.iter().filter(|_| page.is_on) {
            ui.text(file);
        }
    });
    screen.press("Move");
    let told = screen.element("banner", "")["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        told.starts_with("The screen could not be drawn again: What changed is "),
        "{told}"
    );
    assert!(
        told.ends_with(" KiB, and a screen can take 512 KiB at once"),
        "{told}"
    );
    assert!(screen.texts().contains(&"Music".to_owned()));
    screen.change_setting("other", 1);
    let log = screen.log();
    assert_eq!(
        log.iter()
            .filter(|line| line.contains("What changed is"))
            .count(),
        1,
        "{log:?}"
    );
    screen.press("Move");
    assert!(!screen.texts().contains(&told));
}

#[test]
fn a_first_view_that_is_too_much_ends_the_screen() {
    let files = long(700);
    let why = refused(move |_, ui| {
        for file in &files {
            ui.text(file);
        }
    });
    assert!(why.contains("a screen can take 512 KiB at once"), "{why}");
}

#[test]
fn an_input_that_is_too_long_says_so_at_its_button_and_others_go_one_by_one() {
    let mut screen = shown(|_, ui| {
        ui.button("Move all").on_press(|_| {
            Page::work(async |cx| cx.start_task("move", long(400), "Move").await.map(drop))
        });
        for _ in 0..3 {
            ui.button("Move some").on_press(|_| {
                Page::work(async |cx| {
                    cx.start_task("move", long(150), "Move")
                        .await
                        .map(|_| hear("moved"))
                })
            });
        }
    });
    screen.press("Move all");
    let all = screen.element("button", "Move all");
    let why = "The input of the task is 706 KiB, and a screen can take 512 KiB at once";
    assert_eq!(all["error"], why);
    let before = screen.updates().len();
    let updates = screen.updates();
    let elements = updates
        .iter()
        .filter_map(|update| update["elements"].as_array())
        .flatten();
    let some = elements.filter(|one| one["label"] == "Move some" && one["type"] == "button");
    let ids: std::collections::BTreeSet<_> = some.map(|one| one["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 3);
    screen.send(ids.into_iter().map(press), 30);
    let tasks = |update: &serde_json::Value| {
        let calls = update["calls"].as_array().into_iter().flatten();
        calls.filter(|call| call["name"] == "startTask").count()
    };
    let updates = screen.updates();
    let calls = updates[before..].iter().map(tasks);
    let calls: Vec<_> = calls.filter(|count| *count > 0).collect();
    assert_eq!(calls, [1, 1, 1]);
}

#[test]
fn a_saved_state_that_is_too_large_is_told_until_it_fits_again() {
    let mut screen = shown(|page, ui| {
        ui.text_field("Text").bind(&page.text);
    });
    screen.enter("Text", "x".repeat(20_000));
    screen.pass(1000);
    let told = screen.element("banner", "")["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(told.contains("saved state"), "{told}");
    screen.enter("Text", "y");
    screen.pass(1000);
    assert!(!screen.texts().contains(&told));
    assert_eq!(screen.state().unwrap()["text"], "y");
}
