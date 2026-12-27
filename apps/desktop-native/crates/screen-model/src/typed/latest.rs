//! Values of which only the newest counts: a text that is typed, the row under the cursor, the rows in view. While one
//! waits for its answer the next is held back, so a slow plugin is never flooded and what is on the way stays little.

use std::hash::Hash;

use crate::ordered::Ordered;

#[derive(Debug, Clone)]
struct Flight<V> {
    n: u64,
    held: Option<V>,
}

#[derive(Debug, Clone)]
pub struct Latest<K, V> {
    flights: Ordered<K, Flight<V>>,
}

impl<K: Clone + Eq + Hash, V> Latest<K, V> {
    /// Answers the value when it should go now; otherwise it is held back.
    pub fn offer(&mut self, key: &K, value: V) -> Option<V> {
        match self.flights.get_mut(key) {
            Some(flight) => {
                flight.held = Some(value);
                None
            }
            None => Some(value),
        }
    }

    /// The value of `key` went out with the message `n`.
    pub fn sent(&mut self, key: K, n: u64) {
        self.flights.set(key, Flight { n, held: None });
    }

    /// Whether something newer than the plugin knows with `answers` is on the way or held back.
    pub fn is_ahead(&self, key: &K, answers: u64) -> bool {
        let flight = self.flights.get(key);
        flight.is_some_and(|flight| flight.n > answers || flight.held.is_some())
    }

    /// Whether anything waits for its answer.
    pub fn is_busy(&self) -> bool {
        !self.flights.is_empty()
    }

    pub fn is_waiting(&self, key: &K) -> bool {
        self.flights.contains(key)
    }

    /// Whether something is held back, which the plugin has not heard of.
    pub fn is_held(&self, key: &K) -> bool {
        self.flights.get(key).is_some_and(|one| one.held.is_some())
    }

    /// The plugin knows of all messages up to `answers`: the held values that go now.
    pub fn answered(&mut self, answers: u64) -> Vec<(K, V)> {
        self.take(|flight| flight.n <= answers)
    }

    /// The held values, to go before something that builds on them.
    pub fn flush(&mut self) -> Vec<(K, V)> {
        self.take(|flight| flight.held.is_some())
    }

    pub fn forget(&mut self, key: &K) {
        self.flights.remove(key);
    }

    fn take(&mut self, is_due: impl Fn(&Flight<V>) -> bool) -> Vec<(K, V)> {
        let due = self.flights.iter().filter(|(_, flight)| is_due(flight));
        let keys: Vec<K> = due.map(|(key, _)| key.clone()).collect();
        let held = keys.into_iter().filter_map(|key| {
            let value = self.flights.remove(&key)?.held?;
            Some((key, value))
        });
        held.collect()
    }
}

impl<K, V> Default for Latest<K, V> {
    fn default() -> Self {
        Self {
            flights: Ordered::default(),
        }
    }
}
