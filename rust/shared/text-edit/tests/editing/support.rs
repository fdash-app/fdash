//! What the tests of the editable text share.

use fdash_encodings::TextEncoding as Known;
use fdash_text_edit::{EditStep, EditedText, Typed};
use fdash_text_model::{Charset, TextEncoding};

pub(crate) const ENCODINGS: [(&str, Known, TextEncoding); 6] = [
    ("utf-8", Known::Utf8, TextEncoding::Utf8),
    (
        "windows-1250",
        Known::Windows1250,
        TextEncoding::Windows1250,
    ),
    ("iso-8859-2", Known::Iso88592, TextEncoding::Iso88592),
    (
        "windows-1252",
        Known::Windows1252,
        TextEncoding::Windows1252,
    ),
    ("utf-16le", Known::Utf16Le, TextEncoding::Utf16le),
    ("utf-16be", Known::Utf16Be, TextEncoding::Utf16be),
];

/// As the core tells it.
pub(crate) fn charset(name: &str) -> Charset {
    let (_, known, encoding) = ENCODINGS
        .into_iter()
        .find(|(own, ..)| *own == name)
        .unwrap();
    known.upper().map(String::from_iter).map_or_else(
        || Charset::of(encoding).unwrap(),
        |upper| Charset::one_byte(encoding, &upper).unwrap(),
    )
}

pub(crate) fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn open(encoding: &str, file: &[u8]) -> EditedText {
    EditedText::open(file.to_vec(), &charset(encoding), 0, Vec::new()).unwrap()
}

/// What a text area would show of the file.
pub(crate) fn read(encoding: &str, file: &[u8]) -> Vec<u16> {
    open(encoding, file).units().to_vec()
}

pub(crate) fn text(edited: &EditedText) -> String {
    String::from_utf16_lossy(edited.units())
}

/// Makes the text `after`, with the cursor behind its first `caret` units.
pub(crate) fn input(edited: &mut EditedText, after: &str, caret: usize) -> Option<EditStep> {
    let how = Typed {
        caret,
        composition: None,
    };
    let step = edited.typed(&units(after), how);
    assert_eq!(text(edited), after);
    step
}

/// Types letters one by one at the end.
pub(crate) fn type_in(edited: &mut EditedText, letters: &str) {
    for letter in letters.chars() {
        let mut after = text(edited);
        after.push(letter);
        input(edited, &after, units(&after).len());
    }
}
