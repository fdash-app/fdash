//! What a file says as text: this model and the core, which decodes it for plugins, agree.

mod support;

use fdash_encodings::{TextDecoder, TextEncoding as Encoding, encoding_of};
use fdash_text_model::{Charset, mark_of, steps};
use support::encodings::charset_of;

/// The text as the viewer shows it.
fn shown(bytes: &[u8]) -> String {
    let marked = mark_of(bytes).and_then(|(named, mark)| Some((Charset::of(named)?, mark)));
    let (charset, mark) =
        marked.unwrap_or_else(|| (charset_of(encoding_of(bytes, bytes.len() as u64)), 0));
    let steps = steps(bytes.get(mark..).unwrap_or_default(), &charset);
    steps
        .map(|(_, step)| step.character.unwrap_or('\u{fffd}'))
        .collect()
}

fn decoded(bytes: &[u8], piece: usize) -> (String, Option<Encoding>) {
    let mut decoder = TextDecoder::new(None);
    let mut text = String::new();
    for piece in bytes.chunks(piece) {
        text.push_str(&decoder.push(piece));
    }
    text.push_str(&decoder.finish());
    (text, decoder.encoding())
}

/// Random bytes of those that matter: ASCII, the parts of longer characters, halves of pairs and marks.
fn samples() -> impl Iterator<Item = Vec<u8>> {
    const BYTES: [u8; 20] = [
        b'a', b'\n', 0, 0x80, 0x81, 0xa1, 0xbf, 0xc3, 0xc0, 0xd8, 0xdc, 0xe2, 0x82, 0xac, 0xed,
        0xf0, 0x9f, 0xf4, 0xfe, 0xff,
    ];
    const MARKS: [&[u8]; 4] = [b"", b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff"];
    let mut state = 7_u64;
    let mut next = move |below: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 40).unwrap_or_default() % below
    };
    (0..20_000).map(move |index| {
        let length = next(12);
        let mut bytes = MARKS
            .iter()
            .cycle()
            .nth(index % 4)
            .map_or_else(Vec::new, |mark| mark.to_vec());
        bytes
            .extend((0..length).map(|_| BYTES.get(next(BYTES.len())).copied().unwrap_or_default()));
        bytes
    })
}

#[test]
fn the_core_reads_a_file_as_the_viewer_shows_it() {
    let every_byte: Vec<u8> = (0..=255).collect();
    let texts = ["á€😀\r\n".as_bytes().to_vec(), every_byte];
    for bytes in samples().chain(texts) {
        for piece in [1, 2, 3, 5, 1_000] {
            assert_eq!(
                decoded(&bytes, piece).0,
                shown(&bytes),
                "{bytes:x?} by {piece}"
            );
        }
    }
}

#[test]
fn a_large_file_is_told_by_its_first_letters_beyond_ascii() {
    let ascii = "plain text\n".repeat(200_000);
    let cases: [(&[u8], &str, Encoding); 3] = [
        (b"caf\xe9 and more", "café and more", Encoding::Windows1252),
        (
            "žluť \u{1f600}".as_bytes(),
            "žluť \u{1f600}",
            Encoding::Utf8,
        ),
        // Cut off: nothing tells that it is another encoding.
        (b"a\xe2\x82", "a\u{fffd}", Encoding::Utf8),
    ];
    for (end, text, encoding) in cases {
        let bytes = [ascii.as_bytes(), end].concat();
        for piece in [997, 65_536, bytes.len()] {
            let (decoded, told) = decoded(&bytes, piece);
            assert_eq!(decoded.strip_prefix(&ascii), Some(text));
            assert_eq!(told, Some(encoding));
        }
    }
}
