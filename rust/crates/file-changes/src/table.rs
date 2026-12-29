//! The text as segments, kept in blocks, so that a step in the middle of very many of them stays fast.

use crate::segment::Segment;

/// Segments in a block when one is cut up; a block holds at most twice as many.
const BLOCK: usize = 128;

#[derive(Debug, Clone)]
struct Block {
    length: u64,
    segments: Vec<Segment>,
}

impl Block {
    fn new(segments: Vec<Segment>) -> Self {
        let length = segments.iter().map(|segment| segment.length).sum();
        Self { length, segments }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Table {
    blocks: Vec<Block>,
    length: u64,
}

impl Table {
    pub(crate) fn new(whole: Segment) -> Self {
        let segments = (whole.length > 0).then_some(whole);
        Self {
            blocks: segments.map_or_else(Vec::new, |whole| vec![Block::new(vec![whole])]),
            length: whole.length,
        }
    }

    pub(crate) fn length(&self) -> u64 {
        self.length
    }

    pub(crate) fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.blocks.iter().flat_map(|block| &block.segments)
    }

    /// The block that holds the place `at` or ends there, and where it starts.
    fn block_of(&self, at: u64) -> (usize, u64) {
        let mut start = 0;
        for (index, block) in self.blocks.iter().enumerate() {
            if start + block.length >= at {
                return (index, start);
            }
            start += block.length;
        }
        (self.blocks.len(), start)
    }

    /// Puts `insert` in the place of `went` bytes at `at`, which lie in the text, and returns what was there.
    pub(crate) fn splice(&mut self, at: u64, went: u64, insert: &[Segment]) -> Vec<Segment> {
        let (first, start) = self.block_of(at);
        let mut end = first;
        let mut reached = start;
        let mut work = Vec::new();
        while let Some(block) = self.blocks.get(end) {
            // One block at least, and on until everything that goes is in `work`.
            if end > first && reached >= at + went {
                break;
            }
            work.extend_from_slice(&block.segments);
            reached += block.length;
            end += 1;
        }
        let from = cut(&mut work, at - start);
        let to = cut(&mut work, at - start + went);
        let removed: Vec<_> = work.splice(from..to, insert.iter().copied()).collect();
        // A small rest takes its neighbour, so that blocks do not crumble.
        if work.len() < BLOCK / 2
            && let Some(block) = self.blocks.get(end)
        {
            work.extend_from_slice(&block.segments);
            end += 1;
        }
        work.dedup_by(|next, kept| kept.join(*next));
        let blocks: Vec<Block> = if work.len() > 2 * BLOCK {
            work.chunks(BLOCK).map(|c| Block::new(c.to_vec())).collect()
        } else {
            let block = (!work.is_empty()).then(|| Block::new(work));
            block.into_iter().collect()
        };
        self.blocks.splice(first.min(end)..end, blocks);
        let came: u64 = insert.iter().map(|segment| segment.length).sum();
        self.length = self.length - went + came;
        removed
    }
}

/// The index of the segment that starts at `at`, after cutting the one that runs over it.
fn cut(segments: &mut Vec<Segment>, at: u64) -> usize {
    let mut start = 0;
    for (index, segment) in segments.iter_mut().enumerate() {
        if start == at {
            return index;
        }
        if at < start + segment.length {
            let head = at - start;
            let tail = Segment {
                start: segment.start + head,
                length: segment.length - head,
                ..*segment
            };
            segment.length = head;
            segments.insert(index + 1, tail);
            return index + 1;
        }
        start += segment.length;
    }
    segments.len()
}
