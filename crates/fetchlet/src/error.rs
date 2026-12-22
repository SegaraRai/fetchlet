use crate::{JsError, LimitKind};

/// Failures at the Rust/JavaScript execution and host-service boundaries.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("invalid configuration: {0}")]
    Configuration(String),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    /// The host's policy does not allow the operation, or the host configures
    /// no service for it.
    #[error("host operation is not permitted")]
    PermissionDenied,
    /// The host has no function, channel, named service or bridge operation
    /// of the requested name.
    #[error("the host has no such binding")]
    UnknownBinding,
    /// A method that Fetch forbids: `CONNECT`, `TRACE` or `TRACK`.
    #[error("Fetch does not support the request's method")]
    UnsupportedMethod,
    #[error("resource limit exceeded: {0}")]
    LimitExceeded(LimitKind),
    #[error("invocation is closed")]
    InvocationClosed,
    /// A message was sent on a channel, such as a WebSocket, that is closed or
    /// whose messages ended.
    #[error("channel is closed")]
    ChannelClosed,
    #[error("invocation deadline exceeded")]
    DeadlineExceeded,
    #[error("instance cannot be reused after an interrupted or unfinished call")]
    InstanceRetired,
    /// JavaScript threw, while the module loaded or in a call.
    #[error("JavaScript execution failed: {0}")]
    JavaScript(Box<JsError>),
    /// The module exports no function of this name.
    #[error("the application exports no function named {0:?}")]
    UnknownExport(String),
    /// A function returned what its caller cannot read: a value that is not
    /// JSON, does not deserialize into the requested type, or is no Fetch
    /// response.
    #[error("invalid result: {0}")]
    InvalidResult(String),
    /// The call waited for an instance longer than
    /// [`WorkerOptions::queue_timeout`](crate::WorkerOptions::queue_timeout).
    /// Nothing of it ran.
    #[error("no instance became free within the queue timeout")]
    Overloaded,
    #[error("application worker is closed")]
    WorkerClosed,
    #[error("application worker failed: {0}")]
    WorkerFailed(String),
    /// An exchange with another server failed.
    #[error("transport failed: {0}")]
    Transport(String),
    /// The host lacks a system facility, such as the random source or memory.
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// A call to an application from its own host fetch would wait for itself.
    #[error("an application cannot be called from its own host fetch")]
    Reentrant,
    /// The child process of an isolated instance ended other than at a
    /// limit: the engine crashed, aborted or was killed from outside.
    #[error("the instance's process ended: {0}")]
    InstanceLost(String),
}

impl Error {
    /// Keep provider diagnostics and configuration values on the Rust side.
    #[cfg(any(
        feature = "boa",
        feature = "quickjs",
        feature = "v8",
        feature = "fuzzing",
        test
    ))]
    pub(crate) fn guest_message(&self) -> &'static str {
        match self {
            Self::Configuration(_) => "invalid host configuration",
            Self::InvalidRequest(_) => "invalid host request",
            Self::PermissionDenied => "host operation is not permitted",
            Self::UnknownBinding => "unknown host binding",
            Self::UnsupportedMethod => "unsupported request method",
            Self::LimitExceeded(_) => "host resource limit exceeded",
            Self::InvocationClosed => "invocation is closed",
            Self::ChannelClosed => "channel is closed",
            Self::DeadlineExceeded => "invocation deadline exceeded",
            Self::InstanceRetired => "instance is retired",
            Self::JavaScript(_) => "JavaScript execution failed",
            Self::UnknownExport(_) => "unknown application function",
            Self::InvalidResult(_) => "invalid application result",
            Self::Overloaded => "application is overloaded",
            Self::Transport(_) => "host transport failed",
            Self::Unavailable(_) => "host facility is unavailable",
            Self::WorkerClosed => "application worker is closed",
            Self::WorkerFailed(_) => "application worker failed",
            Self::Reentrant => "reentrant application call",
            Self::InstanceLost(_) => "instance is lost",
        }
    }

    #[cfg(any(
        feature = "boa",
        feature = "quickjs",
        feature = "v8",
        feature = "fuzzing",
        test
    ))]
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::Configuration(_) => "CONFIGURATION",
            Self::InvalidRequest(_) => "INVALID_REQUEST",
            Self::PermissionDenied => "PERMISSION_DENIED",
            Self::UnknownBinding => "UNKNOWN_BINDING",
            Self::UnsupportedMethod => "UNSUPPORTED_METHOD",
            Self::LimitExceeded(_) => "LIMIT_EXCEEDED",
            Self::InvocationClosed => "INVOCATION_CLOSED",
            Self::ChannelClosed => "CHANNEL_CLOSED",
            Self::DeadlineExceeded => "DEADLINE_EXCEEDED",
            Self::InstanceRetired => "INSTANCE_RETIRED",
            Self::JavaScript(_) => "JAVASCRIPT",
            Self::UnknownExport(_) => "UNKNOWN_EXPORT",
            Self::InvalidResult(_) => "INVALID_RESULT",
            Self::Overloaded => "OVERLOADED",
            Self::Transport(_) => "TRANSPORT",
            Self::Unavailable(_) => "UNAVAILABLE",
            Self::WorkerClosed => "WORKER_CLOSED",
            Self::WorkerFailed(_) => "WORKER_FAILED",
            Self::Reentrant => "REENTRANT",
            Self::InstanceLost(_) => "INSTANCE_LOST",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<JsError> for Error {
    fn from(error: JsError) -> Self {
        Self::JavaScript(Box::new(error))
    }
}

#[cfg(fetchlet_web)]
impl From<fetchlet_web::Error> for Error {
    fn from(error: fetchlet_web::Error) -> Self {
        match error {
            fetchlet_web::Error::InvalidRequest(message) => Self::InvalidRequest(message),
            fetchlet_web::Error::LimitExceeded(kind) => Self::LimitExceeded(kind.into()),
            fetchlet_web::Error::UnknownOperation => Self::UnknownBinding,
            fetchlet_web::Error::NoInvocation => Self::InvocationClosed,
            fetchlet_web::Error::Unavailable(facility) => Self::Unavailable(facility.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_kind() -> Vec<Error> {
        vec![
            Error::Configuration("secret path /etc/app".into()),
            Error::InvalidRequest("secret header value".into()),
            Error::PermissionDenied,
            Error::UnknownBinding,
            Error::UnsupportedMethod,
            Error::LimitExceeded(LimitKind::RequestBodyBytes),
            Error::InvocationClosed,
            Error::ChannelClosed,
            Error::DeadlineExceeded,
            Error::InstanceRetired,
            Error::from(JsError::new("secret stack")),
            Error::UnknownExport("secret name".into()),
            Error::InvalidResult("secret value".into()),
            Error::Overloaded,
            Error::WorkerClosed,
            Error::WorkerFailed("secret panic".into()),
            Error::Transport("secret upstream".into()),
            Error::Unavailable("secret facility".into()),
            Error::InstanceLost("secret exit".into()),
            Error::Reentrant,
        ]
    }

    #[test]
    fn guests_see_fixed_messages_without_host_details() {
        for error in every_kind() {
            let message = error.guest_message();
            assert!(!message.contains("secret"), "{error}: {message}");
            assert!(
                !message.contains("request body bytes"),
                "{error}: {message}"
            );
        }
    }

    #[test]
    fn each_kind_has_its_own_code() {
        let codes: Vec<_> = every_kind().iter().map(Error::code).collect();
        let mut unique = codes.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), codes.len(), "{codes:?}");
        assert!(codes.iter().all(|code| {
            code.bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte == b'_')
        }));
    }

    #[test]
    fn rust_messages_keep_the_details() {
        assert_eq!(
            Error::LimitExceeded(LimitKind::UrlBytes).to_string(),
            "resource limit exceeded: URL bytes"
        );
        assert_eq!(
            Error::Configuration("bad".into()).to_string(),
            "invalid configuration: bad"
        );
    }

    #[cfg(fetchlet_web)]
    #[test]
    fn web_api_errors_map_onto_host_errors() {
        use fetchlet_web::Error as Web;
        assert!(matches!(
            Error::from(Web::InvalidRequest("x".into())),
            Error::InvalidRequest(message) if message == "x"
        ));
        assert!(matches!(
            Error::from(Web::LimitExceeded(fetchlet_web::LimitKind::DigestBytes)),
            Error::LimitExceeded(LimitKind::DigestBytes)
        ));
        assert!(matches!(
            Error::from(Web::UnknownOperation),
            Error::UnknownBinding
        ));
        assert!(matches!(
            Error::from(Web::NoInvocation),
            Error::InvocationClosed
        ));
        assert!(matches!(
            Error::from(Web::Unavailable("random source")),
            Error::Unavailable(message) if message == "random source"
        ));
    }
}
