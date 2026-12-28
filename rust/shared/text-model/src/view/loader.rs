//! Which part of a file is loaded: the text around what is seen, and all of a small file. It reads ahead while the
//! reader scrolls, lets go what is far away, and goes to other places. It counts in bytes and lines of the file: rows
//! are the matter of the drawing.

use std::collections::VecDeque;

use super::loaded::{Loaded, LoadedBlock, Target};
use crate::reader::{BLOCK_LINES, Block, Edge, FIRST_LINES, Missing, TextFile};

/// How much text is loaded over and under what is seen: so many bytes, or so many lines when they are short.
const AHEAD: Amount = Amount {
    bytes: 64 * 1024,
    lines: 1000,
};
/// More than any view shows.
const VIEW: Amount = Amount {
    bytes: 32 * 1024,
    lines: 400,
};
/// Enough to paint when a text opens, as little as possible: laying lines out is what takes longest on a phone.
const FIRST: Amount = Amount {
    bytes: VIEW.bytes,
    lines: FIRST_LINES,
};
/// Selected text stays loaded up to here.
const MOST_BYTES: u64 = 4 * 1024 * 1024;
/// More than this is not added at the end but gone to.
const MOST_ADDED: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, Default)]
struct Amount {
    bytes: u64,
    lines: usize,
}

impl Amount {
    fn add(&mut self, block: &Block) {
        self.bytes += block.to - block.from;
        self.lines += block.lines.len();
    }

    /// How many times this has all that is wanted.
    #[expect(clippy::cast_precision_loss, reason = "compared with small numbers")]
    fn times(self, wanted: Self) -> f64 {
        let bytes = self.bytes as f64 / wanted.bytes as f64;
        bytes.max(self.lines as f64 / wanted.lines as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    Done,
    /// There is more to do at once.
    More,
    /// Some bytes have to come first.
    Waiting,
}

#[derive(Debug, Default)]
pub(crate) struct Loader {
    /// The file is looked at anew before its text is shown there.
    opening: Option<Target>,
    going: Option<Target>,
    /// Nothing was shown yet: a little is, before the rest is loaded.
    is_first: bool,
    is_dragging: bool,
    /// The place the bar was dragged to while it is on its way to another.
    dragged: Option<Target>,
    /// An end that is near: what is missing up to it is added.
    pursued: Option<u64>,
    /// The end that was shown when it was gone to; for who follows it.
    pub reached: Option<u64>,
}

impl Loader {
    pub(crate) fn open(&mut self, target: Target) {
        *self = Self {
            opening: Some(target),
            ..Self::default()
        };
    }

    pub(crate) fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// Whether it is on its way to another place.
    pub(crate) fn is_going(&self) -> bool {
        self.opening.is_some() || self.going.is_some()
    }

    /// Whether it is on its way to the end.
    pub(crate) fn is_ending(&self) -> bool {
        let ends = |target: &Target| target.fraction >= 1.0;
        self.pursued.is_some()
            || self.opening.as_ref().is_some_and(ends)
            || self.going.as_ref().is_some_and(ends)
    }

    pub(crate) fn go_to(&mut self, target: Target) {
        if let Some(opening) = &mut self.opening {
            *opening = target;
            return;
        }
        self.going = Some(target);
        self.is_dragging = false;
        self.dragged = None;
        self.pursued = None;
    }

    /// Goes to a place while the bar is dragged: one after another, and what was passed meanwhile is left out.
    pub(crate) fn drag_to(&mut self, target: Target) {
        if self.is_dragging && self.going.is_some() {
            self.dragged = Some(target);
        } else {
            self.go_to(target);
            self.is_dragging = true;
        }
    }

    /// Goes to the end of the file; what is missing of it is only added when it is little.
    pub(crate) fn go_to_end(&mut self, file: &TextFile, loaded: &Loaded) {
        let missing = file.end().saturating_sub(loaded.to());
        if loaded.blocks.is_empty() || missing > MOST_ADDED || self.is_going() {
            self.go_to(Target::END);
        } else {
            self.pursued = Some(file.end());
        }
    }

    /// The reader scrolls: the end is not wanted any more.
    pub(crate) fn stay(&mut self) {
        self.pursued = None;
    }

    /// Whether the text is scrolled down to `end`, which was reached once.
    pub(crate) fn is_at(&self, loaded: &Loaded, end: u64) -> bool {
        !self.is_going() && loaded.seen.1 >= end
    }

    /// Does what can be done with the bytes that are here, at most one block, so that it can be drawn in between.
    pub(crate) fn work(&mut self, file: &mut TextFile, loaded: &mut Loaded) -> Work {
        self.try_work(file, loaded).unwrap_or(Work::Waiting)
    }

    fn try_work(&mut self, file: &mut TextFile, loaded: &mut Loaded) -> Result<Work, Missing> {
        if let Some(target) = self.opening {
            file.open(target.byte)?;
            self.going = Some(target);
            self.is_first = true;
            self.opening = None;
        }
        // What is here can be shown before all of a small file is.
        let _ = file.finish();
        // Another view may have read what told it.
        loaded.take_encoding(file.encoding);
        if let Some(target) = self.going {
            // Over a place in the middle or at the end of the view all has to be there.
            let is_little = self.is_first && target.fraction <= 0.0;
            let blocks = if is_little {
                around(target, file, FIRST, FIRST_LINES)?
            } else {
                around(target, file, VIEW, BLOCK_LINES)?
            };
            self.is_first = false;
            loaded.take_encoding(file.encoding);
            loaded.replace(blocks, target);
            if target.fraction >= 1.0 {
                self.reached = Some(loaded.to());
            }
            self.going = self.dragged.take();
            self.is_dragging = self.going.is_some();
            return Ok(Work::More);
        }
        if let Some(end) = self.pursued
            && loaded.to() >= end
        {
            self.pursued = None;
            self.reached = Some(loaded.to());
            loaded.show(Target::END, false);
        }
        let has_more = step(file, loaded, self.pursued.is_some())?;
        Ok(if has_more { Work::More } else { Work::Done })
    }
}

/// The blocks that fill the `view` with the target in its place, each with at most so many `lines`.
fn around(
    target: Target,
    file: &mut TextFile,
    view: Amount,
    lines: usize,
) -> Result<VecDeque<Block>, Missing> {
    let mut from = file.edge_at(target.byte)?;
    let mut to = from.at;
    let mut blocks = VecDeque::new();
    let mut below = Amount::default();
    let under = 1.0 - target.fraction;
    while from.at < file.end() && (from.at <= target.byte || below.times(view) < under) {
        let Some(block) = file.some_after(from, lines)? else {
            break;
        };
        from = block.behind(file.encoding);
        if block.from >= target.byte {
            below.add(&block);
        } else {
            below.bytes += block.to.saturating_sub(target.byte);
        }
        blocks.push_back(block);
    }
    // At the end of the file there may be less under the place than wanted, so more is seen over it.
    let over = target.fraction + (under - below.times(view)).max(0.0);
    let mut above = Amount::default();
    while above.times(view) < over {
        let Some(block) = file.some_before(to, lines)? else {
            break;
        };
        to = block.from;
        above.add(&block);
        blocks.push_front(block);
    }
    Ok(blocks)
}

/// Lets go what is far away, and adds one block where it is missing most; `false` when all is there.
fn step(file: &mut TextFile, loaded: &mut Loaded, to_end: bool) -> Result<bool, Missing> {
    // On the way to the end what is not seen yet is wanted.
    if !file.is_small() && !to_end {
        drop_far(loaded);
    }
    let (Some(first), Some(last)) = (loaded.blocks.front(), loaded.blocks.back()) else {
        return Ok(false);
    };
    let (first, last) = (&first.block, &last.block);
    if last.is_open && file.end() > last.to {
        // Its last line went on since.
        let edge: Edge = last.edge();
        let block = file.block_after(edge)?;
        loaded.take_encoding(file.encoding);
        return Ok(block.map(|block| loaded.replace_last(block)).is_some());
    }
    let [above, below] = beside(loaded).map(|amount| amount.times(AHEAD));
    let is_missing = |times: f64| times < 1.0 || file.is_small();
    let needs_below = (is_missing(below) || to_end) && last.to < file.end();
    let needs_above =
        is_missing(above) && first.from > file.start && !(loaded.is_touched && above > 0.0);
    if needs_below && (!needs_above || below <= above) {
        let block = file.block_after(last.behind(file.encoding))?;
        loaded.take_encoding(file.encoding);
        return Ok(block.map(|block| loaded.append(block)).is_some());
    }
    if !needs_above {
        return Ok(false);
    }
    let block = file.block_before(first.from)?;
    loaded.take_encoding(file.encoding);
    Ok(block.map(|block| loaded.prepend(block)).is_some())
}

/// How much is loaded over and under the blocks that are seen.
fn beside(loaded: &Loaded) -> [Amount; 2] {
    let (top, bottom) = loaded.seen;
    let [mut above, mut below] = [Amount::default(); 2];
    for LoadedBlock { block, .. } in &loaded.blocks {
        if block.to <= top {
            above.add(block);
        } else if block.from >= bottom {
            below.add(block);
        }
    }
    [above, below]
}

/// Keeps twice as much as is read ahead, or blocks would come and go for ever.
fn drop_far(loaded: &mut Loaded) {
    let held = loaded.held.filter(|_| loaded.bytes() <= MOST_BYTES);
    let is_held = |loaded: &LoadedBlock| {
        held.is_some_and(|(from, to)| from < loaded.block.to && loaded.block.from < to)
    };
    let is_far = |amount: Amount, block: &Block| {
        amount.times(AHEAD) - {
            let mut one = Amount::default();
            one.add(block);
            one.times(AHEAD)
        } >= 2.0
    };
    while let Some(last) = loaded.blocks.back()
        && is_far(beside(loaded)[1], &last.block)
        && !is_held(last)
    {
        loaded.blocks.pop_back();
    }
    while let Some(first) = loaded.blocks.front()
        && is_far(beside(loaded)[0], &first.block)
        && !is_held(first)
        && !loaded.is_touched
    {
        loaded.blocks.pop_front();
    }
}
