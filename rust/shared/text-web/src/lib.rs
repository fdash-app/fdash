//! The text viewer's logic for a page of the web app. The page says as JSON what happened, and gets as JSON what to do and
//! what to draw; the messages are those of `packages/contracts/src/text-logic.ts`. One instance of the module holds one text,
//! so that all of its memory goes with it.
//!
//! Texts and bytes go in through [`input`]: the page asks for room, writes there and calls the function that takes it.
//! The functions have their plain names only in the module: elsewhere such a name may be that of a system function.

mod page;
mod view;

use std::cell::RefCell;

use fdash_contracts::{Json, TextKeyDoneDto, TextToldDto, Wire as _};
use page::Page;

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
}

fn with<T: Default>(act: impl FnOnce(&mut Page) -> T) -> T {
    PAGE.with_borrow_mut(|page| page.as_mut().map_or_default(act))
}

/// Keeps a text until the next one, and says where it is.
fn give(text: Option<String>) -> *const u8 {
    OUTPUT.with_borrow_mut(|output| {
        *output = text.unwrap_or_default();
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

/// Room for so many bytes, which the next call takes.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn input(length: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        *input = vec![0; length];
        input.as_mut_ptr()
    })
}

/// How long the text is that was given last.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn output_length() -> usize {
    OUTPUT.with_borrow(String::len)
}

/// Takes the message in the input, and gives what became of it, which only a key has more than one answer to. Nothing is
/// given for a message that is none of the contract, so that the page fails.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn tell(now: f64) -> *const u8 {
    let text = String::from_utf8(INPUT.take()).unwrap_or_default();
    let told = Json::parse(&text).ok().map(TextToldDto::read);
    let done = match told {
        Some(Ok(TextToldDto::Open(open))) => {
            PAGE.set(Some(Page::new(&open, whole(now))));
            Some(TextKeyDoneDto::Done)
        }
        Some(Ok(told)) => with(|page| Some(page.tell(told, whole(now)))),
        _ => None,
    };
    give(done.map(|done| done.as_str().to_owned()))
}

/// Takes the next bytes of the answer to a question.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn take(id: f64) {
    let bytes = INPUT.take();
    with(|page| page.take(whole(id), &bytes));
}

/// Does all that can be done now, and gives what to ask and what to draw.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn settle(now: f64) -> *const u8 {
    give(with(|page| Some(page.settle(whole(now)).to_json_text())))
}

/// The lines of a block, with marks between them (`fdash_text_model`'s `view/places.rs`).
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn block(id: f64) -> *const u8 {
    give(with(|page| page.text.lines_of(whole(id))))
}

/// The selected text; nothing when it is not to be copied.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn copied() -> *const u8 {
    give(with(|page| page.text.copied()))
}
