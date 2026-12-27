//! Where in a file a view is, as a part of 1, and back (`text-bar.ts` of the web app's text viewer). Places are bytes.

/// How far through the file it is: exactly 0 at its beginning and 1 at its end. `top` is the first byte in view and
/// `bottom` the one behind the last.
#[expect(
    clippy::cast_precision_loss,
    reason = "a place on a bar needs no more places"
)]
pub fn position_of(top: u64, bottom: u64, start: u64, end: u64) -> f64 {
    let over = top.saturating_sub(start) as f64;
    let under = end.saturating_sub(bottom) as f64;
    if over + under == 0.0 {
        0.0
    } else {
        over / (over + under)
    }
}

/// The byte to show for a position, and the part of the view over it: [`position_of`] backwards.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "between the beginning and the end of a file"
)]
pub fn target_of(position: f64, start: u64, end: u64) -> (u64, f64) {
    let fraction = position.clamp(0.0, 1.0);
    let into = (fraction * end.saturating_sub(start) as f64).round() as u64;
    (start + into, fraction)
}
