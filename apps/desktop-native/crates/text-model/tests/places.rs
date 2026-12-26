//! The text for a drawing that holds it as lines of its own, with widths that something else knows.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::allow_attributes,
    reason = "a test may fail loudly"
)]

use fdash_text_model::{
    Measure, RangeAnswer, Spot, TextAct, TextAsk, TextOptions, TextViewer,
};

/// Counts `é` as two columns, and says of lines with a `*` that a row begins at every third character.
#[derive(Debug)]
struct Odd;

impl Measure for Odd {
    fn columns(&self, character: char) -> Option<usize> {
        match character {
            'é' => Some(2),
            '…' => None,
            _ => Some(1),
        }
    }

    fn breaks(&self, lines: &str, _columns: usize) -> Vec<Vec<usize>> {
        let each = |line: &str| (3..line.chars().count()).step_by(3).collect();
        lines.split('\n').map(each).collect()
    }
}

/// A text that is loaded whole, eight columns wide.
fn opened(file: &str) -> TextViewer {
    let options = TextOptions {
        word_wrap: true,
        line_numbers: false,
    };
    let mut text = TextViewer::new(0, options, 0);
    text.measure_by(Box::new(Odd));
    text.act(TextAct::Sized {
        rows: 20.0,
        columns: 8,
    });
    for _ in 0..10 {
        for ask in text.settle(0) {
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
    text
}

fn drawn(text: &TextViewer) -> String {
    let blocks = text.loaded_blocks();
    blocks
        .filter_map(|block| text.text_of_block(block.id))
        .collect()
}

#[test]
fn rows_are_broken_where_the_measure_says() {
    let text = opened("éééééé\nab…defgh\nplain");
    // Two columns each: four in a row of eight. The line only the judge knows has rows of three.
    assert_eq!(
        drawn(&text),
        "éééé\u{1}éé\n\u{2}ab…\u{1}def\u{1}gh\n\u{2}plain\u{2}"
    );
    let rows: usize = text.loaded_blocks().map(|block| block.rows).sum();
    assert_eq!(rows, 6);
}

#[test]
fn a_place_in_the_drawing_is_a_byte_and_back() {
    let file = "aé𝄞b\r\nnext";
    let text = opened(file);
    let block = text.loaded_blocks().next().unwrap().id;
    // The units are those of UTF-16: the clef has two.
    for (line, unit, byte) in [(0, 0, 0), (0, 1, 1), (0, 2, 3), (0, 4, 7), (0, 5, 8), (1, 0, 10)] {
        let spot = Spot { block, line, unit };
        assert_eq!(text.byte_of(spot), Some(byte), "{spot:?}");
        assert_eq!(text.spot_of(byte), Some(spot), "{byte}");
    }
    // Behind the line feed is the next line.
    let behind = Spot {
        block,
        line: 0,
        unit: 6,
    };
    assert_eq!(text.byte_of(behind), Some(10));
}

#[test]
fn what_is_selected_in_the_drawing_is_copied_with_line_feeds() {
    let mut text = opened("éééééé\r\nplain\r\n");
    text.act(TextAct::Selected(Some((2, 17))));
    assert_eq!(text.copied().as_deref(), Some("ééééé\npla"));
    text.act(TextAct::Selected(None));
    assert_eq!(text.copied(), None);
}

#[test]
fn a_block_has_another_id_once_its_rows_are_others() {
    let mut text = opened("one two three four");
    let before: Vec<_> = text.loaded_blocks().collect();
    text.act(TextAct::Sized {
        rows: 20.0,
        columns: 30,
    });
    text.settle(1);
    let after: Vec<_> = text.loaded_blocks().collect();
    assert_ne!(before[0].id, after[0].id);
    assert!(after[0].rows < before[0].rows);
}
