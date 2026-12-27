//! What the user does in a described screen, whatever drawing it came from.

use fdash_contracts::{ScreenElement, WireText};
use fdash_screen_model::arrange::is_pressable;
use fdash_screen_model::client::Phase;
use fdash_screen_model::{AfterEdit, DraftValue, Id, ScreenView, UserAction, value_of};

use super::{App, Effect};
use crate::screen_tab::{LiveScreen, Spot};
use crate::workspace::Side;

/// The names are those of the screen's description.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenAct {
    /// The pointer went into a place, or pressed what does something there.
    Focus(Spot),
    /// What Enter or a click does at a place: a button, a check box, a title that folds.
    Do(Spot),
    /// An option of a filter or a select.
    Choose {
        id: Id,
        key: WireText,
    },
    /// A card.
    Open {
        id: Id,
        key: WireText,
    },
    /// A row, and the column below the pointer.
    Row {
        table: Id,
        at: i64,
        column: Option<usize>,
        ctrl: bool,
        shift: bool,
        /// The second click.
        opens: bool,
    },
    Tick {
        table: Id,
        at: i64,
        shift: bool,
    },
    FoldRow {
        table: Id,
        at: i64,
    },
    Sort {
        table: Id,
        column: WireText,
    },
    /// The rows of a table on the screen, and its width in rem.
    RowsSeen {
        table: Id,
        first: i64,
        end: i64,
        width: f64,
    },
    /// The width of the tab in rem.
    Width(f64),
    Pasted(String),
    Retry,
    /// A button of a row or of a menu.
    Press {
        id: Id,
        /// The key of the row and the id of the action.
        action: Option<(WireText, WireText)>,
    },
    /// The menu of a row, or the options of a select.
    Menu {
        id: Id,
        at: i64,
    },
    /// The buttons of a bar that have no room in it.
    More(Vec<Id>),
}

impl App {
    pub(super) fn act_on_screen(&mut self, side: Side, act: ScreenAct) {
        let tab = self.workspace.panel(side).active().id.clone();
        let is_from_user = !matches!(act, ScreenAct::RowsSeen { .. } | ScreenAct::Width(_));
        if is_from_user {
            self.focus(side);
        }
        let Some(screen) = self.screen_mut(&tab) else {
            return;
        };
        match act {
            ScreenAct::Focus(spot) => screen.go_to(Some(spot)),
            ScreenAct::Do(spot) => {
                screen.go_to(Some(spot.clone()));
                self.do_at(&spot);
            }
            ScreenAct::Choose { id, key } => {
                screen.go_to(Some(Spot::Part(id.clone())));
                change(screen, &id, DraftValue::Text(key));
            }
            ScreenAct::Open { id, key } => {
                screen.go_to(Some(Spot::Part(id.clone())));
                screen.act(UserAction::Open { id, row: key });
            }
            ScreenAct::Row {
                table,
                at,
                column,
                ctrl,
                shift,
                opens,
            } => {
                let is_edited = screen.editor(&table).is_some();
                screen.go_to(Some(Spot::Part(table.clone())));
                screen.in_table(&table, |hands, around| {
                    if is_edited {
                        hands.end_edit(around, AfterEdit::Blur);
                    }
                    if opens {
                        hands.open(around, at, column);
                    } else {
                        hands.press(around, at, column, (ctrl, shift));
                    }
                });
            }
            ScreenAct::Tick { table, at, shift } => {
                screen.go_to(Some(Spot::Part(table.clone())));
                screen.in_table(&table, |hands, around| hands.tick(around, at, shift));
            }
            ScreenAct::FoldRow { table, at } => {
                let row = screen
                    .client
                    .view()
                    .and_then(|view| view.screen.row(&table, at));
                let is_collapsed = row.is_some_and(|row| row.collapsed == Some(true));
                screen.in_table(&table, |hands, around| {
                    hands.fold(around, at, !is_collapsed)
                });
            }
            ScreenAct::Sort { table, column } => {
                let sort = screen.table(&table).and_then(|table| table.sort.as_ref());
                let is_descending =
                    sort.is_some_and(|sort| sort.column == column && !sort.descending);
                screen.act(UserAction::Sort {
                    id: table,
                    column,
                    is_descending,
                });
            }
            ScreenAct::RowsSeen {
                table,
                first,
                end,
                width,
            } => {
                let hold = screen.hold(&table);
                hold.width = Some(width);
                hold.seen = (first, end);
                // Said again it changes nothing; a session that is new has to hear it too.
                if let Some(session) = screen.client.session() {
                    session.show_rows(&table, first, end);
                }
            }
            ScreenAct::Width(width) => screen.width = width,
            ScreenAct::Pasted(text) => {
                if let Some(table) = screen.focused_table() {
                    screen.in_table(&table, |hands, around| hands.paste(around, &text));
                }
            }
            ScreenAct::Retry => screen.client.retry(),
            ScreenAct::Press { id, action } => self.press_in_screen(id, action),
            ScreenAct::Menu { id, at } => {
                screen.go_to(Some(Spot::Part(id.clone())));
                self.open_screen_menu(&id, at);
            }
            ScreenAct::More(buttons) => self.open_more(&buttons),
        }
    }

    /// Whether a paste is for the table with the focus.
    pub fn takes_paste(&self) -> bool {
        let screen = self.live_screen(&self.workspace.active_tab().id);
        let table = screen.and_then(|screen| Some((screen, screen.focused_table()?)));
        self.dialog.is_none()
            && self.menu.is_none()
            && table.is_some_and(|(screen, table)| screen.editor(&table).is_none())
    }

    /// What Enter or a click does at a place of the active screen.
    pub(super) fn do_at(&mut self, spot: &Spot) {
        let Some(screen) = self.active_screen() else {
            return;
        };
        match spot {
            Spot::Notice(n) => {
                if let Some(session) = screen.client.session() {
                    session.forget(*n);
                }
            }
            Spot::Leave(id) => screen.act(UserAction::Dismiss { id: id.clone() }),
            Spot::Fold(id) => {
                let Some(ScreenElement::Section(section)) = screen.element(id) else {
                    return;
                };
                let is_folded = screen.is_folded(section);
                if let Some(session) = screen.client.session() {
                    session.fold(id.clone(), !is_folded);
                }
            }
            Spot::Part(id) => match screen.element(id) {
                Some(ScreenElement::Button(_)) => self.press_button(id),
                Some(ScreenElement::Progress(_)) => {
                    let id = id.clone();
                    screen.act(UserAction::Press { id, action: None });
                }
                Some(ScreenElement::Select(_)) => self.open_screen_menu(id, 0),
                Some(ScreenElement::Checkbox(_)) => {
                    let is_on = screen.client.view().and_then(|view| shown_value(view, id));
                    let value = DraftValue::Bool(is_on != Some(DraftValue::Bool(true)));
                    change(screen, id, value);
                }
                Some(ScreenElement::Link(link)) => {
                    let address = link.url.to_string_lossy().into_owned();
                    self.effects.push(Effect::OpenLink(address));
                }
                Some(ScreenElement::Cards(cards)) => {
                    let card = cards.items.get(screen.card(id));
                    if let Some(key) = card.map(|card| card.key.clone()) {
                        let id = id.clone();
                        screen.act(UserAction::Open { id, row: key });
                    }
                }
                _ => {}
            },
        }
    }

    pub(super) fn press_button(&mut self, id: &Id) {
        let Some(screen) = self.active_screen() else {
            return;
        };
        let view = screen.client.view();
        if view.is_some_and(|view| is_pressable(&view.screen, id)) {
            // What is typed in a cell counts before the press.
            screen.end_edits();
            self.press_in_screen(id.clone(), None);
        }
    }

    /// The text of the field in use, or of the cell that is edited, is another one.
    pub(super) fn screen_typed(&mut self, text: &str) {
        let Some(screen) = self.active_screen() else {
            return;
        };
        let text = WireText::from(text);
        if let Some(table) = screen.focused_table() {
            screen.in_table(&table, |hands, _| hands.type_text(text));
        } else if let Some(Spot::Part(id)) = screen.focus.clone() {
            change(screen, &id, DraftValue::Text(text));
        }
    }

    pub(super) fn retry_screen(&mut self) -> bool {
        let screen = self.active_screen();
        let ended = screen.filter(|one| matches!(one.client.phase(), Phase::Ended(_)));
        ended.map(|screen| screen.client.retry()).is_some()
    }
}

/// What stands in a field: what the user typed until the plugin has answered it, else the plugin's value.
pub(crate) fn shown_value(view: &ScreenView, id: &Id) -> Option<DraftValue> {
    let draft = view.drafts.get(&fdash_screen_model::At::Field(id.clone()));
    let own = || view.screen.elements.get(id).and_then(value_of);
    draft.map(|draft| draft.value.clone()).or_else(own)
}

pub(super) fn change(screen: &mut LiveScreen, id: &Id, value: DraftValue) {
    if let Some(typing) = screen.client.typing() {
        typing.change(id, value, None);
    }
}
