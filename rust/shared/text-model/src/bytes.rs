//! The bytes of a file, read in parts as they are needed and kept within a budget, so that a file of any size takes little
//! memory. It sees by the answers that the file changed (the rules of `file-bytes.ts` of the web app's text viewer).
//! Nothing here waits: what is missing is asked for with [`FileBytes::asks`], and who needed it tries again.

use std::collections::{BTreeMap, HashMap, VecDeque};

/// How much is asked for at a time.
pub(crate) const PART_BYTES: u64 = 256 * 1024;
/// How much is kept; the parts used least recently go first. A small file, which is read whole, fits.
const BUDGET_BYTES: usize = 4 * 1024 * 1024;
/// How much of what is known is compared to tell a file that grew from another one.
const PROBE_BYTES: u64 = 1024;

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

/// What an answer told of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    Nothing,
    /// The question of [`FileBytes::refresh`] is answered.
    Refreshed,
    /// The file is not the one that was read before: all of it was dropped.
    Replaced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Part(u64),
    Refresh,
    /// Reads what is known again, to judge an answer that is held back.
    Probe,
}

#[derive(Debug, Clone)]
struct Asked {
    purpose: Purpose,
    from: u64,
    to: u64,
    /// What was known of the file when it was asked.
    size: Option<u64>,
    version: Option<String>,
}

type Answered = (Asked, RangeAnswer);

#[derive(Debug, Default)]
pub struct FileBytes {
    /// By their number, the one used last at the end.
    parts: Vec<(u64, Vec<u8>)>,
    size: Option<u64>,
    version: Option<String>,
    /// How much of which part.
    wanted: BTreeMap<u64, u64>,
    asked: HashMap<u64, Asked>,
    /// An answer that is only right when the file is the same one, and those that came after it.
    doubted: Option<Answered>,
    held_back: VecDeque<Answered>,
    /// Questions that no part needs: a refresh, a probe.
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
            .filter(|number| !self.holds(*number, to))
            .collect();
        if !missing.is_empty() {
            for number in missing {
                let wanted = self.wanted.entry(number).or_default();
                *wanted = most.max(*wanted);
            }
            return Err(Missing);
        }
        let mut bytes = Vec::with_capacity(index(to - from));
        for number in numbers {
            let start = number * PART_BYTES;
            if let Some(at) = self.position(number) {
                let part = self.parts.remove(at);
                let within = |at: u64| index(at.saturating_sub(start)).min(part.1.len());
                bytes.extend_from_slice(part.1.get(within(from)..within(to)).unwrap_or_default());
                self.parts.push(part);
            }
        }
        Ok(bytes)
    }

    fn position(&self, number: u64) -> Option<usize> {
        self.parts.iter().position(|(held, _)| *held == number)
    }

    /// The last part of a file that grew since, and the first one after [`Self::read_start`], may end before what is asked for.
    fn holds(&self, number: u64, to: u64) -> bool {
        let part = self.position(number).and_then(|at| self.parts.get(at));
        part.is_some_and(|(_, bytes)| {
            number * PART_BYTES + bytes.len() as u64 >= to.min((number + 1) * PART_BYTES)
        })
    }

    /// What was wanted since the last call and is not on its way.
    pub fn asks(&mut self) -> Vec<RangeAsk> {
        let is_asked = |number: &u64| {
            let mut asked = self.asked.values();
            asked.any(|asked| asked.purpose == Purpose::Part(*number))
        };
        let parts: Vec<_> = std::mem::take(&mut self.wanted)
            .into_iter()
            .filter(|(number, _)| !is_asked(number))
            .map(|(number, length)| {
                self.asked_now(Purpose::Part(number), number * PART_BYTES, length)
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

    fn asked_now(&self, purpose: Purpose, from: u64, length: u64) -> Asked {
        Asked {
            purpose,
            from,
            to: from + length,
            size: self.size,
            version: self.version.clone(),
        }
    }

    /// Asks what was added at the end of the file and how large it is now.
    pub fn refresh(&mut self) {
        let is_refresh = |asked: &Asked| asked.purpose == Purpose::Refresh;
        let from = self.size().saturating_sub(PROBE_BYTES);
        if !self.asked.values().chain(&self.extra).any(is_refresh) {
            let length = self.size() - from + PART_BYTES;
            let asked = self.asked_now(Purpose::Refresh, from, length);
            self.extra.push(asked);
        }
    }

    /// Takes the answer to a question. One about a file that was forgotten meanwhile says nothing.
    pub fn take(&mut self, id: u64, answer: RangeAnswer) -> News {
        let Some(asked) = self.asked.remove(&id) else {
            return News::Nothing;
        };
        let mut news = if asked.purpose == Purpose::Probe {
            self.settle_doubt(&asked, &answer)
        } else if self.doubted.is_some() {
            self.held_back.push_back((asked, answer));
            News::Nothing
        } else {
            self.judge(asked, answer)
        };
        while self.doubted.is_none()
            && news != News::Replaced
            && let Some((asked, answer)) = self.held_back.pop_front()
        {
            let next = self.judge(asked, answer);
            if next != News::Nothing {
                news = next;
            }
        }
        news
    }

    /// A question failed. Answers held back for it are dropped, so that they are asked for again.
    pub fn failed(&mut self, id: u64) {
        let asked = self.asked.remove(&id);
        if asked.is_some_and(|asked| asked.purpose == Purpose::Probe) {
            self.doubted = None;
            self.held_back.clear();
        }
    }

    /// Looks whether the file is still the one it was.
    fn judge(&mut self, asked: Asked, answer: RangeAnswer) -> News {
        let size = answer.size;
        let is_same_time = match (&answer.version, &self.version) {
            (Some(version), Some(known)) => version == known,
            _ => true,
        };
        let known = match self.size {
            Some(known) if size != known || !is_same_time => known,
            _ => {
                self.size = Some(size);
                self.version = answer.version.clone().or_else(|| self.version.take());
                return self.accept(&asked, answer);
            }
        };
        // Overtaken by an answer that told of a larger file.
        let is_as_asked = Some(size) == asked.size && answer.version == asked.version;
        let is_between = Some(known) != asked.size
            && size < known
            && size >= asked.size.unwrap_or_default()
            && self.fits(asked.from, &answer.bytes);
        if is_as_asked || is_between {
            return self.accept(&asked, answer);
        }
        if size < known || !self.fits(asked.from, &answer.bytes) {
            return self.replaced();
        }
        let probe = self.probe(asked.from);
        match probe {
            None => self.conclude(&asked, answer),
            Some(probe) => {
                self.extra.push(probe);
                self.doubted = Some((asked, answer));
                News::Nothing
            }
        }
    }

    /// A little of the part used last, unless it is where `from` is, which was compared already.
    fn probe(&self, from: u64) -> Option<Asked> {
        let (number, bytes) = self.parts.last()?;
        if *number == from / PART_BYTES {
            return None;
        }
        let end = number * PART_BYTES + bytes.len() as u64;
        let start = end.saturating_sub(PROBE_BYTES);
        Some(self.asked_now(Purpose::Probe, start, end - start))
    }

    fn settle_doubt(&mut self, probe: &Asked, again: &RangeAnswer) -> News {
        let is_unchanged = again.bytes.len() as u64 == probe.to - probe.from
            && self.fits(probe.from, &again.bytes);
        match self.doubted.take() {
            Some((asked, answer)) if is_unchanged => self.conclude(&asked, answer),
            Some(_) => self.replaced(),
            None => News::Nothing,
        }
    }

    /// The file is the same one: it grew, or only its time changed.
    fn conclude(&mut self, asked: &Asked, answer: RangeAnswer) -> News {
        if answer.size == self.size() {
            // Nothing that was compared changed: what else is kept may be old.
            self.parts.clear();
        }
        self.size = Some(answer.size.max(self.size()));
        self.version.clone_from(&answer.version);
        self.accept(asked, answer)
    }

    fn accept(&mut self, asked: &Asked, answer: RangeAnswer) -> News {
        match asked.purpose {
            Purpose::Part(number) => {
                self.keep(number, answer.bytes);
                News::Nothing
            }
            Purpose::Refresh => {
                self.extend(asked, &answer.bytes);
                News::Refreshed
            }
            Purpose::Probe => News::Nothing,
        }
    }

    /// Adds what a refresh brought to the part that ended the file, so that it need not be read again.
    fn extend(&mut self, asked: &Asked, bytes: &[u8]) {
        let end = asked.size.unwrap_or_default();
        let added = bytes.get(index(end - asked.from)..).unwrap_or_default();
        let part = self.parts.iter_mut().find(|(number, part)| {
            number * PART_BYTES + part.len() as u64 == end && (part.len() as u64) < PART_BYTES
        });
        if let Some((_, part)) = part {
            let room = index(PART_BYTES).saturating_sub(part.len());
            part.extend_from_slice(added.get(..room).unwrap_or(added));
        }
    }

    /// Whether these bytes are the ones that are kept of the same place.
    fn fits(&self, from: u64, bytes: &[u8]) -> bool {
        let to = from + bytes.len() as u64;
        self.parts.iter().all(|(number, part)| {
            let start = number * PART_BYTES;
            let (low, high) = (from.max(start), to.min(start + part.len() as u64));
            low >= high
                || bytes.get(index(low - from)..index(high - from))
                    == part.get(index(low - start)..index(high - start))
        })
    }

    fn keep(&mut self, number: u64, bytes: Vec<u8>) {
        self.parts.retain(|(held, _)| *held != number);
        self.parts.push((number, bytes));
        let mut held: usize = self.parts.iter().map(|(_, bytes)| bytes.len()).sum();
        while held > BUDGET_BYTES && self.parts.len() > 1 {
            held -= self.parts.remove(0).1.len();
        }
    }

    /// Lets go what can be read again, but for a part that tells whether the file is still the same one.
    pub fn rest(&mut self) {
        let last = self.parts.pop();
        self.parts.clear();
        self.parts.extend(last);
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
