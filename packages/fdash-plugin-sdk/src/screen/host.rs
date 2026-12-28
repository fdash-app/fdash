//! What a session needs of the process it runs in. Each call begins at once; what it answers comes later.
use serde_json::Value;

use crate::kv::{self, KvScope};
use crate::log::{self, LogLevel};
use crate::types::{CallId, VfsPath};
use crate::{OpenFile, files, settings, ui};

use super::error::Result;
use super::wire::json_text;
use super::work::LocalFuture;

/// `0`: the call of the opened screen, which every function of fdash wants to know.
#[derive(Clone)]
pub(crate) struct Fdash(CallId);

/// Not behind a trait: every plugin would hold all functions of fdash then, also those it never calls.
#[cfg(not(any(test, feature = "testing")))]
pub(crate) type Host = Fdash;
#[cfg(any(test, feature = "testing"))]
pub(crate) use super::testing::host::Host;

impl Fdash {
    pub fn new(call: CallId) -> Self {
        Self(call)
    }

    pub fn get(&self, key: &str) -> LocalFuture<Result<Option<Value>>> {
        let (call, key) = (self.0, key.to_owned());
        Box::pin(async move {
            let stored = kv::get(call, KvScope::User, key).await?;
            Ok(stored
                .map(|stored| serde_json::from_str(&stored))
                .transpose()?)
        })
    }

    pub fn set(&self, key: &str, value: Value) -> LocalFuture<Result> {
        let (call, key) = (self.0, key.to_owned());
        Box::pin(async move { Ok(kv::set(call, KvScope::User, key, json_text(&value)).await?) })
    }

    pub fn delete(&self, key: &str) -> LocalFuture<Result> {
        let (call, key) = (self.0, key.to_owned());
        Box::pin(async move { Ok(kv::delete(call, KvScope::User, key).await?) })
    }

    pub fn list(&self, prefix: Option<&str>) -> LocalFuture<Result<Vec<String>>> {
        let (call, prefix) = (self.0, prefix.map(str::to_owned));
        Box::pin(async move { Ok(kv::list(call, KvScope::User, prefix).await?) })
    }

    pub fn settings(&self) -> LocalFuture<Result<Value>> {
        let call = self.0;
        Box::pin(async move { Ok(serde_json::from_str(&settings::get(call).await?)?) })
    }

    pub fn save_settings(&self, values: Value) -> LocalFuture<Result<Value>> {
        let call = self.0;
        Box::pin(async move {
            let now = settings::set(call, json_text(&values)).await?;
            Ok(serde_json::from_str(&now)?)
        })
    }

    pub fn open_file(&self, path: VfsPath) -> LocalFuture<Result<OpenFile>> {
        let call = self.0;
        Box::pin(async move {
            let entry = files::stat(call, path.clone()).await?;
            Ok(OpenFile::at(call, path, &entry)?)
        })
    }

    pub fn log(&self, level: LogLevel, text: &str) {
        log::write(level, text, None);
    }

    pub fn update(&self, update: Value) {
        ui::update(self.0, &json_text(&update));
    }
}
