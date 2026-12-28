//! The bytes of a file, read in parts as they are needed and kept within a budget, so that a file of any size takes
//! little memory. Nothing here waits: what is missing is asked for with [`FileBytes::asks`], and who needed it tries
//! again.
//!
//! Which file an answer belongs to: one that tells the size and the time that are known is of the file that is known. Any
//! other one waits for a look at bytes that are kept, asked for after it came. When they are still the same, the file was
//! the same one all the time in between, and so is the answer; else the file is another one. A question asked before
//! those bytes were there is outside that time: its answer is dropped and asked for again.

use std::collections::{BTreeMap, HashMap};

use super::parts::Parts;

/// How much is asked for at a time.
pub(crate) const PART_BYTES: u64 = 256 * 1024;
/// How much of what is kept is compared to tell a file that grew from another one.
const LOOK_BYTES: u64 = 1024;
/// So many times after each other a part may be read in vain.
const MOST_IN_VAIN: u32 = 3;

/// A part of a file as the core answers it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RangeAnswer {
    pub bytes: Vec<u8>,
    /// The size of the whole file now.
    pub size: u64,
    /// Another text when the file was changed.
    pub version: Option<String>,
}

/// Bytes to ask for, up to but not including `to`; fewer come when the file ends before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeAsk {
    pub id: u64,
    pub from: u64,
    pub to: u64,
}

/// Some of the bytes are not here yet; they will be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missing;

/// What an answer told of the file, for every view of it ([`crate::TextView::told`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Nothing,
    /// The question of [`FileBytes::refresh`] is answered.
    Refreshed,
    /// The file is not the one that was read before: all of it was dropped.
    Replaced,
    /// Bytes did not come, for this reason.
    NotRead(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Part(u64),
    Refresh,
    /// Reads some of what is kept again, for the answers that wait.
    Look,
}

#[derive(Debug, Clone, Copy)]
struct Asked {
    purpose: Purpose,
    from: u64,
    to: u64,
}

#[derive(Debug)]
struct Answered {
    id: u64,
    asked: Asked,
    answer: RangeAnswer,
}

/// Bytes that are kept and read again.
#[derive(Debug)]
struct Look {
    from: u64,
    bytes: Vec<u8>,
    /// How many of the answers that wait came before it was asked.
    covers: usize,
}

#[derive(Debug, Default)]
pub struct FileBytes {
    parts: Parts,
    size: Option<u64>,
    version: Option<String>,
    /// How much of which part.
    wanted: BTreeMap<u64, u64>,
    asked: HashMap<u64, Asked>,
    /// The last question asked before the file was known by bytes that are still kept.
    known_after: u64,
    look: Option<Look>,
    /// Answers that wait for a look.
    waiting: Vec<Answered>,
    /// How often parts were read in vain since some were read well.
    in_vain: u32,
    /// Questions that no part needs: a refresh, a look.
    extra: Vec<Asked>,
    last_id: u64,
}

impl FileBytes {
    /// The size of the file as the last answer told it; 0 before the first one.
    pub fn size(&self) -> u64 {
        self.size.unwrap_or_default()
    }

    pub fn is_known(&self) -> bool {
        self.size.is_some()
    }

    /// The bytes from `from` up to but not including `to`, or up to the end of the file.
    pub fn read(&mut self, from: u64, to: u64) -> Result<Vec<u8>, Missing> {
        self.read_parts(from, to, PART_BYTES)
    }

    /// The first bytes of the file, up to `length`: no more of it is asked for, for who goes on at another place.
    pub fn read_start(&mut self, length: u64) -> Result<Vec<u8>, Missing> {
        self.read_parts(0, length, length)
    }

    fn read_parts(&mut self, from: u64, to: u64, most: u64) -> Result<Vec<u8>, Missing> {
        let to = to.min(self.size.unwrap_or(to));
        if from >= to && self.is_known() {
            return Ok(Vec::new());
        }
        let numbers = from / PART_BYTES..to.div_ceil(PART_BYTES);
        let missing: Vec<_> = numbers
            .clone()
            .filter(|number| !self.parts.has(*number, to))
            .collect();
        if !missing.is_empty() {
            self.parts.wait_for(numbers);
            for number in missing {
                let wanted = self.wanted.entry(number).or_default();
                *wanted = most.max(*wanted);
            }
            return Err(Missing);
        }
        self.in_vain = 0;
        Ok(self.parts.read(numbers, from, to))
    }

    /// What was wanted since the last call and is not on its way.
    pub fn asks(&mut self) -> Vec<RangeAsk> {
        self.parts.pass();
        let wanted = std::mem::take(&mut self.wanted);
        let is_asked = |number: &u64| {
            let mut asked = self.unsettled();
            asked.any(|asked| asked.purpose == Purpose::Part(*number))
        };
        let parts: Vec<_> = wanted
            .into_iter()
            .filter(|(number, _)| !is_asked(number))
            .map(|(number, length)| {
                let from = number * PART_BYTES;
                Asked {
                    purpose: Purpose::Part(number),
                    from,
                    to: from + length,
                }
            })
            .collect();
        let mut asks = Vec::new();
        for asked in std::mem::take(&mut self.extra).into_iter().chain(parts) {
            self.last_id += 1;
            asks.push(RangeAsk {
                id: self.last_id,
                from: asked.from,
                to: asked.to,
            });
            self.asked.insert(self.last_id, asked);
        }
        asks
    }

    /// The questions that wait for an answer, or whose answer waits for another one.
    fn unsettled(&self) -> impl Iterator<Item = &Asked> {
        let waiting = self.waiting.iter().map(|answered| &answered.asked);
        self.asked.values().chain(&self.extra).chain(waiting)
    }

    /// Asks what was added at the end of the file and how large it is now.
    pub fn refresh(&mut self) {
        let is_refresh = |asked: &Asked| asked.purpose == Purpose::Refresh;
        if !self.unsettled().any(is_refresh) {
            self.extra.push(Asked {
                purpose: Purpose::Refresh,
                from: self.size().saturating_sub(LOOK_BYTES),
                to: self.size() + PART_BYTES,
            });
        }
    }

    /// Takes the answer to a question. One about a file that was forgotten meanwhile says nothing.
    pub fn take(&mut self, id: u64, answer: RangeAnswer) -> News {
        let Some(asked) = self.asked.remove(&id) else {
            return News::Nothing;
        };
        if asked.purpose == Purpose::Look {
            self.settle(&answer)
        } else {
            self.judge(Answered { id, asked, answer })
        }
    }

    /// A question failed. Answers that wait for it are dropped, so that they are asked for again.
    /// `false` for one about a file that was forgotten meanwhile.
    pub fn failed(&mut self, id: u64) -> bool {
        let asked = self.asked.remove(&id);
        if asked
            .as_ref()
            .is_some_and(|asked| asked.purpose == Purpose::Look)
        {
            self.look = None;
            self.waiting.clear();
        }
        asked.is_some()
    }

    /// Whether an answer tells the size and the time that are known. One without bytes tells no time.
    fn is_as_known(&self, answer: &RangeAnswer) -> bool {
        let is_same_time = match (&answer.version, &self.version) {
            (Some(version), Some(known)) => version == known,
            _ => true,
        };
        self.size == Some(answer.size) && is_same_time
    }

    fn learn(&mut self, answer: &RangeAnswer) {
        self.size = Some(answer.size);
        self.version = answer.version.clone().or_else(|| self.version.take());
    }

    /// Looks whether an answer is of the file that is known.
    fn judge(&mut self, answered: Answered) -> News {
        let Answered { id, asked, answer } = &answered;
        let is_first = !self.is_known();
        let fits = self.parts.fits(asked.from, &answer.bytes);
        if self.is_as_known(answer) && fits {
            return self.accept(answered);
        }
        if !is_first && *id <= self.known_after {
            return self.ask_again(answered.asked);
        }
        let Some((from, bytes)) = self.parts.last_bytes(LOOK_BYTES) else {
            // Nothing is kept that it could be mixed with, and it is newer than what is known.
            if answer.size < self.size() {
                return self.replaced();
            }
            self.known_after = self.last_id;
            self.learn(answer);
            return self.accept(answered);
        };
        if !fits {
            return self.replaced();
        }
        let to = from + bytes.len() as u64;
        let has_looked = asked.from <= from && to <= asked.from + answer.bytes.len() as u64;
        // What is known stands still while a look is on its way.
        if has_looked && answer.size > self.size() && self.look.is_none() {
            self.learn(answer);
            return self.accept(answered);
        }
        self.waiting.push(answered);
        if self.look.is_none() {
            self.extra.push(Asked {
                purpose: Purpose::Look,
                from,
                to,
            });
            let covers = self.waiting.len();
            self.look = Some(Look {
                from,
                bytes,
                covers,
            });
        }
        News::Nothing
    }

    /// Bytes that are kept were read again: judges the answers that waited for it.
    fn settle(&mut self, again: &RangeAnswer) -> News {
        let Some(look) = self.look.take() else {
            return News::Nothing;
        };
        if again.bytes != look.bytes || again.size < self.size() {
            return self.replaced();
        }
        let is_touched = again.size == self.size() && !self.is_as_known(again);
        if is_touched {
            // Only its time changed: what was not compared may be old.
            self.parts.keep_only_to_compare(look.from, look.bytes);
            self.known_after = self.last_id;
        }
        self.learn(again);
        let mut news = News::Nothing;
        let mut is_in_vain = false;
        let waiting = std::mem::take(&mut self.waiting);
        for (at, answered) in waiting.into_iter().enumerate() {
            let is_covered = at < look.covers && !is_touched;
            let is_part = matches!(answered.asked.purpose, Purpose::Part(_));
            is_in_vain |= is_touched && is_part && !self.is_as_known(&answered.answer);
            // How large the file is, which is all a refresh asks, was told by the look too.
            let is_told =
                answered.asked.purpose == Purpose::Refresh && answered.answer.size == self.size();
            let next = if at < look.covers && is_told {
                self.accept(answered)
            } else if !is_covered || self.is_as_known(&answered.answer) {
                self.judge(answered)
            } else if answered.answer.size < self.size() {
                self.accept(answered)
            } else {
                self.ask_again(answered.asked)
            };
            match next {
                News::Nothing => {}
                News::Replaced => return next,
                _ => news = next,
            }
        }
        self.in_vain += u32::from(is_in_vain);
        if news == News::Nothing && self.in_vain >= MOST_IN_VAIN {
            self.in_vain = 0;
            return News::NotRead("The file changes faster than it can be read.".to_owned());
        }
        news
    }

    /// Who waits for a part wants it again anyway.
    fn ask_again(&mut self, asked: Asked) -> News {
        if asked.purpose == Purpose::Refresh {
            self.refresh();
        }
        News::Nothing
    }

    fn accept(&mut self, answered: Answered) -> News {
        let Answered { asked, answer, .. } = answered;
        match asked.purpose {
            Purpose::Part(number) => {
                self.parts.keep(number, answer.bytes);
                News::Nothing
            }
            Purpose::Refresh => {
                // So that the part that ended the file need not be read again.
                self.parts.extend(asked.from, &answer.bytes);
                News::Refreshed
            }
            Purpose::Look => News::Nothing,
        }
    }

    /// Lets go what can be read again, but for a part that tells whether the file is still the same one.
    pub fn rest(&mut self) {
        self.parts.rest();
    }

    fn replaced(&mut self) -> News {
        self.forget();
        News::Replaced
    }

    /// Drops all that is known of the file.
    pub fn forget(&mut self) {
        let last_id = self.last_id;
        *self = Self {
            last_id,
            ..Self::default()
        };
    }
}

/// A place in what is held, which always fits.
pub(crate) fn index(place: u64) -> usize {
    usize::try_from(place).unwrap_or(usize::MAX)
}
