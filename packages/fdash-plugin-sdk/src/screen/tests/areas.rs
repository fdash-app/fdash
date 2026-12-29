//! Parts beside each other, borders that move, and two arrangements of one place.
use super::page::{Page, refused, shown};
use crate::screen::testing::{Opened, Room};
use crate::screen::{Area, Icon, Menu, Screen, Show, State, Tone};
use serde_json::{Value, json};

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
fn a_filter_that_has_no_choice_left_is_left_out() {
    let screen = shown(|page, ui| {
        ui.bar(|bar| {
            let none: [(String, &str); 0] = [];
            bar.key("none")
                .filter("Topic", none)
                .bind(&page.text)
                .disabled(true);
            bar.key("text").text("b");
        });
    });
    let updates = screen.updates();
    let elements = updates[0]["elements"].as_array().unwrap();
    let of = |kind: &str| elements.iter().find(|one| one["type"] == kind);
    assert!(of("filter").is_none());
    assert_eq!(
        of("bar").unwrap()["children"],
        json!([of("text").unwrap()["id"]])
    );
}

#[test]
fn the_author_is_told_once_what_works_but_is_better_otherwise() {
    let mut screen = shown(|page, ui| {
        let many = (0..8).map(|at| (at.to_string(), format!("Choice {at}")));
        ui.filter("Topic", many).bind(&page.text);
        ui.button("Again").on_press(|page| page.at += 1);
        ui.column(|ui| ui.text(format!("{} times", page.at)))
            .units(1.3)
            .at_least(2.25);
    });
    screen.press("Again");
    let log = screen.log();
    let says = [
        "The filter 'Topic' has more than 7 choices",
        "`units` is 1.3, and units go in halves, so it counts as 1.5",
        "`at_least` is 2.25, and units go in halves, so it counts as 2.5",
    ];
    assert_eq!(log.len(), says.len(), "{log:?}");
    for (line, said) in log.iter().zip(says) {
        assert!(line.contains(said), "{line}");
    }
}

#[test]
fn a_size_that_nobody_could_draw_is_refused() {
    let why = refused(|_, ui| {
        ui.column(|_| ()).units(0.5);
    });
    assert!(why.contains("`units` is 0.5"), "{why}");
    let why = refused(|_, ui| {
        ui.row(|_| ()).at_least(200.2);
    });
    assert!(why.contains("`at_least` is 200.2"), "{why}");
    let why = refused(|_, ui| {
        ui.row(|_| ()).units(f64::NAN);
    });
    assert!(why.contains("`units` is NaN"), "{why}");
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

/// The last description of the screen itself.
fn root(screen: &Opened<Page>) -> Value {
    screen.element("screen", "")
}

#[test]
fn the_header_is_what_the_screen_writes_and_may_come_and_go() {
    let mut screen = shown(|page, ui| {
        if !page.is_on {
            ui.header(|header| {
                header.title("Books");
                header.spacer();
                header.text_field("Year").bind(&page.text);
            });
        }
        ui.button("Hide").on_press(|page| page.is_on = true);
    });
    let id = root(&screen)["header"].clone();
    let header = screen.element("bar", "");
    assert_eq!(header["id"], id);
    assert_eq!(header["children"].as_array().unwrap().len(), 3);
    assert_eq!(screen.element("text", "Books")["style"], "title");
    // It is no part of what stands below each other.
    assert_eq!(root(&screen)["children"].as_array().unwrap().len(), 1);
    screen.press("Hide");
    assert_eq!(root(&screen).get("header"), None);
    assert!(!screen.texts().contains(&"Books".to_owned()));
}

#[test]
fn a_header_stands_once_and_in_the_screen_itself() {
    let inside = refused(|_, ui| {
        ui.column(|ui| {
            ui.header(|header| header.title("Books"));
        });
    });
    assert!(inside.contains("stands in the screen itself"), "{inside}");
    let twice = refused(|_, ui| {
        ui.header(|header| header.title("Books"));
        ui.header(|header| header.title("Films"));
    });
    assert!(twice.contains("A screen has one `ui.header`"), "{twice}");
}

/// Made on its own, as a plugin does that puts it into several places.
fn tools(page: &Page) -> Menu<'_, Page> {
    Page::menu(|menu| {
        menu.button("Find")
            .on_press(|page| page.is_on = !page.is_on)
            .icon(Icon::Search)
            .show(Show::Always)
            .open(page.is_on);
        menu.separator();
        menu.select("Order", [("title", "By title"), ("year", "By year")])
            .bind(&page.text)
            .show(Show::Never);
    })
}

#[test]
fn a_menu_is_made_on_its_own_and_stands_where_it_is_put() {
    let mut screen = shown(|page, ui| {
        ui.header(|header| {
            header.menu(tools(page));
        });
        ui.bar(|bar| {
            bar.menu(tools(page).label("Tools for the books"));
        });
        ui.button("Next").on_press(|page| page.is_on = !page.is_on);
    });
    let named = screen.element("menu", "Tools for the books");
    assert_eq!(named["children"].as_array().unwrap().len(), 3);
    let updates = screen.updates();
    let all = updates[0]["elements"].as_array().unwrap();
    let of = |kind: &str| {
        all.iter()
            .filter(|one| one["type"] == kind)
            .collect::<Vec<_>>()
    };
    assert_eq!((of("menu").len(), of("separator").len()), (2, 2));
    let shows: Vec<_> = of("select").iter().map(|one| one["show"].clone()).collect();
    assert_eq!(shows, [json!("never"), json!("never")]);
    for find in of("button").iter().filter(|one| one["label"] == "Find") {
        assert_eq!(
            (&find["icon"], &find["show"]),
            (&json!("search"), &json!("always"))
        );
        // A button that says nothing of a part is another one than a button whose part is closed.
        assert_eq!(find["open"], false);
    }
    screen.press("Next");
    let updates = screen.updates();
    let changed = updates.last().unwrap()["elements"].as_array().unwrap();
    assert!(
        changed
            .iter()
            .filter(|one| one["label"] == "Find")
            .all(|one| one["open"] == true)
    );
}

#[test]
#[expect(deprecated, reason = "authors still have the words of 0.7.0")]
fn the_words_of_0_7_0_say_the_same_in_those_of_today() {
    let screen = shown(|_, ui| {
        ui.text("a").quiet();
        ui.text("b").status().strong();
    });
    let updates = screen.updates();
    let said = |at: usize| {
        let mut element = updates[0]["elements"][at].clone();
        element.as_object_mut().unwrap().remove("id");
        element
    };
    assert_eq!(
        said(0),
        json!({ "type": "text", "text": "a", "tone": "quiet" })
    );
    assert_eq!(
        said(1),
        json!({ "type": "text", "text": "b", "announce": true, "strong": true })
    );
}

#[test]
fn a_closure_may_end_with_a_finished_part() {
    let screen = shown(|_, ui| {
        ui.header(|header| header.title("Books").tone(Tone::Info));
        ui.row(|row| row.column(|ui| ui.line(|line| line.text("low"))));
    });
    let updates = screen.updates();
    let elements = updates[0]["elements"].as_array().unwrap();
    assert!(elements.iter().any(|one| one["type"] == "line"));
}
