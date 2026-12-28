//! Why something in a screen did not work, as the user reads it.
use std::fmt;

use crate::types::{ErrorCode, PluginError};

/// Its text stands where the user did something: at the button, the field or the cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    message: String,
    code: Option<String>,
    /// What the user did was for something that is not there any more, so it stands above the screen.
    pub(crate) is_change: bool,
    /// A text of the user is lost.
    pub(crate) is_loss: bool,
}

pub type Result<T = (), E = Error> = std::result::Result<T, E>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: None,
            is_change: false,
            is_loss: false,
        }
    }

    pub(crate) fn coded(message: impl Into<String>, code: Option<&str>) -> Self {
        Self {
            code: code.map(str::to_owned),
            ..Self::new(message)
        }
    }

    /// `typed`: the text that was not stored, so that the user has it.
    pub(crate) fn screen_changed(typed: &str) -> Self {
        let what = match typed {
            "" => "did not count".to_owned(),
            typed => format!("was not stored: {typed}"),
        };
        Self {
            is_change: true,
            is_loss: !typed.is_empty(),
            ..Self::new(format!("The screen changed meanwhile, so this {what}"))
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// The code of an error of fdash, such as `notFound`, as in TypeScript. What the user interface refuses, such as `cancel_task`, has the
    /// codes of the core, such as `NOT_FOUND`.
    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    /// As it stands beside an element, which has no room for more.
    pub(crate) fn reason(&self) -> String {
        self.message.chars().take(super::limits::LABEL).collect()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.message)
    }
}

/// So that `?` takes any error. It is no `std::error::Error` itself, as this would not be allowed then.
impl<E: std::error::Error + 'static> From<E> for Error {
    fn from(error: E) -> Self {
        match (&error as &dyn std::error::Error).downcast_ref::<PluginError>() {
            Some(PluginError { code, message, .. }) => Self::coded(message, Some(name_of(*code))),
            None => Self::new(error.to_string()),
        }
    }
}

fn name_of(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::NotFound => "notFound",
        ErrorCode::AlreadyExists => "alreadyExists",
        ErrorCode::NotADirectory => "notADirectory",
        ErrorCode::PermissionDenied => "permissionDenied",
        ErrorCode::InvalidInput => "invalidInput",
        ErrorCode::Unsupported => "unsupported",
        ErrorCode::Cancelled => "cancelled",
        ErrorCode::Timeout => "timeout",
        ErrorCode::IoError => "ioError",
        ErrorCode::NoSpace => "noSpace",
        ErrorCode::Busy => "busy",
        ErrorCode::Changed => "changed",
        ErrorCode::PluginError => "pluginError",
    }
}
