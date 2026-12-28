//! Which parts of a file are read, and what the answers tell of a file that changes.

#![expect(clippy::cast_possible_truncation, reason = "a test may fail loudly")]

mod support;

use fdash_text_model::{FileBytes, Missing, News, RangeAnswer};
use support::{Content, TestFile};

const PART: u64 = 256 * 1024;

/// Bytes that differ from part to part.
fn content(length: u64) -> Vec<u8> {
    (0..length).map(|at| (at % 251 + at / PART) as u8).collect()
}

/// Asks until the bytes are there, and says what was told on the way.
fn read(bytes: &mut FileBytes, file: &mut TestFile, from: u64, to: u64) -> (Vec<u8>, Vec<News>) {
    let mut news = Vec::new();
    loop {
        if let Ok(found) = bytes.read(from, to) {
            return (found, news);
        }
        news.extend(answer(bytes, file));
    }
}

fn answer(bytes: &mut FileBytes, file: &mut TestFile) -> Vec<News> {
    let mut news = Vec::new();
    loop {
        let asks = bytes.asks();
        if asks.is_empty() {
            news.retain(|news| *news != News::Nothing);
            return news;
        }
        for ask in asks {
            let answer = file.read(ask.from, ask.to);
            news.push(bytes.take(ask.id, answer));
        }
    }
}

fn refresh(bytes: &mut FileBytes, file: &mut TestFile) -> Vec<News> {
    bytes.refresh();
    answer(bytes, file)
}

#[test]
fn any_range_is_read_in_whole_parts_and_only_once() {
    let all = content(2 * PART + 100);
    let mut file = TestFile::of(all.clone());
    let mut bytes = FileBytes::default();
    let (from, to) = (PART - 10, 2 * PART + 10);
    let (found, _) = read(&mut bytes, &mut file, from, to);
    assert_eq!(found, all[from as usize..to as usize]);
    let parts = [0, 1, 2].map(|part| (part * PART, (part + 1) * PART));
    assert_eq!(file.asked, parts);
    let (found, _) = read(&mut bytes, &mut file, 0, u64::MAX);
    assert_eq!((found, file.asked.len()), (all, 3));
    assert_eq!(bytes.size(), 2 * PART + 100);
}

#[test]
fn of_the_start_no_more_is_read_until_it_is_needed() {
    let all = content(3 * PART);
    let mut file = TestFile::of(all.clone());
    let mut bytes = FileBytes::default();
    assert_eq!(bytes.read_start(100), Err(Missing));
    assert_eq!(bytes.read(2 * PART, 2 * PART + 10), Err(Missing));
    answer(&mut bytes, &mut file);
    assert_eq!(file.asked, [(0, 100), (2 * PART, 3 * PART)]);
    assert_eq!(bytes.read_start(100), Ok(all[..100].to_vec()));
    let (found, _) = read(&mut bytes, &mut file, 50, 200);
    assert_eq!(found, all[50..200]);
    assert_eq!(file.asked[2..], [(0, PART)]);
    // Wanted together with more of the same part, it is one question.
    let mut bytes = FileBytes::default();
    assert_eq!(bytes.read(0, 200), Err(Missing));
    assert_eq!(bytes.read_start(100), Err(Missing));
    answer(&mut bytes, &mut file);
    assert_eq!(file.asked[3..], [(0, PART)]);
}

#[test]
fn only_so_much_of_a_large_file_is_kept() {
    let mut file = TestFile::numbered(256_000_000);
    let mut bytes = FileBytes::default();
    for step in 0..100 {
        read(
            &mut bytes,
            &mut file,
            step * 50_000_000,
            step * 50_000_000 + 10,
        );
    }
    let asked = file.asked.len();
    // The last ones are here, the first ones are read again.
    read(&mut bytes, &mut file, 99 * 50_000_000, 99 * 50_000_000 + 10);
    assert_eq!(file.asked.len(), asked);
    read(&mut bytes, &mut file, 0, 10);
    assert_eq!(file.asked.len(), asked + 1);
}

#[test]
fn a_part_is_asked_for_once_until_it_fails() {
    let mut file = TestFile::of("0123456789");
    let mut bytes = FileBytes::default();
    assert_eq!(bytes.read(0, 4), Err(Missing));
    let asks = bytes.asks();
    assert_eq!(asks.len(), 1);
    assert_eq!(bytes.read(2, 6), Err(Missing));
    assert_eq!(bytes.asks(), []);
    assert!(bytes.failed(asks[0].id));
    // Nobody waits for it any more.
    assert!(!bytes.failed(asks[0].id));
    assert_eq!(read(&mut bytes, &mut file, 8, 10).0, b"89");
}

#[test]
fn it_goes_on_with_a_file_that_grew() {
    let mut file = TestFile::of("0123456789");
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 10);
    file.write(Content::Bytes(b"0123456789abcdefgh".to_vec()));
    assert_eq!(refresh(&mut bytes, &mut file), [News::Refreshed]);
    assert_eq!(bytes.size(), 18);
    let asked = file.asked.len();
    // What the question brought is not read again.
    assert_eq!(read(&mut bytes, &mut file, 0, 18).0, b"0123456789abcdefgh");
    assert_eq!(file.asked.len(), asked);
}

#[test]
fn a_file_that_got_shorter_or_has_another_content_is_another_one() {
    for content in ["01234", "012345678x", "another text that is longer"] {
        let mut file = TestFile::of("0123456789");
        let mut bytes = FileBytes::default();
        read(&mut bytes, &mut file, 0, 10);
        file.write(Content::Bytes(content.into()));
        assert_eq!(
            refresh(&mut bytes, &mut file),
            [News::Replaced],
            "{content}"
        );
        assert_eq!(read(&mut bytes, &mut file, 0, 100).0, content.as_bytes());
    }
}

#[test]
fn any_read_tells_of_another_file() {
    let mut file = TestFile::of(content(3 * PART));
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 10);
    let mut other = content(4 * PART);
    other[..PART as usize].fill(b'x');
    file.write(Content::Bytes(other));
    let (_, news) = read(&mut bytes, &mut file, 2 * PART, 2 * PART + 10);
    assert_eq!(news, [News::Replaced]);
}

#[test]
fn another_time_of_the_same_file_is_no_change_but_it_is_read_again() {
    let mut file = TestFile::of(content(2 * PART));
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 2 * PART);
    file.version = 2;
    assert_eq!(refresh(&mut bytes, &mut file), [News::Refreshed]);
    assert_eq!(bytes.size(), 2 * PART);
    let asked = file.asked.len();
    read(&mut bytes, &mut file, 0, 8);
    assert_eq!(file.asked.len(), asked + 1);
}

#[test]
fn what_waits_for_the_look_at_a_changed_file_is_not_asked_again() {
    let mut file = TestFile::of(content(3 * PART));
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 10);
    file.version = 2;
    assert_eq!(bytes.read(PART, 3 * PART), Err(Missing));
    bytes.refresh();
    let asks = bytes.asks();
    assert_eq!(asks.len(), 3);
    for ask in asks {
        let answer = file.read(ask.from, ask.to);
        assert_eq!(bytes.take(ask.id, answer), News::Nothing);
    }
    let look = bytes.asks();
    assert_eq!(look.len(), 1);
    for _ in 0..3 {
        assert_eq!(bytes.read(PART, 3 * PART), Err(Missing));
        bytes.refresh();
        assert_eq!(bytes.asks(), []);
    }
    let answer = file.read(look[0].from, look[0].to);
    assert_eq!(bytes.take(look[0].id, answer), News::Refreshed);
    assert_eq!(
        bytes.read(PART, 3 * PART).map(|read| read.len() as u64),
        Ok(2 * PART)
    );
    // When that look fails, the answers are lost, and asked for again.
    file.version = 3;
    assert_eq!(bytes.read(0, PART), Err(Missing));
    let part = bytes.asks()[0];
    let answer = file.read(part.from, part.to);
    assert_eq!(bytes.take(part.id, answer), News::Nothing);
    let look = bytes.asks()[0];
    assert_eq!(bytes.read(0, PART), Err(Missing));
    assert_eq!(bytes.asks(), []);
    bytes.failed(look.id);
    assert_eq!(read(&mut bytes, &mut file, 0, PART).0.len() as u64, PART);
}

#[test]
fn parts_that_somebody_waits_for_are_kept_beyond_the_budget() {
    let mut file = TestFile::numbered(256_000_000);
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 10);
    file.asked.clear();
    let ranges = [1, 2, 3].map(|at| (at * 100 * PART, (at * 100 + 8) * PART));
    let mut waiting = ranges.to_vec();
    let mut asks = Vec::new();
    while !waiting.is_empty() {
        waiting.retain(|(from, to)| bytes.read(*from, *to).is_err());
        asks.extend(bytes.asks());
        // The answers come from all over the file.
        if !asks.is_empty() {
            let ask = asks.remove(asks.len() * 5 / 8);
            let answer = file.read(ask.from, ask.to);
            bytes.take(ask.id, answer);
        }
    }
    assert_eq!(file.asked.len(), 24);
    // Nobody waits any more: the parts used last stay, those before them are let go.
    let (first, last) = (400 * PART, 500 * PART);
    read(&mut bytes, &mut file, first, first + 10);
    read(&mut bytes, &mut file, last, last + 10);
    assert!(bytes.read(first, first + 10).is_ok());
    let kept = (0..24).filter(|at| {
        let from = ((at / 8 + 1) * 100 + at % 8) * PART;
        bytes.read(from, from + 10).is_ok()
    });
    assert_eq!(kept.count(), 14);
}

#[test]
fn a_file_may_end_before_what_is_asked_for() {
    let mut file = TestFile::of("0123456789");
    let mut bytes = FileBytes::default();
    assert_eq!(bytes.read(5 * PART, 6 * PART), Err(Missing));
    let ask = bytes.asks()[0];
    // The core tells no version with an answer without bytes.
    let nothing = RangeAnswer {
        bytes: Vec::new(),
        size: 10,
        version: None,
    };
    assert_eq!(bytes.take(ask.id, nothing), News::Nothing);
    assert_eq!(bytes.read(5 * PART, 6 * PART), Ok(Vec::new()));
    assert_eq!(bytes.size(), 10);
    assert_eq!(read(&mut bytes, &mut file, 0, 10).0, b"0123456789");
}

#[test]
fn answers_of_a_growing_file_come_in_any_order() {
    let all = content(4 * PART);
    for knows_it in [true, false] {
        let mut file = TestFile::of(&all[..(2 * PART + 10) as usize]);
        let mut bytes = FileBytes::default();
        if knows_it {
            read(&mut bytes, &mut file, 2 * PART, 2 * PART + 10);
        }
        let mut answers = Vec::new();
        for part in 0..2 {
            assert_eq!(bytes.read(part * PART, part * PART + 8), Err(Missing));
            let ask = bytes.asks()[0];
            answers.push((ask.id, file.read(ask.from, ask.to)));
            let grown = file.size() + 1000;
            file.write(Content::Bytes(all[..grown as usize].to_vec()));
        }
        bytes.refresh();
        let ask = bytes.asks()[0];
        answers.push((ask.id, file.read(ask.from, ask.to)));
        for (id, answer) in answers.into_iter().rev() {
            assert_ne!(bytes.take(id, answer), News::Replaced);
            // It may have to look whether the file is the same one.
            let news = self::answer(&mut bytes, &mut file);
            assert!(!news.contains(&News::Replaced));
        }
        assert_eq!(bytes.size(), file.size());
        let (found, news) = read(&mut bytes, &mut file, 0, 2 * PART);
        assert_eq!(
            (found.as_slice(), news.len()),
            (&all[..2 * PART as usize], 0)
        );
    }
}
