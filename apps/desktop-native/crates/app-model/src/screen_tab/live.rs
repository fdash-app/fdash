//! A screen that runs for a tab.

use std::collections::HashMap;

use fdash_contracts::{
    ScreenElement, ScreenElementSection, ScreenElementTable, WsServerMessageScreenChangedPayload,
};
use fdash_screen_model::arrange::{TableParts, TableRoom, is_covered, is_folded, table_room};
use fdash_screen_model::client::{Phase, ScreenClient};
use fdash_screen_model::drawn::table_parts;
use fdash_screen_model::{
    AfterEdit, CellEditor, DraftValue, Id, Shown, TableAround, TableHands, UserAction,
};

use super::stops::{Spot, stops};
use crate::app::shown_value;
use crate::page::{PageJobs, ScreenOption};
use crate::tab::TabId;

/// Taken until the drawing says how wide the tab is.
const USUAL_WIDTH: f64 = 80.0;

#[derive(Debug)]
pub struct TableHold {
    pub hands: TableHands,
    /// The rows on the screen, from the first up to the one after the last.
    pub seen: (i64, i64),
    /// In rem.
    pub width: Option<f64>,
}

#[derive(Debug)]
pub struct LiveScreen {
    pub(crate) tab: TabId,
    pub(crate) option: ScreenOption,
    pub client: ScreenClient,
    pub(crate) tables: HashMap<Id, TableHold>,
    /// The card the arrows are on, by the list.
    pub(crate) cards: HashMap<Id, usize>,
    pub(crate) focus: Option<Spot>,
    /// Where the focus was before the dialog that is open, or the details that cover the rest.
    before_front: Option<(Id, Option<Spot>)>,
    /// Of the tab, in rem.
    pub(crate) width: f64,
    /// What the running session was told of jobs, and the version of the list.
    pub(crate) jobs: PageJobs,
    pub(crate) jobs_told: Option<u64>,
    /// Its tab is closed, or its plugin went.
    pub(crate) is_closing: bool,
    has_begun: bool,
}

impl LiveScreen {
    pub(crate) fn new(tab: TabId, option: ScreenOption, name: String) -> Self {
        Self {
            tab,
            option,
            client: ScreenClient::new(name),
            tables: HashMap::new(),
            cards: HashMap::new(),
            focus: None,
            before_front: None,
            width: USUAL_WIDTH,
            jobs: PageJobs::default(),
            jobs_told: None,
            is_closing: false,
            has_begun: false,
        }
    }

    pub fn element(&self, id: &Id) -> Option<&ScreenElement> {
        self.client.view()?.screen.elements.get(id)
    }

    pub fn table(&self, id: &Id) -> Option<&ScreenElementTable> {
        self.client.view()?.screen.elements.table(id)
    }

    pub fn tab(&self) -> &str {
        &self.tab
    }

    /// Whether this names a field of the screen, as [`crate::view::EditedText::key`] does.
    pub fn is_key(&self, key: &str) -> bool {
        let rest = key.strip_prefix(self.tab.as_str());
        rest.is_some_and(|rest| rest.starts_with(' '))
    }

    /// What stands in a field: what the user typed until the plugin has answered it, else the plugin's value.
    pub fn value(&self, id: &Id) -> Option<DraftValue> {
        shown_value(self.client.view()?, id)
    }

    pub fn is_folded(&self, section: &ScreenElementSection) -> bool {
        let view = self.client.view();
        let folded = view.and_then(|view| view.folded.get(&section.id).copied());
        is_folded(section, folded, self.width)
    }

    /// What the rows of a table need besides their cells.
    pub fn parts(&self, id: &Id) -> TableParts {
        let view = self.client.view();
        let table = view.and_then(|view| Some((view, view.screen.elements.table(id)?)));
        table.map_or_else(TableParts::default, |(view, table)| {
            table_parts(table, view.screen.rows.get(id))
        })
    }

    /// The rows of a table that were on the screen last, and how wide it was.
    pub fn shown(&self, id: &Id) -> ((i64, i64), Option<f64>) {
        let hold = self.tables.get(id);
        hold.map_or(((0, 0), None), |hold| (hold.seen, hold.width))
    }

    pub fn focus(&self) -> Option<&Spot> {
        self.focus.as_ref()
    }

    pub fn has_focus(&self, spot: &Spot) -> bool {
        self.focus.as_ref() == Some(spot)
    }

    /// Of the tab, in rem.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The place among the cards of the one the arrows are on.
    pub fn card(&self, id: &Id) -> usize {
        self.cards.get(id).copied().unwrap_or_default()
    }

    /// Which columns of a table have room.
    pub fn room(&self, id: &Id) -> TableRoom {
        let Some(table) = self.table(id) else {
            return TableRoom::default();
        };
        let width = self.tables.get(id).and_then(|hold| hold.width);
        table_room(&table.columns, width, self.parts(id))
    }

    pub fn hands(&self, id: &Id) -> Option<&TableHands> {
        self.tables.get(id).map(|hold| &hold.hands)
    }

    pub fn editor(&self, id: &Id) -> Option<CellEditor> {
        self.hands(id)?.editor(self.client.view()?)
    }

    pub(crate) fn act(&mut self, action: UserAction) {
        if let Some(session) = self.client.session() {
            session.act(action);
        }
    }

    /// The table with the focus.
    pub(crate) fn focused_table(&self) -> Option<Id> {
        match &self.focus {
            Some(Spot::Part(id)) if self.table(id).is_some() => Some(id.clone()),
            _ => None,
        }
    }

    pub(crate) fn hold(&mut self, id: &Id) -> &mut TableHold {
        let hold = self.tables.entry(id.clone());
        hold.or_insert_with(|| TableHold {
            hands: TableHands::new(id.clone()),
            seen: (0, 0),
            width: None,
        })
    }

    /// Works in a table with its hands; `None` before the first drawing.
    pub(crate) fn in_table<T>(
        &mut self,
        id: &Id,
        work: impl FnOnce(&mut TableHands, &mut TableAround) -> T,
    ) -> Option<T> {
        let room = self.room(id);
        self.hold(id);
        let hands = &mut self.tables.get_mut(id)?.hands;
        let shown = if *self.client.phase() == Phase::Open {
            Shown::Open(self.client.session()?)
        } else {
            Shown::Still(self.client.view()?)
        };
        let mut around = TableAround {
            shown,
            room: &room,
            is_fine: true,
        };
        Some(work(hands, &mut around))
    }

    /// What is typed in cells counts, as nobody goes on with it.
    pub(crate) fn end_edits(&mut self) {
        let tables: Vec<Id> = self.tables.keys().cloned().collect();
        for id in tables {
            self.in_table(&id, |hands, around| hands.end_edit(around, AfterEdit::Blur));
        }
    }

    /// Goes to a place; a cell edited elsewhere ends with it.
    pub(crate) fn go_to(&mut self, spot: Option<Spot>) {
        if self.focus == spot {
            return;
        }
        if let Some(table) = self.focused_table() {
            self.in_table(&table, |hands, around| {
                hands.end_edit(around, AfterEdit::Blur)
            });
        }
        self.focus = spot;
    }

    /// The next place in the order of the screen; `None` at its end. A dialog goes around.
    pub(crate) fn next_spot(&self, is_back: bool) -> Option<Spot> {
        let view = self.client.view()?;
        let spots = stops(view, self.width);
        let last = spots.len().checked_sub(1)?;
        let at = self.focus.as_ref();
        let at = at.and_then(|focus| spots.iter().position(|spot| spot == focus));
        let next = match (at, is_back) {
            (None, false) => Some(0),
            (None, true) => Some(last),
            (Some(at), false) => (at < last).then_some(at + 1),
            (Some(at), true) => at.checked_sub(1),
        };
        let around = self.dialog().map(|_| if is_back { last } else { 0 });
        spots.get(next.or(around)?).cloned()
    }

    /// The dialog in front.
    pub fn dialog(&self) -> Option<Id> {
        fdash_screen_model::arrange::arranged(&self.client.view()?.screen).dialog
    }

    /// What is in front of the rest: a dialog, or the details in a narrow tab.
    pub(crate) fn front(&self) -> Option<Id> {
        let covering = || {
            let screen = &self.client.view()?.screen;
            let covers = is_covered(screen, self.width);
            let root = screen.elements.root().filter(|_| covers)?;
            let mut ids = root.children.iter();
            ids.find(|id| screen.elements.split(id).is_some()).cloned()
        };
        self.dialog().or_else(covering)
    }

    /// The core told of a session.
    pub(crate) fn told(&mut self, news: WsServerMessageScreenChangedPayload, now: u64) {
        self.client.told(news, now);
        let tables: Vec<Id> = self.tables.keys().cloned().collect();
        for id in tables {
            self.in_table(&id, TableHands::rows_changed);
            // A session that is new has not heard which rows are shown.
            let (first, end) = self.hold(&id).seen;
            if let Some(session) = self.client.session().filter(|_| end > first) {
                session.show_rows(&id, first, end);
            }
        }
    }

    /// Keeps the focus where something is: it goes into a dialog the user asked for or into details that cover the rest,
    /// and back when these went.
    pub(crate) fn settle_focus(&mut self) {
        let front = self.front();
        let known = self.before_front.as_ref().map(|(id, _)| id.clone());
        if front != known {
            let back = match self.before_front.take() {
                Some((_, back)) => back,
                None => self.focus.clone(),
            };
            let first = match &front {
                Some(split) if self.dialog().is_none() => Some(Spot::Leave(split.clone())),
                Some(dialog) => {
                    // One that came by itself must not take a key that was meant for something else.
                    let view = self.client.view();
                    let is_asked = view.is_some_and(|view| !view.unasked.contains(dialog));
                    is_asked.then(|| self.first_spot()).flatten()
                }
                None => back.clone(),
            };
            self.go_to(first);
            self.before_front = front.map(|front| (front, back));
        }
        let Some(view) = self.client.view() else {
            return;
        };
        let spots = stops(view, self.width);
        if self
            .focus
            .as_ref()
            .is_some_and(|focus| !spots.contains(focus))
        {
            // An edit that lost its table was told already.
            self.focus = None;
        }
        if !self.has_begun && !spots.is_empty() {
            self.has_begun = true;
            if self.focus.is_none() && self.before_front.is_none() {
                self.focus = self.first_spot();
            }
        }
    }

    /// Where the user begins: in the field that wants it, else in the first table, else at the beginning.
    fn first_spot(&self) -> Option<Spot> {
        let view = self.client.view()?;
        let spots = stops(view, self.width);
        let find = |is_it: fn(&ScreenElement) -> bool| {
            let mut spots = spots.iter();
            let found = spots.find(|spot| match spot {
                Spot::Part(id) => view.screen.elements.get(id).is_some_and(is_it),
                _ => false,
            });
            found.cloned()
        };
        find(|one| matches!(one, ScreenElement::TextField(field) if field.auto_focus))
            .or_else(|| find(|one| matches!(one, ScreenElement::Table(_))))
            .or_else(|| spots.first().cloned())
    }
}
