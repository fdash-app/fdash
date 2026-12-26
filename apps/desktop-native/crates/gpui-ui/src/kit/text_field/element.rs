//! The line of a text field with its caret and selection.

use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, Hsla,
    InspectorElementId, LayoutId, PaintQuad, Pixels, ShapedLine, Style, TextAlign, TextRun,
    UnderlineStyle, Window, fill, point, px, relative, size,
};

use super::TextField;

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
    line: ShapedLine,
    bounds: Bounds<Pixels>,
    caret: PaintQuad,
    selection: Option<PaintQuad>,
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
        style.size.height = window.line_height().into();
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
        let line = window
            .text_system()
            .shape_line(field.content.clone(), font_size, &runs, None);
        // A long text moves so that its caret is seen.
        let caret = line.x_for_index(field.caret());
        let shift = (caret - bounds.size.width + px(2.0)).max(px(0.0));
        let bounds = Bounds::new(point(bounds.left() - shift, bounds.top()), bounds.size);
        let corner = |x: Pixels, y: Pixels| point(bounds.left() + x, y);
        let selected = field.selected.clone();
        Prepared {
            caret: fill(
                Bounds::new(
                    corner(caret, bounds.top()),
                    size(px(1.0), bounds.size.height),
                ),
                self.caret,
            ),
            selection: (!selected.is_empty()).then(|| {
                fill(
                    Bounds::from_corners(
                        corner(line.x_for_index(selected.start), bounds.top()),
                        corner(line.x_for_index(selected.end), bounds.bottom()),
                    ),
                    self.selection,
                )
            }),
            line,
            bounds,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        prepared: &mut Prepared,
        window: &mut Window,
        cx: &mut App,
    ) {
        let bounds = prepared.bounds;
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );
        let selection = prepared.selection.take();
        if let Some(selection) = selection.filter(|_| focus.is_focused(window)) {
            window.paint_quad(selection);
        }
        let height = window.line_height();
        // A line that cannot be painted leaves the field empty until the next frame.
        let _ = prepared
            .line
            .paint(bounds.origin, height, TextAlign::Left, None, window, cx);
        if focus.is_focused(window) {
            window.paint_quad(prepared.caret.clone());
        }
        let layout = (prepared.line.clone(), bounds);
        self.field
            .update(cx, |field, _| field.layout = Some(layout));
    }
}
