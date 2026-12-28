//! The rules of a manifest that a schema cannot state.

use std::collections::{HashMap, HashSet};

use fdash_domain::{CONTENT_PROBE_BYTES, OutputKind, VersionRange, satisfies_range};

use super::api_version::list;
use super::{
    ManifestContentRule, ManifestViewer, PluginContributions, PluginFileAccess, PluginHostOffer,
    PluginManifestInfo, PluginRuntime,
};

/// Rules of a manifest a schema cannot state, checked after parsing (brief 8.2, 8.9, ADR-0020):
/// qualified contribution ids carry the plugin id as prefix and are unique per kind; the range of
/// plugin API versions accepts one this fdash implements for the runtime; the required capabilities are offered; the server entry
/// fits its runtime; a file type names an extension or a MIME type; a page lies in a folder of its own
/// (only page folders and `assets/` are served, brief 8.7); an operation with the download role writes
/// one file and its plugin names `operation.download` (ADR-0033); a content rule is magic or text
/// within the probed bytes, and renditions need server code and the capability `renditions`
/// (ADR-0034); pages need the capability `frame.tab`, and a command opens only a declared page
/// (ADR-0038). Returns every problem found, in a stable order; empty means the plugin can be loaded.
pub fn check_manifest(manifest: &PluginManifestInfo, offer: &PluginHostOffer) -> Vec<String> {
    let mut problems = Vec::new();
    check_ids(manifest, &mut problems);
    check_file_types(manifest, &mut problems);
    check_renditions(manifest, &mut problems);
    check_pages(manifest, &mut problems);
    check_api(manifest, offer, &mut problems);
    check_downloads(manifest, &mut problems);
    let requires = &manifest.capabilities.requires;
    problems.extend(
        missing_capabilities(requires, offer)
            .map(|missing| format!("requires capabilities this fdash does not offer: {missing}")),
    );
    if let Some(server) = &manifest.entry.server {
        let runtime = manifest.entry.runtime;
        let extension = server.rsplit_once('.').map(|(_, extension)| extension);
        if (extension == Some("wasm")) != (runtime == PluginRuntime::Wasm) {
            problems.push(format!(
                "server entry '{server}' does not match runtime '{runtime}'"
            ));
        }
    }
    problems
}

pub fn missing_capability_names<'a>(
    requires: &'a [String],
    offer: &PluginHostOffer,
) -> impl Iterator<Item = &'a str> {
    let missing = requires
        .iter()
        .filter(|name| !offer.capabilities.contains(name));
    missing.map(String::as_str)
}

/// The required capabilities this fdash does not offer, as a list for the owner.
pub(super) fn missing_capabilities(requires: &[String], offer: &PluginHostOffer) -> Option<String> {
    let missing: Vec<_> = missing_capability_names(requires, offer).collect();
    (!missing.is_empty()).then(|| list(&missing))
}

/// The ids of each kind of contribution.
struct Ids<'a> {
    kind: &'static str,
    ids: Vec<&'a str>,
}

macro_rules! ids {
    ($contributes:expr, $kind:literal, $field:ident) => {
        Ids {
            kind: $kind,
            ids: $contributes
                .$field
                .iter()
                .map(|item| item.id.as_str())
                .collect(),
        }
    };
}

fn check_ids(manifest: &PluginManifestInfo, problems: &mut Vec<String>) {
    let contributes = &manifest.contributes;
    let qualified = [
        ids!(contributes, "commands", commands),
        ids!(contributes, "columns", columns),
        ids!(contributes, "forms", forms),
        ids!(contributes, "reports", reports),
        ids!(contributes, "viewers", viewers),
        ids!(contributes, "pages", pages),
        ids!(contributes, "screens", screens),
    ];
    let prefix = format!("{}.", manifest.id);
    for Ids { kind, ids } in &qualified {
        let foreign = ids.iter().filter(|id| !id.starts_with(&prefix));
        problems.extend(foreign.map(|id| format!("{kind} id '{id}' must start with '{prefix}'")));
    }
    let own = [
        ids!(contributes, "fileTypes", file_types),
        ids!(contributes, "vfsProviders", vfs_providers),
        ids!(contributes, "operations", operations),
    ];
    for ids in qualified.iter().chain(&own) {
        check_unique(ids.kind, ids.ids.iter().copied(), problems);
    }
}

fn check_unique<'a>(kind: &str, ids: impl Iterator<Item = &'a str>, problems: &mut Vec<String>) {
    let mut seen = HashSet::new();
    let twice = ids.filter(|id| !seen.insert(*id));
    problems.extend(twice.map(|id| format!("{kind} id '{id}' is declared twice")));
}

fn check_file_types(manifest: &PluginManifestInfo, problems: &mut Vec<String>) {
    let file_types = &manifest.contributes.file_types;
    for file_type in file_types {
        if file_type.extensions.is_empty() && file_type.mime_types.is_empty() {
            let id = &file_type.id;
            problems.push(format!(
                "file type '{id}' needs an extension or a MIME type"
            ));
        }
    }
    for file_type in file_types {
        let rules = file_type.content.iter();
        problems.extend(rules.filter_map(|rule| content_rule_problem(&file_type.id, rule)));
    }
}

/// A content rule is either magic or the text test, and its magic lies in the bytes the probe reads.
fn content_rule_problem(type_id: &str, rule: &ManifestContentRule) -> Option<String> {
    if rule.magic.is_some() == rule.text {
        return Some(format!(
            "a content rule of file type '{type_id}' needs either magic or text, not both or neither"
        ));
    }
    let mut magic = rule.magic.iter().flatten();
    let beyond = magic
        .any(|part| part.offset.saturating_add(part.hex.len().div_ceil(2)) > CONTENT_PROBE_BYTES);
    beyond.then(|| {
        format!(
            "a content rule of file type '{type_id}' reads past the first {CONTENT_PROBE_BYTES} bytes"
        )
    })
}

fn check_renditions(manifest: &PluginManifestInfo, problems: &mut Vec<String>) {
    let contributes = &manifest.contributes;
    if contributes.renditions.is_empty() {
        return;
    }
    if manifest.entry.server.is_none() {
        problems.push("renditions need server code (entry.server)".to_owned());
    }
    if !names_capability(manifest, "renditions") {
        problems.push("renditions are declared without the capability renditions".to_owned());
    }
    let renditions = contributes.renditions.iter();
    check_unique(
        "renditions",
        renditions.map(|rendition| rendition.id.as_str()),
        problems,
    );
}

fn check_pages(manifest: &PluginManifestInfo, problems: &mut Vec<String>) {
    let contributes = &manifest.contributes;
    let viewers = contributes.viewers.iter();
    let own = contributes.pages.iter();
    let pages = viewers
        .filter_map(|viewer| Some((&viewer.id, viewer.page.as_ref()?)))
        .chain(own.map(|page| (&page.id, &page.page)));
    for (id, page) in pages.filter(|(_, page)| !page.contains('/')) {
        problems.push(format!(
            "page '{page}' of '{id}' must be in a folder (such as 'ui/')"
        ));
    }
    for viewer in &contributes.viewers {
        check_viewer(viewer, manifest, problems);
    }
    if !contributes.pages.is_empty() && !names_capability(manifest, "frame.tab") {
        problems.push("pages are declared without the capability frame.tab".to_owned());
    }
    if !contributes.screens.is_empty() && !names_capability(manifest, "screens") {
        problems.push("screens are declared without the capability screens".to_owned());
    }
    check_shortcuts(contributes, problems);
    for command in &contributes.commands {
        if let Some(page) = &command.page
            && !contributes.pages.iter().any(|own| own.id == *page)
            && !contributes.screens.iter().any(|own| own.id == *page)
        {
            let id = &command.id;
            problems.push(format!(
                "command '{id}' opens the page '{page}', which is not declared"
            ));
        }
    }
    for command in &contributes.commands {
        let mut screens = contributes.viewers.iter().map(|viewer| &viewer.screen);
        if let Some(page) = &command.page
            && screens.any(|screen| screen.as_ref() == Some(page))
        {
            let id = &command.id;
            problems.push(format!(
                "command '{id}' opens the screen '{page}', which is a viewer's and needs a file"
            ));
        }
    }
}

/// A viewer shows a page or a screen, and says of it only what goes with that.
fn check_viewer(
    viewer: &ManifestViewer,
    manifest: &PluginManifestInfo,
    problems: &mut Vec<String>,
) {
    let mut say = |problem: String| problems.push(format!("viewer '{}' {problem}", viewer.id));
    let screen = match (&viewer.page, &viewer.screen) {
        (None, Some(screen)) => screen,
        (Some(_), None) => {
            if viewer.mobile.is_none() {
                say("has a page, so it needs mobile".to_owned());
            }
            if viewer.reads.is_some() {
                say("has a page, which reads by itself, so it takes no reads".to_owned());
            }
            return;
        }
        _ => return say("needs either page or screen, not both or neither".to_owned()),
    };
    let mut screens = manifest.contributes.screens.iter();
    if !screens.any(|own| own.id == *screen) {
        say(format!(
            "shows the screen '{screen}', which is not declared"
        ));
    }
    if viewer.mobile.is_some() {
        say("shows a screen, which every device has, so it takes no mobile".to_owned());
    }
    if !viewer.shortcuts.is_empty() {
        say(format!(
            "shows a screen, so its shortcuts belong to '{screen}'"
        ));
    }
    if manifest.permissions.fs != PluginFileAccess::Read {
        say("shows a screen, so the plugin needs the permission fs: read".to_owned());
    }
}

fn check_api(manifest: &PluginManifestInfo, offer: &PluginHostOffer, problems: &mut Vec<String>) {
    let range = &manifest.api;
    let versions = offer.api_versions_for(manifest.entry.runtime);
    if VersionRange::parse(range).is_none() {
        problems.push(format!("plugin API range '{range}' is not supported"));
    } else if !versions
        .iter()
        .any(|version| satisfies_range(version, range))
    {
        let versions = match versions.join(", ") {
            none if none.is_empty() => "no version".to_owned(),
            versions => versions,
        };
        problems.push(format!(
            "requires plugin API {range}; this fdash implements {versions}"
        ));
    }
}

/// Two of the same name or with the same first key. The keys of a viewer hold by its id, which a page or a screen may have too.
fn check_shortcuts(contributes: &PluginContributions, problems: &mut Vec<String>) {
    let viewers = contributes.viewers.iter();
    let pages = contributes.pages.iter();
    let screens = contributes.screens.iter();
    let places = viewers
        .map(|viewer| (&viewer.id, &viewer.shortcuts))
        .chain(pages.map(|page| (&page.id, &page.shortcuts)))
        .chain(screens.map(|screen| (&screen.id, &screen.shortcuts)));
    let mut names = HashSet::new();
    let mut name_of = HashMap::new();
    for (place, shortcut) in places.flat_map(|(id, own)| own.iter().map(move |each| (id, each))) {
        let id = &shortcut.id;
        if !names.insert((place, id)) {
            problems.push(format!("shortcut '{id}' of '{place}' is declared twice"));
        }
        for key in &shortcut.keys {
            let other = *name_of.entry((place, key)).or_insert(id);
            if other != id {
                let key = key.to_string_lossy();
                problems.push(format!(
                    "shortcuts '{other}' and '{id}' of '{place}' both begin with the key '{key}'"
                ));
            }
        }
    }
}

fn check_downloads(manifest: &PluginManifestInfo, problems: &mut Vec<String>) {
    let operations = manifest.contributes.operations.iter();
    for operation in operations.filter(|operation| operation.download.is_some()) {
        let id = &operation.id;
        if operation.output != OutputKind::File {
            problems.push(format!(
                "operation '{id}' has the download role but does not write one file"
            ));
        }
        if !names_capability(manifest, "operation.download") {
            problems.push(format!(
                "operation '{id}' has the download role without the capability operation.download"
            ));
        }
    }
}

fn names_capability(manifest: &PluginManifestInfo, name: &str) -> bool {
    let capabilities = &manifest.capabilities;
    let mut named = capabilities.requires.iter().chain(&capabilities.uses);
    named.any(|capability| capability == name)
}
