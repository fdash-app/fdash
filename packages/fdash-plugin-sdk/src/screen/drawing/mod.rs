//! One drawing of a view: its elements, the rows in view and who listens.
mod advice;
mod arrangements;
mod changes;
mod finish;
mod known;
mod places;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use serde_json::Value;

pub(crate) use advice::Loop;
use arrangements::Arrangements;
pub(crate) use arrangements::{At, Side};
pub(crate) use known::{KnownCell, Sort};
pub(crate) use places::{is_input, place_of, text, typed_in};

use super::limits;
use super::work::Work;

pub(crate) const ROOT: &str = "root";
/// Stands between the id of details and what they are about, in the ids of what is in them.
pub(crate) const DETAILS: &str = ".details";

pub(crate) type Listener<S> = Rc<dyn Fn(&mut S, &Value) -> Work<S>>;

/// The rows of a table that the user interface wants.
#[derive(Clone, Default)]
pub(crate) struct InView {
    pub from: usize,
    pub rows: Vec<Rc<Value>>,
}

pub(crate) struct Drawing<S> {
    pub elements: HashMap<String, Rc<Value>>,
    /// The ids of the elements as they were written.
    order: Vec<String>,
    pub tables: BTreeMap<String, InView>,
    /// By the type of the message and the id.
    listeners: HashMap<String, Listener<S>>,
    pub known: KnownCell,
    /// The first reason why it cannot be shown.
    pub failed: Option<String>,
    /// The ids of the parts that the author gave a key.
    named: HashSet<String>,
    /// What parts are for that stay when the details are of another record.
    about: HashMap<String, String>,
    /// The ids of the banners above everything, and of their buttons.
    banners: HashSet<String>,
    /// All ids that were given away.
    taken: HashSet<String>,
    /// What parts say that stand in the other arrangement too: they have to be alike.
    again: Vec<(String, Rc<Value>)>,
    pub arrangements: Option<Arrangements>,
    pub depth: usize,
    pub loops: Vec<Loop>,
}

/// While it is written. The parts of a view hold it, so that nobody has to hand it on.
pub(crate) type DrawingCell<S> = Rc<RefCell<Drawing<S>>>;

/// Where the element of a part is written: the first time, or once more for the other arrangement.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Written {
    First,
    Again(usize),
}

impl<S> Drawing<S> {
    pub fn new(known: &KnownCell) -> Self {
        Self {
            elements: HashMap::new(),
            order: vec![],
            tables: BTreeMap::new(),
            listeners: HashMap::new(),
            known: Rc::clone(known),
            failed: None,
            named: HashSet::new(),
            about: HashMap::new(),
            banners: HashSet::new(),
            taken: HashSet::new(),
            again: vec![],
            arrangements: None,
            depth: 0,
            loops: vec![],
        }
    }

    pub fn fail(&mut self, why: impl Into<String>) {
        self.failed.get_or_insert_with(|| why.into());
    }

    /// `is_again`: the other arrangement has it too. `about`: what it is for, where it stays for another record.
    pub fn take(&mut self, id: &str, key: Option<&str>, is_again: bool, about: Option<&str>) {
        if !self.taken.insert(id.to_owned()) && !is_again {
            let key = key.unwrap_or(id);
            self.fail(format!("Two parts beside each other have the key '{key}'"));
        }
        if key.is_some() {
            self.named.insert(id.to_owned());
        }
        if let Some(about) = about {
            self.about.insert(id.to_owned(), about.to_owned());
        }
    }

    /// `element`: an object without its id.
    pub fn add(&mut self, id: &str, is_again: bool, mut element: Value) -> Written {
        if let Some(says) = element.as_object_mut() {
            let is_keyed = self.named.contains(id) && is_field(says.get("type"));
            says.insert("id".to_owned(), id.into());
            if is_keyed {
                says.insert("keyed".to_owned(), true.into());
            }
        }
        let element = Rc::new(element);
        if is_again {
            self.again.push((id.to_owned(), element));
            return Written::Again(self.again.len() - 1);
        }
        if self.elements.len() >= limits::ELEMENTS {
            let most = limits::ELEMENTS;
            self.fail(format!(
                "A screen has at most {most} elements; show many things in a table"
            ));
            return Written::First;
        }
        self.order.push(id.to_owned());
        self.elements.insert(id.to_owned(), element);
        Written::First
    }

    /// A property more; `null` takes it away, as the wire has none for what has no value.
    pub fn set(&mut self, id: &str, written: Written, name: &str, value: Value) {
        let element = match written {
            Written::First => self.elements.get_mut(id),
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

    pub fn listen(&mut self, id: &str, kind: &str, listener: Listener<S>) {
        self.listeners.insert(format!("{kind} {id}"), listener);
    }

    pub fn listener(&self, id: &str, kind: &str) -> Option<Listener<S>> {
        self.listeners.get(&format!("{kind} {id}")).cloned()
    }

    /// Who wants to hear a message about an element; nobody when it is gone or disabled by now.
    pub fn listener_of(&self, message: &Value) -> Option<Listener<S>> {
        let id = text(message, "id");
        let element = self.elements.get(id);
        let is_off = element.is_some_and(|element| element.get("disabled").is_some());
        let listener = self.listener(id, text(message, "type"));
        listener.filter(|_| !is_off)
    }

    /// With another one of these an element is another element, although it stands at the same place.
    pub fn identity_of(&self, id: &str) -> Option<String> {
        let element = self.elements.get(id)?;
        let kind = text(element, "type");
        let label = text(element, "label");
        Some(match kind {
            "button" => self.identity("button", label, id, false),
            _ if is_field(element.get("type")) => self.identity("field", label, id, false),
            _ => kind.to_owned(),
        })
    }

    pub fn identity(&self, kind: &str, label: &str, id: &str, is_in_row: bool) -> String {
        let about = self.about.get(id).map_or("", String::as_str);
        match is_in_row || self.named.contains(id) {
            true => format!("{kind}{about}"),
            false => format!("{kind}{about} {label}"),
        }
    }

    /// Whether an element is there that is known by its label, which is another one than in the drawing before.
    pub fn is_relabelled(&self, id: &str, before: Option<&Self>) -> bool {
        let of = |drawing: &Self| {
            let element = drawing.elements.get(id)?;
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
