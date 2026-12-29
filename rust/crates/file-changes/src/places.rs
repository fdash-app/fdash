//! Where a place of the original is in the text, and back.

use crate::changes::Changes;
use crate::segment::Source;

impl Changes {
    /// Where the byte at `place` of the original is in the text now. For a byte that went: where what came in its
    /// place begins. `None`: the place is not in the original.
    pub fn place_after(&self, place: u64) -> Option<u64> {
        let whole = self.original().len() as u64;
        if place > whole {
            return None;
        }
        // Where the next byte of the original would be, and where that is in the text.
        let (mut kept_to, mut anchor, mut start) = (0, 0, 0);
        for segment in self.table.segments() {
            if segment.source == Source::Original && segment.start >= kept_to {
                if place < segment.start {
                    return Some(anchor);
                }
                if place - segment.start < segment.length {
                    return Some(start + (place - segment.start));
                }
                kept_to = segment.start + segment.length;
                anchor = start + segment.length;
            }
            start += segment.length;
        }
        Some(if place == whole { start } else { anchor })
    }

    /// Where the byte at `place` of the text is in the original. For a byte that came: where it came in. `None`: the
    /// place is not in the text.
    pub fn place_before(&self, place: u64) -> Option<u64> {
        if place >= self.len() {
            return (place == self.len()).then_some(self.original().len() as u64);
        }
        let (mut kept_to, mut start) = (0, 0);
        for segment in self.table.segments() {
            let is_kept = segment.source == Source::Original && segment.start >= kept_to;
            if place - start < segment.length {
                return Some(if is_kept {
                    segment.start + (place - start)
                } else {
                    kept_to
                });
            }
            if is_kept {
                kept_to = segment.start + segment.length;
            }
            start += segment.length;
        }
        Some(kept_to)
    }
}
