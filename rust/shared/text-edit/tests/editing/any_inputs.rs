//! Any file in any encoding with any inputs: the bytes read as what was typed, and the steps alone give the same bytes.

use fdash_file_changes::Changes;
use fdash_text_edit::{EditStep, EditedText, Typed};
use proptest::prelude::*;

use super::support::{ENCODINGS, charset, open, read};

/// Letters that all encodings here have, some that only some have, and line ends.
const LETTERS: [char; 10] = ['a', 'a', ' ', '\n', '\n', 'š', 'é', '→', '😀', '\u{0}'];

#[derive(Debug, Clone)]
enum Act {
    /// Puts letters in the place of others, all counted from 0 to 255 along the text.
    Replace(u8, u8, Vec<usize>, Option<u64>),
    Undo,
    Redo,
    Utf8,
    Save,
}

fn act() -> impl Strategy<Value = Act> {
    let letters = prop::collection::vec(0..LETTERS.len(), 0..4);
    let composition = prop::option::weighted(0.2, 0..2_u64);
    prop_oneof![
        12 => (any::<u8>(), 0..3_u8, letters, composition)
            .prop_map(|(at, went, came, composition)| Act::Replace(at, went, came, composition)),
        3 => Just(Act::Undo),
        2 => Just(Act::Redo),
        1 => Just(Act::Utf8),
        1 => Just(Act::Save),
    ]
}

/// A text as a person at a text area changes it: letters of two units stay whole.
fn replaced(edited: &EditedText, act: (u8, u8, &[usize])) -> (Vec<u16>, usize) {
    let (at, went, came) = act;
    let letters: Vec<_> = char::decode_utf16(edited.units().iter().copied()).collect();
    let start = usize::from(at) * (letters.len() + 1) / 256;
    let end = (start + usize::from(went)).min(letters.len());
    let mut after = Vec::new();
    let mut caret = 0;
    let own = |after: &mut Vec<u16>, range: std::ops::Range<usize>| {
        for letter in &letters[range] {
            match letter {
                Ok(letter) => after.extend(letter.encode_utf16(&mut [0; 2]).iter()),
                Err(half) => after.push(half.unpaired_surrogate()),
            }
        }
    };
    own(&mut after, 0..start);
    for letter in came {
        after.extend(LETTERS[*letter].encode_utf16(&mut [0; 2]).iter());
    }
    caret += after.len();
    own(&mut after, end..letters.len());
    (after, caret)
}

fn run(encoding: &str, file: &[u8], acts: &[Act], is_text: bool) -> Result<(), TestCaseError> {
    let mut edited = open(encoding, file);
    let mut core = Changes::new(file.to_vec(), 0);
    let mut kept: Vec<EditStep> = Vec::new();
    for act in acts {
        let steps = match act {
            Act::Replace(at, went, came, composition) => {
                let (after, caret) = replaced(&edited, (*at, *went, came));
                let how = Typed {
                    caret,
                    composition: *composition,
                };
                let step = edited.typed(&after, how);
                prop_assert_eq!(edited.units(), &after);
                step.into_iter().collect()
            }
            Act::Undo => edited.undo().map_or_else(Vec::new, |turned| turned.steps),
            Act::Redo => edited.redo().map_or_else(Vec::new, |turned| turned.steps),
            Act::Utf8 => edited.change_to_utf8().into_iter().collect(),
            Act::Save => {
                edited.saved(edited.last_number()).unwrap();
                Vec::new()
            }
        };
        for step in &steps {
            core.apply(step.step.clone()).unwrap();
        }
        kept.extend(steps);
        prop_assert_eq!(core.bytes(), edited.bytes());
        if is_text && edited.lacking().is_empty() {
            let name = ENCODINGS.iter().find(|(.., own)| *own == edited.encoding());
            prop_assert_eq!(read(name.unwrap().0, edited.bytes()), edited.units());
        }
    }
    let restored = EditedText::open(file.to_vec(), &charset(encoding), 0, kept).unwrap();
    prop_assert_eq!(restored.bytes(), edited.bytes());
    prop_assert_eq!(restored.encoding(), edited.encoding());
    while edited.undo().is_some() {}
    prop_assert_eq!(edited.bytes(), file);
    prop_assert_eq!(edited.units(), read(encoding, file));
    Ok(())
}

fn encoded(encoding: &str, pieces: &[&str]) -> Vec<u8> {
    let text = pieces.concat();
    match encoding {
        "utf-16le" => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        "utf-16be" => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        "utf-8" => text.into_bytes(),
        _ => text
            .chars()
            .map(|letter| u8::try_from(letter).unwrap())
            .collect(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_500))]

    #[test]
    fn a_text_in_any_encoding(
        encoding in 0..ENCODINGS.len(),
        pieces in prop::collection::vec(prop::sample::select(vec!["a", "\u{e9}", " ", "\r\n", "\n", "\r"]), 0..12),
        acts in prop::collection::vec(act(), 0..25),
    ) {
        let (encoding, ..) = ENCODINGS[encoding];
        run(encoding, &encoded(encoding, &pieces), &acts, true)?;
    }

    #[test]
    fn bytes_that_are_no_text(
        encoding in 0..ENCODINGS.len(),
        file in prop::collection::vec(prop::sample::select(vec![0x61, 0x0a, 0x0d, 0, 0xe2, 0x82, 0xff, 0xfe, 0xd8, 0xdc]), 0..16),
        acts in prop::collection::vec(act(), 0..25),
    ) {
        run(ENCODINGS[encoding].0, &file, &acts, false)?;
    }
}
