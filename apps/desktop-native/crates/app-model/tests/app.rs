//! What a user does and sees, through events and view models, against a core in memory.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use fdash_app_model::view::{BodyView, PathView};
use fdash_app_model::{
    CoreCall, DialogPart, Event, JobKind, PointerButton, RowPress, Side, SortKey,
};
use fdash_contracts::{Contract as _, WsServerMessage};
use fdash_json::Json;
use support::core::{Desk, job};

/// The left panel in `/work`.
fn in_work() -> Desk {
    let mut desk = Desk::new(None);
    desk.keys(&["ArrowDown", "Enter"]);
    desk
}

fn names(desk: &Desk, side: Side) -> Vec<String> {
    desk.app
        .rows(side, 0..100)
        .into_iter()
        .map(|row| row.text)
        .collect()
}

fn cursor(desk: &Desk) -> String {
    let rows = desk.app.rows(desk.app.active_side(), 0..100);
    rows.into_iter()
        .find(|row| row.is_cursor)
        .map(|row| row.text)
        .unwrap_or_default()
}

fn marked(desk: &Desk) -> Vec<String> {
    let rows = desk.app.rows(desk.app.active_side(), 0..100).into_iter();
    rows.filter(|row| row.is_marked)
        .map(|row| row.text)
        .collect()
}

fn told(desk: &mut Desk, json: &str) {
    let message = WsServerMessage::parse(Json::parse(json).unwrap());
    let message = message.unwrap_or_else(|issues| panic!("{issues:?} in {json}"));
    desk.send(Event::Core(Box::new(message)));
}

fn job_told(desk: &mut Desk, status: &str, more: &str) {
    let job = job("j1", status, more);
    told(
        desk,
        &format!(r#"{{"type":"job.updated","version":7,"seq":1,"payload":{{"job":{job}}}}}"#),
    );
}

const CONFLICT: &str = r#","question":{"kind":"conflict","questionId":"q1","source":{"rootId":"work","segments":["a.txt"]},"target":{"rootId":"work","segments":["dst","a.txt"]},"sourceSize":2048,"targetSize":10}"#;

#[test]
fn starts_with_the_roots_and_walks_down_and_up() {
    let mut desk = Desk::new(None);
    assert_eq!(names(&desk, Side::Left), ["media", "work"]);
    desk.keys(&["ArrowDown", "Enter"]);
    assert_eq!(
        names(&desk, Side::Left),
        [
            "..",
            "docs",
            "src",
            "Notes.txt",
            "photo2.jpg",
            "photo10.jpg",
            "readme.md"
        ]
    );
    assert_eq!(cursor(&desk), "docs");
    desk.keys(&["End"]);
    assert_eq!(cursor(&desk), "readme.md");
    desk.keys(&["Home", "ArrowDown", "ArrowDown", "Enter"]);
    assert_eq!(names(&desk, Side::Left), ["..", "lib.rs", "main.rs"]);
    // Up again, on the folder that was left.
    desk.keys(&["Backspace"]);
    assert_eq!(cursor(&desk), "src");
    let PathView::Crumbs(crumbs) = desk.app.path(Side::Left) else {
        panic!("crumbs")
    };
    let shown: Vec<_> = crumbs
        .iter()
        .map(|crumb| (crumb.text.as_str(), crumb.is_ahead))
        .collect();
    assert_eq!(shown, [("/", false), ("work", false), ("src", true)]);
}

#[test]
fn typing_narrows_the_list_until_escape() {
    let mut desk = in_work();
    desk.keys(&["p", "h", "o"]);
    assert_eq!(
        names(&desk, Side::Left),
        ["..", "photo2.jpg", "photo10.jpg"]
    );
    assert_eq!(cursor(&desk), "photo2.jpg");
    let status = desk.app.status(Side::Left);
    assert_eq!(
        (status.text.as_str(), status.filter.as_deref()),
        ("2 of 6 items", Some("pho"))
    );
    desk.keys(&["Backspace"]);
    assert_eq!(desk.app.status(Side::Left).filter.as_deref(), Some("ph"));
    desk.keys(&["ArrowDown", "Escape"]);
    assert_eq!(names(&desk, Side::Left).len(), 7);
    assert_eq!(cursor(&desk), "photo10.jpg");
}

#[test]
fn insert_marks_and_moves_on() {
    let mut desk = in_work();
    desk.keys(&["Insert", "Insert"]);
    assert_eq!(marked(&desk), ["docs", "src"]);
    assert_eq!(cursor(&desk), "Notes.txt");
    desk.keys(&["Insert"]);
    assert_eq!(desk.app.status(Side::Left).text, "3 of 6 selected, 10 B");
    desk.keys(&["*"]);
    assert_eq!(marked(&desk), ["photo2.jpg", "photo10.jpg", "readme.md"]);
    desk.keys(&["/"]);
    assert!(marked(&desk).is_empty());
    desk.keys(&["Shift+ArrowDown", "Shift+ArrowDown"]);
    assert_eq!(marked(&desk), ["photo2.jpg", "photo10.jpg", "readme.md"]);
    desk.keys(&["Shift+ArrowUp"]);
    assert_eq!(marked(&desk), ["photo2.jpg", "photo10.jpg"]);
}

#[test]
fn a_filter_unmarks_what_it_hides() {
    let mut desk = in_work();
    desk.keys(&["Ctrl+A", "p", "h", "Escape"]);
    assert_eq!(marked(&desk), ["photo2.jpg", "photo10.jpg"]);
}

#[test]
fn the_mouse_moves_the_cursor_marks_and_opens() {
    let mut desk = in_work();
    let press = RowPress {
        side: Side::Left,
        row: 3,
        button: PointerButton::Primary,
        ctrl: false,
        shift: false,
        clicks: 1,
        is_held: false,
    };
    desk.send(Event::Row(press));
    assert_eq!(
        (cursor(&desk).as_str(), marked(&desk).len()),
        ("Notes.txt", 0)
    );
    desk.send(Event::Row(RowPress {
        row: 5,
        shift: true,
        ..press
    }));
    assert_eq!(marked(&desk), ["Notes.txt", "photo2.jpg", "photo10.jpg"]);
    desk.send(Event::Row(RowPress {
        row: 4,
        button: PointerButton::Secondary,
        ..press
    }));
    assert_eq!(marked(&desk), ["Notes.txt", "photo10.jpg"]);
    desk.send(Event::Row(RowPress {
        row: 1,
        button: PointerButton::Middle,
        ..press
    }));
    let tabs = desk.app.tabs(Side::Left);
    assert_eq!(
        tabs.iter()
            .map(|tab| tab.title.name.as_str())
            .collect::<Vec<_>>(),
        ["work", "docs"]
    );
    assert!(tabs[0].is_current);
    desk.send(Event::Row(RowPress {
        row: 2,
        clicks: 2,
        ..press
    }));
    assert_eq!(names(&desk, Side::Left), ["..", "lib.rs", "main.rs"]);
}

#[test]
fn a_column_sorts_and_the_cursor_stays() {
    let mut desk = in_work();
    desk.keys(&["End"]);
    desk.send(Event::SortBy(SortKey::Ext));
    assert_eq!(
        names(&desk, Side::Left),
        [
            "..",
            "docs",
            "src",
            "photo2.jpg",
            "photo10.jpg",
            "readme.md",
            "Notes.txt"
        ]
    );
    assert_eq!(cursor(&desk), "readme.md");
    desk.send(Event::SortBy(SortKey::Ext));
    assert_eq!(desk.app.columns(Side::Left)[1].descending, Some(true));
    assert_eq!(names(&desk, Side::Left)[3], "Notes.txt");
}

#[test]
fn copies_to_the_other_panel() {
    let mut desk = in_work();
    desk.keys(&["Tab", "Enter", "Tab", "End", "F5"]);
    let dialog = desk.app.dialog().unwrap();
    assert_eq!(dialog.title, "Copy");
    assert_eq!(dialog.lines, ["Copy 1 item to the target folder?"]);
    assert_eq!(dialog.field.as_ref().unwrap().text, "/media");
    assert_eq!(dialog.focus, DialogPart::Button(1));
    // Around to the field, on to the choice, there to "Overwrite", and Enter.
    desk.keys(&["Tab", "Tab", "ArrowDown", "Enter"]);
    assert!(desk.app.dialog().is_none());
    let sent = desk
        .calls
        .iter()
        .rev()
        .find(|call| matches!(call, CoreCall::Transfer { .. }));
    let Some(CoreCall::Transfer {
        sources,
        target,
        policy,
        ..
    }) = sent
    else {
        panic!("a transfer")
    };
    assert_eq!(sources[0].to_string(), "/work/readme.md");
    assert_eq!(
        (target.to_string().as_str(), policy.as_str()),
        ("/media", "overwrite")
    );
    assert_eq!(desk.app.job_bar(desk.now)[0].kind, JobKind::Done);
}

#[test]
fn a_target_that_is_no_folder_stays_in_the_dialog() {
    let mut desk = in_work();
    desk.keys(&["End", "F6"]);
    desk.type_text("nonsense");
    desk.keys(&["Enter"]);
    assert_eq!(
        desk.app.dialog().unwrap().error.as_deref(),
        Some("“nonsense” is not a folder.")
    );
    desk.keys(&["Escape"]);
    assert!(desk.app.dialog().is_none());
}

#[test]
fn a_new_folder_gets_the_cursor() {
    let mut desk = in_work();
    desk.keys(&["F7"]);
    desk.type_text("new");
    desk.folders
        .get_mut("/work")
        .unwrap()
        .push("new/".to_owned());
    desk.keys(&["Enter"]);
    assert_eq!(cursor(&desk), "new");
}

#[test]
fn what_was_deleted_hands_the_cursor_on() {
    let mut desk = in_work();
    desk.keys(&["ArrowDown", "ArrowDown", "F8"]);
    assert_eq!(
        desk.app.dialog().unwrap().lines,
        ["Delete 1 item? This cannot be undone."]
    );
    desk.folders
        .get_mut("/work")
        .unwrap()
        .retain(|name| name != "Notes.txt");
    desk.keys(&["Enter"]);
    assert_eq!(cursor(&desk), "photo2.jpg");
}

#[test]
fn a_job_asks_and_is_answered() {
    let mut desk = in_work();
    job_told(&mut desk, "waitingInput", CONFLICT);
    let dialog = desk.app.dialog().unwrap().clone();
    assert_eq!(dialog.title, "Item exists");
    assert_eq!(
        dialog.details[1],
        ("Incoming".to_owned(), "2 KiB".to_owned())
    );
    // Put off, it waits on its tile.
    desk.keys(&["Escape"]);
    assert!(desk.app.dialog().is_none());
    let tile = desk.app.job_bar(desk.now)[0].clone();
    assert_eq!(
        (tile.kind, tile.lead),
        (JobKind::Asking, Some("job.answer"))
    );
    desk.send(Event::RunJob {
        command: "job.answer".to_owned(),
        job: "j1".to_owned(),
    });
    desk.send(Event::DialogToggled);
    desk.send(Event::DialogPressed(2));
    let Some(CoreCall::AnswerJob { answer, .. }) = desk.calls.last() else {
        panic!("an answer")
    };
    assert_eq!(
        answer.to_text(),
        r#"{"questionId":"q1","resolution":"overwrite","applyToAll":true}"#
    );
    assert!(desk.app.dialog().is_none());
}

#[test]
fn a_finished_job_leaves_the_bar_and_a_failed_one_stays() {
    let mut desk = in_work();
    job_told(&mut desk, "running", "");
    assert_eq!(desk.app.job_bar(desk.now)[0].status, "Running, 42 %");
    assert_eq!(
        desk.app.job_bar(desk.now)[0].label,
        "Copy \"a.txt\" to /work/dst"
    );
    job_told(&mut desk, "succeeded", "");
    assert_eq!(desk.app.next_wake(), Some(4000));
    assert_eq!(desk.app.job_bar(3999).len(), 1);
    assert!(desk.app.job_bar(4000).is_empty());
    let failed = r#"{"id":"j2","#;
    let job = job(
        "j2",
        "failed",
        r#","error":{"code":"NO_SPACE","message":"full"}"#,
    );
    assert!(job.starts_with(failed));
    let message = |status: &str| job.replace("\"failed\"", status);
    for status in ["\"running\"", "\"failed\""] {
        let job = message(status);
        told(
            &mut desk,
            &format!(r#"{{"type":"job.updated","version":7,"seq":2,"payload":{{"job":{job}}}}}"#),
        );
    }
    assert_eq!(
        desk.app.job_bar(99_999)[0].status,
        "Failed: There is not enough space."
    );
    assert!(
        desk.app
            .message()
            .unwrap()
            .text
            .starts_with("Failed: Copy \"a.txt\"")
    );
}

#[test]
fn a_file_opens_beside_and_closes_back() {
    let mut desk = in_work();
    desk.keys(&["End", "F3"]);
    assert_eq!(desk.app.active_side(), Side::Right);
    let BodyView::Text(text) = desk.app.body(Side::Right) else {
        panic!("a text")
    };
    assert_eq!(text.body.rows.len(), 3);
    desk.keys(&["Alt+W"]);
    assert_eq!(desk.app.active_side(), Side::Left);
    assert_eq!(cursor(&desk), "readme.md");
}

#[test]
fn a_folder_that_cannot_be_listed_says_why() {
    let mut desk = in_work();
    desk.folders.remove("/work/docs");
    desk.keys(&["Enter"]);
    let BodyView::Notice { detail, .. } = desk.app.body(Side::Left) else {
        panic!("a notice")
    };
    assert_eq!(
        detail.as_deref(),
        Some("The item does not exist (any more).")
    );
    desk.keys(&["Backspace"]);
    assert_eq!(cursor(&desk), "docs");
}

/// Whether each question for a folder came with a tag, since the last look.
fn known(desk: &mut Desk) -> Vec<bool> {
    let calls = std::mem::take(&mut desk.calls).into_iter();
    calls
        .filter_map(|call| match call {
            CoreCall::List { known, .. } => Some(known.is_some()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_unchanged_folder_is_not_sent_again() {
    let mut desk = in_work();
    assert_eq!(known(&mut desk), [false]);
    desk.keys(&["Insert"]);
    let (rows, chosen) = (names(&desk, Side::Left), marked(&desk));
    desk.send(Event::WindowFocused);
    assert_eq!(known(&mut desk), [true]);
    assert_eq!(names(&desk, Side::Left), rows);
    assert_eq!(marked(&desk), chosen);

    // What is new comes, and has a tag of its own.
    let files = desk.folders.get_mut("/work").unwrap();
    files.push("new.txt".to_owned());
    desk.send(Event::WindowFocused);
    assert_eq!(names(&desk, Side::Left).len(), rows.len() + 1);
    desk.send(Event::WindowFocused);
    assert_eq!(known(&mut desk), [true, true]);
    assert_eq!(names(&desk, Side::Left).len(), rows.len() + 1);

    // Nothing is known of a folder that could not be read.
    let files = desk.folders.remove("/work").unwrap();
    desk.send(Event::WindowFocused);
    assert!(matches!(desk.app.body(Side::Left), BodyView::Notice { .. }));
    desk.folders.insert("/work".to_owned(), files);
    desk.send(Event::WindowFocused);
    assert_eq!(known(&mut desk), [true, false]);
    assert_eq!(names(&desk, Side::Left).len(), rows.len() + 1);
}

#[test]
fn the_rows_before_stay_until_the_next_folder_is_here() {
    let mut desk = in_work();
    desk.is_slow = true;
    desk.keys(&["ArrowDown", "Enter"]);
    assert_eq!(names(&desk, Side::Left).len(), 7);
    // Keys do nothing to rows that are on their way out.
    desk.keys(&["Insert", "F8"]);
    assert!(desk.app.dialog().is_none());
    desk.answer_waiting();
    assert_eq!(names(&desk, Side::Left), ["..", "lib.rs", "main.rs"]);
}

#[test]
fn the_next_start_opens_the_same_tabs() {
    let mut desk = in_work();
    desk.keys(&["Alt+T", "ArrowDown", "Enter", "Tab", "Enter"]);
    desk.send(Event::SortBy(SortKey::Size));
    desk.send(Event::Split(0.75));
    desk.send(Event::Split(f32::NAN));
    let again = Desk::new(desk.session.clone());
    let titles = |desk: &Desk, side| {
        desk.app
            .tabs(side)
            .into_iter()
            .map(|tab| (tab.title.title, tab.is_active))
            .collect::<Vec<_>>()
    };
    for side in Side::BOTH {
        assert_eq!(titles(&again, side), titles(&desk, side));
    }
    assert_eq!(again.app.split(), 0.75);
    assert_eq!(again.app.active_side(), Side::Right);
    assert_eq!(again.app.columns(Side::Right)[2].descending, Some(false));
    // Text that is no session starts anew.
    assert_eq!(names(&Desk::new(Some("{".to_owned())), Side::Left).len(), 2);
}

#[test]
fn a_menu_runs_what_is_chosen() {
    let mut desk = in_work();
    desk.keys(&["Shift+F10"]);
    let menu = desk.app.menu().unwrap();
    let enabled = menu.items.iter().filter(|item| item.is_enabled);
    let commands: Vec<_> = enabled.map(|item| item.command.as_str()).collect();
    assert_eq!(
        commands,
        [
            "entry.open",
            "entry.openInNewTab",
            "entry.rename",
            "entry.delete",
            "folder.create"
        ]
    );
    assert_eq!(menu.items[8].hint.as_deref(), Some("F2"));
    desk.keys(&["ArrowDown", "ArrowDown", "Enter"]);
    assert!(desk.app.menu().is_none());
    assert_eq!(
        desk.app.dialog().unwrap().field.as_ref().unwrap().text,
        "docs"
    );
}

#[test]
fn a_path_is_typed() {
    let mut desk = in_work();
    desk.send(Event::Run("path.edit".to_owned()));
    assert!(desk.app.is_typing());
    desk.type_text("/media/music/");
    desk.keys(&["Enter"]);
    assert_eq!(names(&desk, Side::Left), ["..", "a.mp3"]);
}
