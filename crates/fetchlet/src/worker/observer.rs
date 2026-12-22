use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use http::{Method, StatusCode, Uri};

use crate::{Context, Error};

type Callback = dyn Fn(&InvocationReport<'_>) + Send + Sync;

/// Receives one [`InvocationReport`] when each call or request made through
/// an [`AppHandle`](crate::AppHandle) ends, for metrics, logs and traces;
/// set it as [`WorkerOptions::observer`](crate::WorkerOptions::observer).
///
/// Every call reports exactly once, including one that is cancelled, times
/// out in the queue or is refused. Work it registered with
/// `fetchlet.waitUntil` reports separately, as
/// [`InvocationTarget::Background`].
///
/// The callback runs on the thread that runs the JavaScript, before the
/// caller has the result, or on the caller's thread for a call that no
/// instance took. It must be quick: hand reports on rather than block. A
/// panic in it is caught and does not affect the call.
#[derive(Clone)]
pub struct InvocationObserver(Arc<Callback>);

impl InvocationObserver {
    pub fn new(callback: impl Fn(&InvocationReport<'_>) + Send + Sync + 'static) -> Self {
        Self(Arc::new(callback))
    }

    pub(super) fn report(&self, report: &InvocationReport<'_>) {
        (self.0)(report);
    }
}

impl fmt::Debug for InvocationObserver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InvocationObserver")
    }
}

/// What an invocation ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvocationTarget<'a> {
    /// A call of an exported function.
    Call { export: &'a str },
    /// A request to the Fetch handler. The URI is complete, with a query
    /// that may hold secrets.
    Fetch { method: &'a Method, uri: &'a Uri },
    /// The `fetchlet.waitUntil` work that the call or request it holds left
    /// to run after its result.
    Background(&'a InvocationTarget<'a>),
}

/// How an invocation ended.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum InvocationOutcome<'a> {
    /// It returned a result, or a response whose body or connection ended.
    /// The status of the response does not matter.
    Completed,
    /// It failed. Background work fails with the error of the first task
    /// that rejected, or with the one that stopped it.
    Failed(&'a Error),
    /// The caller went away before it ended: it dropped the call, or the
    /// response body before its end.
    Cancelled,
}

/// One finished invocation, as an [`InvocationObserver`] receives it.
#[derive(Clone, Debug)]
pub struct InvocationReport<'a> {
    pub(super) target: InvocationTarget<'a>,
    pub(super) context: &'a Context,
    pub(super) started_at: SystemTime,
    pub(super) queued: Duration,
    pub(super) head: Option<Duration>,
    pub(super) total: Duration,
    pub(super) status: Option<StatusCode>,
    pub(super) outcome: InvocationOutcome<'a>,
}

impl<'a> InvocationReport<'a> {
    pub fn target(&self) -> InvocationTarget<'a> {
        self.target
    }

    /// The trusted values the caller attached to the call or request, such
    /// as a request ID. Empty when it attached none.
    pub fn context(&self) -> &'a Context {
        self.context
    }

    /// When the caller made the call, or when background work was left to
    /// run on its own. The durations count from here on a monotonic clock.
    pub fn started_at(&self) -> SystemTime {
        self.started_at
    }

    /// The wait until an instance took the call: all of `total` when none
    /// did, and zero for background work.
    pub fn queued(&self) -> Duration {
        self.queued
    }

    /// The time to the head of a Fetch response, including `queued`. None
    /// when there is no response, and for calls and background work.
    pub fn head(&self) -> Option<Duration> {
        self.head
    }

    /// The time to the end of the invocation: the result of a call, or the
    /// end of a response's body or connection, for which a slow client
    /// counts.
    pub fn total(&self) -> Duration {
        self.total
    }

    /// The status of the Fetch response, if there is one.
    pub fn status(&self) -> Option<StatusCode> {
        self.status
    }

    pub fn outcome(&self) -> InvocationOutcome<'a> {
        self.outcome
    }
}
