//! The part of a text that is loaded, as blocks of lines, and which bytes of it the drawing says are seen. How high anything
//! is only the drawing knows.

use std::collections::VecDeque;

use crate::reader::{Block, Charset, TextEncoding, has_broken};

#[derive(Debug, Clone)]
pub struct LoadedBlock {
    /// Its own as long as its text is the same.
    pub id: u64,
    pub block: Block,
    /// How many lines of the file begin before it, when that is known.
    pub before: Option<u64>,
    /// Whether some of its bytes are no text.
    pub has_broken: bool,
}

/// A place to bring into view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// The row with this byte; behind the end of the file for its last row.
    pub byte: u64,
    /// Up to here it is to be seen sideways too, when this is behind `byte`.
    pub until: u64,
    /// At which part of the height of the view, 0 at its top and 1 at its bottom.
    pub fraction: f64,
}

impl Target {
    pub const fn top(byte: u64) -> Self {
        Self {
            byte,
            until: byte,
            fraction: 0.0,
        }
    }

    /// The end, wherever it will be.
    pub const END: Self = Self {
        byte: u64::MAX,
        until: u64::MAX,
        fraction: 1.0,
    };
}

/// What the drawing has to bring into view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Show {
    pub target: Target,
    /// It stays where it is when it is seen already.
    pub is_seen_enough: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Loaded {
    pub blocks: VecDeque<LoadedBlock>,
    charset: Charset,
    /// The first byte that is seen, and the one behind the last.
    pub seen: (u64, u64),
    pub show: Option<Show>,
    last_id: u64,
    /// Bytes the reader selected: they stay loaded while there is room.
    pub held: Option<(u64, u64)>,
    /// A finger scrolls: text put over what is seen would stop it.
    pub is_touched: bool,
}

impl Loaded {
    pub(crate) fn encoding(&self) -> TextEncoding {
        self.charset.encoding()
    }

    pub(crate) fn charset(&self) -> &Charset {
        &self.charset
    }

    /// The blocks are drawn anew when more of the file told how it is decoded. ASCII reads as before, also with the only
    /// change there is: a mark tells UTF-16 before anything is shown.
    pub(crate) fn take_charset(&mut self, charset: &Charset) {
        if self.charset != *charset {
            self.charset = charset.clone();
            let changed = |loaded: &&mut LoadedBlock| !loaded.block.bytes.is_ascii();
            for loaded in self.blocks.iter_mut().filter(changed) {
                self.last_id += 1;
                loaded.id = self.last_id;
            }
        }
    }

    pub(crate) fn from(&self) -> u64 {
        self.blocks.front().map_or(0, |loaded| loaded.block.from)
    }

    pub(crate) fn to(&self) -> u64 {
        self.blocks.back().map_or(0, |loaded| loaded.block.to)
    }

    /// How many bytes are loaded.
    pub(crate) fn bytes(&self) -> u64 {
        self.to() - self.from()
    }

    pub(crate) fn has_broken(&self) -> bool {
        self.blocks.iter().any(|loaded| loaded.has_broken)
    }

    /// The block that has a byte; the last one for the end of the text.
    pub(crate) fn block_of(&self, byte: u64) -> Option<&LoadedBlock> {
        let found = self.blocks.iter().find(|loaded| byte < loaded.block.to);
        found
            .or_else(|| self.blocks.back())
            .filter(|loaded| loaded.block.from <= byte)
    }

    /// The bytes that are seen with so many views over and under them, as far as they are loaded.
    pub(crate) fn around(&self, views: u64) -> (u64, u64) {
        let (top, bottom) = self.seen;
        let far = bottom.saturating_sub(top) * views;
        let from = top.saturating_sub(far).max(self.from());
        (from, bottom.saturating_add(far).min(self.to()))
    }

    fn new_block(&mut self, block: Block) -> LoadedBlock {
        self.last_id += 1;
        LoadedBlock {
            id: self.last_id,
            has_broken: has_broken(&block.bytes, &self.charset),
            block,
            before: None,
        }
    }

    /// Loads other blocks and shows a place in them.
    pub(crate) fn replace(&mut self, blocks: VecDeque<Block>, target: Target) {
        self.blocks = blocks
            .into_iter()
            .map(|block| self.new_block(block))
            .collect();
        self.show(target, false);
    }

    pub(crate) fn show(&mut self, target: Target, is_seen_enough: bool) {
        if !is_seen_enough {
            // About there, until the drawing says it.
            let byte = target.byte.min(self.to());
            self.seen = (byte, byte);
        }
        self.show = Some(Show {
            target,
            is_seen_enough,
        });
    }

    pub(crate) fn append(&mut self, block: Block) {
        let loaded = self.new_block(block);
        self.blocks.push_back(loaded);
    }

    pub(crate) fn prepend(&mut self, block: Block) {
        let loaded = self.new_block(block);
        self.blocks.push_front(loaded);
    }

    pub(crate) fn replace_last(&mut self, block: Block) {
        let before = self.blocks.pop_back().and_then(|loaded| loaded.before);
        self.append(block);
        if let Some(last) = self.blocks.back_mut() {
            last.before = before;
        }
    }
}
