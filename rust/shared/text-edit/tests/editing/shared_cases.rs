//! The cases that the WebAssembly module of the web app answers in the same way (`rust/vectors/text-edit.json`).

use fdash_file_changes::StepKind;
use fdash_json::{Json, to_integer};
use fdash_text_edit::{EditStep, Typed};

use super::support::{open, text, units};

fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<_> = hex.chars().map(|digit| digit.to_digit(16)).collect();
    let (pairs, _) = digits.as_chunks::<2>();
    let byte = |[high, low]: &[Option<u32>; 2]| u8::try_from(high.unwrap() * 16 + low.unwrap());
    pairs.iter().map(|pair| byte(pair).unwrap()).collect()
}

fn hex(bytes: &[u8]) -> String {
    let digit = |four: u8| char::from_digit(u32::from(four), 16).unwrap();
    let digits = bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    digits.map(digit).collect()
}

fn told(steps: &[EditStep]) -> String {
    let told = steps.iter().map(|EditStep { step, .. }| {
        let kind = match step.kind {
            StepKind::Typed => "typed",
            StepKind::Undo => "undo",
            StepKind::Redo => "redo",
        };
        let (number, at, went, group) = (step.number, step.at, step.went, step.group);
        format!(
            r#"[{number},{at},{went},"{}","{kind}",{group}]"#,
            hex(&step.came)
        )
    });
    format!("[{}]", told.collect::<Vec<_>>().join(","))
}

fn list(json: &Json) -> &[Json] {
    let Json::List(items) = json else {
        return &[];
    };
    items
}

fn string(json: &Json) -> Option<String> {
    Some(json.as_text()?.to_string_lossy().into_owned())
}

#[test]
fn answers_the_shared_cases() {
    let cases = Json::parse(include_str!("../../../../vectors/text-edit.json")).unwrap();
    let cases = list(&cases);
    assert!(cases.len() > 10);
    for case in cases {
        let case = case.as_object().unwrap();
        let said = |name: &str| string(case.get(name).unwrap()).unwrap();
        let name = said("name");
        let mut edited = open(&said("encoding"), &bytes(&said("original")));
        let mut steps = Vec::new();
        for input in list(case.get("inputs").unwrap()) {
            match string(input).as_deref() {
                Some("undo") => steps.extend(edited.undo().unwrap().steps),
                Some("redo") => steps.extend(edited.redo().unwrap().steps),
                Some("toUtf8") => steps.extend(edited.change_to_utf8()),
                _ if input.as_object().unwrap().get("places").is_some() => {
                    let input = input.as_object().unwrap();
                    let unit = |unit: &Json| {
                        to_integer(unit.as_number()?).and_then(|unit| usize::try_from(unit).ok())
                    };
                    let places: Vec<_> = list(input.get("places").unwrap())
                        .chunks(2)
                        .map(|pair| unit(&pair[0]).unwrap()..unit(&pair[1]).unwrap())
                        .collect();
                    let with = string(input.get("with").unwrap()).unwrap();
                    steps.extend(edited.replace(&places, &units(&with)));
                }
                _ => {
                    let input = input.as_object().unwrap();
                    let after = string(input.get("after").unwrap()).unwrap();
                    let number = |name: &str| {
                        let number = input.get(name)?.as_number()?;
                        u64::try_from(to_integer(number)?).ok()
                    };
                    let how = Typed {
                        caret: usize::try_from(number("caret").unwrap()).unwrap(),
                        composition: number("composition"),
                    };
                    steps.extend(edited.typed(&units(&after), how));
                    assert_eq!(text(&edited), after, "{name}");
                }
            }
        }
        assert_eq!(hex(edited.bytes()), said("bytes"), "{name}");
        assert_eq!(told(&steps), case.get("steps").unwrap().to_text(), "{name}");
    }
}
