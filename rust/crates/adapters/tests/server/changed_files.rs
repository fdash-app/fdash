//! The kept changed files in a real database: what outlives the process, and what is gone from the disk.

use fdash_adapters::server::{SqliteChangedFileStore, SqliteDatabase};
use fdash_application::ports::{
    ChangedFile, ChangedFileClaim, ChangedFileStore, KeptOriginal, KeptStep, KeptText, PendingSave,
};
use fdash_domain::{ChangedFileId, DomainErrorCode, UserId};
use fdash_encodings::TextEncoding;
use fdash_file_changes::{Step, StepKind};

use crate::job_database::{JobDatabase, byte_name, id as job_id, path};
use crate::run;

const SECRET: &str = "correct horse battery staple";

fn step(number: u64, came: &str) -> KeptStep {
    let step = Step {
        number,
        at: 3,
        went: 1,
        came: came.as_bytes().to_vec(),
        kind: StepKind::Undo,
        group: 7,
    };
    let encoding = (number == 5).then_some(TextEncoding::Utf16Le);
    KeptStep { step, encoding }
}

/// Changes of a file whose name is no text, after a save of step 4.
fn file(id: &str, owner: &str) -> ChangedFile {
    ChangedFile {
        id: ChangedFileId::parse(id).unwrap(),
        owner_id: UserId::parse(owner).unwrap(),
        path: path("/media").child(&byte_name()),
        plugin_id: "editor".to_owned(),
        encoding: Some(TextEncoding::Windows1250),
        original: KeptOriginal {
            sha256: [0xab; 32],
            size: 28,
            step: 4,
        },
        last_step: 6,
        size: 30,
        steps_bytes: 130,
        claim: ChangedFileClaim {
            id: "claim".to_owned(),
            view: "view".to_owned(),
        },
        started_at: 1,
        changed_at: 2,
        used_at: 3,
        saving: Some(PendingSave {
            id: job_id("job"),
            up_to: 5,
        }),
        tried: Some(5),
    }
}

fn text() -> KeptText {
    KeptText {
        original: SECRET.into(),
        steps: vec![step(5, "horse"), step(6, "")],
    }
}

fn store(db: &JobDatabase) -> SqliteChangedFileStore {
    SqliteChangedFileStore::new(db.database.clone())
}

#[test]
fn what_is_kept_outlives_the_process() {
    run(async {
        let mut db = JobDatabase::new();
        let first = file("a", "owner");
        assert_eq!(store(&db).create(&first, &text(), None).await, Ok(true));
        let more = ChangedFile {
            last_step: 7,
            saving: None,
            tried: None,
            encoding: None,
            changed_at: 9,
            ..first.clone()
        };
        store(&db).update(&more, &[step(7, "c")]).await.unwrap();
        db.reopen();
        let store = store(&db);
        assert_eq!(store.find(&more.id).await, Ok(Some(more.clone())));
        let steps = vec![step(5, "horse"), step(6, ""), step(7, "c")];
        let kept = KeptText { steps, ..text() };
        assert_eq!(store.text(&more.id).await, Ok(Some(kept)));
        assert_eq!(
            store.at_path(&more.owner_id, &more.path).await,
            Ok(Some(more.clone()))
        );
        assert_eq!(store.saving().await, Ok(Vec::new()));
        assert_eq!(store.list(&more.owner_id).await, Ok(vec![more]));
    });
}

#[test]
fn a_save_that_has_not_ended_is_found_after_a_restart() {
    run(async {
        let mut db = JobDatabase::new();
        let kept = file("a", "owner");
        store(&db).create(&kept, &text(), None).await.unwrap();
        db.reopen();
        assert_eq!(store(&db).saving().await, Ok(vec![kept]));
    });
}

#[test]
fn one_user_has_one_record_of_a_path_and_replaces_it_in_one_go() {
    run(async {
        let db = JobDatabase::new();
        let store = store(&db);
        let first = file("a", "owner");
        assert_eq!(store.create(&first, &text(), None).await, Ok(true));
        assert_eq!(
            store.create(&file("b", "owner"), &text(), None).await,
            Ok(false)
        );
        assert_eq!(
            store.create(&file("c", "guest"), &text(), None).await,
            Ok(true)
        );
        let instead = file("b", "owner");
        assert_eq!(
            store.create(&instead, &text(), Some(&first.id)).await,
            Ok(true)
        );
        assert_eq!(store.find(&first.id).await, Ok(None));
        assert_eq!(store.list(&first.owner_id).await.unwrap().len(), 1);
    });
}

#[test]
fn a_step_twice_changes_nothing_at_all() {
    run(async {
        let db = JobDatabase::new();
        let store = store(&db);
        let kept = file("a", "owner");
        store.create(&kept, &text(), None).await.unwrap();
        let more = ChangedFile {
            last_step: 7,
            ..kept.clone()
        };
        let twice = [step(7, "x"), step(7, "y")];
        let error = store.update(&more, &twice).await.unwrap_err();
        assert!(!format!("{error:?}").contains("horse"));
        assert_eq!(store.find(&kept.id).await, Ok(Some(kept.clone())));
        assert_eq!(store.text(&kept.id).await, Ok(Some(text())));
    });
}

#[test]
fn a_save_makes_its_text_the_original_and_keeps_the_later_steps() {
    run(async {
        let db = JobDatabase::new();
        let store = store(&db);
        let kept = file("a", "owner");
        store.create(&kept, &text(), None).await.unwrap();
        let rebased = ChangedFile {
            original: KeptOriginal {
                step: 5,
                ..kept.original
            },
            saving: None,
            ..kept
        };
        store.rebase(&rebased, b"saved").await.unwrap();
        let left = KeptText {
            original: b"saved".to_vec(),
            steps: vec![step(6, "")],
        };
        assert_eq!(store.text(&rebased.id).await, Ok(Some(left)));
        assert_eq!(store.find(&rebased.id).await, Ok(Some(rebased)));
    });
}

#[test]
fn finds_what_nobody_came_back_to() {
    run(async {
        let db = JobDatabase::new();
        let store = store(&db);
        let saving = file("saving", "a");
        let shown = ChangedFile {
            saving: None,
            ..file("shown", "b")
        };
        let old = ChangedFile {
            saving: None,
            ..file("old", "c")
        };
        for file in [&saving, &shown, &old] {
            store.create(file, &text(), None).await.unwrap();
        }
        let shown_ids = [shown.id.clone(), old.id.clone()];
        // Somebody else's client holds nothing.
        store.touch(&shown.owner_id, &shown_ids, 10).await.unwrap();
        let unused = store.unused(10).await.unwrap();
        assert_eq!(unused, std::slice::from_ref(&old));
        store.remove(&old.id).await.unwrap();
        assert_eq!(store.unused(10).await, Ok(Vec::new()));
        assert!(store.find(&saving.id).await.unwrap().is_some());
        assert_eq!(store.find(&shown.id).await.unwrap().unwrap().used_at, 10);
        assert_eq!(
            db.value::<i64>("SELECT COUNT(*) FROM changed_file_steps"),
            4
        );
        let originals = "SELECT COUNT(*) FROM changed_file_originals";
        assert_eq!(db.value::<i64>(originals), 2);
    });
}

fn has_secret(file: &std::path::Path) -> bool {
    let bytes = std::fs::read(file).unwrap();
    bytes
        .windows(SECRET.len())
        .any(|part| part == SECRET.as_bytes())
}

#[test]
fn a_text_that_is_not_kept_any_more_is_not_left_in_the_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("fdash.db");
    let kept = file("a", "owner");
    let open = || std::sync::Arc::new(SqliteDatabase::open(&path).unwrap());
    let database = open();
    let created = SqliteChangedFileStore::new(database.clone());
    run(async { created.create(&kept, &text(), None).await }).unwrap();
    database.close();
    assert!(has_secret(&path));
    let database = open();
    let removed = SqliteChangedFileStore::new(database.clone());
    run(async { removed.remove(&kept.id).await }).unwrap();
    database.close();
    assert!(!has_secret(&path));
}

#[cfg(unix)]
#[test]
fn only_the_user_of_fdash_reads_the_database() {
    use std::os::unix::fs::PermissionsExt as _;

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("fdash.db");
    std::fs::write(&path, "").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let database = std::sync::Arc::new(SqliteDatabase::open(&path).unwrap());
    let store = SqliteChangedFileStore::new(database.clone());
    run(async { store.create(&file("a", "owner"), &text(), None).await }).unwrap();
    for name in ["fdash.db", "fdash.db-wal", "fdash.db-shm"] {
        let mode = std::fs::metadata(folder.path().join(name)).unwrap();
        assert_eq!(mode.permissions().mode() & 0o777, 0o600, "{name}");
    }
    database.close();
}

#[test]
fn a_record_that_is_gone_does_not_come_back_without_its_text() {
    run(async {
        let db = JobDatabase::new();
        let store = store(&db);
        let kept = file("a", "owner");
        store.create(&kept, &text(), None).await.unwrap();
        store.remove(&kept.id).await.unwrap();
        let updated = store.update(&kept, &[step(7, "c")]).await;
        assert_eq!(updated.unwrap_err().code, DomainErrorCode::NotFound);
        let rebased = store.rebase(&kept, b"saved").await;
        assert_eq!(rebased.unwrap_err().code, DomainErrorCode::NotFound);
        assert_eq!(store.find(&kept.id).await, Ok(None));
    });
}
