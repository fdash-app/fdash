//! The bytes of a text file on their way to plugin code, decoded: UTF-8 whatever the file is in.

use bytes::Bytes;
use fdash_application::ports::{ByteReader, ByteSource};
use fdash_contracts::plugin_runtime as runtime;
use fdash_domain::{DomainError, TextDecoder, TextEncoding};
use futures_util::{StreamExt as _, stream};

/// Bytes read at a time.
const CHUNK: usize = 64 * 1024;

pub fn to_runtime_encoding(encoding: TextEncoding) -> runtime::TextEncoding {
    match encoding {
        TextEncoding::Utf8 => runtime::TextEncoding::Utf8,
        TextEncoding::Windows1252 => runtime::TextEncoding::Windows1252,
        TextEncoding::Utf16le => runtime::TextEncoding::Utf16le,
        TextEncoding::Utf16be => runtime::TextEncoding::Utf16be,
    }
}

/// The text of a file that a thread of a job reads.
#[derive(Debug)]
pub struct DecodedReader<R> {
    data: R,
    decoder: TextDecoder,
    /// What is decoded and not read yet.
    text: Bytes,
    is_ended: bool,
}

impl<R: ByteReader> DecodedReader<R> {
    /// Reads what tells the encoding: at most a little over 2 MiB.
    pub fn open(data: R) -> Result<(TextEncoding, Self), DomainError> {
        let mut reader = Self {
            data,
            decoder: TextDecoder::new(),
            text: Bytes::new(),
            is_ended: false,
        };
        loop {
            if let Some(encoding) = reader.decoder.encoding() {
                return Ok((encoding, reader));
            }
            reader.fill()?;
        }
    }

    /// Decodes the next bytes. Called only when `text` is empty: nothing is decoded before the encoding is known.
    fn fill(&mut self) -> Result<(), DomainError> {
        let mut buffer = vec![0; CHUNK];
        let length = self.data.read(&mut buffer)?;
        self.is_ended = length == 0;
        let text = match buffer.get(..length) {
            Some(bytes) if length > 0 => self.decoder.push(bytes),
            _ => self.decoder.finish(),
        };
        self.text = text.into();
        Ok(())
    }
}

impl<R: ByteReader> ByteReader for DecodedReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize, DomainError> {
        while self.text.is_empty() {
            if self.is_ended {
                return Ok(0);
            }
            self.fill()?;
        }
        let length = buffer.len().min(self.text.len());
        let (target, _) = buffer.split_at_mut(length);
        target.copy_from_slice(&self.text.split_to(length));
        Ok(length)
    }
}

/// The text of a file that the server reads.
pub(super) async fn decoded(
    mut source: ByteSource,
) -> Result<(TextEncoding, ByteSource), DomainError> {
    let mut decoder = TextDecoder::new();
    let mut is_ended = false;
    let (encoding, first) = loop {
        let text = if let Some(bytes) = source.next().await {
            decoder.push(&bytes?)
        } else {
            is_ended = true;
            decoder.finish()
        };
        if let Some(encoding) = decoder.encoding() {
            break (encoding, text);
        }
    };
    let rest = (!is_ended).then_some((source, decoder));
    let rest = stream::unfold(rest, |rest| async move {
        let (mut source, mut decoder) = rest?;
        Some(match source.next().await {
            Some(Ok(bytes)) => (Ok(decoder.push(&bytes).into()), Some((source, decoder))),
            Some(Err(error)) => (Err(error), None),
            None => (Ok(decoder.finish().into()), None),
        })
    });
    let first = stream::iter([Ok(first.into())]);
    let filled = |piece: &Result<Bytes, DomainError>| !piece.as_ref().is_ok_and(Bytes::is_empty);
    let text = first
        .chain(rest)
        .filter(move |piece| std::future::ready(filled(piece)));
    Ok((encoding, text.boxed()))
}

#[cfg(test)]
mod tests {
    use fdash_application::ports::BytesReader;
    use fdash_application::testing::run;
    use fdash_domain::DomainErrorCode;

    use super::*;

    /// What a thread of a job reads, and what the server does, of a file that comes in pieces.
    fn read_both(pieces: &[&[u8]]) -> [(TextEncoding, Vec<u8>); 2] {
        let whole = pieces.concat();
        let (encoding, mut reader) = DecodedReader::open(BytesReader::new(whole)).unwrap();
        let (mut text, mut buffer) = (Vec::new(), [0; 3]);
        loop {
            match reader.read(&mut buffer).unwrap() {
                0 => break,
                length => text.extend_from_slice(&buffer[..length]),
            }
        }
        let pieces: Vec<_> = pieces
            .iter()
            .map(|it| Ok(Bytes::copy_from_slice(it)))
            .collect();
        let decoded = run(async {
            let (encoding, source) = decoded(stream::iter(pieces).boxed()).await.unwrap();
            let pieces: Vec<Bytes> = source.map(Result::unwrap).collect().await;
            assert!(pieces.iter().all(|piece| !piece.is_empty()));
            (encoding, pieces.concat())
        });
        [(encoding, text), decoded]
    }

    #[test]
    fn a_text_arrives_as_utf8() {
        let large = "plain text\n".repeat(200_000);
        let cases: [(&[&[u8]], TextEncoding, String); 4] = [
            (&[], TextEncoding::Utf8, String::new()),
            (&[b"caf", b"\xe9"], TextEncoding::Windows1252, "café".into()),
            (
                &[b"\xff", b"\xfe\xe1", b"\0"],
                TextEncoding::Utf16le,
                "á".into(),
            ),
            (
                &[large.as_bytes(), b"\xc3", b"\xa1"],
                TextEncoding::Utf8,
                format!("{large}á"),
            ),
        ];
        for (pieces, encoding, text) in cases {
            let expected = (encoding, text.into_bytes());
            assert_eq!(read_both(pieces), [expected.clone(), expected]);
        }
    }

    #[test]
    fn a_file_that_fails_later_fails_its_text() {
        let gone = DomainError::new(DomainErrorCode::IoError, "gone");
        let begins = Ok(Bytes::from_static(b"\xef\xbb\xbfa"));
        run(async {
            let source = stream::iter([begins, Err(gone.clone())]).boxed();
            let (_, text) = decoded(source).await.unwrap();
            let pieces: Vec<_> = text.collect().await;
            assert_eq!(pieces, [Ok("a".into()), Err(gone.clone())]);
            let source = stream::iter([Err(gone.clone())]).boxed();
            assert_eq!(decoded(source).await.err(), Some(gone));
        });
    }
}
