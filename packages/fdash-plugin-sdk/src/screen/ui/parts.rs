//! Where the parts of an element are written down, and one of them while its options are given.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::screen::drawing::{At, Drawing, DrawingCell, Loop, Side, Written};
use crate::screen::limits::DEPTH;
use crate::screen::work::{Handled, Work};

/// Tells the files of a plugin apart in the ids of parts, the same each time the plugin is started. FNV-1a, folded.
fn mark_of(file: &str) -> u32 {
    let hash = file.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    (hash >> 16) ^ (hash & 0xffff)
}

/// The parts inside one element, in their order.
pub(crate) struct Parts<S> {
    pub to: DrawingCell<S>,
    /// Begins the ids of the parts; empty for the screen itself.
    inside: String,
    /// What the parts are for, where they stay for another record.
    about: Option<String>,
    children: Vec<String>,
    /// How often a line of code has written a part here.
    counts: HashMap<(Option<String>, At), usize>,
    /// Of the next part.
    key: Option<String>,
    /// The step the next parts belong to.
    pub step: Option<String>,
    /// All of it stands in the other arrangement too.
    is_again: bool,
}

impl<S: 'static> Parts<S> {
    pub fn new(to: &DrawingCell<S>, inside: impl Into<String>, is_again: bool) -> Self {
        Self {
            to: Rc::clone(to),
            inside: inside.into(),
            about: None,
            children: vec![],
            counts: HashMap::new(),
            key: None,
            step: None,
            is_again,
        }
    }

    pub fn about(self, record: &str) -> Self {
        let about = Some(record.to_owned());
        Self { about, ..self }
    }

    pub fn name_next(&mut self, key: String) {
        self.key = Some(key);
    }

    /// A place for one more part. One without a key is known by the line that writes it: a part that is not always there moves no other
    /// one then. What a line writes again is counted.
    pub fn spot(&mut self, at: At) -> Spot<S> {
        let key = self.key.take();
        let name = match &key {
            Some(key) => format!(":{key}"),
            None => {
                let count = self.counts.entry((self.step.clone(), at)).or_default();
                *count += 1;
                let name = format!("l{}c{}f{:04x}", at.line(), at.column(), mark_of(at.file()));
                match count {
                    1 => name,
                    count => format!("{name}#{count}"),
                }
            }
        };
        let name = match &self.step {
            Some(step) => format!(":{step}/{name}"),
            None => name,
        };
        let own = match self.inside.as_str() {
            "" => name,
            inside => format!("{inside}.{name}"),
        };
        let mut to = self.to.borrow_mut();
        let key = key.as_deref();
        let placed = match &mut to.arrangements {
            Some(arrangements) => arrangements.place(at, key, own.clone()),
            None => Ok((own.clone(), false)),
        };
        let (id, is_again) = placed.unwrap_or_else(|problem| {
            to.fail(problem);
            (own, false)
        });
        let is_again = is_again || self.is_again;
        to.take(&id, key, is_again, self.about.as_deref());
        if key.is_none() {
            to.loops.push(Loop::new(&self.inside, at, &id));
        }
        self.children.push(id.clone());
        Spot {
            to: Rc::clone(&self.to),
            id,
            is_again,
            written: Written::First,
            is_written: false,
        }
    }

    /// The ids of the parts that were written to their end.
    fn ids(self) -> Vec<String> {
        let drawing = self.to.borrow();
        let children = self.children.into_iter();
        children
            .filter(|id| drawing.elements.contains_key(id))
            .collect()
    }
}

/// One part while its options are given.
pub(crate) struct Spot<S> {
    pub to: DrawingCell<S>,
    pub id: String,
    is_again: bool,
    written: Written,
    is_written: bool,
}

impl<S: 'static> Spot<S> {
    pub fn add(&mut self, kind: &str, mut says: Value) {
        if let Some(says) = says.as_object_mut() {
            says.insert("type".to_owned(), kind.into());
        }
        let mut to = self.to.borrow_mut();
        if self.is_written {
            for (name, value) in says.as_object().into_iter().flatten() {
                to.set(&self.id, self.written, name, value.clone());
            }
            return;
        }
        self.is_written = true;
        self.written = to.add(&self.id, self.is_again, says);
    }

    pub fn set(&self, name: &str, value: impl Into<Value>) {
        let mut to = self.to.borrow_mut();
        to.set(&self.id, self.written, name, value.into());
    }

    /// The wire knows only `true`.
    pub fn flag(&self, name: &str, is_on: bool) {
        self.set(name, is_on.then_some(true));
    }

    pub fn listen(&self, kind: &str, listener: impl Fn(&mut S, &Value) -> Work<S> + 'static) {
        let mut to = self.to.borrow_mut();
        to.listen(&self.id, kind, Rc::new(listener));
    }

    /// For a message that has nothing to say but that it came.
    pub fn hear<R: Handled<S>>(&self, kind: &str, handler: impl Fn(&mut S) -> R + 'static) {
        self.listen(kind, move |state, _| handler(state).into_work());
    }

    pub fn fail(&self, why: String) {
        self.to.borrow_mut().fail(why);
    }

    /// For the parts inside; `place` tells several lists of one element apart.
    pub fn parts(&self, place: &str) -> Parts<S> {
        let mut to = self.to.borrow_mut();
        to.depth += 1;
        if to.depth > DEPTH {
            to.fail(format!(
                "The parts of a screen lie at most {DEPTH} levels deep"
            ));
        }
        drop(to);
        Parts::new(&self.to, format!("{}{place}", self.id), self.is_again)
    }

    pub fn ids_of(&self, parts: Parts<S>) -> Vec<String> {
        self.to.borrow_mut().depth -= 1;
        parts.ids()
    }

    /// The two arrangements of one place, each written by its own function.
    pub fn arrange<Inside>(
        mut self,
        of: impl Fn(Parts<S>) -> Inside,
        into: impl Fn(Inside) -> Parts<S>,
        wide: impl FnOnce(&mut Inside),
        narrow: impl FnOnce(&mut Inside),
    ) {
        let is_outermost = self.to.borrow().arrangements.is_none();
        if is_outermost {
            self.to.borrow_mut().begin_arrangements(&self.id);
        }
        let begin = |name: &str| {
            let side = Side {
                by_room: self.id.clone(),
                is_wide: name == "wide",
            };
            self.to.borrow_mut().enter(side);
            of(self.parts(&format!(".{name}")))
        };
        let end = |parts| {
            let ids = self.ids_of(into(parts));
            self.to.borrow_mut().leave();
            ids
        };
        let mut parts = begin("wide");
        wide(&mut parts);
        let wide = end(parts);
        let mut parts = begin("narrow");
        narrow(&mut parts);
        let narrow = end(parts);
        if is_outermost {
            self.to.borrow_mut().arrangements = None;
        }
        self.add("byRoom", json!({ "wide": wide, "narrow": narrow }));
    }
}

/// Writes a drawing with what `view` puts into the screen; answers the ids of that.
pub(crate) fn written<S: 'static>(
    to: Drawing<S>,
    view: impl FnOnce(Parts<S>) -> Parts<S>,
) -> (Drawing<S>, Vec<String>) {
    let known = Rc::clone(&to.known);
    let to = Rc::new(RefCell::new(to));
    let ids = view(Parts::new(&to, "", false)).ids();
    // An author may have kept a part, which then writes into this one.
    (to.replace(Drawing::new(&known)), ids)
}
