//! The author gives a list, and fdash makes bars of buttons and a grid of fields from it.

use std::collections::HashMap;

use fdash_contracts::{
    ScreenButtonStyle, ScreenElement, ScreenElementSection, ScreenElementSectionCollapsed,
    ScreenElementTextStyle, WireText,
};

use super::width::{shows_notes, stand_beside};
use crate::described::{Id, ScreenDescription, children_of, id_of};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// `fills`: it takes the height that is left.
    One { id: Id, fills: bool },
    /// Buttons and links that follow each other: a bar.
    Buttons(Vec<Id>),
    /// Fields that follow each other: a grid with as many columns as fit.
    Fields(Vec<Id>),
}

/// `is_top`: the list is the screen itself or a side of its split, where a split takes the height that is left, and so
/// does a table with nothing after it; another one is as high as its rows.
pub fn blocks_of(screen: &ScreenDescription, ids: &[Id], is_top: bool) -> Vec<Block> {
    let elements = ids.iter().filter_map(|id| screen.elements.get(id));
    // Something this fdash does not know, or that stands elsewhere.
    let here =
        elements.filter(|one| !matches!(one, ScreenElement::Footer(_) | ScreenElement::Dialog(_)));
    let here: Vec<&ScreenElement> = here.collect();
    let last = here.last().map(|one| id_of(one));
    let mut blocks: Vec<Block> = Vec::new();
    for element in &here {
        let id = id_of(element).clone();
        let fills = match element {
            // A text of several lines wants the whole width.
            ScreenElement::TextField(field) if field.multiline => false,
            ScreenElement::Button(_) | ScreenElement::Link(_) => {
                match blocks.last_mut() {
                    Some(Block::Buttons(ids)) => ids.push(id),
                    _ => blocks.push(Block::Buttons(vec![id])),
                }
                continue;
            }
            ScreenElement::TextField(_) | ScreenElement::Select(_) | ScreenElement::Checkbox(_) => {
                match blocks.last_mut() {
                    Some(Block::Fields(ids)) => ids.push(id),
                    _ => blocks.push(Block::Fields(vec![id])),
                }
                continue;
            }
            ScreenElement::Split(_) => is_top,
            ScreenElement::Table(_) => is_top && last == Some(&id),
            _ => false,
        };
        blocks.push(Block::One { id, fills });
    }
    blocks
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arranged {
    pub blocks: Vec<Block>,
    pub footer: Option<Id>,
    /// The dialog in front of everything: the last one described.
    pub dialog: Option<Id>,
    /// The one button of the whole screen that is drawn as the main one.
    pub primary: Option<Id>,
}

fn root_of(screen: &ScreenDescription) -> &[Id] {
    let root = screen.elements.root();
    root.map_or(&[], |root| root.children.as_slice())
}

/// The dialog in front, or the footer that counts.
fn last_of(screen: &ScreenDescription, is_it: fn(&ScreenElement) -> bool) -> Option<Id> {
    let mut ids = root_of(screen).iter().rev();
    let id = ids.find(|id| screen.elements.get(id).is_some_and(is_it));
    id.cloned()
}

pub(super) fn dialog_of(screen: &ScreenDescription) -> Option<Id> {
    last_of(screen, |one| matches!(one, ScreenElement::Dialog(_)))
}

pub fn arranged(screen: &ScreenDescription) -> Arranged {
    Arranged {
        blocks: blocks_of(screen, root_of(screen), true),
        footer: last_of(screen, |one| matches!(one, ScreenElement::Footer(_))),
        dialog: dialog_of(screen),
        primary: primary_now(screen).cloned(),
    }
}

/// One main button at a time: of the open dialog, else of the details, else of the footer, else of the rest.
pub(super) fn primary_now(screen: &ScreenDescription) -> Option<&Id> {
    let ids = root_of(screen);
    if let Some(dialog) = dialog_of(screen) {
        return primary_in(screen, screen.elements.get(&dialog).map(children_of)?);
    }
    let split = ids.iter().find_map(|id| screen.elements.split(id));
    let details = split.and_then(|split| split.details.as_ref());
    let details = details.map_or(&[][..], |details| details.children.as_slice());
    let is_footer = |id: &&Id| matches!(screen.elements.get(id), Some(ScreenElement::Footer(_)));
    primary_in(screen, details)
        .or_else(|| primary_in(screen, ids.iter().filter(is_footer)))
        .or_else(|| primary_in(screen, ids))
}

/// The first element in the order they are read for which `find` answers something.
pub(super) fn find_in<'a, T>(
    screen: &'a ScreenDescription,
    ids: impl IntoIterator<Item = &'a Id>,
    find: &impl Fn(&'a ScreenElement) -> Option<T>,
) -> Option<T> {
    ids.into_iter().find_map(|id| {
        let element = screen.elements.get(id)?;
        let inside: Vec<&Id> = children_of(element).collect();
        find(element).or_else(|| find_in(screen, inside, find))
    })
}

fn primary_in<'a>(
    screen: &'a ScreenDescription,
    ids: impl IntoIterator<Item = &'a Id>,
) -> Option<&'a Id> {
    find_in(screen, ids, &|element| match element {
        ScreenElement::Button(button) if button.style == Some(ScreenButtonStyle::Primary) => {
            Some(&button.id)
        }
        _ => None,
    })
}

/// The details lie over the rest of the screen: its footer is not shown either, as its buttons mean what is covered.
pub fn is_covered(screen: &ScreenDescription, width_in_rem: f64) -> bool {
    let splits = root_of(screen)
        .iter()
        .filter_map(|id| screen.elements.split(id));
    let mut details = splits.filter_map(|split| split.details.as_ref());
    !stand_beside(width_in_rem) && details.any(|details| details.open)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterParts {
    pub texts: Vec<Id>,
    pub buttons: Vec<Id>,
    pub is_narrow: bool,
}

/// The texts and the buttons of a footer; the quiet texts are left out in a narrow tab.
pub fn footer_parts(screen: &ScreenDescription, footer: &Id, width_in_rem: f64) -> FooterParts {
    let footer = screen.elements.get(footer);
    let parts = footer.into_iter().flat_map(children_of);
    let parts = parts.filter_map(|id| screen.elements.get(id));
    let is_narrow = !shows_notes(width_in_rem);
    let (buttons, texts): (Vec<_>, Vec<_>) =
        parts.partition(|part| matches!(part, ScreenElement::Button(_)));
    let is_note = |part: &ScreenElement| matches!(part, ScreenElement::Text(text) if text.style == Some(ScreenElementTextStyle::Quiet));
    let texts = texts
        .into_iter()
        .filter(|part| !(is_narrow && is_note(part)));
    FooterParts {
        texts: texts.map(id_of).cloned().collect(),
        buttons: buttons.into_iter().map(id_of).cloned().collect(),
        is_narrow,
    }
}

/// The cards that the keys 1 to 9 choose from: the first ones of the open dialog, else of the details, else of the
/// screen.
pub fn numbered_cards(screen: &ScreenDescription) -> Option<Id> {
    let ids = root_of(screen);
    if let Some(dialog) = dialog_of(screen) {
        return cards_in(screen, [&dialog]);
    }
    let splits = ids.iter().filter_map(|id| screen.elements.split(id));
    let details = splits.filter_map(|split| split.details.as_ref());
    let details: Vec<&Id> = details.flat_map(|details| &details.children).collect();
    cards_in(screen, details).or_else(|| cards_in(screen, ids))
}

/// The list and the key of the card that a digit opens, from 1 on.
pub fn card_of_digit(screen: &ScreenDescription, digit: usize) -> Option<(Id, WireText)> {
    let id = numbered_cards(screen)?;
    let ScreenElement::Cards(cards) = screen.elements.get(&id)? else {
        return None;
    };
    let card = cards.items.get(digit.checked_sub(1)?)?;
    Some((id, card.key.clone()))
}

/// `folded`: what the user did with the section.
pub fn is_folded(section: &ScreenElementSection, folded: Option<bool>, width_in_rem: f64) -> bool {
    match section.collapsed {
        None => false,
        Some(ScreenElementSectionCollapsed::Yes) => folded.unwrap_or(true),
        Some(_) => folded.unwrap_or(!stand_beside(width_in_rem)),
    }
}

fn cards_in<'a>(
    screen: &'a ScreenDescription,
    ids: impl IntoIterator<Item = &'a Id>,
) -> Option<Id> {
    for element in ids.into_iter().filter_map(|id| screen.elements.get(id)) {
        // Those that are switched off are not passed over for others beside them.
        if let ScreenElement::Cards(cards) = element {
            return (!cards.disabled).then(|| cards.id.clone());
        }
        let inside: Vec<&Id> = children_of(element).collect();
        if let Some(found) = cards_in(screen, inside) {
            return Some(found);
        }
    }
    None
}

/// The button that Enter in a field presses: the main one of the nearest part around it, and of nothing outside a dialog.
/// `None` when there is none, or when it cannot be pressed.
pub fn button_of_enter(screen: &ScreenDescription, field: &Id) -> Option<Id> {
    let pairs = screen.elements.iter();
    let pairs = pairs.flat_map(|parent| children_of(parent).map(move |id| (id, parent)));
    let parents: HashMap<&Id, &ScreenElement> = pairs.collect();
    let mut parent = parents.get(field);
    while let Some(element) = parent {
        if let Some(button) = primary_in(screen, children_of(element)) {
            return is_pressable(screen, button).then(|| button.clone());
        }
        if matches!(element, ScreenElement::Dialog(_)) {
            return None;
        }
        parent = parents.get(id_of(element));
    }
    None
}

pub fn is_pressable(screen: &ScreenDescription, id: &Id) -> bool {
    let button = screen.elements.button(id);
    button.is_some_and(|button| !button.disabled && !button.busy)
}
