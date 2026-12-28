//! Finds the end of a body in chunks (RFC 9112, 7.1) without keeping any of it.

/// Where in such a body the next byte stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// The first digit of a chunk's size.
    #[default]
    Size,
    Digits,
    /// Spaces after the size.
    Spaces,
    Extension,
    SizeFeed,
    Data,
    DataReturn,
    DataFeed,
    /// The start of a line after the last chunk: a trailer or the empty line that ends the body.
    Line,
    Trailer,
    TrailerFeed,
    EndFeed,
}

#[derive(Debug, Default)]
pub(super) struct ChunkedBody {
    place: Place,
    /// The bytes of the current chunk that are still to come.
    left: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Chunks {
    /// All bytes belong to the body, and more of it follows.
    Open,
    /// The body ended after so many of the bytes.
    Ended(usize),
    /// This is no such body.
    Broken,
}

impl ChunkedBody {
    pub(super) fn pass(&mut self, bytes: &[u8]) -> Chunks {
        let mut rest = bytes;
        while let Some((byte, after)) = rest.split_first() {
            if self.place == Place::Data {
                let count =
                    usize::try_from(self.left).map_or(rest.len(), |left| left.min(rest.len()));
                self.left -= count as u64;
                if self.left == 0 {
                    self.place = Place::DataReturn;
                }
                rest = rest.split_at(count).1;
                continue;
            }
            rest = after;
            if self.place == Place::EndFeed && *byte == b'\n' {
                return Chunks::Ended(bytes.len() - rest.len());
            }
            let Some(place) = self.after(*byte) else {
                return Chunks::Broken;
            };
            self.place = place;
        }
        Chunks::Open
    }

    /// Where the byte after `byte` stands. As strict as `hyper`: whatever is not clear is no body.
    fn after(&mut self, byte: u8) -> Option<Place> {
        Some(match (self.place, byte) {
            (Place::Size | Place::Digits, b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F') => {
                let digit = char::from(byte).to_digit(16)?;
                self.left = self.left.checked_mul(16)?.checked_add(digit.into())?;
                Place::Digits
            }
            (Place::Digits | Place::Spaces, b' ' | b'\t') => Place::Spaces,
            (Place::Digits | Place::Spaces, b';') => Place::Extension,
            (Place::Digits | Place::Spaces | Place::Extension, b'\r') => Place::SizeFeed,
            (Place::SizeFeed, b'\n') if self.left == 0 => Place::Line,
            (Place::SizeFeed, b'\n') => Place::Data,
            (Place::DataReturn, b'\r') => Place::DataFeed,
            (Place::DataFeed, b'\n') => Place::Size,
            (Place::Line, b'\r') => Place::EndFeed,
            (Place::Trailer, b'\r') => Place::TrailerFeed,
            (Place::TrailerFeed, b'\n') => Place::Line,
            (Place::Extension, byte) if byte != b'\n' => Place::Extension,
            (Place::Line | Place::Trailer, byte) if byte != b'\n' => Place::Trailer,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ChunkedBody, Chunks};

    /// Gives `bytes` in pieces of `size` and answers how it ended and after how many bytes.
    fn end(bytes: &[u8], size: usize) -> Chunks {
        let mut body = ChunkedBody::default();
        for (index, piece) in bytes.chunks(size).enumerate() {
            match body.pass(piece) {
                Chunks::Open => {}
                Chunks::Ended(count) => return Chunks::Ended(index * size + count),
                Chunks::Broken => return Chunks::Broken,
            }
        }
        Chunks::Open
    }

    #[test]
    fn ends_where_the_body_ends_however_it_arrives() {
        for body in [
            "0\r\n\r\n",
            "000 ;a=\"b\"\r\nx: y\r\nz: 0\r\n\r\n",
            "5\r\n0\r\n\r\n\r\nA;x\r\n\r\n\r\n0\r\n\r\n#\r\n0\r\n\r\n",
        ] {
            let all = format!("{body}GET / HTTP/1.1\r\n\r\n");
            for size in 1..=all.len() {
                assert_eq!(
                    end(all.as_bytes(), size),
                    Chunks::Ended(body.len()),
                    "{body:?} {size}"
                );
            }
            assert_eq!(end(&body.as_bytes()[..body.len() - 1], 3), Chunks::Open);
        }
    }

    #[test]
    fn what_is_not_clear_is_no_body() {
        for body in [
            "\r\n",
            "x\r\n",
            "-1\r\n",
            "1 1\r\n",
            "1\n",
            "1;a\n",
            "1\r\nab",
            "1\r\na\n",
            "0\n",
            "0\r\n\n",
            "0\r\nx: y\n",
            "0\r\nx\ry",
            "0\r\n\rx",
            "10000000000000000\r\n",
        ] {
            for size in 1..=body.len() {
                assert_eq!(
                    end(body.as_bytes(), size),
                    Chunks::Broken,
                    "{body:?} {size}"
                );
            }
        }
    }
}
