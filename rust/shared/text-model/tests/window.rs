//! Which text is loaded and seen while a reader goes to places, scrolls and follows a file that grows.

mod support;

use fdash_text_model::{TextAct, TextTool};
use support::{Content, LINE_BYTES, Reader, TestFile, lines, numbered};

fn line(number: u64) -> String {
    numbered(number).trim_end().to_owned()
}

#[test]
fn any_place_of_a_file_of_5_gib_fills_the_view() {
    let count = 256_000_000;
    let mut reader = Reader::of(TestFile::numbered(count));
    for wanted in [1, 123_456_789, count, 2, count - 20] {
        reader.go_to_line(wanted);
        let first = wanted.min(count - 39);
        let seen = reader.seen();
        assert_eq!((seen.len(), &seen[0]), (40, &line(first)));
        let (from, to) = reader.loaded();
        let top = (first - 1) * LINE_BYTES;
        assert!(from == 0 || top - from >= 1000 * LINE_BYTES);
        assert!(to == count * LINE_BYTES || to - top >= 1000 * LINE_BYTES);
        assert!(to - from < 512 * 1024);
    }
}

#[test]
fn text_goes_on_in_both_directions_with_little_loaded() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    let mut first: u64 = 1;
    for by in [300, -300] {
        for _ in 0..60 {
            reader.scroll(by);
            first = first.checked_add_signed(by as i64).unwrap();
            assert_eq!(reader.seen()[0], line(first));
            assert!(reader.loaded_bytes() < 512 * 1024);
        }
    }
    assert!(!reader.text.is_whole());
    assert_eq!(reader.shows, 1);
}

#[test]
fn a_small_file_is_loaded_whole() {
    let place = 9000 * LINE_BYTES;
    let reader = Reader::at(TestFile::numbered(20_000), place, 40);
    assert_eq!((reader.shows, &reader.seen()[0]), (1, &line(9001)));
    assert!(reader.text.is_whole());
    assert_eq!(reader.loaded(), (0, 20_000 * LINE_BYTES));
}

#[test]
fn little_is_loaded_of_very_long_lines() {
    let megabyte = 1024 * 1024;
    let file = TestFile::of("x".repeat(12 * megabyte));
    let mut reader = Reader::at(file, 4 * megabyte as u64, 40);
    for _ in 0..20 {
        assert!(reader.loaded_bytes() <= megabyte as u64);
        assert_eq!(reader.seen().len(), 40);
        reader.scroll(20);
    }
}

#[test]
fn the_end_is_shown_also_when_text_under_the_view_is_loaded() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    reader.key("End");
    for count in [1_001_000, 1_003_000] {
        reader.file.write(Content::Lines(count));
        reader.key("End");
        assert_eq!(reader.seen()[39], line(count));
    }
}

#[test]
fn only_the_newest_place_is_gone_to_while_the_bar_is_dragged() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    let shows = reader.shows;
    for step in 0..=50 {
        reader
            .text
            .act(TextAct::BarHeld(Some(f64::from(step) / 100.0)));
    }
    reader.settle();
    assert_eq!(reader.shows, shows + 2);
    let middle = reader.top.abs_diff(500_000 * LINE_BYTES);
    assert!(middle < 40 * LINE_BYTES, "{middle}");
    let bar = reader.text.frame().bar.unwrap();
    assert!(bar.label.is_some());
    reader.text.act(TextAct::BarHeld(None));
    assert!(reader.text.frame().bar.unwrap().label.is_none());
}

#[test]
fn a_finger_and_a_held_bar_are_forgotten_out_of_sight() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    reader.text.act(TextAct::Touched(true));
    reader.text.act(TextAct::BarHeld(Some(0.5)));
    reader.settle();
    reader.text.rest();
    reader.settle();
    assert!(reader.text.frame().bar.unwrap().label.is_none());
    // Text over the view is dropped only while no finger scrolls.
    for _ in 0..100 {
        reader.scroll(500);
    }
    let loaded = reader.loaded_bytes();
    assert!(loaded <= 1024 * 1024, "{loaded}");
}

#[test]
fn the_last_place_wanted_is_gone_to() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    let shows = reader.shows;
    reader.key("Ctrl+G");
    reader.holds_scans = true;
    for wanted in ["500000", "700000"] {
        reader.text.edited(wanted.to_owned());
        reader.press(TextTool::Go);
    }
    reader.release();
    assert_eq!(
        (reader.shows, &reader.seen()[0]),
        (shows + 1, &line(700_000))
    );
}

#[test]
fn selected_text_stays_loaded_until_there_is_too_much() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    reader.text.act(TextAct::Selected(Some((0, 100))));
    for _ in 0..50 {
        reader.scroll(1000);
    }
    assert_eq!(reader.loaded().0, 0);
    for _ in 0..200 {
        reader.scroll(1000);
    }
    assert!(reader.loaded().0 > 0);
    assert_eq!(reader.text.selected(), Some((0, 100)));
}

#[test]
fn a_last_line_that_went_on_is_shown() {
    let mut reader = Reader::of(TestFile::of("one\ntw"));
    reader.press(TextTool::Follow);
    let whole = b"one\ntwo\nthree".to_vec();
    reader.file.write(Content::Bytes(whole));
    reader.wait(1000);
    assert_eq!(reader.seen(), ["one", "two", "three"]);
}

#[test]
fn a_followed_file_is_shown_to_its_end_whether_it_grows_by_little_or_much() {
    let mut count = 100_000;
    let mut reader = Reader::of(TestFile::numbered(count));
    reader.press(TextTool::Follow);
    let shown = reader.text.blocks().next().unwrap().id;
    for (added, is_new) in [(1, false), (2500, false), (50_000, true)] {
        count += added;
        reader.file.write(Content::Lines(count));
        reader.wait(1000);
        assert_eq!(reader.seen()[39], line(count));
        let first = reader.text.blocks().next().unwrap().id;
        assert!(!is_new || first != shown);
    }
}

/// What was added is more lines than are loaded ahead, so it must not be let go again on the way to the end.
#[test]
fn many_short_lines_that_were_added_are_shown() {
    let mut text = lines(30_000);
    let mut reader = Reader::of(TestFile::of(text.clone()));
    reader.press(TextTool::Follow);
    text.push_str(&"a\n".repeat(20_000));
    reader.file.write(Content::Bytes(text.clone().into()));
    reader.wait(1000);
    assert_eq!(reader.loaded().1, text.len() as u64);
    assert_eq!(reader.seen(), ["a"; 40]);
    assert_eq!(reader.top, text.len() as u64 - 80);
}

#[test]
fn a_place_behind_the_known_end_is_gone_to_without_what_lies_between() {
    // The second one was small, and is not loaded whole now.
    for count in [400_000, 1000] {
        let mut reader = Reader::of(TestFile::numbered(count));
        reader.file.write(Content::Lines(6_000_000));
        reader.file.asked.clear();
        reader.go_to_line(5_000_001);
        assert_eq!(reader.seen()[0], line(5_000_001));
        assert!(reader.file.asked.len() < 6);
        assert!(reader.loaded_bytes() < 512 * 1024);
    }
}

#[test]
fn nothing_is_read_after_a_failure_until_it_is_tried_again() {
    let mut reader = Reader::of(TestFile::numbered(1_000_000));
    reader.broken = Some("gone".to_owned());
    reader.go_to_line(600_001);
    assert_eq!(
        (reader.note().as_str(), reader.is_failed()),
        ("readFailed gone", true)
    );
    reader.broken = None;
    let asked = reader.file.asked.len();
    reader.wait(5000);
    assert_eq!(reader.file.asked.len(), asked);
    reader.press(TextTool::Retry);
    assert_eq!(
        (reader.seen()[0].clone(), reader.is_failed()),
        (line(600_001), false)
    );
}
