//! Follows one invocation for the [`InvocationObserver`] and reports it
//! exactly once, whichever way it ends.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use http::{Method, StatusCode, Uri};

use super::observer::{InvocationObserver, InvocationOutcome, InvocationReport, InvocationTarget};
use super::protocol::Command;
use crate::{Context, Error};

/// An invocation that has not reported. Dropping it reports `Cancelled`.
pub(super) struct Observation {
    /// Shared with the observation of its background work. None once
    /// reported.
    subject: Option<Arc<Subject>>,
    background: bool,
    started_at: SystemTime,
    started: Instant,
    /// Set once a worker runs the invocation.
    queued: Option<Duration>,
    head: Option<(Duration, StatusCode)>,
}

struct Subject {
    observer: InvocationObserver,
    target: Target,
    context: Context,
}

enum Target {
    Call { export: String },
    Fetch { method: Method, uri: Uri },
}

impl Target {
    fn borrow(&self) -> InvocationTarget<'_> {
        match self {
            Self::Call { export } => InvocationTarget::Call { export },
            Self::Fetch { method, uri } => InvocationTarget::Fetch { method, uri },
        }
    }
}

impl Observation {
    fn new(subject: Arc<Subject>, background: bool) -> Self {
        Self {
            subject: Some(subject),
            background,
            started_at: SystemTime::now(),
            started: Instant::now(),
            queued: background.then_some(Duration::ZERO),
            head: None,
        }
    }

    fn of(command: &Command, observer: &InvocationObserver) -> Self {
        let (target, context) = match command {
            Command::Call { call, .. } => (
                Target::Call {
                    export: call.export().to_owned(),
                },
                call.trusted_context(),
            ),
            Command::Fetch { request, .. } => (
                Target::Fetch {
                    method: request.method().clone(),
                    uri: request.uri().clone(),
                },
                Context::of(request),
            ),
        };
        Self::new(
            Arc::new(Subject {
                observer: observer.clone(),
                target,
                context: context.cloned().unwrap_or_default(),
            }),
            false,
        )
    }

    fn report(&mut self, outcome: InvocationOutcome<'_>) {
        let Some(subject) = self.subject.take() else {
            return;
        };
        let total = self.started.elapsed();
        let origin = subject.target.borrow();
        let report = InvocationReport {
            target: if self.background {
                InvocationTarget::Background(&origin)
            } else {
                origin
            },
            context: &subject.context,
            started_at: self.started_at,
            queued: self.queued.unwrap_or(total),
            head: self.head.map(|(head, _)| head),
            total,
            status: self.head.map(|(_, status)| status),
            outcome,
        };
        // The panic hook has printed it; the invocation is not at fault.
        let _ = catch_unwind(AssertUnwindSafe(|| subject.observer.report(&report)));
    }
}

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
impl Observation {
    /// The head of a Fetch response is ready.
    pub fn head(&mut self, status: StatusCode) {
        self.head = Some((self.started.elapsed(), status));
    }

    /// Report the end of the invocation, completed without a `failure`.
    pub fn finish(mut self, failure: Option<&Error>) {
        self.report(failure.map_or(InvocationOutcome::Completed, InvocationOutcome::Failed));
    }

    /// What starts the observation of this invocation's background work.
    pub fn background(&self) -> Option<BackgroundObservation> {
        self.subject.clone().map(BackgroundObservation)
    }
}

impl Drop for Observation {
    fn drop(&mut self) {
        // A worker thread drops the invocation it runs when it panics. On
        // the caller's thread, a panic only cancels the call.
        if self.queued.is_some() && std::thread::panicking() {
            let error = Error::WorkerFailed("the worker panicked".into());
            self.report(InvocationOutcome::Failed(&error));
        } else {
            self.report(InvocationOutcome::Cancelled);
        }
    }
}

/// See [`Observation::background`].
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(super) struct BackgroundObservation(Arc<Subject>);

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
impl BackgroundObservation {
    pub fn start(self) -> Observation {
        Observation::new(self.0, true)
    }
}

/// An observation that belongs to the caller while its command waits, and to
/// the worker that takes the command: a call that never runs then reports as
/// soon as its caller gives up, not when a worker finds it in the queue.
type Slot = Arc<Mutex<Option<Observation>>>;

/// The caller's side.
pub(super) struct WaitingObservation(Option<Slot>);

/// The worker's side, queued with the command.
#[cfg_attr(
    not(any(feature = "boa", feature = "quickjs", feature = "v8")),
    expect(dead_code, reason = "only an engine runs the worker")
)]
pub(super) struct QueuedObservation(Option<Slot>);

impl WaitingObservation {
    pub fn new(
        command: &Command,
        observer: Option<&InvocationObserver>,
    ) -> (Self, QueuedObservation) {
        let slot =
            observer.map(|observer| Arc::new(Mutex::new(Some(Observation::of(command, observer)))));
        (Self(slot.clone()), QueuedObservation(slot))
    }

    /// Report a call that failed without a worker. Does nothing if a worker
    /// took it.
    pub fn failed(self, error: &Error) {
        if let Some(mut observation) = take(self.0.as_ref()) {
            observation.report(InvocationOutcome::Failed(error));
        }
    }
}

impl Drop for WaitingObservation {
    fn drop(&mut self) {
        // The dropped observation reports the call as cancelled.
        drop(take(self.0.as_ref()));
    }
}

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
impl QueuedObservation {
    /// Take the observation over for a worker that runs the command.
    pub fn start(self) -> Option<Observation> {
        let mut observation = take(self.0.as_ref())?;
        observation.queued = Some(observation.started.elapsed());
        Some(observation)
    }
}

fn take(slot: Option<&Slot>) -> Option<Observation> {
    slot?
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .take()
}
