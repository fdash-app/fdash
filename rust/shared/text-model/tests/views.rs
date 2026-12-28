//! Several views of one text: none of them disturbs another.

mod support;

use fdash_text_model::{
    MatchCount, Query, ReaderAsk, SearchState, Text, TextEncoding, TextView, ViewFailure,
    WhyNotRead,
};
use support::desk::Desk;
use support::{Content, LINE_BYTES, TestFile, lines, numbered};

/// Where the letters are that only Windows-1252 has as they are here.
const ACCENTS: u64 = 1_500_000;

/// A large text of ASCII with some accents in its middle.
fn with_accents() -> TestFile {
    let mut bytes = lines(150_000).into_bytes();
    let at = usize::try_from(ACCENTS).unwrap_or_default();
    bytes.splice(at..at + 4, *b"\xe1\xe9 x");
    TestFile::of(bytes)
}

/// The line with a byte.
fn line_at(view: &TextView, byte: u64) -> String {
    let there = view.spot_of(byte);
    let text = there.and_then(|(block, _)| view.lines_of(block));
    let line = there.map_or(0, |(_, spot)| spot.line);
    let text = text.unwrap_or_default();
    text.split('\n').nth(line).unwrap_or_default().to_owned()
}

#[test]
fn a_view_that_opens_leaves_the_others_as_they_are_decoded() {
    let mut desk = Desk::of(with_accents(), &[ACCENTS]);
    desk.settle();
    let drawn: Vec<_> = desk.view(0).blocks().map(|each| each.id).collect();
    let opened = desk.text.open(0, 0);
    desk.keys.push(opened);
    desk.settle();
    assert_eq!(desk.text.encoding(), TextEncoding::Windows1252);
    assert_eq!(desk.view(1).encoding(), TextEncoding::Windows1252);
    // Its blocks are not drawn anew.
    let is_drawn = |id: &u64| desk.view(0).lines_of(*id).is_some();
    assert!(drawn.iter().all(is_drawn));

    desk.held = Some(Vec::new());
    let query = Query {
        text: "é".to_owned(),
        match_case: true,
    };
    desk.at(0).look_for(query);
    desk.find(false);
    let asked = desk.held.as_ref().map(|held| held[0].1.encoding);
    assert_eq!(asked, Some(TextEncoding::Windows1252));

    // More of the file, which tells nothing of its encoding.
    desk.at(0).see(ACCENTS + 40_000, ACCENTS + 40_400);
    desk.settle();
    assert!(line_at(desk.view(0), ACCENTS).contains("áé x"));
}

#[test]
fn views_that_open_at_once_agree() {
    let mut desk = Desk::of(with_accents(), &[0, ACCENTS]);
    desk.settle();
    let encodings = desk.views().map(TextView::encoding);
    assert_eq!(
        encodings.collect::<Vec<_>>(),
        [TextEncoding::Windows1252; 2]
    );
    assert!(line_at(desk.view(1), ACCENTS).contains("áé x"));
}

/// Two views in which "one" is searched and selected.
fn searched() -> Desk {
    let mut desk = Desk::of(TestFile::of("one\ntwo\n".repeat(50)), &[0, 80]);
    desk.each(|mut view| {
        let query = Query {
            text: "one".to_owned(),
            match_case: false,
        };
        view.look_for(query);
        view.find(false);
        view.select(Some((0, 3)));
    });
    desk
}

#[test]
fn a_view_that_is_closed_leaves_nothing_behind_in_the_core() {
    let mut desk = searched();
    desk.held = Some(Vec::new());
    desk.settle();
    desk.each(|mut view| {
        view.set_line_numbers(true);
        view.go_to_line(30);
    });
    desk.settle();
    // Both have found theirs: they count, ask for the marks and look for a line.
    desk.release_one();
    desk.release_one();
    let of_both = desk.held.as_ref().map_or(0, Vec::len);
    let closed = desk.keys.pop().unwrap();
    desk.text.close(closed);
    desk.settle();
    assert_eq!((of_both, desk.cancelled.len()), (6, 3));
    while desk.held.as_ref().is_some_and(|held| !held.is_empty()) {
        desk.release_one();
    }
    assert_eq!(desk.known(), (Some(0), Some(1), 50));
}

#[test]
fn a_text_that_ends_says_which_scans_the_core_has_to_end() {
    let mut desk = searched();
    desk.held = Some(Vec::new());
    desk.settle();
    // One is answered: what follows from it is asked but not sent, so the core knows nothing of it.
    let (id, ask) = desk.held.as_mut().unwrap().remove(0);
    let running = desk.held.as_ref().unwrap().iter().map(|held| held.0);
    let running: Vec<_> = running.collect();
    assert_eq!(running.len(), 1);
    let answer = desk.file.scan(&ask);
    desk.text.scanned(id, Ok(answer));
    desk.text.settle(0);
    assert_eq!(std::mem::take(&mut desk.text).end(), running);
    // Nothing runs for one that was never asked for anything.
    assert_eq!(Text::new().end(), Vec::<u64>::new());
}

#[test]
fn another_file_is_a_failure_of_every_view_until_it_is_told_to_go_on() {
    let mut desk = searched();
    desk.settle();
    desk.file
        .write(Content::Bytes(b"caf\xe9\nand more of it\n".to_vec()));
    desk.text.refresh();
    desk.settle_asked();
    for view in desk.views() {
        assert_eq!(view.failure(), Some(&ViewFailure::Changed));
        assert_eq!((view.found(), view.selected()), (None, None));
        assert_eq!(view.search_state(), &SearchState::Unknown);
        assert_eq!(line_at(view, 0), "one");
    }
    desk.at(0).retry();
    desk.at(1).reopen_at_end();
    desk.settle();
    for view in desk.views() {
        assert_eq!(view.encoding(), TextEncoding::Windows1252);
        assert_eq!(line_at(view, 0), "café");
    }
    assert_eq!(desk.view(1).seen().0, desk.text.end_of_file());
}

#[test]
fn bytes_that_do_not_come_are_a_failure_but_of_a_view_that_is_paused() {
    let mut desk = searched();
    desk.settle();
    desk.at(1).pause(true);
    desk.text.refresh();
    let ask = desk.text.asks(0).pop();
    let Some(ReaderAsk::Range(ask)) = ask else {
        panic!("{ask:?}");
    };
    desk.text.ranged(ask.id, Err("No such file".to_owned()));
    let failures: Vec<_> = desk.views().map(TextView::failure).collect();
    let not_read = ViewFailure::NotRead(WhyNotRead::Failed("No such file".to_owned()));
    assert_eq!(failures, [Some(&not_read), None]);
    // What was found stays, and it goes on when it is told to.
    let found = SearchState::Found(MatchCount::Known {
        all: 50,
        number: Some(1),
    });
    assert_eq!(desk.state(), &found);
    desk.at(0).retry();
    desk.settle();
    assert_eq!(desk.view(0).failure(), None);
}

#[test]
fn views_that_copy_at_once_do_not_push_out_each_others_bytes() {
    let mut desk = Desk::of(TestFile::numbered(10_000_000), &[0, 0, 0]);
    desk.settle();
    desk.file.asked.clear();
    let bytes = 100_000 * LINE_BYTES;
    for (index, first) in [1_000_000, 4_000_000, 7_000_000].into_iter().enumerate() {
        let from = first * LINE_BYTES;
        let mut view = desk.at(index);
        view.select(Some((from, from + bytes)));
        assert!(view.copy());
    }
    // One answer comes at a time, in the order of a poor network.
    let mut asks = Vec::new();
    let mut order = 7_usize;
    let mut copied = Vec::new();
    while copied.len() < 3 {
        desk.text.settle(0);
        desk.each(|mut view| copied.extend(view.take_copied()));
        asks.extend(desk.text.asks(0));
        if !asks.is_empty() {
            order = order * 137 % 1009;
            let ask = asks.remove(order % asks.len());
            desk.answer(ask);
        }
    }
    copied.sort();
    for (text, first) in copied.iter().zip([1_000_000, 4_000_000, 7_000_000]) {
        assert_eq!(text.len() as u64, bytes);
        assert!(text.starts_with(&numbered(first + 1)));
    }
    // Each lies in nine parts at most.
    assert!(desk.file.asked.len() <= 27, "{}", desk.file.asked.len());
}

#[test]
fn what_is_seen_lies_in_the_loaded_text() {
    let mut desk = Desk::of(TestFile::numbered(1000), &[0]);
    let end = 1000 * LINE_BYTES;
    for (told, seen) in [
        ((40, 80), (40, 80)),
        ((40, 20), (40, 40)),
        ((end - 20, end + 500), (end - 20, end)),
        ((end * 9, end * 10), (end, end)),
    ] {
        desk.at(0).see(told.0, told.1);
        assert_eq!(desk.view(0).seen(), seen);
        desk.settle();
    }
}

#[test]
fn another_file_stays_one_when_a_read_fails_after_it() {
    let mut desk = Desk::of(TestFile::numbered(200_000), &[0, 2_000_000]);
    desk.settle();
    desk.file
        .write(Content::Bytes("new text\n".repeat(500_000).into()));
    desk.text.refresh();
    desk.settle_asked();
    // One view goes on, and what it reads fails for all.
    desk.at(0).retry();
    desk.text.settle(0);
    for ask in desk.text.asks(0) {
        if let ReaderAsk::Range(ask) = ask {
            desk.text
                .ranged(ask.id, Err("The network is away".to_owned()));
        }
    }
    assert_eq!(desk.view(1).failure(), Some(&ViewFailure::Changed));
    desk.each(|mut view| view.retry());
    desk.settle();
    for view in desk.views() {
        let mut blocks = view.blocks();
        assert!(blocks.all(|part| !part.block.bytes.contains(&b'0')));
    }
}

#[test]
fn a_text_from_memory_that_is_another_one_is_shown_anew_in_every_view() {
    let same_size = |first: &str| format!("{first}{}", "x\n".repeat(110_000));
    let mut desk = Desk::over(Text::own(), TestFile::of(same_size("one\n")), &[0, 100_000]);
    desk.look_for("one", false);
    desk.find(false);
    desk.file
        .write(Content::Bytes(same_size("two\n").into_bytes()));
    desk.text.replace();
    desk.settle();
    for view in desk.views() {
        assert_eq!(view.failure(), None);
        assert_eq!(view.found(), None);
    }
    assert_eq!(line_at(desk.view(0), 0), "two");
    assert_eq!(desk.view(1).seen().0, 100_000);
}

#[test]
fn a_text_from_memory_that_becomes_empty_leaves_no_number_to_count() {
    let long = TestFile::of(numbered(1).repeat(8_000));
    let mut desk = Desk::over(Text::own(), long, &[150_000]);
    desk.each(|mut view| view.set_line_numbers(true));
    desk.settle();
    desk.file.write(Content::Bytes(Vec::new()));
    desk.text.replace();
    desk.settle();
    // Time passes until its line would have been counted.
    for second in 1..5 {
        desk.text.settle(second * 1000);
    }
    assert_eq!(desk.text.next_wake(), None);
    assert_eq!(desk.asked, []);
}

#[test]
fn a_text_from_memory_is_text_whatever_is_in_it() {
    for (text, is_binary) in [(Text::own(), false), (Text::new(), true)] {
        let desk = Desk::over(text, TestFile::of("a\0b"), &[0]);
        assert_eq!(desk.text.is_binary(), is_binary);
    }
}
