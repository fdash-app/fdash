//! Serves what plugin code asks of the core.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use fdash_application::plugins::{
    PluginStoreAccess, PluginStoreCaller, PluginStoreRequest, StoreScope,
};
use fdash_application::ports::ByteSource;
use fdash_contracts::Wire as _;
use fdash_contracts::plugin_runtime::{
    ErrorCode, FileRef, FilesReadFileParams, KvScope, PluginError, ScreenNextParams, TextBytes,
    TextEncoding,
};
use fdash_domain::PluginId;
use fdash_json::Json;
use tokio::time::timeout;

use super::screen_files::RunningScreen;
use super::{Imports, PluginProcess, Shared};
use crate::plugins::host_calls::HostCall;
use crate::plugins::mapping::to_runtime_error;
use crate::plugins::runtime_peer::runtime_error;
use crate::plugins::stream_bytes::pump;
use crate::plugins::text_bytes::{decoded, from_runtime_encoding, to_runtime_encoding};

/// The host imports a job serves to the plugin code in its sandbox. The job worker blocks, so each
/// request is served on a thread of its own.
pub trait HostImports: fmt::Debug + Send + Sync {
    /// Answers a request of `plugin`; `unsupported` for one that the job does not serve.
    fn serve(&self, plugin: &PluginProcess, call: HostCall) -> Result<Json, PluginError>;

    /// Hears a notification (`job.progress`), in the order sent. It must not wait.
    fn hear(&self, call: HostCall);
}

pub(super) fn unsupported(method: &str) -> PluginError {
    let message = format!("'{method}' is not available here");
    runtime_error(ErrorCode::Unsupported, message)
}

pub(super) async fn serve(shared: Arc<Shared>, call: HostCall) -> Result<Json, PluginError> {
    if let HostCall::FilesReadFile(read) = &call
        && let FileRef::Given(mount) = &read.file
    {
        return read_given(&shared, mount.val, read).await;
    }
    if let HostCall::FilesReadText(read) = &call
        && let FileRef::Given(mount) = &read.file
    {
        return read_given_text(&shared, mount.val, read.encoding).await;
    }
    if let HostCall::ScreenNext(next) = &call {
        return next_messages(&shared, next).await;
    }
    if call.method().starts_with("files.")
        && let Some(screen) = call.acts_for().and_then(|id| screen_of(&shared, id))
    {
        return screen.serve_files(&*shared.process, call).await;
    }
    match &shared.imports {
        Imports::Store(store) => serve_store(&shared, &**store, call).await,
        Imports::Job(imports) => {
            let imports = Arc::clone(imports);
            let plugin = PluginProcess(Arc::clone(&shared));
            let served = tokio::task::spawn_blocking(move || imports.serve(&plugin, call)).await;
            // A panic in the job's code fails the one call.
            served.unwrap_or_else(|error| Err(runtime_error(ErrorCode::IoError, error.to_string())))
        }
    }
}

async fn serve_store(
    shared: &Shared,
    store: &dyn PluginStoreAccess,
    call: HostCall,
) -> Result<Json, PluginError> {
    let method = call.method();
    // Whoever changes settings by what the user does has a screen; other calls only answer.
    let is_change = matches!(call, HostCall::SettingsSet(_));
    let is_screen = |id: &u64| shared.state().screens.contains_key(id);
    if is_change && !call.acts_for().as_ref().is_some_and(is_screen) {
        let message = "Settings are saved by an open screen";
        return Err(runtime_error(ErrorCode::Unsupported, message));
    }
    let caller = call
        .acts_for()
        .and_then(|id| shared.state().callers.get(&id).cloned());
    let request = store_request(call).ok_or_else(|| unsupported(method))?;
    let caller = caller.ok_or_else(|| {
        let message = "The call this request acts for is not running";
        runtime_error(ErrorCode::InvalidInput, message)
    })?;
    let plugin_id = PluginId::parse(&shared.plugin_id).map_err(|error| to_runtime_error(&error))?;
    let caller = PluginStoreCaller {
        plugin_id,
        identity: caller.identity,
        device: caller.device,
    };
    let answer = store.handle(&caller, request).await;
    let answer = answer.map_err(|error| to_runtime_error(&error))?;
    Ok(answer.unwrap_or(Json::Null))
}

/// The `kv` and `settings` imports as plugin store requests; `None` for others.
fn store_request(call: HostCall) -> Option<PluginStoreRequest> {
    let scope = |scope| match scope {
        KvScope::Global => StoreScope::Global,
        KvScope::User => StoreScope::User,
    };
    Some(match call {
        HostCall::KvGet(get) => PluginStoreRequest::KvGet {
            scope: scope(get.scope),
            key: get.key,
        },
        HostCall::KvSet(set) => PluginStoreRequest::KvSet {
            scope: scope(set.scope),
            key: set.key,
            value: set.value,
        },
        HostCall::KvDelete(delete) => PluginStoreRequest::KvDelete {
            scope: scope(delete.scope),
            key: delete.key,
        },
        HostCall::KvList(list) => PluginStoreRequest::KvList {
            scope: scope(list.scope),
            prefix: list.prefix,
        },
        HostCall::SettingsGet(_) => PluginStoreRequest::SettingsGet,
        HostCall::SettingsSet(set) => PluginStoreRequest::SettingsSet { values: set.values },
        _ => return None,
    })
}

fn screen_of(shared: &Shared, call: u64) -> Option<Arc<RunningScreen>> {
    shared.state().screens.get(&call).cloned()
}

/// The messages of a screen, as the answer to its running call.
async fn next_messages(shared: &Shared, next: &ScreenNextParams) -> Result<Json, PluginError> {
    let screen = screen_of(shared, next.call);
    let closed = || runtime_error(ErrorCode::Cancelled, "The screen is closed".to_owned());
    let screen = screen.ok_or_else(closed)?;
    let link = &screen.link;
    let messages = match next.wait_ms {
        Some(wait) => timeout(Duration::from_millis(wait), link.next())
            .await
            .unwrap_or_else(|_| Some(Vec::new())),
        None => link.next().await,
    };
    messages.map(Json::List).ok_or_else(closed)
}

/// A range of the file that the core gave as `mount` (the source of an open mount or of a rendition), on a new stream
/// toward the plugin.
async fn read_given(
    shared: &Shared,
    mount: u64,
    read: &FilesReadFileParams,
) -> Result<Json, PluginError> {
    let (offset, length) = (read.offset.unwrap_or(0), read.length.unwrap_or(u64::MAX));
    let bytes = given_bytes(shared, mount, offset, length).await?;
    Ok(sent(shared, bytes).into())
}

/// The text of such a file.
async fn read_given_text(
    shared: &Shared,
    mount: u64,
    chosen: Option<TextEncoding>,
) -> Result<Json, PluginError> {
    let bytes = given_bytes(shared, mount, 0, u64::MAX).await?;
    let decoded = decoded(bytes, chosen.map(from_runtime_encoding)).await;
    let (encoding, text) = decoded.map_err(|error| to_runtime_error(&error))?;
    let answer = TextBytes {
        encoding: to_runtime_encoding(encoding),
        utf8: sent(shared, text).into(),
    };
    Ok(answer.to_json())
}

async fn given_bytes(
    shared: &Shared,
    mount: u64,
    offset: u64,
    length: u64,
) -> Result<ByteSource, PluginError> {
    let source = shared.state().mounts.get(&mount).cloned();
    let source = source.ok_or_else(|| {
        let message = "This mount is not open in this process";
        runtime_error(ErrorCode::NotFound, message)
    })?;
    let bytes = source.read(offset, length).await;
    bytes.map_err(|error| to_runtime_error(&error))
}

/// Sends bytes to the plugin while it goes on, and answers the number of their stream.
fn sent(shared: &Shared, bytes: ByteSource) -> u32 {
    let stream = shared.process.open_stream();
    let id = stream.id();
    tokio::spawn(pump(bytes, stream));
    id
}
