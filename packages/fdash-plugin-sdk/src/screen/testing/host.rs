//! What fdash is for a screen under test: a store and settings in memory.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::Poll;

use serde_json::{Map, Value};

use crate::OpenFile;
use crate::log::LogLevel;
use crate::screen::error::{Error, Result};
use crate::screen::session::Host;
use crate::screen::work::LocalFuture;
use crate::types::VfsPath;

#[derive(Default)]
pub(crate) struct Memory {
    pub kv: BTreeMap<String, Value>,
    pub settings: Map<String, Value>,
    /// Another number after each change of the settings.
    pub settings_version: u64,
    pub updates: Vec<Value>,
    pub log: Vec<String>,
}

/// A clone has the same store.
#[derive(Clone, Default)]
pub(crate) struct TestHost(pub Rc<RefCell<Memory>>);

/// fdash never answers at once.
async fn turn() {
    let mut is_later = false;
    poll_fn(|context| {
        if std::mem::replace(&mut is_later, true) {
            return Poll::Ready(());
        }
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

impl TestHost {
    fn later<T: 'static>(
        &self,
        answer: impl FnOnce(&mut Memory) -> T + 'static,
    ) -> LocalFuture<Result<T>> {
        let host = self.clone();
        Box::pin(async move {
            turn().await;
            Ok(answer(&mut host.0.borrow_mut()))
        })
    }
}

impl Host for TestHost {
    fn get(&self, key: &str) -> LocalFuture<Result<Option<Value>>> {
        let key = key.to_owned();
        self.later(move |memory| memory.kv.get(&key).cloned())
    }

    fn set(&self, key: &str, value: Value) -> LocalFuture<Result> {
        let key = key.to_owned();
        self.later(move |memory| {
            memory.kv.insert(key, value);
        })
    }

    fn delete(&self, key: &str) -> LocalFuture<Result> {
        let key = key.to_owned();
        self.later(move |memory| {
            memory.kv.remove(&key);
        })
    }

    fn list(&self, prefix: Option<&str>) -> LocalFuture<Result<Vec<String>>> {
        let prefix = prefix.unwrap_or_default().to_owned();
        self.later(move |memory| {
            let keys = memory.kv.keys().filter(|key| key.starts_with(&prefix));
            keys.cloned().collect()
        })
    }

    fn settings(&self) -> LocalFuture<Result<Value>> {
        self.later(|memory| memory.settings.clone().into())
    }

    fn save_settings(&self, values: Value) -> LocalFuture<Result<Value>> {
        self.later(move |memory| {
            for (name, value) in values.as_object().into_iter().flatten() {
                if memory.settings.get(name) != Some(value) {
                    memory.settings.insert(name.clone(), value.clone());
                    memory.settings_version += 1;
                }
            }
            memory.settings.clone().into()
        })
    }

    fn open_file(&self, _path: VfsPath) -> LocalFuture<Result<OpenFile>> {
        Box::pin(async {
            turn().await;
            Err(Error::new("The test harness has no files to read yet"))
        })
    }

    fn log(&self, level: LogLevel, text: &str) {
        let level = match level {
            LogLevel::Debug => "debug",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
        };
        self.0.borrow_mut().log.push(format!("{level} {text}"));
    }

    fn update(&self, update: Value) {
        self.0.borrow_mut().updates.push(update);
    }
}
