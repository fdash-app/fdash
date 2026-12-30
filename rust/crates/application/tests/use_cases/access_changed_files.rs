//! One request to each use case of the kept changed files, for `access.rs`.

use fdash_application::testing::test_path;
use fdash_application::use_cases::*;
use fdash_domain::{ChangedFileId, UserIdentity};
use fdash_encodings::TextEncoding;
use fdash_file_changes::sha256;
use futures_util::FutureExt as _;
use futures_util::future::BoxFuture;

use super::access_probes::{Probe, Seen, probe};
use super::access_seeds::{KEPT, PLUGIN, UNCHANGED};
use super::changed_files::typed;

fn kept() -> ChangedFileId {
    ChangedFileId::parse(KEPT).unwrap()
}

probe!(ListChangedFiles, |it, owner| Seen::count(
    it.execute(owner).await,
    |kept| kept.files.len()
));
probe!(KeepChangedFile, |it, owner| {
    let new = NewChanges {
        path: test_path(UNCHANGED),
        plugin_id: PLUGIN.to_owned(),
        view: "view".to_owned(),
        original: sha256(b"a"),
        encoding: Some(TextEncoding::Utf8),
        steps: vec![typed(1, 1, "b").into()],
        replaces: None,
    };
    Seen::of(it.execute(owner, new).await)
});
probe!(GetChangedFile, |it, owner| Seen::of(
    it.execute(owner, &kept()).await
));
probe!(ReadChangedOriginal, |it, owner| Seen::of(
    it.execute(owner, &kept()).await
));
probe!(ClaimChangedFile, |it, owner| Seen::of(
    it.execute(owner, &kept(), "other".to_owned()).await
));
probe!(AddChangedSteps, |it, owner| {
    let more = MoreSteps {
        claim: KEPT.to_owned(),
        steps: vec![typed(2, 2, "c").into()],
    };
    Seen::of(it.execute(owner, &kept(), more).await)
});
probe!(SaveChangedFile, |it, owner| {
    let save = SaveRequest {
        claim: KEPT.to_owned(),
        up_to: 1,
        plugin_id: PLUGIN.to_owned(),
        is_direct: true,
        shown: None,
    };
    Seen::of(it.execute(owner, &kept(), save).await)
});
probe!(DiscardChangedFile, |it, owner| Seen::of(
    it.execute(owner, &kept(), Some(KEPT), None).await
));
