//! The text of a field with its caret and selection.

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    Hsla, InspectorElementId, LayoutId, PaintQuad, Pixels, Style, TextAlign, TextRun,
    UnderlineStyle, Window, fill, point, px, relative, size,
};

use super::TextField;
use super::lines::Lines;

pub(super) struct TextElement {
    field: Entity<TextField>,
    caret: Hsla,
    selection: Hsla,
}

impl TextElement {
    pub fn new(field: Entity<TextField>, caret: Hsla, selection: Hsla) -> Self {
        Self {
            field,
            caret,
            selection,
        }
    }
}

pub(super) struct Prepared {
    lines: Lines,
    caret: PaintQuad,
    selection: Vec<PaintQuad>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepared;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = if self.field.read(cx).is_multiline {
            relative(1.0).into()
        } else {
            window.line_height().into()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepared {
        let field = self.field.read(cx);
        let style = window.text_style();
        let run = |len: usize, is_marked: bool| TextRun {
            len,
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: is_marked.then_some(UnderlineStyle {
                color: Some(style.color),
                thickness: px(1.0),
                wavy: false,
            }),
            strikethrough: None,
        };
        let length = field.content.len();
        let marked = field.marked.clone().unwrap_or(length..length);
        let runs = [
            run(marked.start, false),
            run(marked.len(), true),
            run(length.saturating_sub(marked.end), false),
        ];
        let runs: Vec<_> = runs.into_iter().filter(|run| run.len > 0).collect();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let width = field.is_multiline.then_some(bounds.size.width);
        let text = field.content.clone();
        let shaped = window
            .text_system()
            .shape_text(text, font_size, &runs, width, None);
        // A text that cannot be laid out leaves the field empty until the next frame.
        let shaped = shaped.unwrap_or_default();
        let mut lines = Lines::new(shaped, window.line_height(), bounds);
        // A long text moves so that its caret is seen, and no further.
        let caret = lines.place_of(field.caret());
        let room = bounds.size - size(px(2.0), lines.row);
        let seen = |scroll: Pixels, at: Pixels, room: Pixels| scroll.max(at - room).min(at);
        let scroll = point(
            seen(field.scroll.x, caret.x, room.width).max(px(0.0)),
            seen(field.scroll.y, caret.y, room.height).max(px(0.0)),
        );
        lines.bounds.origin = bounds.origin - scroll;
        let caret = Bounds::new(lines.bounds.origin + caret, size(px(1.0), lines.row));
        let selected = Some(&field.selected).filter(|selected| !selected.is_empty());
        let areas = selected.map(|selected| lines.areas_of(selected));
        let areas = areas.into_iter().flatten();
        let selection = areas.map(|area| fill(area, self.selection)).collect();
        self.field.update(cx, |field, _| field.scroll = scroll);
        Prepared {
            caret: fill(caret, self.caret),
            selection,
            lines,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        prepared: &mut Prepared,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );
        let is_focused = focus.is_focused(window);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for area in prepared.selection.drain(..).filter(|_| is_focused) {
                window.paint_quad(area);
            }
            for (origin, line) in prepared.lines.iter() {
                // A line that cannot be painted is missing until the next frame.
                let _ = line.paint(
                    origin,
                    prepared.lines.row,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
            if is_focused {
                window.paint_quad(prepared.caret.clone());
            }
        });
        let lines = std::mem::take(&mut prepared.lines);
        self.field.update(cx, |field, _| field.lines = lines);
    }
}
