//! What was typed for one record never gets into another.
use serde_json::{Value, json};

use super::page::{Page, change, dropped, hear, heard, press, shown};
use crate::screen::testing::Opened;
use crate::screen::{About, Work};

/// Names shown one at a time; dropped files go to the next one.
fn names() -> Opened<Page> {
    shown(|page, ui| {
        let at = page.at;
        ui.row(|row| {
            row.column(|ui| {
                ui.text("All");
            });
            row.details("Name", &at, |ui| {
                ui.text_field("Name")
                    .value(format!("name {at}"))
                    .on_change(move |_, typed| hear(format!("{at} {typed}")));
            })
            .on_close(|_| ())
            .actions(|buttons| {
                buttons
                    .button("Store")
                    .on_press(move |_| hear(format!("{at} pressed")));
            });
        });
        ui.button("Other").on_press(|_| ());
    })
}

fn has(screen: &Opened<Page>, text: &str) -> bool {
    screen.texts().iter().any(|one| one.contains(text))
}

#[test]
fn a_text_for_one_record_is_not_written_into_the_next_one() {
    let mut screen = names();
    let first = screen.id("textField", "Name");
    screen.send([dropped(), change(&first, "Ada")], 30);
    assert_ne!(screen.id("textField", "Name"), first);
    assert_eq!(heard(), Vec::<String>::new());
    assert!(has(&screen, "not stored: Ada"));
    screen.enter("Name", "Grace");
    assert_eq!(heard(), ["1 Grace"]);
}

#[test]
fn a_lost_text_is_told_until_the_user_puts_it_away() {
    let mut screen = names();
    let mut typed = change(&screen.id("textField", "Name"), "Ada");
    typed["seen"] = 1.into();
    screen.send([dropped()], 30);
    screen.send([dropped()], 30);
    let other = press(&screen.id("button", "Other"));
    screen.send([typed, other], 30);
    assert!(has(&screen, "not stored: Ada"));
    screen.press("Other");
    assert!(has(&screen, "not stored: Ada"));
    screen.send([press("failure.close")], 30);
    assert!(!has(&screen, "not stored: Ada"));
}

#[test]
fn a_button_at_the_title_stays_the_same_but_not_a_press_for_another_record() {
    let mut screen = names();
    let store = screen.id("button", "Store");
    screen.send([dropped(), press(&store)], 30);
    assert_eq!(heard(), Vec::<String>::new());
    assert_eq!(screen.id("button", "Store"), store);
    screen.press("Store");
    assert_eq!(heard(), ["1 pressed"]);
}

#[test]
fn records_with_long_keys_have_different_fields_in_any_order() {
    let keys = ["a", "b"].map(|end| "x".repeat(500) + end);
    let mut screen = shown(move |page, ui| {
        let about = match page.at {
            0 => (&keys[0]).into(),
            1 => About::all(&keys),
            _ => About::all(keys.iter().rev()),
        };
        ui.row(|row| {
            row.details("Some", about, |ui| {
                ui.text("One");
            })
            .on_close(|_| ());
        });
    });
    let one = screen.id("text", "One");
    screen.send([dropped()], 30);
    let both = screen.id("text", "One");
    assert_ne!(both, one);
    screen.send([dropped()], 30);
    assert_eq!(screen.id("text", "One"), both);
}

#[test]
fn a_lost_text_outlives_a_view_that_fails() {
    let mut screen = shown(|page, ui| {
        ui.button("One").on_press(|_| ());
        if page.at == 1 {
            ui.column(|_| ()).units(0.5);
        }
    });
    screen.send([change("9", "Ada")], 30);
    assert!(has(&screen, "not stored: Ada"));
    screen.send([dropped()], 30);
    assert!(has(&screen, "could not be drawn again"));
    screen.send([dropped()], 30);
    assert!(has(&screen, "not stored: Ada"));
    let told = |update: &Value| update["elements"].as_array().map(Vec::len);
    assert!(
        screen
            .updates()
            .iter()
            .all(|update| told(update) != Some(0))
    );
}

#[test]
fn the_author_hears_of_a_key_that_typing_changes() {
    let mut screen = shown(|page, ui| {
        let name = page.text.get();
        ui.row(|row| {
            row.details("File", &name, |ui| {
                ui.text_field("Name").bind(&page.text);
            })
            .on_close(|_| -> Work<Page> { unreachable!() });
        });
    });
    screen.enter("Name", "new.txt");
    screen.enter("Name", "newer.txt");
    let log = screen.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(
        log[0].starts_with("warn") && log[0].contains("changed while 'Name' was typed into"),
        "{log:?}"
    );
    assert_eq!(
        screen.element("textField", "Name")["value"],
        json!("newer.txt")
    );
}
