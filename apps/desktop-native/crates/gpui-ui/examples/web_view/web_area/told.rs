//! What the web view and its page tell, and what follows from it.

use fdash_app_model::path_dto::to_dto;
use fdash_contracts::{RouteName, VfsPathDto};
use fdash_core_link::RouteRequest;
use fdash_domain::VfsPath;
use fdash_web_view::{Leaving, WebViewEvent};
use futures::channel::oneshot;
use gpui::Context;

use super::{FromWeb, Shown, WebArea};
use crate::frame_host::{Act, FrameHost};
use crate::pages::{ORIGIN, OWN};

impl WebArea {
    pub(super) fn heard(&mut self, event: WebViewEvent, cx: &mut Context<Self>) {
        match event {
            WebViewEvent::Ready => {
                self.log("the browser is ready", cx);
                self.load(cx);
            }
            WebViewEvent::Requested(request, responder) => {
                self.guard.asked();
                let answer = self.answer(&request, cx);
                cx.spawn(async move |_, _| {
                    // Without an answer the request fails when the responder is dropped.
                    if let Some(answer) = answer.await {
                        let _ = responder.answer(&answer);
                    }
                })
                .detach();
            }
            WebViewEvent::Loaded(is_loaded) => self.log(&format!("loaded: {is_loaded:?}"), cx),
            WebViewEvent::Download(url) => self.log(&format!("no download of {url:.60}"), cx),
            WebViewEvent::Refused(url) => self.log(&format!("refused {url}"), cx),
            WebViewEvent::Failed(error) => self.log(&format!("failed: {error}"), cx),
            WebViewEvent::Message(json) => self.messaged(&json, cx),
            WebViewEvent::Key(key) => cx.emit(FromWeb::Key(key)),
            WebViewEvent::FocusCame => {
                self.has_focus = true;
                self.log("focus came", cx);
                cx.notify();
            }
            WebViewEvent::FocusLeaves(way) => cx.emit(FromWeb::Leaves(way)),
            #[cfg(target_os = "linux")]
            WebViewEvent::Picture(picture) => self.pictured(picture, cx),
            #[cfg(target_os = "linux")]
            WebViewEvent::Cursor(name) => {
                self.own.cursor = name;
                cx.notify();
            }
            #[cfg(target_os = "linux")]
            WebViewEvent::Typing(caret) => {
                self.own.caret = caret;
                cx.notify();
            }
            WebViewEvent::Crashed(why) => {
                self.log(&format!("the page crashed: {why}; R loads it again"), cx);
            }
            #[cfg(not(target_os = "linux"))]
            WebViewEvent::Picture(_) | WebViewEvent::Cursor(_) | WebViewEvent::Typing(_) => {}
            WebViewEvent::FocusWent => {
                self.has_focus = false;
                self.log("focus went", cx);
                cx.notify();
            }
        }
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.guard.is_muted) {
            return self.log("the first loading is left out", cx);
        }
        let path = match self.shown {
            None => return,
            Some(Shown::Plugin(plugin, name)) => {
                self.host = self.host_of(plugin, name);
                format!("{OWN}page")
            }
            Some(Shown::Pdf(name, true)) => {
                format!("/api/v1/fs/content?path=/media/{name}&disposition=inline")
            }
            Some(Shown::Pdf(..)) => format!("{OWN}document.pdf"),
            Some(Shown::Probe) => {
                self.host = self.host_of("probe", "a");
                format!("{OWN}page")
            }
        };
        if let Some(view) = &self.view {
            self.act("load", view.load(&format!("{ORIGIN}{path}")), cx);
        }
    }

    fn host_of(&self, plugin: &'static str, name: &str) -> Option<FrameHost> {
        let theme = self.look.tokens.clone();
        Some(FrameHost::new(plugin, file(name)?, name.to_owned(), theme))
    }

    fn messaged(&mut self, json: &str, cx: &mut Context<Self>) {
        let acts = self.host.as_mut().map(|host| host.receive(json));
        for act in acts.into_iter().flatten() {
            match act {
                Act::Post(message) => {
                    self.log(&format!("to the page: {:.60}", message), cx);
                    self.post(&message, cx);
                }
                Act::AskFileUrl(call) => self.ask_file_url(call, cx),
                Act::Key(key) => cx.emit(FromWeb::PageKey(key)),
                Act::LeaveFocus => cx.emit(FromWeb::Leaves(Leaving::Forwards)),
                Act::Refused(what) => self.log(&format!("not accepted: {what}"), cx),
            }
        }
    }

    fn ask_file_url(&self, call: u64, cx: &Context<Self>) {
        let Some(Shown::Plugin(plugin, name)) = self.shown else {
            return;
        };
        let request = RouteRequest {
            route: RouteName::PluginFileUrl,
            params: vec![("id", plugin.to_owned())],
            query: vec![("path", format!("/media/{name}"))],
        };
        let (told, answer) = oneshot::channel();
        self.core.ask(request, move |answer| {
            let _ = told.send(answer);
        });
        cx.spawn(async move |area, cx| {
            let Ok(Ok(answer)) = answer.await else {
                return;
            };
            let _ = area.update(cx, |area, cx| {
                let host = area.host.as_ref();
                if let Some(message) = host.and_then(|host| host.file_url(call, answer)) {
                    area.log("the page got the address of its file", cx);
                    area.post(&message, cx);
                }
            });
        })
        .detach();
    }
}

fn file(name: &str) -> Option<VfsPathDto> {
    let path = VfsPath::parse_text(&format!("/media/{name}")).ok()?;
    Some(to_dto(&path))
}
