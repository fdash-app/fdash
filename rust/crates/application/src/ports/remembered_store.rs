//! Port: stores what the screens of plugins remember for a user.

use std::fmt;

use async_trait::async_trait;
use fdash_domain::{DeviceKind, DomainError, UserId};
use fdash_json::{JsonObject, WireText};

/// Whose values these are: one screen of a plugin, for one user on one kind of device. Without `device` a computer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RememberedPlace {
    pub plugin_id: String,
    pub owner: UserId,
    pub screen_id: String,
    pub device: Option<DeviceKind>,
}

/// What one window changed, and all names that its plugin remembers for the screen, changed or not.
#[derive(Debug, Clone, PartialEq)]
pub struct RememberedChange {
    pub values: JsonObject,
    pub names: Vec<WireText>,
}

impl RememberedChange {
    /// The values that are stored next: the changes over those there were. What has a name that the plugin does not
    /// have any more goes, or it would take room for good.
    pub fn over(self, before: JsonObject) -> JsonObject {
        let Self { values, names } = self;
        let all = before.into_iter().chain(values);
        all.filter(|(name, _)| names.contains(name)).collect()
    }
}

/// What screens remember (ADR-0060), apart from the settings and the key-value data of the plugin. Only the server
/// writes it (principle 5).
#[async_trait]
pub trait RememberedStore: fmt::Debug + Send + Sync {
    /// The values by their names; empty when nothing is stored.
    async fn get(&self, place: &RememberedPlace) -> Result<JsonObject, DomainError>;

    /// Puts the change over the values that are stored, in one step, so of two windows each keeps what it changed.
    /// Whether it was written: not when they would grow over `max_bytes` as JSON text.
    async fn merge(
        &self,
        place: &RememberedPlace,
        change: RememberedChange,
        max_bytes: usize,
    ) -> Result<bool, DomainError>;

    /// Forgetting nothing is not an error.
    async fn forget(&self, place: &RememberedPlace) -> Result<(), DomainError>;

    /// The places of a plugin that have something for the user, by screen and then the computer first.
    async fn list(
        &self,
        plugin_id: &str,
        owner: &UserId,
    ) -> Result<Vec<RememberedPlace>, DomainError>;

    /// Forgets all of a plugin's for the user.
    async fn forget_all(&self, plugin_id: &str, owner: &UserId) -> Result<(), DomainError>;

    /// Forgets all of a plugin's for everybody (a removal that deletes its data, brief 8.4).
    async fn delete_plugin(&self, plugin_id: &str) -> Result<(), DomainError>;
}
