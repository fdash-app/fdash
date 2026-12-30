//! The samples as a plugin: one component with all their screens, which any plugin id can have.
mod contacts;
mod draft;
mod duplicates;
mod facts;
mod greeting;
mod hard_cases;
mod health;
mod importer;
mod loose_parts;
mod picture_size;
mod reader;
mod remarks;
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
        let name = request.screen_id.split_once('.').map(|(_, name)| name);
        match name.unwrap_or_default() {
            "contacts" => run::<contacts::Contacts>(call, request).await,
            "draft" => run::<draft::Draft>(call, request).await,
            "duplicates" => run::<duplicates::Duplicates>(call, request).await,
            "facts" => run::<facts::Facts>(call, request).await,
            "greeting" => run::<greeting::Greeting>(call, request).await,
            "hard-cases" => run::<hard_cases::HardCases>(call, request).await,
            "health" => run::<health::Health>(call, request).await,
            "loose-parts" => run::<loose_parts::LooseParts>(call, request).await,
            "importer" => run::<importer::Importer>(call, request).await,
            "picture-size" => run::<picture_size::PictureSize>(call, request).await,
            "remarks" => run::<remarks::Remarks>(call, request).await,
            "reader" => run::<reader::Reader>(call, request).await,
            "rename" => run::<rename::Rename>(call, request).await,
            "shelf" => run::<shelf::Shelf>(call, request).await,
            "shortcuts" => run::<shortcuts::Pages>(call, request).await,
            "tags" => run::<tags::Tags>(call, request).await,
            _ => Err(failure(
                ErrorCode::Unsupported,
                format!("Unknown screen '{}'", request.screen_id),
            )),
        }
    }
}

fdash_plugin_sdk::export!(Samples: screens);
