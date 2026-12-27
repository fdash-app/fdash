//! What a user does with a text in a tab and sees of it, against a core in memory.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use fdash_app_model::text::{
    BarAct, BarView, PieceMark, PointerAct, TextAct, TextAxis, TextBody, TextTool,
};
use fdash_app_model::view::{BodyView, TextView, TextWords};
use fdash_app_model::{Event, Side};
use support::core::Desk;
use support::core::texts::{TestFile, numbered_line};

const SIDE: Side = Side::Right;
const NOTES: &str = "/work/Notes.txt";
const GIB: u64 = 1024 * 1024 * 1024;

/// The file of notes in a panel of 10 rows.
fn opened(mut desk: Desk, columns: usize) -> Desk {
    desk.keys(&["ArrowDown", "Enter", "ArrowDown", "ArrowDown", "F3"]);
    fit(&mut desk, columns);
    desk
}

fn fit(desk: &mut Desk, columns: usize) {
    let rows = 10.0;
    act(desk, TextAct::Sized { rows, columns });
}

fn with_text(bytes: impl Into<Vec<u8>>) -> Desk {
    let mut desk = Desk::new(None);
    desk.contents.put(NOTES, bytes);
    opened(desk, 40)
}

/// A file far larger than what may be loaded: 5 GiB of lines of 64 bytes, each seen whole.
fn with_large() -> Desk {
    let mut desk = Desk::new(None);
    let lines = TestFile::Lines(5 * GIB / 64);
    desk.contents.files.insert(NOTES.to_owned(), lines);
    opened(desk, 80)
}

fn act(desk: &mut Desk, act: TextAct) {
    desk.send(Event::Text { side: SIDE, act });
}

fn press(desk: &mut Desk, tool: TextTool) {
    act(desk, TextAct::Tool(tool));
}

fn move_bar(desk: &mut Desk, by: BarAct) {
    act(desk, TextAct::Bar(TextAxis::Down, by));
}

fn view(desk: &Desk) -> TextView {
    match desk.app.body(SIDE) {
        BodyView::Text(text) => *text,
        other => panic!("a text, not {other:?}"),
    }
}

fn body(desk: &Desk) -> TextBody {
    view(desk).body
}

fn words(desk: &Desk) -> TextWords {
    view(desk).words
}

fn rows(desk: &Desk) -> Vec<String> {
    let rows = body(desk).rows.into_iter();
    rows.map(|row| row.pieces.into_iter().map(|piece| piece.text).collect())
        .collect()
}

fn marked(desk: &Desk, mark: PieceMark) -> Vec<String> {
    let pieces = body(desk).rows.into_iter().flat_map(|row| row.pieces);
    pieces
        .filter(|piece| piece.mark == Some(mark))
        .map(|piece| piece.text)
        .collect()
}

fn down(desk: &Desk) -> BarView {
    body(desk).down.unwrap()
}

fn outcome(desk: &Desk) -> String {
    words(desk).panel.unwrap().outcome
}

fn lines(count: u64) -> String {
    (1..=count).map(|line| format!("line {line}\n")).collect()
}

/// The text of a line of the large file, the first is 1.
fn large(line: u64) -> String {
    numbered_line(line - 1).trim_end().to_owned()
}

#[test]
fn a_small_text_is_shown_with_an_exact_bar() {
    let mut desk = with_text(lines(100));
    let text = body(&desk);
    assert_eq!(words(&desk).status, "792 B · UTF-8");
    assert_eq!(rows(&desk)[..2], ["line 1", "line 2"]);
    assert_eq!(text.rows.len(), 10);
    assert_eq!(text.down.unwrap().share, Some(0.1));
    desk.keys(&["End"]);
    assert_eq!(rows(&desk).last().unwrap(), "line 100");
    assert_eq!(down(&desk).position, 1.0);
    desk.keys(&["Home", "PageDown"]);
    assert_eq!(rows(&desk)[0], "line 10");
    desk.keys(&["ArrowUp"]);
    assert_eq!(rows(&desk)[0], "line 9");
}

#[test]
fn long_lines_wrap_or_scroll_across() {
    let mut desk = with_text("word ".repeat(20) + "\nnext");
    assert_eq!(rows(&desk).len(), 4);
    desk.keys(&["Alt+Z"]);
    assert_eq!(rows(&desk).len(), 2);
    assert!(body(&desk).across.is_some());
    // Saved as the setting of the plugin, for the web app too.
    assert_eq!(desk.contents.options, (false, false));
    desk.keys(&["ArrowRight"]);
    assert!(rows(&desk)[0].starts_with(" word"));
    desk.keys(&["Alt+Z"]);
    assert_eq!((rows(&desk).len(), desk.contents.options.0), (4, true));
}

#[test]
fn an_option_that_cannot_be_saved_goes_back() {
    let mut desk = with_text("a");
    desk.contents.is_saving_refused = true;
    desk.keys(&["Alt+N"]);
    let text = body(&desk);
    assert_eq!(text.number_columns, 0);
    assert_eq!(
        words(&desk).note.unwrap().text,
        "The setting could not be saved."
    );
}

#[test]
fn a_file_of_5_gib_is_read_in_small_parts() {
    let mut desk = with_large();
    assert_eq!(rows(&desk)[0], large(1));
    let count = 5 * GIB / 64;
    desk.keys(&["End"]);
    assert_eq!(rows(&desk)[9], large(count));
    assert_eq!(down(&desk).position, 1.0);
    desk.keys(&["Home"]);
    assert_eq!(rows(&desk)[0], large(1));
    assert_eq!(down(&desk).position, 0.0);
    let reads = desk.contents.reads.iter();
    let read: u64 = reads.map(|(from, to)| to - from).sum();
    assert!(read < 8 * 1024 * 1024, "{read} bytes were read");
}

#[test]
fn the_bar_of_a_large_file_goes_to_any_place_of_it() {
    let mut desk = with_large();
    move_bar(&mut desk, BarAct::Drag(0.5));
    assert_eq!(words(&desk).bar.as_deref(), Some("50 %, 2.5 GiB"));
    move_bar(&mut desk, BarAct::Drop);
    assert!((down(&desk).position - 0.5).abs() < 1e-6);
    let middle = 5 * GIB / 64 / 2;
    let first = rows(&desk)[0].clone();
    assert!(
        (middle - 10..=middle + 1).any(|line| large(line) == first),
        "{first}"
    );
    assert!(words(&desk).place.starts_with("50 %"));
    let count = 5 * GIB / 64;
    move_bar(&mut desk, BarAct::Drag(1.0));
    assert_eq!(rows(&desk)[9], large(count));
    // Beside the thumb a page.
    move_bar(&mut desk, BarAct::Drop);
    move_bar(&mut desk, BarAct::Page { forward: false });
    assert_eq!(rows(&desk)[9], large(count - 9));
}

#[test]
fn scrolling_through_a_large_file_misses_no_line() {
    let mut desk = with_large();
    let mut line: u64 = 1;
    for by in [7, -7] {
        for _ in 0..3000 {
            #[expect(clippy::cast_precision_loss, reason = "a few rows")]
            let rows_by = by as f64;
            act(
                &mut desk,
                TextAct::Scrolled {
                    rows: rows_by,
                    columns: 0.0,
                },
            );
            line = line.checked_add_signed(by).unwrap();
            assert_eq!(rows(&desk)[0], large(line));
        }
    }
}

#[test]
fn numbers_and_a_line_of_a_large_file_come_from_the_core() {
    let mut desk = with_large();
    desk.keys(&["Alt+N", "Ctrl+G"]);
    desk.wait(1000);
    assert_eq!(body(&desk).rows[1].number.as_deref(), Some("2"));
    desk.type_text("40000000");
    desk.keys(&["Enter"]);
    desk.wait(1000);
    // The numbers take some of the columns.
    assert!(rows(&desk)[0].starts_with("line 00040000000 "));
    let text = body(&desk);
    assert_eq!(text.rows[0].number.as_deref(), Some("40000000"));
    assert!(words(&desk).panel.is_none());
}

#[test]
fn searching_marks_counts_and_goes_round() {
    let mut desk = with_text(lines(50));
    desk.keys(&["Ctrl+F"]);
    desk.type_text("LINE 1");
    desk.wait(1000);
    // 1, and 10 to 19.
    assert_eq!(outcome(&desk), "1 of 11");
    assert_eq!(marked(&desk, PieceMark::Current), ["line 1"]);
    desk.keys(&["Enter"]);
    assert_eq!(outcome(&desk), "2 of 11");
    assert!(rows(&desk).contains(&"line 10".to_owned()));
    desk.keys(&["Shift+Enter", "Shift+Enter"]);
    assert!(outcome(&desk).starts_with("11 of 11"));
    desk.keys(&["Alt+C"]);
    desk.wait(1000);
    assert_eq!(outcome(&desk), "Not found");
    // The first Escape closes the panel, the second one the text.
    desk.keys(&["Escape"]);
    assert!(words(&desk).panel.is_none());
    desk.keys(&["Escape"]);
    assert_eq!(desk.app.active_side(), Side::Left);
}

#[test]
fn a_large_file_is_searched_by_the_core() {
    let mut desk = with_large();
    desk.keys(&["Ctrl+F"]);
    desk.type_text("line 00000012345");
    desk.keys(&["Enter"]);
    desk.wait(1000);
    assert_eq!(marked(&desk, PieceMark::Current), ["line 00000012345"]);
    assert!(rows(&desk).contains(&large(12_345)));
}

#[test]
fn an_old_token_is_renewed() {
    let mut desk = with_large();
    desk.keys(&["Alt+N"]);
    desk.wait(1000);
    desk.contents.token += 1;
    desk.keys(&["Ctrl+G"]);
    desk.type_text("77");
    desk.keys(&["Enter"]);
    desk.wait(1000);
    assert_eq!(body(&desk).rows[0].number.as_deref(), Some("77"));
}

#[test]
fn a_search_nobody_waits_for_is_cancelled() {
    let mut desk = with_large();
    desk.keys(&["Ctrl+F"]);
    desk.type_text("nowhere");
    desk.keys(&["Enter"]);
    desk.type_text("nowhere else");
    desk.is_slow = true;
    desk.keys(&["Enter"]);
    assert_eq!(outcome(&desk), "");
    desk.wait(500);
    assert_eq!(outcome(&desk), "Searching…");
    press(&mut desk, TextTool::Close);
    assert!(!desk.cancelled.is_empty());
}

#[test]
fn following_stays_at_the_end_of_a_growing_file() {
    let mut desk = with_text(lines(30));
    desk.keys(&["Alt+O"]);
    assert_eq!(rows(&desk)[9], "line 30");
    desk.contents.put(NOTES, lines(35));
    desk.wait(3000);
    assert_eq!(rows(&desk)[9], "line 35");
    // Who scrolls up reads there in peace.
    desk.keys(&["PageUp", "PageUp"]);
    let seen = rows(&desk);
    desk.contents.put(NOTES, lines(40));
    desk.wait(3000);
    assert_eq!(rows(&desk), seen);
}

#[test]
fn a_file_that_became_another_one_is_told() {
    let mut desk = with_large();
    desk.contents.put(NOTES, "short");
    desk.keys(&["End"]);
    let note = words(&desk).note.unwrap();
    assert_eq!(
        (note.text.as_str(), note.retry.is_some()),
        ("The file has changed.", true)
    );
    press(&mut desk, TextTool::Retry);
    assert_eq!(rows(&desk), ["short"]);
}

#[test]
fn the_mouse_selects_and_the_keys_copy() {
    let mut desk = with_text("alpha beta\ngamma delta\n");
    let pressed = |clicks| {
        TextAct::Pointer(PointerAct::Pressed {
            row: 0.5,
            column: 7.2,
            clicks,
        })
    };
    let to = TextAct::Pointer(PointerAct::Dragged {
        row: 1.5,
        column: 5.0,
    });
    let mut copies = |acts: &[TextAct], keys: &[&str]| {
        for wanted in acts {
            act(&mut desk, *wanted);
        }
        desk.keys(keys);
        desk.copied.take().unwrap()
    };
    let end = TextAct::Pointer(PointerAct::Released);
    assert_eq!(copies(&[pressed(1), to, end], &["Ctrl+C"]), "eta\ngamma");
    assert_eq!(copies(&[pressed(2), end], &["Ctrl+C"]), "beta");
    assert_eq!(copies(&[pressed(3), end], &["Ctrl+C"]), "alpha beta\n");
    let all = copies(&[], &["Ctrl+A", "Ctrl+C"]);
    assert_eq!(all, "alpha beta\ngamma delta\n");
}

#[test]
fn too_much_is_not_copied() {
    let mut desk = with_large();
    desk.keys(&["Ctrl+A", "Ctrl+C"]);
    assert_eq!(desk.copied, None);
    assert!(words(&desk).note.unwrap().text.contains("up to 2 MiB"));
}

#[test]
fn keys_of_the_app_still_work_in_a_text() {
    let mut desk = with_text(lines(50));
    // Those for files have nothing to do here, and typing filters nothing.
    desk.keys(&["Delete", "F8", "x", "Enter"]);
    assert!(desk.app.dialog().is_none());
    desk.keys(&["Tab"]);
    assert_eq!(desk.app.active_side(), Side::Left);
    desk.keys(&["Tab"]);
    assert_eq!(desk.app.active_side(), Side::Right);
    // The key that opened it goes back and leaves it open.
    desk.keys(&["F3"]);
    assert_eq!(desk.app.active_side(), Side::Left);
    assert_eq!(rows(&desk)[0], "line 1");
}

#[test]
fn a_locked_text_is_left_and_not_closed() {
    let mut desk = with_text(lines(50));
    desk.send(Event::Run("tab.toggleLock".to_owned()));
    let count = desk.app.tabs(SIDE).len();
    desk.keys(&["Escape"]);
    assert_eq!(desk.app.active_side(), Side::Left);
    assert_eq!(desk.app.tabs(SIDE).len(), count);
}

#[test]
fn the_next_start_shows_the_same_place() {
    let mut desk = with_large();
    desk.keys(&["Ctrl+G"]);
    desk.type_text("1234567");
    desk.keys(&["Enter"]);
    desk.wait(5000);
    assert_eq!(rows(&desk)[0], large(1_234_567));
    let mut again = Desk::with(desk.session, desk.folders, desk.contents);
    fit(&mut again, 80);
    assert_eq!(rows(&again)[0], large(1_234_567));
}

#[test]
fn other_encodings_and_bytes_that_are_no_text() {
    let mut utf16 = vec![0xff, 0xfe];
    utf16.extend("Ahoj\nsvěte 😀".encode_utf16().flat_map(u16::to_le_bytes));
    let desk = with_text(utf16);
    assert_eq!(rows(&desk), ["Ahoj", "světe 😀"]);
    assert!(words(&desk).status.contains("UTF-16"));

    let desk = with_text(b"caf\xe9\n".to_vec());
    assert_eq!(rows(&desk)[0], "café");
    assert!(words(&desk).note.unwrap().text.contains("Windows-1252"));

    let desk = with_text(b"a\0b\x01".to_vec());
    assert_eq!(rows(&desk), ["a\u{2400}b\u{2401}"]);
    assert!(words(&desk).note.unwrap().text.contains("binary"));

    assert_eq!(words(&with_text("")).status, "0 B · UTF-8");
}
