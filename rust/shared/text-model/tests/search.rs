//! Searching a text: which match is the current one, and what is said about it.

mod support;

use fdash_text_model::{CoreFailure, ScanProgress, ScanQuestion, TextMatch, TextTool};
use support::{Content, Reader, TestFile};

/// Eight lines, of which one is seen: "one" is at 0, 8, 16 and 28.
const TEXT: &str = "one\ntwo\none\ntwo\nONE\ntwo\nand\none\n";

fn opened(text: &str, top: u64) -> Reader {
    let mut reader = Reader::at(TestFile::of(text), top, 1);
    reader.key("Ctrl+F");
    reader
}

fn typed(reader: &mut Reader, query: &str) {
    reader.text.edited(query.to_owned());
    reader.wait(200);
}

fn found(reader: &Reader) -> Option<u64> {
    reader.text.marked().0.map(|found| found.byte)
}

fn changed() -> CoreFailure {
    CoreFailure {
        code: "IO_ERROR".to_owned(),
        message: "The file was changed".to_owned(),
        reason: "sourceChanged".to_owned(),
    }
}

fn counts(reader: &Reader) -> usize {
    let scans = reader.scans.iter();
    scans
        .filter(|asked| matches!(asked, ScanQuestion::Counts(_)))
        .count()
}

#[test]
fn it_starts_where_the_reader_is_and_goes_round() {
    let mut reader = opened(TEXT, 12);
    typed(&mut reader, "one");
    let mut seen = vec![(reader.top, reader.outcome())];
    for key in ["Enter", "Enter", "Shift+Enter", "Shift+Enter"] {
        reader.key(key);
        assert_eq!(found(&reader), Some(reader.top));
        seen.push((reader.top, reader.outcome()));
    }
    let expected = [(16, 3), (28, 4), (0, 1), (28, 4), (16, 3)];
    let expected = expected.map(|(top, number)| (top, format!("numberOf {number} 4")));
    assert_eq!(seen, expected);
    assert_eq!(counts(&reader), 1);
}

#[test]
fn it_matches_the_case_when_asked_and_says_when_there_is_nothing() {
    let mut reader = opened(TEXT, 0);
    typed(&mut reader, "ONE");
    reader.key("Alt+C");
    assert_eq!(
        (reader.top, reader.outcome().as_str()),
        (16, "numberOf 1 1")
    );
    typed(&mut reader, "three");
    assert_eq!(
        (found(&reader), reader.outcome().as_str()),
        (None, "notFound")
    );
}

#[test]
fn it_goes_on_from_the_last_match_when_more_is_typed() {
    let mut reader = opened(TEXT, 8);
    typed(&mut reader, "t");
    assert_eq!(reader.top, 12);
    typed(&mut reader, "two");
    assert_eq!(found(&reader), Some(12));
}

#[test]
fn only_how_many_there_are_is_said_when_too_many_lie_before_one() {
    for (top, outcome) in [(9_999, "numberOf 10000 10005"), (10_000, "foundOf 10005")] {
        let mut reader = opened(&"x\n".repeat(10_005), 2 * top);
        reader.file.part_bytes = u64::MAX;
        typed(&mut reader, "x");
        assert_eq!(reader.outcome(), outcome);
    }
}

#[test]
fn it_counts_again_when_the_file_has_grown() {
    let mut reader = opened(TEXT, 0);
    typed(&mut reader, "one");
    reader
        .file
        .write(Content::Bytes(format!("{TEXT}one\n").into()));
    // The end the file has now is known then.
    reader.key("Escape");
    reader.key("End");
    reader.key("Home");
    reader.key("Ctrl+F");
    typed(&mut reader, "one");
    assert_eq!(reader.outcome(), "numberOf 1 5");
}

#[test]
fn it_asks_once_more_when_the_file_was_changed_meanwhile() {
    let mut reader = opened(TEXT, 0);
    reader.scan_failures = vec![changed()];
    typed(&mut reader, "one");
    assert_eq!(reader.outcome(), "numberOf 1 4");
    reader.scan_failures = vec![changed(), changed()];
    typed(&mut reader, "two");
    assert_eq!(reader.outcome(), "searchFailed The file was changed");
}

#[test]
fn a_stopped_count_is_not_begun_again() {
    let mut reader = opened(TEXT, 0);
    reader.holds_scans = true;
    typed(&mut reader, "one");
    // The match is there, counting begins.
    reader.release_one();
    reader.wait(300);
    let (scan, _) = reader.held[0];
    reader
        .text
        .progressed(scan, ScanProgress::Read { read: 1, of: 2 });
    assert_eq!(reader.outcome(), "countingAt 50");
    reader.press(TextTool::Stop);
    assert_eq!(
        (found(&reader), reader.outcome().as_str()),
        (Some(0), "foundNotCounted")
    );
    reader.release();
    let counted = counts(&reader);
    reader.key("Enter");
    assert_eq!(
        (found(&reader), reader.outcome().as_str()),
        (Some(8), "foundNotCounted")
    );
    assert_eq!(counts(&reader), counted);
}

#[test]
fn nothing_is_shown_of_a_search_that_was_closed() {
    let mut reader = opened(TEXT, 4);
    reader.holds_scans = true;
    typed(&mut reader, "one");
    reader.key("Escape");
    reader.release();
    assert_eq!((found(&reader), reader.top), (None, 4));
    assert_eq!(reader.cancelled.len(), 1);
    reader.key("Ctrl+F");
    assert_eq!(reader.outcome(), "");
}

#[test]
fn more_matches_over_the_view_than_an_answer_holds_are_not_asked_for_again_and_again() {
    let line = format!("{}\n", "x".repeat(99));
    let mut file = TestFile::of(line.repeat(1000));
    file.part_bytes = 10_000;
    // Over the 40 lines that are seen, 160 are asked for, with 15,840 matches.
    let mut reader = Reader::at(file, 50_000, 40);
    reader.key("Ctrl+F");
    typed(&mut reader, "x");
    let seen_marks = |reader: &Reader| {
        let (top, bottom) = reader.text.seen();
        let marks = reader.text.marked().1.iter();
        let is_seen = |found: &&TextMatch| (top..bottom).contains(&found.byte);
        marks.filter(is_seen).count()
    };
    assert_eq!(seen_marks(&reader), 40 * 99);
    for rows in [3, -100, 400] {
        let asked = reader.scans.len();
        reader.scroll(rows);
        assert_eq!(seen_marks(&reader), 40 * 99);
        assert!(reader.scans.len() <= asked + 4, "{rows}");
    }
}
