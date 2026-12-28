//! What a page has to do for a text and draw of it, as the messages of the contract.

use fdash_contracts::{
    TextAskCancel, TextAskDto, TextAskRead, TextAskToggle, TextBlockDto, TextShowDto, TextSpanDto,
    TextSpotDto, TextViewDto,
};
use fdash_text_model::{Show, Spot, TextAsk, TextMatch, TextViewer};

use crate::page::{Page, Question};

impl Page {
    pub(crate) fn settle(&mut self, now: u64) -> TextViewDto {
        let asks = self.text.settle(now);
        let asks = asks
            .into_iter()
            .filter_map(|ask| self.ask_of(ask))
            .collect();
        let show = self.text.take_show();
        let arrival = self.text.take_arrival();
        let text = &self.text;
        let blocks = text.blocks().map(|block| TextBlockDto {
            id: block.id,
            before: text.lines_before(block),
        });
        let (current, found) = text.marked();
        let span_of = |found: TextMatch| span(text, found.byte, found.byte + found.bytes);
        let others = found.iter().filter(|found| Some(**found) != current);
        TextViewDto {
            asks,
            wake: text.next_wake(),
            byte: text.place(),
            blocks: blocks.collect(),
            is_beginning: text.has_beginning(),
            show: show.map(|show| self::show(text, show)),
            word_wrap: text.options().word_wrap,
            frame: text.frame(),
            news: text.news(),
            arrival,
            selected: text.selected().and_then(|(from, to)| span(text, from, to)),
            current: current.and_then(span_of),
            found: others.filter_map(|found| span_of(*found)).collect(),
        }
    }

    fn ask_of(&mut self, ask: TextAsk) -> Option<TextAskDto> {
        let question = match ask {
            TextAsk::Range(ask) => Question::Range(ask),
            TextAsk::Scan(id, ask) => Question::Scan(id, ask),
            TextAsk::Token => return Some(TextAskDto::Token),
            TextAsk::CancelScan(scan) => {
                let id = self.cancel(scan)?;
                return Some(TextAskDto::Cancel(TextAskCancel { id }));
            }
            TextAsk::Toggle(option) => return Some(TextAskDto::Toggle(TextAskToggle { option })),
            // The browser copies.
            TextAsk::Copy(_) => return None,
        };
        let (id, request) = self.ask(question);
        let range = request.range_header().map(Into::into);
        let query = request.query.into_iter();
        Some(TextAskDto::Read(TextAskRead {
            id,
            path: request.path.into(),
            query: query.map(|(name, value)| (name, value.into())).collect(),
            range,
        }))
    }
}

fn show(text: &TextViewer, show: Show) -> TextShowDto {
    let Show {
        target,
        is_seen_enough,
    } = show;
    TextShowDto {
        place: span(text, target.byte, target.until),
        is_across: target.until > target.byte,
        fraction: target.fraction,
        is_seen_enough,
    }
}

/// Two places in the loaded text.
fn span(text: &TextViewer, from: u64, to: u64) -> Option<TextSpanDto> {
    let spot = |(block, spot): (u64, Spot)| TextSpotDto {
        block,
        line: spot.line as u64,
        unit: spot.unit as u64,
    };
    Some(TextSpanDto {
        from: text.spot_of(from).map(spot)?,
        to: text.spot_of(to).map(spot)?,
    })
}
