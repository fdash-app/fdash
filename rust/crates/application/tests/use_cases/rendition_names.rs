//! Which names may have a rendition: the cases that `mayHaveRendition` of `web-core` answers too.

use fdash_application::plugins::{ManifestFileType, ManifestIcon, ManifestRendition};
use fdash_application::testing::{FixedAccessPolicy, TestCore, test_manifest, test_path};
use fdash_application::use_cases::{FileHintRequest, RenditionHint};
use fdash_json::Json;

use super::plugin_core::{PluginCore, builtin};

const CASES: &str = include_str!("../../../../vectors/rendition-names.json");

fn field<'a>(json: &'a Json, name: &str) -> &'a Json {
    json.as_object().unwrap().get(name).unwrap()
}

fn items(json: &Json) -> &[Json] {
    match json {
        Json::List(items) => items,
        other => panic!("not a list: {other:?}"),
    }
}

fn text(json: &Json) -> String {
    json.as_text().unwrap().to_string_lossy().into_owned()
}

fn texts(json: &Json) -> Vec<String> {
    items(json).iter().map(text).collect()
}

fn file_type(json: &Json) -> ManifestFileType {
    let id = text(field(json, "id"));
    ManifestFileType {
        title: id.as_str().into(),
        id,
        extensions: texts(field(json, "extensions")),
        mime_types: texts(field(json, "mimeTypes")),
        icon: ManifestIcon {
            file: "i.svg".to_owned(),
            svg: Some("<svg/>".to_owned()),
        },
        badge: None,
        content: Vec::new(),
    }
}

#[test]
fn a_name_may_have_a_rendition_by_its_extension_or_any_type_that_claims_it() {
    let cases = Json::parse(CASES).unwrap();
    let mut types = test_manifest("file-types");
    types.contributes.file_types = items(field(&cases, "fileTypes"))
        .iter()
        .map(file_type)
        .collect();
    let role = field(&cases, "renditions");
    let mut thumbnails = test_manifest("thumbs");
    thumbnails.capabilities.uses = vec!["renditions".to_owned()];
    thumbnails.contributes.renditions = vec![ManifestRendition {
        id: "image".to_owned(),
        file_types: texts(field(role, "fileTypes")),
        extensions: texts(field(role, "extensions")),
    }];
    let names: Vec<_> = items(field(&cases, "names")).iter().map(items).collect();
    let core = TestCore::new(FixedAccessPolicy::allow());
    for case in &names {
        core.media
            .seed_file(&format!("/{}", text(&case[0])), "content");
    }
    let test = PluginCore::with(core, [builtin(types), builtin(thumbnails)], |_| {});
    for case in names {
        let name = text(&case[0]);
        let asked = FileHintRequest {
            path: test_path(&format!("/media/{name}")),
            probe: false,
            any_type: false,
            rendition: true,
            facts: false,
        };
        let hints = &test.use_cases.get_file_hints;
        let answer = test
            .run(hints.execute(&test.owner, &[asked], 128.0))
            .unwrap();
        let has = answer[0].rendition != Some(RenditionHint::None);
        assert_eq!(Json::Bool(has), case[1], "{name}");
    }
}
