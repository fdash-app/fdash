//! Where the lines of a file begin and how it is decoded, as the web app's text viewer answered (`shared/vectors.json`).

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "tests end where their own setup is wrong; the numbers of the vectors are whole ones"
)]

mod support;

use fdash_app_model::text::{
    Block, Edge, Missing, Piece, RangeAnswer, TextFile, position_of, target_of, text_of, typed_line,
};
use support::{Vector, vectors};

fn whole(value: &Vector) -> u64 {
    value.number().unwrap() as u64
}

fn bytes_of(value: &Vector) -> Vec<u8> {
    value.items().iter().map(|byte| whole(byte) as u8).collect()
}

/// Asks again after the bytes that were missing are there.
fn read<T>(
    file: &mut TextFile,
    content: &[u8],
    mut ask: impl FnMut(&mut TextFile) -> Result<T, Missing>,
) -> T {
    for _ in 0..100 {
        if let Ok(found) = ask(file) {
            return found;
        }
        for asked in file.bytes.asks() {
            let end = content.len().min(asked.to as usize);
            let part = content.get(asked.from as usize..end);
            let answer = RangeAnswer {
                bytes: part.unwrap_or_default().to_vec(),
                size: content.len() as u64,
                version: Some("1".to_owned()),
            };
            file.bytes.take(asked.id, answer);
        }
    }
    panic!("it asks for ever")
}

fn check_line(file: &TextFile, block: &Block, line: &Piece, expected: &Vector, what: &str) {
    assert_eq!(line.from, whole(&expected.get("from")), "{what}");
    assert_eq!(line.to, whole(&expected.get("to")), "{what}");
    assert_eq!(
        line.starts_line,
        expected.get("startsLine").is_true(),
        "{what}"
    );
    let text = text_of(block.slice(line.from, line.to), file.encoding);
    let expected = expected.get("text").text().unwrap();
    // Cut after 60 units of UTF-16, where half a character may be left.
    let expected = expected.trim_end_matches(char::REPLACEMENT_CHARACTER);
    let shown: String = text.chars().take(expected.chars().count()).collect();
    assert_eq!(shown, expected, "{what}");
}

fn check_block(file: &TextFile, block: Option<Block>, expected: &Vector, what: &str) {
    let Some(block) = block else {
        assert!(expected.is_null(), "{what}");
        return;
    };
    assert_eq!(block.from, whole(&expected.get("from")), "{what}");
    assert_eq!(block.to, whole(&expected.get("to")), "{what}");
    assert_eq!(block.is_open, expected.get("isOpen").is_true(), "{what}");
    assert_eq!(
        block.lines.len() as u64,
        whole(&expected.get("count")),
        "{what}"
    );
    let (first, last) = (block.lines.first().unwrap(), block.lines.last().unwrap());
    check_line(file, &block, first, &expected.get("first"), what);
    check_line(file, &block, last, &expected.get("last"), what);
}

#[test]
fn a_file_is_cut_into_the_lines_of_the_web_app() {
    let files = vectors().get("texts").get("files").items();
    assert!(files.len() > 10);
    for spec in files {
        let mut content = bytes_of(&spec.get("start"));
        let unit = bytes_of(&spec.get("unit"));
        content.extend(unit.repeat(whole(&spec.get("times")) as usize));
        for place in spec.get("places").items() {
            let at = whole(&place.get("at"));
            let what = format!("{} at {at}", spec.get("name").text().unwrap());
            let mut file = TextFile::default();
            read(&mut file, &content, |file| file.open(at));
            let opened = place.get("opened");
            let encoding = opened.get("encoding").text().unwrap();
            assert_eq!(file.encoding.dto().as_str(), encoding, "{what}");
            assert_eq!(file.is_binary, opened.get("isBinary").is_true(), "{what}");
            assert_eq!(file.is_small(), opened.get("isSmall").is_true(), "{what}");
            assert_eq!(file.start, whole(&opened.get("start")), "{what}");

            let edge = read(&mut file, &content, |file| file.edge_at(at));
            let expected = Edge {
                at: whole(&place.get("edge").get("at")),
                starts_line: place.get("edge").get("startsLine").is_true(),
            };
            assert_eq!(edge, expected, "{what}");
            let after = read(&mut file, &content, |file| file.block_after(edge));
            check_block(&file, after, &place.get("after"), &format!("after {what}"));
            let before = read(&mut file, &content, |file| file.block_before(edge.at));
            check_block(
                &file,
                before,
                &place.get("before"),
                &format!("before {what}"),
            );
        }
    }
}

#[test]
fn a_place_on_the_bar_is_the_one_of_the_web_app() {
    for seen in vectors().get("texts").get("positions").items() {
        let byte = |name: &str| whole(&seen.get(name));
        let (start, end) = (byte("start"), byte("end"));
        let position = position_of(byte("top"), byte("bottom"), start, end);
        assert_eq!(Some(position), seen.get("position").number());
        let target = seen.get("target");
        let expected = (whole(&target.get("byte")), position);
        assert_eq!(target_of(position, start, end), expected);
    }
}

#[test]
fn a_typed_number_of_a_line_is_read_as_in_the_web_app() {
    for case in vectors().get("texts").get("typed").items() {
        let [typed, line] = <[Vector; 2]>::try_from(case.items()).unwrap();
        let typed = typed.text().unwrap();
        assert_eq!(
            typed_line(&typed),
            line.number().map(|line| line as u64),
            "{typed:?}"
        );
    }
}
