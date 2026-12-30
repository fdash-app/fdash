//! What steps do to what is known of a changed file, and the text they give.

use fdash_domain::{DomainError, DomainErrorCode};
use fdash_encodings::TextEncoding;
use fdash_file_changes::{Changes, Step};
use fdash_json::from_integer;

use super::errors::{conflict, limit, too_large};
use super::{CHANGED_STEP_EXTRA_BYTES, MAX_CHANGED_STEPS_BYTES, MAX_CHANGED_TEXT_BYTES};
use crate::ports::{ChangedFile, KeptStep, KeptText};

/// The file with more steps, which follow the last one without a gap; or why all of them are refused.
///
/// An undo or a redo that is not the next one of its stack is taken: after a save the kept steps begin there, while the page can
/// still take back what is before. Such a step carries the bytes that come back, so the text is right; refusing it would lose what
/// the user did after it. Only the undo of a text that is opened again is shorter for it.
pub(crate) fn with_steps(
    mut file: ChangedFile,
    steps: &[KeptStep],
    now: i64,
) -> Result<ChangedFile, DomainError> {
    for KeptStep { step, .. } in steps {
        if file.last_step.checked_add(1) != Some(step.number) {
            let last = i64::try_from(file.last_step).unwrap_or(i64::MAX);
            let last = fdash_json::Json::Number(from_integer(last));
            let message = "A step is missing before the ones that were sent";
            return Err(conflict("stepMissing", message, [("lastStep", last)]));
        }
        file.size = step.length_after(file.size).map_err(|error| {
            let message = format!("Step {}: {error}", step.number);
            DomainError::new(DomainErrorCode::ValidationError, message)
        })?;
        if file.size > MAX_CHANGED_TEXT_BYTES {
            let message = format!("The text may have at most {MAX_CHANGED_TEXT_BYTES} bytes");
            return Err(too_large(&message));
        }
        file.last_step = step.number;
        file.steps_bytes += taken_by(step);
    }
    if file.steps_bytes > MAX_CHANGED_STEPS_BYTES {
        let message = "The file has too many steps; one has to take the place of all of them";
        return Err(limit("tooManySteps", message));
    }
    if !steps.is_empty() {
        file.changed_at = now;
    }
    file.used_at = now;
    Ok(file)
}

pub(super) fn taken_by(step: &Step) -> u64 {
    let came = u64::try_from(step.came.len()).unwrap_or(u64::MAX);
    came.saturating_add(CHANGED_STEP_EXTRA_BYTES)
}

/// The changes up to a step.
pub(crate) fn text_after(base: u64, text: &KeptText, up_to: u64) -> Result<Changes, DomainError> {
    let mut changes = Changes::new(text.original.clone(), base);
    for step in steps_to(text, up_to).map(|kept| &kept.step) {
        changes.apply(step.clone()).map_err(|error| {
            let message = format!("The kept steps do not fit each other: {error}");
            DomainError::new(DomainErrorCode::IoError, message)
        })?;
    }
    Ok(changes)
}

/// The encoding of the text up to a step; `None` when the bytes are not read as text.
pub(crate) fn encoding_after(
    file: &ChangedFile,
    text: &KeptText,
    up_to: u64,
) -> Option<TextEncoding> {
    let named = steps_to(text, up_to).filter_map(|kept| kept.encoding);
    named.last().or(file.encoding)
}

fn steps_to(text: &KeptText, up_to: u64) -> impl Iterator<Item = &KeptStep> {
    text.steps
        .iter()
        .take_while(move |kept| kept.step.number <= up_to)
}
