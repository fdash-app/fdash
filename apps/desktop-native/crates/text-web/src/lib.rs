//! The text viewer's logic for a page of the web app. The page says what the user did and what the core answered; [`settle`]
//! says as JSON what to ask and what to draw. One instance of the module holds one text, so that all of its memory goes
//! with it.
//!
//! Texts and bytes go in through [`input`]: the page asks for room, writes there and calls the function that takes it.

mod judge;
mod view;

use std::cell::RefCell;

use fdash_text_model::{
    BarAct, Counts, CountsPart, FoundLine, RangeAnswer, ScanAnswer, ScanFailure, ScanProgress,
    Spot, TextAct, TextAxis, TextMatch, TextOptions, TextViewer,
};

thread_local! {
    static TEXT: RefCell<Option<TextViewer>> = const { RefCell::new(None) };
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
}

fn with<T: Default>(act: impl FnOnce(&mut TextViewer) -> T) -> T {
    TEXT.with_borrow_mut(|text| text.as_mut().map(act).unwrap_or_default())
}

fn taken() -> Vec<u8> {
    INPUT.take()
}

fn taken_text() -> String {
    String::from_utf8_lossy(&taken()).into_owned()
}

/// Keeps a text until the next one, and says where it is.
fn give(text: Option<String>) -> *const u8 {
    OUTPUT.with_borrow_mut(|output| {
        let Some(text) = text else {
            output.clear();
            return std::ptr::null();
        };
        *output = text;
        output.as_ptr()
    })
}

/// A whole number of the page, which are all below 2^53.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "numbers of the page are whole and not below zero; others become 0"
)]
const fn whole(number: f64) -> u64 {
    number as u64
}

const fn axis(is_across: bool) -> TextAxis {
    if is_across {
        TextAxis::Across
    } else {
        TextAxis::Down
    }
}

fn numbers(bytes: &[u8]) -> Vec<u64> {
    let (each, _) = bytes.as_chunks::<8>();
    each.iter()
        .map(|number| whole(f64::from_le_bytes(*number)))
        .collect()
}

/// Room for so many bytes, which the next call takes.
#[unsafe(no_mangle)]
pub extern "C" fn input(length: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        input.clear();
        input.resize(length, 0);
        input.as_mut_ptr()
    })
}

/// How long the text is that was given last.
#[unsafe(no_mangle)]
pub extern "C" fn output_length() -> usize {
    OUTPUT.with_borrow(String::len)
}

#[unsafe(no_mangle)]
pub extern "C" fn open(place: f64, word_wrap: bool, line_numbers: bool, now: f64) {
    let options = TextOptions {
        word_wrap,
        line_numbers,
    };
    let mut text = TextViewer::new(whole(place), options, whole(now));
    text.measure_by(Box::new(judge::Page));
    TEXT.set(Some(text));
}

#[unsafe(no_mangle)]
pub extern "C" fn set_options(word_wrap: bool, line_numbers: bool) {
    with(|text| {
        text.set_options(TextOptions {
            word_wrap,
            line_numbers,
        });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fonts_changed() {
    with(|text| text.measure_by(Box::new(judge::Page)));
}

#[unsafe(no_mangle)]
pub extern "C" fn sized(rows: f64, columns: usize) {
    with(|text| text.act(TextAct::Sized { rows, columns }));
}

#[unsafe(no_mangle)]
pub extern "C" fn scrolled_to(rows: f64, columns: f64) {
    with(|text| text.act(TextAct::ScrolledTo { rows, columns }));
}

#[unsafe(no_mangle)]
pub extern "C" fn wide(columns: usize) {
    with(|text| text.act(TextAct::Wide(columns)));
}

#[unsafe(no_mangle)]
pub extern "C" fn touched(is_touched: bool) {
    with(|text| text.act(TextAct::Touched(is_touched)));
}

/// The user selected from one place to another.
#[unsafe(no_mangle)]
pub extern "C" fn selected(
    block: f64,
    line: usize,
    unit: usize,
    to_block: f64,
    to_line: usize,
    to_unit: usize,
) {
    let spot = |block, line, unit| Spot {
        block: whole(block),
        line,
        unit,
    };
    with(|text| {
        let from = text.byte_of(spot(block, line, unit));
        let to = text.byte_of(spot(to_block, to_line, to_unit));
        text.act(TextAct::Selected(from.zip(to)));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn unselected() {
    with(|text| text.act(TextAct::Selected(None)));
}

#[unsafe(no_mangle)]
pub extern "C" fn bar_dragged(is_across: bool, position: f64) {
    with(|text| text.act(TextAct::Bar(axis(is_across), BarAct::Drag(position))));
}

#[unsafe(no_mangle)]
pub extern "C" fn bar_dropped(is_across: bool) {
    with(|text| text.act(TextAct::Bar(axis(is_across), BarAct::Drop)));
}

#[unsafe(no_mangle)]
pub extern "C" fn bar_paged(is_across: bool, forward: bool) {
    with(|text| text.act(TextAct::Bar(axis(is_across), BarAct::Page { forward })));
}

/// A button, by its name in the input.
#[unsafe(no_mangle)]
pub extern "C" fn tool() {
    let name = taken_text();
    if let Some(tool) = view::tool_of(&name) {
        with(|text| text.act(TextAct::Tool(tool)));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn focused(is_field: bool) {
    with(|text| {
        text.act(if is_field {
            TextAct::FieldPressed
        } else {
            TextAct::TextFocused
        });
    });
}

/// A key, as the chord in the input; whether it was for the text.
#[unsafe(no_mangle)]
pub extern "C" fn key() -> bool {
    let chord = taken_text();
    // The browser copies what is selected by itself, and asks `copied`; Tab goes through the controls.
    let is_browsers = ["Ctrl+C", "Ctrl+Insert", "Tab", "Shift+Tab"].contains(&chord.as_str());
    !is_browsers && with(|text| text.key(&chord))
}

#[unsafe(no_mangle)]
pub extern "C" fn edited() {
    let typed = taken_text();
    with(|text| text.edited(typed));
}

/// Something is said beside the status.
#[unsafe(no_mangle)]
pub extern "C" fn tell() {
    let news = taken_text();
    with(|text| text.tell(&news));
}

/// Bytes of the file; the input begins with the version, of so many bytes.
#[unsafe(no_mangle)]
pub extern "C" fn ranged(id: f64, size: f64, version_length: usize) {
    let mut version = taken();
    let bytes = version.split_off(version_length.min(version.len()));
    let version = String::from_utf8(version).ok();
    let answer = RangeAnswer {
        bytes,
        size: whole(size),
        version: version.filter(|version| !version.is_empty()),
    };
    with(|text| text.ranged(whole(id), Ok(answer)));
}

#[unsafe(no_mangle)]
pub extern "C" fn range_failed(id: f64) {
    let message = taken_text();
    with(|text| text.ranged(whole(id), Err(message)));
}

#[unsafe(no_mangle)]
pub extern "C" fn token_given(seconds: f64) {
    let token = taken_text();
    with(|text| text.token(Ok((token, whole(seconds)))));
}

#[unsafe(no_mangle)]
pub extern "C" fn token_failed() {
    let message = taken_text();
    with(|text| text.token(Err(message)));
}

/// How far a scan is; below zero while it waits.
#[unsafe(no_mangle)]
pub extern "C" fn progressed(scan: f64, read: f64, of: f64) {
    let progress = if of < 0.0 {
        ScanProgress::Waiting
    } else {
        ScanProgress::Read {
            read: whole(read),
            of: whole(of),
        }
    };
    with(|text| text.progressed(whole(scan), progress));
}

/// A line was found; `lines` is below zero when the file was not counted.
#[unsafe(no_mangle)]
pub extern "C" fn found_line(scan: f64, line: f64, byte: f64, lines: f64) {
    let found = FoundLine {
        line: whole(line),
        byte: whole(byte),
        lines: (lines >= 0.0).then(|| whole(lines)),
    };
    with(|text| text.scanned(whole(scan), Ok(ScanAnswer::Line(found))));
}

/// Matches were found: pairs of numbers in the input.
#[unsafe(no_mangle)]
pub extern "C" fn found_matches(scan: f64) {
    let numbers = numbers(&taken());
    let (pairs, _) = numbers.as_chunks::<2>();
    let matches = pairs
        .iter()
        .map(|[byte, bytes]| TextMatch {
            byte: *byte,
            bytes: *bytes,
        })
        .collect();
    with(|text| text.scanned(whole(scan), Ok(ScanAnswer::Matches(matches))));
}

/// All matches were counted: three numbers for each part in the input.
#[unsafe(no_mangle)]
pub extern "C" fn found_counts(scan: f64, all: f64) {
    let numbers = numbers(&taken());
    let (threes, _) = numbers.as_chunks::<3>();
    let parts = threes
        .iter()
        .map(|[byte, bytes, matches]| CountsPart {
            byte: *byte,
            bytes: *bytes,
            matches: *matches,
        })
        .collect();
    let counts = Counts {
        matches: whole(all),
        parts,
    };
    with(|text| text.scanned(whole(scan), Ok(ScanAnswer::Counts(counts))));
}

/// A scan failed: 0 for a token that does not hold any more, 1 for a file that was changed meanwhile, 2 for good.
#[unsafe(no_mangle)]
pub extern "C" fn scan_failed(scan: f64, why: u32) {
    let message = taken_text();
    let why = match why {
        0 => ScanFailure::Token,
        1 => ScanFailure::Changed,
        _ => ScanFailure::Lasting,
    };
    with(|text| text.scanned(whole(scan), Err((why, message))));
}

/// Does all that can be done now, and gives as JSON what to ask and what to draw.
#[unsafe(no_mangle)]
pub extern "C" fn settle(now: f64) -> *const u8 {
    give(with(|text| Some(view::settled(text, whole(now)))))
}

/// The lines of a loaded block.
#[unsafe(no_mangle)]
pub extern "C" fn block(id: f64) -> *const u8 {
    give(with(|text| text.text_of_block(whole(id))))
}

/// The selected text.
#[unsafe(no_mangle)]
pub extern "C" fn copied() -> *const u8 {
    give(with(TextViewer::copied))
}

