//! Which files of a list are images, and the steps through them (`siblings.ts` and `image-steps.ts` of the plugin).

const EXTENSIONS: [&str; 9] = [
    ".jpg", ".jpeg", ".png", ".gif", ".webp", ".avif", ".bmp", ".svg", ".ico",
];

/// Whether a file of this name is shown as an image.
pub fn is_image_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let ends = |extension: &&str| lower.len() > extension.len() && lower.ends_with(*extension);
    EXTENSIONS.iter().any(ends)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
    First,
    Last,
}

/// The index after a step; the ends of the folder are felt, nothing goes around. `None` without images.
pub fn step_index(index: usize, count: usize, step: Step) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match step {
        Step::First => 0,
        Step::Last => last,
        Step::Previous => index.saturating_sub(1).min(last),
        Step::Next => (index + 1).min(last),
    })
}
