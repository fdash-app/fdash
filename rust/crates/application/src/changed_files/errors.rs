//! Why a request for a changed file is refused. No error says anything of its text.

use fdash_domain::{ChangedFileId, DomainError, DomainErrorCode};
use fdash_json::Json;

/// The name of the record in the details tells it from a file or a folder that is missing.
const RECORD: &str = "changedFile";

/// The record is not there, or is another user's.
pub fn missing(id: &ChangedFileId) -> DomainError {
    let message = "The changes of this file are not kept any more";
    DomainError::new(DomainErrorCode::NotFound, message)
        .with_details([(RECORD, id.as_str().into())])
}

/// Whether the record is not there; a missing file is another matter.
pub(crate) fn is_missing(error: &DomainError) -> bool {
    let details = error.details.as_ref();
    error.code == DomainErrorCode::NotFound && details.is_some_and(|it| it.get(RECORD).is_some())
}

/// A conflict with the reason that the page acts on.
pub(crate) fn conflict<const N: usize>(
    reason: &str,
    message: &str,
    details: [(&'static str, Json); N],
) -> DomainError {
    let reason = [("reason", reason.into())];
    DomainError::new(DomainErrorCode::Conflict, message)
        .with_details(reason.into_iter().chain(details))
}

pub(crate) fn too_large(message: &str) -> DomainError {
    limit("tooLarge", message)
}

pub(super) fn limit(reason: &str, message: &str) -> DomainError {
    DomainError::new(DomainErrorCode::ValidationError, message)
        .with_details([("reason", reason.into())])
}
