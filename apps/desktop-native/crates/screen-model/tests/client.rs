//! `client/`: how a screen is opened, sent to, opened again and closed, with a core that answers as the case says.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where something is wrong"
)]

mod support;

use fdash_contracts::{
    ErrorBody, ErrorCode, Json, ScreenMessage, Wire as _, WireText,
    WsServerMessageScreenChangedPayload,
};
use fdash_screen_model::client::{NotOpened, NotSent, Phase, ScreenAsk, ScreenClient, id_of_call};
use fdash_screen_model::{At, DraftValue, value_of};
use support::{Look, assert_same, files, matches, number, object, texts};

fn refusal(code: &str) -> ErrorBody {
    ErrorBody {
        code: ErrorCode::read(Json::from(code)).unwrap(),
        message: "Not now".into(),
        details: None,
    }
}

/// What a step led to.
#[derive(Default)]
struct Done {
    opened: Vec<WireText>,
    closed: Vec<WireText>,
    sends: Vec<Json>,
    told: Vec<Json>,
    calls: usize,
}

struct Core {
    client: ScreenClient,
    now: u64,
    open: String,
    send: String,
    refuses: String,
}

impl Core {
    fn answers(&mut self, answers: &Json) {
        for (name, answer) in answers.fields() {
            match &*name.to_string_lossy() {
                "open" => self.open = answer.text(),
                "send" => self.send = answer.text(),
                "refuses" => self.refuses = answer.text(),
                other => panic!("no such answer: {other}"),
            }
        }
    }

    fn opens(&mut self, session: &str) {
        let answer = match self.open.as_str() {
            "none" => return,
            "fine" => Ok(()),
            "network" => Err(NotOpened::Unreached),
            code => Err(NotOpened::Refused(refusal(code))),
        };
        self.client.opened(session, answer, self.now);
    }

    fn takes(&mut self, session: &str, messages: &[ScreenMessage]) {
        let is_refused = |one: &ScreenMessage| one.to_json().get("type").text() == self.refuses;
        let answer = match self.send.as_str() {
            _ if messages.iter().any(is_refused) => Err(NotSent::Refused),
            "fine" => Ok(()),
            "network" => Err(NotSent::Unreached),
            "NOT_FOUND" => Err(NotSent::Lost),
            other => panic!("no such answer: {other}"),
        };
        self.client.sent(session, answer, self.now);
    }

    fn user(&mut self, act: &Json) {
        match act.get("do").text().as_str() {
            "change" => {
                let value = DraftValue::Text(act.get("value").wire());
                let typing = self.client.typing().unwrap();
                typing.change(&act.get("id").wire(), value, None);
            }
            "retry" => self.client.retry(),
            "close" => self.client.close(act.get("isGone").is_true(), self.now),
            other => panic!("no such act: {other}"),
        }
    }

    fn settle(&mut self) -> Done {
        let mut done = Done::default();
        loop {
            let asks = self.client.settle(self.now);
            if asks.is_empty() {
                return done;
            }
            for ask in asks {
                match ask {
                    ScreenAsk::Open { session } => {
                        self.opens(&session);
                        done.opened.push(session.as_str().into());
                    }
                    ScreenAsk::Send { session, messages } => {
                        self.takes(&session, &messages);
                        let messages = messages.iter().map(|one| one.to_json());
                        done.sends.push(Json::List(messages.collect()));
                    }
                    ScreenAsk::Close { session } => done.closed.push(session.as_str().into()),
                    ScreenAsk::Call { session, call } => {
                        done.calls += 1;
                        let files = [("files", Some(Json::List(Vec::new())))];
                        let chosen = Ok(object(files));
                        self.client.answered(&session, id_of_call(&call), chosen);
                    }
                    ScreenAsk::Tell(news) => done.told.push(news.to_json()),
                }
            }
        }
    }

    fn check(&self, step: &Json, what: &str) {
        let (phase, error) = match self.client.phase() {
            Phase::Opening => ("opening", Json::Null),
            Phase::Open => ("open", Json::Null),
            Phase::Ended(error) => ("ended", error.to_json()),
        };
        if let Some(expected) = step.at("phase") {
            assert_eq!(phase, expected.text(), "{what}");
        }
        if let Some(expected) = step.at("error") {
            assert!(matches(&error, expected), "{what}: {}", error.to_text());
        }
        if let Some(name) = step.at("errorNames") {
            let text = error.to_text().to_string();
            assert!(text.contains(&name.text()), "{what}: {text}");
        }
        let view = self.client.view();
        for (id, expected) in step.get("shows").fields() {
            let view = view.unwrap();
            let own = view.screen.elements.get(&id).and_then(value_of);
            let draft = view.drafts.get(&At::Field(id)).map(|one| one.value.clone());
            let expected = DraftValue::Text(expected.wire());
            assert_eq!(draft.or(own), Some(expected), "{what}");
        }
        if let Some(expected) = step.at("notices") {
            let list = view.unwrap().notices.list().iter();
            let notices = Json::List(list.map(|one| one.to_json()).collect());
            assert!(matches(&notices, expected), "{what}: {}", notices.to_text());
        }
    }
}

fn check_done(done: &Done, step: &Json, what: &str) {
    let now = [
        ("opened", texts(&done.opened)),
        ("closed", texts(&done.closed)),
        ("sends", Json::List(done.sends.clone())),
        ("calls", number(done.calls)),
    ];
    for (name, now) in now {
        if let Some(expected) = step.at(name) {
            assert_same(&now, expected, &format!("{what}: {name}"));
        }
    }
    if let Some(expected) = step.at("told") {
        let told = Json::List(done.told.clone());
        assert!(matches(&told, expected), "{what}: {}", told.to_text());
    }
}

#[test]
fn every_case_goes_as_written() {
    for (file, whole) in files("client") {
        for case in whole.get("cases").items() {
            let mut core = Core {
                client: ScreenClient::new("s".into()),
                now: 0,
                open: "fine".into(),
                send: "fine".into(),
                refuses: String::new(),
            };
            for step in case.get("steps").items() {
                let names = (case.get("what").text(), step.get("what").text());
                let what = format!("{file}: {}: {}", names.0, names.1);
                core.answers(step.get("answers"));
                for act in step.get("user").items() {
                    core.user(act);
                }
                if let Some(news) = step.at("core") {
                    core.client
                        .told(news_of(news, whole.get("updates")), core.now);
                }
                for _ in 0..step.at("resync").map_or(0, Look::whole) {
                    core.client.resync();
                }
                let ms = step.at("pass").map_or(0, Look::whole);
                core.now += ms.unsigned_abs();
                let done = core.settle();
                core.check(step, &what);
                check_done(&done, step, &what);
            }
        }
    }
}

/// With the update that a name stands for.
fn news_of(news: &Json, updates: &Json) -> WsServerMessageScreenChangedPayload {
    let named = |json: &Json| updates.get(&json.text()).clone();
    let update = news.at("update").map(|one| match one {
        Json::Text(_) => named(one),
        _ => one.clone(),
    });
    let ended = news.at("ended").cloned();
    let session = Some(news.get("session").clone());
    let whole = object([("session", session), ("update", update), ("ended", ended)]);
    WsServerMessageScreenChangedPayload::read(whole).unwrap()
}
