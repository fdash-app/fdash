//! The numbers of lines: counted from the beginning, or asked for once after a jump.

mod support;

use fdash_text_model::{CoreFailure, ScanProgress, ScanQuestion, TextAct, TextOptions, TextTool};
use support::{LINE_BYTES, Reader, TestFile, written};

const SETTLED: u64 = 150;

fn with_numbers(file: TestFile) -> Reader {
    let mut reader = Reader::of(file);
    reader.text.set_options(TextOptions {
        word_wrap: false,
        line_numbers: true,
    });
    reader.settle();
    reader
}

fn drag(reader: &mut Reader, line: u64) {
    #[expect(clippy::cast_precision_loss, reason = "a million at most")]
    let position = line as f64 / 1_000_000.0;
    reader.text.act(TextAct::BarHeld(Some(position)));
    reader.settle();
}

/// What the header says of the line at the top.
fn detail(reader: &Reader) -> String {
    reader
        .text
        .frame()
        .place
        .last()
        .map_or_else(String::new, written)
}

#[test]
fn they_are_counted_from_the_beginning_without_a_question() {
    let mut reader = with_numbers(TestFile::numbered(1_000_000));
    assert_eq!(reader.number_at(500 * LINE_BYTES), Some(501));
    reader.scroll(300);
    reader.wait(SETTLED);
    assert_eq!(detail(&reader), "line 301");
    assert_eq!(reader.scans, []);
}

#[test]
fn they_are_asked_for_once_after_a_jump_and_counted_on_from_there() {
    let mut reader = with_numbers(TestFile::numbered(1_000_000));
    reader.holds_scans = true;
    drag(&mut reader, 500_000);
    assert_eq!(reader.number_at(reader.top), None);
    reader.wait(SETTLED);
    assert_eq!(detail(&reader), "countingLines");
    let (scan, _) = reader.held[0];
    reader
        .text
        .progressed(scan, ScanProgress::Read { read: 34, of: 100 });
    assert_eq!(detail(&reader), "countingLinesAt 34");
    // What is loaded around it meanwhile asks nothing anew.
    reader.scroll(100);
    reader.wait(SETTLED);
    reader.release();
    assert_eq!(reader.scans.len(), 1);
    for _ in 0..20 {
        let (from, to) = reader.loaded();
        for line in from / LINE_BYTES..to / LINE_BYTES {
            assert_eq!(reader.number_at(line * LINE_BYTES), Some(line + 1));
        }
        // Still known when the part that was asked for is gone.
        reader.scroll(500);
    }
    assert_eq!(reader.scans.len(), 1);
}

#[test]
fn they_are_asked_for_only_where_the_reader_stays() {
    let mut reader = with_numbers(TestFile::numbered(1_000_000));
    reader.holds_scans = true;
    for step in 1..20 {
        drag(&mut reader, step * 40_000);
    }
    reader.wait(SETTLED);
    let first = reader.loaded().0;
    assert_eq!(reader.scans, [ScanQuestion::LineAt(first)]);
    drag(&mut reader, 40_000);
    assert_eq!(reader.cancelled, [reader.held[0].0]);
}

#[test]
fn the_rest_of_a_long_line_has_the_number_of_its_beginning() {
    let content = format!("one\n{}\nthree\n", "x".repeat(3_000_000));
    let mut reader = with_numbers(TestFile::of(content));
    drag(&mut reader, 700_000);
    reader.wait(SETTLED);
    assert_eq!(reader.number_at(reader.top), Some(2));
    reader.key("End");
    reader.wait(SETTLED);
    assert_eq!(reader.number_at(3_000_005), Some(3));
}

#[test]
fn a_line_that_was_gone_to_tells_its_number() {
    let mut reader = with_numbers(TestFile::numbered(1_000_000));
    reader.go_to_line(500_001);
    reader.wait(SETTLED);
    assert_eq!(reader.scans, [ScanQuestion::StartOfLine(500_001)]);
    assert_eq!(reader.number_at(500_100 * LINE_BYTES), Some(500_101));
}

#[test]
fn nothing_is_asked_while_they_are_off_nor_again_where_it_failed() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    drag(&mut reader, 500_000);
    reader.wait(SETTLED);
    assert_eq!(reader.scans, []);
    let mut reader = with_numbers(TestFile::numbered(1_000_000));
    reader.scan_failures.push(CoreFailure::default());
    drag(&mut reader, 500_000);
    reader.wait(SETTLED);
    assert_eq!(detail(&reader), "linesNotCounted");
    reader.wait(5000);
    assert_eq!(reader.scans.len(), 1);
}

#[test]
fn the_panel_is_closed_by_its_own_line_and_by_no_other_answer() {
    let mut reader = with_numbers(TestFile::numbered(1_000_000));
    reader.go_to_line(5000);
    assert!(reader.text.field().is_none());
    // "Go" without the panel goes there as well.
    reader.press(TextTool::Go);
    reader.key("Ctrl+G");
    drag(&mut reader, 500_000);
    reader.wait(SETTLED);
    assert_eq!(reader.scans.len(), 3);
    assert!(reader.text.field().is_some());
    reader.key("Enter");
    assert!(reader.text.field().is_none());
}

#[test]
fn back_at_a_place_where_counting_failed_nothing_is_waited_for() {
    let mut reader = with_numbers(TestFile::numbered(1_000_000));
    reader.scan_failures = vec![
        CoreFailure {
            code: "IO_ERROR".to_owned(),
            message: "The disk is gone".to_owned(),
            reason: String::new(),
        };
        2
    ];
    drag(&mut reader, 500_000);
    reader.wait(SETTLED);
    let asked = reader.scans.len();
    // Another place, but for less time than a number needs.
    drag(&mut reader, 800_000);
    reader.wait(SETTLED / 2);
    drag(&mut reader, 500_000);
    // It would never settle.
    reader.wait(2 * SETTLED);
    assert_eq!(reader.scans.len(), asked);
}
