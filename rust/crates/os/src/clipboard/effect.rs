//! What "Preferred `DropEffect`" says of the files in the clipboard: copy or cut.

/// The bit of a copy.
pub const DROP_COPY: u32 = 1;
/// The bit of a move, which is a cut.
pub const DROP_MOVE: u32 = 2;

/// A cut only when the effect names a move and no copy: a program that offers both means a copy, as a wrong move is
/// worse than a wrong copy.
#[must_use]
pub fn is_cut(effect: u32) -> bool {
    effect & DROP_MOVE != 0 && effect & DROP_COPY == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_names_a_move_and_no_copy() {
        for (effect, cut) in [
            (0, false),
            (1, false),
            (2, true),
            (3, false),
            (4, false),
            (6, true),
            (7, false),
        ] {
            assert_eq!(is_cut(effect), cut, "{effect}");
        }
    }
}
