//! The parts of a file that are kept, so that they need not be read again.

use std::collections::BTreeSet;
use std::ops::Range;

use super::bytes::{PART_BYTES, index};

/// How much is kept; the parts used least recently go first. A small file, which is read whole, fits.
const BUDGET_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Default)]
pub(super) struct Parts {
    /// By their number, the one used last at the end.
    held: Vec<(u64, Vec<u8>)>,
    /// Bytes from a place on that are only there to be compared, while no part is held.
    compared: Option<(u64, Vec<u8>)>,
    /// All parts of what could not be read since the last call of [`Self::pass`], and those until then. They are kept
    /// beyond the budget: a read of many would never have them together while others read too.
    waiting: BTreeSet<u64>,
    waited: BTreeSet<u64>,
}

impl Parts {
    fn position(&self, number: u64) -> Option<usize> {
        self.held.iter().position(|(held, _)| *held == number)
    }

    /// Whether a part is here up to the byte `to` of the file. The last part of a file that grew since, and one of
    /// which only the start was read, may end before.
    pub(super) fn has(&self, number: u64, to: u64) -> bool {
        let part = self.position(number).and_then(|at| self.held.get(at));
        part.is_some_and(|(_, bytes)| {
            number * PART_BYTES + bytes.len() as u64 >= to.min((number + 1) * PART_BYTES)
        })
    }

    /// The bytes from `from` to `to` in these parts, which are used now.
    pub(super) fn read(&mut self, numbers: Range<u64>, from: u64, to: u64) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(index(to - from));
        for number in numbers {
            let start = number * PART_BYTES;
            if let Some(at) = self.position(number) {
                let part = self.held.remove(at);
                let within = |at: u64| index(at.saturating_sub(start)).min(part.1.len());
                bytes.extend_from_slice(part.1.get(within(from)..within(to)).unwrap_or_default());
                self.held.push(part);
            }
        }
        bytes
    }

    /// Somebody needs all of these and tries again when more came.
    pub(super) fn wait_for(&mut self, numbers: Range<u64>) {
        self.waiting.extend(numbers);
    }

    /// Who still waits has tried again since the last call: what only others waited for may go.
    pub(super) fn pass(&mut self) {
        self.waited = std::mem::take(&mut self.waiting);
    }

    /// Keeps a part, unless as much of it is here. Of one behind the end of the file there is nothing to keep.
    pub(super) fn keep(&mut self, number: u64, bytes: Vec<u8>) {
        let held = self.position(number).and_then(|at| self.held.get(at));
        if bytes.len() <= held.map_or(0, |(_, held)| held.len()) {
            return;
        }
        self.held.retain(|(held, _)| *held != number);
        self.held.push((number, bytes));
        self.compared = None;
        let mut size: usize = self.held.iter().map(|(_, bytes)| bytes.len()).sum();
        let may_go = |(held, _): &(u64, Vec<u8>)| {
            *held != number && !self.waiting.contains(held) && !self.waited.contains(held)
        };
        while size > BUDGET_BYTES
            && let Some(at) = self.held.iter().position(may_go)
        {
            size -= self.held.remove(at).1.len();
        }
    }

    /// Adds what these bytes, which are the ones from `from`, have after the end of a part that is not whole.
    pub(super) fn extend(&mut self, from: u64, bytes: &[u8]) {
        for (number, part) in &mut self.held {
            let end = *number * PART_BYTES + part.len() as u64;
            let room = index(PART_BYTES).saturating_sub(part.len());
            if let Some(added) = end.checked_sub(from).and_then(|at| bytes.get(index(at)..)) {
                part.extend_from_slice(added.get(..room).unwrap_or(added));
            }
        }
    }

    /// Whether these bytes are the ones that are kept of the same place.
    pub(super) fn fits(&self, from: u64, bytes: &[u8]) -> bool {
        let to = from + bytes.len() as u64;
        let held = self.held.iter();
        let held = held.map(|(number, part)| (number * PART_BYTES, part));
        let compared = self.compared.iter().map(|(start, part)| (*start, part));
        held.chain(compared).all(|(start, part)| {
            let (low, high) = (from.max(start), to.min(start + part.len() as u64));
            low >= high
                || bytes.get(index(low - from)..index(high - from))
                    == part.get(index(low - start)..index(high - start))
        })
    }

    /// The last bytes that are held, at most so many, and where they are; without a part those that are only there to be
    /// compared. What is put into the file before them moves them, so they speak for all parts.
    pub(super) fn last_bytes(&self, most: u64) -> Option<(u64, Vec<u8>)> {
        let Some((number, part)) = self.held.iter().max_by_key(|(number, _)| *number) else {
            return self.compared.clone();
        };
        let start = part.len().saturating_sub(index(most));
        let bytes = part.get(start..).unwrap_or_default().to_vec();
        Some((*number * PART_BYTES + start as u64, bytes))
    }

    /// Drops all parts, and keeps these bytes to tell whether the file is still the same one.
    pub(super) fn keep_only_to_compare(&mut self, from: u64, bytes: Vec<u8>) {
        self.held.clear();
        self.compared = Some((from, bytes));
    }

    /// Lets go all but the part used last.
    pub(super) fn rest(&mut self) {
        let last = self.held.pop();
        self.held.clear();
        self.held.extend(last);
    }
}
