//! A text of a described screen: what a plugin asks of it, and what it is told.

#![expect(clippy::unwrap_used, reason = "a test may fail loudly")]

mod support;

use fdash_contracts::{
    ScreenTextAct, ScreenTextActFindMatch, ScreenTextActGoTo, ScreenTextActGoToLine,
    ScreenTextActSelect, ScreenTextNews, ScreenTextRange, ScreenTextSearch, ScreenTextSearchFailed,
    ScreenTextSearchFound, TextArrivalDto,
};
use fdash_text_model::{CoreFailure, KeyDone, TextAct, TextOptions, TextTool, TextViewer};
use support::{Content, LINE_BYTES, Reader, TestFile, numbered};

const SECOND: u64 = 1000;
/// More lines than are loaded whole.
const LARGE: u64 = 200_000;

fn small() -> Reader {
    Reader::of(TestFile::of("one needle\ntwo\nthree needle\nneedle four\n"))
}

/// A text that nothing was read of yet.
fn unread(file: TestFile) -> Reader {
    let mut reader = Reader::of(file);
    reader.text = TextViewer::new(0, TextOptions::default(), 0);
    reader
}

fn news(reader: &Reader) -> ScreenTextNews {
    reader.text.news().unwrap()
}

fn search(reader: &Reader) -> Option<ScreenTextSearch> {
    news(reader).search
}

fn act(reader: &mut Reader, act: &ScreenTextAct) {
    reader.text.do_act(act);
    reader.settle();
}

fn look_for(reader: &mut Reader, text: &str) {
    reader.text.search_for(Some(text), false);
    reader.settle();
}

fn go_to_line(reader: &mut Reader, line: u64) {
    act(
        reader,
        &ScreenTextAct::GoToLine(ScreenTextActGoToLine { line }),
    );
}

fn found(number: u64, count: u64) -> ScreenTextSearch {
    ScreenTextSearch::Found(ScreenTextSearchFound {
        number: Some(number),
        count: Some(count),
        percent: None,
    })
}

fn first(reader: &Reader) -> String {
    reader.seen().remove(0) + "\n"
}

fn last(reader: &Reader) -> String {
    reader.seen().pop().unwrap() + "\n"
}

/// The line that was gone to and how many there are; why it did not get there; nothing while it is on its way.
fn arrival(reader: &mut Reader) -> Option<Result<(u64, u64), Option<String>>> {
    Some(match reader.text.take_arrival()? {
        TextArrivalDto::There(there) => Ok((there.at.line, there.at.lines)),
        TextArrivalDto::Nowhere(nowhere) => {
            Err(nowhere.reason.map(|why| why.to_string_lossy().into_owned()))
        }
    })
}

#[test]
fn nothing_is_told_before_something_is_seen() {
    let text = TextViewer::new(0, TextOptions::default(), 0);
    assert_eq!(text.news(), None);
    let told = news(&small());
    assert_eq!((told.place, told.line, told.search), (0, None, None));
    assert_eq!(
        (told.size, told.is_small, told.is_binary, told.has_broken),
        (40, true, false, false)
    );
}

#[test]
fn a_small_text_is_searched_a_moment_after_the_search_changed() {
    let mut reader = small();
    look_for(&mut reader, "needle");
    // Nothing is said of a search that has just begun.
    assert_eq!(search(&reader), None);
    reader.wait(SECOND);
    assert_eq!(search(&reader), Some(found(1, 3)));
    act(&mut reader, &ScreenTextAct::FindNext);
    assert_eq!(search(&reader), Some(found(2, 3)));
    // The same once more is no change.
    look_for(&mut reader, "needle");
    reader.wait(SECOND);
    assert_eq!(search(&reader), Some(found(2, 3)));
    act(&mut reader, &ScreenTextAct::FindPrevious);
    act(&mut reader, &ScreenTextAct::FindPrevious);
    assert_eq!(search(&reader), Some(found(3, 3)));
    let second = ScreenTextActFindMatch { number: 2 };
    act(&mut reader, &ScreenTextAct::FindMatch(second));
    assert_eq!(search(&reader), Some(found(2, 3)));
    look_for(&mut reader, "nowhere");
    reader.wait(SECOND);
    assert_eq!(search(&reader), Some(ScreenTextSearch::NotFound));
}

#[test]
fn other_letters_are_another_search_when_the_case_counts() {
    let mut reader = Reader::of(TestFile::of("Needle needle\n"));
    look_for(&mut reader, "needle");
    reader.wait(SECOND);
    assert_eq!(search(&reader), Some(found(1, 2)));
    reader.text.search_for(Some("needle"), true);
    reader.settle();
    reader.wait(SECOND);
    assert_eq!(search(&reader), Some(found(1, 1)));
}

#[test]
fn what_was_found_is_selected_when_the_search_is_over() {
    let mut reader = small();
    look_for(&mut reader, "needle");
    reader.wait(SECOND);
    reader.text.search_for(None, false);
    reader.settle();
    let told = news(&reader);
    assert_eq!(told.search, None);
    assert_eq!(told.selection, Some(ScreenTextRange { from: 4, to: 10 }));
    assert_eq!(reader.text.marked().0, None);
}

#[test]
fn a_large_text_and_one_that_opens_with_a_search_wait_to_be_asked() {
    let line = "some text without it\n".repeat(150_000);
    let mut large = Reader::of(TestFile::of(line + "needle\n"));
    look_for(&mut large, "needle");
    large.wait(SECOND);
    assert_eq!(search(&large), Some(ScreenTextSearch::Waiting));
    assert_eq!(large.scans, []);
    act(&mut large, &ScreenTextAct::FindNext);
    assert_eq!(search(&large), Some(found(1, 1)));

    let mut opened = unread(TestFile::of("one needle\ntwo needle\n"));
    look_for(&mut opened, "needle");
    opened.wait(SECOND);
    assert_eq!(search(&opened), Some(ScreenTextSearch::Waiting));
    act(&mut opened, &ScreenTextAct::FindNext);
    assert_eq!(search(&opened), Some(found(1, 2)));
}

#[test]
fn a_search_that_takes_long_is_told_and_can_be_stopped() {
    let mut reader = small();
    look_for(&mut reader, "needle");
    reader.wait(SECOND);
    reader.holds_scans = true;
    look_for(&mut reader, "four");
    reader.wait(450);
    assert_eq!(search(&reader), Some(found(1, 3)));
    reader.wait(SECOND);
    let told = search(&reader).unwrap();
    assert!(matches!(told, ScreenTextSearch::Searching(_)), "{told:?}");
    act(&mut reader, &ScreenTextAct::StopSearch);
    assert_eq!(search(&reader), Some(ScreenTextSearch::Stopped));
}

#[test]
fn a_search_that_failed_says_why() {
    let mut reader = small();
    reader.scan_failures = vec![CoreFailure::protocol("no such luck".to_owned())];
    look_for(&mut reader, "needle");
    reader.wait(SECOND);
    let failed = ScreenTextSearchFailed {
        reason: "no such luck".into(),
    };
    assert_eq!(search(&reader), Some(ScreenTextSearch::Failed(failed)));
}

#[test]
fn the_place_and_its_line_are_told_together_once_it_stands_still() {
    let mut reader = Reader::of(TestFile::numbered(1000));
    reader.text.set_options(TextOptions {
        word_wrap: false,
        line_numbers: true,
    });
    reader.wait(SECOND);
    assert_eq!((news(&reader).place, news(&reader).line), (0, Some(1)));
    reader.scroll(10);
    assert_eq!((news(&reader).place, news(&reader).line), (0, Some(1)));
    reader.wait(SECOND);
    let told = news(&reader);
    assert_eq!((told.place, told.line), (10 * LINE_BYTES, Some(11)));
}

#[test]
fn it_says_once_when_it_is_at_a_line() {
    let mut reader = Reader::of(TestFile::numbered(LARGE));
    assert_eq!(arrival(&mut reader), None);
    reader.holds_scans = true;
    go_to_line(&mut reader, 5000);
    assert_eq!(arrival(&mut reader), None);
    reader.release();
    assert_eq!(arrival(&mut reader), Some(Ok((5000, LARGE))));
    assert_eq!(first(&reader), numbered(5000));
    assert_eq!(arrival(&mut reader), None);
    go_to_line(&mut reader, LARGE + 5);
    assert_eq!(arrival(&mut reader), Some(Ok((LARGE, LARGE))));
}

#[test]
fn it_says_that_it_did_not_get_to_a_line() {
    let mut reader = Reader::of(TestFile::numbered(LARGE));
    reader.scan_failures = vec![CoreFailure::protocol("gone".to_owned())];
    go_to_line(&mut reader, 5000);
    assert_eq!(arrival(&mut reader), Some(Err(Some("gone".to_owned()))));
    reader.holds_scans = true;
    go_to_line(&mut reader, 5000);
    // Another file ends all that was asked of it.
    reader.file.write(Content::Lines(10));
    reader.key("End");
    assert_eq!(arrival(&mut reader), Some(Err(None)));
}

#[test]
fn it_goes_to_bytes_and_selects_them() {
    let mut reader = Reader::of(TestFile::numbered(LARGE));
    let byte = 7000 * LINE_BYTES;
    act(
        &mut reader,
        &ScreenTextAct::GoTo(ScreenTextActGoTo { byte }),
    );
    reader.wait(SECOND);
    assert_eq!(news(&reader).place, byte);
    let select = |range| ScreenTextAct::Select(ScreenTextActSelect { range });
    act(
        &mut reader,
        &select(Some(ScreenTextRange { from: 5, to: 9 })),
    );
    assert_eq!(
        news(&reader).selection,
        Some(ScreenTextRange { from: 5, to: 9 })
    );
    act(&mut reader, &select(None));
    assert_eq!(news(&reader).selection, None);
    act(&mut reader, &ScreenTextAct::GoToEnd);
    assert_eq!(last(&reader), numbered(LARGE));
}

#[test]
fn a_followed_text_opens_at_its_end_and_goes_on_with_it() {
    let mut reader = unread(TestFile::numbered(LARGE));
    reader.text.set_follow(true);
    reader.settle();
    assert_eq!(last(&reader), numbered(LARGE));
    reader.file.write(Content::Lines(LARGE + 10));
    reader.wait(2 * SECOND);
    assert_eq!(last(&reader), numbered(LARGE + 10));
    // Who scrolls up stays there.
    reader.scroll(-100);
    let seen = reader.seen();
    reader.file.write(Content::Lines(LARGE + 20));
    reader.wait(3 * SECOND);
    assert_eq!(reader.seen(), seen);
    reader.text.set_follow(false);
    reader.key("End");
    let asked = reader.file.asked.len();
    reader.wait(5 * SECOND);
    assert_eq!(reader.file.asked.len(), asked);
}

#[test]
fn an_act_wins_over_following_when_both_come_at_the_opening() {
    let mut reader = unread(TestFile::numbered(LARGE));
    reader.text.set_follow(true);
    act(
        &mut reader,
        &ScreenTextAct::GoTo(ScreenTextActGoTo { byte: 0 }),
    );
    reader.wait(3 * SECOND);
    assert_eq!(first(&reader), numbered(1));
}

#[test]
fn a_followed_text_that_was_away_for_long_is_followed_again_after_retry() {
    let mut reader = Reader::of(TestFile::numbered(1000));
    reader.text.set_follow(true);
    reader.settle();
    reader.broken = Some("not found".to_owned());
    reader.wait(15 * SECOND);
    assert!(reader.is_failed());
    reader.broken = None;
    reader.press(TextTool::Retry);
    reader.file.write(Content::Lines(1010));
    reader.wait(2 * SECOND);
    assert!(!reader.is_failed());
    assert_eq!(last(&reader), numbered(1010));
}

#[test]
fn its_keys_scroll_and_select_but_open_nothing() {
    let mut reader = small();
    for chord in ["Ctrl+F", "Ctrl+G", "Alt+Z", "Alt+N", "Alt+O", "Escape"] {
        assert_eq!(reader.text.move_key(chord), KeyDone::NotMine, "{chord}");
    }
    assert_eq!(reader.text.move_key("Ctrl+A"), KeyDone::Done);
    assert_eq!(
        news(&reader).selection,
        Some(ScreenTextRange { from: 0, to: 40 })
    );
    reader.text.act(TextAct::Selected(None));
    assert!(matches!(reader.text.move_key("Space"), KeyDone::Scroll(_)));
}
