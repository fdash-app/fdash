//! What the owner took back stays taken back (ADR-0061, 4): the switch in the stored state of the plugins.

use std::sync::Arc;

use fdash_application::plugins::{PluginAdmin as _, PluginChanges, PluginDirectory as _};
use fdash_application::ports::{
    PluginPackageManager as _, PluginRegistry as _, PluginStateRecord, PluginStateRepository as _,
};
use fdash_application::testing::{InMemoryPluginStateRepository, discovered, run, test_manifest};
use fdash_domain::{DomainErrorCode, PluginSource};

use super::manager::{Sources, enabled};
use super::setup::Plugins;

/// `tidy`, which asks for changes without the preview, and `plain`, which does not.
fn start(state: Arc<InMemoryPluginStateRepository>) -> Plugins {
    let mut tidy = test_manifest("tidy");
    tidy.permissions.changes = PluginChanges::Direct;
    let packages = [
        discovered(tidy, PluginSource::Installed),
        discovered(test_manifest("plain"), PluginSource::Installed),
    ];
    Plugins::with_state(packages, state)
}

fn may(plugins: &Plugins) -> bool {
    let tidy = run(plugins.manager.get("tidy")).unwrap();
    tidy.may_change_directly()
}

#[test]
fn it_is_stored_and_outlives_a_restart_and_every_change_of_the_status() {
    let plugins = start(Arc::default());
    assert!(may(&plugins));
    run(plugins.manager.set_changes("tidy", PluginChanges::Preview)).unwrap();
    assert!(!may(&plugins));
    let stored = PluginStateRecord {
        previews_all: true,
        installed_version: Some("1.0.0".to_owned()),
        ..enabled("tidy")
    };
    assert_eq!(plugins.state.records(), [stored]);
    run(plugins.manager.disable("tidy")).unwrap();
    run(plugins.manager.enable("tidy")).unwrap();
    assert!(!may(&plugins));
    run(plugins.manager.auto_disable("tidy", "3 crashes", 3)).unwrap();
    let plugins = start(plugins.state);
    assert!(run(plugins.manager.get("tidy")).unwrap().previews_all);
    run(plugins.manager.enable("tidy")).unwrap();
    assert!(!may(&plugins));
    run(plugins.manager.set_changes("tidy", PluginChanges::Direct)).unwrap();
    assert!(may(&start(plugins.state)));
}

#[test]
fn a_switched_off_plugin_may_not_and_stays_off_when_the_switch_moves() {
    let plugins = start(Arc::default());
    run(plugins.manager.disable("tidy")).unwrap();
    assert!(!may(&plugins));
    let set = run(plugins.manager.set_changes("tidy", PluginChanges::Preview));
    assert!(!set.unwrap().plugin.is_active());
    assert!(plugins.state.records().iter().all(|record| !record.enabled));
}

#[test]
fn a_plugin_that_does_not_ask_for_it_has_no_switch() {
    let plugins = start(Arc::default());
    for changes in [PluginChanges::Direct, PluginChanges::Preview] {
        let refused = run(plugins.manager.set_changes("plain", changes));
        assert_eq!(refused.unwrap_err().code, DomainErrorCode::Conflict);
        let unknown = run(plugins.manager.set_changes("nope", changes));
        assert_eq!(unknown.unwrap_err().code, DomainErrorCode::NotFound);
    }
    assert_eq!(plugins.state.records(), []);
}

#[test]
fn what_an_older_version_took_back_shows_only_where_it_means_something() {
    let taken_back = |id: &str| PluginStateRecord {
        previews_all: true,
        ..enabled(id)
    };
    let records = vec![taken_back("tidy"), taken_back("plain")];
    let state = Arc::new(InMemoryPluginStateRepository::new(records));
    let plugins = start(state);
    let shown = |id| run(plugins.manager.get(id)).unwrap().previews_all;
    assert!(shown("tidy") && !shown("plain"));
}

impl Sources {
    fn is_taken_back(&self) -> bool {
        let records = self.state.records();
        records.iter().any(|record| record.previews_all)
    }

    fn take_back(&self) {
        let mut stored = run(self.state.load()).unwrap();
        for record in &mut stored.value {
            record.previews_all = true;
        }
        run(self.state.replace(stored.value, stored.revision)).unwrap();
        assert!(self.is_taken_back());
    }
}

#[test]
fn no_update_gives_it_back_and_a_removal_lets_the_next_installation_start_afresh() {
    let test = Sources::new();
    test.install(Some("fdash"), false);
    test.take_back();
    test.install(Some("fdash"), false);
    assert!(test.is_taken_back());
    // Also not one from elsewhere, whose data goes.
    test.install(None, false);
    assert!(test.is_taken_back());
    // A removal that keeps the data keeps nothing that was allowed or taken back.
    run(test.packages.stage_remove("tidy", false)).unwrap();
    test.start();
    assert!(!test.is_taken_back());
    test.install(None, false);
    assert!(!test.is_taken_back());
}
