//! Searching a text: which match is the current one, and what is said about it.

mod support;

use fdash_contracts::ScreenTextAct;
use fdash_text_model::{CoreFailure, ScanProgress, ScanQuestion, TextMatch};
use support::{Content, Reader, TestFile};

/// Eight lines, of which one is seen: "one" is at 0, 8, 16 and 28.
const TEXT: &str = "one\ntwo\none\ntwo\nONE\ntwo\nand\none\n";

fn opened(text: &str, top: u64) -> Reader {
    Reader::at(TestFile::of(text), top, 1)
}

fn typed(reader: &mut Reader, query: &str) {
    look_for(reader, Some(query), false);
}

fn look_for(reader: &mut Reader, query: Option<&str>, match_case: bool) {
    reader.text.search_for(query, match_case);
    reader.settle();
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
    let (next, previous) = (ScreenTextAct::FindNext, ScreenTextAct::FindPrevious);
    for act in [&next, &next, &previous, &previous] {
        reader.act(act);
        assert_eq!(found(&reader), Some(reader.top));
        seen.push((reader.top, reader.outcome()));
    }
    let expected = [(16, 3), (28, 4), (0, 1), (28, 4), (16, 3)];
    let expected = expected.map(|(top, number)| (top, format!("{number} of 4")));
    assert_eq!(seen, expected);
    assert_eq!(counts(&reader), 1);
}

#[test]
fn it_matches_the_case_when_asked_and_says_when_there_is_nothing() {
    let mut reader = opened(TEXT, 0);
    typed(&mut reader, "ONE");
    look_for(&mut reader, Some("ONE"), true);
    assert_eq!((reader.top, reader.outcome().as_str()), (16, "1 of 1"));
    typed(&mut reader, "three");
    assert_eq!(
        (found(&reader), reader.outcome().as_str()),
        (None, "not found")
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
    for (top, outcome) in [(9_999, "10000 of 10005"), (10_000, "one of 10005")] {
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
    look_for(&mut reader, None, false);
    reader.key("End");
    reader.key("Home");
    typed(&mut reader, "one");
    assert_eq!(reader.outcome(), "1 of 5");
}

#[test]
fn it_asks_once_more_when_the_file_was_changed_meanwhile() {
    let mut reader = opened(TEXT, 0);
    reader.scan_failures = vec![changed()];
    typed(&mut reader, "one");
    assert_eq!(reader.outcome(), "1 of 4");
    reader.scan_failures = vec![changed(), changed()];
    typed(&mut reader, "two");
    assert_eq!(reader.outcome(), "failed: The file was changed");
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
    reader.settle();
    assert_eq!(reader.outcome(), "found, counting 50 %");
    reader.act(&ScreenTextAct::StopSearch);
    assert_eq!(
        (found(&reader), reader.outcome().as_str()),
        (Some(0), "found, not counted")
    );
    reader.release();
    let counted = counts(&reader);
    reader.act(&ScreenTextAct::FindNext);
    assert_eq!(
        (found(&reader), reader.outcome().as_str()),
        (Some(8), "found, not counted")
    );
    assert_eq!(counts(&reader), counted);
}

#[test]
fn nothing_is_shown_of_a_search_that_was_closed() {
    let mut reader = opened(TEXT, 4);
    reader.holds_scans = true;
    typed(&mut reader, "one");
    look_for(&mut reader, None, false);
    reader.release();
    assert_eq!((found(&reader), reader.top), (None, 4));
    assert_eq!(reader.cancelled.len(), 1);
    assert_eq!(reader.outcome(), "");
}

#[test]
fn more_matches_over_the_view_than_an_answer_holds_are_not_asked_for_again_and_again() {
    let line = format!("{}\n", "x".repeat(99));
    let mut file = TestFile::of(line.repeat(1000));
    file.part_bytes = 10_000;
    // Over the 40 lines that are seen, 160 are asked for, with 15,840 matches.
    let mut reader = Reader::at(file, 50_000, 40);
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
