//! Writes the time since the frame before to the error output, for the measurements only (feature `frame-times`). It
//! counts what is drawn and asks for nothing: a watch that asked for the next frame made an idle window draw for ever.

use std::cell::Cell;
use std::time::Instant;

thread_local! {
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// A frame is being drawn.
#[expect(clippy::print_stderr, reason = "the measurement reads it there")]
pub fn drawn() {
    let now = Instant::now();
    if let Some(last) = LAST.replace(Some(now)) {
        eprintln!("frame {:.2}", (now - last).as_secs_f64() * 1000.0);
    }
}
