//! How the closure of a container may end.
use super::arrange::{Barred, Lined, Placed, Section};
use super::content::{Banner, Image, ShownText, ShownTitle};
use super::menu::Link;

/// What a closure with parts may end with where nobody writes a `;`: nothing, or a part that has all it needs, as in
/// `ui.header(|header| header.title("Greeting"))`.
#[diagnostic::on_unimplemented(
    message = "the parts end with `{Self}`, which is not a finished part",
    note = "give it what it needs, such as `.on_press(...)`, and end it with a `;`"
)]
pub trait Ended {}

macro_rules! ended {
    ($($part:ident)+) => {
        impl Ended for () {}
        $(impl<S> Ended for $part<S> {})+
    };
}
ended!(ShownText ShownTitle Banner Image Link Barred Lined Placed Section);
