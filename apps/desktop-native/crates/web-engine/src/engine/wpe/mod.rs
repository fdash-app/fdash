//! The surface of WPE WebKit, through its platform API (stable since 2.54): a display of ours without a screen.

mod display;
mod input;

use fdash_web_engine::{FromEngine, Look, ToEngine, View};
use glib::prelude::*;
use wpe_platform::{
    DisplayExt as _, SettingsSource, ToplevelExt as _, ToplevelState, ViewExt as _,
};
pub use wpe_webkit as webkit;
use wpe_webkit::{
    Color, NavigationPolicyDecision, NetworkProxyMode, NetworkProxySettings, NetworkSession,
    NetworkSessionExtManual as _, UserContentManager, WebContext, WebView, WebViewExt as _,
};

use super::page::Parts;
use super::pictures::Pictures;
use display::Display;

pub struct Surface {
    display: Display,
}

impl Surface {
    pub fn new(
        pictures: Pictures,
        say: impl Fn(FromEngine) + 'static,
        parts: &Parts<'_>,
    ) -> (Self, WebView) {
        let display = Display::new(pictures, move |caret| say(FromEngine::Typing(caret)));
        let web = WebView::builder()
            .display(&display)
            .web_context(parts.context)
            .network_session(&network())
            .user_content_manager(parts.scripts)
            .settings(parts.settings)
            .default_content_security_policy(parts.policy)
            .build();
        (Self { display }, web)
    }

    pub fn start(&self) {
        if let Some(view) = self.display.view() {
            view.set_visible(true);
            view.map();
            if let Some(toplevel) = view.toplevel() {
                toplevel.state_changed(ToplevelState::ACTIVE);
            }
        }
    }

    pub fn size(&self, _: &WebView, view: View) {
        let size = |n: u32| i32::try_from(n).unwrap_or(1).max(1);
        if let Some(own) = self.display.view() {
            if let Some(toplevel) = own.toplevel() {
                toplevel.scale_changed(view.scale);
                toplevel.resized(size(view.width), size(view.height));
            }
            own.resized(size(view.width), size(view.height));
        }
    }

    pub fn dress(&self, web: &WebView, look: Look) {
        let [red, green, blue] = look.background.map(|part| f64::from(part) / 255.0);
        web.set_background_color(&mut Color::new(red, green, blue, 1.0));
        if let Some(settings) = self.display.settings() {
            let dark = look.is_dark.to_variant();
            let _ = settings.set_value(
                "/wpe-platform/dark-mode",
                Some(&dark),
                SettingsSource::Application,
            );
        }
    }

    pub fn act(&self, _: &WebView, message: ToEngine) {
        let Some(view) = self.display.view() else {
            return;
        };
        match message {
            ToEngine::Shown(is_shown) => {
                view.set_visible(is_shown);
                if is_shown {
                    view.map();
                } else {
                    view.unmap();
                }
            }
            ToEngine::Focus(true) => view.focus_in(),
            ToEngine::Focus(false) => view.focus_out(),
            ToEngine::Pointer(pointer) => input::pointer(view.upcast_ref(), &pointer),
            ToEngine::Scroll(scroll) => input::scroll(view.upcast_ref(), scroll),
            ToEngine::Key(key) => input::key(view.upcast_ref(), key),
            ToEngine::Text(text) => self.display.commit(&text),
            ToEngine::Drawn(_) => view.drawn(),
            ToEngine::Free(slot) => view.free(slot),
            _ => {}
        }
    }
}

/// WebKit puts its processes into bubblewrap by itself here.
pub fn context() -> WebContext {
    WebContext::new()
}

/// Nothing is kept, and what would go to the network goes to a proxy that is not there.
fn network() -> NetworkSession {
    let network = NetworkSession::new_ephemeral();
    let mut nowhere = NetworkProxySettings::new(Some("http://127.0.0.1:1"), &[]);
    network.set_proxy_settings(NetworkProxyMode::Custom, Some(&mut nowhere));
    network
}

/// Hears what scripts of `world` say to `name`, as a text.
pub fn hear(
    scripts: &UserContentManager,
    name: &str,
    world: &str,
    hears: impl Fn(String) + 'static,
) {
    scripts.connect_script_message_received(Some(name), move |_, value| hears(value.to_string()));
    scripts.register_script_message_handler(name, Some(world));
}

pub fn target(navigation: &NavigationPolicyDecision) -> Option<String> {
    let request = navigation.navigation_action()?.request()?;
    request.uri().map(String::from)
}

#[expect(unsafe_code, reason = "the crate has no safe call for it")]
pub fn version() -> String {
    // SAFETY: plain calls that read constants of the library.
    let (major, minor, micro) = unsafe {
        (
            webkit::ffi::webkit_get_major_version(),
            webkit::ffi::webkit_get_minor_version(),
            webkit::ffi::webkit_get_micro_version(),
        )
    };
    format!("WPE WebKit {major}.{minor}.{micro}")
}

/// What the shared part calls.
pub mod traits {
    pub use wpe_webkit::{PermissionRequestExt as _, PolicyDecisionExt as _, WebViewExt as _};
}
