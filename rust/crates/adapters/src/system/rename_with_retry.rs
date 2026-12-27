//! Renames a file and tries again while another program on Windows holds it.

use std::io;
use std::path::Path;
use std::time::Duration;

use super::error_code;

/// Codes with which Windows refuses a rename while another process has either file open.
const WINDOWS_BUSY: [&str; 3] = ["EPERM", "EACCES", "EBUSY"];
const ATTEMPTS: u32 = 8;
const FIRST_DELAY: Duration = Duration::from_millis(20);
/// Tries of a change in a root, about 1.3 s in all: a file that is held on fails a job's step.
const HELD_ATTEMPTS: u32 = 7;

/// A rename that replaces `to`; it blocks. On Windows, a rename over a file another process holds
/// open (a reader of the old state file, an antivirus or indexer scanning the new one) fails for a
/// moment, where Linux would simply replace it; this tries again with a growing delay (about 2.5 s
/// in all) before giving up with the last error. Elsewhere it is one rename.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on a thread that may block; the delays are between tries"
)]
pub fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let retries = if cfg!(windows) { ATTEMPTS - 1 } else { 0 };
    let rename = || std::fs::rename(from, to);
    retry_busy(retries, rename, || true, std::thread::sleep)
}

/// Makes a change of an item in a root; it blocks. On Windows it is tried again for a moment after a refusal that another
/// program can cause: it has the file open and does not share it (`EBUSY`), or it maps or deletes the file just then
/// (`EPERM`). `may_go_on` is asked after each refusal and again after each wait; when it says no, the refusal is
/// the answer. It knows what lasts and what somebody changed meanwhile.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on a thread that may block; the delays are between tries"
)]
pub(crate) fn retry_while_held(
    change: impl FnMut() -> io::Result<()>,
    may_go_on: impl FnMut() -> bool,
) -> io::Result<()> {
    let retries = if cfg!(windows) { HELD_ATTEMPTS - 1 } else { 0 };
    retry_busy(retries, change, may_go_on, std::thread::sleep)
}

fn retry_busy(
    retries: u32,
    mut change: impl FnMut() -> io::Result<()>,
    mut may_go_on: impl FnMut() -> bool,
    mut wait: impl FnMut(Duration),
) -> io::Result<()> {
    let mut attempt = 0;
    loop {
        match change() {
            Err(error) if attempt < retries && WINDOWS_BUSY.contains(&error_code(&error)) => {
                if !may_go_on() {
                    return Err(error);
                }
                wait(FIRST_DELAY * 2_u32.pow(attempt));
                attempt += 1;
                if !may_go_on() {
                    return Err(error);
                }
            }
            ended => return ended,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};
    use std::time::Duration;

    use super::retry_busy;

    /// How often a rename that fails with `kinds` ran, its delays and its end.
    fn failing(retries: u32, kinds: &[ErrorKind]) -> (usize, Vec<u128>, io::Result<()>) {
        failing_with(retries, kinds, || true)
    }

    fn failing_with(
        retries: u32,
        kinds: &[ErrorKind],
        may_go_on: impl FnMut() -> bool,
    ) -> (usize, Vec<u128>, io::Result<()>) {
        let (mut calls, mut delays) = (0, Vec::new());
        let rename = || {
            calls += 1;
            kinds
                .get(calls - 1)
                .map_or(Ok(()), |kind| Err((*kind).into()))
        };
        let end = retry_busy(retries, rename, may_go_on, |delay: Duration| {
            delays.push(delay.as_millis());
        });
        (calls, delays, end)
    }

    #[test]
    fn retries_a_rename_windows_refuses_while_a_file_is_open() {
        let busy = [
            ErrorKind::PermissionDenied,
            ErrorKind::ResourceBusy,
            ErrorKind::PermissionDenied,
        ];
        let (calls, delays, end) = failing(7, &busy);
        assert!(end.is_ok());
        assert_eq!((calls, delays), (4, vec![20, 40, 80]));
    }

    #[test]
    fn gives_up_with_the_last_error() {
        let (calls, _, end) = failing(7, &[ErrorKind::PermissionDenied; 10]);
        assert_eq!(end.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(calls, 8);
    }

    #[test]
    fn a_refusal_that_lasts_is_told_without_a_wait() {
        let (calls, delays, end) = failing_with(6, &[ErrorKind::PermissionDenied], || false);
        assert_eq!(end.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!((calls, delays), (1, vec![]));
    }

    #[test]
    fn nothing_is_tried_again_once_the_item_changed_during_a_wait() {
        let mut answers = [true, true, true, false].into_iter();
        let may_go_on = || answers.next().unwrap();
        let (calls, delays, end) = failing_with(6, &[ErrorKind::ResourceBusy; 3], may_go_on);
        assert_eq!(end.unwrap_err().kind(), ErrorKind::ResourceBusy);
        assert_eq!((calls, delays), (2, vec![20, 40]));
    }

    #[test]
    fn never_retries_other_errors_or_on_linux() {
        let (calls, _, end) = failing(7, &[ErrorKind::NotFound]);
        assert_eq!(end.unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(calls, 1);
        let (calls, _, end) = failing(0, &[ErrorKind::PermissionDenied]);
        assert_eq!(end.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(calls, 1);
    }
}
