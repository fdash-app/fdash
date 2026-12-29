//! What a plugin of fdash in Rust is written with: the host's interfaces, a trait for each interface a plugin offers and
//! what every plugin would otherwise write itself. The README has an example.
//!
//! While a call of a plugin waits, fdash may make others, so no borrow of shared state may live across an `.await`.

// The samples name it as a plugin does.
#[cfg(test)]
extern crate self as fdash_plugin_sdk;

#[doc(hidden)]
pub mod bindings;
mod errors;
mod export;
mod open_file;
mod paging;
mod plan;
mod plugin;
mod streams;
mod text;

pub mod edits;
pub mod files;
pub mod outputs;
pub mod screen;

pub use bindings::host::fdash::plugin::files::TextEncoding;
use bindings::host::fdash::plugin::screen as ui;
pub use bindings::host::fdash::plugin::{http, job, kv, log, settings, types};
pub use errors::failure;
pub use open_file::OpenFile;
pub use paging::page;
pub use plan::{SubmittedPlan, submit_plan};
pub use plugin::{PLUGIN_API_VERSION, Plugin, offered};
pub use streams::{Incoming, Outgoing};
pub use text::{
    Lines, NumberedLine, OpensText, OwnText, ReadAs, Text, TextSource, encoding_name, encodings,
    open_text,
};
pub use wit_bindgen::spawn_local;

macro_rules! guest_interfaces {
    ($($(#[$doc:meta])* $module:ident as $name:ident;)*) => {$(
        $(#[$doc])*
        pub mod $module {
            pub use crate::bindings::$module::exports::fdash::plugin::$module::*;
            pub use crate::bindings::$module::exports::fdash::plugin::$module::Guest as $name;
        }
    )*};
}

guest_interfaces! {
    /// Offered by every plugin, through [`Plugin`].
    lifecycle as Lifecycle;
    /// Handlers of the manifest's `contributes.commands`: short, they answer with an action.
    commands as Commands;
    /// Values of the manifest's `contributes.columns`.
    columns as Columns;
    /// Long work in a job.
    tasks as Tasks;
    /// Files opened as read-only folders.
    vfs as Vfs;
    /// The manifest's `contributes.operations`: steps of a plan, in a job.
    operations as Operations;
    /// Smaller pictures of files.
    renditions as Renditions;
    /// Screens that fdash draws: `screen::run::<MyScreen>(call, request)`, see [`screen`].
    screens as Screens;
}
