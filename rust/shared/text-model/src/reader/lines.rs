//! Cuts the bytes of a file into the lines that are shown.

use super::encoding::{TextEncoding, character_start, line_feed, steps};

/// The most bytes of a line shown as one; a longer one is cut into pieces.
pub(crate) const PIECE_BYTES: usize = 2 * 1024;

/// A line of the file, or a piece of a very long one, with its line break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub from: u64,
    pub to: u64,
    /// Whether it begins a line of the file; a further piece of a long line does not.
    pub starts_line: bool,
}

/// A place where a line of the file begins or, inside of a long one, a piece of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub at: u64,
    pub starts_line: bool,
}

/// Where the first line break at or behind `start` ends.
pub(crate) fn break_after(bytes: &[u8], start: usize, encoding: TextEncoding) -> Option<usize> {
    let feed = line_feed(encoding);
    let rest = bytes.get(start..)?;
    if let [feed] = feed {
        return Some(start + rest.iter().position(|byte| byte == feed)? + 1);
    }
    let first = start + start % 2;
    let (pairs, _) = bytes.get(first..)?.as_chunks::<2>();
    let found = pairs.iter().position(|pair| pair == feed)?;
    Some(first + 2 * found + 2)
}

/// Where the last line break that ends at or before `end` ends.
pub(crate) fn break_before(bytes: &[u8], end: usize, encoding: TextEncoding) -> Option<usize> {
    let feed = line_feed(encoding);
    let part = bytes.get(..end.min(bytes.len()))?;
    if let [feed] = feed {
        return Some(part.iter().rposition(|byte| byte == feed)? + 1);
    }
    let (pairs, _) = part.as_chunks::<2>();
    let last = pairs.iter().rposition(|pair| pair == feed)?;
    Some(2 * last + 2)
}

#[expect(
    clippy::naive_bytecount,
    reason = "at most 2 MiB, once; a crate for it would go to every browser"
)]
pub(crate) fn count_breaks(bytes: &[u8], encoding: TextEncoding) -> usize {
    match line_feed(encoding) {
        [feed] => bytes.iter().filter(|byte| *byte == feed).count(),
        feed => {
            let (pairs, _) = bytes.as_chunks::<2>();
            pairs.iter().filter(|pair| *pair == feed).count()
        }
    }
}

/// The lines from `edge` on, at most `most` of them, to the end of `bytes`, which begin at `from` in the file. The last
/// one may be cut off there: it has no line break then.
pub(crate) fn lines_from(
    from: u64,
    bytes: &[u8],
    edge: Edge,
    encoding: TextEncoding,
    most: usize,
) -> Vec<Piece> {
    let mut lines = Vec::new();
    let mut at = usize::try_from(edge.at.saturating_sub(from)).unwrap_or(usize::MAX);
    let mut starts_line = edge.starts_line;
    while at < bytes.len() && lines.len() < most {
        let found = break_after(bytes, at, encoding);
        let line_end = found.unwrap_or(bytes.len());
        // Counted from the start of the line or of what is known of it, so a jump into it cuts it in the same places.
        let start = at;
        let mut piece = 1;
        while at < line_end && lines.len() < most {
            let nominal = start + piece * PIECE_BYTES;
            let cut = if nominal >= line_end {
                line_end
            } else {
                character_start(bytes, nominal, encoding)
            };
            let end = if cut > at { cut } else { line_end };
            lines.push(Piece {
                from: from + at as u64,
                to: from + end as u64,
                starts_line,
            });
            starts_line = false;
            at = end;
            piece += 1;
        }
        starts_line = found.is_some();
    }
    lines
}

/// How many bytes at the end of a line are its break, a carriage return included.
pub fn break_length(line: &[u8], encoding: TextEncoding) -> usize {
    let unit = line_feed(encoding).len();
    let ends_with = |end: usize, character: u8| {
        let part = end.checked_sub(unit).and_then(|start| line.get(start..end));
        part.is_some_and(|part| match encoding {
            TextEncoding::Utf16Be => *part == [0, character],
            TextEncoding::Utf16Le => *part == [character, 0],
            _ => *part == [character],
        })
    };
    let is_even = line.len().is_multiple_of(unit);
    if !is_even || !ends_with(line.len(), b'\n') {
        0
    } else if ends_with(line.len() - unit, b'\r') {
        2 * unit
    } else {
        unit
    }
}

/// A character as it is shown: a control as its picture, so a binary file is harmless text.
pub fn shown(character: Option<char>) -> char {
    match character {
        None => char::REPLACEMENT_CHARACTER,
        Some('\u{7f}') => '\u{2421}',
        Some(control @ '\0'..='\u{1f}') if !matches!(control, '\t' | '\n') => {
            char::from_u32(0x2400 + u32::from(control)).unwrap_or(control)
        }
        Some(other) => other,
    }
}

/// The text of a line without its break, tabs as they are.
pub fn text_of(line: &[u8], encoding: TextEncoding) -> String {
    let end = line.len() - break_length(line, encoding);
    let content = line.get(..end).unwrap_or_default();
    steps(content, encoding)
        .map(|(_, step)| shown(step.character))
        .collect()
}

/// The bytes among which one control character is allowed; a single one is in any text.
const PER_CONTROL: usize = 100;

/// Whether the start of a file is binary: a NUL byte or more than a few controls. It is the text test of the core
/// (`looks_like_text` in `content_probe.rs`).
pub(crate) fn looks_binary(start: &[u8]) -> bool {
    let is_control = |byte: &&u8| matches!(**byte, ..0x09 | 0x0e..=0x1a | 0x1c..0x20 | 0x7f);
    let controls = start.iter().filter(is_control).count();
    start.contains(&0) || (controls > 1 && controls * PER_CONTROL > start.len())
}

#[cfg(test)]
mod tests {
    use fdash_domain::looks_like_text;

    use super::looks_binary;

    /// The core tells the type of a file by its text test, and the viewer whether to call the file binary.
    #[test]
    fn what_is_text_to_the_core_is_not_binary() {
        for length in [0, 1, 2, 99, 100, 101, 199, 200, 201, 299, 300, 1000] {
            for controls in 0..=length.min(90) {
                for byte in 0..=u8::MAX {
                    let mut start = vec![b'a'; length];
                    start.iter_mut().take(controls).for_each(|at| *at = byte);
                    assert_eq!(
                        looks_binary(&start),
                        !looks_like_text(&start),
                        "{controls} times {byte:#x} in {length} bytes"
                    );
                }
            }
        }
    }
}
