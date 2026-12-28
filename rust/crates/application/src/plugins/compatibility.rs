//! Whether a plugin's answer to the handshake fits this fdash (ADR-0020).

use super::PluginHostOffer;
use super::api_version::{list, runs_on};
use super::check_manifest::missing_capabilities;
use crate::ports::PluginHelloAnswer;

/// Why a plugin's handshake answer rules it out (ADR-0020, brief 8.5): a required capability is
/// missing, or the plugin was built for a version of the plugin API that does not run here ([`runs_on`]). The one rule for every plugin process: a plugin host (`PluginHostCoordinator`),
/// a task's sandbox and an operation sandbox (job runtime), so a plugin refused by its host never runs
/// code as a task or an operation either (M5-5).
pub fn incompatibility(answer: &PluginHelloAnswer, offer: &PluginHostOffer) -> Option<String> {
    let requires: Vec<_> = answer.requires.iter().map(|name| as_name(name)).collect();
    if let Some(missing) = missing_capabilities(&requires, offer) {
        let refusal = format!("Requires capabilities this fdash does not offer: {missing}");
        return Some(refusal);
    }
    let built = &answer.api_version;
    let mut implemented = offer.api_versions.iter();
    let compatible = implemented.any(|version| runs_on(built, version));
    (!compatible).then(|| {
        let versions = offer.api_versions.join(", ");
        let built = list(&[as_name(built)]);
        format!("Built for plugin API {built}; this fdash implements {versions}")
    })
}

/// What a plugin says of itself is any text, and the refusal is shown and stored: only what a version or the name of a
/// capability has stays of it.
fn as_name(text: &str) -> String {
    let allowed = |character: char| {
        let is_allowed = character.is_ascii_alphanumeric() || "._-+".contains(character);
        if is_allowed { character } else { '?' }
    };
    text.chars().map(allowed).collect()
}
