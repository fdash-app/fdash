//! The configuration of an instance.

mod load_config;
mod storage;
mod toml_text;

pub use load_config::{ConfigError, ConfigSource, PathRules, load_config, to_instance_config};
pub use storage::{STORAGE_VARIABLE, Storage, parse_storage};
