//! The one page of this process: what it may load, how it talks with the app, what it is told.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use fdash_web_engine::{Answer, FromEngine, Look, Request, Sender, ToEngine, View};
use glib::prelude::*;

use super::pictures::Pictures;
use super::surface::traits::*;
use super::surface::webkit::{
    LoadEvent, NavigationPolicyDecision, PolicyDecisionType, Settings, URISchemeRequest,
    URISchemeResponse, UserContentInjectedFrames, UserContentManager, UserScript,
    UserScriptInjectionTime, WebContext, WebView,
};
use super::surface::{self, Surface};

const POLICY: &str =
    "default-src fdash: data: blob: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'";
const SCHEME: &str = "fdash";
/// The app's scripts run in a world of their own: the page and the frames in it see neither them nor the way to the app.
const WORLD: &str = "fdash-app";
/// Between the frame with the plugin's page and the app.
const RELAY: &str = r#"
window.addEventListener("message", (event) => {
  const page = document.getElementById("page");
  if (page && event.source === page.contentWindow)
    window.webkit.messageHandlers.app.postMessage(JSON.stringify(event.data));
});
// WPE does not tell that Tab went past the last field: a stop on each side of the frame does.
document.addEventListener("DOMContentLoaded", () => {
  const page = document.getElementById("page");
  if (!page) return;
  for (const side of ["before", "after"]) {
    const stop = document.createElement("div");
    stop.tabIndex = 0;
    stop.style.cssText = "position: fixed; width: 1px; height: 1px; opacity: 0";
    stop.addEventListener("focus", () => {
      stop.blur();
      window.webkit.messageHandlers.leaves.postMessage(side === "after");
    });
    page[side](stop);
  }
});
"#;

type Requests = Rc<RefCell<(u32, HashMap<u32, URISchemeRequest>)>>;

/// What a web view is made of, whatever shows it.
pub struct Parts<'a> {
    pub context: &'a WebContext,
    pub scripts: &'a UserContentManager,
    pub settings: &'a Settings,
    pub policy: &'a str,
}

pub struct Page {
    surface: Surface,
    web: WebView,
    requests: Requests,
}

impl Page {
    pub fn open(sender: Sender, view: View, look: Look) -> Result<Self, String> {
        let say = {
            let sender = sender.clone();
            move |message: FromEngine| {
                let _ = sender.send_from_engine(&message, None);
            }
        };
        let requests = Requests::default();
        let context = surface::context();
        serve(&context, &requests, say.clone());
        let parts = Parts {
            context: &context,
            scripts: &relay(say.clone()),
            settings: &settings(),
            policy: POLICY,
        };
        let (surface, web) = Surface::new(Pictures::new(sender), say.clone(), &parts);
        listen(&web, say.clone());
        surface.dress(&web, look);
        surface.size(&web, view);
        surface.start();
        say(FromEngine::Ready(surface::version()));
        Ok(Self {
            surface,
            web,
            requests,
        })
    }

    pub fn act(&mut self, message: ToEngine) {
        match message {
            ToEngine::Load(url) => self.web.load_uri(&url),
            ToEngine::Post(json) => self.post(&json),
            ToEngine::Answer(answer) => self.answer(answer),
            ToEngine::View(view) => self.surface.size(&self.web, view),
            ToEngine::Look(look) => self.surface.dress(&self.web, look),
            other => self.surface.act(&self.web, other),
        }
    }

    fn post(&self, json: &str) {
        // JSON is a value of JavaScript as it stands.
        let script = format!(
            r#"{{
              const page = document.getElementById("page"), message = {json};
              if (message.type === "focus.enter") page.focus();
              page.contentWindow.postMessage(message, "*");
            }}"#
        );
        let none = None::<&gio::Cancellable>;
        self.web
            .evaluate_javascript(&script, Some(WORLD), None, none, |_| ());
    }

    fn answer(&self, answer: Answer) {
        let request = self.requests.borrow_mut().1.remove(&answer.id);
        let Some(request) = request else {
            return;
        };
        let length = i64::try_from(answer.body.len()).unwrap_or(-1);
        let body = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(answer.body));
        let response = URISchemeResponse::new(&body, length);
        response.set_status(answer.status, None);
        let headers = soup::MessageHeaders::new(soup::MessageHeadersType::Response);
        for (name, value) in &answer.headers {
            if name.eq_ignore_ascii_case("content-type") {
                response.set_content_type(value);
            }
            headers.append(name, value);
        }
        response.set_http_headers(headers);
        request.finish_with_response(&response);
    }
}

/// Everything a page loads is asked of the app.
fn serve(context: &WebContext, requests: &Requests, say: impl Fn(FromEngine) + 'static) {
    let requests = Rc::clone(requests);
    context.register_uri_scheme(SCHEME, move |request| {
        let mut headers = Vec::new();
        if let Some(own) = request.http_headers() {
            own.foreach(|name, value| headers.push((name.to_owned(), value.to_owned())));
        }
        let mut waiting = requests.borrow_mut();
        waiting.0 = waiting.0.wrapping_add(1);
        let id = waiting.0;
        waiting.1.insert(id, request.clone());
        let text = |text: Option<glib::GString>| text.map(String::from).unwrap_or_default();
        say(FromEngine::Request(Request {
            id,
            method: text(request.http_method()),
            url: text(request.uri()),
            headers,
        }));
    });
    if let Some(security) = context.security_manager() {
        security.register_uri_scheme_as_secure(SCHEME);
        security.register_uri_scheme_as_cors_enabled(SCHEME);
    }
}

fn relay(say: impl Fn(FromEngine) + Clone + 'static) -> UserContentManager {
    let manager = UserContentManager::new();
    let told = say.clone();
    surface::hear(&manager, "app", WORLD, move |value| {
        told(FromEngine::Message(value))
    });
    surface::hear(&manager, "leaves", WORLD, move |value| {
        say(FromEngine::Leaves(value == "true"))
    });
    manager.add_script(&UserScript::for_world(
        RELAY,
        UserContentInjectedFrames::TopFrame,
        UserScriptInjectionTime::Start,
        WORLD,
        &[],
        &[],
    ));
    manager
}

/// A page of a plugin is a part of the app and not a browser.
fn settings() -> Settings {
    let settings = Settings::new();
    settings.set_enable_developer_extras(false);
    settings.set_enable_webrtc(false);
    settings.set_enable_media_stream(false);
    settings.set_enable_encrypted_media(false);
    settings.set_enable_html5_database(false);
    settings.set_enable_page_cache(false);
    settings.set_enable_write_console_messages_to_stdout(true);
    settings
}

fn listen(web: &WebView, say: impl Fn(FromEngine) + Clone + 'static) {
    let told = say.clone();
    web.connect_decide_policy(move |_, decision, kind| {
        let navigation = decision.downcast_ref::<NavigationPolicyDecision>();
        let url = navigation.and_then(surface::target);
        match (kind, url) {
            (PolicyDecisionType::Response, _) => return false,
            (PolicyDecisionType::NavigationAction, Some(url))
                if url.starts_with("fdash://app/") =>
            {
                return false;
            }
            (_, url) => told(FromEngine::Refused(url.unwrap_or_default())),
        }
        decision.ignore();
        true
    });
    web.connect_permission_request(|_, request| {
        request.deny();
        true
    });
    let told = say.clone();
    web.connect_load_failed(move |_, _, url, error| {
        told(FromEngine::Loaded(Some(format!("{url}: {error}"))));
        true
    });
    let told = say.clone();
    web.connect_load_changed(move |_, event| {
        if event == LoadEvent::Finished {
            told(FromEngine::Loaded(None));
        }
    });
    web.connect_web_process_terminated(move |_, reason| {
        say(FromEngine::Crashed(format!("{reason:?}")));
    });
}
