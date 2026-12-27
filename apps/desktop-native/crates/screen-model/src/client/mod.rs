//! A screen that stays open: its sessions in the core, one after another.

mod asks;
mod attempts;
mod last_words;
mod opening;
mod outbox;
mod screen_client;

pub use asks::{NotOpened, Phase, ScreenAsk};
pub use opening::id_of as id_of_call;
pub use outbox::NotSent;
pub use screen_client::ScreenClient;
