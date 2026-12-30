//! The text of a file: fdash finds out its encoding, unless one is chosen, and decodes it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::OpenFile;
use crate::bindings::host::fdash::plugin::files::TextEncoding;
use crate::edits::FileReader;
use crate::screen::Choice;
use crate::types::PluginError;

/// A line of a text, without its line break (`\n` or `\r\n`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberedLine {
    /// The first line is 1, as in the text viewer.
    pub number: u64,
    pub text: String,
}

/// A file whose text fdash can decode: [`OpenFile`], and [`OpenScreenFile`](crate::screen::OpenScreenFile) in a screen.
pub trait TextSource: FileReader + Clone {
    /// The text as UTF-8, piece by piece.
    type Pieces;
    /// `chosen`: the encoding it is read in; else fdash finds it out.
    #[doc(hidden)]
    fn text(
        &self,
        chosen: Option<TextEncoding>,
    ) -> impl Future<Output = Result<(TextEncoding, Self::Pieces), PluginError>>;
    #[doc(hidden)]
    fn next(
        pieces: &mut Self::Pieces,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, PluginError>>;
    /// `told`: the size that a view of the text told last.
    #[doc(hidden)]
    fn size_now(&self, told: Option<u64>) -> Option<u64> {
        told.or_else(|| self.size())
    }
}

/// What has a text: a file that fdash opened, and a text of the plugin's own.
pub trait OpensText {
    type File: TextSource;
    #[doc(hidden)]
    fn file(&self) -> Self::File;
}

impl<File: TextSource> OpensText for File {
    type File = Self;

    fn file(&self) -> Self {
        self.clone()
    }
}

impl OpensText for str {
    type File = OwnText;

    fn file(&self) -> OwnText {
        OwnText(Rc::new(RefCell::new(self.into())))
    }
}

impl OpensText for String {
    type File = OwnText;

    fn file(&self) -> OwnText {
        self.as_str().file()
    }
}

/// The text of a file that fdash opened, in a task, an operation, an archive, a rendition or an open screen. It asks fdash nothing yet.
/// Or a text of the plugin's own for a [view](crate::screen::text_view), at most 256 KiB: `open_text("...")`.
pub fn open_text<From: OpensText + ?Sized>(from: &From) -> Text<From::File> {
    Text {
        file: from.file(),
        read_as: None,
        found: Rc::default(),
    }
}

/// What a [`Text`] of the plugin's own is of.
#[derive(Debug, Clone)]
pub struct OwnText(Rc<RefCell<Rc<str>>>);

impl OwnText {
    pub(crate) fn get(&self) -> Rc<str> {
        Rc::clone(&self.0.borrow())
    }
}

impl FileReader for OwnText {
    fn size(&self) -> Option<u64> {
        u64::try_from(self.get().len()).ok()
    }

    async fn read(&self, offset: u64, length: u64) -> Result<Vec<u8>, PluginError> {
        let place = |byte| usize::try_from(byte).unwrap_or(usize::MAX);
        let text = self.get();
        let bytes = text.bytes().skip(place(offset)).take(place(length));
        Ok(bytes.collect())
    }
}

impl TextSource for OwnText {
    type Pieces = Option<Vec<u8>>;

    async fn text(
        &self,
        _chosen: Option<TextEncoding>,
    ) -> Result<(TextEncoding, Self::Pieces), PluginError> {
        Ok((TextEncoding::Utf8, Some(self.get().as_bytes().to_vec())))
    }

    async fn next(pieces: &mut Self::Pieces) -> Result<Option<Vec<u8>>, PluginError> {
        Ok(pieces.take())
    }

    fn size_now(&self, _told: Option<u64>) -> Option<u64> {
        self.size()
    }
}

/// What reading and the views found out about a text.
#[derive(Debug, Clone, Copy, Default)]
struct Found {
    encoding: Option<TextEncoding>,
    /// The encoding that is chosen, which may be none; `None` while no view told of it.
    chosen: Option<Option<TextEncoding>>,
    size: Option<u64>,
    is_encoding_guessed: bool,
    is_binary: bool,
    has_broken: bool,
    is_small: bool,
}

/// The text of a file. A clone is the same text.
#[derive(Debug, Clone)]
pub struct Text<File = OpenFile> {
    file: File,
    read_as: Option<TextEncoding>,
    found: Rc<Cell<Found>>,
}

impl Text<OwnText> {
    pub(crate) fn replace(&self, text: Rc<str>) {
        self.file.0.replace(text);
        // What a view told holds no more.
        self.found.set(Found {
            encoding: self.found.get().encoding,
            ..Found::default()
        });
    }
}

impl<File: TextSource> Text<File> {
    /// Reads the file in this encoding, whatever its bytes say: `open_text(&file).read_as(TextEncoding::Windows1250)`. In a view the user may still
    /// choose another one.
    #[must_use]
    pub fn read_as(self, encoding: TextEncoding) -> Self {
        Self {
            read_as: Some(encoding),
            ..self
        }
    }

    pub(crate) fn chosen(&self) -> Option<TextEncoding> {
        self.read_as
    }

    /// How the bytes of the file are read; `None` until the first line was asked for, or a view shows the text. A file over 2 MiB that has only ASCII
    /// up to there is UTF-8, also when letters of another encoding come later. They are read right. Once the user chose another one in a view, it is
    /// that one, and [`lines`](Self::lines) reads in it.
    pub fn encoding(&self) -> Option<TextEncoding> {
        self.found.get().encoding
    }

    /// The size of the file in bytes, when it is known.
    pub fn size(&self) -> Option<u64> {
        self.file.size_now(self.found.get().size)
    }

    /// fdash guessed the encoding from the letters, and nobody chose it: it may be wrong. Only a [view](crate::screen::text_view) finds it
    /// out, as the three below.
    pub fn is_encoding_guessed(&self) -> bool {
        self.found.get().is_encoding_guessed
    }

    /// It looks like no text at all.
    pub fn is_binary(&self) -> bool {
        self.found.get().is_binary
    }

    /// Some of the bytes near what the view shows are no text in this encoding.
    pub fn has_broken(&self) -> bool {
        self.found.get().has_broken
    }

    /// The view has loaded all of it, so what is typed is searched by itself.
    pub fn is_small(&self) -> bool {
        self.found.get().is_small
    }

    pub(crate) fn file(&self) -> &File {
        &self.file
    }

    /// `news`: `ScreenTextNews` of the contracts.
    pub(crate) fn hear(&self, news: &Value) {
        let is = |name: &str| news.get(name) == Some(&Value::Bool(true));
        let encoding = news.get("encoding").and_then(Value::as_str).and_then(named);
        self.found.set(Found {
            encoding,
            chosen: Some(encoding.filter(|_| is("hasChosenEncoding"))),
            size: news.get("size").and_then(Value::as_u64),
            is_encoding_guessed: is("hasGuessedEncoding"),
            is_binary: is("isBinary"),
            has_broken: is("hasBroken"),
            is_small: is("isSmall"),
        });
    }

    /// The lines one after another, for a file however large; one line has to fit into memory. Bytes that are no text are
    /// U+FFFD. A line break at the end of the file begins no further line. Each call reads the file anew.
    pub fn lines(&self) -> Lines<File> {
        Lines {
            text: self.clone(),
            read: None,
            cut: LineCutter::default(),
        }
    }
}

/// What the user chose to read a file in, for a `select` of [`encodings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReadAs {
    /// fdash finds it out.
    #[default]
    Automatic,
    In(TextEncoding),
}

impl ReadAs {
    /// As it stands in the contracts.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::In(encoding) => name_of(encoding).unwrap_or("automatic"),
        }
    }
}

impl Serialize for ReadAs {
    fn serialize<S: Serializer>(&self, to: S) -> std::result::Result<S::Ok, S::Error> {
        to.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for ReadAs {
    fn deserialize<D: Deserializer<'de>>(from: D) -> std::result::Result<Self, D::Error> {
        // One that this SDK does not know must not lose what else was kept.
        let name = String::deserialize(from)?;
        Ok(named(&name).map_or(Self::Automatic, Self::In))
    }
}

/// What a text can be read in, for a `select`: `menu.select("Encoding", encodings()).bind(&self.saved.encoding)`, where that is a
/// `State<ReadAs>`. What is chosen goes to [`encoding`](crate::screen::ShownView::encoding) of the text view.
pub fn encodings() -> Vec<Choice<ReadAs>> {
    let all = NAMES.iter();
    let all = all.map(|(encoding, _)| Choice::new(ReadAs::In(*encoding), encoding_name(*encoding)));
    let automatic = Choice::new(ReadAs::Automatic, "Automatic");
    std::iter::once(automatic).chain(all).collect()
}

/// What an encoding is called: "UTF-8".
pub const fn encoding_name(encoding: TextEncoding) -> &'static str {
    match encoding {
        TextEncoding::Utf8 => "UTF-8",
        TextEncoding::Windows1250 => "Windows-1250",
        TextEncoding::Iso88592 => "ISO-8859-2",
        TextEncoding::Windows1252 => "Windows-1252",
        TextEncoding::Utf16le => "UTF-16 LE",
        TextEncoding::Utf16be => "UTF-16 BE",
    }
}

/// The names of the contracts.
const NAMES: [(TextEncoding, &str); 6] = [
    (TextEncoding::Utf8, "utf-8"),
    (TextEncoding::Windows1250, "windows-1250"),
    (TextEncoding::Iso88592, "iso-8859-2"),
    (TextEncoding::Windows1252, "windows-1252"),
    (TextEncoding::Utf16le, "utf-16le"),
    (TextEncoding::Utf16be, "utf-16be"),
];

pub(crate) fn named(encoding: &str) -> Option<TextEncoding> {
    let mut names = NAMES.iter();
    let found = names.find(|(_, name)| *name == encoding);
    found.map(|(encoding, _)| *encoding)
}

pub(crate) fn name_of(encoding: TextEncoding) -> Option<&'static str> {
    let mut names = NAMES.iter();
    let found = names.find(|(known, _)| *known == encoding);
    found.map(|(_, name)| *name)
}

/// The lines of a [`Text`]. Dropped before the end, it reads no more.
pub struct Lines<File: TextSource = OpenFile> {
    text: Text<File>,
    /// `None` until the first line is asked for.
    read: Option<File::Pieces>,
    cut: LineCutter,
}

impl<File: TextSource> Lines<File> {
    pub async fn next(&mut self) -> Result<Option<NumberedLine>, PluginError> {
        loop {
            if let Some(line) = self.cut.next() {
                return Ok(Some(line));
            }
            let read = match &mut self.read {
                Some(read) => read,
                none => {
                    let chosen = self.text.found.get().chosen.unwrap_or(self.text.read_as);
                    let (encoding, read) = self.text.file.text(chosen).await?;
                    let encoding = Some(encoding);
                    // A view may have told more meanwhile.
                    let found = self.text.found.get();
                    self.text.found.set(Found { encoding, ..found });
                    none.insert(read)
                }
            };
            match File::next(read).await? {
                Some(piece) => self.cut.push(&piece),
                None => return Ok(self.cut.last()),
            }
        }
    }
}

/// Cuts UTF-8 that comes in pieces into lines.
#[derive(Debug, Default)]
struct LineCutter {
    held: Vec<u8>,
    /// Where the next line begins in `held`.
    start: usize,
    /// How far it was looked through.
    seen: usize,
    number: u64,
}

impl LineCutter {
    fn push(&mut self, piece: &[u8]) {
        self.held.drain(..self.start);
        self.seen -= self.start;
        self.start = 0;
        self.held.extend_from_slice(piece);
    }

    fn next(&mut self) -> Option<NumberedLine> {
        let mut rest = self.held.iter().skip(self.seen);
        let Some(found) = rest.position(|byte| *byte == b'\n') else {
            self.seen = self.held.len();
            return None;
        };
        let end = self.seen + found;
        let line = self.held.get(self.start..end).unwrap_or_default();
        let line = numbered(&mut self.number, line.strip_suffix(b"\r").unwrap_or(line));
        self.start = end + 1;
        self.seen = self.start;
        Some(line)
    }

    /// What no line break follows, once.
    fn last(&mut self) -> Option<NumberedLine> {
        let rest = std::mem::take(&mut self.held);
        let rest = rest.get(std::mem::take(&mut self.start)..);
        let rest = rest.unwrap_or_default();
        self.seen = 0;
        (!rest.is_empty()).then(|| numbered(&mut self.number, rest))
    }
}

fn numbered(number: &mut u64, line: &[u8]) -> NumberedLine {
    *number += 1;
    NumberedLine {
        number: *number,
        text: String::from_utf8_lossy(line).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines_of(text: &str, piece: usize) -> Vec<(u64, String)> {
        let mut cut = LineCutter::default();
        let mut lines = Vec::new();
        for piece in text.as_bytes().chunks(piece) {
            cut.push(piece);
            lines.extend(std::iter::from_fn(|| cut.next()));
        }
        lines.extend(cut.last());
        assert_eq!(cut.last(), None);
        let lines = lines.into_iter();
        lines.map(|line| (line.number, line.text)).collect()
    }

    #[test]
    fn lines_are_cut_wherever_the_pieces_end() {
        let line = |number: u64, text: &str| (number, text.to_owned());
        for piece in 1..12 {
            assert_eq!(
                lines_of("á\r\n\nb\rc\n", piece),
                [line(1, "á"), line(2, ""), line(3, "b\rc")]
            );
            assert_eq!(lines_of("a\n€\r", piece), [line(1, "a"), line(2, "€\r")]);
            assert_eq!(lines_of("", piece), []);
        }
    }
}
