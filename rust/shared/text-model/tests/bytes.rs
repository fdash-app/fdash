//! Which parts of a file are read, and what the answers tell of a file that changes.

#![expect(clippy::cast_possible_truncation, reason = "a test may fail loudly")]

mod support;

use fdash_text_model::{FileBytes, Missing, News, RangeAnswer, RangeAsk, WhyNotRead};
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
            assert_eq!(bytes.take(ask.id, answer), News::Nothing);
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

/// Numbers that look random and are the same in each run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 8) % most
    }

    fn one_in(&mut self, times: u64) -> bool {
        self.below(times) == 0
    }

    fn take<T>(&mut self, from: &mut Vec<T>) -> Option<T> {
        let most = from.len() as u64;
        (most > 0).then(|| from.remove(self.below(most) as usize))
    }
}

/// The bytes from `from` of one of many files, no two of which have the same byte anywhere: each part of a file is one
/// byte again and again.
fn content_of(file: u64, from: u64, to: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in from / PART..to.div_ceil(PART) {
        let end = to.min((part + 1) * PART).max(from);
        bytes.resize((end - from) as usize, (part + file * 17) as u8);
    }
    bytes
}

/// Reads, looks for changes, and answers that come late and in any order, or not at all, while the file grows and gets
/// another time, and is replaced where `is_replaced`. How often it was taken for another one.
fn read_while_it_changes(seed: u64, is_replaced: bool) -> usize {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (mut now, mut length) = (0, dice.below(10 * PART));
    let mut file = TestFile::of(content_of(now, 0, length));
    let mut bytes = FileBytes::default();
    let mut wanted: Vec<(u64, u64)> = Vec::new();
    let mut asks: Vec<RangeAsk> = Vec::new();
    let mut answers: Vec<(u64, RangeAnswer)> = Vec::new();
    let mut replaced = 0;
    for _ in 0..100 {
        if dice.one_in(3) {
            let from = dice.below(length + PART);
            wanted.push((from, from + dice.below(4 * PART)));
        }
        if dice.one_in(12) {
            length += dice.below(2 * PART);
            file.write(Content::Bytes(content_of(now, 0, length)));
        }
        if is_replaced && dice.one_in(30) {
            now += 1;
            // Often as large as before.
            if dice.one_in(2) {
                length = dice.below(10 * PART);
            }
            file.write(Content::Bytes(content_of(now, 0, length)));
        }
        file.version += u32::from(dice.one_in(40));
        if dice.one_in(10) {
            bytes.refresh();
        }
        wanted.retain(|(from, to)| {
            let Ok(found) = bytes.read(*from, *to) else {
                return true;
            };
            let end = from + found.len() as u64;
            let is_of_one = (0..=now).any(|file| found == content_of(file, *from, end));
            assert!(is_of_one, "seed {seed}: bytes of two files");
            false
        });
        asks.extend(bytes.asks());
        for _ in 0..dice.below(4) {
            if let Some(ask) = dice.take(&mut asks) {
                if dice.one_in(12) {
                    bytes.failed(ask.id);
                } else {
                    answers.push((ask.id, file.read(ask.from, ask.to)));
                }
            }
        }
        for _ in 0..dice.below(4) {
            if let Some((id, answer)) = dice.take(&mut answers) {
                replaced += usize::from(bytes.take(id, answer) == News::Replaced);
            }
        }
    }
    // The rest comes in. One more look, and all is as it is in the file.
    for (id, answer) in answers {
        replaced += usize::from(bytes.take(id, answer) == News::Replaced);
    }
    for ask in asks {
        bytes.failed(ask.id);
    }
    let news = refresh(&mut bytes, &mut file);
    replaced += news.iter().filter(|news| **news == News::Replaced).count();
    let (found, _) = read(&mut bytes, &mut file, 0, length + 1);
    assert!(found == file.part(0, length), "seed {seed}: old bytes");
    replaced
}

#[test]
fn a_file_that_only_grows_is_never_taken_for_another_one() {
    for seed in 1..=25 {
        assert_eq!(read_while_it_changes(seed, false), 0, "seed {seed}");
    }
}

#[test]
fn bytes_of_two_files_are_never_mixed() {
    let replaced: usize = (1..=25).map(|seed| read_while_it_changes(seed, true)).sum();
    assert!(replaced > 25, "{replaced}");
}

#[test]
fn a_part_behind_the_end_tells_nothing_of_a_file_that_grew() {
    let all = content(PART);
    let mut file = TestFile::of(&all[..100]);
    let mut bytes = FileBytes::default();
    // The size is not known yet, and the part behind the end comes last.
    assert_eq!(bytes.read(0, 4 * PART), Err(Missing));
    answer(&mut bytes, &mut file);
    file.write(Content::Bytes(all[..5000].to_vec()));
    assert_eq!(refresh(&mut bytes, &mut file), [News::Refreshed]);
    assert_eq!(read(&mut bytes, &mut file, 0, PART).0, all[..5000]);
}

#[test]
fn what_is_known_stands_still_while_a_look_is_on_its_way() {
    let all = content(4 * PART);
    let mut file = TestFile::of(&all[..(2 * PART + 10) as usize]);
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 2 * PART, 2 * PART + 10);
    file.version += 1;
    assert_eq!(bytes.read(0, 10), Err(Missing));
    let part = bytes.asks()[0];
    let answer = file.read(part.from, part.to);
    assert_eq!(bytes.take(part.id, answer), News::Nothing);
    bytes.refresh();
    let asks = bytes.asks();
    let mut answers = Vec::new();
    // The look is answered before the file grows, the refresh after it, and that one comes first.
    for ask in asks {
        answers.push((ask.id, file.read(ask.from, ask.to)));
        file.write(Content::Bytes(all[..(2 * PART + 5000) as usize].to_vec()));
    }
    for (id, answer) in answers.into_iter().rev() {
        assert_ne!(bytes.take(id, answer), News::Replaced);
    }
    let news = self::answer(&mut bytes, &mut file);
    assert!(!news.contains(&News::Replaced), "{news:?}");
    assert_eq!(bytes.size(), 2 * PART + 5000);
}

#[test]
fn another_file_is_noticed_also_after_a_change_of_only_the_time() {
    let mut file = TestFile::of(content(2 * PART));
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 2 * PART);
    file.version += 1;
    assert_eq!(refresh(&mut bytes, &mut file), [News::Refreshed]);
    // It is larger, and nothing of the old one was read since.
    file.write(Content::Bytes(vec![b'x'; (3 * PART) as usize]));
    assert_eq!(refresh(&mut bytes, &mut file), [News::Replaced]);
}

#[test]
fn what_is_put_between_the_parts_that_are_kept_is_noticed() {
    let mut all = content(6 * PART);
    let mut file = TestFile::of(all.clone());
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 3 * PART, 3 * PART + 10);
    read(&mut bytes, &mut file, 0, 10);
    // Behind the part used last, before the other one.
    let at = (2 * PART) as usize;
    all.splice(at..at, [7; 100]);
    file.write(Content::Bytes(all));
    assert_eq!(refresh(&mut bytes, &mut file), [News::Replaced]);
}

#[test]
fn a_file_that_gets_another_time_all_the_time_is_not_asked_for_without_end() {
    let mut file = TestFile::of(content(2 * PART));
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 10);
    let mut answer = |bytes: &mut FileBytes| {
        let mut told = News::Nothing;
        for ask in bytes.asks() {
            file.version += 1;
            let news = bytes.take(ask.id, file.read(ask.from, ask.to));
            if news != News::Nothing {
                told = news;
            }
        }
        told
    };
    bytes.refresh();
    // The question, and one look.
    assert_eq!(answer(&mut bytes), News::Nothing);
    assert_eq!(answer(&mut bytes), News::Refreshed);
    // Its parts are never there together, and that is told.
    let told = (0..20).find_map(|_| {
        assert_eq!(bytes.read(0, 2 * PART), Err(Missing));
        Some(answer(&mut bytes)).filter(|news| *news != News::Nothing)
    });
    assert_eq!(told, Some(News::NotRead(WhyNotRead::ChangesTooFast)));
}

#[test]
fn answers_that_are_too_short_are_not_asked_for_without_end() {
    let mut file = TestFile::of(content(2 * PART));
    let mut bytes = FileBytes::default();
    let mut short = |bytes: &mut FileBytes, is_short: bool| {
        let ask = bytes.asks()[0];
        let mut answer = file.read(ask.from, ask.to);
        if is_short {
            answer.bytes.pop();
        }
        bytes.take(ask.id, answer)
    };
    for tries in 0..2 {
        // Twice is no failure: the file may have grown between the size and the bytes.
        for _ in 0..2 {
            assert_eq!(bytes.read(0, PART), Err(Missing));
            assert_eq!(short(&mut bytes, true), News::Nothing);
        }
        assert_eq!(bytes.read(0, PART), Err(Missing));
        let news = short(&mut bytes, tries == 0);
        let too_short = News::NotRead(WhyNotRead::TooShort);
        assert_eq!(news == too_short, tries == 0);
    }
    assert_eq!(bytes.read(0, PART).map(|read| read.len() as u64), Ok(PART));
}

#[test]
fn a_refresh_is_told_though_the_look_it_waits_for_comes_short() {
    let mut file = TestFile::of(content(2 * PART));
    let mut bytes = FileBytes::default();
    read(&mut bytes, &mut file, 0, 10);
    file.version += 1;
    bytes.refresh();
    let ask = bytes.asks()[0];
    let news = bytes.take(ask.id, file.read(ask.from, ask.to));
    assert_eq!(news, News::Nothing);
    let look = bytes.asks()[0];
    let mut short = file.read(look.from, look.to);
    short.bytes.truncate(100);
    assert_eq!(bytes.take(look.id, short), News::Nothing);
    assert_eq!(answer(&mut bytes, &mut file), [News::Refreshed]);
}
