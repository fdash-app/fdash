//! Writes the time between frames to the error output, for the measurements only (feature `frame-times`).

use std::time::Instant;

use gpui::Window;

/// Watches from now on: each frame asks for the next.
#[expect(clippy::print_stderr, reason = "the measurement reads it there")]
pub fn watch(window: &Window, last: Instant) {
    window.on_next_frame(move |window, _| {
        let now = Instant::now();
        eprintln!("frame {:.2}", (now - last).as_secs_f64() * 1000.0);
        watch(window, now);
    });
}
