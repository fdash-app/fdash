//! Questions about one element, whatever its type.

use fdash_contracts::ScreenMessageChangeValue as DraftValue;
use fdash_contracts::{ScreenElement, ScreenElementTableEmpty, ScreenRow};
use fdash_contracts::{ScreenElementId, ScreenRowCellsItem};
use fdash_json::WireText;

pub type Id = ScreenElementId;

/// The same for every type of element.
macro_rules! of_each {
    ($element:expr, $one:ident => $answer:expr) => {
        match $element {
            ScreenElement::Screen($one) => $answer,
            ScreenElement::Section($one) => $answer,
            ScreenElement::Split($one) => $answer,
            ScreenElement::Footer($one) => $answer,
            ScreenElement::Toolbar($one) => $answer,
            ScreenElement::Dialog($one) => $answer,
            ScreenElement::Text($one) => $answer,
            ScreenElement::Banner($one) => $answer,
            ScreenElement::Progress($one) => $answer,
            ScreenElement::Button($one) => $answer,
            ScreenElement::Link($one) => $answer,
            ScreenElement::TextField($one) => $answer,
            ScreenElement::Checkbox($one) => $answer,
            ScreenElement::Select($one) => $answer,
            ScreenElement::Filter($one) => $answer,
            ScreenElement::Table($one) => $answer,
            ScreenElement::Cards($one) => $answer,
            ScreenElement::Facts($one) => $answer,
            ScreenElement::Image($one) => $answer,
            ScreenElement::Snippets($one) => $answer,
        }
    };
}

pub const fn id_of(element: &ScreenElement) -> &Id {
    of_each!(element, one => &one.id)
}

/// The type of an element as the contract names it.
pub const fn kind_of(element: &ScreenElement) -> &'static str {
    match element {
        ScreenElement::Screen(_) => "screen",
        ScreenElement::Section(_) => "section",
        ScreenElement::Split(_) => "split",
        ScreenElement::Footer(_) => "footer",
        ScreenElement::Toolbar(_) => "toolbar",
        ScreenElement::Dialog(_) => "dialog",
        ScreenElement::Text(_) => "text",
        ScreenElement::Banner(_) => "banner",
        ScreenElement::Progress(_) => "progress",
        ScreenElement::Button(_) => "button",
        ScreenElement::Link(_) => "link",
        ScreenElement::TextField(_) => "textField",
        ScreenElement::Checkbox(_) => "checkbox",
        ScreenElement::Select(_) => "select",
        ScreenElement::Filter(_) => "filter",
        ScreenElement::Table(_) => "table",
        ScreenElement::Cards(_) => "cards",
        ScreenElement::Facts(_) => "facts",
        ScreenElement::Image(_) => "image",
        ScreenElement::Snippets(_) => "snippets",
    }
}

/// What an element is called; empty for one without a label.
pub fn label_of(element: Option<&ScreenElement>) -> WireText {
    let label = element.and_then(|element| match element {
        ScreenElement::Progress(one) => Some(&one.label),
        ScreenElement::Button(one) => Some(&one.label),
        ScreenElement::Link(one) => Some(&one.label),
        ScreenElement::TextField(one) => Some(&one.label),
        ScreenElement::Checkbox(one) => Some(&one.label),
        ScreenElement::Select(one) => Some(&one.label),
        ScreenElement::Filter(one) => Some(&one.label),
        ScreenElement::Table(one) => Some(&one.label),
        ScreenElement::Cards(one) => Some(&one.label),
        ScreenElement::Snippets(one) => Some(&one.label),
        _ => None,
    });
    label.cloned().unwrap_or_default()
}

/// The ids inside an element, in the order they are read.
pub fn children_of(element: &ScreenElement) -> impl Iterator<Item = &Id> + use<'_> {
    let parts: [&[Id]; 3] = match element {
        ScreenElement::Section(one) => [listed(one.actions.as_ref()), &one.children, &[]],
        ScreenElement::Split(one) => {
            let details = one.details.as_ref();
            [
                &one.main,
                listed(details.and_then(|details| details.actions.as_ref())),
                listed(details.map(|details| &details.children)),
            ]
        }
        ScreenElement::Table(one) => {
            let empty = match &one.empty {
                Some(ScreenElementTableEmpty::Title(empty)) => listed(empty.children.as_ref()),
                _ => &[],
            };
            [listed(one.menu.as_ref()), empty, &[]]
        }
        ScreenElement::Screen(one) => [&one.children, &[], &[]],
        ScreenElement::Footer(one) => [&one.children, &[], &[]],
        ScreenElement::Toolbar(one) => [&one.children, &[], &[]],
        ScreenElement::Dialog(one) => [&one.children, &[], &[]],
        ScreenElement::Banner(one) => [listed(one.children.as_ref()), &[], &[]],
        _ => [&[]; 3],
    };
    parts.into_iter().flatten()
}

fn listed(ids: Option<&Vec<Id>>) -> &[Id] {
    ids.map_or(&[], Vec::as_slice)
}

/// What stands in a field as the plugin said it.
pub fn value_of(element: &ScreenElement) -> Option<DraftValue> {
    Some(match element {
        ScreenElement::TextField(one) => DraftValue::Text(one.value.clone()),
        ScreenElement::Select(one) => DraftValue::Text(one.value.clone()),
        ScreenElement::Filter(one) => DraftValue::Text(one.value.clone()),
        ScreenElement::Checkbox(one) => DraftValue::Bool(one.value),
        _ => return None,
    })
}

pub const fn is_disabled(element: &ScreenElement) -> bool {
    match element {
        ScreenElement::Button(one) => one.disabled,
        ScreenElement::TextField(one) => one.disabled,
        ScreenElement::Checkbox(one) => one.disabled,
        ScreenElement::Select(one) => one.disabled,
        ScreenElement::Filter(one) => one.disabled,
        ScreenElement::Cards(one) => one.disabled,
        ScreenElement::Snippets(one) => one.disabled,
        _ => false,
    }
}

pub const fn is_refused(element: &ScreenElement) -> bool {
    match element {
        ScreenElement::TextField(one) => one.refused,
        ScreenElement::Checkbox(one) => one.refused,
        ScreenElement::Select(one) => one.refused,
        _ => false,
    }
}

/// Whether what stands at the place of a field is still that field, and not another one that took its place.
pub fn is_same_field(now: Option<&ScreenElement>, then: Option<&ScreenElement>) -> bool {
    let (Some(now), Some(then)) = (now, then) else {
        return false;
    };
    let is_keyed = match now {
        ScreenElement::TextField(one) => one.keyed,
        ScreenElement::Checkbox(one) => one.keyed,
        ScreenElement::Select(one) => one.keyed,
        ScreenElement::Filter(one) => one.keyed,
        _ => false,
    };
    kind_of(now) == kind_of(then) && (is_keyed || label_of(Some(now)) == label_of(Some(then)))
}

/// A number of rows as a place among them; places count from 0, and -1 stands for no row.
pub fn count(rows: u64) -> i64 {
    i64::try_from(rows).unwrap_or(i64::MAX)
}

pub fn cell_text(row: &ScreenRow, column: usize) -> WireText {
    match row.cells.get(column) {
        Some(ScreenRowCellsItem::Text(text)) => text.clone(),
        Some(ScreenRowCellsItem::ScreenCell(cell)) => cell.text.clone(),
        None => WireText::default(),
    }
}
