//! The app's side of a plugin's page (frame protocol 2), whatever browser draws it: [`PageHost`] takes in what the page
//! says and what the core answered, and says with [`PageStep`]s what to post, to ask and to do. The rules are those of
//! web-core's `FrameHost`; `shared/vectors.json` holds this side to its answers.

mod ahead;
mod calls;
mod checked_json;
mod host;
mod keeper;
mod keys;
mod look;
mod news;
mod rules;
mod settings;
mod viewers;

pub use calls::{AskId, DataCall, FoundJob, PageAnswer, PageAsk, PageCall, failure};
pub use checked_json::{CheckedJson, check_view_state};
pub use host::{PageHost, PageRights, PageSituation, PageStart, PageStep, RenditionFrame};
pub use keeper::{Keeper, LiveFrame, PageKey};
pub use keys::{PageKind, page_keys};
pub(crate) use look::encoded;
pub use look::{PAGE_API, PAGE_ORIGIN, PAGE_TOKENS, theme_fragment};
pub(crate) use news::{JobNews, PageJobs};
pub use news::{page_job, page_jobs};
pub use settings::{page_settings, page_settings_problem};
pub use viewers::{
    PageOption, ScreenOption, last_extension, mime_type_of, own_page, own_screen, viewer,
    viewers_for,
};
