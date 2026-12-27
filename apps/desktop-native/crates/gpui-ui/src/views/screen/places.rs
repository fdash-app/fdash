//! What the drawing of screens keeps by itself: where tables are scrolled to, and where the place with the focus is.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use fdash_app_model::screen::Id;
use fdash_app_model::{Event, LiveScreen, ScreenAct, Side, Spot};
use gpui::{
    Bounds, Context, IntoElement, Pixels, ScrollHandle, ScrollStrategy, Styled as _,
    UniformListScrollHandle, canvas,
};

use super::super::Root;
use crate::theme::Theme;

#[derive(Default)]
pub struct ScreenPlaces {
    /// By the tab and the table; the number is that of the wish carried out last.
    tables: HashMap<(String, Id), (UniformListScrollHandle, u64)>,
    /// The place with the focus, for a menu that a key opens.
    pub spot: Rc<Cell<Bounds<Pixels>>>,
    /// The columns that scroll, by the tab and the name of the column.
    columns: RefCell<HashMap<(String, String), ScrollHandle>>,
    /// The place with the focus that was scrolled to last.
    shown: RefCell<Option<(String, Spot)>>,
}

impl ScreenPlaces {
    pub fn scroll(&self, tab: &str, table: &Id) -> UniformListScrollHandle {
        let place = self.tables.get(&(tab.to_owned(), table.clone()));
        place.map(|(scroll, _)| scroll.clone()).unwrap_or_default()
    }

    pub fn column(&self, tab: &str, column: &str) -> ScrollHandle {
        let mut columns = self.columns.borrow_mut();
        let place = columns.entry((tab.to_owned(), column.to_owned()));
        place.or_default().clone()
    }

    pub fn mark(
        &self,
        screen: &LiveScreen,
        column: Option<&ScrollHandle>,
        cx: &Context<Root>,
    ) -> impl IntoElement + use<> {
        let now = screen
            .focus()
            .map(|spot| (screen.tab().to_owned(), spot.clone()));
        let is_new = self.shown.replace(now.clone()) != now;
        let column = column.filter(|_| is_new).cloned();
        let (spot, root) = (Rc::clone(&self.spot), cx.entity());
        let mark = canvas(
            move |bounds, _, cx| {
                spot.set(bounds);
                if column.is_some_and(|column| scroll_to(&column, bounds)) {
                    cx.defer(move |cx| root.update(cx, |_, cx| cx.notify()));
                }
            },
            |_, (), _, _| (),
        );
        mark.absolute().inset_0()
    }
}

/// Moves a column so that a place in it is seen, and no further. Whether it moved.
fn scroll_to(column: &ScrollHandle, place: Bounds<Pixels>) -> bool {
    let room = column.bounds();
    let above = room.top() - place.top();
    let below = place.bottom() - room.bottom();
    let zero = gpui::px(0.0);
    let by = if above > zero {
        above
    } else if below > zero {
        -below.min(-above)
    } else {
        return false;
    };
    let mut offset = column.offset();
    offset.y += by;
    column.set_offset(offset);
    true
}

impl Root {
    /// Shows the cursor of a table where a key asked for it.
    pub(in crate::views) fn follow_screens(&mut self, cx: &Context<Self>) {
        let model = self.model(cx).screen_tables();
        let is_open = |tab: &String| self.model(cx).live_screen(tab).is_some();
        let open = |(tab, _): &(String, String), _: &mut ScrollHandle| is_open(tab);
        self.screens.columns.borrow_mut().retain(open);
        let places = &mut self.screens.tables;
        places.retain(|key, _| model.iter().any(|(known, ..)| known == key));
        for (key, cursor, asked) in &model {
            let (scroll, done) = places.entry(key.clone()).or_default();
            if asked != done {
                *done = *asked;
                if let Ok(cursor) = usize::try_from(*cursor) {
                    scroll.scroll_to_item(cursor, ScrollStrategy::Nearest);
                }
            }
        }
    }
}

/// Tells the model how wide the tab is.
pub fn width_of_tab(
    side: Side,
    known: f64,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let rem = theme.sizes.font;
    let root = cx.entity();
    let measure = canvas(
        move |bounds, _, cx| {
            let width = f64::from(bounds.size.width / rem);
            if (width - known).abs() > 0.01 {
                let act = ScreenAct::Width(width);
                cx.defer(move |cx| {
                    root.update(cx, |root, cx| root.send(Event::Screen { side, act }, cx))
                });
            }
        },
        |_, (), _, _| (),
    );
    measure.absolute().inset_0()
}

/// Tells the model which rows are on the screen, and how wide the table is.
pub fn rows_shown(
    side: Side,
    table: &Id,
    scroll: UniformListScrollHandle,
    (row, count): (Pixels, i64),
    known: ((i64, i64), Option<f64>),
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let rem = theme.sizes.font;
    let table = table.clone();
    let root = cx.entity();
    let measure = canvas(
        move |bounds, _, cx| {
            let top = -scroll.0.borrow().base_handle.offset().y;
            #[expect(clippy::cast_possible_truncation, reason = "whole rows")]
            let rows = |height: f32| height as i64;
            let first = rows((top / row).floor()).clamp(0, count);
            let end = rows(((top + bounds.size.height) / row).ceil()).clamp(first, count);
            let width = f64::from(bounds.size.width / rem);
            let (seen, was) = known;
            if seen != (first, end) || was.is_none_or(|was| (was - width).abs() > 0.01) {
                let act = ScreenAct::RowsSeen {
                    table,
                    first,
                    end,
                    width,
                };
                cx.defer(move |cx| {
                    root.update(cx, |root, cx| root.send(Event::Screen { side, act }, cx))
                });
            }
        },
        |_, (), _, _| (),
    );
    measure.absolute().inset_0()
}
