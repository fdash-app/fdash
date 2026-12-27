//! The rows of a text that are seen, painted cell by cell: each character has the place the model counted for it,
//! whatever font it comes from.

use std::rc::Rc;

use fdash_app_model::text::{PieceMark, PointerAct, TextAct, TextBody, TextPiece};
use fdash_app_model::{Event, Side};
use gpui::{
    App, Bounds, ContentMask, Context, Entity, Font, Hitbox, HitboxBehavior, Hsla, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent,
    SharedString, Styled as _, TextAlign, TextRun, Window, canvas, fill, point, px, size,
};

use super::TextHold;
use crate::theme::Theme;
use crate::views::Root;

/// Beside the text on both sides.
const PAD: Pixels = px(6.0);
/// Lines of a text stand closer than rows of a list.
const LINE_HEIGHT: f32 = 1.5;

/// What a text is drawn with.
struct Look {
    theme: Theme,
    font: Font,
}

/// The measures of a text on the screen.
#[derive(Debug, Clone, Copy)]
struct Grid {
    origin: Point<Pixels>,
    cell: Pixels,
    row: Pixels,
}

impl Grid {
    fn of(bounds: Bounds<Pixels>, look: &Look, window: &Window) -> Self {
        let size = look.theme.sizes.font;
        let system = window.text_system();
        let cell = system.ch_advance(system.resolve_font(&look.font), size);
        Self {
            origin: bounds.origin + point(PAD, px(0.0)),
            // Without the font nothing can be drawn in it either.
            cell: cell.unwrap_or(size / 2.0).max(px(1.0)),
            row: (size * LINE_HEIGHT).round(),
        }
    }

    /// How many rows, and how many whole columns, fit.
    fn fits(self, bounds: Bounds<Pixels>) -> (f64, usize) {
        let width = (bounds.size.width - PAD * 2.0) / self.cell;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "whole columns, at least one"
        )]
        let columns = width.floor().max(1.0) as usize;
        (f64::from(bounds.size.height / self.row), columns)
    }

    /// The row and the column under the pointer.
    fn at(self, pointer: Point<Pixels>) -> (f64, f64) {
        let place = pointer - self.origin;
        (
            f64::from(place.y / self.row),
            f64::from(place.x / self.cell),
        )
    }

    fn x(self, column: f32) -> Pixels {
        self.origin.x + self.cell * column
    }
}

pub fn page(
    root: &Root,
    side: Side,
    body: TextBody,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let look = Rc::new(Look {
        theme: *theme,
        font: root.fixed_font.clone(),
    });
    let measured = Rc::clone(&look);
    let root = cx.entity();
    let told = root.clone();
    let known = body.size;
    canvas(
        move |bounds, window, cx| {
            let grid = Grid::of(bounds, &measured, window);
            let (rows, columns) = grid.fits(bounds);
            if (rows, columns) != known {
                cx.defer(move |cx| send(&told, side, TextAct::Sized { rows, columns }, cx));
            }
            (grid, window.insert_hitbox(bounds, HitboxBehavior::Normal))
        },
        move |bounds, (grid, hitbox), window, cx| {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                paint(&body, grid, bounds, &look, window, cx);
            });
            listen(&root, side, grid, hitbox, window);
        },
    )
    .flex_1()
    .min_h_0()
    .w_full()
}

pub(super) fn send(root: &Entity<Root>, side: Side, act: TextAct, cx: &mut App) {
    root.update(cx, |root, cx| root.send(Event::Text { side, act }, cx));
}

#[expect(clippy::cast_possible_truncation, reason = "GPUI measures in f32")]
const fn part(value: f64) -> f32 {
    value as f32
}

#[expect(clippy::cast_precision_loss, reason = "far fewer columns are seen")]
const fn columns(count: usize) -> f32 {
    count as f32
}

fn paint(
    body: &TextBody,
    grid: Grid,
    bounds: Bounds<Pixels>,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) {
    let colors = look.theme.colors;
    let mut y = bounds.top() - grid.row * part(body.hidden);
    let begin = columns(body.frame.number_columns);
    let text_bounds = Bounds::from_corners(
        point(grid.x(begin) - px(1.0), bounds.top()),
        bounds.bottom_right(),
    );
    for row in &body.rows {
        if let Some(number) = &row.number {
            // Two columns stay free before the text.
            let column = begin - 2.0 - columns(number.len());
            let place = point(grid.x(column), y);
            let line = shape(number, 1, colors.muted_fg, grid, look, window);
            paint_line(&line, place, grid.row, window, cx);
        }
        let mask = ContentMask {
            bounds: text_bounds,
        };
        window.with_content_mask(Some(mask), |window| {
            for piece in &row.pieces {
                let column = begin + columns(piece.column) - part(body.hidden_across);
                let place = point(grid.x(column), y);
                paint_piece(piece, place, grid, look, window, cx);
            }
        });
        y += grid.row;
    }
}

fn paint_piece(
    piece: &TextPiece,
    place: Point<Pixels>,
    grid: Grid,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) {
    let colors = look.theme.colors;
    let (bg, fg) = match piece.mark {
        None => (None, colors.fg),
        Some(PieceMark::Selected) => (Some(colors.selected_bg), colors.fg),
        Some(PieceMark::Found) => (Some(colors.accent_tint), colors.fg),
        Some(PieceMark::Current) => (Some(colors.accent), colors.accent_fg),
    };
    if let Some(bg) = bg {
        let width = grid.cell * columns(piece.columns);
        window.paint_quad(fill(Bounds::new(place, size(width, grid.row)), bg));
    }
    if !piece.text.trim().is_empty() {
        let line = shape(&piece.text, piece.columns_each, fg, grid, look, window);
        paint_line(&line, place, grid.row, window, cx);
    }
}

fn shape(
    text: &str,
    columns_each: usize,
    color: Hsla,
    grid: Grid,
    look: &Look,
    window: &Window,
) -> gpui::ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: look.font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = SharedString::from(text.to_owned());
    let width = grid.cell * columns(columns_each);
    window
        .text_system()
        .shape_line(text, look.theme.sizes.font, &[run], Some(width))
}

fn paint_line(
    line: &gpui::ShapedLine,
    place: Point<Pixels>,
    row: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    // A character that cannot be drawn is left out; the others are still there.
    let _ = line.paint(place, row, TextAlign::Left, None, window, cx);
}

fn listen(root: &Entity<Root>, side: Side, grid: Grid, hitbox: Hitbox, window: &mut Window) {
    let over = hitbox.clone();
    let owner = root.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase.bubble() && over.should_handle_scroll(window) {
            let by = event.delta.pixel_delta(grid.row);
            let act = TextAct::Scrolled {
                rows: f64::from(-by.y / grid.row),
                columns: f64::from(-by.x / grid.cell),
            };
            send(&owner, side, act, cx);
            cx.stop_propagation();
        }
    });
    let owner = root.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.bubble() && event.button == MouseButton::Left && hitbox.is_hovered(window) {
            let (row, column) = grid.at(event.position);
            let clicks = event.click_count;
            hold(&owner, Some(TextHold::Selecting(side)), cx);
            let act = TextAct::Pointer(PointerAct::Pressed {
                row,
                column,
                clicks,
            });
            send(&owner, side, act, cx);
            cx.stop_propagation();
        }
    });
    let owner = root.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase.bubble() && owner.read(cx).text_hold == Some(TextHold::Selecting(side)) {
            if event.pressed_button == Some(MouseButton::Left) {
                let (row, column) = grid.at(event.position);
                send(
                    &owner,
                    side,
                    TextAct::Pointer(PointerAct::Dragged { row, column }),
                    cx,
                );
            } else {
                // Let go outside of the window.
                release(&owner, side, cx);
            }
        }
    });
    let owner = root.clone();
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() && owner.read(cx).text_hold == Some(TextHold::Selecting(side)) {
            release(&owner, side, cx);
        }
    });
}

pub(super) fn hold(root: &Entity<Root>, held: Option<TextHold>, cx: &mut App) {
    root.update(cx, |root, _| root.text_hold = held);
}

fn release(root: &Entity<Root>, side: Side, cx: &mut App) {
    hold(root, None, cx);
    send(root, side, TextAct::Pointer(PointerAct::Released), cx);
}
