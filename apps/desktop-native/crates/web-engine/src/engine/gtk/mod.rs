//! The surface of WebKitGTK, which Ubuntu and Fedora have and WPE not: an offscreen window of GTK 3. No compositor sees
//! it; GTK only wants a connection to one. Its pages know whole scales only, so another one is their zoom.

mod input;

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use fdash_web_engine::{FromEngine, Look, ToEngine, View};
use gtk::prelude::*;
use gtk::{OffscreenWindow, cairo, gdk};
pub use webkit2gtk as webkit;
use webkit2gtk::{
    NavigationPolicyDecision, NavigationPolicyDecisionExt as _, NetworkProxyMode,
    NetworkProxySettings, URIRequestExt as _, UserContentManager, UserContentManagerExt as _,
    WebContext, WebContextExt as _, WebView, WebViewExt as _, WebsiteDataManagerExt as _,
};

use super::page::Parts;
use super::pictures::Pictures;

pub struct Surface {
    window: OffscreenWindow,
    drawing: Rc<Drawing>,
    scale: Cell<f64>,
}

struct Drawing {
    pictures: RefCell<Pictures>,
    /// The app did not show the last picture yet, and whether the page changed since.
    waits: Cell<bool>,
    is_old: Cell<bool>,
}

impl Drawing {
    /// Takes a picture of the page now, or when the app showed the last one.
    fn draw(&self, web: &WebView) {
        if self.waits.get() {
            self.is_old.set(true);
            return;
        }
        let (width, height) = (web.allocated_width(), web.allocated_height());
        let Ok(mut picture) = cairo::ImageSurface::create(cairo::Format::ARgb32, width, height)
        else {
            return;
        };
        if let Ok(context) = cairo::Context::new(&picture) {
            web.draw(&context);
        }
        let size = |n: i32| u32::try_from(n).unwrap_or(0);
        let sizes = (size(width), size(height), size(picture.stride()));
        if let Ok(data) = picture.data() {
            let whole = vec![[0, 0, sizes.0, sizes.1]];
            self.pictures.borrow_mut().take(sizes, &data, whole);
            self.waits.set(true);
            self.is_old.set(false);
        }
    }

    fn drawn(&self, web: &WebView) {
        self.waits.set(false);
        if self.is_old.get() {
            self.draw(web);
        }
    }
}

impl Surface {
    pub fn new(
        pictures: Pictures,
        _: impl Fn(FromEngine) + 'static,
        parts: &Parts<'_>,
    ) -> (Self, WebView) {
        let web = WebView::builder()
            .web_context(parts.context)
            .user_content_manager(parts.scripts)
            .settings(parts.settings)
            .default_content_security_policy(parts.policy)
            .build();
        let window = OffscreenWindow::new();
        window.add(&web);
        let drawing = Rc::new(Drawing {
            pictures: RefCell::new(pictures),
            waits: Cell::new(false),
            is_old: Cell::new(false),
        });
        let (draws, drawn) = (Rc::clone(&drawing), web.clone());
        window.connect_damage_event(move |_, _| {
            draws.draw(&drawn);
            false
        });
        let surface = Self {
            window,
            drawing,
            scale: Cell::new(1.0),
        };
        (surface, web)
    }

    pub fn start(&self) {
        self.window.show_all();
    }

    pub fn size(&self, web: &WebView, view: View) {
        #[expect(clippy::cast_possible_truncation, reason = "a size on the screen")]
        let size = |n: u32| (f64::from(n.max(1)) * view.scale).round() as i32;
        self.scale.set(view.scale);
        web.set_zoom_level(view.scale);
        web.set_size_request(size(view.width), size(view.height));
        self.window.resize(size(view.width), size(view.height));
    }

    pub fn dress(&self, web: &WebView, look: Look) {
        let [red, green, blue] = look.background.map(|part| f64::from(part) / 255.0);
        web.set_background_color(&gdk::RGBA::new(red, green, blue, 1.0));
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(look.is_dark);
        }
    }

    pub fn act(&self, web: &WebView, message: ToEngine) {
        match message {
            ToEngine::Shown(is_shown) => web.set_visible(is_shown),
            ToEngine::Focus(has_focus) => {
                web.grab_focus();
                input::focus(web, has_focus);
            }
            ToEngine::Pointer(pointer) => input::pointer(web, &pointer, self.scale.get()),
            ToEngine::Scroll(scroll) => input::scroll(web, scroll, self.scale.get()),
            ToEngine::Key(key) => input::key(web, key),
            ToEngine::Text(text) => input::text(web, &text),
            ToEngine::Drawn(_) => self.drawing.drawn(web),
            ToEngine::Free(slot) => self.drawing.pictures.borrow_mut().free(slot),
            _ => {}
        }
    }
}

/// Nothing is kept, and what would go to the network goes to a proxy that is not there.
pub fn context() -> WebContext {
    let _ = gtk::init();
    let context = WebContext::new_ephemeral();
    context.set_sandbox_enabled(true);
    if let Some(data) = context.website_data_manager() {
        let mut nowhere = NetworkProxySettings::new(Some("http://127.0.0.1:1"), &[]);
        data.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut nowhere));
    }
    context
}

/// Hears what scripts of `world` say to `name`, as a text.
pub fn hear(
    scripts: &UserContentManager,
    name: &str,
    world: &str,
    hears: impl Fn(String) + 'static,
) {
    scripts.connect_script_message_received(Some(name), move |_, value| {
        if let Some(value) = value.js_value() {
            hears(value.to_string());
        }
    });
    scripts.register_script_message_handler_in_world(name, world);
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
    format!("WebKitGTK {major}.{minor}.{micro}")
}

/// What the shared part calls.
pub mod traits {
    pub use webkit2gtk::{
        PermissionRequestExt as _, PolicyDecisionExt as _, SecurityManagerExt as _,
        SettingsExt as _, URISchemeRequestExt as _, URISchemeResponseExt as _,
        UserContentManagerExt as _, WebContextExt as _, WebViewExt as _,
    };
}
