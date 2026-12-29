//! How long very many steps take; `pnpm test:perf` runs it in an optimised build.

#![expect(clippy::unwrap_used, reason = "a test fails with a panic")]

use std::time::Instant;

use fdash_file_changes::{Changes, Step, StepKind};

const STEPS: u64 = 100_000;

fn time(place: fn(u64, u64) -> u64) {
    #[expect(clippy::disallowed_methods, reason = "a timing test measures")]
    let start = Instant::now();
    let mut changes = Changes::new(vec![b'.'; 256 * 1024], 0);
    for number in 1..=STEPS {
        let at = place(number, changes.len());
        let step = Step {
            number,
            at,
            went: 0,
            came: vec![b'x'],
            kind: StepKind::Typed,
            group: number / 5,
        };
        changes.apply(step).unwrap();
    }
    let taken = start.elapsed();
    assert_eq!(changes.len(), 256 * 1024 + STEPS);
    #[expect(
        clippy::print_stdout,
        reason = "the measured time is what the test shows"
    )]
    {
        println!("{STEPS} steps of one byte took {taken:?}");
    }
    assert!(taken.as_secs_f64() < 1.0, "{taken:?}");
}

#[test]
#[ignore = "a timing test: `pnpm test:perf` runs it alone"]
fn takes_in_typing_in_one_place_in_under_a_second() {
    time(|number, _| 1_000 + number - 1);
}

#[test]
#[ignore = "a timing test: `pnpm test:perf` runs it alone"]
fn takes_in_steps_all_over_the_text_in_under_a_second() {
    time(|number, length| (number * 7_919) % length);
}
