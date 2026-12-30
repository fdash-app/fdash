//! Reads what a job keeps for a later undo (ADR-0055).

use fdash_application::ports::StepRecords;
use fdash_domain::{JobFolder, JobId, JobStep, StepIntent, StepRef};
use rusqlite::{Connection, OptionalExtension as _};

use super::job_row::integer;
use super::step_row::{begun_step_from_row, ended_step_from_row, folder_from_row};

/// `None` when there are more than `limit` of them.
pub(super) fn read_step_records(
    connection: &Connection,
    job_id: &JobId,
    limit: usize,
) -> rusqlite::Result<Option<StepRecords>> {
    let count: i64 = connection.query_row(
        "SELECT (SELECT count(*) FROM job_steps WHERE job_id = ?1 AND status <> 'skipped')
           + (SELECT count(*) FROM job_folders WHERE job_id = ?1)",
        [job_id.as_str()],
        |row| row.get(0),
    )?;
    if count > integer(limit as u64) {
        return Ok(None);
    }
    let select = "SELECT * FROM job_steps WHERE job_id = ?1 AND";
    let mut done = connection.prepare_cached(&format!("{select} status = 'done' ORDER BY ref"))?;
    let done = done.query_map([job_id.as_str()], ended_step_from_row)?;
    let mut begun = connection.prepare_cached(&format!(
        "{select} status IN ('started', 'failed') ORDER BY ref"
    ))?;
    let begun = begun.query_map([job_id.as_str()], begun_step_from_row)?;
    Ok(Some(StepRecords {
        done: done.collect::<Result<_, _>>()?,
        begun: begun
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?,
        folders: read_folders(connection, job_id)?,
    }))
}

pub(super) fn read_ended_step(
    connection: &Connection,
    job_id: &JobId,
    step_ref: &StepRef,
) -> rusqlite::Result<Option<JobStep>> {
    let mut select = connection.prepare_cached(
        "SELECT * FROM job_steps WHERE job_id = ?1 AND ref = ?2 AND status <> 'started'",
    )?;
    let step = select.query_row([job_id.as_str(), step_ref.as_str()], ended_step_from_row);
    Ok(step.optional()?.map(|(step, _)| step))
}

pub(super) fn read_ended_steps(
    connection: &Connection,
    job_id: &JobId,
) -> rusqlite::Result<Vec<(JobStep, Option<StepIntent>)>> {
    let mut select = connection.prepare_cached(
        "SELECT * FROM job_steps WHERE job_id = ?1 AND status <> 'started' ORDER BY seq",
    )?;
    select
        .query_map([job_id.as_str()], ended_step_from_row)?
        .collect()
}

pub(super) fn read_folders(
    connection: &Connection,
    job_id: &JobId,
) -> rusqlite::Result<Vec<JobFolder>> {
    let mut select = connection.prepare_cached(
        "SELECT * FROM job_folders WHERE job_id = ?1 ORDER BY operation_index, path",
    )?;
    let folders = select.query_map([job_id.as_str()], folder_from_row)?;
    folders.filter_map(Result::transpose).collect()
}
