//! Several views of one text: none of them disturbs another.

mod support;

use fdash_text_model::{Query, TextEncoding, TextView};
use support::desk::Desk;
use support::{TestFile, lines};

/// Where the letters are that only Windows-1252 has as they are here.
const ACCENTS: u64 = 1_500_000;

/// A large text of ASCII with some accents in its middle.
fn with_accents() -> TestFile {
    let mut bytes = lines(150_000).into_bytes();
    let at = usize::try_from(ACCENTS).unwrap_or_default();
    bytes.splice(at..at + 4, *b"\xe1\xe9 x");
    TestFile::of(bytes)
}

/// The line with a byte.
fn line_at(view: &TextView, byte: u64) -> String {
    let there = view.spot_of(byte);
    let text = there.and_then(|(block, _)| view.lines_of(block));
    let line = there.map_or(0, |(_, spot)| spot.line);
    let text = text.unwrap_or_default();
    text.split('\n').nth(line).unwrap_or_default().to_owned()
}

#[test]
fn a_view_that_opens_leaves_the_others_as_they_are_decoded() {
    let mut desk = Desk::of(with_accents(), &[ACCENTS]);
    desk.settle();
    let drawn: Vec<_> = desk.views[0].blocks().map(|each| each.id).collect();
    desk.views.push(TextView::new(0, 0));
    desk.settle();
    assert_eq!(desk.reader.encoding(), TextEncoding::Windows1252);
    assert_eq!(desk.views[1].encoding(), TextEncoding::Windows1252);
    // Its blocks are not drawn anew.
    let is_drawn = |id: &u64| desk.views[0].lines_of(*id).is_some();
    assert!(drawn.iter().all(is_drawn));

    desk.held = Some(Vec::new());
    let query = Query {
        text: "é".to_owned(),
        match_case: true,
    };
    desk.views[0].look_for(query, &mut desk.reader);
    desk.find(false);
    let asked = desk.held.as_ref().map(|held| held[0].1.encoding);
    assert_eq!(asked, Some(TextEncoding::Windows1252));

    // More of the file, which tells nothing of its encoding.
    desk.views[0].see(ACCENTS + 40_000, ACCENTS + 40_400);
    desk.settle();
    assert!(line_at(&desk.views[0], ACCENTS).contains("áé x"));
}

#[test]
fn views_that_open_at_once_agree() {
    let mut desk = Desk::of(with_accents(), &[0, ACCENTS]);
    desk.settle();
    let encodings = desk.views.iter().map(TextView::encoding);
    assert_eq!(
        encodings.collect::<Vec<_>>(),
        [TextEncoding::Windows1252; 2]
    );
    assert!(line_at(&desk.views[1], ACCENTS).contains("áé x"));
}
