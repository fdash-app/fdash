//! Which part of a file is loaded: the text around what is seen, and all of a small file. It reads ahead while the reader
//! scrolls, lets go what is far away, and goes to other places (`text-window.ts` of the web app's text viewer).

use std::collections::VecDeque;

use crate::bytes::Missing;
use crate::file::{BLOCK_BYTES, TextFile};
use crate::layout::Layout;
use crate::lines::Edge;
use crate::window::{LaidBlock, TextWindow};

/// How many rows are kept over and under what is seen, or this many views if that is more.
const MARGIN_ROWS: f64 = 200.0;
const MARGIN_VIEWS: f64 = 3.0;
/// With more bytes loaded only one view is kept on each side: laying out long lines takes long.
const MOST_AHEAD: u64 = 1024 * 1024;
const MOST_BYTES: u64 = 4 * 1024 * 1024;
/// More than this is not added at the end but gone to.
const MOST_ADDED: u64 = 256 * 1024;

/// Where to go: `byte` is shown at `fraction` of the height of the view, 0 at its top and 1 at its bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub byte: u64,
    pub fraction: f64,
}

impl Target {
    pub const fn top(byte: u64) -> Self {
        Self {
            byte,
            fraction: 0.0,
        }
    }

    /// The end, wherever it will be.
    pub const END: Self = Self {
        byte: u64::MAX,
        fraction: 1.0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Done,
    /// There is more to do at once.
    More,
    /// Some bytes have to come first.
    Waiting,
}

#[derive(Debug, Default)]
pub struct Loader {
    /// The file is looked at anew before its text is shown there.
    opening: Option<Target>,
    going: Option<Target>,
    is_dragging: bool,
    /// The place the bar was dragged to while it is on its way to another.
    dragged: Option<Target>,
    /// An end that is near: what is missing up to it is added.
    pursued: Option<u64>,
    /// The end that was shown when it was gone to; for who follows it.
    pub reached: Option<u64>,
}

impl Loader {
    pub fn open(&mut self, target: Target) {
        *self = Self {
            opening: Some(target),
            ..Self::default()
        };
    }

    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// Whether it is on its way to another place.
    pub fn is_going(&self) -> bool {
        self.opening.is_some() || self.going.is_some()
    }

    /// Whether it is on its way to the end.
    pub fn is_ending(&self) -> bool {
        let ends = |target: &Target| target.fraction >= 1.0;
        self.pursued.is_some()
            || self.opening.as_ref().is_some_and(ends)
            || self.going.as_ref().is_some_and(ends)
    }

    pub fn go_to(&mut self, target: Target) {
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
    pub fn drag_to(&mut self, target: Target) {
        if self.is_dragging && self.going.is_some() {
            self.dragged = Some(target);
        } else {
            self.go_to(target);
            self.is_dragging = true;
        }
    }

    /// Goes to the end of the file; what is missing of it is only added when it is little.
    pub fn go_to_end(&mut self, file: &TextFile, window: &TextWindow<impl Layout>) {
        let missing = file.end().saturating_sub(window.to());
        if window.blocks.is_empty() || missing > MOST_ADDED || self.is_going() {
            self.go_to(Target::END);
        } else {
            self.pursued = Some(file.end());
        }
    }

    /// The reader scrolls: the end is not wanted any more.
    pub fn stay(&mut self) {
        self.pursued = None;
    }

    /// Whether the text is scrolled down to `end`, which was reached once, or to the end the file has now. What was
    /// added since may be loaded under it without the reader having moved.
    pub fn is_at(&self, file: &TextFile, window: &TextWindow<impl Layout>, end: u64) -> bool {
        if self.is_going() {
            return false;
        }
        if window.to() >= file.end() && window.margins().below < 0.1 {
            return true;
        }
        let below = window.below_top(end).filter(|_| window.to() >= end);
        below.is_some_and(|below| (0.0..=window.height + 0.1).contains(&below))
    }

    /// Does what can be done with the bytes that are here.
    pub fn work<L: Layout>(&mut self, file: &mut TextFile, window: &mut TextWindow<L>) -> Work {
        self.try_work(file, window).unwrap_or(Work::Waiting)
    }

    fn try_work<L: Layout>(
        &mut self,
        file: &mut TextFile,
        window: &mut TextWindow<L>,
    ) -> Result<Work, Missing> {
        if let Some(target) = self.opening {
            file.open(target.byte)?;
            window.take_encoding(file.encoding);
            self.going = Some(target);
            self.opening = None;
        }
        let has_gone = self.going.is_some();
        while let Some(target) = self.going {
            go(target, file, window)?;
            if target.fraction >= 1.0 {
                self.reached = Some(window.to());
            }
            self.going = self.dragged.take();
        }
        self.is_dragging = false;
        if has_gone {
            // It is drawn before more is read.
            return Ok(Work::More);
        }
        for _ in 0..L::AT_ONCE {
            if let Some(end) = self.pursued {
                // Text under the view may be loaded already, and more is only read when the view is near its end.
                window.scroll_to(f64::INFINITY);
                if window.to() >= end {
                    self.pursued = None;
                    self.reached = Some(window.to());
                }
            }
            if !step(file, window)? {
                if self.pursued.take().is_some() {
                    window.scroll_to(f64::INFINITY);
                    self.reached = Some(window.to());
                }
                return Ok(Work::Done);
            }
        }
        Ok(Work::More)
    }
}

/// Shows another place once all that is seen there is here. The rest of a small file is added later, as when the reader
/// scrolls.
fn go<L: Layout>(
    target: Target,
    file: &mut TextFile,
    window: &mut TextWindow<L>,
) -> Result<(), Missing> {
    let edge = file.edge_at(target.byte)?;
    let byte = target.byte.min(file.end());
    let mut blocks = VecDeque::new();
    let is_here = around(target, edge, file, window, &mut blocks);
    if is_here.is_err() {
        window.forget(blocks);
        return is_here;
    }
    window.replace(blocks, byte, target.fraction * window.height);
    window.take_encoding(file.encoding);
    Ok(())
}

/// The blocks that fill the view with the target in its place.
fn around(
    target: Target,
    edge: Edge,
    file: &mut TextFile,
    window: &mut TextWindow<impl Layout>,
    blocks: &mut VecDeque<LaidBlock>,
) -> Result<(), Missing> {
    let byte = target.byte.min(file.end());
    let height = window.height;
    let mut room = MOST_BYTES;
    let (mut above, mut below) = (0.0, 0.0);
    let under = (1.0 - target.fraction) * height;
    let mut from = edge;
    while room > 0 && (from.at <= byte || below < under) {
        let Some(block) = file.block_after(from)? else {
            break;
        };
        room = room.saturating_sub(block.to - block.from);
        from = block.behind(file.encoding);
        let (laid, over, on) = window.measure(block, byte);
        above += over;
        below += on;
        blocks.push_back(laid);
    }
    // At the end of the file there may be less under the place than wanted, so more is seen over it.
    let over = target.fraction * height + (under - below).max(0.0);
    let mut to = edge.at;
    while room > 0 && above < over {
        let Some(block) = file.block_before(to)? else {
            break;
        };
        room = room.saturating_sub(block.to - block.from);
        to = block.from;
        let (laid, before, _) = window.measure(block, byte);
        above += before;
        blocks.push_front(laid);
    }
    Ok(())
}

/// Lets go what is far away, and adds one block where it is missing most; `false` when all is there.
fn step<L: Layout>(file: &mut TextFile, window: &mut TextWindow<L>) -> Result<bool, Missing> {
    if !file.is_small() {
        while drop_one(window) {}
    }
    let (Some(first), Some(last)) = (window.blocks.front(), window.blocks.back()) else {
        return Ok(false);
    };
    let (first, last) = (&first.block, &last.block);
    let margins = window.margins();
    let block = if last.is_open && file.end() > last.to {
        // Its last line went on since.
        let block = file.block_after(last.edge())?;
        block.map(|block| (TextWindow::replace_last as Add<L>, block))
    } else {
        let margin = wanted_margin(file, window);
        let needs_below = margins.below < margin && last.to < file.end();
        let above = if window.is_touched {
            window.height
        } else {
            margin
        };
        let needs_above = margins.above < above && first.from > file.start;
        if needs_below && (!needs_above || margins.below <= margins.above) {
            let block = file.block_after(last.behind(file.encoding))?;
            block.map(|block| (TextWindow::append as Add<L>, block))
        } else if needs_above {
            let block = file.block_before(first.from)?;
            block.map(|block| (TextWindow::prepend as Add<L>, block))
        } else {
            None
        }
    };
    let Some((add, block)) = block else {
        return Ok(false);
    };
    window.take_encoding(file.encoding);
    add(window, block);
    Ok(true)
}

type Add<L> = fn(&mut TextWindow<L>, crate::file::Block);

fn full_margin(window: &TextWindow<impl Layout>) -> f64 {
    MARGIN_ROWS.max(MARGIN_VIEWS * window.height)
}

fn wanted_margin(file: &TextFile, window: &TextWindow<impl Layout>) -> f64 {
    if file.is_small() {
        f64::INFINITY
    } else if window.loaded() + BLOCK_BYTES <= MOST_AHEAD {
        // Room for one more block, or it would come and go for ever.
        full_margin(window)
    } else {
        window.height
    }
}

fn drop_one(window: &mut TextWindow<impl Layout>) -> bool {
    if window.blocks.len() < 2 {
        return false;
    }
    let margin = if window.loaded() > MOST_AHEAD {
        window.height
    } else {
        full_margin(window)
    };
    let margins = window.margins();
    let is_held = |laid: Option<&LaidBlock>| {
        let held = window.held.filter(|_| window.loaded() <= MOST_BYTES);
        held.zip(laid)
            .is_some_and(|((from, to), laid)| from < laid.block.to && laid.block.from < to)
    };
    let [holds_first, holds_last] = [
        window.is_touched || is_held(window.blocks.front()),
        is_held(window.blocks.back()),
    ];
    let [first, last] = [window.blocks.front(), window.blocks.back()]
        .map(|laid| laid.map_or(0.0, |laid| laid.extent.height));
    if !holds_last && margins.below - last > margin {
        window.drop_last();
        true
    } else if !holds_first && margins.above - first > margin {
        window.drop_first();
        true
    } else {
        false
    }
}
