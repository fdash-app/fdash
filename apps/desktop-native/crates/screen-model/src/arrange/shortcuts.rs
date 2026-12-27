//! What keys mean anywhere in a screen.

use fdash_contracts::ScreenElement;
pub use fdash_contracts::ScreenElementButtonShortcut as Shortcut;

use super::blocks::{dialog_of, find_in, is_pressable, primary_now};
use crate::described::{Id, ScreenDescription};
use crate::table::Press;

/// `is_typing`: undo and redo belong to the field.
pub fn shortcut_of(press: &Press, is_typing: bool) -> Option<Shortcut> {
    if !press.ctrl {
        return None;
    }
    match press.key.to_lowercase().as_str() {
        "enter" => Some(Shortcut::Done),
        _ if is_typing => None,
        "z" if press.shift => Some(Shortcut::Redo),
        "z" => Some(Shortcut::Undo),
        "y" => Some(Shortcut::Redo),
        _ => None,
    }
}

/// The button these keys press now: in an open dialog only its own. Without one for `Done` it is the main button.
pub fn button_of_shortcut(screen: &ScreenDescription, shortcut: Shortcut) -> Option<Id> {
    let dialog = dialog_of(screen);
    let root = screen.elements.root().map(|root| &root.id);
    let own = find_in(screen, dialog.as_ref().or(root), &|element| match element {
        ScreenElement::Button(button) if button.shortcut == Some(shortcut) => Some(&button.id),
        _ => None,
    });
    let main = || primary_now(screen).filter(|_| shortcut == Shortcut::Done);
    let button = own.or_else(main)?;
    is_pressable(screen, button).then(|| button.clone())
}
