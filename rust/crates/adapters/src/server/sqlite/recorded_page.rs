//! Reads the recorded steps of a job page by page.

use fdash_application::ports::{RecordedStepPage, RecordedStepPageRequest};
use fdash_domain::JobId;
use rusqlite::{Connection, params};

use super::job_row::integer;
use super::migrations::recorded_step;
use super::step_row::{RECORDED_COLUMNS, recorded_step_from_row};

/// Keyset paging over the `job_steps_recorded` index (F-07): `ref > after ORDER BY ref`, one row
/// more than the page to know whether another follows. The cost of a page does not grow with the
/// pages before it.
pub(super) fn read_recorded_page(
    connection: &Connection,
    job_id: &JobId,
    page: &RecordedStepPageRequest,
) -> rusqlite::Result<RecordedStepPage> {
    let limit = page.limit.max(1);
    let whole = if page.whole_operations {
        "AND ref = operation_index || ':'"
    } else {
        ""
    };
    let mut select = connection.prepare_cached(&format!(
        "SELECT {RECORDED_COLUMNS} FROM job_steps
         WHERE job_id = ?1 AND {} AND ref > ?2 {whole} ORDER BY ref LIMIT ?3",
        recorded_step!()
    ))?;
    let after = page.after.as_ref().map_or("", |step_ref| step_ref.as_str());
    let more_than_page = integer(limit as u64).saturating_add(1);
    let steps = select.query_map(
        params![job_id.as_str(), after, more_than_page],
        recorded_step_from_row,
    )?;
    let mut steps = steps.collect::<rusqlite::Result<Vec<_>>>()?;
    let more = steps.len() > limit;
    steps.truncate(limit);
    Ok(RecordedStepPage { steps, more })
}
