//! A field for one line of text or several: caret, selection, clipboard, and the input methods of the system through GPUI's
//! `EntityInputHandler`. Made after GPUI's own example `input.rs` (Apache-2.0).

mod element;
mod input_handler;
mod lines;
mod render;

use std::ops::Range;

use gpui::{
    App, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, KeyBinding, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window, actions,
};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::theme::Theme;
use lines::Lines;

actions!(
    text_field,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Up,
        Down,
        SelectUp,
        SelectDown,
        NewLine,
        Paste,
        Cut,
        Copy
    ]
);

const CONTEXT: &str = "TextField";
/// Of the keys that only a field of several lines has.
const MULTILINE: &str = "TextField && multiline";

/// The text is another one now.
pub struct TextFieldEvent(pub String);

pub struct TextField {
    focus: FocusHandle,
    label: SharedString,
    content: SharedString,
    /// In bytes, always at the bounds of characters.
    selected: Range<usize>,
    is_reversed: bool,
    /// What an input method is still composing.
    marked: Option<Range<usize>>,
    lines: Lines,
    /// How far the text is moved to the left and up.
    scroll: Point<Pixels>,
    is_multiline: bool,
    is_selecting: bool,
    theme: Theme,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextField {
    pub fn bind_keys(cx: &mut App) {
        let context = Some(CONTEXT);
        cx.bind_keys([
            KeyBinding::new("backspace", Backspace, context),
            KeyBinding::new("delete", Delete, context),
            KeyBinding::new("left", Left, context),
            KeyBinding::new("right", Right, context),
            KeyBinding::new("shift-left", SelectLeft, context),
            KeyBinding::new("shift-right", SelectRight, context),
            KeyBinding::new("home", Home, context),
            KeyBinding::new("end", End, context),
            KeyBinding::new("shift-home", SelectHome, context),
            KeyBinding::new("shift-end", SelectEnd, context),
            KeyBinding::new("up", Up, Some(MULTILINE)),
            KeyBinding::new("down", Down, Some(MULTILINE)),
            KeyBinding::new("shift-up", SelectUp, Some(MULTILINE)),
            KeyBinding::new("shift-down", SelectDown, Some(MULTILINE)),
            KeyBinding::new("enter", NewLine, Some(MULTILINE)),
            KeyBinding::new("shift-enter", NewLine, Some(MULTILINE)),
            KeyBinding::new("ctrl-a", SelectAll, context),
            KeyBinding::new("ctrl-v", Paste, context),
            KeyBinding::new("ctrl-c", Copy, context),
            KeyBinding::new("ctrl-x", Cut, context),
        ]);
    }

    /// `selected` is the part to type over, in bytes.
    pub fn new(
        label: String,
        text: String,
        selected: Range<usize>,
        is_multiline: bool,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus: cx.focus_handle(),
            label: label.into(),
            selected,
            content: text.into(),
            is_reversed: false,
            marked: None,
            lines: Lines::default(),
            scroll: Point::default(),
            is_multiline,
            is_selecting: false,
            theme,
        }
    }

    /// Takes over the text of the model, which may be another one than was typed here.
    pub fn follow(
        &mut self,
        text: &str,
        selected: Range<usize>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) {
        if self.content != text {
            self.content = text.to_owned().into();
            self.selected = selected;
            self.is_reversed = false;
            self.marked = None;
        }
        self.theme = theme;
        cx.notify();
    }

    fn caret(&self) -> usize {
        if self.is_reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.is_reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let anchor = if self.is_reversed {
            self.selected.end
        } else {
            self.selected.start
        };
        self.is_reversed = offset < anchor;
        self.selected = offset.min(anchor)..offset.max(anchor);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn before(&self, offset: usize) -> usize {
        let mut starts = self.content.grapheme_indices(true).rev();
        starts
            .find_map(|(start, _)| (start < offset).then_some(start))
            .unwrap_or(0)
    }

    fn after(&self, offset: usize) -> usize {
        let mut starts = self.content.grapheme_indices(true);
        starts
            .find_map(|(start, _)| (start > offset).then_some(start))
            .unwrap_or(self.content.len())
    }

    fn selected_text(&self) -> &str {
        self.content.get(self.selected.clone()).unwrap_or_default()
    }

    /// Puts `text` where `range` is, or the selection, and tells about it.
    fn replace(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selected.clone());
        let before = self.content.get(..range.start).unwrap_or_default();
        let after = self.content.get(range.end..).unwrap_or_default();
        self.content = format!("{before}{text}{after}").into();
        let end = range.start + text.len();
        self.selected = end..end;
        self.is_reversed = false;
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.emit(TextFieldEvent(self.content.to_string()));
        cx.notify();
    }

    fn erase_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(offset, window, cx);
        }
        self.replace(None, "", window, cx);
    }

    fn copy_selected(&self, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.selected_text().to_owned()));
        }
    }

    /// The beginning or the end of the row of the caret.
    fn end_of_row(&self, is_end: bool) -> usize {
        let mut place = self.lines.place_of(self.caret());
        place.x = if is_end { Pixels::MAX } else { Pixels::ZERO };
        self.lines.offset_at(place)
    }

    fn row_from_caret(&self, rows: f32) -> usize {
        let caret = self.caret();
        self.lines.row_from(caret, rows).unwrap_or(caret)
    }

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.is_selecting = true;
        let offset = self.lines.offset_below(event.position);
        if event.click_count > 1 {
            self.move_to(0, window, cx);
            self.select_to(self.content.len(), window, cx);
        } else if event.modifiers.shift {
            self.select_to(offset, window, cx);
        } else {
            self.move_to(offset, window, cx);
        }
    }

    fn dragged(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.select_to(self.lines.offset_below(event.position), window, cx);
        }
    }

    fn released(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }
}
