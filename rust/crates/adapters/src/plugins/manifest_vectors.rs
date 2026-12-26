//! The core and the SDK of plugins find the same wrong with a manifest. The answers are those of
//! `packages/contracts/src/plugins/manifest-rules.ts`, written by `tooling/rust-codegen`.

#![expect(clippy::disallowed_methods, reason = "a test reads a file")]

use fdash_application::plugins::{PluginHostOffer, check_manifest};
use fdash_json::Json;

use super::manifest::manifest_from_json;

#[path = "../../../json/tests/vectors/calls.rs"]
mod calls;
#[path = "../../../json/tests/vectors/files.rs"]
mod files;

#[test]
fn the_rules_of_a_manifest_are_those_of_the_contracts() {
    calls::replay("manifest-problems.jsonl", |_, raw| problems(raw.clone()));
}

/// What the core finds, for an fdash that offers all the manifest asks for.
fn problems(raw: Json) -> Json {
    match manifest_from_json(raw) {
        Ok(manifest) => {
            let offer = PluginHostOffer {
                api_versions: vec!["1.0.0".to_owned()],
                capabilities: manifest.capabilities.requires.clone(),
            };
            let problems = check_manifest(&manifest, &offer).into_iter();
            Json::List(problems.map(|problem| problem.as_str().into()).collect())
        }
        Err(error) => {
            let details = error.details.as_ref();
            let issues = details.and_then(|details| details.get("issues"));
            issues.unwrap_or_else(|| panic!("{error:?}")).clone()
        }
    }
}
