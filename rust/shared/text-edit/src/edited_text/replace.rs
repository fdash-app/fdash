//! Puts another text in the place of parts of an edited one, all in one step. What stands between them keeps its bytes, also lines
//! that end another way than most and bytes that are no text.

use std::ops::Range;

use super::{EditStep, EditedText};
use crate::encode::encode_all;
use crate::letters::Letters;

/// Units of the text and those that come in their place.
struct Span {
    units: Range<usize>,
    came: Vec<u16>,
}

impl EditedText {
    /// Replaces the units in each of `places`, which follow one another without overlap, by `with`. Gives the step to keep, which one
    /// undo takes back; none when the file would have the same bytes, or when the places are not such.
    pub fn replace(&mut self, places: &[Range<usize>], with: &[u16]) -> Option<EditStep> {
        let spans = self.spans(places, with)?;
        let (first, last) = (spans.first()?.units.start, spans.last()?.units.end);
        let mut letters = Letters::default();
        letters.extend(self.letters(), 0..first);
        // The bytes of what comes in the place of all from the first span to the last one.
        let mut came = Vec::new();
        let at = self.mark() + self.letters().bytes_in(0..first);
        let (mut unit, mut byte) = (first, at);
        for span in &spans {
            let between = self.letters().bytes_in(unit..span.units.start);
            came.extend_from_slice(self.bytes().get(byte..byte + between)?);
            letters.extend(self.letters(), unit..span.units.start);
            let (own, bytes) = encode_all(&span.came, self.charset(), self.line_end());
            letters.append(&own);
            came.extend(bytes);
            unit = span.units.end;
            byte += between + self.letters().bytes_in(span.units.clone());
        }
        let went = byte - at;
        letters.extend(self.letters(), last..self.units().len());
        let is_same = self.bytes().get(at..byte) == Some(came.as_slice());
        self.letters = letters;
        self.with_lacking = None;
        let group = self.groups.alone();
        (!is_same).then(|| self.step(at, went, came, group, None))
    }

    /// The places with what comes in each, those that touch joined, and widened where a line end would be read otherwise.
    fn spans(&self, places: &[Range<usize>], with: &[u16]) -> Option<Vec<Span>> {
        let mut spans: Vec<Span> = Vec::with_capacity(places.len());
        let mut behind = 0;
        // Where the last span begins, so that no byte is counted from the beginning of the text.
        let mut known = (0, self.mark());
        for place in places {
            if place.start < behind || place.end < place.start || place.end > self.units().len() {
                return None;
            }
            behind = place.end;
            let mut span = Span {
                units: place.clone(),
                came: with.to_vec(),
            };
            loop {
                if let Some(before) = spans.pop_if(|before| before.units.end >= span.units.start) {
                    let mut came = before.came;
                    came.append(&mut span.came);
                    span = Span {
                        units: before.units.start..span.units.end,
                        came,
                    };
                }
                let at = self.byte_from(known, span.units.start);
                known = (span.units.start, at);
                if !self.widen(&mut span, at) {
                    break;
                }
            }
            spans.push(span);
        }
        Some(spans)
    }

    /// Takes a letter beside the span into it, which is a line end and comes again as one. Answers whether there was one.
    fn widen(&self, span: &mut Span, at: usize) -> bool {
        let (letters, bytes) = encode_all(&span.came, self.charset(), self.line_end());
        let between = |units: Range<usize>| self.units().get(units).unwrap_or_default();
        match self.joined(span.units.clone(), at, &letters, &bytes) {
            (Some(left), _) => {
                let mut came = between(left..span.units.start).to_vec();
                came.append(&mut span.came);
                (span.units.start, span.came) = (left, came);
                true
            }
            (_, Some(right)) => {
                span.came
                    .extend_from_slice(between(span.units.end..right + 1));
                span.units.end = right + 1;
                true
            }
            _ => false,
        }
    }
}
