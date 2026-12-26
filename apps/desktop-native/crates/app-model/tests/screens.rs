//! The sessions of the described screens' branch (`shared/screens`): what a plugin sent leads to the screen it meant,
//! and what the user did makes the messages the sessions hold.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use fdash_app_model::screen::{Element, Screen, ScreenAction, UpdateLost};
use fdash_json::Json;
use support::Vector;

const SESSIONS: [&str; 3] = [
    include_str!("../../../shared/screens/duplicates.json"),
    include_str!("../../../shared/screens/rename.json"),
    include_str!("../../../shared/screens/tags.json"),
];

/// The screen after the steps up to one with `updates` applied.
fn played(session: &str, steps: usize) -> Screen {
    let session = Vector(Json::parse(session).unwrap());
    let mut screen = Screen::default();
    for step in session.get("steps").items().iter().take(steps) {
        for update in step.get("updates").items() {
            screen.apply(&update.0).unwrap();
        }
    }
    screen
}

fn known(screen: &Screen, ids: &[String]) {
    for id in ids {
        let element = screen
            .element(id)
            .unwrap_or_else(|| panic!("{id} is missing"));
        assert_ne!(*element, Element::Unknown, "{id}");
        match element {
            Element::Group { children }
            | Element::Section { children, .. }
            | Element::Toolbar { children }
            | Element::Footer { children }
            | Element::Dialog { children, .. }
            | Element::Banner { children, .. } => known(screen, children),
            Element::Split { main, details, .. } => {
                known(screen, main);
                known(
                    screen,
                    details.as_ref().map_or(&[][..], |(_, children)| children),
                );
            }
            _ => {}
        }
    }
}

#[test]
fn every_step_of_the_sessions_is_whole() {
    for session in SESSIONS {
        let count = Vector(Json::parse(session).unwrap())
            .get("steps")
            .items()
            .len();
        for steps in 1..=count {
            let screen = played(session, steps);
            assert!(!screen.root().is_empty());
            known(&screen, screen.root());
        }
    }
}

#[test]
fn a_table_keeps_only_the_rows_it_has() {
    let screen = played(SESSIONS[0], 6);
    let names: Vec<_> = screen
        .rows("1.main.0")
        .map(|(_, row)| row.cells[0].text.clone())
        .collect();
    assert_eq!(names, ["a.jpg", "b.jpg"]);
    // The filter then leaves one.
    let screen = played(SESSIONS[0], 11);
    assert_eq!(screen.rows("1.main.0").count(), 1);
}

#[test]
fn a_press_makes_the_message_of_the_contract() {
    let press = |id: &str| ScreenAction::Press {
        id: id.to_owned(),
        action: None,
    };
    let mut screen = played(SESSIONS[0], 1);
    let message = screen.message(&press("1.main.0.0")).unwrap().to_text();
    assert_eq!(
        message,
        r#"{"type":"press","n":1,"id":"1.main.0.0","seen":1}"#
    );
    // Disabled, and one that is not there.
    assert_eq!(screen.message(&press("2.1")), None);
    assert_eq!(screen.message(&press("nothing")), None);
    let row = ("b.mp3".to_owned(), "Remove".to_owned());
    let mut tags = played(SESSIONS[2], 7);
    let id = "2".to_owned();
    assert!(
        tags.message(&ScreenAction::Press {
            id,
            action: Some(row)
        })
        .is_some()
    );
}

#[test]
fn a_lost_update_is_noticed() {
    let mut screen = played(SESSIONS[0], 1);
    let later = Json::parse(r#"{"version":9,"answers":0}"#).unwrap();
    assert_eq!(screen.apply(&later), Err(UpdateLost));
}
