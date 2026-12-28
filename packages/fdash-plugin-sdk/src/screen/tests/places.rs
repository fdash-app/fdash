//! What identifies a part that has no key: the file, the line and the column that wrote it.
use super::page::{Page, dropped, shown};
use crate::screen::{Area, Controls, State};

// Two files whose helpers stand at the same line and column.
#[path = "places/one.rs"]
mod one;
#[path = "places/two.rs"]
mod two;

#[test]
fn helpers_at_the_same_line_of_two_files_write_two_parts() {
    let mut screen = shown(|page, ui| {
        one::field(ui, &page.text);
        two::field(ui);
    });
    let (first, second) = (
        screen.id("textField", "First"),
        screen.id("textField", "Second"),
    );
    assert_ne!(first, second);
    let at = |id: &str| id.split_once('f').unwrap().0.to_owned();
    assert_eq!(at(&first), at(&second), "they have to stand at one line");
    screen.enter("First", "a");
    assert_eq!(screen.element("textField", "First")["value"], "a");
    assert_eq!(screen.element("textField", "Second")["value"], "");
}

fn plain(ui: &mut Area<Page>, label: &str) {
    ui.text_field(label).value("").on_change(|_, _| ());
}

#[track_caller]
fn tracked(ui: &mut Area<Page>, label: &str) {
    ui.text_field(label).value("").on_change(|_, _| ());
}

#[test]
fn a_method_that_tracks_its_caller_keeps_the_place_of_each_call() {
    let mut screen = shown(|page, ui| {
        if page.at > 0 {
            tracked(ui, "Year");
        }
        tracked(ui, "City");
    });
    let before = screen.id("textField", "City");
    screen.send([dropped()], 30);
    screen.element("textField", "Year");
    assert_eq!(screen.id("textField", "City"), before);
    assert_eq!(screen.log(), Vec::<String>::new());
}

#[test]
fn the_author_hears_of_a_method_whose_earlier_call_came() {
    let mut screen = shown(|page, ui| {
        if page.at > 0 {
            plain(ui, "Year");
        }
        plain(ui, "City");
    });
    screen.send([dropped()], 30);
    let log = screen.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(
        log[0].contains("places.rs") && log[0].contains("#[track_caller]"),
        "{log:?}"
    );
}

fn search(ui: &mut impl Controls<Page>, text: &State<String>) {
    ui.text_field("Search").bind(text);
    ui.button("Clear")
        .on_press(|page: &mut Page| page.text.set(String::new()));
}

#[test]
fn one_method_writes_into_an_area_and_into_a_bar() {
    let mut screen = shown(|page, ui| {
        if page.at == 0 {
            search(ui, &page.text);
        } else {
            ui.bar(|bar| search(bar, &page.text));
        }
    });
    for _ in 0..2 {
        screen.enter("Search", "dune");
        assert_eq!(screen.element("textField", "Search")["value"], "dune");
        screen.press("Clear");
        assert_eq!(screen.element("textField", "Search")["value"], "");
        screen.send([dropped()], 30);
    }
}
