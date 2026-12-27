//! A described screen in a panel. What stands where and what a press does comes from the screen's model; here is only
//! how it looks.

mod bars;
mod buttons;
mod fields;
mod parts;
mod places;
mod rows;
mod table;
mod texts;

use fdash_app_model::screen::arrange::{Arranged, arranged};
use fdash_app_model::screen::{Id, ScreenView};
use fdash_app_model::view::ScreenPhase;
use fdash_app_model::{App as Model, Event, LiveScreen, ScreenAct, Side, Spot};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, IntoElement, ParentElement as _,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};

use super::Root;
use crate::kit::{ButtonLook, TextField, button};
use crate::theme::Theme;
pub use places::ScreenPlaces;

/// What every part of the drawing needs.
#[derive(Clone, Copy)]
struct Draw<'a, 'b> {
    root: &'a Root,
    model: &'a Model,
    screen: &'a LiveScreen,
    view: &'a ScreenView,
    side: Side,
    theme: Theme,
    /// The field in use, when it is one of this screen.
    field: Option<&'a Entity<TextField>>,
    is_active: bool,
    /// The column that the parts scroll with.
    column: Option<&'a ScrollHandle>,
    cx: &'a Context<'b, Root>,
}

pub fn screen(
    root: &Root,
    side: Side,
    phase: ScreenPhase,
    theme: &Theme,
    cx: &Context<Root>,
) -> AnyElement {
    let is_open = match phase {
        ScreenPhase::Ended {
            text,
            detail,
            retry,
        } => return ended(text, detail, retry, side, theme, cx),
        ScreenPhase::Open => true,
        ScreenPhase::Opening(text) => {
            let is_drawn = root.model(cx).screen(side);
            if is_drawn.is_none_or(|screen| screen.client.view().is_none()) {
                let line = div().p_4().text_color(theme.colors.muted_fg);
                return line.child(text).into_any_element();
            }
            false
        }
    };
    let Some(draw) = Draw::of(root, side, theme, cx) else {
        return div().into_any_element();
    };
    let Arranged {
        blocks,
        footer,
        dialog,
        primary,
    } = arranged(&draw.view.screen);
    let main = draw.column("main", &blocks, primary.as_ref(), draw.notices());
    let covered =
        fdash_app_model::screen::arrange::is_covered(&draw.view.screen, draw.screen.width());
    let footer = footer.filter(|_| !covered);
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .child(places::width_of_tab(side, draw.screen.width(), theme, cx))
        .when(!is_open, |screen| screen.opacity(0.6))
        .child(main)
        .children(footer.map(|footer| draw.footer(&footer, primary.as_ref())))
        .children(dialog.and_then(|dialog| draw.dialog(&dialog, primary.as_ref())))
        .into_any_element()
}

fn ended(
    text: String,
    detail: String,
    retry: String,
    side: Side,
    theme: &Theme,
    cx: &Context<Root>,
) -> AnyElement {
    let act = ScreenAct::Retry;
    let press = Root::on::<ClickEvent>(Event::Screen { side, act }, cx);
    let retry = button("screen-retry", retry, ButtonLook::Primary, true, theme);
    let detail = div().text_color(theme.colors.muted_fg).child(detail);
    column()
        .p_4()
        .items_start()
        .child(div().text_color(theme.colors.danger).child(text))
        .child(detail)
        .child(retry.on_click(press))
        .into_any_element()
}

impl<'a, 'b> Draw<'a, 'b> {
    /// `None` before the first drawing came.
    fn of(root: &'a Root, side: Side, theme: &Theme, cx: &'a Context<'b, Root>) -> Option<Self> {
        let model = root.model(cx);
        let screen = model.screen(side)?;
        let is_active = model.active_side() == side;
        let field = root.field.as_ref().filter(|(key, _)| screen.is_key(key));
        Some(Self {
            root,
            model,
            screen,
            view: screen.client.view()?,
            side,
            theme: *theme,
            field: field.filter(|_| is_active).map(|(_, field)| field),
            is_active,
            column: None,
            cx,
        })
    }

    fn event(&self, act: ScreenAct) -> Event {
        Event::Screen {
            side: self.side,
            act,
        }
    }

    fn on<E: 'static>(&self, act: ScreenAct) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        Root::on::<E>(self.event(act), self.cx)
    }

    fn on_at_pointer<E: 'static>(
        &self,
        act: ScreenAct,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        Root::on_at_pointer::<E>(self.event(act), self.cx)
    }

    fn has_focus(&self, spot: &Spot) -> bool {
        self.is_active && self.screen.has_focus(spot)
    }

    fn has_part_focus(&self, id: &Id) -> bool {
        self.has_focus(&Spot::Part(id.clone()))
    }

    /// Remembers where the place with the focus is, and scrolls to it once.
    fn mark(&self, is_focused: bool) -> Option<impl IntoElement + use<>> {
        is_focused.then(|| self.root.screens.mark(self.screen, self.column, self.cx))
    }

    fn text(&self, key: &str) -> String {
        self.model.text(key)
    }
}

fn column() -> Div {
    div().flex().flex_col().gap_2()
}

fn row() -> Div {
    div().flex().items_center().gap_2()
}

/// The name of an element for GPUI; `part` tells the parts of one element.
fn name(id: &Id, part: impl std::fmt::Display) -> SharedString {
    format!("{} {part}", id.to_string_lossy()).into()
}
