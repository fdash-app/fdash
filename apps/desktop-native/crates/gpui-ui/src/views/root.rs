//! The whole window: its layout, and the little state only a drawing has (scroll positions, the text field in use, the
//! place of a menu).

use std::time::Duration;

use fdash_app_model::{App as Model, Event, PointerButton, RowPress, Side, Sides, ThemeChoice};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, Font, InteractiveElement as _,
    IntoElement, KeyDownEvent, KeyUpEvent, MouseButton, ParentElement as _, Pixels, Point, Render,
    Role, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    UniformListScrollHandle, Window, WindowAppearance, div,
};

use super::image::ImageHold;
use super::text::TextHold;
use super::{bars, dialog, header, jobs, list, menu, panel};
use crate::fonts::{fixed_font, ui_font};
use crate::keys::press_of;
use crate::kit::{TextField, TextFieldEvent};
use crate::pictures::Pictures;
use crate::shell::Shell;
use crate::theme::{Theme, Themes};
use crate::web::{Look, WebLayer, ground};

/// How long the right button is held for the menu instead of a mark.
const HOLD: Duration = Duration::from_millis(500);

/// Where a list is scrolled to.
#[derive(Debug, Clone, Default)]
pub struct ListPlace {
    pub scroll: UniformListScrollHandle,
    /// The wish of the model carried out last.
    revealed: u64,
    /// The rows told to the model last.
    seen: usize,
}

pub struct Root {
    shell: Entity<Shell>,
    themes: Themes,
    focus: FocusHandle,
    font: SharedString,
    pub(super) fixed_font: Font,
    pub(super) lists: Sides<ListPlace>,
    /// The field in use with its label, which tells one use from the next.
    pub(super) field: Option<(String, Entity<TextField>)>,
    /// Where the pointer opened the menu; without it a menu opens at the cursor.
    pub(super) pointer: Option<Point<Pixels>>,
    /// The row the right button is held on, until the menu comes.
    held: Option<(RowPress, Task<()>)>,
    pub(super) text_hold: Option<TextHold>,
    pub(super) image_hold: Option<ImageHold>,
    pub(crate) pictures: Pictures,
    pub(crate) web: Entity<WebLayer>,
}

impl Root {
    pub fn bind_keys(cx: &mut gpui::App) {
        TextField::bind_keys(cx);
    }

    pub fn new(
        shell: Entity<Shell>,
        themes: Themes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&shell, window, |root, _, window, cx| {
            root.follow_model(window, cx)
        })
        .detach();
        cx.observe_window_activation(window, |root, window, cx| {
            if window.is_window_active() {
                root.send(Event::WindowFocused, cx);
            }
        })
        .detach();
        cx.observe_window_appearance(window, |root, window, cx| {
            root.follow_look(window, cx);
            cx.notify();
        })
        .detach();
        cx.observe_window_bounds(window, |root, _, cx| root.web.read(cx).moved())
            .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let font = ui_font(&cx.text_system().all_font_names());
        let fixed_font = fixed_font(cx.text_system());
        let is_dark = is_dark(shell.read(cx).theme(), window);
        let colors = themes.of(is_dark).colors;
        let look = Look::of(is_dark, colors.list_bg, &font, &fixed_font.family);
        let owner = shell.clone();
        let web = cx.new(|cx| WebLayer::new(owner, look, window, cx));
        cx.observe(&web, |_, _, cx| cx.notify()).detach();
        Self {
            shell,
            themes,
            focus,
            font,
            fixed_font,
            lists: Sides::default(),
            field: None,
            pointer: None,
            held: None,
            text_hold: None,
            image_hold: None,
            pictures: Pictures::default(),
            web,
        }
    }

    pub(super) fn model<'a>(&self, cx: &'a gpui::App) -> &'a Model {
        &self.shell.read(cx).model
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    pub(super) fn now(&self, cx: &gpui::App) -> u64 {
        self.shell.read(cx).now()
    }

    pub(crate) fn send(&self, event: Event, cx: &mut Context<Self>) {
        self.shell.update(cx, |shell, cx| shell.send(event, cx));
    }

    /// A listener that sends `event`, for a click or a press of any kind.
    pub(super) fn on<E: 'static>(
        event: Event,
        cx: &Context<Self>,
    ) -> impl Fn(&E, &mut Window, &mut gpui::App) + 'static {
        cx.listener(move |root, _: &E, _, cx| {
            cx.stop_propagation();
            root.send(event.clone(), cx);
        })
    }

    /// As [`Self::on`], for what opens a menu where the pointer is.
    pub(super) fn on_at_pointer<E: 'static>(
        event: Event,
        cx: &Context<Self>,
    ) -> impl Fn(&E, &mut Window, &mut gpui::App) + 'static {
        cx.listener(move |root, _: &E, window, cx| {
            cx.stop_propagation();
            root.pointer = Some(window.mouse_position());
            root.send(event.clone(), cx);
        })
    }

    pub(super) fn theme(&self, window: &Window, cx: &gpui::App) -> Theme {
        self.themes.of(is_dark(self.shell.read(cx).theme(), window))
    }

    /// Brings the drawing's own state in line with the model after each event.
    fn follow_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bodies = Side::BOTH.map(|side| (side, self.model(cx).body(side)));
        for (side, body) in &bodies {
            let wish = list::scroll_wish(body);
            let place = self.lists.get_mut(*side);
            if let Some((reveal, row)) = wish
                && reveal != place.revealed
            {
                place.revealed = reveal;
                place.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            }
        }
        self.follow_pictures(&bodies, window, cx);
        self.follow_field(window, cx);
        self.follow_look(window, cx);
        self.web.update(cx, |web, cx| web.follow(window, cx));
        cx.notify();
    }

    fn follow_look(&self, window: &Window, cx: &mut Context<Self>) {
        let is_dark = is_dark(self.shell.read(cx).theme(), window);
        if self.web.read(cx).is_dark() != is_dark {
            let list_bg = self.themes.of(is_dark).colors.list_bg;
            let look = Look::of(is_dark, list_bg, &self.font, &self.fixed_font.family);
            self.web.update(cx, |web, cx| web.dress(look, cx));
        }
    }

    fn follow_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edited) = self.model(cx).edited_text() else {
            self.field = None;
            if !self.focus.is_focused(window) {
                window.focus(&self.focus, cx);
            }
            return;
        };
        let theme = self.theme(window, cx);
        let known = self
            .field
            .as_ref()
            .filter(|(label, _)| *label == edited.label);
        let field = if let Some((_, field)) = known {
            field.clone()
        } else {
            let label = edited.label.clone();
            let field = cx.new(|cx| {
                TextField::new(
                    label,
                    edited.text.clone(),
                    edited.selected.clone(),
                    theme,
                    cx,
                )
            });
            cx.subscribe(&field, |root, _, event: &TextFieldEvent, cx| {
                root.send(Event::TextEdited(event.0.clone()), cx);
            })
            .detach();
            field
        };
        field.update(cx, |field, cx| {
            field.follow(&edited.text, edited.selected, theme, cx)
        });
        let focus = if edited.is_focused {
            field.focus_handle(cx)
        } else {
            self.focus.clone()
        };
        if !focus.is_focused(window) {
            window.focus(&focus, cx);
        }
        self.field = Some((edited.label, field));
    }

    fn key_pressed(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.web.update(cx, |web, cx| web.key(true, key, cx)) {
            return cx.stop_propagation();
        }
        let press = press_of(&event.keystroke);
        let chord = press.chord().unwrap_or_default();
        // The system closes the window with it.
        if chord == "Alt+F4" {
            return;
        }
        if self.model(cx).is_for_field(&chord) {
            return;
        }
        cx.stop_propagation();
        self.pointer = None;
        self.tell_rows_seen(cx);
        self.send(Event::Key(press), cx);
    }

    /// A page is as long as the list, and the list may have another size or place since the last key.
    fn tell_rows_seen(&mut self, cx: &mut Context<Self>) {
        let row = self.themes.light.sizes.row;
        for side in Side::BOTH {
            let place = self.lists.get_mut(side);
            let Some(seen) = list::rows_seen(&place.scroll, row) else {
                continue;
            };
            if seen != place.seen {
                place.seen = seen;
                self.send(Event::RowsSeen { side, count: seen }, cx);
            }
        }
    }

    pub(super) fn row_pressed(&mut self, press: RowPress, window: &Window, cx: &mut Context<Self>) {
        self.pointer = Some(window.mouse_position());
        if press.button != PointerButton::Secondary || press.ctrl {
            return self.send(Event::Row(press), cx);
        }
        let hold = cx.spawn(async move |root, cx| {
            cx.background_executor().timer(HOLD).await;
            // The window may be closed by then.
            let _ = root.update(cx, |root, cx| {
                root.held = None;
                root.send(
                    Event::Row(RowPress {
                        is_held: true,
                        ..press
                    }),
                    cx,
                );
            });
        });
        self.held = Some((press, hold));
    }

    fn right_released(&mut self, cx: &mut Context<Self>) {
        if let Some((press, _)) = self.held.take() {
            self.send(Event::Row(press), cx);
        }
    }
}

fn is_dark(choice: ThemeChoice, window: &Window) -> bool {
    match choice {
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
        ThemeChoice::System => matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "frame-times")]
        crate::frame_times::drawn();
        self.web.update(cx, |web, cx| web.drawing(window, cx));
        let theme = self.theme(window, cx);
        let Theme { colors, sizes } = theme;
        // The spacing of the web app: its `rem` is the size of the text.
        window.set_rem_size(sizes.font);
        let panels = Side::BOTH.map(|side| panel::panel(self, side, &theme, cx));
        div()
            .id("fdash")
            .role(Role::Application)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_pressed))
            .on_key_up(cx.listener(|root, event: &KeyUpEvent, _, cx| {
                root.web
                    .update(cx, |web, cx| web.key(false, &event.keystroke, cx));
            }))
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|root, _, _, cx| root.right_released(cx)),
            )
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .text_color(colors.fg)
            .font_family(self.font.clone())
            .text_size(sizes.font)
            .child(ground(self, colors.list_bg, cx))
            .child(header::header(
                self,
                window.window_decorations(),
                &theme,
                cx,
            ))
            .child(div().flex_1().min_h_0().flex().children(panels))
            .children(jobs::bar(self, &theme, cx))
            .child(bars::status_lines(self, &theme, cx))
            .child(bars::function_keys(self, &theme, cx))
            .children(jobs::list(self, &theme, cx))
            .children(bars::message(self, &theme, cx))
            .children(dialog::dialog(self, &theme, cx))
            .children(menu::menu(self, &theme, window.viewport_size().height, cx))
    }
}
