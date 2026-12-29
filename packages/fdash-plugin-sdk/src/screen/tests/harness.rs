//! The test harness, as the tests of a plugin use it.
use serde_json::{Value, json};

use super::notes::Notes;
use super::page::{Page, shown};
use super::samples::contacts::Contacts;
use super::samples::duplicates::Duplicates;
use super::samples::importer::Importer;
use super::samples::shelf::Shelf;
use super::samples::shortcuts::Pages;
use super::samples::tags::Tags;
use crate::screen::testing::{Options, Room, file, open_screen};
use crate::screen::{Error, Job, Screen, TaskStatus};

fn tracks() -> Value {
    json!([
        { "path": "a", "artist": "ABBA", "title": "Waterloo", "year": 1974 },
        { "path": "b", "artist": "Blur", "title": "Parklife" },
    ])
}

fn job(status: TaskStatus) -> Job {
    Job {
        job_id: "job-1".to_owned(),
        status,
        ..Job::default()
    }
}

/// The README is where an author begins, so its examples are screens that are built and tried.
#[test]
fn the_readme_has_the_examples() {
    let readme = include_str!("../../../README.md");
    for example in [
        include_str!("../../../samples/src/greeting.rs"),
        include_str!("notes.rs"),
    ] {
        let (first, code) = example.split_once('\n').unwrap();
        assert!(readme.contains(code.trim()), "{first}");
    }
}

#[test]
fn the_longer_example_of_the_readme_works() {
    let mut screen = open_screen::<Notes>(Options::default());
    screen.press("Add");
    screen.press("Create");
    assert_eq!(
        screen.element("button", "Create")["error"],
        "Give it a title"
    );
    for title in ["Dune", "Emma"] {
        screen.enter("Title", title);
        screen.press("Create");
        screen.press("Add");
    }
    screen.dismiss("New note");
    screen.table("Notes").cursor("1");
    screen.enter("Stars", "4");
    screen.enter("Text", "Read it");
    screen.enter("Starred", true);
    assert_eq!(screen.table("Notes").rows().len(), 1);
    screen.pass(1000);
    let next = Options::default()
        .kv("notes", screen.kv("notes").unwrap())
        .state(screen.state());
    let mut again = open_screen::<Notes>(next);
    assert_eq!(again.table("Notes").cell("1", "Stars"), "4");
    assert_eq!(again.table("Notes").rows().len(), 1);
}

#[test]
fn a_task_fills_a_table_whose_cells_are_edited() {
    let options = Options::default().kv("tracks", tracks());
    let mut screen = open_screen::<Tags>(options.files([file("music", ["a.mp3"])]));
    assert!(
        screen
            .texts()
            .contains(&"Read the files to see their tags.".to_owned())
    );
    screen.press("Read again");
    assert_eq!(screen.element("button", "Read again")["busy"], true);
    assert_eq!(
        screen.calls()[0]["input"]["files"][0]["displayName"],
        "a.mp3"
    );
    screen.job(&job(TaskStatus::Succeeded));
    let mut table = screen.table("Tracks");
    assert_eq!(table.cell("a", "Year"), "1974");
    table.edit("b", "Year", "1994");
    assert_eq!(table.cell("b", "Year"), "1994");
    table.edit("b", "Year", "soon");
    assert_eq!(table.row("b")["cells"][2]["error"], "Not a number");
    table.press("a", "Remove");
    assert_eq!(table.rows().len(), 1);
}

#[test]
fn a_failed_task_says_why() {
    let mut screen = open_screen::<Tags>(Options::default());
    screen.press("Read again");
    screen.job(&Job {
        error: Some("No such disk".to_owned()),
        ..job(TaskStatus::Failed)
    });
    assert_eq!(
        screen.element("button", "Read again")["error"],
        "No such disk"
    );
    assert_eq!(
        screen.element("banner", "")["text"],
        "Reading tags: No such disk"
    );
    assert_eq!(
        screen.log(),
        ["warn A handler of the screen failed: No such disk"]
    );
}

#[test]
fn a_screen_comes_back_with_its_state() {
    let mut screen = open_screen::<Importer>(Options::default());
    screen.enter("Address", "https://example.com");
    screen.pass(300);
    let state = screen.state();
    screen.close();
    let screen = open_screen::<Importer>(Options::default().state(state));
    assert_eq!(
        screen.element("textField", "Address")["value"],
        "https://example.com"
    );
}

#[test]
fn a_test_answers_for_fdash() {
    let groups = json!([{ "id": "g", "size": "1 KB", "copies": [{
        "key": "k", "name": "a.txt", "folder": "/", "path": { "rootId": "r", "mounts": [], "segments": [] },
    }] }]);
    let options = Options::default().kv("groups", groups).on_call(|call| {
        let is_it = call["name"] == "showFile";
        is_it.then(|| Err(Error::new("The file is gone")))
    });
    let mut screen = open_screen::<Duplicates>(options);
    screen.table("Files with copies").open("g");
    screen.press("Show the first");
    assert_eq!(
        screen.element("button", "Show the first")["error"],
        "The file is gone"
    );
    screen.open_card("Which one stays?", "k");
    assert_eq!(screen.element("cards", "")["items"][0]["selected"], true);
    screen.dismiss("");
    assert_eq!(screen.element("details", "")["open"], Value::Null);
}

#[test]
fn rows_are_selected_and_changed_together() {
    let contact =
        |id: &str| json!({ "id": id, "team": "one", "isListed": false, "name": id, "phone": id });
    let options = Options::default().kv(
        "contacts",
        json!([contact("1"), contact("2"), contact("3")]),
    );
    let mut screen = open_screen::<Contacts>(options);
    screen.table("Contacts").select_to("1", "2");
    assert_eq!(screen.element("textField", "Phone")["mixed"], true);
    screen.enter("Phone", "112");
    assert_eq!(screen.table("Contacts").cell("2", "Phone"), "112");
    assert_eq!(screen.kv("contacts").unwrap()[2]["phone"], "3");
    screen.shortcut("undo");
    assert_eq!(screen.table("Contacts").cell("2", "Phone"), "2");
}

#[test]
fn both_arrangements_have_the_same_field() {
    for room in [Room::Wide, Room::Narrow] {
        let mut screen = open_screen::<Shelf>(Options::default().room(room));
        screen.enter("Search", "dun");
        assert_eq!(screen.table("Books").rows().len(), 1);
        screen.table("Books").cursor("dune");
        screen.enter("Note", "sand");
        screen.move_splitter("Width of the shelves", 40.0);
        assert_eq!(
            screen.element("splitter", "Width of the shelves")["value"],
            40
        );
        screen.press("Lend");
        screen.dismiss("Lend a book");
        assert_eq!(screen.element("textField", "Note")["value"], "sand");
    }
}

#[test]
fn a_shortcut_shows_a_field_and_goes_there() {
    let names = [
        "find", "wrap", "next", "previous", "forget", "order", "kind", "help",
    ];
    let mut screen = open_screen::<Pages>(Options::default().shortcuts(names));
    screen.shortcut("find");
    assert_eq!(screen.calls()[0]["field"], "find");
    // The field is there now, so its keys are the user interface's alone, however long they are held.
    screen.hold_shortcut("find", 2);
    // Nor does the plugin hear of those of a select, a filter and a link.
    for name in ["order", "kind", "help"] {
        screen.shortcut(name);
    }
    assert_eq!(screen.calls().len(), 1);
    screen.shortcut("wrap");
    screen.shortcut("next");
    assert!(screen.texts().contains(&"Page 2 of 3, wrapped".to_owned()));
}

#[test]
fn focus_finds_what_fdash_finds_a_filter_too_and_with_an_open_dialog_only_what_is_in_it() {
    let mut screen = shown(|page, ui| {
        ui.key("kind")
            .filter("Kind", [("", "All"), ("new", "New")])
            .bind(&page.text);
        ui.button("Kind first").on_press(|_| Page::focus("kind"));
        ui.button("Ask").on_press(|page| page.is_on = true);
        if page.is_on {
            ui.column(|ui| {
                ui.dialog("Sure?", |ui| {
                    ui.button("Behind").on_press(|_| Page::focus("kind"));
                })
                .on_close(|page| page.is_on = false);
            });
        }
    });
    screen.press("Kind first");
    assert_eq!(screen.calls()[0]["field"], "kind");
    assert!(
        screen
            .element("button", "Kind first")
            .get("error")
            .is_none()
    );
    screen.press("Ask");
    screen.press("Behind");
    let why = screen.element("button", "Behind")["error"].to_string();
    assert!(
        why.contains("no field or text with the key 'kind'"),
        "{why}"
    );
}

#[test]
#[should_panic(expected = "The manifest names no shortcut")]
fn a_shortcut_that_is_not_in_the_manifest_ends_the_test() {
    open_screen::<Pages>(Options::default().shortcuts(["find"]));
}

#[test]
#[should_panic(expected = "The screen has no button 'Red again', but 'Read again', 'Write tags'")]
fn what_is_not_there_ends_the_test() {
    open_screen::<Tags>(Options::default()).press("Red again");
}
