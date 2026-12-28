//! What the plugin gets back when a screen is opened again: read when it opens, and told when it is another one.
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::size::size_of;
use crate::screen::error::{Error, Result};
use crate::screen::limits::KEPT_BYTES;

/// `saved_state` of a tab, or what is remembered of a screen.
pub(crate) struct Kept {
    what: &'static str,
    before: Value,
    /// As it was told last, or read.
    now: Value,
}

impl Kept {
    pub fn new(what: &'static str, before: Value) -> Self {
        Self {
            what,
            before,
            now: Value::Null,
        }
    }

    /// The beginning with what was kept laid over it. Each field is read by itself: one that does not fit any more, as an older version
    /// of the plugin kept it, stays as it begins, and one that is not known is passed over.
    pub fn read<T: Default + Serialize + DeserializeOwned>(&mut self) -> Result<T> {
        let mut value = T::default();
        let mut all = serde_json::to_value(&value)?;
        match &self.before {
            Value::Object(before) => {
                for (name, one) in before {
                    let mut next = all.clone();
                    let Some(place) = next.as_object_mut().and_then(|next| next.get_mut(name))
                    else {
                        continue;
                    };
                    *place = one.clone();
                    if let Ok(read) = serde_json::from_value::<T>(next) {
                        value = read;
                        all = serde_json::to_value(&value)?;
                    }
                }
            }
            Value::Null => {}
            before => {
                if let Ok(read) = serde_json::from_value::<T>(before.clone()) {
                    value = read;
                    all = serde_json::to_value(&value)?;
                }
            }
        }
        self.now = all;
        Ok(value)
    }

    /// What to tell when it is another one than before.
    pub fn changed(&mut self, now: Value) -> Result<Option<Value>> {
        if now == self.now {
            return Ok(None);
        }
        if size_of(&now) > KEPT_BYTES {
            let what = self.what;
            return Err(Error::new(format!(
                "{what} has more than {KEPT_BYTES} bytes"
            )));
        }
        self.now = now.clone();
        Ok(Some(now))
    }

    /// Only the fields that are others than before.
    pub fn changed_fields(&mut self, now: Value) -> Result<Option<Map<String, Value>>> {
        let before = std::mem::take(&mut self.now);
        self.now = before.clone();
        let Some(Value::Object(now)) = self.changed(now)? else {
            return Ok(None);
        };
        let mut changed = Map::new();
        for (name, value) in now {
            if before.get(&name) != Some(&value) {
                changed.insert(name, value);
            }
        }
        Ok(Some(changed))
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;
    use crate::screen::State;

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
        assert_eq!(kept.changed(json!(look)), Ok(None));
    }

    #[test]
    fn tells_only_the_fields_that_changed() {
        let mut kept = Kept::new("It", Value::Null);
        let look: Look = kept.read().unwrap();
        look.wrap.set(false);
        let changed = kept.changed_fields(json!(look)).unwrap();
        assert_eq!(json!(changed), json!({ "wrap": false }));
        assert_eq!(kept.changed_fields(json!(look)), Ok(None));
    }

    #[test]
    fn refuses_what_is_too_large() {
        let mut kept = Kept::new("The saved state of a screen", Value::Null);
        let problem = kept.changed("x".repeat(20_000).into()).unwrap_err();
        assert_eq!(
            problem.message(),
            "The saved state of a screen has more than 16384 bytes"
        );
    }
}
