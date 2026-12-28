//! What holds a drawing together: the screen itself, and what stands above everything.
use std::any::Any;
use std::rc::Rc;

use serde_json::Value;

use super::{Drawing, ROOT, text};
use crate::screen::definition::Keys;
use crate::screen::wire::object;
use crate::screen::work::AnyWork;

impl Drawing {
    /// The element that holds the screen, which ends a drawing. `shortcuts`: what keys do that belong to no element.
    pub fn finish(&mut self, children: Vec<String>, shortcuts: Vec<Keys>) {
        for (id, element) in std::mem::take(&mut self.again) {
            if self.element(&id) != Some(&element) {
                self.fail(not_alike(&element));
            }
        }
        let mut all = self.top();
        all.extend(children.into_iter().map(Value::from));
        if let Some(label) = self.repeats_what_asks() {
            self.fail(format!(
                "The button '{label}' asks first or is dangerous, so a held key must not repeat it"
            ));
        }
        let named = |keys: &Keys| Value::from(keys.name.as_str());
        let names: Vec<Value> = shortcuts.iter().map(named).collect();
        let repeats = shortcuts.iter().filter(|keys| keys.repeats).map(named);
        let repeats: Vec<Value> = repeats.collect();
        let mut says = vec![("type", "screen".into()), ("children", all.into())];
        if let Some(header) = &self.header {
            says.push(("header", header.as_str().into()));
        }
        if !names.is_empty() {
            says.push(("shortcuts", names.into()));
        }
        if !repeats.is_empty() {
            says.push(("repeats", repeats.into()));
        }
        self.add(ROOT, false, object(says));
        let shortcut = move |state: &mut dyn Any, message: &Value| {
            let name = text(message, "name");
            let own = shortcuts.iter().find(|keys| keys.name == name);
            own.map_or(AnyWork::Nothing, |keys| (keys.run)(state))
        };
        self.listen(ROOT, "shortcut", Rc::new(shortcut));
    }

    /// The label of a button that must not be pressed by a held key.
    fn repeats_what_asks(&self) -> Option<String> {
        let mut all = self.elements().map(|(_, element)| element);
        let button = all.find(|element| {
            let asks = element.get("confirm").is_some() || text(element, "style") == "danger";
            asks && element.get("repeats").is_some()
        });
        button.map(|button| text(button, "label").to_owned())
    }

    /// The same drawing with something above it, for when a newer one could not be made.
    pub fn below(&self, problem: &str) -> Self {
        let mut same = Self {
            parts: self.parts.clone(),
            order: self.order.clone(),
            views: self.views.clone(),
            header: self.header.clone(),
            ..Self::new(&self.known)
        };
        for part in same.parts.values_mut().filter(|part| part.is_banner) {
            part.element = None;
        }
        same.order.retain(|id| !self.is_banner(id));
        let banner = same.banner("problem", problem, false);
        let root = self.element(ROOT);
        let before = root.and_then(|root| root.get("children")?.as_array());
        let before = before.into_iter().flatten().filter(|id| {
            let id = id.as_str().unwrap_or_default();
            !self.is_banner(id)
        });
        let children: Value = [banner].into_iter().chain(before.cloned()).collect();
        same.set(ROOT, super::Written::First, "children", children);
        same
    }

    fn is_banner(&self, id: &str) -> bool {
        self.parts.get(id).is_some_and(|part| part.is_banner)
    }

    /// Until it is over, or until the user puts it away.
    fn top(&mut self) -> Vec<Value> {
        let (problem, failure) = {
            let known = self.known.borrow();
            (known.problem.clone(), known.runs.failure())
        };
        let problem = problem.map(|problem| self.banner("problem", &problem, false));
        let failure = failure.map(|failure| self.banner("failure", &failure, true));
        problem.into_iter().chain(failure).collect()
    }

    fn banner(&mut self, id: &str, text: &str, closes: bool) -> Value {
        let button = format!("{id}.close");
        let mut says = vec![
            ("type", "banner".into()),
            ("tone", "error".into()),
            ("text", text.into()),
        ];
        if closes {
            says.push(("children", vec![button.as_str()].into()));
        }
        self.add(id, false, object(says));
        if closes {
            let close = vec![("type", "button".into()), ("label", "Close".into())];
            self.add(&button, false, object(close));
            let known = Rc::clone(&self.known);
            let close = move |_: &mut dyn Any, _: &Value| {
                known.borrow_mut().runs.forget_failure();
                AnyWork::Nothing
            };
            self.listen(&button, "press", Rc::new(close));
        }
        for id in [id, &button] {
            self.parts.of(id).is_banner = true;
        }
        id.into()
    }
}

fn not_alike(element: &Value) -> String {
    let kind = text(element, "type");
    let names = ["label", "title", "id"].map(|name| text(element, name));
    let name = names.into_iter().find(|name| !name.is_empty());
    let name = name.unwrap_or_default();
    format!(
        "The {kind} '{name}' stands in both arrangements of ui.by_room, but not alike. Write it in one method that \
         both call, or give the two another key"
    )
}
