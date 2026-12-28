//! What a text waits for before it is shown, and how little of it is shown first.

#![expect(clippy::unwrap_used, reason = "a test may fail loudly")]

mod support;

use fdash_contracts::ScreenTextAct;
use fdash_text_model::{TextAsk, TextEncoding, TextOptions, TextViewer};
use support::{LINE_BYTES, Reader, TestFile, lines, numbered};

const MEGABYTE: usize = 1024 * 1024;

/// A text on its way, answered by one round trip after another.
struct Opening {
    text: TextViewer,
    file: TestFile,
    asks: Vec<TextAsk>,
    /// How often something was asked that had to wait for an answer before.
    round_trips: usize,
}

impl Opening {
    fn of(file: TestFile, place: u64) -> Self {
        let options = TextOptions {
            word_wrap: true,
            line_numbers: false,
            break_lines_after: None,
        };
        let mut text = TextViewer::new(place, options, 0);
        let asks = text.settle(0);
        Self {
            text,
            file,
            asks,
            round_trips: 0,
        }
    }

    /// All that was asked is answered, and one piece of work done.
    fn answer(&mut self) {
        self.round_trips += 1;
        for ask in std::mem::take(&mut self.asks) {
            match ask {
                TextAsk::Range(ask) => {
                    let answer = self.file.read(ask.from, ask.to);
                    self.text.ranged(ask.id, Ok(answer));
                }
                TextAsk::Encoding(ask) => {
                    let answer = self.file.told(ask);
                    self.text.told_encoding(ask.id, Ok(answer));
                }
                _ => {}
            }
        }
        self.asks = self.text.settle(0);
    }

    fn shown(file: TestFile, place: u64) -> Self {
        let mut opening = Self::of(file, place);
        while opening.text.blocks().next().is_none() {
            assert!(opening.round_trips < 10);
            opening.answer();
        }
        opening
    }

    fn finish(&mut self) {
        while !self.asks.is_empty() || self.text.next_wake().is_some() {
            if self.asks.is_empty() {
                self.asks = self.text.settle(0);
            } else {
                self.answer();
            }
        }
    }

    fn drawn(&self) -> Vec<(u64, String)> {
        let ids = self.text.blocks().map(|loaded| loaded.id);
        ids.map(|id| (id, self.text.lines_of(id).unwrap()))
            .collect()
    }
}

/// A megabyte of ASCII in 15,000 lines.
fn ascii() -> String {
    format!("{}{}", "x".repeat(49), numbered(1)).repeat(15_000)
}

fn ascii_and(end: &[u8]) -> TestFile {
    TestFile::of([ascii().as_bytes(), end].concat())
}

#[test]
fn a_text_waits_for_one_answer_wherever_it_opens() {
    let deep = 100_000 * LINE_BYTES;
    for (file, place) in [
        (TestFile::of("čeština\n"), 0),
        (TestFile::of(""), 0),
        (TestFile::numbered(10_000), 5_000 * LINE_BYTES),
        (ascii_and("é".as_bytes()), 0),
        (TestFile::numbered(1_000_000), 0),
        (TestFile::numbered(1_000_000), deep),
    ] {
        let mut opening = Opening::of(file, place);
        opening.answer();
        assert!(opening.text.frame().place.len() <= 1);
        let is_empty = opening.file.size() == 0;
        assert_eq!(opening.text.blocks().next().is_none(), is_empty);
    }
}

#[test]
fn a_small_file_with_other_letters_in_its_first_part_waits_for_all_of_it() {
    let text = format!("é\n{}", ascii());
    let opening = Opening::shown(TestFile::of(text), 0);
    assert_eq!(opening.round_trips, 2);
    assert_eq!(opening.file.asked.len(), 4);
}

#[test]
fn the_first_part_of_a_small_file_reads_the_same_whatever_the_rest_tells() {
    for (end, encoding) in [
        (&b"caf\xe9"[..], TextEncoding::Windows1252),
        ("café".as_bytes(), TextEncoding::Utf8),
    ] {
        let mut opening = Opening::shown(ascii_and(end), 0);
        assert!(opening.text.is_whole());
        let first = opening.drawn();
        opening.finish();
        let all = opening.drawn();
        // Its blocks are not drawn anew.
        assert_eq!(all[..first.len()], first);
        assert_eq!(opening.text.encoding(), encoding);
        assert!(all.last().unwrap().1.contains("café"));
        assert!(opening.text.is_whole());
        // Nothing is read twice.
        assert!(opening.file.asked_bytes() <= opening.file.size() + 256 * 1024);
    }
}

/// What is found of a text is asked for when it is known how all of it is decoded.
#[test]
fn a_search_waits_for_the_rest_of_a_small_file() {
    let mut opening = Opening::shown(ascii_and(b"caf\xe9"), 0);
    let rest = std::mem::take(&mut opening.asks);
    assert!(rest.iter().all(|ask| matches!(ask, TextAsk::Range(_))));
    opening.text.search_for(Some("caf\u{e9}"), false);
    opening.text.do_act(&ScreenTextAct::FindNext);
    assert_eq!(opening.text.settle(300), [TextAsk::Token]);
    opening.text.token(Ok(("token".to_owned(), 3600)));
    // A line begins at the same place in each encoding that is possible.
    assert_eq!(opening.text.settle(300), []);
    opening.asks = rest;
    // The rest, and then what the core makes of it.
    opening.answer();
    opening.answer();
    let [TextAsk::Scan(_, ask)] = &opening.asks[..] else {
        panic!("{:?}", opening.asks);
    };
    assert_eq!(ask.encoding, TextEncoding::Windows1252);
}

/// UTF-8 costs no question more, any other encoding one.
#[test]
fn the_core_is_asked_once_how_a_file_is_read_that_is_not_utf_8() {
    let utf8 = Opening::shown(TestFile::of("čeština\n"), 0);
    assert_eq!((utf8.round_trips, utf8.file.encodings.len()), (1, 0));
    let mut other = Opening::shown(TestFile::of(*b"caf\xe9\n"), 0);
    assert_eq!((other.round_trips, other.file.encodings.len()), (2, 1));
    other.finish();
    assert_eq!(other.file.encodings.len(), 1);
}

#[test]
fn a_small_file_may_turn_out_to_have_too_many_lines() {
    let text = [lines(15_000), "\n".repeat(100_000)].concat();
    let mut opening = Opening::shown(TestFile::of(text), 0);
    assert_eq!((opening.round_trips, opening.text.is_whole()), (1, true));
    opening.finish();
    assert!(!opening.text.is_whole());

    // Its first part tells it already.
    let mut opening = Opening::shown(TestFile::of("\n".repeat(MEGABYTE)), 0);
    assert_eq!((opening.round_trips, opening.text.is_whole()), (1, false));
    opening.finish();
    assert!(!opening.text.is_whole());

    // Or too few in it, with one long line for the rest.
    let text = [lines(15_000), "x".repeat(MEGABYTE)].concat();
    let mut opening = Opening::shown(TestFile::of(text), 0);
    assert_eq!((opening.round_trips, opening.text.is_whole()), (1, false));
    opening.finish();
    assert!(opening.text.is_whole());
}

#[test]
fn a_little_is_shown_first_and_a_high_window_is_filled_at_once() {
    let mut opening = Opening::shown(TestFile::numbered(10_000), 0);
    let first: Vec<_> = opening.text.blocks().collect();
    assert_eq!((first.len(), first[0].block.lines.len()), (1, 150));
    // Later blocks are as large as ever.
    let _ = opening.text.settle(0);
    let second = opening.text.blocks().nth(1).unwrap();
    assert_eq!(second.block.lines.len(), 1000);

    for (place, top) in [(0, 1), (5_000, 5_001), (9_990, 9_701)] {
        for (count, is_whole) in [(10_000, true), (1_000_000, false)] {
            let mut reader = Reader::at(TestFile::numbered(count), place * LINE_BYTES, 300);
            let top = if is_whole { top } else { place + 1 };
            assert_eq!(reader.seen().len(), 300);
            assert_eq!(reader.seen()[0], numbered(top).trim_end());
            assert_eq!(reader.text.is_whole(), is_whole);
            reader.scroll(1);
            assert_eq!(reader.seen().len(), 300);
        }
    }
}
