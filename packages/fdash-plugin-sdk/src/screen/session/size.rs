//! How much an update takes.
use std::io::Write;

use serde::Serialize;

use crate::screen::error::Error;
use crate::screen::limits::UPDATE_BYTES;

/// Without what is left for the numbers around what an update tells.
pub(crate) const MOST_BYTES: usize = UPDATE_BYTES - 1024;

struct Count(usize);

impl Write for Count {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// As JSON text.
pub(crate) fn size_of(value: &impl Serialize) -> usize {
    let mut count = Count(0);
    match serde_json::to_writer(&mut count, value) {
        Ok(()) => count.0,
        Err(_) => usize::MAX,
    }
}

/// Why `value` cannot go out in one update.
pub(crate) fn too_much(what: &str, value: &impl Serialize) -> Option<Error> {
    let bytes = size_of(value);
    let kib = |bytes: usize| format!("{} KiB", bytes.div_ceil(1024));
    (bytes > MOST_BYTES).then(|| {
        let (is, can) = (kib(bytes), kib(UPDATE_BYTES));
        Error::new(format!(
            "{what} is {is}, and a screen can take {can} at once"
        ))
    })
}
