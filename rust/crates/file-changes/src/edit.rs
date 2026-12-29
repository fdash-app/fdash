//! The text as pieces of the original and new bytes, as `editFile` takes it (ADR-0049).

use std::num::NonZeroUsize;

use sha2::{Digest, Sha256};

use crate::changes::Changes;
use crate::segment::{Source, bytes_at};

/// The text as a whole, told as what of the original it keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The text from its first byte to its last.
    pub pieces: Vec<Piece>,
    /// The bytes of every [`Piece::New`], one after the other.
    pub content: Vec<u8>,
    /// Every part of the original that no piece keeps, in its order.
    pub gone: Vec<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// Bytes of the original.
    Old { offset: u64, length: u64 },
    /// The next bytes of [`Edit::content`].
    New { length: u64 },
}

/// Some bytes of the original, by their checksum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub offset: u64,
    pub length: u64,
    pub sha256: [u8; 32],
}

/// A run of the original that the text holds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Kept {
    offset: u64,
    pub(crate) length: u64,
    /// Where it stands in the text.
    start: u64,
    /// Sent as new bytes, to make fewer pieces.
    joined: bool,
}

impl Changes {
    /// The pieces of the text, at most `most` of them and at most `most` parts gone. Where there would be more, the
    /// shortest kept runs go along as new bytes.
    pub fn edit(&self, most: NonZeroUsize) -> Edit {
        let mut kept = self.kept();
        join(
            &mut kept,
            self.len(),
            self.original().len() as u64,
            most.get(),
        );
        let text = self.bytes();
        let mut edit = Edit {
            pieces: Vec::new(),
            content: Vec::new(),
            gone: Vec::new(),
        };
        let (mut start, mut offset) = (0, 0);
        for run in kept.iter().filter(|run| !run.joined) {
            edit.new_piece(&text, start, run.start);
            edit.part(self.original(), offset, run.offset);
            edit.pieces.push(Piece::Old {
                offset: run.offset,
                length: run.length,
            });
            start = run.start + run.length;
            offset = run.offset + run.length;
        }
        edit.new_piece(&text, start, self.len());
        edit.part(self.original(), offset, self.original().len() as u64);
        edit
    }

    /// The runs of the original in the text, which stand in the order of the original. Each is as long as it can be.
    pub(crate) fn kept(&self) -> Vec<Kept> {
        let (mut kept, mut kept_to, mut start) = (Vec::<Kept>::new(), 0, 0);
        for segment in self.table.segments() {
            if segment.source == Source::Original && segment.start >= kept_to {
                kept_to = segment.start + segment.length;
                match kept.last_mut() {
                    // The table may hold one run in two segments.
                    Some(run)
                        if run.offset + run.length == segment.start
                            && run.start + run.length == start =>
                    {
                        run.length += segment.length;
                    }
                    _ => kept.push(Kept {
                        offset: segment.start,
                        length: segment.length,
                        start,
                        joined: false,
                    }),
                }
            }
            start += segment.length;
        }
        kept
    }
}

impl Edit {
    fn new_piece(&mut self, text: &[u8], from: u64, to: u64) {
        if from < to {
            self.pieces.push(Piece::New { length: to - from });
            self.content
                .extend_from_slice(bytes_at(text, from, to - from));
        }
    }

    fn part(&mut self, original: &[u8], from: u64, to: u64) {
        if from < to {
            let bytes = bytes_at(original, from, to - from);
            self.gone.push(Part {
                offset: from,
                length: to - from,
                sha256: Sha256::digest(bytes).into(),
            });
        }
    }
}

/// Marks runs as joined, the shortest first, until the pieces and the parts gone are at most `most`.
fn join(kept: &mut [Kept], length: u64, original: u64, most: usize) {
    // Whether there are new bytes, and whether some of the original is gone, before each run and after the last.
    let gaps = |of: fn(&Kept) -> (u64, u64), end: u64| {
        let starts = kept.iter().map(|run| of(run).0).chain([end]);
        let ends = [0]
            .into_iter()
            .chain(kept.iter().map(|run| of(run).0 + of(run).1));
        starts.zip(ends).map(|(start, end)| start > end).collect()
    };
    let mut new: Vec<bool> = gaps(|run| (run.start, run.length), length);
    let mut gone: Vec<bool> = gaps(|run| (run.offset, run.length), original);
    let count = |gaps: &[bool]| gaps.iter().filter(|gap| **gap).count();
    let mut pieces = kept.len() + count(&new);
    let mut parts = count(&gone);
    let mut shortest: Vec<usize> = (0..kept.len()).collect();
    shortest.sort_by_key(|index| kept.get(*index).map(|run| run.length));
    for index in shortest {
        if pieces <= most && parts <= most {
            break;
        }
        let Some(run) = kept.get_mut(index) else {
            continue;
        };
        run.joined = true;
        // The run and the gaps at its sides become one gap.
        pieces = pieces - 1 - merge(&mut new, index) + 1;
        parts = parts + 1 - merge(&mut gone, index);
    }
}

/// Makes one gap of those before and after the run at `index`, and returns how many there were. The gaps of joined
/// runs stay marked on both of their sides, so a neighbour sees them.
fn merge(gaps: &mut [bool], index: usize) -> usize {
    let mut there = 0;
    for gap in gaps.iter_mut().skip(index).take(2) {
        there += usize::from(*gap);
        *gap = true;
    }
    there
}
