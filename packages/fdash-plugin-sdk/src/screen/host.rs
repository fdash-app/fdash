//! fdash itself, for a screen in a component.
use serde_json::Value;

use crate::kv::{self, KvScope};
use crate::log::{self, LogLevel};
use crate::types::{CallId, VfsPath};
use crate::{OpenFile, files, settings, ui};

use super::error::Result;
use super::session::Host;
use super::work::LocalFuture;

/// `0`: the call of the opened screen, which every function of fdash wants to know.
pub(super) struct Fdash(pub CallId);

impl Host for Fdash {
    fn get(&self, key: &str) -> LocalFuture<Result<Option<Value>>> {
        let (call, key) = (self.0, key.to_owned());
        Box::pin(async move {
            let stored = kv::get(call, KvScope::User, key).await?;
            Ok(stored
                .map(|stored| serde_json::from_str(&stored))
                .transpose()?)
        })
    }

    fn set(&self, key: &str, value: Value) -> LocalFuture<Result> {
        let (call, key) = (self.0, key.to_owned());
        Box::pin(async move { Ok(kv::set(call, KvScope::User, key, value.to_string()).await?) })
    }

    fn delete(&self, key: &str) -> LocalFuture<Result> {
        let (call, key) = (self.0, key.to_owned());
        Box::pin(async move { Ok(kv::delete(call, KvScope::User, key).await?) })
    }

    fn list(&self, prefix: Option<&str>) -> LocalFuture<Result<Vec<String>>> {
        let (call, prefix) = (self.0, prefix.map(str::to_owned));
        Box::pin(async move { Ok(kv::list(call, KvScope::User, prefix).await?) })
    }

    fn settings(&self) -> LocalFuture<Result<Value>> {
        let call = self.0;
        Box::pin(async move { Ok(serde_json::from_str(&settings::get(call).await?)?) })
    }

    fn save_settings(&self, values: Value) -> LocalFuture<Result<Value>> {
        let call = self.0;
        Box::pin(async move {
            let now = settings::set(call, values.to_string()).await?;
            Ok(serde_json::from_str(&now)?)
        })
    }

    fn open_file(&self, path: VfsPath) -> LocalFuture<Result<OpenFile>> {
        let call = self.0;
        Box::pin(async move {
            let entry = files::stat(call, path.clone()).await?;
            Ok(OpenFile::at(call, path, &entry)?)
        })
    }

    fn log(&self, level: LogLevel, text: &str) {
        log::write(level, text, None);
    }

    fn update(&self, update: Value) {
        ui::update(self.0, &update.to_string());
    }
}
