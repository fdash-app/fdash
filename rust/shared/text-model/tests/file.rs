//! The lines of a file, whichever place of it they are read from, and how it is decoded.

#![expect(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test may fail loudly"
)]

mod support;

use fdash_encodings::TextEncoding as Encoding;
use fdash_text_model::{
    Block, Edge, Missing, News, TextEncoding, TextFile, is_part_utf8, lines_of,
};
use support::encodings::charset_of;
use support::{Content, LINE_BYTES, TestFile, numbered};

/// A file that is read as it is asked for.
struct Opened {
    text: TextFile,
    file: TestFile,
}

impl Opened {
    fn of(content: impl Into<Vec<u8>>) -> Self {
        Self::at(TestFile::of(content), 0)
    }

    fn at(file: TestFile, place: u64) -> Self {
        let text = TextFile::default();
        let mut opened = Self { text, file };
        opened.read(|text| text.open(place));
        opened
    }

    fn read<T>(&mut self, mut ask: impl FnMut(&mut TextFile) -> Result<T, Missing>) -> T {
        loop {
            if let Ok(found) = ask(&mut self.text) {
                return found;
            }
            for asked in self.text.bytes.asks() {
                let answer = self.file.read(asked.from, asked.to);
                assert_eq!(self.text.take(asked.id, answer), News::Nothing);
            }
            if let Some(asked) = self.text.asks_encoding() {
                let charset = self.file.told(asked);
                assert!(self.text.told_encoding(asked.id, Some(charset)));
            }
        }
    }

    fn after(&mut self, edge: Edge) -> Option<Block> {
        self.read(|text| text.block_after(edge))
    }

    fn first(&mut self) -> String {
        let block = self.after(Edge {
            at: self.text.start,
            starts_line: true,
        });
        self.lines(&block.unwrap())
    }

    /// All blocks, read from a place on and then those before it.
    fn all_from(&mut self, at: u64) -> Vec<Block> {
        let mut edge = self.read(|text| text.edge_at(at));
        let mut before = edge.at;
        let mut blocks = Vec::new();
        while let Some(block) = self.after(edge) {
            edge = block.behind(&self.text.charset);
            blocks.push(block);
        }
        while let Some(block) = self.read(|text| text.block_before(before)) {
            before = block.from;
            blocks.insert(0, block);
        }
        blocks
    }

    /// The text without the marks of lines.
    fn lines(&self, block: &Block) -> String {
        lines_of(block, &self.text.charset).replace(['\u{2}', '\u{3}'], "")
    }

    fn all(&mut self, at: u64) -> String {
        let blocks = self.all_from(at);
        blocks.iter().map(|block| self.lines(block)).collect()
    }
}

/// The order of the two bytes of a unit.
type BytesOf = fn(u16) -> [u8; 2];

fn utf16(text: &str, bytes_of: BytesOf) -> Vec<u8> {
    let marked = format!("\u{feff}{text}");
    marked.encode_utf16().flat_map(bytes_of).collect()
}

#[test]
fn the_whole_text_is_given_from_any_place() {
    let long = format!(
        "first\n\nčeština, 日本語 😀\n{}\n\nlast",
        "x".repeat(200_000)
    );
    for content in [
        long.clone(),
        long + "\n",
        String::new(),
        "\n".to_owned(),
        "\n\n\n".to_owned(),
    ] {
        let mut text = Opened::of(content.clone());
        let size = content.len() as u64;
        for at in (0..40).chain((40..size).step_by(9973)).chain([size]) {
            let at = at.min(size);
            let blocks = text.all_from(at);
            let ends = blocks.iter().map(|block| block.to);
            let starts: Vec<_> = blocks.iter().map(|block| block.from).collect();
            let expected: Vec<_> = [0].into_iter().chain(ends).take(starts.len()).collect();
            assert_eq!(starts, expected);
            let shown: String = blocks.iter().map(|block| text.lines(block)).collect();
            assert!(shown == content, "from {at}");
        }
    }
}

#[test]
fn it_is_known_which_pieces_begin_a_line() {
    let content = format!("one\n{}\nthree\nfour", "y".repeat(100_000));
    let mut text = Opened::of(content.clone());
    for at in (0..content.len() as u64).step_by(4999) {
        let blocks = text.all_from(at);
        let lines = blocks.iter().flat_map(|block| &block.lines);
        let starts: Vec<_> = lines
            .filter(|line| line.starts_line)
            .map(|line| line.from)
            .collect();
        assert_eq!(starts, [0, 4, 100_005, 100_011]);
    }
}

#[test]
fn utf_16_is_read_by_its_mark_from_any_place() {
    // Characters with a line feed as one of their bytes are no line breaks.
    let content = format!(
        "jedna\r\ndvě 😀\n{}\n\u{a0a}\u{a00}\nkonec",
        "😀".repeat(2000)
    );
    let orders: [(BytesOf, _); 2] = [
        (u16::to_le_bytes, TextEncoding::Utf16le),
        (u16::to_be_bytes, TextEncoding::Utf16be),
    ];
    for (bytes_of, encoding) in orders {
        let bytes = utf16(&content, bytes_of);
        let size = bytes.len() as u64;
        let mut text = Opened::of(bytes);
        assert_eq!(
            (text.text.charset.encoding(), text.text.is_binary),
            (encoding, false)
        );
        for at in (0..60).chain((60..size).step_by(97)).chain([size]) {
            assert!(text.all(at) == content.replace("\r\n", "\n"), "from {at}");
        }
    }
}

#[test]
fn a_mark_and_carriage_returns_are_left_out_and_other_controls_are_shown() {
    let mut text = Opened::of("\u{feff}one\r\ntwo\rtwo\u{7}\r\n");
    assert_eq!(text.all(0), "one\ntwo␍two␇\n");
    assert_eq!(text.text.start, 3);
}

#[test]
fn a_very_long_line_is_cut_between_characters() {
    let content = format!("a{}", "é".repeat(2500));
    let mut text = Opened::of(content.clone());
    let blocks = text.all_from(0);
    let lines = blocks.iter().flat_map(|block| &block.lines);
    let pieces: Vec<_> = lines.map(|line| (line.from, line.starts_line)).collect();
    assert_eq!(pieces, [(0, true), (2047, false), (4095, false)]);
    assert_eq!(text.all(0), content);
}

#[test]
fn a_part_tells_its_encoding_also_when_it_cuts_characters() {
    assert_eq!(is_part_utf8(&"日本語日本語".as_bytes()[1..17]), Some(true));
    let windows = [0x63, 0x61, 0x66, 0xe9, 0x20, 0x80];
    assert_eq!(is_part_utf8(&windows), Some(false));
    assert_eq!(
        is_part_utf8(&[b"\xc4\x9b\xc5\xa1\xc4\x8d\xc5\x99", &[0xff][..]].concat()),
        Some(true)
    );
    assert_eq!(is_part_utf8(b"only ASCII"), None);
}

#[test]
fn a_small_file_is_decoded_by_all_of_it() {
    let broken = ["čeština".repeat(100).as_bytes(), &[0xff]].concat();
    assert_eq!(
        Opened::of(broken).text.charset.encoding(),
        TextEncoding::Windows1252
    );
    assert_eq!(
        Opened::of("čeština").text.charset.encoding(),
        TextEncoding::Utf8
    );
    let mut binary = Opened::of(*b"\x7fELF\0\x01\x02\xff");
    assert!(binary.text.is_binary);
    assert_eq!(binary.all(0), "␡ELF␀␁␂ÿ");
}

#[test]
fn a_large_file_is_decoded_by_the_first_part_that_tells_it() {
    let late = 3 * 1024 * 1024;
    let mut bytes = "a".repeat(49).into_bytes();
    bytes.push(b'\n');
    let mut bytes = bytes.repeat(4 * 1024 * 1024 / 50);
    bytes[late] = 0xe9;
    let mut text = Opened::of(bytes);
    assert_eq!(text.text.charset.encoding(), TextEncoding::Utf8);
    let edge = text.read(|text| text.edge_at(late as u64));
    let block = text.after(edge).unwrap();
    assert_eq!(text.text.charset.encoding(), TextEncoding::Windows1252);
    assert!(text.lines(&block).contains('é'));
}

#[test]
fn what_is_known_of_a_file_holds_until_it_is_another_one() {
    let mut text = Opened::of("one\n".repeat(600_000));
    text.text.charset = charset_of(Encoding::Windows1252);
    let asked = text.file.asked.len();
    text.read(|text| text.open(1_000_000));
    assert_eq!(text.text.charset.encoding(), TextEncoding::Windows1252);
    assert_eq!(text.file.asked.len(), asked);

    text.file.write(Content::Bytes("\u{feff}čeština".into()));
    text.text.bytes.refresh();
    // The answer, and the look whether it is about another file.
    let news = [(); 2].map(|()| {
        let ask = text.text.bytes.asks()[0];
        let answer = text.file.read(ask.from, ask.to);
        text.text.take(ask.id, answer)
    });
    assert_eq!(news, [News::Nothing, News::Replaced]);
    text.read(|text| text.open(0));
    assert_eq!(
        (text.text.charset.encoding(), text.text.start),
        (TextEncoding::Utf8, 3)
    );
}

#[test]
fn one_control_character_in_a_hundred_bytes_makes_no_binary_file() {
    let with = |controls: usize| {
        let mut bytes = vec![b'a'; 1000];
        bytes[..controls].fill(1);
        Opened::of(bytes).text.is_binary
    };
    assert_eq!([with(10), with(11)], [false, true]);
    // A single one is in any text, those of terminals and breaks do not count, DEL does.
    for (bytes, is_binary) in [
        (&b"\x01"[..], false),
        (b"\x01\x01", true),
        (b"\t\n\x0b\x0c\r\x1b\x1b", false),
        (b"\x7f\x7f", true),
        (b"a long text with a NUL in it\0", true),
    ] {
        assert_eq!(Opened::of(bytes).text.is_binary, is_binary, "{bytes:?}");
    }
}

#[test]
fn a_binary_file_keeps_the_encoding_its_bytes_tell() {
    // As a manual page prints a bold letter: twice, with a backspace between.
    let line = "N\u{8}Název příkazu s popisem, který je na jednom řádku\n";
    for lines in [10, 200_000] {
        let mut text = Opened::of(line.repeat(lines));
        assert_eq!(
            (text.text.is_binary, text.text.charset.encoding()),
            (true, TextEncoding::Utf8)
        );
        let first = text.first();
        let expected = "N␈Název příkazu s popisem, který je na jednom řádku";
        assert_eq!(first.lines().next(), Some(expected));
    }
    let bytes: Vec<_> = (0..4 * 1024 * 1024_u64)
        .map(|at| (at * 37 % 256) as u8)
        .collect();
    let text = Opened::of(bytes).text;
    assert_eq!(
        (text.is_binary, text.charset.encoding()),
        (true, TextEncoding::Windows1252)
    );
}

#[test]
fn a_file_of_5_gib_is_opened_anywhere_without_what_lies_before() {
    let line = 200_000_000;
    let at = line * LINE_BYTES;
    let mut text = Opened::at(TestFile::numbered(256_000_000), at + 5);
    assert!(!text.text.is_small());
    let edge = text.read(|text| text.edge_at(at + 5));
    assert_eq!((edge.at, edge.starts_line), (at, true));
    let after = text.after(edge).unwrap();
    assert!(text.lines(&after).starts_with(&numbered(line + 1)));
    assert_eq!(after.lines.len(), 1000);
    let before = text.read(|text| text.block_before(at)).unwrap();
    assert!(text.lines(&before).ends_with(&numbered(line)));
    assert!(text.file.asked_bytes() <= 1024 * 1024);
}

#[test]
fn a_file_is_small_up_to_2_mib_and_20_000_lines() {
    let is_small = |content: String| Opened::of(content).text.is_small();
    assert!(is_small("a\n".repeat(20_000)));
    assert!(!is_small("a\n".repeat(20_001)));
    assert!(is_small("a".repeat(2 * 1024 * 1024)));
    assert!(!is_small("a".repeat(2 * 1024 * 1024 + 1)));
}
