//! The search of a view without a viewer around it: how it goes, how many there are, and the way to the n-th match.

mod support;

use fdash_contracts::TEXT_QUERY_MAX_LENGTH;
use fdash_text_model::{MatchCount, Query, SearchState};
use support::desk::{Desk, HALF};
use support::{Content, TestFile};

/// Eight lines: "one" is at 0, 8, 16 and 28.
const TEXT: &str = "one\ntwo\none\ntwo\nONE\ntwo\nand\none\n";

fn searched(text: &str) -> Desk {
    let mut desk = Desk::of(TestFile::of(TEXT), &[0]);
    desk.look_for(text, false);
    desk
}

#[test]
fn a_query_alone_searches_nothing() {
    let desk = searched("one");
    assert_eq!((desk.found(), desk.state()), (None, &SearchState::Unknown));
    assert_eq!(desk.asked, []);
}

#[test]
fn it_goes_to_the_next_and_the_previous_match_around_the_ends() {
    let mut desk = searched("one");
    let mut known = Vec::new();
    for back in [false, true, true, false, false] {
        desk.find(back);
        known.push(desk.known());
        assert_eq!(Some(desk.views[0].seen().0), desk.found());
    }
    let expected = [(0, 1), (28, 4), (16, 3), (28, 4), (0, 1)];
    assert_eq!(
        known,
        expected.map(|(byte, number)| (Some(byte), Some(number), 4))
    );
    assert_eq!(desk.counted(), 1);
}

#[test]
fn it_matches_the_case_when_asked() {
    let mut desk = searched("one");
    desk.look_for("ONE", true);
    desk.find(false);
    assert_eq!(desk.known(), (Some(16), Some(1), 1));
    desk.look_for("One", true);
    desk.find(false);
    assert_eq!((desk.found(), desk.state()), (None, &SearchState::NotFound));
}

#[test]
fn it_goes_to_the_match_with_a_number() {
    let mut desk = searched("one");
    // Nothing was found or counted before, and 0 and 9 are no numbers of a match.
    for (number, known) in [
        (3, (16, 3)),
        (1, (0, 1)),
        (4, (28, 4)),
        (0, (0, 1)),
        (9, (28, 4)),
    ] {
        desk.find_nth(number);
        assert_eq!(desk.known(), (Some(known.0), Some(known.1), 4));
        assert_eq!(desk.views[0].seen().0, known.0);
    }
    assert_eq!(desk.counted(), 1);
    desk.find(true);
    assert_eq!(desk.known(), (Some(16), Some(3), 4));
}

#[test]
fn there_is_no_match_with_a_number_when_there_is_none() {
    let mut desk = searched("three");
    desk.find_nth(2);
    assert_eq!((desk.found(), desk.state()), (None, &SearchState::NotFound));
    desk.look_for("", false);
    desk.find_nth(1);
    assert_eq!(desk.state(), &SearchState::Unknown);
    assert!(!desk.views[0].is_searching());
}

#[test]
fn a_part_with_more_matches_than_an_answer_holds_is_asked_again() {
    let mut file = TestFile::of("x\n".repeat(25_000));
    file.part_bytes = u64::MAX;
    let mut desk = Desk::of(file, &[0]);
    desk.look_for("x", false);
    for number in [10_000, 10_001, 24_999] {
        let before = desk.asked.len();
        desk.find_nth(number);
        assert_eq!(desk.known(), (Some(2 * (number - 1)), Some(number), 25_000));
        assert!(desk.asked.len() > before);
    }
}

#[test]
fn matches_are_counted_again_for_a_number_when_the_file_has_grown() {
    let mut desk = searched("one");
    desk.find_nth(9);
    assert_eq!(desk.known(), (Some(28), Some(4), 4));
    let grown = format!("{TEXT}one\n");
    desk.file.write(Content::Bytes(grown.into()));
    desk.reader.refresh();
    desk.settle();
    desk.find_nth(9);
    assert_eq!(desk.known(), (Some(32), Some(5), 5));
}

#[test]
fn it_says_how_far_it_is_and_can_be_stopped() {
    let mut desk = searched("one");
    desk.held = Some(Vec::new());
    desk.find(false);
    assert!(desk.views[0].is_searching());
    desk.progress();
    assert_eq!(desk.state(), &SearchState::Searching(HALF));
    desk.stop();
    assert_eq!((desk.found(), desk.state()), (None, &SearchState::Stopped));
    assert_eq!(desk.cancelled.len(), 1);

    desk.held = Some(Vec::new());
    desk.find(false);
    desk.release_one();
    assert_eq!(
        (desk.found(), desk.state()),
        (Some(0), &SearchState::Found(MatchCount::Unknown))
    );
    desk.progress();
    let counting = SearchState::Found(MatchCount::Counting(HALF));
    assert_eq!(desk.state(), &counting);
    desk.stop();
    let not_counted = SearchState::Found(MatchCount::NotCounted);
    assert_eq!((desk.found(), desk.state()), (Some(0), &not_counted));
    assert!(!desk.views[0].is_searching());

    // They are not counted for the next one, but for one with a number.
    desk.held = None;
    let counted = desk.counted();
    desk.find(false);
    assert_eq!((desk.found(), desk.state()), (Some(8), &not_counted));
    assert_eq!(desk.counted(), counted);
    desk.find_nth(3);
    assert_eq!(desk.known(), (Some(16), Some(3), 4));
}

#[test]
fn the_way_to_a_number_can_be_stopped_and_left_for_the_next_match() {
    let mut desk = searched("one");
    desk.held = Some(Vec::new());
    desk.find_nth(3);
    desk.progress();
    assert_eq!(desk.state(), &SearchState::Searching(HALF));
    desk.stop();
    assert_eq!((desk.found(), desk.state()), (None, &SearchState::Stopped));
    assert!(!desk.views[0].is_searching());

    // All are being counted for the third when the next one is wanted.
    desk.held = Some(Vec::new());
    desk.find_nth(3);
    desk.find(false);
    while desk.held.as_ref().is_some_and(|held| !held.is_empty()) {
        desk.release_one();
    }
    assert_eq!(desk.known(), (Some(0), Some(1), 4));
}

/// The third of a text that does not occur is wanted, then the next: the counting began first, and is answered last.
fn next_while_counting_nothing() -> Desk {
    let mut desk = searched("three");
    desk.held = Some(Vec::new());
    desk.find_nth(3);
    desk.find(false);
    desk.first_comes_last();
    desk
}

#[test]
fn nothing_found_stays_nothing_found_when_the_counts_come() {
    let mut desk = next_while_counting_nothing();
    // Up to the end, then from the beginning on.
    desk.release_one();
    desk.first_comes_last();
    desk.release_one();
    assert_eq!((desk.found(), desk.state()), (None, &SearchState::NotFound));
    assert!(!desk.views[0].is_searching());
    assert_eq!(desk.cancelled.len(), 1);
    desk.release_one();
    desk.stop();
    assert_eq!((desk.found(), desk.state()), (None, &SearchState::NotFound));
}

#[test]
fn a_count_is_not_told_before_one_was_found() {
    let failed = SearchState::Failed("No such file".to_owned());
    for is_stopped in [false, true] {
        let mut desk = next_while_counting_nothing();
        desk.broken = Some("No such file");
        desk.release_one();
        desk.broken = None;
        desk.progress();
        assert_eq!((desk.found(), desk.state()), (None, &failed));
        if is_stopped {
            desk.stop();
        } else {
            desk.release_one();
        }
        assert_eq!((desk.found(), desk.state()), (None, &failed));
        assert!(!desk.views[0].is_searching());
    }
}

#[test]
fn a_query_longer_than_the_core_takes_is_cut() {
    let mut desk = searched("one");
    let long = "é".repeat(5_000);
    desk.look_for(&long, false);
    let kept = desk.views[0].query().text.chars().count() as u64;
    assert_eq!(kept, TEXT_QUERY_MAX_LENGTH);
    desk.find(false);
    // The same one again forgets nothing.
    desk.look_for(&long, false);
    assert_eq!(desk.state(), &SearchState::NotFound);
}

#[test]
fn a_search_that_fails_says_why() {
    let mut desk = searched("one");
    desk.broken = Some("No such file");
    let failed = SearchState::Failed("No such file".to_owned());
    desk.find(false);
    assert_eq!(
        (desk.state(), desk.views[0].is_searching()),
        (&failed, false)
    );
    desk.find_nth(2);
    assert_eq!(
        (desk.state(), desk.views[0].is_searching()),
        (&failed, false)
    );
    desk.broken = None;
    desk.find_nth(2);
    assert_eq!(desk.known(), (Some(8), Some(2), 4));
}

#[test]
fn two_views_search_one_text_each_for_itself() {
    let mut desk = Desk::of(TestFile::of(TEXT), &[0, 12]);
    desk.look_for("one", false);
    let query = Query {
        text: "two".to_owned(),
        match_case: false,
    };
    desk.views[1].look_for(query, &mut desk.reader);
    desk.held = Some(Vec::new());
    desk.views[1].find(false, &mut desk.reader);
    desk.find_nth(4);
    // The first that is held is the search of the second view.
    desk.progress();
    assert_eq!(desk.state(), &SearchState::Unknown);
    assert_eq!(desk.views[1].search_state(), &SearchState::Searching(HALF));
    while desk.held.as_ref().is_some_and(|held| !held.is_empty()) {
        desk.release_one();
    }
    assert_eq!(desk.known(), (Some(28), Some(4), 4));
    let other = desk.views[1].found().map(|found| found.byte);
    assert_eq!((other, desk.views[1].seen().0), (Some(12), 12));
}
