//! What keys do in a described screen: first in the place with the focus, then in the whole screen.

use fdash_contracts::{ScreenElement, WireText};
use fdash_screen_model::arrange::{
    button_of_enter, button_of_shortcut, card_of_digit, shortcut_of,
};
use fdash_screen_model::{AfterEdit, DraftValue, Id, KeyTaken, Press, UserAction};

use super::screen_acts::{change, shown_value};
use super::{App, Effect};
use crate::chord::KeyPress;
use crate::screen_tab::{LiveScreen, Spot};

impl App {
    /// `false`: the key is for the app.
    pub(super) fn screen_key(&mut self, press: &KeyPress, chord: &str) -> bool {
        if press.alt {
            return false;
        }
        if self.active_screen().is_none() {
            return false;
        }
        let keys = press_of(press);
        let is_done = matches!(keys.key.as_str(), "Enter" | " ") && !keys.ctrl;
        if is_done && self.retry_screen() {
            return true;
        }
        self.shortcut_key(&keys)
            || self.edit_key(chord)
            || self.place_key(&keys)
            || self.card_key(&keys)
            || self.leave_key(chord)
    }

    fn shortcut_key(&mut self, keys: &Press) -> bool {
        let Some(screen) = self.active_screen() else {
            return false;
        };
        let button = shortcut_of(keys, screen.is_typing()).and_then(|shortcut| {
            let view = screen.client.view()?;
            button_of_shortcut(&view.screen, shortcut)
        });
        let button = button.inspect(|id| self.press_button(id));
        button.is_some()
    }

    /// The keys that end the edit of a cell; every other one is the field's.
    fn edit_key(&mut self, chord: &str) -> bool {
        let Some(screen) = self.active_screen() else {
            return false;
        };
        let table = screen.focused_table();
        let Some(table) = table.filter(|table| screen.editor(table).is_some()) else {
            return false;
        };
        let how = match chord {
            "Enter" | "NumpadEnter" => AfterEdit::Enter,
            "Tab" => AfterEdit::Tab,
            "Shift+Tab" => AfterEdit::BackTab,
            "Escape" => AfterEdit::Escape,
            // Still a chord of the app, such as the next tab.
            _ => return false,
        };
        screen.in_table(&table, |hands, around| hands.end_edit(around, how));
        true
    }

    fn place_key(&mut self, keys: &Press) -> bool {
        let Some(screen) = self.active_screen() else {
            return false;
        };
        let Some(spot) = screen.focus.clone() else {
            return false;
        };
        let is_done = matches!(keys.key.as_str(), "Enter" | " ") && !keys.ctrl;
        let Spot::Part(id) = &spot else {
            if is_done {
                self.do_at(&spot);
            }
            return is_done;
        };
        let step = match keys.key.as_str() {
            "ArrowDown" | "ArrowRight" => 1,
            "ArrowUp" | "ArrowLeft" => -1,
            _ => 0,
        };
        match screen.element(id) {
            Some(ScreenElement::Table(_)) => return self.table_key(id, keys),
            Some(ScreenElement::TextField(field)) => {
                if keys.key != "Enter" || field.multiline && !keys.ctrl {
                    return false;
                }
                let submits = field.submits;
                self.submit(id, submits);
            }
            Some(ScreenElement::Checkbox(_)) if keys.key != " " => return false,
            Some(ScreenElement::Filter(filter)) if step != 0 => {
                let options = filter.options.iter().map(|option| option.key.clone());
                let options: Vec<WireText> = options.collect();
                let value = screen.client.view().and_then(|view| shown_value(view, id));
                choose_next(screen, id, &options, value.as_ref(), step);
            }
            Some(ScreenElement::Select(select)) if step != 0 => {
                let options = select.options.iter().map(|option| option.key.clone());
                let options: Vec<WireText> = options.collect();
                let value = screen.client.view().and_then(|view| shown_value(view, id));
                choose_next(screen, id, &options, value.as_ref(), step);
            }
            Some(ScreenElement::Cards(cards)) if step != 0 => {
                let last = cards.items.len().saturating_sub(1);
                let at = screen.card(id).saturating_add_signed(step).min(last);
                screen.cards.insert(id.clone(), at);
            }
            Some(_) if is_done => self.do_at(&spot),
            _ => return false,
        }
        true
    }

    fn submit(&mut self, field: &Id, submits: bool) {
        let Some(screen) = self.active_screen() else {
            return;
        };
        if submits {
            return screen.act(UserAction::Submit { id: field.clone() });
        }
        let view = screen.client.view();
        if let Some(button) = view.and_then(|view| button_of_enter(&view.screen, field)) {
            self.press_button(&button);
        }
    }

    fn table_key(&mut self, table: &Id, keys: &Press) -> bool {
        let Some(screen) = self.active_screen() else {
            return false;
        };
        let (first, end) = screen.hold(table).seen;
        let page = (end - first - 1).max(1);
        let taken = screen.in_table(table, |hands, around| hands.key(around, keys, page));
        match taken.flatten() {
            None => return false,
            Some(KeyTaken::Clipboard) if keys.key.eq_ignore_ascii_case("c") => {
                let view = screen.client.view();
                let hands = screen.hands(table);
                let text = hands.zip(view).and_then(|(hands, view)| hands.copy(view));
                if let Some(text) = text {
                    let text = text.to_string_lossy().into_owned();
                    self.effects.push(Effect::CopyText(text));
                }
            }
            Some(KeyTaken::Menu(at)) => self.open_screen_menu(table, at),
            Some(_) => {}
        }
        true
    }

    /// A digit opens a card of the list that counts now.
    fn card_key(&mut self, keys: &Press) -> bool {
        let digit = keys.key.parse::<usize>().ok().filter(|_| !keys.ctrl);
        let Some(screen) = self.active_screen().filter(|screen| !screen.is_typing()) else {
            return false;
        };
        let view = screen.client.view();
        let card = view
            .zip(digit)
            .and_then(|(view, digit)| card_of_digit(&view.screen, digit));
        let Some((id, row)) = card else {
            return false;
        };
        screen.act(UserAction::Open { id, row });
        true
    }

    /// Tab goes on in the screen and from its end to the other panel; Escape leaves a dialog or the details.
    fn leave_key(&mut self, chord: &str) -> bool {
        let Some(screen) = self.active_screen() else {
            return false;
        };
        match chord {
            "Tab" | "Shift+Tab" => {
                if let Some(next) = screen.next_spot(chord != "Tab") {
                    screen.go_to(Some(next));
                } else {
                    self.run("panel.focusOther");
                }
            }
            "Escape" => {
                let Some(id) = screen.front() else {
                    return false;
                };
                self.do_at(&Spot::Leave(id));
            }
            _ => return false,
        }
        true
    }
}

impl LiveScreen {
    /// Letters go into a field or a cell.
    pub(crate) fn is_typing(&self) -> bool {
        match &self.focus {
            Some(Spot::Part(id)) => {
                matches!(self.element(id), Some(ScreenElement::TextField(_)))
                    || self.editor(id).is_some()
            }
            _ => false,
        }
    }
}

fn choose_next(
    screen: &mut LiveScreen,
    id: &Id,
    options: &[WireText],
    value: Option<&DraftValue>,
    step: isize,
) {
    let is_it = |key: &WireText| matches!(value, Some(DraftValue::Text(value)) if value == key);
    let at = options.iter().position(is_it).unwrap_or_default();
    let next = at.checked_add_signed(step).and_then(|at| options.get(at));
    if let Some(next) = next {
        change(screen, id, DraftValue::Text(next.clone()));
    }
}

/// A key as a browser names it.
fn press_of(press: &KeyPress) -> Press {
    let is_text = press.code.starts_with("Key") || press.code.starts_with("Digit");
    let key = match press.code.as_str() {
        "NumpadEnter" => "Enter",
        "Space" => " ",
        code @ ("Enter" | "Tab" | "Escape" | "Backspace" | "Delete" | "Insert" | "Home" | "End"
        | "PageUp" | "PageDown" | "ContextMenu") => code,
        code if code.starts_with("Arrow") || !is_text && code.starts_with('F') => code,
        _ => &press.key,
    };
    Press {
        key: key.to_owned(),
        ctrl: press.ctrl || press.meta,
        shift: press.shift,
    }
}
