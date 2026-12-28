//! What holds a drawing together: the screen itself, and what stands above everything.
use std::rc::Rc;

use serde_json::{Value, json};

use super::{Drawing, ROOT, text};
use crate::screen::definition::Run;
use crate::screen::work::Work;

impl<S: 'static> Drawing<S> {
    /// The element that holds the screen, which ends a drawing. `shortcuts`: what keys do that belong to no element.
    pub fn finish(&mut self, children: Vec<String>, shortcuts: Vec<(String, Run<S>)>) {
        for (id, element) in std::mem::take(&mut self.again) {
            if self.elements.get(&id) != Some(&element) {
                self.fail(not_alike(&element));
            }
        }
        let mut all = self.top();
        all.extend(children.into_iter().map(Value::from));
        let names: Vec<Value> = shortcuts.iter().map(|(name, _)| json!(name)).collect();
        let written = self.add(ROOT, false, json!({ "type": "screen", "children": all }));
        if !names.is_empty() {
            self.set(ROOT, written, "shortcuts", names.into());
        }
        let shortcut = move |state: &mut S, message: &Value| {
            let name = text(message, "name");
            let own = shortcuts.iter().find(|(known, _)| known == name);
            own.map_or(Work::NOTHING, |(_, run)| run(state))
        };
        self.listen(ROOT, "shortcut", Rc::new(shortcut));
    }

    /// The same drawing with something above it, for when a newer one could not be made.
    pub fn below(&self, problem: &str) -> Self {
        let mut same = Self {
            elements: self.elements.clone(),
            order: self.order.clone(),
            tables: self.tables.clone(),
            listeners: self.listeners.clone(),
            named: self.named.clone(),
            about: self.about.clone(),
            ..Self::new(&self.known)
        };
        same.order.retain(|id| !self.banners.contains(id));
        same.elements.retain(|id, _| !self.banners.contains(id));
        let banner = same.banner("problem", problem, false);
        let root = self.elements.get(ROOT);
        let before = root.and_then(|root| root.get("children")?.as_array());
        let before = before.into_iter().flatten().filter(|id| {
            let id = id.as_str().unwrap_or_default();
            !self.banners.contains(id)
        });
        let children: Value = [banner].into_iter().chain(before.cloned()).collect();
        same.set(ROOT, super::Written::First, "children", children);
        same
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
        let banner = json!({ "type": "banner", "tone": "error", "text": text });
        let written = self.add(id, false, banner);
        if closes {
            self.set(id, written, "children", json!([button]));
            let close = json!({ "type": "button", "label": "Close" });
            self.add(&button, false, close);
            let known = Rc::clone(&self.known);
            let close = move |_: &mut S, _: &Value| {
                known.borrow_mut().runs.forget_failure();
                Work::NOTHING
            };
            self.listen(&button, "press", Rc::new(close));
        }
        self.banners.extend([id.to_owned(), button]);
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
