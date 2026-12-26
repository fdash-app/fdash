//! An engine can start and never ask for its page: seen once in 250 openings on Linux, cause unknown
//! (docs/progress/native-web-view-linux.md). Then nothing tells of an error and the page stays empty, so the app begins
//! again with a new engine when no request comes.

use std::time::Duration;

use gpui::{Context, Window};

use super::WebArea;

/// From the start of an engine to its first request. Much longer than the slowest start measured (0.5 seconds).
pub const STARTS: Duration = Duration::from_secs(5);

/// After that many new engines the fault is not a rare one.
const TRIES: u32 = 2;

#[derive(Debug, Default)]
pub struct Guard {
    /// Counts the engines, so that a watch of an old one does nothing.
    engine: u32,
    tries: u32,
    has_asked: bool,
    /// The trial leaves out the first loading, to show what happens then.
    pub is_muted: bool,
}

impl Guard {
    pub fn is_new_page(&mut self) {
        self.tries = 0;
    }

    pub fn asked(&mut self) {
        self.has_asked = true;
    }

    fn is_stuck(&self, engine: u32) -> bool {
        self.engine == engine && !self.has_asked
    }
}

impl WebArea {
    /// Begins again when the engine that was just started asks for nothing in `time`.
    pub(super) fn watch(&mut self, time: Duration, window: &Window, cx: &mut Context<Self>) {
        self.guard.engine += 1;
        self.guard.has_asked = false;
        let engine = self.guard.engine;
        cx.spawn_in(window, async move |area, cx| {
            cx.background_executor().timer(time).await;
            let _ = area.update_in(cx, |area, window, cx| {
                let Some(shown) = area.shown.filter(|_| area.guard.is_stuck(engine)) else {
                    return;
                };
                if area.guard.tries == TRIES {
                    return area.log("the engine asks for nothing; given up", cx);
                }
                area.guard.tries += 1;
                area.log("the engine asks for nothing; a new one", cx);
                area.start(shown, window, cx);
            });
        })
        .detach();
    }
}
