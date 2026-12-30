//! What differs between a text before and after an input.

use std::ops::Range;

/// The units that went, in the text before, and those that came, in the text after. Both begin at the same place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Difference {
    pub(crate) went: Range<usize>,
    pub(crate) came: Range<usize>,
}

/// `None` when both are the same.
///
/// The common beginning and the common end are left out. Where the same letters stand side by side ("aa" to "aaa"), several places
/// explain the change; `caret`, where the cursor is after the input, tells which one it was. It matters as equal letters may have other
/// bytes: two line ends, for example, or two broken bytes.
pub(crate) fn difference(before: &[u16], after: &[u16], caret: usize) -> Option<Difference> {
    let shorter = before.len().min(after.len());
    let pairs = before.iter().zip(after);
    let beginning = pairs.take_while(|(before, after)| before == after).count();
    if beginning == before.len() && beginning == after.len() {
        return None;
    }
    let pairs = before.iter().rev().zip(after.iter().rev());
    let end = pairs.take_while(|(before, after)| before == after).count();
    let start = if beginning + end <= shorter {
        beginning
    } else {
        let came = after.len() - shorter;
        caret.saturating_sub(came).clamp(shorter - end, beginning)
    };
    let end = end.min(shorter - start);
    let mut found = Difference {
        went: start..before.len() - end,
        came: start..after.len() - end,
    };
    // A letter of two units changes as a whole.
    if is_inside(before, found.went.start) || is_inside(after, found.came.start) {
        found.went.start -= 1;
        found.came.start -= 1;
    }
    if is_inside(before, found.went.end) || is_inside(after, found.came.end) {
        found.went.end += 1;
        found.came.end += 1;
    }
    Some(found)
}

/// Whether a place is between the two units of one letter.
fn is_inside(units: &[u16], at: usize) -> bool {
    let unit = |at: usize| units.get(at).copied().unwrap_or_default();
    at > 0 && (0xd800..0xdc00).contains(&unit(at - 1)) && (0xdc00..0xe000).contains(&unit(at))
}

#[cfg(test)]
mod tests {
    use super::difference;

    /// The ranges that went and came: `[start, end of what went, end of what came]`.
    fn found(before: &str, after: &str, caret: usize) -> Option<[usize; 3]> {
        let units = |text: &str| text.encode_utf16().collect::<Vec<_>>();
        let found = difference(&units(before), &units(after), caret)?;
        assert_eq!(found.went.start, found.came.start);
        Some([found.went.start, found.went.end, found.came.end])
    }

    #[test]
    fn finds_what_came_and_went() {
        assert_eq!(found("abc", "abc", 0), None);
        assert_eq!(found("", "a", 1), Some([0, 0, 1]));
        assert_eq!(found("abc", "axyc", 3), Some([1, 2, 3]));
        assert_eq!(found("abc", "", 0), Some([0, 3, 0]));
    }

    #[test]
    fn the_cursor_tells_which_of_the_same_letters_it_was() {
        for caret in 1..=3 {
            assert_eq!(
                found("aa", "aaa", caret),
                Some([caret - 1, caret - 1, caret])
            );
        }
        for caret in 0..=2 {
            assert_eq!(found("aaa", "aa", caret), Some([caret, caret + 1, caret]));
        }
        // A place that cannot be is no reason to miss the change.
        assert_eq!(found("aa", "aaa", 99), Some([2, 2, 3]));
        assert_eq!(found("baab", "baaab", 0), Some([1, 1, 2]));
    }

    #[test]
    fn a_letter_of_two_units_changes_as_a_whole() {
        assert_eq!(found("😀", "😁", 2), Some([0, 2, 2]));
        // The same second unit.
        assert_eq!(found("\u{1f600}", "\u{1fa00}", 2), Some([0, 2, 2]));
        assert_eq!(found("😀😀", "😀", 2), Some([2, 4, 2]));
    }
}
