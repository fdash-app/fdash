//! A run of bytes that stand in one of the two places the text is made of.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Original,
    /// The bytes that came with steps.
    Added,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Segment {
    pub(crate) source: Source,
    pub(crate) start: u64,
    pub(crate) length: u64,
}

impl Segment {
    /// Takes `next` in when it goes on where this one ends.
    pub(crate) fn join(&mut self, next: Self) -> bool {
        let goes_on = self.source == next.source && self.start + self.length == next.start;
        if goes_on {
            self.length += next.length;
        }
        goes_on
    }
}

/// The bytes from `start`, or nothing when they are not all there.
pub(crate) fn bytes_at(bytes: &[u8], start: u64, length: u64) -> &[u8] {
    let range = usize::try_from(start)
        .ok()
        .zip(usize::try_from(length).ok())
        .and_then(|(start, length)| Some(start..start.checked_add(length)?));
    range.and_then(|range| bytes.get(range)).unwrap_or_default()
}
