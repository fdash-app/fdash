//! How the core answers what a text asks of its encoding.

use fdash_encodings::{TextEncoding as Known, encoding_of, telling_part};
use fdash_text_model::{Charset, EncodingAsk, EncodingQuestion, TextEncoding};

use super::TestFile;

const NAMES: [(Known, TextEncoding); 6] = [
    (Known::Utf8, TextEncoding::Utf8),
    (Known::Windows1250, TextEncoding::Windows1250),
    (Known::Iso88592, TextEncoding::Iso88592),
    (Known::Windows1252, TextEncoding::Windows1252),
    (Known::Utf16Le, TextEncoding::Utf16le),
    (Known::Utf16Be, TextEncoding::Utf16be),
];

pub(crate) fn charset_of(encoding: Known) -> Charset {
    let (_, name) = NAMES
        .into_iter()
        .find(|(known, _)| *known == encoding)
        .unwrap();
    let upper = encoding.upper().map(String::from_iter);
    upper
        .map_or_else(
            || Charset::of(name),
            |upper| Charset::one_byte(name, &upper),
        )
        .unwrap()
}

impl TestFile {
    pub(crate) fn told(&mut self, ask: EncodingAsk) -> Charset {
        self.encodings.push(ask.question);
        charset_of(match ask.question {
            EncodingQuestion::Letters(wanted) => {
                let (known, _) = NAMES.into_iter().find(|(_, name)| *name == wanted).unwrap();
                known
            }
            EncodingQuestion::Found(byte) => {
                let part = telling_part(self.size(), byte);
                encoding_of(&self.part(part.start, part.end), self.size())
            }
        })
    }
}
