//! The samples as a plugin: one component with all their screens.
mod contacts;
mod duplicates;
mod file_end;
mod greeting;
mod hard_cases;
mod importer;
mod rename;
mod shelf;
mod shortcuts;
mod tags;

use fdash_plugin_sdk::screen::run;
use fdash_plugin_sdk::screens::{ScreenRequest, Screens};
use fdash_plugin_sdk::types::{CallInfo, ErrorCode, PluginError};
use fdash_plugin_sdk::{Plugin, failure};

struct Samples;

impl Plugin for Samples {
    const REQUIRES: &'static [&'static str] = &["screens", "kv.user", "files.read"];
}

impl Screens for Samples {
    async fn run(call: CallInfo, request: ScreenRequest) -> Result<(), PluginError> {
        match request.screen_id.as_str() {
            "sample-screens.contacts" => run::<contacts::Contacts>(call, request).await,
            "sample-screens.duplicates" => run::<duplicates::Duplicates>(call, request).await,
            "sample-screens.file-end" => run::<file_end::FileEnd>(call, request).await,
            "sample-screens.greeting" => run::<greeting::Greeting>(call, request).await,
            "sample-screens.hard-cases" => run::<hard_cases::HardCases>(call, request).await,
            "sample-screens.importer" => run::<importer::Importer>(call, request).await,
            "sample-screens.rename" => run::<rename::Rename>(call, request).await,
            "sample-screens.shelf" => run::<shelf::Shelf>(call, request).await,
            "sample-screens.shortcuts" => run::<shortcuts::Pages>(call, request).await,
            "sample-screens.tags" => run::<tags::Tags>(call, request).await,
            other => Err(failure(
                ErrorCode::Unsupported,
                format!("Unknown screen '{other}'"),
            )),
        }
    }
}

fdash_plugin_sdk::export!(Samples: screens);
