//! What a web view tells, as acts of its page for the model.

use fdash_app_model::PageAct;
use fdash_app_model::page::PAGE_ORIGIN;
use fdash_web_view::WebViewEvent;
use gpui::Context;

use super::relay::RELAY;
use super::{ALT, WebLayer};
use crate::shell::random_word;

impl WebLayer {
    pub(super) fn heard(&mut self, page: u64, event: WebViewEvent, cx: &mut Context<Self>) {
        let act = match event {
            WebViewEvent::Ready => return self.load(page, cx),
            WebViewEvent::Requested(request, responder) => {
                return self.serve(page, request, responder, cx);
            }
            WebViewEvent::Message(json) => PageAct::Said(json),
            WebViewEvent::FocusCame => PageAct::FocusCame,
            WebViewEvent::FocusWent => PageAct::FocusWent,
            // Alt goes to neither: alone it would open a menu of the browser.
            WebViewEvent::Key(key) if key.code == ALT => return,
            WebViewEvent::Key(_) | WebViewEvent::FocusLeaves(_) => PageAct::FocusTaken,
            WebViewEvent::Failed(error) | WebViewEvent::Crashed(error) => {
                return self.fail(page, error, cx);
            }
            // A page that does not load meets its start limit; what it may not do has no further answer.
            WebViewEvent::Loaded(_) | WebViewEvent::Refused(_) | WebViewEvent::Download(_) => {
                return;
            }
            #[cfg(target_os = "linux")]
            event => return self.handed(page, event, cx),
            #[cfg(not(target_os = "linux"))]
            WebViewEvent::Picture(_) | WebViewEvent::Cursor(_) | WebViewEvent::Typing(_) => return,
        };
        self.send(page, act, cx);
    }

    fn load(&mut self, page: u64, cx: &mut Context<Self>) {
        let Some(browser) = self.browsers.get(&page) else {
            return;
        };
        let stage = browser.stage;
        let token = match random_word() {
            Ok(token) => token,
            Err(error) => return self.fail(page, error, cx),
        };
        let made = PageAct::Made {
            token,
            size: stage.size,
            pixel_ratio: stage.scale,
        };
        self.send(page, made, cx);
        let loading = self.browsers.get(&page).map(|browser| {
            let relay = format!("{PAGE_ORIGIN}{RELAY}");
            browser.view.load(&relay)
        });
        match loading {
            Some(Err(error)) => self.fail(page, error, cx),
            _ => self.watch(page, cx),
        }
    }
}
