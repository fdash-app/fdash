//! Things by their name, in the order they came. All of them share one map, so that another kind of thing costs a plugin only its list.
use std::collections::HashMap;

/// Where the thing of each name stands.
#[derive(Clone, Default)]
struct Places(HashMap<String, usize>);

impl Places {
    fn of(&self, name: &str) -> Option<usize> {
        self.0.get(name).copied()
    }

    fn put(&mut self, name: &str, place: usize) {
        self.0.insert(name.to_owned(), place);
    }
}

#[derive(Clone)]
pub(crate) struct ByName<T> {
    places: Places,
    all: Vec<(String, T)>,
}

impl<T> Default for ByName<T> {
    fn default() -> Self {
        Self {
            places: Places::default(),
            all: vec![],
        }
    }
}

impl<T> ByName<T> {
    pub fn get(&self, name: &str) -> Option<&T> {
        self.all.get(self.places.of(name)?).map(|(_, one)| one)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut T> {
        let place = self.places.of(name)?;
        self.all.get_mut(place).map(|(_, one)| one)
    }

    /// In the place of one of this name, else at the end.
    pub fn put(&mut self, name: &str, one: T) {
        match self.get_mut(name) {
            Some(known) => *known = one,
            None => {
                self.places.put(name, self.all.len());
                self.all.push((name.to_owned(), one));
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &T)> {
        self.all.iter().map(|(name, one)| (name.as_str(), one))
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.all.iter_mut().map(|(_, one)| one)
    }

    pub fn keep_only(&mut self, is_kept: impl Fn(&str) -> bool) {
        if self.all.iter().all(|(name, _)| is_kept(name)) {
            return;
        }
        self.all.retain(|(name, _)| is_kept(name));
        self.places = Places::default();
        for (place, (name, _)) in self.all.iter().enumerate() {
            self.places.put(name, place);
        }
    }
}

impl<T: Default> ByName<T> {
    /// The one of this name, as it begins when there is none yet.
    pub fn of(&mut self, name: &str) -> &mut T {
        let place = self.places.of(name).unwrap_or_else(|| {
            self.places.put(name, self.all.len());
            self.all.push((name.to_owned(), T::default()));
            self.all.len() - 1
        });
        #[expect(
            clippy::indexing_slicing,
            reason = "a place in the map is one in the list"
        )]
        &mut self.all[place].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_order_and_finds_each_after_others_are_gone() {
        let mut all = ByName::default();
        for (name, one) in [("b", 1), ("a", 2), ("c", 3)] {
            all.put(name, one);
        }
        all.put("b", 4);
        *all.of("d") += 5;
        all.keep_only(|name| name != "a");
        assert_eq!(
            all.iter().collect::<Vec<_>>(),
            [("b", &4), ("c", &3), ("d", &5)]
        );
        assert_eq!((all.get("a"), all.get("c")), (None, Some(&3)));
    }
}
