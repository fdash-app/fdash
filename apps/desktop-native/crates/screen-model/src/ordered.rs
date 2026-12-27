//! A map that keeps the order in which its keys came, as what is told or drawn follows it.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

#[derive(Debug, Clone)]
pub struct Ordered<K, V> {
    by_turn: BTreeMap<u64, (K, V)>,
    turns: HashMap<K, u64>,
    next: u64,
}

impl<K: Clone + Eq + Hash, V> Ordered<K, V> {
    pub fn len(&self) -> usize {
        self.turns.len()
    }

    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        let turn = self.turns.get(key)?;
        self.by_turn.get(turn).map(|(_, value)| value)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let turn = self.turns.get(key)?;
        self.by_turn.get_mut(turn).map(|(_, value)| value)
    }

    pub fn contains(&self, key: &K) -> bool {
        self.turns.contains_key(key)
    }

    /// A key that is there already keeps its place.
    pub fn set(&mut self, key: K, value: V) {
        let next = self.next;
        let turn = *self.turns.entry(key.clone()).or_insert(next);
        self.next = self.next.max(turn + 1);
        self.by_turn.insert(turn, (key, value));
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let turn = self.turns.remove(key)?;
        self.by_turn.remove(&turn).map(|(_, value)| value)
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&K, &V)> {
        self.by_turn.values().map(|(key, value)| (key, value))
    }

    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &K> {
        self.iter().map(|(key, _)| key)
    }

    pub fn values(&self) -> impl DoubleEndedIterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }

    pub fn retain(&mut self, mut stays: impl FnMut(&K, &V) -> bool) {
        let gone: Vec<K> = self
            .iter()
            .filter(|(key, value)| !stays(key, value))
            .map(|(key, _)| key.clone())
            .collect();
        for key in &gone {
            self.remove(key);
        }
    }
}

impl<K, V> Default for Ordered<K, V> {
    fn default() -> Self {
        Self {
            by_turn: BTreeMap::new(),
            turns: HashMap::new(),
            next: 0,
        }
    }
}

impl<K: Clone + Eq + Hash, V> FromIterator<(K, V)> for Ordered<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        let mut map = Self::default();
        for (key, value) in entries {
            map.set(key, value);
        }
        map
    }
}
