//! The rows of a kept changed file.

use fdash_application::ports::{
    ChangedFile, ChangedFileClaim, KeptOriginal, KeptStep, PendingSave,
};
use fdash_contracts::TextEncodingDto;
use fdash_core_api::wire::{text_encoding_from_dto, text_encoding_to_dto};
use fdash_domain::{ChangedFileId, JobId, UserId, VfsPath};
use fdash_encodings::TextEncoding;
use fdash_file_changes::{Step, StepKind};
use rusqlite::{Connection, Row, params};

use super::job_row::{integer, named, natural};

pub(super) const FILE_COLUMNS: &str =
    "id, owner_id, path, plugin_id, encoding, original_sha256, original_size, original_step,
     last_step, size, steps_bytes, claim_id, claim_view, started_at, changed_at, used_at, saving_id,
     saving_up_to, tried";

pub(super) fn insert_file(connection: &Connection, file: &ChangedFile) -> rusqlite::Result<()> {
    let insert = "INSERT INTO changed_files (id, owner_id, path, plugin_id, encoding, original_sha256,
           original_size, original_step, last_step, size, steps_bytes, claim_id, claim_view,
           started_at, changed_at, used_at, saving_id, saving_up_to, tried)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)";
    write_file(connection, insert, file).map(drop)
}

/// Whether the file was there to be updated.
pub(super) fn update_file(connection: &Connection, file: &ChangedFile) -> rusqlite::Result<bool> {
    let update = "UPDATE changed_files SET
           encoding = ?5, original_sha256 = ?6, original_size = ?7, original_step = ?8,
           last_step = ?9, size = ?10, steps_bytes = ?11, claim_id = ?12, claim_view = ?13,
           changed_at = ?15, used_at = ?16, saving_id = ?17, saving_up_to = ?18, tried = ?19
         WHERE id = ?1";
    Ok(write_file(connection, update, file)? > 0)
}

/// Runs a statement that takes what is known of a file; answers how many rows it changed.
fn write_file(
    connection: &Connection,
    statement: &str,
    file: &ChangedFile,
) -> rusqlite::Result<usize> {
    let saving = file.saving.as_ref();
    let mut write = connection.prepare_cached(statement)?;
    write.execute(params![
        file.id.as_str(),
        file.owner_id.as_str(),
        file.path.to_string(),
        file.plugin_id,
        encoding_text(file.encoding),
        file.original.sha256,
        integer(file.original.size),
        integer(file.original.step),
        integer(file.last_step),
        integer(file.size),
        integer(file.steps_bytes),
        file.claim.id,
        file.claim.view,
        file.started_at,
        file.changed_at,
        file.used_at,
        saving.map(|save| save.id.as_str()),
        saving.map(|save| integer(save.up_to)),
        file.tried.map(integer),
    ])
}

pub(super) fn file_from_row(row: &Row<'_>) -> rusqlite::Result<ChangedFile> {
    let saving_id: Option<String> = row.get("saving_id")?;
    let saving = match saving_id.and_then(|id| JobId::parse(&id).ok()) {
        Some(id) => Some(PendingSave {
            id,
            up_to: natural(row, "saving_up_to")?,
        }),
        None => None,
    };
    let tried: Option<i64> = row.get("tried")?;
    Ok(ChangedFile {
        id: named(row, "id", |id| ChangedFileId::parse(id).ok())?,
        owner_id: named(row, "owner_id", |id| UserId::parse(id).ok())?,
        path: named(row, "path", |path| VfsPath::parse_text(path).ok())?,
        plugin_id: row.get("plugin_id")?,
        encoding: encoding_of(row)?,
        original: KeptOriginal {
            sha256: row.get("original_sha256")?,
            size: natural(row, "original_size")?,
            step: natural(row, "original_step")?,
        },
        last_step: natural(row, "last_step")?,
        size: natural(row, "size")?,
        steps_bytes: natural(row, "steps_bytes")?,
        claim: ChangedFileClaim {
            id: row.get("claim_id")?,
            view: row.get("claim_view")?,
        },
        started_at: row.get("started_at")?,
        changed_at: row.get("changed_at")?,
        used_at: row.get("used_at")?,
        saving,
        tried: tried.and_then(|tried| u64::try_from(tried).ok()),
    })
}

pub(super) fn insert_step(
    connection: &Connection,
    id: &ChangedFileId,
    KeptStep { step, encoding }: &KeptStep,
) -> rusqlite::Result<()> {
    let mut insert = connection.prepare_cached(
        "INSERT INTO changed_file_steps (file_id, number, at, went, came, kind, step_group, encoding)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    insert.execute(params![
        id.as_str(),
        integer(step.number),
        integer(step.at),
        integer(step.went),
        step.came,
        text_of(step.kind),
        integer(step.group),
        encoding_text(*encoding),
    ])?;
    Ok(())
}

pub(super) fn step_from_row(row: &Row<'_>) -> rusqlite::Result<KeptStep> {
    let step = Step {
        number: natural(row, "number")?,
        at: natural(row, "at")?,
        went: natural(row, "went")?,
        came: row.get("came")?,
        kind: named(row, "kind", kind_of)?,
        group: natural(row, "step_group")?,
    };
    let encoding = encoding_of(row)?;
    Ok(KeptStep { step, encoding })
}

fn encoding_text(encoding: Option<TextEncoding>) -> Option<&'static str> {
    encoding.map(|encoding| text_encoding_to_dto(encoding).as_str())
}

fn encoding_of(row: &Row<'_>) -> rusqlite::Result<Option<TextEncoding>> {
    let encoding: Option<String> = row.get("encoding")?;
    match encoding {
        Some(_) => {
            let encoding = named(row, "encoding", TextEncodingDto::from_text)?;
            Ok(Some(text_encoding_from_dto(encoding)))
        }
        None => Ok(None),
    }
}

fn text_of(kind: StepKind) -> &'static str {
    match kind {
        StepKind::Typed => "typed",
        StepKind::Undo => "undo",
        StepKind::Redo => "redo",
    }
}

fn kind_of(text: &str) -> Option<StepKind> {
    let kinds = [StepKind::Typed, StepKind::Undo, StepKind::Redo];
    kinds.into_iter().find(|kind| text_of(*kind) == text)
}
