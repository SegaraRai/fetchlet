//! What an evaluation settled with. The invocation's expression catches
//! what JavaScript throws and returns it described
//! (js-src/host-bridge/failure.ts), so every engine reports the same fields.

use serde::Deserialize;
use serde_json::Value;

use super::Interrupted;
use crate::{Error, JsError};

/// Starts a described failure; no JSON text starts with it.
const FAILURE_MARK: char = '!';

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Failure {
    Exception(JsError),
    UnknownExport { message: String },
    InvalidResult { message: String },
}

/// The value of an evaluation, or the [`Error`] of the failure `text` describes.
pub(crate) fn settled(text: &str) -> anyhow::Result<Value> {
    if text.starts_with(FAILURE_MARK) {
        return Err(described(text).into());
    }
    Ok(serde_json::from_str(text)?)
}

/// The failure that `text` describes. Application code can replace the
/// globals the description is made with, so a malformed one is kept as the
/// message.
pub(crate) fn described(text: &str) -> Error {
    let json = text.strip_prefix(FAILURE_MARK).unwrap_or(text);
    match serde_json::from_str(json) {
        Ok(Failure::Exception(error)) => error.into(),
        Ok(Failure::UnknownExport { message }) => Error::UnknownExport(message),
        Ok(Failure::InvalidResult { message }) => Error::InvalidResult(message),
        Err(_) => Error::from(JsError::new(json)),
    }
}

/// The [`Error`] an engine's failure carries through `anyhow`; anything else
/// it reported is JavaScript's.
pub(crate) fn execution_error(error: anyhow::Error) -> Error {
    let error = match error.downcast::<Interrupted>() {
        Ok(interrupted) => return interrupted.into(),
        Err(error) => error,
    };
    error
        .downcast::<Error>()
        .unwrap_or_else(|error| Error::from(JsError::new(error.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_is_json_and_a_failure_is_marked() {
        assert_eq!(settled(r#""!text""#).unwrap(), Value::from("!text"));
        let error = settled(r#"!{"kind":"exception","name":"E","message":"m","code":"C"}"#);
        let Error::JavaScript(error) = execution_error(error.unwrap_err()) else {
            panic!("expected an exception");
        };
        assert_eq!(error.to_string(), "E: m");
        assert_eq!(error.code.as_deref(), Some("C"));
        assert_eq!(error.stack, None);
        assert!(matches!(
            described(r#"!{"kind":"unknownExport","message":"run"}"#),
            Error::UnknownExport(name) if name == "run"
        ));
        assert!(matches!(
            described("!forged"),
            Error::JavaScript(error) if error.message == "forged"
        ));
    }
}
