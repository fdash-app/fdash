//! Fields that begin with more than a label: numbers, choices and the border between two parts.
use std::rc::Rc;

use serde_json::json;

use super::choice::Choice;
use super::field::{Bound, Chosen, Field, NewField, NewValue};
use super::kinds::{Border, Digits, Pick, Sift, says_of};
use super::numbers::{Number, Range};
use super::parts::Spot;
use super::words::number;
use crate::screen::state::State;

pub(crate) fn number_field<S: 'static, N: Number>(
    spot: Spot<S>,
    label: &str,
) -> NewField<S, Digits<N>> {
    let mut says = json!({ "kind": "number" });
    if let Some(says) = says.as_object_mut() {
        if let Some(min) = Range::of::<N>().min {
            says.insert("min".to_owned(), number(min));
        }
        if N::IS_NEEDED {
            says.insert("required".to_owned(), true.into());
        }
    }
    NewField::new(spot, Digits::new(), label, "textField").saying(says)
}

fn all<T>(choices: impl IntoIterator<Item = impl Into<Choice<T>>>) -> Rc<[Choice<T>]> {
    choices.into_iter().map(Into::into).collect()
}

pub(crate) fn select<S: 'static, T: Chosen>(
    spot: Spot<S>,
    label: &str,
    choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
) -> NewField<S, Pick<T>> {
    let choices = all(choices);
    let says = says_of(&choices);
    NewField::new(spot, Pick(choices), label, "select").saying(says)
}

pub(crate) fn filter<S: 'static, T: Chosen>(
    spot: Spot<S>,
    label: &str,
    choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
) -> NewField<S, Sift<T>> {
    let choices = all(choices);
    let says = says_of(&choices);
    NewField::new(spot, Sift(choices), label, "filter").saying(says)
}

/// Lets the user move the border between the part before it and the part after it. fdash keeps its place as long as the tab is open,
/// unless the plugin does.
pub struct Splitter<S>(NewField<S, Border>);

impl<S: 'static> Splitter<S> {
    pub(crate) fn new(mut spot: Spot<S>) -> Self {
        spot.add("splitter", json!({}));
        Self(NewField::new(spot, Border(()), "", "splitter"))
    }

    /// What it is called for those who do not see it, such as "Width of the shelves"; worth it where a screen has several.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.0.label = label.into();
        self.0.spot.set("label", self.0.label.clone());
        self
    }

    /// What the part before the border has of the two beside it, in percent, 1 to 99. It counts in place of their sizes, and changes
    /// once, when the user lets go.
    pub fn bind(self, state: &State<f64>) -> Field<S, Border, Bound> {
        self.check(*state.borrow());
        self.0.bind(state)
    }

    /// As with [`bind`](Self::bind), and the handler decides.
    pub fn value(self, percent: f64) -> NewValue<S, Border> {
        self.check(percent);
        self.0.show(&percent)
    }

    fn check(&self, percent: f64) {
        if !(1.0..=99.0).contains(&percent) {
            self.0.spot.fail(format!(
                "The value of a splitter is a percentage from 1 to 99, not {percent}"
            ));
        }
    }
}
