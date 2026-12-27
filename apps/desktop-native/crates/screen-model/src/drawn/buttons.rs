//! A button wherever it stands, an element or an action of a row, and the buttons of the menu of a row.

use fdash_contracts::{ScreenButtonStyle, ScreenElement, ScreenRow, WireText};

use crate::described::{Id, ScreenDescription};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pressable {
    /// Its accessible name, which says more than the label where that is short.
    pub title: WireText,
    pub label: WireText,
    /// What is asked before it is pressed.
    pub confirm: Option<WireText>,
    pub is_danger: bool,
    pub is_ready: bool,
}

/// `action`: the key of a row and the id of its action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuButton {
    pub button: Pressable,
    pub id: Id,
    pub action: Option<(WireText, WireText)>,
}

macro_rules! pressable {
    ($button:ident) => {
        Pressable {
            title: $button.name.as_ref().unwrap_or(&$button.label).clone(),
            label: $button.label.clone(),
            confirm: $button.confirm.clone(),
            is_danger: $button.style == Some(ScreenButtonStyle::Danger),
            is_ready: !$button.disabled && !$button.busy,
        }
    };
}

/// A button of the screen, or with `action` that of a row of the table `id`.
pub fn pressable(
    screen: &ScreenDescription,
    id: &Id,
    action: Option<&(WireText, WireText)>,
) -> Option<Pressable> {
    if let Some((key, action)) = action {
        let mut rows = screen.rows.get(id)?.values();
        let row = rows.find(|row| row.key == *key)?;
        let mut actions = row.actions.iter().flatten();
        let action = actions.find(|one| one.id == *action)?;
        return Some(pressable!(action));
    }
    match screen.elements.get(id)? {
        ScreenElement::Button(button) => Some(pressable!(button)),
        _ => None,
    }
}

/// The menu of a row: its own buttons, then those for the selected rows.
pub fn row_menu(screen: &ScreenDescription, table: &Id, row: &ScreenRow) -> Vec<MenuButton> {
    let own = row.actions.iter().flatten().map(|action| MenuButton {
        button: pressable!(action),
        id: table.clone(),
        action: Some((row.key.clone(), action.id.clone())),
    });
    let element = screen.elements.table(table);
    let for_selected = element.and_then(|table| table.menu.as_ref());
    let for_selected = for_selected.into_iter().flatten().filter_map(|id| {
        Some(MenuButton {
            button: pressable(screen, id, None)?,
            id: id.clone(),
            action: None,
        })
    });
    own.chain(for_selected).collect()
}
