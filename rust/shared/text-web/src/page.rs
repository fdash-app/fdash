//! A text of a page: what the page tells it, and the answers of the core that come through the page.

use std::collections::HashMap;
use std::num::NonZeroUsize;

use fdash_contracts::{
    TextKeyDoneDto, TextOptionsDto, TextSpanDto, TextSpotDto, TextToldAnswer, TextToldDto,
    TextToldOpen, WireText,
};
use fdash_text_model::{
    ContentAnswer, ContentHead, ContentRequest, CoreFailure, EncodingAsk, KeyDone, RangeAsk,
    Reading, ScanAsk, Spot, TextAct, TextOptions, TextViewer,
};

/// What the page reads for the text.
#[derive(Debug)]
pub(crate) enum Question {
    Range(RangeAsk),
    Scan(u64, ScanAsk),
    Encoding(EncodingAsk),
}

#[derive(Debug)]
pub(crate) struct Page {
    pub text: TextViewer,
    path: String,
    /// With the answer while it comes.
    asked: HashMap<u64, (Question, Option<Reading>)>,
    last_id: u64,
}

fn text_of(text: &WireText) -> String {
    text.to_string_lossy().into_owned()
}

fn options_of(options: &TextOptionsDto) -> TextOptions {
    TextOptions {
        word_wrap: options.word_wrap,
        line_numbers: options.line_numbers,
        break_lines_after: options
            .break_lines_after
            .and_then(|bytes| NonZeroUsize::new(usize::try_from(bytes).ok()?)),
    }
}

impl Page {
    pub(crate) fn new(open: &TextToldOpen, now: u64) -> Self {
        let mut text = match open.path {
            Some(_) => TextViewer::new(open.byte, options_of(&open.options), now),
            None => TextViewer::own(open.byte, options_of(&open.options), now),
        };
        text.read_as(open.encoding);
        Self {
            text,
            path: open.path.as_ref().map_or_else(String::new, text_of),
            asked: HashMap::new(),
            last_id: 0,
        }
    }

    /// Takes a message, and says what became of it; a key may be none for a text.
    pub(crate) fn tell(&mut self, told: TextToldDto, now: u64) -> TextKeyDoneDto {
        self.text.pass(now);
        match told {
            // Another file is another page.
            TextToldDto::Open(_) => {}
            TextToldDto::Replaced => self.text.replace(),
            TextToldDto::Options(told) => self.text.set_options(options_of(&told.options)),
            TextToldDto::Encoding(told) => self.text.choose_encoding(told.encoding),
            TextToldDto::Search(told) => {
                let text = told.text.as_ref().map(text_of);
                self.text.search_for(text.as_deref(), told.match_case);
            }
            TextToldDto::Follow(told) => self.text.set_follow(told.is_on),
            TextToldDto::Act(told) => self.text.do_act(&told.act),
            TextToldDto::Seen(told) => {
                if let Some((from, to)) = self.bytes_of(&told.span) {
                    self.text.act(TextAct::Seen(from, to));
                }
            }
            TextToldDto::Selected(told) => {
                let range = told.span.and_then(|span| self.bytes_of(&span));
                self.text.act(TextAct::Selected(range));
            }
            TextToldDto::Touched(told) => self.text.act(TextAct::Touched(told.is_touched)),
            TextToldDto::Bar(told) => self.text.act(TextAct::BarHeld(told.position)),
            TextToldDto::Retry => self.text.retry(),
            TextToldDto::Key(told) => {
                return match self.text.key(&text_of(&told.chord)) {
                    KeyDone::NotMine => TextKeyDoneDto::NotMine,
                    KeyDone::Done => TextKeyDoneDto::Done,
                    KeyDone::Scroll(_) => TextKeyDoneDto::Scroll,
                };
            }
            TextToldDto::Left => self.text.rest(),
            TextToldDto::Token(told) => {
                self.text.token(Ok((text_of(&told.token), told.seconds)));
            }
            TextToldDto::NoToken(told) => self.text.token(Err(text_of(&told.message))),
            TextToldDto::Answer(told) => self.begin(&told),
            TextToldDto::Answered(told) => self.end(told.id, None),
            TextToldDto::NotAnswered(told) => self.end(told.id, Some(text_of(&told.message))),
        }
        TextKeyDoneDto::Done
    }

    fn bytes_of(&self, span: &TextSpanDto) -> Option<(u64, u64)> {
        let byte = |spot: &TextSpotDto| {
            let place = Spot {
                line: usize::try_from(spot.line).ok()?,
                unit: usize::try_from(spot.unit).ok()?,
            };
            self.text.byte_of(spot.block, place)
        };
        byte(&span.from).zip(byte(&span.to))
    }

    /// The request of a question, with the number its answer comes under.
    pub(crate) fn ask(&mut self, question: Question) -> (u64, ContentRequest) {
        let request = match &question {
            Question::Range(ask) => ContentRequest::range(self.path.clone(), ask.from, ask.to),
            Question::Scan(_, ask) => ContentRequest::scan(ask),
            Question::Encoding(ask) => ContentRequest::encoding(self.path.clone(), ask.question),
        };
        self.last_id += 1;
        self.asked.insert(self.last_id, (question, None));
        (self.last_id, request)
    }

    /// Nobody waits for a scan any more; its answer comes under the number this gives.
    pub(crate) fn cancel(&mut self, scan: u64) -> Option<u64> {
        let mut asked = self.asked.iter();
        let is_it = |question: &Question| matches!(question, Question::Scan(id, _) if *id == scan);
        let id = asked.find_map(|(id, (question, _))| is_it(question).then_some(*id))?;
        self.asked.remove(&id);
        Some(id)
    }

    fn begin(&mut self, told: &TextToldAnswer) {
        let headers = [
            ("content-range", &told.content_range),
            ("last-modified", &told.last_modified),
        ];
        let headers = headers
            .into_iter()
            .filter_map(|(name, value)| Some((name.to_owned(), text_of(value.as_ref()?))));
        let head = ContentHead {
            status: u16::try_from(told.status).unwrap_or(500),
            headers: headers.collect(),
        };
        if let Some((question, reading)) = self.asked.get_mut(&told.id) {
            *reading = Some(match question {
                Question::Range(ask) => Reading::range(ask.from, ask.to, head),
                Question::Scan(_, ask) => Reading::scan(&ask.question, head),
                Question::Encoding(_) => Reading::encoding(head),
            });
        }
    }

    pub(crate) fn take(&mut self, id: u64, bytes: &[u8]) {
        if let Some((question, Some(reading))) = self.asked.get_mut(&id)
            && let Some(progress) = reading.take(bytes)
            && let Question::Scan(scan, _) = question
        {
            self.text.progressed(*scan, progress);
        }
    }

    /// The answer ended, or did not come whole for a reason.
    fn end(&mut self, id: u64, broken: Option<String>) {
        let Some((question, reading)) = self.asked.remove(&id) else {
            return;
        };
        let answer = match (reading, broken) {
            (Some(reading), None) => reading.end(),
            (_, why) => Err(CoreFailure::protocol(why.unwrap_or_default())),
        };
        match (question, answer) {
            (Question::Range(ask), Ok(ContentAnswer::Range(answer))) => {
                self.text.ranged(ask.id, Ok(answer));
            }
            (Question::Range(ask), Err(why)) => self.text.ranged(ask.id, Err(why.message)),
            (Question::Scan(scan, _), Ok(ContentAnswer::Scan(answer))) => {
                self.text.scanned(scan, Ok(answer));
            }
            (Question::Scan(scan, _), Err(why)) => self.text.scanned(scan, Err(why)),
            (Question::Encoding(ask), Ok(ContentAnswer::Encoding(charset))) => {
                self.text.told_encoding(ask.id, Ok(charset));
            }
            (Question::Encoding(ask), Err(why)) => {
                self.text.told_encoding(ask.id, Err(why.message));
            }
            // An answer of another kind than asked cannot come: `begin` made it.
            _ => {}
        }
    }
}
