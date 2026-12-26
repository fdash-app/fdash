//! The window of the trial: a column drawn by GPUI, a splitter and the web view.

mod over;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use fdash_core_link::CoreLink;
use fdash_gpui_ui::theme::Themes;
use fdash_web_view::{Key, Leaving};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    Pixels, Render, SharedString, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::guide::STEPS;
use crate::look::Look;
use crate::stop;
use crate::web_area::{FromWeb, Shown, WebArea};

const F10: u16 = 0x79;
const ALT: u16 = 0x12;
const F6: u16 = 0x75;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Over {
    Menu,
    MenuWithoutHole,
    Tooltip,
    Dialog,
}

pub struct Trial {
    area: Entity<WebArea>,
    folder: PathBuf,
    focus: FocusHandle,
    themes: Themes,
    is_dark: bool,
    left: Pixels,
    is_dragging: bool,
    over: Option<Over>,
    log: Vec<SharedString>,
    start: Instant,
}

impl Trial {
    pub fn new(
        core: CoreLink,
        folder: PathBuf,
        themes: Themes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let look = Look::of(false).unwrap_or_else(|error| stop(&error));
        #[cfg(target_os = "linux")]
        let own = WebArea::own(window, cx);
        let user_data = folder.join("web-view");
        let area = cx.new(|_| {
            // Alt alone, F6 and F10 belong to the app; a page of a plugin hands back the others itself.
            let is_app_key = |key: &Key| [ALT, F6, F10].contains(&key.code);
            WebArea::new(
                Rc::new(core),
                user_data,
                look,
                is_app_key,
                #[cfg(target_os = "linux")]
                own,
            )
        });
        cx.subscribe_in(&area, window, |trial, _, event, window, cx| match event {
            FromWeb::Log(text) => trial.say(text, cx),
            FromWeb::Key(key) => {
                trial.say(&format!("app key {:#x} from the page", key.code), cx);
                if key.code == F10 {
                    trial.lay(Some(Over::Menu), cx);
                }
                if key.code != ALT {
                    trial.take_focus(window, cx);
                }
            }
            FromWeb::PageKey(key) => {
                trial.say(&format!("{key} from the page's protocol"), cx);
                trial.take_focus(window, cx);
            }
            FromWeb::Leaves(way) => {
                trial.say(&format!("the focus leaves the page: {way:?}"), cx);
                trial.take_focus(window, cx);
            }
        })
        .detach();
        cx.observe_window_bounds(window, |trial, _, cx| {
            if let Some(view) = trial.area.read(cx).view() {
                let _ = view.moved();
            }
        })
        .detach();
        // Ending the app does not drop its parts, and the browser would live on for up to 20 seconds.
        let closing = area.clone();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, WebArea::close);
            true
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            area,
            folder,
            focus,
            themes,
            is_dark: false,
            left: px(420.0),
            is_dragging: false,
            over: None,
            log: Vec::new(),
            start: Instant::now(),
        }
    }

    #[expect(clippy::print_stderr, reason = "what the trial finds out")]
    pub fn say(&mut self, text: &str, cx: &mut Context<Self>) {
        eprintln!("{:6} {text}", self.start.elapsed().as_millis());
        self.log.push(SharedString::from(text.to_owned()));
        let first = self.log.len().saturating_sub(12);
        self.log.drain(..first);
        cx.notify();
    }

    fn take_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.area.update(cx, WebArea::leave);
        self.focus.focus(window, cx);
    }

    /// Writes what GPUI draws, without the page: width, height (4 bytes each), then red, green, blue, alpha. A session
    /// without a screen shows it in no other way.
    fn save_drawing(&mut self, window: &Window, cx: &mut Context<Self>) {
        let file = self.folder.join("drawing.rgba");
        let saved = window
            .render_to_image()
            .map_err(|error| error.to_string())
            .and_then(|picture| {
                let (width, height) = picture.dimensions();
                let sizes = [width.to_le_bytes(), height.to_le_bytes()].concat();
                let bytes = [sizes, picture.into_raw()].concat();
                std::fs::write(file, bytes).map_err(|error| error.to_string())
            });
        self.say(&format!("drawing saved: {saved:?}"), cx);
    }

    fn lay(&mut self, over: Option<Over>, cx: &mut Context<Self>) {
        let is_dialog = over == Some(Over::Dialog);
        let is_below = self.area.read(cx).is_below;
        if is_below {
            // A tooltip wants no mouse; a menu and a dialog want all of it, also the click beside them.
            let has_mouse = over.is_none() || over == Some(Over::Tooltip);
            self.area.read(cx).take_mouse(has_mouse);
        } else if is_dialog != (self.over == Some(Over::Dialog)) {
            self.area.update(cx, |area, cx| area.freeze(is_dialog, cx));
        }
        self.over = over;
        if over.is_none() {
            self.area.read(cx).cut(&[]);
        }
        cx.notify();
    }

    fn key_pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        self.say(&format!("key {key} in the app"), cx);
        let shown = match key {
            "1" => Some(Shown::Plugin("pdf-viewer", "Report.pdf")),
            "2" => Some(Shown::Plugin("text-viewer", "Notes.txt")),
            "3" => Some(Shown::Pdf("Report.pdf", true)),
            "4" => Some(Shown::Pdf("Report.pdf", false)),
            "5" => Some(Shown::Probe),
            "6" => {
                self.area.update(cx, |area, _| area.guard.is_muted = true);
                Some(Shown::Plugin("text-viewer", "Notes.txt"))
            }
            _ => None,
        };
        if let Some(shown) = shown {
            self.area
                .update(cx, |area, cx| area.open(shown, window, cx));
            return;
        }
        match key {
            "p" => self.save_drawing(window, cx),
            "r" => self.area.update(cx, WebArea::load),
            "0" => self.area.update(cx, WebArea::close),
            "s" => self.area.update(cx, WebArea::rest),
            "m" | "f10" => self.lay(Some(Over::Menu), cx),
            "w" => self.lay(Some(Over::MenuWithoutHole), cx),
            "t" => self.lay(Some(Over::Tooltip), cx),
            "d" => self.lay(Some(Over::Dialog), cx),
            "escape" => self.lay(None, cx),
            "l" => {
                self.is_dark = !self.is_dark;
                match Look::of(self.is_dark) {
                    Ok(look) => self.area.update(cx, |area, cx| area.dress(look, cx)),
                    Err(error) => self.say(&error, cx),
                }
            }
            "tab" => {
                let way = if event.keystroke.modifiers.shift {
                    Leaving::Backwards
                } else {
                    Leaving::Forwards
                };
                self.area.update(cx, |area, cx| area.focus(way, window, cx));
            }
            _ => {}
        }
    }
}

fn guide(muted: Hsla) -> impl IntoElement {
    let steps = STEPS.iter().map(|(act, look)| {
        div()
            .pb_1()
            .child(div().font_weight(FontWeight::BOLD).child(*act))
            .child(div().text_color(muted).child(*look))
    });
    div().flex_none().pb_2().children(steps)
}

impl Render for Trial {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = if self.is_dark {
            self.themes.dark
        } else {
            self.themes.light
        };
        let colors = theme.colors;
        let has_page_focus = self.area.read(cx).has_focus;
        let is_below = self.area.read(cx).is_below;
        let splitter = div()
            .id("splitter")
            .w(px(6.0))
            .h_full()
            .flex_none()
            .bg(colors.border)
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|trial, _, _, _| trial.is_dragging = true),
            );
        let log = div()
            .w(self.left)
            .flex_none()
            .p_2()
            .overflow_hidden()
            .bg(colors.surface)
            .text_size(px(12.0))
            .child(guide(colors.muted_fg))
            .children(self.log.iter().cloned());
        div()
            .id("trial")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .font_family(if cfg!(windows) { "Segoe UI" } else { "Inter" })
            // A page below the window shows only where nothing is drawn.
            .when(!is_below, |trial| trial.bg(colors.surface))
            .text_color(colors.fg)
            .on_key_down(cx.listener(Self::key_pressed))
            .capture_any_mouse_down(cx.listener(|trial, _, window, cx| {
                // Windows leaves the keyboard with the page when the app's part is clicked.
                if trial.area.read(cx).has_focus {
                    trial.take_focus(window, cx);
                }
            }))
            .on_mouse_move(cx.listener(|trial, event: &MouseMoveEvent, _, cx| {
                if trial.is_dragging {
                    trial.left = event.position.x.max(px(100.0));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|trial, _: &MouseUpEvent, _, _| trial.is_dragging = false),
            )
            .child(
                div()
                    .h(px(36.0))
                    .flex_none()
                    .px_3()
                    .flex()
                    .items_center()
                    .bg(colors.header_bg)
                    .child(if is_below {
                        "fdash: drawn by GPUI, the page by the web engine below the window"
                    } else {
                        "fdash: drawn by GPUI, the page by the web engine"
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(log)
                    .child(splitter)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .border_2()
                            .border_color(colors.border)
                            .when(has_page_focus, |frame| {
                                frame.border_color(colors.focus_ring)
                            })
                            .child(self.area.clone()),
                    ),
            )
            .child(
                div()
                    .h(px(24.0))
                    .flex_none()
                    .px_3()
                    .bg(colors.statusbar_bg)
                    .child(if has_page_focus {
                        "The page has the focus"
                    } else {
                        "The app has the focus"
                    }),
            )
            .children(self.over(&theme, cx))
    }
}
