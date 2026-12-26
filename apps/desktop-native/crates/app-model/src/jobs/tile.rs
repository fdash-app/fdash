//! One job as a tile: its state, its words and the commands of its buttons.

use fdash_contracts::{JobDto, JobStatusDto};

use super::label::{LabelForm, job_label};
use super::{is_active, leaves_plan};
use crate::texts::Texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    NotStarted,
    Queued,
    Running,
    /// Waits for an answer.
    Asking,
    Failed,
    Done,
    /// Ended well, with items skipped or warnings.
    PartlyDone,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JobTile {
    pub id: String,
    pub kind: JobKind,
    /// `Copy · a.txt`
    pub text: String,
    /// The accessible name: `Copy "a.txt" to /work/dst`.
    pub label: String,
    /// `Running, 42 %`, or why it failed.
    pub status: String,
    /// How much is done, from 0 to 1, when that is known.
    pub fraction: Option<f64>,
    /// The command of the button at the start, such as Answer.
    pub lead: Option<&'static str>,
    /// The command of the X at the end.
    pub end: Option<&'static str>,
}

/// `3 skipped` or `2 warnings` of an ended job.
fn note(job: &JobDto, texts: &Texts) -> Option<String> {
    let result = job.result.as_ref().filter(|_| !is_active(job))?;
    let skipped = result.items_skipped.unwrap_or_default();
    if skipped > 0 {
        return Some(texts.plural("jobs.skipped", skipped, &[]));
    }
    let warnings = result.warnings.as_ref().map_or(0, Vec::len);
    (warnings > 0).then(|| texts.plural("jobs.warnings", warnings as u64, &[]))
}

#[expect(clippy::cast_precision_loss, reason = "a share of the work")]
fn fraction(job: &JobDto) -> Option<f64> {
    let progress = &job.progress;
    if let Some(total) = progress.bytes_total.filter(|total| *total > 0.0) {
        return Some((progress.bytes_done / total).min(1.0));
    }
    let total = progress.items_total.filter(|total| *total > 0)?;
    Some((progress.items_done as f64 / total as f64).min(1.0))
}

pub fn job_tile(job: &JobDto, texts: &Texts) -> JobTile {
    let note = note(job, texts);
    let review = leaves_plan(job).then_some("job.reviewPlan");
    let (kind, lead, end) = match job.status {
        JobStatusDto::Draft => (JobKind::NotStarted, None, Some("job.discard")),
        JobStatusDto::Queued => (JobKind::Queued, None, Some("job.cancel")),
        JobStatusDto::Running => (JobKind::Running, None, Some("job.cancel")),
        JobStatusDto::Cancelling => (JobKind::Running, None, None),
        JobStatusDto::WaitingInput => {
            let lead = job.question.as_ref().map(|_| "job.answer");
            (JobKind::Asking, lead, Some("job.cancel"))
        }
        JobStatusDto::Failed => (JobKind::Failed, None, Some("job.remove")),
        JobStatusDto::Interrupted => {
            let lead = job.not_resumable.is_none().then_some("job.resume");
            (JobKind::Failed, lead, Some("job.remove"))
        }
        JobStatusDto::Succeeded if note.is_some() => {
            (JobKind::PartlyDone, review, Some("job.remove"))
        }
        JobStatusDto::Succeeded => (JobKind::Done, review, Some("job.remove")),
        JobStatusDto::Cancelled => (JobKind::Cancelled, None, Some("job.remove")),
    };
    let fraction = match kind {
        JobKind::Done | JobKind::PartlyDone => Some(1.0),
        JobKind::Running => fraction(job),
        _ => None,
    };
    JobTile {
        id: job.id.clone(),
        kind,
        text: job_label(&job.label, texts, LabelForm::Short),
        label: job_label(&job.label, texts, LabelForm::Long),
        status: status(
            job,
            fraction.filter(|_| kind == JobKind::Running),
            note,
            texts,
        ),
        fraction,
        lead,
        end,
    }
}

fn status(job: &JobDto, fraction: Option<f64>, note: Option<String>, texts: &Texts) -> String {
    let status = texts.get(&format!("jobs.status.{}", job.status.as_str()));
    if let Some(error) = &job.error {
        return texts.fill(
            "jobs.failedWith",
            &[(
                "message",
                &error_text(error.code.as_str(), &error.message.to_string_lossy(), texts),
            )],
        );
    }
    if let Some(fraction) = fraction {
        let percent = format!("{:.0}", (fraction * 100.0).floor());
        return texts.fill(
            "jobs.statusProgress",
            &[("status", &status), ("percent", &percent)],
        );
    }
    match note {
        Some(note) => texts.fill("jobs.statusNote", &[("status", &status), ("note", &note)]),
        None => status,
    }
}

/// The app's words for a code of the contract, else the core's.
pub fn error_text(code: &str, message: &str, texts: &Texts) -> String {
    let known = texts.find(&format!("errors.{code}"));
    known.unwrap_or(message).to_owned()
}
