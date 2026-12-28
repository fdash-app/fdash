//! A file that is not UTF-8: how the core reads it, and how the user has it read.

mod support;

use fdash_contracts::TextEncodingViewDto;
use fdash_encodings::{TextDecoder, TextEncoding as Known};
use fdash_text_model::{TextEncoding, TextOptions, TextViewer};
use support::{Reader, TestFile, lines};

const CZECH: &str = "Příliš žluťoučký kůň úpěl ďábelské ódy\n";
/// The same in Windows-1250.
const CZECH_1250: &[u8] =
    b"P\xf8\xedli\x9a \x9elu\x9dou\xe8k\xfd k\xf9\xf2 \xfap\xecl \xef\xe1belsk\xe9 \xf3dy\n";

fn czech() -> TestFile {
    TestFile::of(CZECH_1250.repeat(20))
}

fn choice(reader: &Reader) -> Option<(TextEncoding, Option<TextEncoding>)> {
    let view = reader.text.frame().encoding;
    view.map(
        |TextEncodingViewDto {
             encoding, chosen, ..
         }| (encoding, chosen),
    )
}

fn choose(reader: &mut Reader, encoding: Option<TextEncoding>) {
    reader.text.choose_encoding(encoding);
    reader.settle();
}

#[test]
fn a_czech_file_is_read_as_what_it_is() {
    let mut decoder = TextDecoder::new(Some(Known::Windows1250));
    let core = [decoder.push(CZECH_1250), decoder.finish()].concat();
    assert_eq!(core, CZECH);
    let reader = Reader::of(czech());
    assert_eq!(reader.seen()[0], CZECH.trim_end());
    assert_eq!(reader.note(), "notUtf8 Windows-1250");
    assert_eq!(choice(&reader), Some((TextEncoding::Windows1250, None)));
}

#[test]
fn a_short_note_with_few_accents_is_guessed_and_can_be_chosen() {
    let note = b"Porada je ve st\xf8edu v 9:00, p\xf8ij\xef pros\xedm v\xe8as.\n";
    let text = "Porada je ve středu v 9:00, přijď prosím včas.";
    let mut reader = Reader::of(TestFile::of(*note));
    assert_eq!(
        (reader.seen(), choice(&reader)),
        (
            vec![text.to_owned()],
            Some((TextEncoding::Windows1250, None))
        )
    );
    assert!(reader.text.news().unwrap().has_guessed_encoding);
    // As if the guess had been wrong.
    choose(&mut reader, Some(TextEncoding::Windows1252));
    assert!(!reader.text.news().unwrap().has_guessed_encoding);
    assert_ne!(reader.seen(), [text]);
    choose(&mut reader, Some(TextEncoding::Windows1250));
    assert_eq!(reader.seen(), [text]);
}

#[test]
fn a_large_file_is_read_as_the_part_with_its_first_letters_tells() {
    let text = [lines(150_000).as_bytes(), &CZECH_1250.repeat(20)].concat();
    let end = text.len() as u64;
    let reader = Reader::at(TestFile::of(text), end - 100, 10);
    assert_eq!(reader.seen().last().unwrap(), CZECH.trim_end());
    assert_eq!(reader.file.encodings.len(), 1);
}

#[test]
fn there_is_no_choice_for_a_file_without_doubt() {
    for text in [CZECH.as_bytes(), b"\xff\xfea\0\n\0", b"plain\n"] {
        let reader = Reader::of(TestFile::of(text));
        assert!(!reader.text.news().unwrap().has_guessed_encoding);
        assert_eq!((choice(&reader), reader.note().as_str()), (None, ""));
    }
    let binary = Reader::of(TestFile::of(*b"\x7fELF\0\x01\x02"));
    assert_eq!(choice(&binary), Some((TextEncoding::Utf8, None)));
}

#[test]
fn the_text_is_read_in_the_encoding_that_the_user_chose() {
    let mut reader = Reader::of(czech());
    choose(&mut reader, Some(TextEncoding::Windows1252));
    assert!(reader.seen()[0].starts_with("Pøíli\u{161} \u{17e}lu\u{9d}ou\u{e8}ký"));
    let chosen = (TextEncoding::Windows1252, Some(TextEncoding::Windows1252));
    assert_eq!(
        (choice(&reader), reader.note().as_str()),
        (Some(chosen), "")
    );
    assert!(reader.text.news().unwrap().has_chosen_encoding);

    choose(&mut reader, Some(TextEncoding::Utf8));
    assert_eq!(reader.note(), "broken");
    let asked = reader.file.encodings.len();
    choose(&mut reader, None);
    assert_eq!(reader.seen()[0], CZECH.trim_end());
    assert!(!reader.text.news().unwrap().has_chosen_encoding);
    // What its bytes tell is known already.
    assert_eq!(reader.file.encodings.len(), asked);
}

#[test]
fn the_plugin_hears_the_chosen_encoding_before_the_core_answers() {
    let mut reader = Reader::of(czech());
    let told = |reader: &Reader| {
        let news = reader.text.news().unwrap();
        (news.encoding, news.has_chosen_encoding)
    };
    assert_eq!(told(&reader), (TextEncoding::Windows1250, false));
    reader.text.choose_encoding(Some(TextEncoding::Windows1252));
    assert_eq!(told(&reader), (TextEncoding::Windows1252, true));
    reader.settle();
    assert_eq!(told(&reader), (TextEncoding::Windows1252, true));
}

#[test]
fn a_text_from_memory_has_no_encoding_to_choose() {
    let options = TextOptions {
        word_wrap: false,
        line_numbers: false,
        break_lines_after: None,
    };
    let mut reader = Reader::of(TestFile::of(""));
    reader.file = TestFile::of(CZECH);
    reader.text = TextViewer::own(0, options, 0);
    reader.text.read_as(Some(TextEncoding::Iso88592));
    reader.settle();
    reader.text.read_as(Some(TextEncoding::Windows1250));
    reader.settle();
    assert_eq!(reader.seen()[0], CZECH.trim_end());
    let news = reader.text.news().unwrap();
    assert_eq!(
        (news.encoding, news.has_chosen_encoding, choice(&reader)),
        (TextEncoding::Utf8, false, None)
    );
    assert_eq!(reader.file.encodings.len(), 0);
}

/// Else the control would vanish under the user's hand.
#[test]
fn the_choice_stays_once_the_user_took_it() {
    let mut reader = Reader::of(TestFile::of(*b"plain\n"));
    assert_eq!(choice(&reader), None);
    choose(&mut reader, Some(TextEncoding::Iso88592));
    choose(&mut reader, None);
    assert_eq!(reader.seen(), ["plain"]);
    assert_eq!(choice(&reader), Some((TextEncoding::Utf8, None)));
}

#[test]
fn a_text_opens_in_the_encoding_that_was_chosen_before() {
    let mut reader = Reader::of(TestFile::of(""));
    let options = TextOptions {
        word_wrap: false,
        line_numbers: false,
        break_lines_after: None,
    };
    reader.file = czech();
    reader.text = TextViewer::new(0, options, 0);
    reader.text.read_as(Some(TextEncoding::Iso88592));
    reader.settle();
    assert_eq!(reader.text.encoding(), TextEncoding::Iso88592);
    assert_eq!(reader.file.encodings.len(), 1);
}

#[test]
fn a_search_asks_in_the_chosen_encoding_and_is_made_again() {
    let mut reader = Reader::of(TestFile::of(b"caf\xe9 one\none\n".repeat(5)));
    reader.text.search_for(Some("one"), false);
    reader.wait(1000);
    let scans = reader.scans.len();
    reader.holds_scans = true;
    choose(&mut reader, Some(TextEncoding::Windows1250));
    reader.wait(1000);
    assert!(reader.scans.len() > scans);
    let (_, ask) = &reader.held[0];
    assert_eq!(ask.encoding, TextEncoding::Windows1250);
}

#[test]
fn who_follows_the_file_sees_its_end_in_the_chosen_encoding() {
    let mut reader = Reader::at(TestFile::of(CZECH_1250.repeat(300)), 0, 10);
    reader.text.set_follow(true);
    reader.settle();
    choose(&mut reader, Some(TextEncoding::Iso88592));
    assert_eq!(reader.loaded().1, reader.file.size());
    assert_eq!(reader.rows().last().unwrap().to, reader.file.size());
    assert!(reader.top > 0);
}

#[test]
fn a_choice_that_the_core_does_not_answer_can_be_tried_again() {
    let mut reader = Reader::of(czech());
    reader.broken = Some("no answer".to_owned());
    choose(&mut reader, Some(TextEncoding::Iso88592));
    assert_eq!(reader.note(), "readFailed no answer");
    assert!(reader.is_failed() && choice(&reader).is_some());
    reader.broken = None;
    reader.retry();
    assert_eq!(reader.text.encoding(), TextEncoding::Iso88592);
    assert_eq!(reader.note(), "");
}
