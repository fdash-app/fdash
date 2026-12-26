//! The text for a drawing that lays its lines out itself: heights that are no whole rows, and places in its lines.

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
    Extent, Fit, Laid, Layout, RangeAnswer, Spot, TextAct, TextAsk, TextOptions, TextViewer,
    lines_of,
};

/// Each line is one and a half rows high, or three without a wrap; blocks that are let go are not asked about.
#[derive(Debug, Default)]
struct Odd {
    each: f64,
    laid: Vec<u64>,
}

impl Odd {
    fn line_of(laid: Laid, byte: u64) -> f64 {
        laid.block.lines.partition_point(|line| line.to <= byte) as f64
    }
}

impl Layout for Odd {
    const AT_ONCE: usize = 1;

    fn fit(&mut self, fit: Fit) {
        self.each = if fit.wraps { 1.5 } else { 3.0 };
    }

    fn lay(&mut self, laid: Laid) -> Extent {
        assert!(!self.laid.contains(&laid.id));
        self.laid.push(laid.id);
        self.extent(laid)
    }

    fn extent(&mut self, laid: Laid) -> Extent {
        assert!(self.laid.contains(&laid.id));
        Extent {
            height: laid.block.lines.len() as f64 * self.each,
            width: 0.0,
        }
    }

    fn forget(&mut self, id: u64) {
        let at = self.laid.iter().position(|laid| *laid == id);
        self.laid.remove(at.unwrap());
    }

    fn row_at(&self, laid: Laid, under: f64) -> u64 {
        let line = laid.block.lines.get((under / self.each) as usize);
        line.map_or(laid.block.to, |line| line.from)
    }

    fn top_of(&self, laid: Laid, byte: u64) -> f64 {
        Self::line_of(laid, byte) * self.each
    }

    fn left_of(&self, _laid: Laid, _byte: u64) -> f64 {
        0.0
    }
}

const WRAPPED: TextOptions = TextOptions {
    word_wrap: true,
    line_numbers: false,
};

fn settle(text: &mut TextViewer<Odd>, file: &str) {
    for _ in 0..100 {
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
}

fn opened(file: &str) -> TextViewer<Odd> {
    let mut text = TextViewer::new(0, WRAPPED, 0);
    text.act(TextAct::Sized {
        rows: 20.0,
        columns: 80,
    });
    settle(&mut text, file);
    text
}

#[test]
fn a_place_in_the_drawing_is_a_byte_and_back() {
    let text = opened("aé𝄞b\r\nnext");
    let block = text.loaded_blocks().next().unwrap().id;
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
    (0..60_000)
        .map(|line| format!("{line:099}\n"))
        .collect()
}

#[test]
fn the_same_text_stays_at_the_top_when_blocks_come_and_go() {
    let file = long();
    let mut text = opened(&file);
    let mut seen = 0;
    for _ in 0..200 {
        let (scrolled, _) = text.scrolled();
        text.act(TextAct::ScrolledTo {
            rows: scrolled + 90.0,
            columns: 0.0,
        });
        settle(&mut text, &file);
        // 90 rows are 60 lines.
        seen += 60 * 100;
        let (_, spot) = text.spot_of(seen).unwrap();
        assert_eq!(spot.unit, 0);
        text.settle(1_000);
        text.settle(2_000);
        assert_eq!(text.place(), seen);
    }
}

#[test]
fn the_same_text_stays_at_the_top_when_its_rows_are_others() {
    let file = long();
    let mut text = opened(&file);
    text.act(TextAct::ScrolledTo {
        rows: 150.0,
        columns: 0.0,
    });
    settle(&mut text, &file);
    text.set_options(TextOptions {
        word_wrap: false,
        ..WRAPPED
    });
    settle(&mut text, &file);
    assert_eq!(text.scrolled().0, 300.0);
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
