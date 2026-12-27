//! A described screen as it is known now. What did not change is shared with the one before.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use fdash_contracts::{
    ScreenElement, ScreenElementButton, ScreenElementDialog, ScreenElementScreen,
    ScreenElementSplit, ScreenElementTable, ScreenRow,
};
use fdash_contracts::{ScreenUpdate, ScreenUpdateRowsItem};
use fdash_json::WireText;

use super::element::{Id, count, id_of, kind_of};
use super::places::DetailsPlaces;
use crate::ordered::Ordered;

/// Which rows of a table the plugin was asked for, by the message with the number `n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowWindow {
    pub from: i64,
    pub count: i64,
    pub n: u64,
}

/// The rows of a table that are known, by their place.
pub type Rows = BTreeMap<i64, Rc<ScreenRow>>;

#[derive(Debug, Clone, Default)]
pub struct Elements {
    pub(crate) by_id: Ordered<Id, Rc<ScreenElement>>,
    places: OnceCell<DetailsPlaces>,
}

impl Elements {
    pub(crate) fn new(by_id: Ordered<Id, Rc<ScreenElement>>) -> Self {
        Self {
            by_id,
            places: OnceCell::new(),
        }
    }

    pub fn get(&self, id: &Id) -> Option<&ScreenElement> {
        self.by_id.get(id).map(Rc::as_ref)
    }

    pub fn iter(&self) -> impl Iterator<Item = &ScreenElement> {
        self.by_id.values().map(Rc::as_ref)
    }

    /// The fields of the details by what stays the same for the next record.
    pub fn places(&self) -> &DetailsPlaces {
        self.places.get_or_init(|| DetailsPlaces::of(self))
    }

    /// Those that hold everything, by their id.
    pub fn root(&self) -> Option<&ScreenElementScreen> {
        match self.get(&Id::from(fdash_contracts::SCREEN_ROOT)) {
            Some(ScreenElement::Screen(screen)) => Some(screen),
            _ => None,
        }
    }

    pub fn table(&self, id: &Id) -> Option<&ScreenElementTable> {
        match self.get(id) {
            Some(ScreenElement::Table(table)) => Some(table),
            _ => None,
        }
    }

    pub fn split(&self, id: &Id) -> Option<&ScreenElementSplit> {
        match self.get(id) {
            Some(ScreenElement::Split(split)) => Some(split),
            _ => None,
        }
    }

    pub fn dialog(&self, id: &Id) -> Option<&ScreenElementDialog> {
        match self.get(id) {
            Some(ScreenElement::Dialog(dialog)) => Some(dialog),
            _ => None,
        }
    }

    pub fn button(&self, id: &Id) -> Option<&ScreenElementButton> {
        match self.get(id) {
            Some(ScreenElement::Button(button)) => Some(button),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScreenDescription {
    /// The last update it knows of; 0 before the first.
    pub version: u64,
    pub elements: Rc<Elements>,
    pub rows: Ordered<Id, Rc<Rows>>,
}

impl ScreenDescription {
    /// What is known after an update that [`follows`].
    pub fn with_update(
        &self,
        update: &ScreenUpdate,
        windows: &Ordered<Id, RowWindow>,
    ) -> ScreenDescription {
        let nothing = ScreenDescription::default();
        let before = if update.whole { &nothing } else { self };
        let elements = changed_elements(&before.elements, update);
        let mut rows = Ordered::default();
        for element in elements.iter() {
            let ScreenElement::Table(table) = element else {
                continue;
            };
            let old = before.rows.get(&table.id).cloned().unwrap_or_default();
            let told: Vec<_> = update
                .rows
                .iter()
                .flatten()
                .filter(|part| part.table == table.id)
                .collect();
            // The plugin tells of the rows in the window it knows alone, so what lies outside may be old.
            let window = windows.get(&table.id).filter(|one| one.n <= update.answers);
            let now = changed_rows(old, &told, count(table.row_count), window);
            rows.set(table.id.clone(), now);
        }
        ScreenDescription {
            version: update.version,
            elements,
            rows,
        }
    }

    pub fn row(&self, table: &Id, at: i64) -> Option<&Rc<ScreenRow>> {
        self.rows.get(table)?.get(&at)
    }

    /// A row that is known, by its key.
    pub fn known_row(&self, table: &Id, key: &WireText) -> Option<&Rc<ScreenRow>> {
        let mut rows = self.rows.get(table)?.values();
        rows.find(|row| row.key == *key)
    }
}

/// Whether an update is the next one, or describes everything anew; otherwise one before it was lost.
pub fn follows(known: &ScreenDescription, update: &ScreenUpdate) -> bool {
    update.whole || update.version == known.version + 1
}

fn changed_elements(before: &Rc<Elements>, update: &ScreenUpdate) -> Rc<Elements> {
    let changed = update.elements.as_deref().unwrap_or_default();
    let removed = update.removed.as_deref().unwrap_or_default();
    if changed.is_empty() && removed.is_empty() {
        return Rc::clone(before);
    }
    let mut after = before.by_id.clone();
    for element in changed {
        after.set(id_of(element).clone(), Rc::new(element.clone()));
    }
    for id in removed {
        after.remove(id);
    }
    Rc::new(Elements::new(after))
}

fn changed_rows(
    before: Rc<Rows>,
    told: &[&ScreenUpdateRowsItem],
    row_count: i64,
    window: Option<&RowWindow>,
) -> Rc<Rows> {
    let (from, end) = window.map_or((0, row_count), |window| {
        (window.from, row_count.min(window.from + window.count))
    });
    let stays = |at: i64| at >= from && at < end;
    if told.is_empty() && before.keys().all(|at| stays(*at)) {
        return before;
    }
    let mut after = Rc::unwrap_or_clone(before);
    after.retain(|at, _| stays(*at));
    for part in told {
        let places = count(part.from)..row_count;
        after.extend(places.zip(part.rows.iter().cloned().map(Rc::new)));
    }
    Rc::new(after)
}

/// Forgets what is known of elements that are not the same ones any more.
pub fn kept<V>(known: &mut Ordered<Id, V>, now: &Elements, before: &Elements) {
    known.retain(|id, _| {
        let kind = |elements: &Elements| elements.get(id).map(kind_of);
        kind(now).is_some() && kind(now) == kind(before)
    });
}
