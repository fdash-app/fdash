//! What fdash is for a screen under test: a store and settings in memory.
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::future::poll_fn;
use std::rc::Rc;
use std::task::Poll;

use serde_json::{Map, Value};

use super::files::{TestFiles, decoded};
use crate::bindings::host::fdash::plugin::files::FileChange;
use crate::log::LogLevel;
use crate::screen::error::Result;
use crate::screen::host::Fdash;
use crate::screen::work::LocalFuture;
use crate::types::{CallId, Entry, PluginError, VfsPath};
use crate::{Incoming, TextEncoding};

#[derive(Default)]
pub(crate) struct Memory {
    pub kv: BTreeMap<String, Value>,
    pub settings: Map<String, Value>,
    /// Another number after each change of the settings.
    pub settings_version: u64,
    pub updates: Vec<Value>,
    pub log: Vec<String>,
    pub files: TestFiles,
    /// Not 0: how long an answer takes varies, the same way in every run.
    pub random: u32,
    /// Nobody hears how a file is until this is over.
    pub is_slow: bool,
    /// How often somebody asked how a file is.
    pub looks: u32,
}

impl Memory {
    fn turns(&mut self) -> u32 {
        if self.random == 0 {
            return 1;
        }
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        1 + self.random % 4
    }
}

/// A clone has the same store.
#[derive(Clone, Default)]
pub(crate) struct TestHost(pub Rc<RefCell<Memory>>);

/// fdash never answers at once.
pub(crate) async fn turn() {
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
    async fn turns(&self) {
        let turns = self.0.borrow_mut().turns();
        for _ in 0..turns {
            turn().await;
        }
    }

    fn later<T: 'static>(
        &self,
        answer: impl FnOnce(&mut Memory) -> T + 'static,
    ) -> LocalFuture<Result<T>> {
        let host = self.clone();
        Box::pin(async move {
            host.turns().await;
            Ok(answer(&mut host.0.borrow_mut()))
        })
    }
}

impl TestHost {
    pub fn get(&self, key: &str) -> LocalFuture<Result<Option<Value>>> {
        let key = key.to_owned();
        self.later(move |memory| memory.kv.get(&key).cloned())
    }

    pub fn set(&self, key: &str, value: Value) -> LocalFuture<Result> {
        let key = key.to_owned();
        self.later(move |memory| {
            memory.kv.insert(key, value);
        })
    }

    pub fn delete(&self, key: &str) -> LocalFuture<Result> {
        let key = key.to_owned();
        self.later(move |memory| {
            memory.kv.remove(&key);
        })
    }

    pub fn list(&self, prefix: Option<&str>) -> LocalFuture<Result<Vec<String>>> {
        let prefix = prefix.unwrap_or_default().to_owned();
        self.later(move |memory| {
            let keys = memory.kv.keys().filter(|key| key.starts_with(&prefix));
            keys.cloned().collect()
        })
    }

    pub fn settings(&self) -> LocalFuture<Result<Value>> {
        self.later(|memory| memory.settings.clone().into())
    }

    pub fn save_settings(&self, values: Value) -> LocalFuture<Result<Value>> {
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

    pub fn stat(&self, path: VfsPath) -> LocalFuture<Result<Entry, PluginError>> {
        let host = self.clone();
        self.0.borrow_mut().looks += 1;
        Box::pin(async move {
            host.turns().await;
            let is_slow = || host.0.borrow().is_slow;
            poll_fn(|_| match is_slow() {
                true => Poll::Pending,
                false => Poll::Ready(()),
            })
            .await;
            host.0.borrow().files.stat(&path)
        })
    }

    pub fn read_file(
        &self,
        path: VfsPath,
        offset: u64,
        length: Option<u64>,
    ) -> LocalFuture<Result<Bytes, PluginError>> {
        let host = self.clone();
        Box::pin(async move {
            host.turns().await;
            let read = host.0.borrow().files.read(&path, offset, length)?;
            Ok(Bytes::Tried(read.into()))
        })
    }

    pub fn read_text(
        &self,
        path: VfsPath,
        chosen: Option<TextEncoding>,
    ) -> LocalFuture<Result<(TextEncoding, Bytes), PluginError>> {
        let host = self.clone();
        Box::pin(async move {
            host.turns().await;
            let read = host.0.borrow().files.read(&path, 0, None)?;
            let (encoding, text) = decoded(read, chosen)?;
            Ok((encoding, Bytes::Tried(text.into_bytes().into())))
        })
    }

    pub fn changes(&self, paths: Vec<VfsPath>) -> LocalFuture<Result<Vec<FileChange>>> {
        let host = self.clone();
        Box::pin(async move {
            let question = host.0.borrow_mut().files.ask(&paths);
            host.turns().await;
            let news = poll_fn(|context| {
                let files = &mut host.0.borrow_mut().files;
                let news = files.news(&paths, question, context.waker());
                news.map_or(Poll::Pending, Poll::Ready)
            });
            let news = news.await;
            // It is on its way for a while, so another question may have been asked meanwhile.
            host.turns().await;
            Ok(news)
        })
    }

    pub fn log(&self, level: LogLevel, text: &str) {
        let level = match level {
            LogLevel::Debug => "debug",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
        };
        self.0.borrow_mut().log.push(format!("{level} {text}"));
    }

    pub fn update(&self, update: Value) {
        self.0.borrow_mut().updates.push(update);
    }
}

/// The bytes of a file: of fdash itself, or of what stands for it.
pub(crate) enum Bytes {
    Fdash(Incoming),
    Tried(VecDeque<u8>),
}

impl Bytes {
    pub async fn next(&mut self) -> Result<Option<Vec<u8>>, PluginError> {
        match self {
            Self::Fdash(bytes) => bytes.next().await,
            Self::Tried(bytes) => {
                turn().await;
                let piece: Vec<u8> = bytes.drain(..bytes.len().min(1 << 20)).collect();
                Ok(Some(piece).filter(|piece| !piece.is_empty()))
            }
        }
    }

    pub async fn collect(self, length: u64) -> Result<Vec<u8>, PluginError> {
        match self {
            Self::Fdash(bytes) => bytes.collect(length).await,
            Self::Tried(bytes) => Ok(bytes.into()),
        }
    }
}

/// What a session calls where tests are built too: fdash itself, or what stands for it.
#[derive(Clone)]
pub(crate) enum Host {
    Fdash(Fdash),
    Tried(TestHost),
}

impl From<TestHost> for Host {
    fn from(host: TestHost) -> Self {
        Self::Tried(host)
    }
}

impl Host {
    pub fn new(call: CallId) -> Self {
        Self::Fdash(Fdash::new(call))
    }

    pub fn get(&self, key: &str) -> LocalFuture<Result<Option<Value>>> {
        match self {
            Self::Fdash(host) => host.get(key),
            Self::Tried(host) => host.get(key),
        }
    }

    pub fn set(&self, key: &str, value: Value) -> LocalFuture<Result> {
        match self {
            Self::Fdash(host) => host.set(key, value),
            Self::Tried(host) => host.set(key, value),
        }
    }

    pub fn delete(&self, key: &str) -> LocalFuture<Result> {
        match self {
            Self::Fdash(host) => host.delete(key),
            Self::Tried(host) => host.delete(key),
        }
    }

    pub fn list(&self, prefix: Option<&str>) -> LocalFuture<Result<Vec<String>>> {
        match self {
            Self::Fdash(host) => host.list(prefix),
            Self::Tried(host) => host.list(prefix),
        }
    }

    pub fn settings(&self) -> LocalFuture<Result<Value>> {
        match self {
            Self::Fdash(host) => host.settings(),
            Self::Tried(host) => host.settings(),
        }
    }

    pub fn save_settings(&self, values: Value) -> LocalFuture<Result<Value>> {
        match self {
            Self::Fdash(host) => host.save_settings(values),
            Self::Tried(host) => host.save_settings(values),
        }
    }

    pub fn stat(&self, path: VfsPath) -> LocalFuture<Result<Entry, PluginError>> {
        match self {
            Self::Fdash(host) => host.stat(path),
            Self::Tried(host) => host.stat(path),
        }
    }

    pub fn read_file(
        &self,
        path: VfsPath,
        offset: u64,
        length: Option<u64>,
    ) -> LocalFuture<Result<Bytes, PluginError>> {
        match self {
            Self::Fdash(host) => {
                let bytes = host.read_file(path, offset, length);
                Box::pin(async { Ok(Bytes::Fdash(bytes.await?)) })
            }
            Self::Tried(host) => host.read_file(path, offset, length),
        }
    }

    pub fn read_text(
        &self,
        path: VfsPath,
        chosen: Option<TextEncoding>,
    ) -> LocalFuture<Result<(TextEncoding, Bytes), PluginError>> {
        match self {
            Self::Fdash(host) => {
                let text = host.read_text(path, chosen);
                Box::pin(async {
                    let (encoding, utf8) = text.await?;
                    Ok((encoding, Bytes::Fdash(utf8)))
                })
            }
            Self::Tried(host) => host.read_text(path, chosen),
        }
    }

    pub fn changes(&self, paths: Vec<VfsPath>) -> LocalFuture<Result<Vec<FileChange>>> {
        match self {
            Self::Fdash(host) => host.changes(paths),
            Self::Tried(host) => host.changes(paths),
        }
    }

    pub fn log(&self, level: LogLevel, text: &str) {
        match self {
            Self::Fdash(host) => host.log(level, text),
            Self::Tried(host) => host.log(level, text),
        }
    }

    pub fn update(&self, update: Value) {
        match self {
            Self::Fdash(host) => host.update(update),
            Self::Tried(host) => host.update(update),
        }
    }
}
