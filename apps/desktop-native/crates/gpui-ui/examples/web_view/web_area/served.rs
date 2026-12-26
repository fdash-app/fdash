//! The requests of the pages: a few are answered here, the rest goes to the core.

use fdash_core_link::FileRequest;
use fdash_web_view::{Answer, Request};
use futures::channel::oneshot;
use gpui::Context;

use super::{Shown, WebArea};
use crate::pages::{ORIGIN, OWN, frame_page, probe_page, version_of};

/// The most of a file in one answer: WebView2 wants the whole body at once, so an open range is cut.
const PART: u64 = 4 * 1024 * 1024;

impl WebArea {
    /// Answers from the app or asks the core.
    pub(super) fn answer(
        &self,
        request: &Request,
        cx: &mut Context<Self>,
    ) -> impl Future<Output = Option<Answer>> + use<> {
        let path = request.url.strip_prefix(ORIGIN).unwrap_or_default();
        let path = path.split('#').next().unwrap_or_default().to_owned();
        let own = match (path.strip_prefix(OWN), self.shown) {
            (Some("page"), Some(Shown::Plugin(plugin, _))) => Some(frame_page(
                &format!(
                    "{ORIGIN}/api/v1/plugins/{plugin}/{}/assets/dist/ui/index.html{}",
                    version_of(plugin),
                    self.look.fragment()
                ),
                &self.look.background_text(),
            )),
            (Some("page"), Some(Shown::Probe)) => Some(frame_page(
                &format!("{ORIGIN}{OWN}probe"),
                &self.look.background_text(),
            )),
            (Some("probe"), _) => Some(probe_page()),
            _ => None,
        };
        let bare = match (path.as_str(), self.shown) {
            ("/native/document.pdf", Some(Shown::Pdf(name, _))) => Some(name),
            _ => None,
        };
        let path = bare.map_or(path, |name| {
            format!("/api/v1/fs/content?path=/media/{name}&disposition=inline")
        });
        let mut headers = request.headers.clone();
        for (name, value) in &mut headers {
            if name.eq_ignore_ascii_case("range") {
                *value = bounded(value);
            }
        }
        let (told, answer) = oneshot::channel();
        if own.is_none() {
            let request = FileRequest {
                method: request.method.clone(),
                path: path.clone(),
                headers,
            };
            self.core.fetch(request, move |answer| {
                let _ = told.send(answer);
            });
        }
        let shown_path: String = path.chars().take(70).collect();
        cx.spawn(async move |area, cx| {
            if own.is_some() {
                return own;
            }
            let answer = answer.await.ok()?.ok()?;
            let kind = answer
                .headers
                .iter()
                .find(|(name, _)| name == "content-type");
            let kind = kind.map_or("", |(_, kind)| kind.as_str());
            let text = format!(
                "{} {shown_path}, {} bytes, {kind}",
                answer.status,
                answer.body.len()
            );
            let _ = area.update(cx, |area, cx| area.log(&text, cx));
            let mut headers = answer.headers;
            if bare.is_some() {
                headers.retain(|(name, _)| {
                    ["content-type", "content-range", "accept-ranges"].contains(&name.as_str())
                });
            }
            Some(Answer {
                status: answer.status,
                headers,
                body: answer.body,
            })
        })
    }
}

/// A range without an end, or a long one, ends after [`PART`]; the browser asks for the rest.
fn bounded(range: &str) -> String {
    let parsed = || {
        let (first, last) = range.strip_prefix("bytes=")?.split_once('-')?;
        let first: u64 = first.parse().ok()?;
        let most = first.saturating_add(PART - 1);
        let last = last.parse().map_or(most, |last: u64| last.min(most));
        Some(format!("bytes={first}-{last}"))
    };
    parsed().unwrap_or_else(|| range.to_owned())
}
