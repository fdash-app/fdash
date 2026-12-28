//! Parts beside each other, borders that move, and two arrangements of one place.
use super::page::{Page, refused, shown};
use crate::screen::testing::Room;
use crate::screen::{Area, State};

#[test]
fn a_part_is_the_same_in_both_arrangements_by_its_key_or_its_line() {
    let screen = shown(|page, ui| {
        let field = |ui: &mut Area<Page>| {
            ui.text_field("Name").bind(&page.text);
        };
        ui.by_room(
            |ui| {
                ui.column(field);
                ui.key("go").button("Go").on_press(|_| ());
            },
            |ui| {
                ui.key("go").button("Go").on_press(|_| ());
                field(ui);
            },
        );
    });
    let updates = screen.updates();
    let elements = updates[0]["elements"].as_array().unwrap();
    for kind in ["textField", "button"] {
        let alike = elements.iter().filter(|one| one["type"] == kind);
        assert_eq!(alike.count(), 1, "{kind}");
    }
}

#[test]
fn a_part_that_is_not_alike_in_both_is_refused() {
    let why = refused(|_, ui| {
        ui.by_room(
            |ui| {
                ui.key("k").text("a");
            },
            |ui| {
                ui.key("k").text("b");
            },
        );
    });
    assert!(why.contains("but not alike"), "{why}");
    let why = refused(|_, ui| {
        ui.by_room(
            |ui| {
                ui.key("k").text("a");
                ui.column(|ui| {
                    ui.key("k").text("a");
                });
            },
            |_| (),
        );
    });
    assert!(why.contains("have the key 'k'"), "{why}");
}

#[test]
fn a_filter_that_has_no_choice_left_is_refused() {
    let why = refused(|_, ui| {
        let none: [(String, &str); 0] = [];
        ui.filter("Topic", none).bind(&State::new(String::new()));
    });
    assert!(why.contains("The filter 'Topic' has no choices"), "{why}");
}

#[test]
fn a_size_that_nobody_could_draw_is_refused() {
    let why = refused(|_, ui| {
        ui.column(|_| ()).units(0.5);
    });
    assert!(why.contains("`units` is 0.5"), "{why}");
    let why = refused(|_, ui| {
        ui.row(|_| ()).at_least(1.3);
    });
    assert!(why.contains("`at_least` is 1.3"), "{why}");
    let why = refused(|_, ui| {
        ui.column(|_| ()).shares(0);
    });
    assert!(why.contains("`shares` is 0,"), "{why}");
}

#[test]
fn a_border_is_the_users_alone_or_kept_by_the_screen() {
    let left = State::new(25.0);
    let mut screen = shown(move |_, ui| {
        ui.row(|row| {
            row.column(|ui| {
                ui.text(format!("{} percent", left.get()));
            });
            row.splitter().bind(&left);
            row.column(|_| ());
            row.splitter();
            row.column(|_| ());
        });
        let left = left.shared();
        ui.button("Back").on_press(move |_| left.set(25.0));
    });
    screen.move_splitter("", 38.5);
    assert!(screen.texts().contains(&"38.5 percent".to_owned()));
    screen.press("Back");
    assert!(screen.texts().contains(&"25 percent".to_owned()));
    let why = refused(|_, ui| {
        ui.row(|row| {
            row.splitter().bind(&State::new(0.4));
        });
    });
    assert!(why.contains("a percentage from 1 to 99, not 0.4"), "{why}");
}

#[test]
fn a_border_keeps_its_name_while_the_parts_before_it_come_and_go() {
    let mut screen = shown(|page, ui| {
        ui.row(|row| {
            if page.is_on {
                row.column(|_| ()).units(8);
                row.splitter();
            }
            row.column(|_| ());
            row.key("list").splitter();
            row.column(|_| ());
        });
        ui.button("Show").on_press(|page| page.is_on = true);
    });
    let borders = |updates: &[serde_json::Value]| -> Vec<serde_json::Value> {
        let elements = updates.last().unwrap()["elements"]
            .as_array()
            .unwrap()
            .iter();
        let row = elements.filter(|one| one["type"] == "row").last().unwrap();
        row["children"].as_array().unwrap().clone()
    };
    let closed = borders(&screen.updates());
    screen.press("Show");
    let open = borders(&screen.updates());
    assert_eq!(open.get(2..), Some(closed.as_slice()));
}

#[test]
fn a_bar_has_a_name_for_who_does_not_see_it() {
    let screen = shown(|_, ui| {
        ui.bar(|_| ()).label("Tools for the shelves");
    });
    let bar = screen.element("bar", "Tools for the shelves");
    assert_eq!(bar["label"], "Tools for the shelves");
    assert_eq!(Room::default(), Room::Wide);
}
