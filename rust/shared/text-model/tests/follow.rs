//! Following a file: when it is asked for more, and what is made of the answers.

#![expect(clippy::unwrap_used, reason = "a test may fail loudly")]

mod support;

use fdash_text_model::{TextAct, TextOptions};
use support::{Content, Reader, TestFile, numbered};

const SECOND: u64 = 1000;

fn followed(lines: u64) -> Reader {
    let mut reader = Reader::of(TestFile::numbered(lines));
    reader.follow(true);
    reader.wait(10);
    reader
}

fn grow(reader: &mut Reader, lines: u64) {
    reader.file.write(Content::Lines(lines));
}

fn hold_bar(reader: &mut Reader, position: f64) {
    reader.text.act(TextAct::BarHeld(Some(position)));
    reader.settle();
    reader.text.act(TextAct::BarHeld(None));
    reader.settle();
}

fn last(reader: &Reader) -> String {
    reader.seen().pop().unwrap() + "\n"
}

#[test]
fn it_asks_once_a_second_and_stays_at_the_end() {
    let mut reader = followed(1000);
    assert_eq!(last(&reader), numbered(1000));
    let asked = reader.file.asked.len();
    grow(&mut reader, 1010);
    reader.wait(SECOND);
    assert_eq!(last(&reader), numbered(1010));
    reader.wait(4 * SECOND);
    assert_eq!(reader.file.asked.len(), asked + 5);
    reader.follow(false);
    reader.wait(4 * SECOND);
    assert_eq!(reader.file.asked.len(), asked + 5);
}

#[test]
fn it_goes_on_when_the_end_was_told_by_another_read() {
    let mut reader = followed(1000);
    for step in 1..5 {
        grow(&mut reader, 1000 + step * 10);
        // Any read may tell of a larger file.
        reader.key("End");
        grow(&mut reader, 1005 + step * 10);
        reader.wait(SECOND);
        assert_eq!(last(&reader), numbered(1005 + step * 10));
    }
}

#[test]
fn it_follows_a_file_that_is_written_all_the_time() {
    let mut reader = followed(100_000);
    // More lines at each question, between the core's look at the file and its opening.
    reader.file.grows_by = 3;
    let mut before = String::new();
    for _ in 0..30 {
        let asked = reader.file.asked.len();
        reader.wait(SECOND);
        // The question of this second and a look at what is known, though each of them finds more.
        assert!(reader.file.asked.len() <= asked + 3);
        let shown = reader.seen().pop().unwrap();
        assert!(shown > before, "{shown}");
        before = shown;
        assert_eq!(reader.note(), "");
    }
}

#[test]
fn it_pauses_while_the_reader_is_elsewhere() {
    let mut reader = followed(1000);
    reader.scroll(-100);
    let (asked, seen) = (reader.file.asked.len(), reader.seen());
    grow(&mut reader, 1500);
    reader.wait(5 * SECOND);
    assert_eq!((reader.file.asked.len(), reader.seen()), (asked, seen));
    reader.scroll(100);
    reader.wait(2 * SECOND);
    assert_eq!(last(&reader), numbered(1500));
}

#[test]
fn it_asks_at_once_when_it_is_seen_again_however_long_that_took() {
    let mut reader = followed(1000);
    // A question is on its way when the window goes out of sight.
    reader.now += SECOND;
    let asks = reader.text.settle(reader.now);
    assert_eq!(asks.len(), 1);
    reader.text.rest();
    reader.now += 300 * SECOND;
    for ask in asks {
        reader.answer(ask);
    }
    let asked = reader.file.asked.len();
    grow(&mut reader, 1010);
    reader.settle();
    assert_eq!(reader.file.asked.len(), asked + 1);
    assert_eq!(last(&reader), numbered(1010));
    // Then once a second as before.
    reader.wait(3 * SECOND);
    assert_eq!(reader.file.asked.len(), asked + 4);
}

#[test]
fn it_rests_a_second_after_a_slow_answer_too() {
    let mut reader = followed(1000);
    reader.now += SECOND;
    let asks = reader.text.settle(reader.now);
    assert_eq!(asks.len(), 1);
    reader.now += 8 * SECOND;
    for ask in asks {
        reader.answer(ask);
    }
    reader.settle();
    let asked = reader.file.asked.len();
    reader.wait(SECOND);
    assert_eq!(reader.file.asked.len(), asked + 1);
}

#[test]
fn it_starts_anew_with_a_file_that_took_the_place_of_the_old_one() {
    let mut reader = followed(1000);
    grow(&mut reader, 200);
    reader.wait(SECOND);
    assert_eq!(
        (last(&reader), reader.note().as_str()),
        (numbered(200), "startedAnew")
    );
    grow(&mut reader, 300);
    reader.wait(SECOND);
    assert_eq!(last(&reader), numbered(300));
}

#[test]
fn it_rests_after_a_file_was_emptied_whose_lines_were_still_to_be_counted() {
    let mut reader = followed(100_000);
    reader.text.set_options(TextOptions {
        word_wrap: false,
        line_numbers: true,
        break_lines_after: None,
    });
    // Each time the end has moved, its lines are counted once it stood still there.
    grow(&mut reader, 100_010);
    reader.now += SECOND;
    reader.settle();
    let follows = reader.now + SECOND;
    assert!(reader.text.next_wake().is_some_and(|at| at < follows));
    reader.file.write(Content::Bytes(Vec::new()));
    reader.key("End");
    assert_eq!(reader.seen(), [""; 0]);
    let asked = reader.file.asked.len();
    reader.wait(3 * SECOND);
    assert_eq!(reader.file.asked.len(), asked + 3);
    assert!(reader.text.next_wake().is_some_and(|at| at > reader.now));
    grow(&mut reader, 10);
    reader.wait(SECOND);
    assert_eq!(last(&reader), numbered(10));
}

#[test]
fn it_goes_on_with_a_file_that_is_missing_and_asks_less_often_after_ten_seconds() {
    let mut reader = followed(1000);
    reader.broken = Some("not found".to_owned());
    reader.wait(5 * SECOND);
    assert_eq!(
        (reader.note().as_str(), reader.is_failed()),
        ("cannotRead", false)
    );
    reader.broken = None;
    reader.wait(SECOND);
    assert_eq!(reader.note(), "");
    reader.broken = Some("not found".to_owned());
    reader.wait(10 * SECOND);
    assert_eq!(
        (reader.note().as_str(), reader.is_failed()),
        ("readFailed not found", true)
    );
    let next = reader.text.next_wake().unwrap() - reader.now;
    assert!((9 * SECOND..=10 * SECOND).contains(&next), "{next}");
    reader.wait(60 * SECOND);
    // Retry asks at once, whatever comes of it.
    reader.wait(3 * SECOND);
    reader.retry();
    let next = reader.text.next_wake().unwrap() - reader.now;
    assert!(next > 9 * SECOND, "{next}");
    // The switch still says that it follows, and so it does.
    reader.broken = None;
    grow(&mut reader, 1010);
    reader.wait(10 * SECOND);
    assert_eq!(
        (last(&reader), reader.note().as_str()),
        (numbered(1010), "")
    );
}

#[test]
fn who_goes_elsewhere_while_the_file_is_away_gets_there_when_it_is_back() {
    type Go = (&'static str, fn(&mut Reader), bool);
    let ways: [Go; 5] = [
        (
            "Home",
            |reader| {
                reader.key("Home");
            },
            false,
        ),
        ("line", |reader| reader.go_to_line(5), false),
        ("bar", |reader| hold_bar(reader, 0.4), false),
        ("bar to the end", |reader| hold_bar(reader, 1.0), true),
        (
            "End",
            |reader| {
                reader.key("End");
            },
            true,
        ),
    ];
    for (way, go, is_end) in ways {
        let mut reader = followed(200_000);
        let seen = reader.seen();
        reader.broken = Some("no such file".into());
        reader.wait(3 * SECOND / 2);
        go(&mut reader);
        reader.wait(SECOND / 2);
        reader.broken = None;
        if reader.is_failed() {
            reader.retry();
        }
        reader.wait(5 * SECOND);
        assert_eq!(reader.seen() == seen, is_end, "{way}");
        if is_end {
            grow(&mut reader, 200_010);
            reader.wait(2 * SECOND);
            assert_eq!(last(&reader), numbered(200_010), "{way}");
        }
    }
}
