//! What fdash itself says in a screen.

use crate::session::Notice;
use crate::typed::DraftProblem;

/// Says a text of fdash by its key, with values for the names in it, in the user's language.
pub type Say<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> String;

pub fn problem_text(problem: &DraftProblem, say: Say<'_>) -> String {
    match problem {
        DraftProblem::Required => say("screens.required", &[]),
        DraftProblem::Number => say("screens.notNumber", &[]),
        DraftProblem::MinOrMaxOrLong(limit) => {
            let key = match limit.kind.as_str() {
                "min" => "screens.least",
                "max" => "screens.most",
                _ => "screens.tooLong",
            };
            say(key, &[("limit", &limit.limit.to_string())])
        }
    }
}

pub fn news_text(news: &Notice, say: Say<'_>) -> String {
    match news {
        Notice::PasteCut(cut) => {
            let (taken, lines) = (cut.taken.to_string(), cut.lines.to_string());
            say("screens.pasteCut", &[("taken", &taken), ("lines", &lines)])
        }
        Notice::OpenedAgain(again) => {
            let reason = again.reason.to_string_lossy();
            say("screens.openedAgain", &[("reason", &reason)])
        }
        Notice::NotStored(lost) => {
            let (label, text) = (lost.label.to_string_lossy(), lost.text.to_string_lossy());
            let values = [("label", &*label), ("text", &*text)];
            let key = if label.is_empty() {
                "screens.notStored"
            } else {
                "screens.notStoredIn"
            };
            let said = say(key, &values);
            match &lost.problem {
                Some(problem) => format!("{said} {}", problem_text(problem, say)),
                None => said,
            }
        }
    }
}
