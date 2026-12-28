//! How often a file is looked at for changes: by the core for a screen of a plugin, and by a viewer that follows it, which
//! rests [`REST_MS`] after each answer.

/// The shortest rest between two looks.
pub const REST_MS: u64 = 1_000;
/// The longest one.
const LONGEST_REST_MS: u64 = 10_000;

/// How long to rest after a look that took `took_ms`: a second, and as long as the look when that was slower, so that a
/// disk or a share in trouble is not asked all the time.
pub fn rest_after_look(took_ms: u64) -> u64 {
    took_ms.clamp(REST_MS, LONGEST_REST_MS)
}

#[cfg(test)]
mod tests {
    use super::rest_after_look;

    #[test]
    fn only_a_look_of_more_than_a_second_makes_the_rest_longer() {
        let rests = [0, 200, 1_000, 3_000, 60_000].map(rest_after_look);
        assert_eq!(rests, [1_000, 1_000, 1_000, 3_000, 10_000]);
    }
}
