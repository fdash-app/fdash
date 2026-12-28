//! What the user did to an element that is another one by now does not count.
use serde_json::json;

use super::page::{change, dropped, hear, heard, press, shown};

#[test]
fn a_button_with_another_label_is_another_one() {
    let mut screen = shown(|page, ui| {
        let label = if page.at == 0 { "Next" } else { "Delete" };
        let is_first = page.at == 0;
        ui.button(label).on_press(move |page| {
            page.at = 1;
            if !is_first {
                hear("deleted");
            }
        });
    });
    let id = screen.id("button", "Next");
    screen.send([press(&id), press(&id)], 30);
    let mut late = press(&id);
    late["seen"] = 1.into();
    screen.send([late], 30);
    assert_eq!(heard(), Vec::<String>::new());
    screen.press("Delete");
    assert_eq!(heard(), ["deleted"]);
}

#[test]
fn the_next_step_has_another_button_with_the_same_label() {
    let mut screen = shown(|page, ui| {
        ui.step(&page.at.to_string(), |ui| {
            ui.button("Next").on_press(|page| {
                page.at += 1;
                hear("next");
            });
        });
    });
    let id = screen.id("button", "Next");
    screen.send([press(&id), press(&id)], 30);
    assert_eq!(heard(), ["next"]);
}

#[test]
fn what_was_typed_goes_into_no_other_field() {
    let mut screen = shown(|page, ui| {
        let label = if page.at == 0 {
            "Name"
        } else {
            "Folder to delete"
        };
        ui.text_field(label)
            .value("")
            .on_change(|_, typed| hear(typed));
    });
    let id = screen.id("textField", "Name");
    screen.send([dropped(), change(&id, "Ada")], 30);
    assert_eq!(heard(), Vec::<String>::new());
}

#[test]
fn a_table_stays_the_same_when_only_its_label_changes() {
    let names = ["a".to_owned()];
    let mut screen = shown(move |page, ui| {
        // The names outlive the screen.
        ui.table(format!("{} selected", page.at), &names, |name| name)
            .columns(|columns| {
                columns.column("Name", |name| name);
            })
            .selected(|_| page.at > 0, |page, _, _| page.at += 1);
    });
    let id = screen.id("table", "0 selected");
    let select = json!({ "type": "select", "id": id, "row": "a", "selected": true });
    let mut late = select.clone();
    late["seen"] = 1.into();
    screen.send([select], 30);
    screen.send([late], 30);
    assert!(screen.texts().contains(&"2 selected".to_owned()));
}

#[test]
fn the_author_hears_once_of_a_label_that_changed_under_the_user() {
    let mut screen = shown(|page, ui| {
        ui.text_field("Name")
            .value("")
            .on_change(|page, _| page.at += 1);
        ui.button(format!("Write {}", page.at)).on_press(|_| ());
    });
    let (field, button) = (
        screen.id("textField", "Name"),
        screen.id("button", "Write 0"),
    );
    for _ in 0..2 {
        screen.send([change(&field, "a"), press(&button)], 30);
    }
    let log = screen.log();
    let told: Vec<_> = log.iter().filter(|line| line.contains("became")).collect();
    assert_eq!(told.len(), 1, "{log:?}");
    assert!(told[0].contains("'Write 0' became 'Write 1'"), "{told:?}");
}

#[test]
fn the_author_hears_once_of_a_loop_whose_parts_change_places() {
    let mut screen = shown(|page, ui| {
        let mut names = ["Emma", "Dune"];
        names.rotate_left(page.at % 2);
        for name in names {
            ui.text_field(name).value("").on_change(|_, _| ());
        }
    });
    for _ in 0..3 {
        screen.send([dropped()], 30);
    }
    let log = screen.log();
    let told: Vec<_> = log.iter().filter(|line| line.contains("who.rs")).collect();
    assert_eq!(told.len(), 1, "{log:?}");
    let mut screen = shown(|page, ui| {
        let mut names = ["Emma", "Dune"];
        names.rotate_left(page.at % 2);
        for name in names {
            ui.key(name).text_field(name).value("").on_change(|_, _| ());
        }
    });
    let before = screen.id("textField", "Emma");
    screen.send([dropped()], 30);
    assert_eq!(screen.id("textField", "Emma"), before);
    assert_eq!(screen.log(), Vec::<String>::new());
}
