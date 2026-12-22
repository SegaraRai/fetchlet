use std::fmt;
use std::sync::Arc;

use super::Context;

/// The console method a message came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleLevel {
    Debug,
    Log,
    Info,
    Warn,
    Error,
}

// The host bridge reads console messages; it exists only where a guest runs.
#[cfg(any(
    feature = "boa",
    feature = "quickjs",
    feature = "v8",
    feature = "fuzzing",
    test
))]
impl ConsoleLevel {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "debug" => Some(Self::Debug),
            "log" => Some(Self::Log),
            "info" => Some(Self::Info),
            "warn" => Some(Self::Warn),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

/// One console call of the App's JavaScript, as the sink of
/// [`HostServices::console`](crate::HostServices::console) receives it.
#[derive(Clone, Copy, Debug)]
pub struct ConsoleMessage<'a> {
    level: ConsoleLevel,
    text: &'a str,
    context: &'a Context,
}

#[cfg(any(
    feature = "boa",
    feature = "quickjs",
    feature = "v8",
    feature = "fuzzing",
    test
))]
impl<'a> ConsoleMessage<'a> {
    pub(crate) fn new(level: ConsoleLevel, text: &'a str, context: &'a Context) -> Self {
        Self {
            level,
            text,
            context,
        }
    }
}

impl<'a> ConsoleMessage<'a> {
    pub fn level(&self) -> ConsoleLevel {
        self.level
    }

    /// The arguments of the call, formatted and joined with spaces. The
    /// application wrote it, so treat it as untrusted input.
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// The trusted values the caller attached to the invocation that logged
    /// the message, such as a request ID. Empty when it attached none, and
    /// for output of the module while it loads, outside an invocation.
    pub fn context(&self) -> &'a Context {
        self.context
    }
}

/// Receives the console output of the App's JavaScript, one formatted
/// message per call. The callback runs on the thread that executes the
/// JavaScript, so it should hand messages on rather than block.
///
/// Without an engine feature, `HostServices` still accepts a sink, but no
/// guest runs to write to it.
#[derive(Clone)]
pub(crate) struct ConsoleSink(
    #[cfg_attr(
        not(any(
            feature = "boa",
            feature = "quickjs",
            feature = "v8",
            feature = "fuzzing",
            test
        )),
        expect(dead_code, reason = "only the host bridge calls the sink")
    )]
    Arc<ConsoleCallback>,
);

type ConsoleCallback = dyn Fn(&ConsoleMessage<'_>) + Send + Sync;

impl ConsoleSink {
    pub fn new(sink: impl Fn(&ConsoleMessage<'_>) + Send + Sync + 'static) -> Self {
        Self(Arc::new(sink))
    }

    #[cfg(any(
        feature = "boa",
        feature = "quickjs",
        feature = "v8",
        feature = "fuzzing",
        test
    ))]
    pub fn write(&self, message: &ConsoleMessage<'_>) {
        (self.0)(message);
    }
}

impl fmt::Debug for ConsoleSink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ConsoleSink")
    }
}
