//! What the user typed, from the key press until the plugin has answered it
//! (docs/architecture/described-screens-notation.md "Who owns a typed text").

mod came_along;
mod drafts;
mod edits;
mod latest;
mod pastes;
mod step;
mod steps_ahead;
mod typed_texts;
mod unstored;

pub use came_along::CameAlong;
pub use drafts::{
    At, CellPlace, Draft, DraftProblem, DraftValue, Drafts, text_problem, text_value,
};
pub use edits::{TypedAt, edit_of, redone};
pub use latest::Latest;
pub use pastes::{Pastes, pasted_text};
pub use step::Step;
pub use steps_ahead::{
    Ahead, StepsAhead, TypedElsewhere, TypedInto, is_there_still, place_of_typed, shown_in, text_of,
};
pub use typed_texts::TypedTexts;
pub use unstored::{EnteredField, GoneTo, RowGoneTo, TypedAhead, Unstored};
