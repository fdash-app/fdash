//! The logic of the editable text for a page of the web app. The page says as JSON what happened, and gets as JSON what is to be
//! kept and how the text is now; the messages are those of `packages/contracts/src/text-edit-logic.ts`. One instance of the module holds
//! one text, so that all of its memory goes with it.
//!
//! The bytes of a file go in through [`file`] and the text through [`text`]: the page asks for room, writes there and tells the message
//! that takes it. The functions have their plain names only in the module: elsewhere such a name may be that of a system function.

mod base64;
mod page;

use std::cell::RefCell;

use fdash_contracts::{Json, TextEditToldDto, Wire as _};
use fdash_text_edit::EditedText;

thread_local! {
    static PAGE: RefCell<Option<EditedText>> = const { RefCell::new(None) };
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static FILE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
}

fn with<T: Default>(act: impl FnOnce(&EditedText) -> T) -> T {
    PAGE.with_borrow(|page| page.as_ref().map_or_default(act))
}

/// Room for a message of so many bytes, which [`tell`] takes.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn input(length: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        *input = vec![0; length];
        input.as_mut_ptr()
    })
}

/// Room for a file of so many bytes, which the next message takes that needs one.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn file(length: usize) -> *mut u8 {
    FILE.with_borrow_mut(|file| {
        *file = vec![0; length];
        file.as_mut_ptr()
    })
}

/// Room for a text of so many units of UTF-16, which the next input takes.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn text(units: usize) -> *mut u16 {
    TEXT.with_borrow_mut(|text| {
        text.clear();
        text.resize(units, 0);
        text.as_mut_ptr()
    })
}

/// Takes the message in the input, and gives how the text is now. Nothing is given for a message that is none of the contract or does
/// not fit the text, so that the page fails.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn tell() -> *const u8 {
    let message = String::from_utf8(INPUT.take()).unwrap_or_default();
    let told = Json::parse(&message).ok().map(TextEditToldDto::read);
    let edited = match told {
        Some(Ok(told)) => PAGE.with_borrow_mut(|page| page::tell(page, told)),
        _ => None,
    };
    let answer = edited.map(|edited| edited.to_json_text());
    OUTPUT.with_borrow_mut(|output| {
        *output = answer.unwrap_or_default();
        output.as_ptr()
    })
}

/// How long the answer is that was given last.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn output_length() -> usize {
    OUTPUT.with_borrow(String::len)
}

/// The text as it is to be shown.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn units() -> *const u16 {
    PAGE.with_borrow(|page| {
        let units = page.as_ref().map(EditedText::units);
        units.unwrap_or_default().as_ptr()
    })
}

/// How many units of UTF-16 it has.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn units_length() -> usize {
    with(|page| page.units().len())
}

/// The line of a place, counted from 1.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn line_of(unit: usize) -> usize {
    with(|page| page.place_of(unit).line)
}

/// The letter in its line of a place, counted from 1.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn column_of(unit: usize) -> usize {
    with(|page| page.place_of(unit).column)
}

/// The place where a line begins.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn start_of_line(line: usize) -> usize {
    with(|page| page.start_of_line(line))
}
