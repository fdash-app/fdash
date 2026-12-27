//! The details of splits, whatever record they are of: each part in them by what stays the same for the next record.

use std::collections::HashMap;

use fdash_contracts::ScreenElement;
use fdash_json::{Json, WireText};

use super::description::Elements;
use super::element::{Id, children_of, id_of, kind_of, label_of};

/// Another record has other ids, but the same fields: a place is the type and the label, inside the same sections of one
/// split.
#[derive(Debug, Clone, Default)]
pub struct DetailsPlaces {
    places: HashMap<Id, WireText>,
    /// The element at a place, and the record it is of.
    parts: HashMap<WireText, (Id, WireText)>,
}

impl DetailsPlaces {
    pub(super) fn of(elements: &Elements) -> Self {
        let mut found = Self::default();
        for element in elements.iter() {
            let ScreenElement::Split(split) = element else {
                continue;
            };
            let Some(details) = &split.details else {
                continue;
            };
            if found.places.contains_key(&split.id) {
                continue;
            }
            for id in &details.children {
                found.take(
                    elements,
                    std::slice::from_ref(&split.id),
                    &details.record,
                    id,
                );
            }
        }
        found
    }

    /// The place of an element in the details.
    pub fn place_of(&self, id: &Id) -> Option<&WireText> {
        self.places.get(id)
    }

    pub fn id_at(&self, place: &WireText) -> Option<&Id> {
        self.parts.get(place).map(|(id, _)| id)
    }

    /// The record that the details with a place are of.
    pub fn record_of(&self, place: &WireText) -> Option<&WireText> {
        self.parts.get(place).map(|(_, record)| record)
    }

    /// What names a control from drawing to drawing: a field in the details stays the same one for the next record, so
    /// somebody who types there keeps the focus.
    pub fn drawn_name(&self, element: &ScreenElement) -> WireText {
        let id = id_of(element);
        let stays = matches!(
            element,
            ScreenElement::TextField(_)
                | ScreenElement::Checkbox(_)
                | ScreenElement::Select(_)
                | ScreenElement::Filter(_)
                | ScreenElement::Section(_)
                | ScreenElement::Toolbar(_)
        );
        let place = self.place_of(id).filter(|_| stays);
        place.unwrap_or(id).clone()
    }

    fn take(&mut self, elements: &Elements, inside: &[WireText], record: &WireText, id: &Id) {
        let Some(element) = elements.get(id) else {
            return;
        };
        if self.places.contains_key(id) {
            return;
        }
        let title = match element {
            ScreenElement::Section(one) => Some(&one.title),
            ScreenElement::Dialog(one) => Some(&one.title),
            _ => None,
        };
        let name = title.cloned().unwrap_or_else(|| label_of(Some(element)));
        let mut parts: Vec<Json> = inside.iter().cloned().map(Json::from).collect();
        parts.extend([Json::from(kind_of(element)), Json::from(name)]);
        let place = self.free_place(parts);
        self.places.insert(id.clone(), place.clone());
        self.parts.insert(place, (id.clone(), record.clone()));
        // Two sections may have fields with the same label.
        let mut within = inside.to_vec();
        if let ScreenElement::Section(section) = element {
            within.push(section.title.clone());
        }
        for child in children_of(element) {
            self.take(elements, &within, record, child);
        }
    }

    /// Those with one name are counted.
    fn free_place(&self, name: Vec<Json>) -> WireText {
        let mut place = WireText::from(Json::List(name.clone()).to_text());
        let mut nth = 1_u32;
        while self.parts.contains_key(&place) {
            let mut counted = name.clone();
            counted.push(Json::from(nth));
            place = WireText::from(Json::List(counted).to_text());
            nth += 1;
        }
        place
    }
}
