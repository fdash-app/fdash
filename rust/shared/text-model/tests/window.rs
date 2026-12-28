//! Which text is loaded and seen while a reader goes to places, scrolls and follows a file that grows.

mod support;

use std::num::NonZeroUsize;

use fdash_contracts::ScreenTextAct;
use fdash_text_model::{TextAct, TextOptions};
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
    reader.holds_scans = true;
    for wanted in [500_000, 700_000] {
        reader.go_to_line(wanted);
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
    reader.follow(true);
    let whole = b"one\ntwo\nthree".to_vec();
    reader.file.write(Content::Bytes(whole));
    reader.wait(1000);
    assert_eq!(reader.seen(), ["one", "two", "three"]);
}

#[test]
fn a_followed_file_is_shown_to_its_end_whether_it_grows_by_little_or_much() {
    let mut count = 100_000;
    let mut reader = Reader::of(TestFile::numbered(count));
    reader.follow(true);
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
    reader.follow(true);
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
    reader.retry();
    assert_eq!(
        (reader.seen()[0].clone(), reader.is_failed()),
        (line(600_001), false)
    );
}

const KIB: usize = 1024;

/// Short lines and long ones in turn, in a file that is not loaded whole.
fn uneven() -> TestFile {
    let turn = format!("short\n{}\n{}\n", "a".repeat(5 * KIB), "b".repeat(40 * KIB));
    TestFile::of(turn.repeat(60))
}

fn break_after(reader: &mut Reader, bytes: usize) {
    let options = TextOptions {
        break_lines_after: NonZeroUsize::new(bytes),
        ..reader.text.options()
    };
    reader.text.set_options(options);
    reader.settle();
}

/// How long the shown rows are, without their breaks; `None` for one that goes on a line.
fn rows(reader: &Reader) -> Vec<Option<u64>> {
    let blocks = reader.text.blocks().flat_map(|loaded| &loaded.block.lines);
    let rows = blocks.map(|line| line.starts_line.then(|| line.to - line.from - 1));
    rows.collect()
}

#[test]
fn a_line_up_to_the_chosen_length_is_one_row_wherever_the_text_is_entered() {
    let turn = 6 + 5 * KIB as u64 + 1 + 40 * KIB as u64 + 1;
    for place in [0, 20 * turn, 20 * turn + 30 * KIB as u64, 60 * turn - 5] {
        let mut reader = Reader::at(uneven(), place, 3);
        assert!(rows(&reader).contains(&None), "it is cut by itself");
        break_after(&mut reader, 64 * KIB);
        for row in rows(&reader) {
            let expected = [5, 5 * KIB as u64, 40 * KIB as u64].map(Some);
            assert!(expected.contains(&row), "{row:?} from {place}");
        }
    }
}

#[test]
fn a_longer_line_is_cut_into_whole_pieces_also_at_the_end_of_a_block() {
    for length in [KIB, 3000, 16 * KIB, 50_000, 64 * KIB] {
        let mut reader = Reader::at(TestFile::of("x".repeat(3 * KIB * KIB)), 0, 3);
        break_after(&mut reader, length);
        let blocks = reader.text.blocks().flat_map(|loaded| &loaded.block.lines);
        for (number, line) in blocks.enumerate() {
            let from = (number * length) as u64;
            assert_eq!((line.from, line.to), (from, from + length as u64));
        }
    }
}

#[test]
fn lines_are_cut_anew_at_once_and_the_reader_stays() {
    let file = || TestFile::of(format!("{}\n", "x".repeat(100)).repeat(60_000));
    let mut reader = Reader::at(file(), 3030 * 101, 40);
    reader.text.act(TextAct::Selected(Some((5, 3040 * 101))));
    reader.settle();
    let asked = reader.file.asked.len();
    break_after(&mut reader, 16 * KIB);
    assert_eq!(reader.text.seen().0, 3030 * 101);
    assert_eq!(reader.text.selected(), Some((5, 3040 * 101)));
    assert_eq!(reader.file.asked.len(), asked, "all of it was here");
    let shows = reader.shows;
    break_after(&mut reader, 16 * KIB);
    assert_eq!(reader.shows, shows, "nothing is new");

    let mut reader = Reader::at(file(), 0, 40);
    reader.text.do_act(&ScreenTextAct::GoToEnd);
    reader.settle();
    let seen = reader.text.seen();
    break_after(&mut reader, 16 * KIB);
    assert_eq!(reader.text.seen(), seen, "the end is still in view");
}

#[test]
fn what_is_on_its_way_is_cut_by_the_new_length_too() {
    // The bar is let go in the middle, held on to another place, or nothing is on its way but what is read ahead.
    let ways: [&[f64]; 3] = [&[0.5], &[0.3, 0.7], &[]];
    for way in ways {
        let mut reader = Reader::at(uneven(), 0, 3);
        for position in way {
            reader.text.act(TextAct::BarHeld(Some(*position)));
        }
        let asks = reader.text.settle(reader.now);
        assert_eq!(asks.is_empty(), way.is_empty(), "{way:?}");
        let options = TextOptions {
            break_lines_after: NonZeroUsize::new(64 * KIB),
            ..reader.text.options()
        };
        reader.text.set_options(options);
        for ask in asks {
            reader.answer(ask);
        }
        reader.settle();
        assert!(!rows(&reader).contains(&None), "{way:?}");
    }
}

#[test]
fn the_way_to_the_end_goes_on_when_lines_are_cut_anew() {
    for rounds in 0..5 {
        let mut reader = Reader::at(TestFile::numbered(600_000), 0, 40);
        reader.text.do_act(&ScreenTextAct::GoToEnd);
        reader.settle();
        reader.file.write(Content::Lines(605_000));
        reader.text.do_act(&ScreenTextAct::GoToEnd);
        for _ in 0..rounds {
            for ask in reader.text.settle(reader.now) {
                reader.answer(ask);
            }
        }
        break_after(&mut reader, 16 * KIB);
        assert_eq!(reader.text.seen().1, 605_000 * LINE_BYTES, "{rounds}");
    }
}
