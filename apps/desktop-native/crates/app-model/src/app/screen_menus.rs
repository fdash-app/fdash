//! The menus of a described screen, and the question before a press that wants one.

use fdash_contracts::{ScreenElement, WireText};
use fdash_screen_model::drawn::{MenuButton, pressable, row_menu};
use fdash_screen_model::{DraftValue, Id, UserAction};

use super::menus::MenuItem;
use super::screen_acts::shown_value;
use super::{App, ScreenAct};
use crate::catalogue::MenuKind;
use crate::dialog::{CANCEL, CONFIRM, Dialog, Purpose, Tone};

impl App {
    /// Presses a button that is ready, after its question when it has one.
    pub(super) fn press_in_screen(&mut self, id: Id, action: Option<(WireText, WireText)>) {
        let Some(screen) = self.active_screen() else {
            return;
        };
        let view = screen.client.view();
        let button = view.and_then(|view| pressable(&view.screen, &id, action.as_ref()));
        let Some(button) = button.filter(|button| button.is_ready) else {
            return;
        };
        let press = UserAction::Press { id, action };
        let Some(question) = button.confirm else {
            return screen.act(press);
        };
        let from = screen.option.plugin_name.clone();
        let tab = screen.tab.clone();
        let mut dialog = Dialog::new(text(&button.title), Purpose::Press { tab, press });
        let from = self.texts.fill("screens.dialogOf", &[("plugin", &from)]);
        dialog.lines = vec![text(&question), from];
        let tone = if button.is_danger {
            Tone::Danger
        } else {
            Tone::Primary
        };
        let cancel = self.texts.get("screens.cancel");
        let dialog = dialog.button(CANCEL, cancel, Tone::Plain);
        self.dialog = Some(dialog.button(CONFIRM, text(&button.label), tone).focused());
    }

    /// The options of a select, or what can be done with a row and with the selected ones.
    pub(super) fn open_screen_menu(&mut self, id: &Id, at: i64) {
        let Some(screen) = self.active_screen() else {
            return;
        };
        let items = match screen.element(id) {
            Some(ScreenElement::Select(select)) => {
                let value = screen.client.view().and_then(|view| shown_value(view, id));
                let options = select.options.iter().map(|option| {
                    let is_chosen =
                        matches!(&value, Some(DraftValue::Text(key)) if *key == option.key);
                    MenuItem::Screen {
                        text: text(&option.label),
                        is_enabled: true,
                        is_checked: Some(is_chosen),
                        act: ScreenAct::Choose {
                            id: id.clone(),
                            key: option.key.clone(),
                        },
                    }
                });
                options.collect()
            }
            Some(ScreenElement::Table(_)) => {
                let row = screen.in_table(id, |hands, around| hands.menu_at(around, at));
                let Some((row, view)) = row.flatten().zip(screen.client.view()) else {
                    return;
                };
                let buttons = row_menu(&view.screen, id, &row).into_iter();
                buttons.map(item_of).collect()
            }
            _ => return,
        };
        self.show_menu(MenuKind::Screen, self.workspace.active, None, items);
    }

    pub(super) fn open_more(&mut self, buttons: &[Id]) {
        let Some(screen) = self.active_screen() else {
            return;
        };
        let view = screen.client.view();
        let item = |id: &Id| {
            Some(item_of(MenuButton {
                button: pressable(&view?.screen, id, None)?,
                id: id.clone(),
                action: None,
            }))
        };
        let items = buttons.iter().filter_map(item).collect();
        self.show_menu(MenuKind::Screen, self.workspace.active, None, items);
    }
}

fn item_of(MenuButton { button, id, action }: MenuButton) -> MenuItem {
    MenuItem::Screen {
        text: text(&button.title),
        is_enabled: button.is_ready,
        is_checked: None,
        act: ScreenAct::Press { id, action },
    }
}

fn text(text: &WireText) -> String {
    text.to_string_lossy().into_owned()
}
