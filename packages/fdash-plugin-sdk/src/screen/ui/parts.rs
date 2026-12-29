//! Where the parts of an element are written down, and one of them while its options are given.
use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use serde_json::{Map, Value};

use super::ended::Ended;
use crate::screen::drawing::{At, Drawing, DrawingCell, Listener, Loop, Side, Written};
use crate::screen::erased::{AnyScreen, Of, typed};
use crate::screen::limits::DEPTH;
use crate::screen::wire::{flag, object};
use crate::screen::work::{Handled, Work};

/// Tells the files of a plugin apart in the ids of parts, the same each time the plugin is started. FNV-1a.
fn mark_of(file: &str) -> u32 {
    file.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// The parts inside one element, in their order.
pub(crate) struct Parts {
    pub to: DrawingCell,
    /// Begins the ids of the parts; empty for the screen itself.
    inside: String,
    /// What the parts are for, where they stay for another record.
    about: Option<String>,
    children: Vec<String>,
    /// How often a line of code has written a part here.
    counts: Vec<(Option<String>, At, usize)>,
    /// Of the next part.
    key: Option<String>,
    /// The step the next parts belong to.
    pub step: Option<String>,
    /// All of it stands in the other arrangement too.
    is_again: bool,
}

impl Parts {
    pub fn new(to: &DrawingCell, inside: String, is_again: bool) -> Self {
        Self {
            to: Rc::clone(to),
            inside,
            about: None,
            children: vec![],
            counts: vec![],
            key: None,
            step: None,
            is_again,
        }
    }

    pub fn about(self, record: &str) -> Self {
        let about = Some(record.to_owned());
        Self { about, ..self }
    }

    /// They stand in another part, not in the screen itself.
    pub fn is_inside(&self) -> bool {
        !self.inside.is_empty()
    }

    pub fn name_next(&mut self, key: String) {
        self.key = Some(key);
    }

    /// A place for one more part. One without a key is known by the line that writes it: a part that is not always there moves no other
    /// one then. What a line writes again is counted.
    pub fn spot(&mut self, at: At) -> Spot {
        let key = self.key.take();
        let line = format!("l{}c{}f{:08x}", at.line(), at.column(), mark_of(at.file()));
        let name = match &key {
            Some(key) => format!(":{key}"),
            None => line.clone(),
        };
        let name = match &self.step {
            Some(step) => format!(":{step}/{name}"),
            None => name,
        };
        let first = match self.inside.as_str() {
            "" => name,
            inside => format!("{inside}.{name}"),
        };
        let own = match key.as_ref().map_or_else(|| self.count(at), |_| 1) {
            1 => first.clone(),
            count => format!("{first}#{count}"),
        };
        let mut to = self.to.borrow_mut();
        let key = key.as_deref();
        let placed = match &mut to.arrangements {
            Some(arrangements) => arrangements.place(&line, key, own.clone()),
            None => Ok((own.clone(), false)),
        };
        let (id, is_again) = placed.unwrap_or_else(|problem| {
            to.fail(problem);
            (own, false)
        });
        let is_again = is_again || self.is_again;
        to.take(&id, key, is_again, self.about.as_deref());
        if key.is_none() {
            let id = id.clone();
            to.loops.push(Loop { first, at, id });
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

    /// How often the line has written a part of this step now.
    fn count(&mut self, at: At) -> usize {
        let mut known = self.counts.iter_mut();
        if let Some((_, _, count)) = known.find(|(step, line, _)| *line == at && *step == self.step)
        {
            *count += 1;
            return *count;
        }
        self.counts.push((self.step.clone(), at, 1));
        1
    }

    /// The ids of the parts that were written to their end.
    fn ids(self) -> Vec<String> {
        let drawing = self.to.borrow();
        let children = self.children.into_iter();
        children
            .filter(|id| drawing.has(id) && !drawing.is_header(id))
            .collect()
    }
}

/// One part while its options are given.
pub(crate) struct Spot {
    pub to: DrawingCell,
    pub id: String,
    is_again: bool,
    written: Written,
    is_written: bool,
}

impl Spot {
    pub fn add(&mut self, kind: &str, says: Vec<(&str, Value)>) {
        self.add_object(kind, object(says));
    }

    pub fn add_object(&mut self, kind: &str, mut says: Map<String, Value>) {
        says.insert("type".to_owned(), kind.into());
        let mut to = self.to.borrow_mut();
        if self.is_written {
            for (name, value) in says {
                to.set(&self.id, self.written, &name, value);
            }
            return;
        }
        self.is_written = true;
        self.written = to.add(&self.id, self.is_again, says);
    }

    pub fn set(&self, name: &str, value: impl Into<Value>) {
        self.put(name, value.into());
    }

    fn put(&self, name: &str, value: Value) {
        self.to
            .borrow_mut()
            .set(&self.id, self.written, name, value);
    }

    /// The wire knows only `true`.
    pub fn flag(&self, name: &str, is_on: bool) {
        self.put(name, flag(is_on));
    }

    pub fn listen_any(&self, kind: &str, listener: Listener) {
        self.to.borrow_mut().listen(&self.id, kind, listener);
    }

    pub fn fail(&self, why: String) {
        self.to.borrow_mut().fail(why);
    }

    /// For the log: it works, but another way is better. `about`: what of the part it is about; said once.
    pub fn advise(&self, about: &str, advice: String) {
        let about = format!("{} {about}", self.id);
        self.to.borrow_mut().advice.push((about, advice));
    }

    /// Its handler for the user closing it works still.
    pub fn is_closing(&self) -> bool {
        let to = self.to.borrow();
        let known = to.known.borrow();
        known.closing.contains(&self.id)
    }

    /// What a button of this name says of its handler: that it works, or why it failed.
    pub fn press_state(&self, label: &str) -> Map<String, Value> {
        let to = self.to.borrow();
        let identity = to.identity("button", label, &self.id, false);
        let mut known = to.known.borrow_mut();
        known.runs.press_state(&identity, &self.id, None, None)
    }

    /// For the parts inside; `place` tells several lists of one element apart.
    pub fn parts(&self, place: &str) -> Parts {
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

    pub fn ids_of(&self, parts: Parts) -> Vec<String> {
        self.to.borrow_mut().depth -= 1;
        parts.ids()
    }

    /// Begins one of the two arrangements of this place.
    fn enter(&self, is_wide: bool) -> Parts {
        let side = Side {
            by_room: self.id.clone(),
            is_wide,
        };
        self.to.borrow_mut().enter(side);
        self.parts(if is_wide { ".wide" } else { ".narrow" })
    }

    fn leave(&self, parts: Parts) -> Value {
        let ids = self.ids_of(parts);
        self.to.borrow_mut().leave();
        ids.into()
    }
}

/// [`Parts`] of the screen `S`.
pub(crate) struct PartsOf<S>(Parts, Of<S>);

impl<S> Deref for PartsOf<S> {
    type Target = Parts;

    fn deref(&self) -> &Parts {
        &self.0
    }
}

impl<S> DerefMut for PartsOf<S> {
    fn deref_mut(&mut self) -> &mut Parts {
        &mut self.0
    }
}

impl<S: 'static> PartsOf<S> {
    pub fn new(parts: Parts) -> Self {
        Self(parts, PhantomData)
    }

    pub fn into_any(self) -> Parts {
        self.0
    }

    pub fn spot(&mut self, at: At) -> SpotOf<S> {
        SpotOf(self.0.spot(at), PhantomData)
    }
}

/// A [`Spot`] of the screen `S`, whose handlers know its type.
pub(crate) struct SpotOf<S>(Spot, Of<S>);

impl<S> Deref for SpotOf<S> {
    type Target = Spot;

    fn deref(&self) -> &Spot {
        &self.0
    }
}

impl<S> DerefMut for SpotOf<S> {
    fn deref_mut(&mut self) -> &mut Spot {
        &mut self.0
    }
}

impl<S: 'static> SpotOf<S> {
    pub fn into_any(self) -> Spot {
        self.0
    }

    pub fn listen(&self, kind: &str, listener: impl Fn(&mut S, &Value) -> Work<S> + 'static) {
        let listener = move |state: &mut dyn Any, message: &Value| {
            typed(state, |state| listener(state, message).0)
        };
        self.0.listen_any(kind, Rc::new(listener));
    }

    /// For a message that has nothing to say but that it came.
    pub fn hear<R: Handled<S>>(&self, kind: &str, handler: impl Fn(&mut S) -> R + 'static) {
        self.listen(kind, move |state, _| handler(state).into_work());
    }

    /// For the parts inside; `place` tells several lists of one element apart.
    pub fn parts(&self, place: &str) -> PartsOf<S> {
        PartsOf::new(self.0.parts(place))
    }

    pub fn ids_of(&self, parts: PartsOf<S>) -> Vec<String> {
        self.0.ids_of(parts.0)
    }

    /// Ends an element that says only what is in it.
    pub fn holding(mut self, kind: &str, inside: PartsOf<S>) -> Self {
        let children = self.ids_of(inside);
        self.add(kind, vec![("children", children.into())]);
        self
    }

    /// The two arrangements of one place, each written by its own function.
    pub fn arrange<Inside, W: Ended, N: Ended>(
        mut self,
        of: impl Fn(PartsOf<S>) -> Inside,
        into: impl Fn(Inside) -> PartsOf<S>,
        wide: impl FnOnce(&mut Inside) -> W,
        narrow: impl FnOnce(&mut Inside) -> N,
    ) {
        let is_outermost = self.0.to.borrow_mut().begin_arrangements(&self.0.id);
        let mut parts = of(PartsOf::new(self.0.enter(true)));
        wide(&mut parts);
        let wide = self.0.leave(into(parts).0);
        let mut parts = of(PartsOf::new(self.0.enter(false)));
        narrow(&mut parts);
        let narrow = self.0.leave(into(parts).0);
        if is_outermost {
            self.0.to.borrow_mut().arrangements = None;
        }
        self.0
            .add("byRoom", vec![("wide", wide), ("narrow", narrow)]);
    }
}

/// Writes a drawing with what the screen shows; answers the ids of that.
pub(crate) fn written(to: Drawing, screen: &dyn AnyScreen) -> (Drawing, Vec<String>) {
    let known = Rc::clone(&to.known);
    let to = Rc::new(RefCell::new(to));
    let ids = screen.draw(Parts::new(&to, String::new(), false)).ids();
    // An author may have kept a part, which then writes into this one.
    (to.replace(Drawing::new(&known)), ids)
}
