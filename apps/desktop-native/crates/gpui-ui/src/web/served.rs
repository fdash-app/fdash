//! The requests of the pages: the relay is served here, the rest by the core.

use fdash_app_model::page::PAGE_ORIGIN;
use fdash_core_link::FileRequest;
use fdash_web_view::{Answer, Request, Responder};
use futures::channel::oneshot;
use gpui::Context;

use super::WebLayer;
use super::relay::{RELAY, relay_page};
use crate::shell::random_word;

/// The most of a file in one answer: a web view takes a body as a whole, so a longer range is cut.
const PART: u64 = 4 * 1024 * 1024;

impl WebLayer {
    pub(super) fn serve(
        &mut self,
        page: u64,
        mut request: Request,
        responder: Responder,
        cx: &Context<Self>,
    ) {
        if let Some(browser) = self.browsers.get_mut(&page) {
            browser.guard.has_asked = true;
        }
        let path = request.url.strip_prefix(PAGE_ORIGIN).unwrap_or_default();
        let path = path.split('#').next().unwrap_or_default().to_owned();
        if path == RELAY {
            if let (Some(browser), Ok(nonce)) = (self.browsers.get(&page), random_word()) {
                let background = self.look.background_text();
                let view = &browser.page;
                let answer = relay_page(&view.address, &view.label, &background, &nonce);
                // Without an answer the start limit of the page tells the user.
                let _ = responder.answer(&answer);
            }
            return;
        }
        let Some(home) = self.shell.read(cx).web_home() else {
            return;
        };
        request.bound_range(PART);
        let (told, answer) = oneshot::channel();
        let asked = FileRequest {
            method: request.method,
            path,
            headers: request.headers,
        };
        home.core.fetch(asked, move |answer| {
            // Nobody waits once the page is closed.
            let _ = told.send(answer);
        });
        cx.spawn(async move |_, _| {
            // Without an answer the request fails when the responder is dropped.
            if let Ok(Ok(answer)) = answer.await {
                let _ = responder.answer(&Answer {
                    status: answer.status,
                    headers: answer.headers,
                    body: answer.body,
                });
            }
        })
        .detach();
    }
}
