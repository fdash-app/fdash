//! Keys, sizes, counts and dates, against what web-core answers.

mod support;

use fdash_app_model::{
    DateStyle, Formats, KeyAction, KeyFocus, KeyPress, Keymap, canonical_chord, count,
};
use jiff::tz::TimeZone;
use support::{Vector, shared, vectors};

fn keymap() -> Keymap {
    let commands = shared(include_str!("../../../shared/commands.json"));
    let bindings = commands.get("keymap").entries();
    Keymap::new(bindings.into_iter().map(|(command, chords)| {
        let chords = chords.items().iter().filter_map(Vector::text).collect();
        (command, chords)
    }))
}

#[test]
fn a_key_does_the_same_as_in_the_web_app() {
    let keymap = keymap();
    let cases = vectors().get("keys").items();
    assert!(cases.len() > 300);
    for case in cases {
        let text = |name: &str| case.get(name).text().unwrap();
        let held = text("held");
        let press = KeyPress {
            code: text("code"),
            key: text("key"),
            ctrl: held.contains("Ctrl"),
            alt: held.contains("Alt"),
            shift: held.contains("Shift"),
            meta: held.contains("Meta"),
        };
        let focus = match text("focus").as_str() {
            "list" => KeyFocus::List,
            "text" => KeyFocus::Text,
            "control" => KeyFocus::Control,
            "dialog" => KeyFocus::Dialog,
            "panel" => KeyFocus::Jobs,
            other => panic!("unknown focus {other}"),
        };
        let action = case.get("action");
        let expected = match action.get("kind").text().unwrap().as_str() {
            "ignore" => KeyAction::Ignore,
            "block" => KeyAction::Block,
            "command" => KeyAction::Command(action.get("commandId").text().unwrap()),
            _ => KeyAction::Type(action.get("text").text().unwrap()),
        };
        let enabled = case.get("enabled").is_true();
        assert_eq!(
            keymap.action(&press, focus, |_| enabled),
            expected,
            "{case:?}"
        );
    }
}

#[test]
fn chords_have_one_spelling() {
    for pair in vectors().get("chords").items() {
        let pair = pair.items();
        assert_eq!(
            canonical_chord(&pair[0].text().unwrap()),
            pair[1].text(),
            "{pair:?}"
        );
    }
}

#[test]
fn binding_a_chord_takes_it_from_the_command_that_had_it() {
    let mut keymap = keymap();
    assert_eq!(keymap.hint("entry.copy"), Some("F5"));
    keymap.bind("entry.move".to_owned(), &["F5".to_owned()]);
    assert_eq!(keymap.command("F5"), Some("entry.move"));
    assert_eq!(keymap.command("F6"), None);
    assert_eq!(keymap.hint("entry.copy"), None);
}

#[test]
fn numbers_and_dates_read_as_in_the_web_app() {
    let formats = |dates| Formats {
        is_binary: true,
        dates,
        zone: TimeZone::UTC,
    };
    let pairs = |key: &str| {
        vectors()
            .get(key)
            .items()
            .into_iter()
            .map(|pair| pair.items())
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "whole numbers"
    )]
    let whole = |value: &Vector| value.number().unwrap() as u64;
    for pair in pairs("sizes") {
        assert_eq!(
            Some(formats(DateStyle::Iso).size(whole(&pair[0]))),
            pair[1].text()
        );
    }
    for pair in pairs("counts") {
        assert_eq!(Some(count(whole(&pair[0]))), pair[1].text());
    }
    for pair in pairs("dates") {
        #[expect(clippy::cast_possible_truncation, reason = "whole numbers")]
        let ms = pair[0].number().unwrap() as i64;
        assert_eq!(Some(formats(DateStyle::Iso).date(ms)), pair[1].text());
        assert_eq!(Some(formats(DateStyle::DayFirst).date(ms)), pair[2].text());
    }
}
