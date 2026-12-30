//! One step in the place of many.

use fdash_file_changes::{Step, StepKind};

/// One step from the first byte that differs to the last.
pub(crate) fn one_step(before: &[u8], after: &[u8], number: u64) -> Step {
    let same = |pairs: &mut dyn Iterator<Item = (&u8, &u8)>| {
        pairs.take_while(|(before, after)| before == after).count()
    };
    let beginning = same(&mut before.iter().zip(after));
    let most = before.len().min(after.len()) - beginning;
    let end = same(&mut before.iter().rev().zip(after.iter().rev()).take(most));
    let came = after.get(beginning..after.len() - end);
    Step {
        number,
        at: beginning as u64,
        went: (before.len() - end - beginning) as u64,
        came: came.unwrap_or_default().to_vec(),
        kind: StepKind::Typed,
        group: 1,
    }
}
