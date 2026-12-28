//! Why something in a screen did not work, as the user reads it.
use std::fmt;

use serde_json::Value;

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
    /// The user went on to another file or another place meanwhile, so nobody is told of it.
    pub(crate) is_overtaken: bool,
}

pub type Result<T = (), E = Error> = std::result::Result<T, E>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: None,
            is_change: false,
            is_loss: false,
            is_overtaken: false,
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

    /// With a code, as fdash answers it: a test says so what `Options::on_call` refuses.
    pub fn with_code(self, code: &str) -> Self {
        Self {
            code: Some(code.to_owned()),
            ..self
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
            Some(PluginError {
                code,
                message,
                details,
            }) => Self {
                is_overtaken: details.as_deref() == Some(OVERTAKEN),
                ..Self::coded(message, Some(name_of(*code)))
            },
            None => Self::new(error.to_string()),
        }
    }
}

/// The details of an error that is no matter any more, so that it is known also after a function of the author handed it on.
const OVERTAKEN: &str = "\"overtaken\"";

pub(crate) fn overtaken(message: &str) -> PluginError {
    PluginError {
        details: Some(OVERTAKEN.to_owned()),
        ..crate::failure(ErrorCode::Cancelled, message)
    }
}

/// The codes of errors by their names in JSON.
const CODES: [(ErrorCode, &str); 13] = [
    (ErrorCode::NotFound, "notFound"),
    (ErrorCode::AlreadyExists, "alreadyExists"),
    (ErrorCode::NotADirectory, "notADirectory"),
    (ErrorCode::PermissionDenied, "permissionDenied"),
    (ErrorCode::InvalidInput, "invalidInput"),
    (ErrorCode::Unsupported, "unsupported"),
    (ErrorCode::Cancelled, "cancelled"),
    (ErrorCode::Timeout, "timeout"),
    (ErrorCode::IoError, "ioError"),
    (ErrorCode::NoSpace, "noSpace"),
    (ErrorCode::Busy, "busy"),
    (ErrorCode::Changed, "changed"),
    (ErrorCode::PluginError, "pluginError"),
];

pub(crate) fn name_of(code: ErrorCode) -> &'static str {
    let named = CODES.iter().find(|(known, _)| *known == code);
    named.map_or("pluginError", |(_, name)| name)
}

/// `PluginError` of the contracts, as fdash tells it in a message.
pub(crate) fn told(problem: &Value) -> PluginError {
    let text = |name: &str| problem.get(name).and_then(Value::as_str);
    let code = CODES.iter().find(|(_, name)| Some(*name) == text("code"));
    let code = code.map_or(ErrorCode::IoError, |(code, _)| *code);
    crate::failure(code, text("message").unwrap_or_default())
}
