//! The kept changed files in SQLite (ADR-0061).

use std::sync::Arc;

use async_trait::async_trait;
use fdash_application::changed_files::missing;
use fdash_application::ports::{ChangedFile, ChangedFileStore, KeptStep, KeptText};
use fdash_domain::{ChangedFileId, DomainError, UserId, VfsPath};
use rusqlite::{Connection, OptionalExtension as _, Params, Transaction, params};

use super::changed_file_row::{
    FILE_COLUMNS, file_from_row, insert_file, insert_step, step_from_row, update_file,
};
use super::database::{SqliteDatabase, SqliteError};
use super::job_row::integer;

/// The tables `changed_files`, `changed_file_originals` and `changed_file_steps`. The original has a table of its own, so a step does
/// not write it again. Text that is not needed any more is overwritten in the file, not only given free.
#[derive(Debug)]
pub struct SqliteChangedFileStore {
    database: Arc<SqliteDatabase>,
}

impl SqliteChangedFileStore {
    pub fn new(database: Arc<SqliteDatabase>) -> Self {
        Self { database }
    }

    async fn one(
        &self,
        condition: &'static str,
        params: impl Params + Send + 'static,
    ) -> Result<Option<ChangedFile>, DomainError> {
        let files = self.those(condition, params).await?;
        Ok(files.into_iter().next())
    }

    async fn those(
        &self,
        condition: &'static str,
        params: impl Params + Send + 'static,
    ) -> Result<Vec<ChangedFile>, DomainError> {
        let read = self
            .database
            .run(move |connection| read_files(connection, condition, params));
        read.await.map_err(unusable)
    }
}

#[async_trait]
impl ChangedFileStore for SqliteChangedFileStore {
    async fn list(&self, owner: &UserId) -> Result<Vec<ChangedFile>, DomainError> {
        let condition = "owner_id = ?1 ORDER BY changed_at DESC, id DESC";
        self.those(condition, [owner.to_string()]).await
    }

    async fn find(&self, id: &ChangedFileId) -> Result<Option<ChangedFile>, DomainError> {
        self.one("id = ?1", [id.to_string()]).await
    }

    async fn at_path(
        &self,
        owner: &UserId,
        path: &VfsPath,
    ) -> Result<Option<ChangedFile>, DomainError> {
        let params = [owner.to_string(), path.to_string()];
        self.one("owner_id = ?1 AND path = ?2", params).await
    }

    async fn saving(&self) -> Result<Vec<ChangedFile>, DomainError> {
        self.those("saving_id IS NOT NULL", []).await
    }

    async fn text(&self, id: &ChangedFileId) -> Result<Option<KeptText>, DomainError> {
        let id = id.to_string();
        let read = self.database.transaction(move |transaction| {
            let mut original = transaction
                .prepare_cached("SELECT bytes FROM changed_file_originals WHERE file_id = ?1")?;
            let original = original.query_row([&id], |row| row.get(0)).optional()?;
            let Some(original) = original else {
                return Ok(None);
            };
            let mut steps = transaction.prepare_cached(
                "SELECT * FROM changed_file_steps WHERE file_id = ?1 ORDER BY number",
            )?;
            let steps = steps.query_map([&id], step_from_row)?;
            let steps = steps.collect::<rusqlite::Result<_>>()?;
            Ok(Some(KeptText { original, steps }))
        });
        read.await.map_err(unusable)
    }

    async fn create(
        &self,
        file: &ChangedFile,
        text: &KeptText,
        replaces: Option<&ChangedFileId>,
    ) -> Result<bool, DomainError> {
        let (file, text, replaces) = (file.clone(), text.clone(), replaces.cloned());
        let create = self.database.wiping_transaction(move |transaction| {
            if let Some(replaced) = replaces {
                remove(transaction, &replaced)?;
            }
            let at_path = "SELECT 1 FROM changed_files WHERE owner_id = ?1 AND path = ?2";
            let place = [file.owner_id.to_string(), file.path.to_string()];
            let mut at_path = transaction.prepare_cached(at_path)?;
            if at_path.exists(place)? {
                return Ok(false);
            }
            insert_file(transaction, &file)?;
            transaction.execute(
                "INSERT INTO changed_file_originals (file_id, bytes) VALUES (?1, ?2)",
                params![file.id.as_str(), text.original],
            )?;
            insert_steps(transaction, &file.id, &text.steps)?;
            Ok(true)
        });
        create.await.map_err(unusable)
    }

    async fn update(&self, file: &ChangedFile, more: &[KeptStep]) -> Result<(), DomainError> {
        let (id, file, more) = (&file.id, file.clone(), more.to_vec());
        let update = self.database.lasting_transaction(move |transaction| {
            let is_there = update_file(transaction, &file)?;
            if is_there {
                insert_steps(transaction, &file.id, &more)?;
            }
            Ok(is_there)
        });
        found(update.await, id)
    }

    async fn rebase(&self, file: &ChangedFile, original: &[u8]) -> Result<(), DomainError> {
        let (id, file, original) = (&file.id, file.clone(), original.to_vec());
        let rebase = self.database.wiping_transaction(move |transaction| {
            if !update_file(transaction, &file)? {
                return Ok(false);
            }
            transaction.execute(
                "UPDATE changed_file_originals SET bytes = ?2 WHERE file_id = ?1",
                params![file.id.as_str(), original],
            )?;
            transaction.execute(
                "DELETE FROM changed_file_steps WHERE file_id = ?1 AND number <= ?2",
                params![file.id.as_str(), integer(file.original.step)],
            )?;
            Ok(true)
        });
        found(rebase.await, id)
    }

    async fn remove(&self, id: &ChangedFileId) -> Result<(), DomainError> {
        let id = id.clone();
        let removed = self
            .database
            .wiping_transaction(move |transaction| remove(transaction, &id));
        removed.await.map_err(unusable)
    }

    async fn touch(
        &self,
        owner: &UserId,
        ids: &[ChangedFileId],
        now: i64,
    ) -> Result<(), DomainError> {
        let (owner, ids) = (owner.to_string(), ids.to_vec());
        let touch = self.database.transaction(move |transaction| {
            let mut touch = transaction.prepare_cached(
                "UPDATE changed_files SET used_at = ?3 WHERE id = ?1 AND owner_id = ?2",
            )?;
            for id in ids {
                touch.execute(params![id.as_str(), owner, now])?;
            }
            Ok(())
        });
        touch.await.map_err(unusable)
    }

    async fn unused(&self, used_before: i64) -> Result<Vec<ChangedFile>, DomainError> {
        self.those("used_at < ?1 AND saving_id IS NULL", [used_before])
            .await
    }
}

fn read_files(
    connection: &Connection,
    condition: &str,
    params: impl Params,
) -> rusqlite::Result<Vec<ChangedFile>> {
    let select = format!("SELECT {FILE_COLUMNS} FROM changed_files WHERE {condition}");
    let mut select = connection.prepare_cached(&select)?;
    select.query_map(params, file_from_row)?.collect()
}

fn insert_steps(
    transaction: &Transaction<'_>,
    id: &ChangedFileId,
    steps: &[KeptStep],
) -> rusqlite::Result<()> {
    steps
        .iter()
        .try_for_each(|step| insert_step(transaction, id, step))
}

/// Its original and its steps go with it.
fn remove(transaction: &Transaction<'_>, id: &ChangedFileId) -> rusqlite::Result<()> {
    let mut delete = transaction.prepare_cached("DELETE FROM changed_files WHERE id = ?1")?;
    delete.execute([id.as_str()]).map(drop)
}

/// The answer of a change that found the record, or did not.
fn found(changed: Result<bool, SqliteError>, id: &ChangedFileId) -> Result<(), DomainError> {
    if changed.map_err(unusable)? {
        return Ok(());
    }
    Err(missing(id))
}

/// SQLite's messages name columns, never what is in them.
fn unusable(error: SqliteError) -> DomainError {
    error.into_domain("The unsaved changes could not be kept")
}

#[cfg(test)]
mod tests {
    use fdash_application::ports::{ChangedFileClaim, KeptOriginal};
    use fdash_application::testing::test_path;
    use fdash_domain::DomainErrorCode;
    use fdash_encodings::TextEncoding;
    use fdash_file_changes::{Step, StepKind};

    use super::*;

    fn step(number: u64, length: usize) -> KeptStep {
        let step = Step {
            number,
            at: 0,
            went: 0,
            came: vec![b'x'; length],
            kind: StepKind::Typed,
            group: 1,
        };
        step.into()
    }

    fn file(id: &str, path: &str) -> ChangedFile {
        ChangedFile {
            id: ChangedFileId::parse(id).unwrap(),
            owner_id: UserId::parse("owner").unwrap(),
            path: test_path(path),
            plugin_id: "editor".to_owned(),
            encoding: Some(TextEncoding::Utf8),
            original: KeptOriginal {
                sha256: [0; 32],
                size: 1,
                step: 0,
            },
            last_step: 1,
            size: 2,
            steps_bytes: 65,
            claim: ChangedFileClaim {
                id: "claim".to_owned(),
                view: "view".to_owned(),
            },
            started_at: 0,
            changed_at: 0,
            used_at: 0,
            saving: None,
            tried: None,
        }
    }

    #[tokio::test]
    async fn a_full_disk_is_said_and_leaves_what_there_was() {
        let folder = tempfile::tempdir().unwrap();
        let database = SqliteDatabase::open(&folder.path().join("fdash.db")).unwrap();
        let database = Arc::new(database);
        let store = SqliteChangedFileStore::new(Arc::clone(&database));
        let kept = file("a", "/media/a.txt");
        let text = KeptText {
            original: b"a".to_vec(),
            steps: vec![step(1, 1)],
        };
        assert_eq!(store.create(&kept, &text, None).await, Ok(true));
        let full = database.run(|connection| {
            let pages: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
            let limit = format!("PRAGMA max_page_count = {}", pages + 2);
            connection.query_row(&limit, [], |row| row.get::<_, i64>(0))
        });
        full.await.unwrap();

        let more = ChangedFile {
            last_step: 2,
            ..kept.clone()
        };
        let refused = store.update(&more, &[step(2, 100_000)]).await;
        assert_eq!(refused.unwrap_err().code, DomainErrorCode::NoSpace);
        let large = KeptText {
            original: vec![b'y'; 100_000],
            steps: Vec::new(),
        };
        let other = file("b", "/media/b.txt");
        let refused = store.create(&other, &large, None).await;
        assert_eq!(refused.unwrap_err().code, DomainErrorCode::NoSpace);
        // Nor does a replacement take away the old text when the new one has no room.
        let instead = file("c", "/media/a.txt");
        let refused = store.create(&instead, &large, Some(&kept.id)).await;
        assert_eq!(refused.unwrap_err().code, DomainErrorCode::NoSpace);
        assert_eq!(store.find(&kept.id).await, Ok(Some(kept.clone())));
        assert_eq!(store.text(&kept.id).await, Ok(Some(text)));
        // A small step still finds its place.
        assert_eq!(store.update(&more, &[step(2, 1)]).await, Ok(()));
        database.close();
    }
}
