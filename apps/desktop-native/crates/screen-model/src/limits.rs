//! The limits of the contract that count here (`SCREEN_LIMITS`), looked up once and checked by a test.

pub const ELEMENTS: usize = 2_000;
pub const DEPTH: usize = 12;
pub const ROWS_AT_ONCE: i64 = 400;
pub const PASTED_ROWS: usize = 2_000;
/// Lengths in UTF-16 units.
pub const LABEL: usize = 1_000;
pub const TEXT: usize = 20_000;

#[cfg(test)]
mod tests {
    use fdash_contracts::SCREEN_LIMITS;

    #[test]
    fn they_are_those_of_the_contract() {
        let here = [
            ("elements", super::ELEMENTS),
            ("depth", super::DEPTH),
            (
                "rowsAtOnce",
                usize::try_from(super::ROWS_AT_ONCE).unwrap_or(0),
            ),
            ("pastedRows", super::PASTED_ROWS),
            ("label", super::LABEL),
            ("text", super::TEXT),
        ];
        for (name, limit) in here {
            let there = SCREEN_LIMITS.iter().find(|(one, _)| *one == name);
            assert_eq!(
                there.map(|(_, limit)| usize::try_from(*limit)),
                Some(Ok(limit)),
                "{name}"
            );
        }
    }
}
