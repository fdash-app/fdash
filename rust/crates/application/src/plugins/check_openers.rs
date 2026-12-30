//! The rules of what shows a file, a viewer or an editor, that a schema cannot state.

use super::{ManifestViewer, PluginFileAccess, PluginManifestInfo};

/// A viewer shows a page or a screen, and says of it only what goes with that.
pub(super) fn check_viewer(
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
    if let Some(problem) = undeclared_screen(screen, manifest) {
        say(problem);
    }
    if viewer.mobile.is_some() {
        say("shows a screen, which every device has, so it takes no mobile".to_owned());
    }
    if !viewer.shortcuts.is_empty() {
        say(format!(
            "shows a screen, so its shortcuts belong to '{screen}'"
        ));
    }
    if let Some(problem) = unreadable_screen(manifest) {
        say(problem);
    }
}

/// An editor shows a screen, always; its schema lets nothing else through.
pub(super) fn check_editor(
    editor: &ManifestViewer,
    manifest: &PluginManifestInfo,
    problems: &mut Vec<String>,
) {
    let screen = editor.screen.as_deref();
    let undeclared = screen.and_then(|screen| undeclared_screen(screen, manifest));
    let found = undeclared.into_iter().chain(unreadable_screen(manifest));
    problems.extend(found.map(|problem| format!("editor '{}' {problem}", editor.id)));
}

fn undeclared_screen(screen: &str, manifest: &PluginManifestInfo) -> Option<String> {
    let mut screens = manifest.contributes.screens.iter();
    let is_declared = screens.any(|own| own.id == screen);
    (!is_declared).then(|| format!("shows the screen '{screen}', which is not declared"))
}

fn unreadable_screen(manifest: &PluginManifestInfo) -> Option<String> {
    (manifest.permissions.fs != PluginFileAccess::Read)
        .then(|| "shows a screen, so the plugin needs the permission fs: read".to_owned())
}
