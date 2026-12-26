//! What a text asks and what is drawn of it, as JSON.

use fdash_json::Json;
use fdash_text_model::{
    BarView, MatchesQuestion, ScanAsk, ScanQuestion, Show, Sizes, Spot, TextAsk, TextMatch,
    TextOption, TextTool, TextViewer, ToolPanelView, ToolView,
};

const TOOLS: [(TextTool, &str); 12] = [
    (TextTool::Find, "find"),
    (TextTool::Line, "line"),
    (TextTool::Numbers, "numbers"),
    (TextTool::Wrap, "wrap"),
    (TextTool::Follow, "follow"),
    (TextTool::Retry, "retry"),
    (TextTool::Previous, "previous"),
    (TextTool::Next, "next"),
    (TextTool::MatchCase, "matchCase"),
    (TextTool::Stop, "stop"),
    (TextTool::Go, "go"),
    (TextTool::Close, "close"),
];

pub fn tool_of(name: &str) -> Option<TextTool> {
    let found = TOOLS.iter().find(|(_, known)| *known == name);
    found.map(|(tool, _)| *tool)
}

fn name_of(tool: TextTool) -> &'static str {
    let found = TOOLS.iter().find(|(known, _)| *known == tool);
    found.map_or("", |(_, name)| name)
}

fn object<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Json::Object(fields.into_iter().collect())
}

/// Places in a file and counts are far below 2^53.
#[expect(
    clippy::cast_precision_loss,
    reason = "numbers of bytes, lines and rows are below 2^53"
)]
const fn number(value: u64) -> Json {
    Json::Number(value as f64)
}

const fn count(value: usize) -> Json {
    number(value as u64)
}

fn maybe<T>(value: Option<T>, make: impl FnOnce(T) -> Json) -> Json {
    value.map_or(Json::Null, make)
}

pub fn settled(text: &mut TextViewer, now: u64) -> String {
    let asks = text.settle(now).into_iter().map(ask).collect();
    let body = text.frame(Sizes { is_binary: true });
    let show = text.take_show();
    let blocks = text.blocks().map(|block| {
        let before = maybe(text.lines_before(block), number);
        Json::List(vec![number(block.id), before])
    });
    let (current, found) = text.marked();
    let spots = |found: TextMatch| spots(text, found.byte, found.byte + found.bytes);
    let others = found.iter().filter(|found| Some(**found) != current);
    object([
        ("asks", Json::List(asks)),
        ("wake", maybe(text.next_wake(), number)),
        ("byte", number(text.place())),
        ("blocks", Json::List(blocks.collect())),
        ("isBeginning", Json::Bool(text.has_beginning())),
        ("show", maybe(show, |show| self::show(text, show))),
        ("wordWrap", Json::Bool(text.options().word_wrap)),
        ("numberColumns", count(body.number_columns)),
        ("status", body.status.into()),
        ("place", body.place.into()),
        (
            "note",
            maybe(body.note, |note| {
                object([
                    ("text", note.text.into()),
                    ("isFailure", Json::Bool(note.is_failure)),
                ])
            }),
        ),
        ("tools", tools(&body.tools)),
        ("panel", maybe(body.panel, panel)),
        ("bar", maybe(body.bar, bar)),
        ("isFieldUsed", Json::Bool(text.is_field_used())),
        (
            "selected",
            maybe(text.selected(), |(from, to)| self::spots(text, from, to)),
        ),
        ("current", maybe(current, spots)),
        ("found", Json::List(others.copied().map(spots).collect())),
    ])
    .to_text()
}

fn show(
    text: &TextViewer,
    Show {
        target,
        is_seen_enough,
    }: Show,
) -> Json {
    object([
        ("place", spots(text, target.byte, target.until)),
        ("isAcross", Json::Bool(target.until > target.byte)),
        ("fraction", Json::Number(target.fraction)),
        ("isSeenEnough", Json::Bool(is_seen_enough)),
    ])
}

/// Two places in the loaded text, as numbers.
fn spots(text: &TextViewer, from: u64, to: u64) -> Json {
    let spot = |spot: Option<(u64, Spot)>| {
        let (block, spot) = spot?;
        Some([number(block), count(spot.line), count(spot.unit)])
    };
    match (spot(text.spot_of(from)), spot(text.spot_of(to))) {
        (Some(from), Some(to)) => Json::List(from.into_iter().chain(to).collect()),
        _ => Json::Null,
    }
}

fn tools(tools: &[ToolView]) -> Json {
    let tool = |tool: &ToolView| {
        object([
            ("tool", name_of(tool.tool).into()),
            ("text", tool.text.into()),
            ("label", tool.label.into()),
            ("key", maybe(tool.key, Json::from)),
            ("isOn", Json::Bool(tool.is_on)),
        ])
    };
    Json::List(tools.iter().map(tool).collect())
}

fn panel(panel: ToolPanelView) -> Json {
    object([
        ("label", panel.label.into()),
        ("text", panel.text.into()),
        ("tools", tools(&panel.tools)),
        ("outcome", panel.outcome.into()),
    ])
}

fn bar(bar: BarView) -> Json {
    object([
        ("position", Json::Number(bar.position)),
        ("label", maybe(bar.label, Json::from)),
    ])
}

fn ask(ask: TextAsk) -> Json {
    match ask {
        TextAsk::Range(range) => object([
            ("ask", "range".into()),
            ("id", number(range.id)),
            ("from", number(range.from)),
            ("to", number(range.to)),
        ]),
        TextAsk::Token => object([("ask", "token".into())]),
        TextAsk::Scan(id, scan) => {
            let (route, query) = question(&scan);
            object([
                ("ask", "scan".into()),
                ("id", number(id)),
                ("token", scan.token.into()),
                ("route", route.into()),
                ("query", Json::Object(query.into_iter().collect())),
            ])
        }
        TextAsk::CancelScan(id) => object([("ask", "cancel".into()), ("id", number(id))]),
        TextAsk::Copy(text) => object([("ask", "copy".into()), ("text", text.into())]),
        TextAsk::Toggle(option) => {
            let option = match option {
                TextOption::WordWrap => "wordWrap",
                TextOption::LineNumbers => "lineNumbers",
            };
            object([("ask", "toggle".into()), ("option", option.into())])
        }
    }
}

fn question(ask: &ScanAsk) -> (&'static str, Vec<(&'static str, Json)>) {
    let mut query = vec![("encoding", ask.encoding.dto().as_str().into())];
    let text = |number: u64| Json::from(number.to_string());
    let MatchesQuestion {
        query: wanted,
        from,
        to,
        back,
        limit,
    } = match &ask.question {
        ScanQuestion::LineAt(byte) => {
            query.push(("byte", text(*byte)));
            return ("lines", query);
        }
        ScanQuestion::StartOfLine(line) => {
            query.push(("line", text(*line)));
            return ("lines", query);
        }
        ScanQuestion::Matches(question) => question,
    };
    query.push(("query", wanted.text.clone().into()));
    query.push(("limit", text(*limit)));
    if wanted.match_case {
        query.push(("matchCase", "true".into()));
    }
    if *back {
        query.push(("direction", "back".into()));
    }
    query.extend(from.map(|from| ("from", text(from))));
    query.extend(to.map(|to| ("to", text(to))));
    ("matches", query)
}
