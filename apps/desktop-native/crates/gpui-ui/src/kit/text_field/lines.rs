//! The lines of a text as they were laid out last, and which place in it is where.

use std::ops::Range;

use gpui::{Bounds, Pixels, Point, WrappedLine, point, px, size};

#[derive(Default)]
pub(super) struct Lines {
    /// Each with the place in bytes where it begins, and how far below the first it stands.
    lines: Vec<(usize, WrappedLine, Pixels)>,
    /// The height of a row; a wrapped line has several.
    pub row: Pixels,
    /// Where the text begins, which may be above and left of its field, and the size of the field.
    pub bounds: Bounds<Pixels>,
}

impl Lines {
    pub fn new(
        shaped: impl IntoIterator<Item = WrappedLine>,
        row: Pixels,
        bounds: Bounds<Pixels>,
    ) -> Self {
        let (mut start, mut top) = (0, px(0.0));
        let lines = shaped.into_iter().map(|line| {
            let place = (start, top);
            start += line.len() + 1;
            top += line.size(row).height;
            (place.0, line, place.1)
        });
        let lines = lines.collect();
        Self { lines, row, bounds }
    }

    /// Where a place of the text is, from where the text begins.
    pub fn place_of(&self, offset: usize) -> Point<Pixels> {
        let mut lines = self.lines.iter().rev();
        let line = lines.find(|(start, ..)| *start <= offset);
        let place = line.and_then(|(start, line, top)| {
            let place = line.position_for_index((offset - start).min(line.len()), self.row)?;
            Some(point(place.x, place.y + *top))
        });
        place.unwrap_or_default()
    }

    /// The place of the text closest to a point, from where the text begins.
    pub fn offset_at(&self, place: Point<Pixels>) -> usize {
        let y = place.y.max(px(0.0));
        let mut lines = self.lines.iter().rev();
        let Some((start, line, top)) = lines.find(|(.., top)| *top <= y) else {
            return 0;
        };
        let below = (y - *top).min(line.size(self.row).height - px(1.0));
        let at = line.closest_index_for_position(point(place.x, below), self.row);
        start + at.unwrap_or_else(|end| end)
    }

    /// As [`Self::offset_at`], for a point of the window.
    pub fn offset_below(&self, pointer: Point<Pixels>) -> usize {
        self.offset_at(pointer - self.bounds.origin)
    }

    /// The place `rows` below another one, or above it. Beyond the text that is its beginning or its end.
    pub fn row_from(&self, offset: usize, rows: f32) -> Option<usize> {
        let mut place = self.place_of(offset);
        place.y += self.row * rows;
        let (start, last, top) = self.lines.last()?;
        if place.y < px(0.0) {
            return Some(0);
        }
        if place.y >= *top + last.size(self.row).height {
            return Some(start + last.len());
        }
        // In the middle of the row, whatever was rounded.
        place.y += self.row / 2.0;
        Some(self.offset_at(place))
    }

    /// What a part of the text covers in the window, one area for each row.
    pub fn areas_of(&self, part: &Range<usize>) -> Vec<Bounds<Pixels>> {
        let (from, to) = (self.place_of(part.start), self.place_of(part.end));
        let mut areas = Vec::new();
        if self.lines.is_empty() {
            return areas;
        }
        let mut top = from.y;
        while top <= to.y {
            let left = if top == from.y { from.x } else { px(0.0) };
            // A row that goes on is covered to its end.
            let right = if top + self.row > to.y {
                to.x
            } else {
                self.bounds.size.width
            };
            let origin = self.bounds.origin + point(left, top);
            areas.push(Bounds::new(origin, size(right - left, self.row)));
            top += self.row;
        }
        areas
    }

    pub fn iter(&self) -> impl Iterator<Item = (Point<Pixels>, &WrappedLine)> {
        let origin = self.bounds.origin;
        let lines = self.lines.iter();
        lines.map(move |(_, line, top)| (origin + point(px(0.0), *top), line))
    }
}
