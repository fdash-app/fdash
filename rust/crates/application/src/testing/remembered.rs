//! What screens remember, in memory.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use fdash_domain::{DomainError, UserId};
use fdash_json::{Json, JsonObject};

use super::recording::lock;
use crate::ports::{RememberedPlace, RememberedStore};

/// Keyed like the table `plugin_remembered`.
#[derive(Debug, Default)]
pub struct InMemoryRememberedStore(Mutex<HashMap<RememberedPlace, JsonObject>>);

#[async_trait]
impl RememberedStore for InMemoryRememberedStore {
    async fn get(&self, place: &RememberedPlace) -> Result<JsonObject, DomainError> {
        Ok(lock(&self.0).get(place).cloned().unwrap_or_default())
    }

    async fn merge(
        &self,
        place: &RememberedPlace,
        changes: JsonObject,
        max_bytes: usize,
    ) -> Result<bool, DomainError> {
        let mut places = lock(&self.0);
        let size = |values: &JsonObject| Json::Object(values.clone()).to_text().len();
        let before = places.get(place).cloned().unwrap_or_default();
        let old = size(&before);
        let merged: JsonObject = before.into_iter().chain(changes).collect();
        let new = size(&merged);
        if new > max_bytes && new > old {
            return Ok(false);
        }
        places.insert(place.clone(), merged);
        Ok(true)
    }

    async fn forget(&self, place: &RememberedPlace) -> Result<(), DomainError> {
        lock(&self.0).remove(place);
        Ok(())
    }

    async fn list(
        &self,
        plugin_id: &str,
        owner: &UserId,
    ) -> Result<Vec<RememberedPlace>, DomainError> {
        let places = lock(&self.0);
        let own = |place: &&RememberedPlace| place.plugin_id == plugin_id && place.owner == *owner;
        let mut places: Vec<_> = places.keys().filter(own).cloned().collect();
        places.sort_by_key(|place| (place.screen_id.clone(), place.device.is_some()));
        Ok(places)
    }

    async fn forget_all(&self, plugin_id: &str, owner: &UserId) -> Result<(), DomainError> {
        lock(&self.0).retain(|place, _| place.plugin_id != plugin_id || place.owner != *owner);
        Ok(())
    }

    async fn delete_plugin(&self, plugin_id: &str) -> Result<(), DomainError> {
        lock(&self.0).retain(|place, _| place.plugin_id != plugin_id);
        Ok(())
    }
}
