//! One drawing of a view: its elements, the rows in view and who listens.
mod advice;
mod arrangements;
mod changes;
mod finish;
mod grave;
mod known;
mod places;

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value};

pub(crate) use advice::Loop;
use arrangements::Arrangements;
pub(crate) use arrangements::{At, Side};
pub(crate) use known::{KnownCell, Sort};
pub(crate) use places::{is_input, place_of, text, typed_in};

use super::by_name::ByName;
use super::kept_json::AnyState;
use super::limits;
use super::text_view::TextView;
use super::work::AnyWork;

pub(crate) const ROOT: &str = "root";
/// Stands between the id of details and what they are about, in the ids of what is in them.
pub(crate) const DETAILS: &str = ".details";

pub(crate) type Listener = Rc<dyn Fn(&mut dyn Any, &Value) -> AnyWork>;

/// The rows of a table that the user interface wants.
#[derive(Clone, Default)]
pub(crate) struct InView {
    pub from: usize,
    pub rows: Vec<Rc<Value>>,
}

/// What is known of one id.
#[derive(Clone, Default)]
struct Part {
    /// Nothing until the part was written to its end.
    element: Option<Rc<Value>>,
    /// Of a table.
    in_view: Option<InView>,
    /// By the type of the message.
    listeners: Vec<(String, Listener)>,
    /// The key that the author gave it.
    key: Option<String>,
    /// What it is for, where it stays when the details are of another record.
    about: Option<String>,
    /// One of those above everything, or its button.
    is_banner: bool,
    /// The state that it changes.
    bound: Option<Rc<dyn AnyState>>,
}

pub(crate) struct Drawing {
    parts: ByName<Part>,
    /// The ids of the elements as they were written.
    order: Vec<String>,
    pub known: KnownCell,
    /// The first reason why it cannot be shown.
    pub failed: Option<String>,
    /// What the log tells the author, each with what it is about.
    pub advice: Vec<(String, String)>,
    /// What parts say that stand in the other arrangement too: they have to be alike.
    again: Vec<(String, Rc<Value>)>,
    pub arrangements: Option<Arrangements>,
    pub depth: usize,
    pub loops: Vec<Loop>,
    /// The views of texts with their numbers, and the elements that show them.
    pub views: Vec<(TextView, u64, String)>,
    /// The bar in the header of the tab.
    header: Option<String>,
}

/// While it is written. The parts of a view hold it, so that nobody has to hand it on.
pub(crate) type DrawingCell = Rc<RefCell<Drawing>>;

/// Where the element of a part is written: the first time, or once more for the other arrangement.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Written {
    First,
    Again(usize),
}

impl Drawing {
    pub fn new(known: &KnownCell) -> Self {
        Self {
            parts: ByName::default(),
            order: vec![],
            known: Rc::clone(known),
            failed: None,
            advice: vec![],
            again: vec![],
            arrangements: None,
            depth: 0,
            loops: vec![],
            views: vec![],
            header: None,
        }
    }

    /// The element shows the view. Answers its number.
    pub fn show_view(&mut self, view: &TextView, id: &str) -> u64 {
        let number = self.known.borrow_mut().views.of(view);
        let mut shown = self.views.iter();
        match shown.find(|(_, known, _)| *known == number) {
            None => self.views.push((view.clone(), number, id.to_owned())),
            Some((_, _, place)) if place == id => {}
            Some(_) => {
                self.fail("A view of a text stands in one place; make another one of the same text")
            }
        }
        number
    }

    pub fn take_header(&mut self, id: &str, is_inside: bool) {
        if is_inside {
            self.fail("A `ui.header` stands in the screen itself, not inside another part");
        } else if self.header.is_some() {
            self.fail("A screen has one `ui.header`");
        }
        self.header = Some(id.to_owned());
    }

    /// It is no child of the screen.
    pub fn is_header(&self, id: &str) -> bool {
        self.header.as_deref() == Some(id)
    }

    pub fn fail(&mut self, why: impl Into<String>) {
        self.failed.get_or_insert_with(|| why.into());
    }

    /// `is_again`: the other arrangement has it too. `about`: what it is for, where it stays for another record.
    pub fn take(&mut self, id: &str, key: Option<&str>, is_again: bool, about: Option<&str>) {
        let is_taken = self.parts.get(id).is_some();
        let part = self.parts.of(id);
        if key.is_some() {
            part.key = key.map(str::to_owned);
        }
        if about.is_some() {
            part.about = about.map(str::to_owned);
        }
        if is_taken && !is_again {
            let key = key.unwrap_or(id);
            self.fail(format!("Two parts beside each other have the key '{key}'"));
        }
    }

    pub fn element(&self, id: &str) -> Option<&Rc<Value>> {
        self.parts.get(id)?.element.as_ref()
    }

    pub fn has(&self, id: &str) -> bool {
        self.element(id).is_some()
    }

    /// As they were written.
    pub fn elements(&self) -> impl Iterator<Item = (&str, &Rc<Value>)> {
        let ids = self.order.iter();
        ids.filter_map(|id| Some((id.as_str(), self.element(id)?)))
    }

    pub fn show_rows(&mut self, table: &str, rows: InView) {
        self.parts.of(table).in_view = Some(rows);
    }

    pub fn rows_of(&self, table: &str) -> Option<&InView> {
        self.parts.get(table)?.in_view.as_ref()
    }

    /// `says`: all but its id.
    pub fn add(&mut self, id: &str, is_again: bool, mut says: Map<String, Value>) -> Written {
        let key = self.parts.get(id).and_then(|part| part.key.clone());
        if let Some(key) = key {
            if is_field(says.get("type")) {
                says.insert("keyed".to_owned(), true.into());
                says.insert("key".to_owned(), key.into());
            } else if says
                .get("type")
                .is_some_and(|kind| kind == "textView" || kind == "textEdit")
            {
                says.insert("key".to_owned(), key.into());
            }
        }
        says.insert("id".to_owned(), id.into());
        let element = Rc::new(Value::Object(says));
        if is_again {
            self.again.push((id.to_owned(), element));
            return Written::Again(self.again.len() - 1);
        }
        if self.order.len() >= limits::ELEMENTS {
            let most = limits::ELEMENTS;
            self.fail(format!(
                "A screen has at most {most} elements; show many things in a table"
            ));
            return Written::First;
        }
        self.order.push(id.to_owned());
        self.parts.of(id).element = Some(element);
        Written::First
    }

    /// A property more; `null` takes it away, as the wire has none for what has no value.
    pub fn set(&mut self, id: &str, written: Written, name: &str, value: Value) {
        let element = match written {
            Written::First => self
                .parts
                .get_mut(id)
                .and_then(|part| part.element.as_mut()),
            Written::Again(at) => self.again.get_mut(at).map(|(_, element)| element),
        };
        let Some(says) = element.and_then(|element| Rc::make_mut(element).as_object_mut()) else {
            return;
        };
        match value {
            Value::Null => says.remove(name),
            value => says.insert(name.to_owned(), value),
        };
    }

    pub fn listen(&mut self, id: &str, kind: &str, listener: Listener) {
        let listeners = &mut self.parts.of(id).listeners;
        listeners.retain(|(known, _)| known != kind);
        listeners.push((kind.to_owned(), listener));
    }

    pub fn bind(&mut self, id: &str, state: Rc<dyn AnyState>) {
        self.parts.of(id).bound = Some(state);
    }

    /// What it changes is how the user likes the screen, whatever file it shows. Asked late, as that may be known only after the drawing.
    pub fn is_of_user(&self, id: &str) -> bool {
        let bound = self.parts.get(id).and_then(|part| part.bound.as_ref());
        bound.is_some_and(|state| state.is_of_user())
    }

    pub fn listener(&self, id: &str, kind: &str) -> Option<Listener> {
        let mut all = self.parts.get(id)?.listeners.iter();
        let found = all.find(|(known, _)| known == kind);
        found.map(|(_, listener)| Rc::clone(listener))
    }

    /// Who wants to hear a message about an element; nobody when it is gone or disabled by now.
    pub fn listener_of(&self, message: &Value) -> Option<Listener> {
        let id = text(message, "id");
        let element = self.element(id);
        let is_off = element.is_some_and(|element| element.get("disabled").is_some());
        let listener = self.listener(id, text(message, "type"));
        listener.filter(|_| !is_off)
    }

    fn is_named(&self, id: &str) -> bool {
        self.parts.get(id).is_some_and(|part| part.key.is_some())
    }

    /// With another one of these an element is another element, although it stands at the same place.
    pub fn identity_of(&self, id: &str) -> Option<String> {
        let element = self.element(id)?;
        let kind = text(element, "type");
        let label = text(element, "label");
        Some(match kind {
            "button" => self.identity("button", label, id, false),
            _ if is_field(element.get("type")) => self.identity("field", label, id, false),
            _ => kind.to_owned(),
        })
    }

    pub fn identity(&self, kind: &str, label: &str, id: &str, is_in_row: bool) -> String {
        let part = self.parts.get(id);
        let about = part.and_then(|part| part.about.as_deref());
        let about = about.unwrap_or_default();
        match is_in_row || self.is_named(id) {
            true => format!("{kind}{about}"),
            false => format!("{kind}{about} {label}"),
        }
    }

    /// Whether an element is there that is known by its label, which is another one than in the drawing before.
    pub fn is_relabelled(&self, id: &str, before: Option<&Self>) -> bool {
        let of = |drawing: &Self| {
            let element = drawing.element(id)?;
            Some((element.get("type").cloned(), drawing.identity_of(id)))
        };
        match (of(self), before.and_then(of)) {
            (Some(now), Some(old)) => now.0 == old.0 && now.1 != old.1,
            _ => false,
        }
    }
}

/// The user types or chooses in it.
fn is_field(kind: Option<&Value>) -> bool {
    let kind = kind.and_then(Value::as_str);
    matches!(kind, Some("textField" | "checkbox" | "select" | "filter"))
}
