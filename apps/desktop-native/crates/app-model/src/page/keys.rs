//! The keys a page hands back to the app (web-core's `pageKeys`).

use crate::chord::has_function_key;
use crate::keymap::Keymap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind {
    Viewer,
    /// A page with a tab of its own.
    Own,
}

/// Bound to any command, it is the app's: left to the browser it would load the page again.
const RELOAD: &str = "F5";
const OTHER_PANEL: &str = "panel.focusOther";
/// Keys that move the focus within a page.
const FOCUS_CHORDS: [&str; 2] = ["Tab", "Shift+Tab"];

/// Chord to command: tabs, the other panel, the panel's buttons, the jobs and the viewer. All others are the page's.
pub fn page_keys(kind: PageKind, keymap: &Keymap, can_focus_other: bool) -> Vec<(String, String)> {
    let mut keys: Vec<(String, String)> = keymap
        .bound()
        .filter(|(chord, command)| {
            *chord == RELOAD || (stays_with_app(command) && is_no_text(chord))
        })
        .map(|(chord, command)| (chord.to_owned(), command.to_owned()))
        .collect();
    if kind == PageKind::Viewer {
        add_viewer_keys(&mut keys, keymap, can_focus_other);
    }
    keys.sort();
    keys
}

fn stays_with_app(command: &str) -> bool {
    command.starts_with("tab.")
        || command.starts_with("viewer.")
        || matches!(command, OTHER_PANEL | "panel.focusButtons" | "jobs.toggle")
}

/// With a modifier or a function key: a page has no use for it as text or to move the focus.
fn is_no_text(chord: &str) -> bool {
    let is_held = |name: &str| chord.split('+').rev().skip(1).any(|part| part == name);
    is_held("Ctrl") || is_held("Alt") || is_held("Meta") || has_function_key(chord)
}

fn add_viewer_keys(keys: &mut Vec<(String, String)>, keymap: &Keymap, can_focus_other: bool) {
    let mut set = |chord: &str, command: &str| {
        keys.retain(|(known, _)| known != chord);
        keys.push((chord.to_owned(), command.to_owned()));
    };
    // They stay the page's while there is no other panel.
    let to_other = keymap.chords(OTHER_PANEL).iter();
    for chord in to_other.filter(|_| can_focus_other) {
        if FOCUS_CHORDS.contains(&chord.as_str()) {
            set(chord, OTHER_PANEL);
        }
    }
    for chord in keymap.chords("entry.view") {
        set(chord, "viewer.back");
    }
    set("Escape", "viewer.close");
}
