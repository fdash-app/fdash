//! The text for a drawing that lays its lines out itself: places in its lines, and blocks that come and go with what it says
//! is seen.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::allow_attributes,
    reason = "a test may fail loudly"
)]

use fdash_text_model::{
    KeyDone, RangeAnswer, Scroll, Spot, TextAct, TextAsk, TextOptions, TextTool, TextViewer,
    lines_of,
};

const WRAPPED: TextOptions = TextOptions {
    word_wrap: true,
    line_numbers: false,
};

/// Answers all that is asked until there is nothing more to do.
fn settle(text: &mut TextViewer, file: &str) {
    settle_at(text, file, 0);
}

fn settle_at(text: &mut TextViewer, file: &str, now: u64) {
    for _ in 0..200 {
        for ask in text.settle(now) {
            let TextAsk::Range(range) = ask else { continue };
            let bytes = file.as_bytes();
            let part = |at: u64| usize::try_from(at).unwrap().min(bytes.len());
            let answer = RangeAnswer {
                bytes: bytes[part(range.from)..part(range.to)].to_vec(),
                size: bytes.len() as u64,
                version: None,
            };
            text.ranged(range.id, Ok(answer));
        }
    }
}

fn opened(file: &str) -> TextViewer {
    let mut text = TextViewer::new(0, WRAPPED, 0);
    settle(&mut text, file);
    text
}

#[test]
fn a_place_in_the_drawing_is_a_byte_and_back() {
    let text = opened("aé𝄞b\r\nnext");
    let block = text.blocks().next().unwrap().id;
    // The units are those of UTF-16: the clef has two.
    for (line, unit, byte) in [
        (0, 0, 0),
        (0, 1, 1),
        (0, 2, 3),
        (0, 4, 7),
        (0, 5, 8),
        (1, 0, 10),
    ] {
        let spot = Spot { line, unit };
        assert_eq!(text.byte_of(block, spot), Some(byte), "{spot:?}");
        assert_eq!(text.spot_of(byte), Some((block, spot)), "{byte}");
    }
    // Behind the line feed is the next line.
    let behind = Spot { line: 0, unit: 6 };
    assert_eq!(text.byte_of(block, behind), Some(10));
}

#[test]
fn what_is_selected_in_the_drawing_is_copied_with_line_feeds() {
    let mut text = opened("éééééé\r\nplain\r\n");
    text.act(TextAct::Selected(Some((2, 17))));
    assert_eq!(text.copied().as_deref(), Some("ééééé\npla"));
    text.act(TextAct::Selected(None));
    assert_eq!(text.copied(), None);
}

/// Lines of 100 bytes, more of them than are kept loaded.
fn long() -> String {
    (0..60_000).map(|line| format!("{line:099}\n")).collect()
}

fn loaded(text: &TextViewer) -> (u64, u64) {
    let from = text.blocks().next().unwrap().block.from;
    (from, text.blocks().last().unwrap().block.to)
}

#[test]
fn text_is_loaded_around_what_is_seen_and_let_go_far_from_it() {
    let file = long();
    let mut text = opened(&file);
    assert_eq!(text.take_show().unwrap().target.byte, 0);
    for view in 0..1000 {
        let (top, bottom) = (view * 5000, view * 5000 + 4000);
        text.act(TextAct::Seen(top, bottom));
        settle(&mut text, &file);
        let (from, to) = loaded(&text);
        assert!(from <= top.saturating_sub(60_000), "{from} {top}");
        assert!(to >= bottom + 60_000, "{to} {bottom}");
        assert!(to - from < 1_000_000, "{from} {to}");
        // Nothing is to be brought into view: the drawing keeps the text where it is.
        assert_eq!(text.take_show(), None);
    }
}

#[test]
fn a_small_file_stays_loaded_whole() {
    let file = &long()[..500_000];
    let mut text = opened(file);
    assert!(text.is_whole());
    for top in [0, 400_000, 0] {
        text.act(TextAct::Seen(top, top + 4000));
        settle(&mut text, file);
        assert_eq!(loaded(&text), (0, 500_000));
    }
}

#[test]
fn selected_text_stays_loaded() {
    let file = long();
    let mut text = opened(&file);
    text.act(TextAct::Selected(Some((100, 200))));
    for view in 0..200 {
        text.act(TextAct::Seen(view * 5000, view * 5000 + 4000));
        settle(&mut text, &file);
    }
    assert_eq!(loaded(&text).0, 0);
}

#[test]
fn the_drawing_scrolls_by_keys() {
    let mut text = opened("one\ntwo\n");
    assert_eq!(
        text.key("PageDown", false),
        KeyDone::Scroll(Scroll::Pages(1))
    );
    assert_eq!(text.key("Home", false), KeyDone::Done);
    assert_eq!(text.key("F5", false), KeyDone::NotMine);
}

#[test]
fn the_lines_of_a_block_are_marked() {
    let block = fdash_text_model::Block {
        from: 0,
        to: 6,
        lines: vec![
            fdash_text_model::Piece {
                from: 0,
                to: 2,
                starts_line: false,
            },
            fdash_text_model::Piece {
                from: 2,
                to: 6,
                starts_line: true,
            },
        ],
        is_open: true,
        bytes: b"a\nb\0cd".to_vec(),
    };
    let drawn = lines_of(&block, fdash_text_model::TextEncoding::default());
    assert_eq!(drawn, "\u{3}a\n\u{2}b\u{2400}cd\u{2}");
}

#[test]
fn all_that_a_followed_file_grew_by_is_shown() {
    let mut file = long();
    let mut text = opened(&file);
    text.act(TextAct::Tool(TextTool::Follow));
    settle(&mut text, &file);
    let end = file.len() as u64;
    text.act(TextAct::Seen(end - 4000, end));
    file.push_str(&long()[..250_000]);
    for second in 1..5 {
        settle_at(&mut text, &file, second * 1000);
    }
    assert_eq!(loaded(&text).1, file.len() as u64);
}
