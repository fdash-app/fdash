//! What fdash keeps for a screen: read when it opens, and told when it is another one.
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::shared::Shared;
use super::size::size_of;
use crate::screen::error::{Error, Result};
use crate::screen::kept_json::Beginnings;
use crate::screen::limits::KEPT_BYTES;
use crate::screen::ui::number;

/// `saved_state` of a tab, or what is remembered of a screen.
pub(crate) struct Kept {
    what: &'static str,
    before: Value,
    /// As fdash has it.
    told: Value,
    /// As it was when fdash did not take it: it is asked again once it is another one.
    refused: Option<Value>,
    /// How fdash is told, once the author has read it: a plugin that keeps nothing does not hold the code.
    pub work: Option<Work>,
    /// Why it cannot be sent as it is now.
    unfit: Option<String>,
    /// Why fdash did not take it. It stands until fdash took it, or it would blink with each change.
    refusal: Option<String>,
    /// What the author got, and how it begins.
    given: Option<(Beginnings, Begins)>,
    /// It begins just now.
    pub is_new: bool,
}

/// The states of a beginning and what fdash would have of it.
type Begins = fn() -> Result<(Beginnings, Value)>;

fn beginning<T: Default + Serialize>() -> Result<(Beginnings, Value)> {
    let value = T::default();
    let states = Beginnings::new(|| serde_json::to_value(&value))?;
    Ok((states, serde_json::to_value(&value)?))
}

#[derive(Clone, Copy)]
pub(crate) struct Work {
    pub tell: fn(&mut Shared, Result<Value>),
    pub refuse: fn(&mut Kept, Changed, &Error),
}

/// What fdash has to be told.
#[derive(Debug, PartialEq)]
pub(crate) struct Changed {
    pub all: Value,
    /// Those of its fields that are others than fdash has them.
    pub fields: Map<String, Value>,
}

impl Kept {
    pub fn new(what: &'static str, before: Value) -> Self {
        Self {
            what,
            before,
            told: Value::Null,
            refused: None,
            work: None,
            unfit: None,
            refusal: None,
            given: None,
            is_new: false,
        }
    }

    /// Why fdash does not have it as it is now.
    pub fn problem(&self) -> Option<&str> {
        self.unfit.as_deref().or(self.refusal.as_deref())
    }

    /// The beginning with what was kept laid over it. Each field is read by itself: one that does not fit any more, as an older version
    /// of the plugin kept it, stays as it begins, and one that is not known is passed over. The states know their beginning still, for
    /// an element that cannot show what was kept.
    pub fn read<T: Default + Serialize + DeserializeOwned>(&mut self) -> Result<T> {
        let mut value = T::default();
        let mut now = serde_json::to_value(&value)?;
        let mut all = in_script(now.clone());
        let beginnings = Beginnings::new(|| serde_json::to_value(&value))?;
        let mut names = vec![];
        let mut take = |next: Value, names: Option<&[&String]>| {
            if let Ok(read) = beginnings.read(next, names) {
                all = in_script(serde_json::to_value(&read)?);
                value = read;
                return Ok::<_, Error>(true);
            }
            Ok(false)
        };
        match &self.before {
            Value::Object(before) => {
                for (name, one) in before {
                    let mut next = now.clone();
                    if let Some(place) = next.as_object_mut().and_then(|next| next.get_mut(name)) {
                        *place = one.clone();
                        names.push(name);
                        match take(next.clone(), Some(&names))? {
                            true => now = next,
                            false => drop(names.pop()),
                        }
                    }
                }
            }
            Value::Null => {}
            before => drop(take(before.clone(), None)?),
        }
        self.told = all;
        Ok(value)
    }

    /// The author got this, whose states begin anew with [`begin_anew`](Self::begin_anew).
    pub fn gives<T: Default + Serialize>(&mut self, value: &T) -> Result {
        let states = Beginnings::new(|| serde_json::to_value(value))?;
        self.given = Some((states, beginning::<T>));
        Ok(())
    }

    /// The first place in what the author got that does not begin anew, as it holds something else than a state.
    pub fn plain(&self) -> Option<String> {
        self.given.as_ref().and_then(|(states, _)| states.plain())
    }

    /// What was kept belonged to something else: the states that the author got are as in the beginning again.
    pub fn begin_anew(&mut self) -> Result {
        let Some((states, begins)) = &self.given else {
            return Ok(());
        };
        let (beginning, told) = begins()?;
        states.begin_as(&beginning);
        self.told = in_script(told);
        self.before = Value::Null;
        self.refused = None;
        self.unfit = None;
        self.refusal = None;
        self.is_new = true;
        Ok(())
    }

    /// `now`: what the screen would save right after it began anew. Whether that is the beginning; otherwise it is about something else and
    /// not told.
    pub fn is_beginning(&mut self, now: Value) -> bool {
        self.is_new = false;
        let now = in_script(now);
        let is_beginning = now == self.told;
        self.told = now;
        is_beginning
    }

    /// What to tell fdash now; nothing when it has all, or does not take it (`problem`).
    pub fn changed(&mut self, now: Result<Value>) -> Option<Changed> {
        let now = match now {
            Ok(now) => in_script(now),
            Err(error) => {
                self.unfit = Some(error.message().to_owned());
                return None;
            }
        };
        self.unfit = None;
        if self.refused.as_ref() == Some(&now) {
            return None;
        }
        self.refused = None;
        if now == self.told {
            return None;
        }
        if size_of(&now) > KEPT_BYTES {
            let what = self.what;
            self.unfit = Some(format!("{what} has more than {KEPT_BYTES} bytes"));
            return None;
        }
        let mut fields = Map::new();
        for (name, value) in now.as_object().into_iter().flatten() {
            if self.told.get(name) != Some(value) {
                fields.insert(name.clone(), value.clone());
            }
        }
        self.told = now.clone();
        Some(Changed { all: now, fields })
    }

    /// fdash took what `changed` answered.
    pub fn accept(&mut self) {
        self.refusal = None;
    }

    /// fdash did not take what `changed` answered.
    pub fn refuse(&mut self, changed: Changed, problem: &Error) {
        let mut told = Map::new();
        if let Value::Object(before) = self.told.take() {
            // Without `remove`, which is 8 KB in every plugin.
            for (name, value) in before {
                if changed.fields.get(&name) != Some(&value) {
                    told.insert(name, value);
                }
            }
        }
        self.told = told.into();
        self.refused = Some(changed.all);
        self.refusal = Some(problem.message().to_owned());
    }
}

/// With numbers as JavaScript writes them: 25, not 25.0. fdash compares and shows them so.
fn in_script(mut value: Value) -> Value {
    fn put_right(value: &mut Value) {
        match value {
            Value::Number(one) if one.is_f64() => {
                *value = one.as_f64().map_or(Value::Null, number);
            }
            Value::Array(all) => all.iter_mut().for_each(put_right),
            Value::Object(all) => all.values_mut().for_each(put_right),
            _ => {}
        }
    }
    put_right(&mut value);
    value
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;
    use crate::screen::State;
    use crate::screen::kept_json::keeping;

    #[derive(Serialize, Deserialize)]
    struct Look {
        wrap: State<bool>,
        size: State<u32>,
    }

    impl Default for Look {
        fn default() -> Self {
            Self {
                wrap: State::new(true),
                size: State::new(14),
            }
        }
    }

    #[test]
    fn a_field_that_does_not_fit_stays_as_it_begins() {
        let mut kept = Kept::new(
            "It",
            json!({ "wrap": "often", "size": 20, "gone": 1, "more": {} }),
        );
        let look: Look = kept.read().unwrap();
        assert!(look.wrap.get());
        assert_eq!(look.size.get(), 20);
        assert_eq!(kept.changed(Ok(json!(look))), None);
    }

    #[test]
    fn a_kept_value_that_cannot_be_shown_stays_kept_until_the_state_is_set() {
        let read = || {
            let mut kept = Kept::new("It", json!({ "wrap": false, "size": 20 }));
            kept.read::<Look>().unwrap()
        };
        let look = read();
        assert!(!look.size.put_right(|size| *size == 20));
        let look = read();
        assert!(look.size.put_right(|size| *size < 20));
        assert_eq!((look.size.get(), look.wrap.get()), (14, false));
        assert_eq!(
            keeping(|| json!(look)),
            json!({ "wrap": false, "size": 20 })
        );
        assert_eq!(json!(look), json!({ "wrap": false, "size": 14 }));
        assert!(!look.size.put_right(|size| *size < 20));
        assert!(look.size.put_right(|size| *size == 20));
        assert_eq!(look.size.get(), 20);
        look.size.set(30);
        assert!(!look.size.put_right(|_| false));
        assert_eq!(look.size.get(), 30);
    }

    #[test]
    fn an_emptied_value_stays_empty() {
        #[derive(Serialize, Deserialize)]
        struct Book {
            year: State<Option<u32>>,
        }
        impl Default for Book {
            fn default() -> Self {
                let year = State::new(Some(1965));
                Self { year }
            }
        }
        let mut kept = Kept::new("It", json!({ "year": null }));
        assert_eq!(kept.read::<Book>().unwrap().year.get(), None);
    }

    #[test]
    fn tells_only_the_fields_that_changed() {
        let mut kept = Kept::new("It", Value::Null);
        let look: Look = kept.read().unwrap();
        look.wrap.set(false);
        let changed = kept.changed(Ok(json!(look))).unwrap();
        assert_eq!(json!(changed.fields), json!({ "wrap": false }));
        assert_eq!(changed.all, json!({ "wrap": false, "size": 14 }));
        assert_eq!(kept.changed(Ok(json!(look))), None);
    }

    #[test]
    fn what_was_refused_goes_again_with_the_next_change() {
        let mut kept = Kept::new("It", Value::Null);
        let look: Look = kept.read().unwrap();
        look.wrap.set(false);
        let changed = kept.changed(Ok(json!(look))).unwrap();
        kept.refuse(changed, &Error::new("There is no room"));
        assert_eq!(kept.changed(Ok(json!(look))), None);
        assert_eq!(kept.problem(), Some("There is no room"));
        look.size.set(15);
        let changed = kept.changed(Ok(json!(look))).unwrap();
        assert_eq!(json!(changed.fields), json!({ "wrap": false, "size": 15 }));
        assert_eq!(kept.problem(), Some("There is no room"));
        kept.accept();
        assert_eq!(kept.problem(), None);
    }

    #[test]
    fn refuses_what_is_too_large() {
        let mut kept = Kept::new("The saved state of a screen", Value::Null);
        kept.read::<Value>().unwrap();
        assert_eq!(kept.changed(Ok("x".repeat(20_000).into())), None);
        assert_eq!(
            kept.problem(),
            Some("The saved state of a screen has more than 16384 bytes")
        );
    }
}
