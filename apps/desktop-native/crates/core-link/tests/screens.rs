//! A described screen of the public sample plugin through a real core: it opens, a cell and a field are edited, and what
//! the plugin takes or refuses is shown.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use std::fs;
use std::process::Command;

use fdash_app_model::screen::client::Phase;
use fdash_app_model::screen::drawn::RowView;
use fdash_app_model::screen::{DraftValue, Id, label_of};
use fdash_app_model::{App, Event, LiveScreen, ScreenAct, Spot};
use fdash_contracts::ScreenElement;
use support::{Desk, core_executable, folder, names, repository};

fn screen(app: &App) -> Option<&LiveScreen> {
    let screen = app.screen(app.active_side())?;
    (*screen.client.phase() == Phase::Open).then_some(screen)
}

/// The element with this label.
fn labelled(app: &App, label: &str) -> Option<Id> {
    let elements = &screen(app)?.client.view()?.screen.elements;
    let mut found = elements
        .iter()
        .filter(|one| label_of(Some(one)).to_string_lossy() == label);
    found
        .next()
        .map(|one| fdash_app_model::screen::id_of(one).clone())
}

fn row(app: &App, at: i64) -> Option<RowView> {
    let table = labelled(app, "Tracks")?;
    let screen = screen(app)?;
    app.screen_row(screen, &table, at, &screen.room(&table))
}

fn title(app: &App, at: i64) -> String {
    let row = row(app, at);
    let cell = row.and_then(|row| row.cells.into_iter().next());
    cell.map(|cell| cell.text).unwrap_or_default()
}

fn has_text(app: &App, text: &str) -> bool {
    let view = screen(app).and_then(|screen| screen.client.view());
    view.is_some_and(|view| {
        view.screen.elements.iter().any(
            |one| matches!(one, ScreenElement::Text(one) if one.text.to_string_lossy() == text),
        )
    })
}

fn act(desk: &mut Desk, act: ScreenAct) {
    let side = desk.app.active_side();
    desk.send(Event::Screen { side, act });
}

#[test]
#[expect(clippy::print_stderr, reason = "says that it was skipped")]
fn works_in_a_screen_of_a_plugin_through_a_real_core() {
    let Some(executable) = core_executable() else {
        eprintln!("skipped: no fdash-server; build it with `pnpm build:rust` or set FDASH_SERVER");
        return;
    };
    let folder = folder("screens");
    let plugin = folder.join("state/plugins/sample-screens/1.0.0");
    let built = Command::new("node")
        .arg("tooling/sample-screens/build.mjs")
        .arg(&plugin)
        .current_dir(repository())
        .status();
    assert!(built.unwrap().success());
    let mut desk = Desk::new(&folder, executable);
    let open = "plugin:sample-screens.open-library";
    desk.until("the plugin", |app| !app.button(open).text.is_empty());
    desk.until("the root", |app| names(app) == ["media"]);
    desk.keys(&["Enter"]);
    desk.until("the folder", |app| names(app).len() == 3);
    desk.send(Event::Run(open.to_owned()));
    desk.until("the first rows", |app| title(app, 1) == "Track 0");
    assert_eq!(title(&desk.app, 0), "Album 0");

    // The cursor begins in the table; the first row is the name of an album.
    desk.keys(&["ArrowDown", "Enter"]);
    let edited = desk.app.edited_text().unwrap();
    assert_eq!(
        (edited.label.as_str(), edited.text.as_str()),
        ("Title", "Track 0")
    );
    desk.send(Event::TextEdited("bad".to_owned()));
    desk.keys(&["Enter"]);
    desk.until("the refusal", |app| {
        let error = row(app, 1).and_then(|row| row.cells[0].error.clone());
        error.is_some_and(|error| error.contains("Not this one."))
    });
    assert_eq!(title(&desk.app, 1), "bad");

    // Enter went to the next row; back, and another title is taken.
    desk.keys(&["ArrowUp", "Enter"]);
    desk.send(Event::TextEdited("Dawn".to_owned()));
    desk.keys(&["Enter"]);
    desk.until("the change", |app| has_text(app, "1 changed, 0 ticked"));
    assert_eq!(title(&desk.app, 1), "Dawn");
    assert_eq!(row(&desk.app, 1).unwrap().cells[0].error, None);

    // The field above the table.
    let search = labelled(&desk.app, "Search").unwrap();
    act(&mut desk, ScreenAct::Focus(Spot::Part(search.clone())));
    assert_eq!(desk.app.edited_text().unwrap().label, "Search");
    desk.send(Event::TextEdited("dawn".to_owned()));
    desk.until("the found one", |app| {
        let screen = screen(app).unwrap();
        let table = labelled(app, "Tracks").and_then(|id| screen.table(&id));
        table.is_some_and(|table| table.row_count == 2) && title(app, 1) == "Dawn"
    });
    let value = screen(&desk.app).unwrap().value(&search);
    assert_eq!(value, Some(DraftValue::Text("dawn".into())));

    // Rows far away come once they are on the screen.
    desk.send(Event::TextEdited(String::new()));
    desk.until("all rows", |app| title(app, 2) == "Track 1");
    let table = labelled(&desk.app, "Tracks").unwrap();
    assert!(row(&desk.app, 5_000).is_none());
    act(
        &mut desk,
        ScreenAct::RowsSeen {
            table: table.clone(),
            first: 5_000,
            end: 5_020,
            width: 80.0,
        },
    );
    desk.until("the rows in the middle", |app| row(app, 5_010).is_some());

    // A button by its keys, outside a field.
    act(&mut desk, ScreenAct::Focus(Spot::Part(table)));
    desk.chord("KeyZ", "z");
    desk.until("the undo", |app| has_text(app, "0 changed, 0 ticked"));

    assert_eq!(desk.app.message(), None);
    drop(desk);
    fs::remove_dir_all(&folder).unwrap();
}
