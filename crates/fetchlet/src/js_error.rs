use std::fmt;

use serde::{Deserialize, Serialize};

/// An exception JavaScript threw to Rust, held by
/// [`Error::JavaScript`](crate::Error::JavaScript).
///
/// The strings are the application's own: treat them as untrusted input, and
/// as diagnostics that may hold its secrets. `Display` writes `name: message`
/// without the stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct JsError {
    /// The exception's `name`, such as `TypeError`. None when it has no
    /// string there, as a thrown string has not.
    pub name: Option<String>,
    /// The exception's `message`, or the thrown value as a string when it
    /// has none.
    pub message: String,
    /// The exception's `code` when it is a string, such as `ENOENT` or the
    /// one a [`FunctionError`](crate::FunctionError) carries.
    pub code: Option<String>,
    /// The exception's `stack` in the engine's own format, when it has one.
    /// V8 starts it with the name and message; QuickJS lists only frames.
    pub stack: Option<String>,
}

impl JsError {
    /// An exception with only a message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            name: None,
            message: message.into(),
            code: None,
            stack: None,
        }
    }
}

impl fmt::Display for JsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.name.as_deref() {
            None | Some("") => formatter.write_str(&self.message),
            Some(name) if self.message.is_empty() => formatter.write_str(name),
            Some(name) => write!(formatter, "{name}: {}", self.message),
        }
    }
}

impl std::error::Error for JsError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_displays_as_javascript_does() {
        let mut error = JsError::new("broken");
        assert_eq!(error.to_string(), "broken");
        error.name = Some("TypeError".into());
        error.stack = Some("at secret".into());
        assert_eq!(error.to_string(), "TypeError: broken");
        error.message.clear();
        assert_eq!(error.to_string(), "TypeError");
    }
}
