use serde_json::Value;
use tokio::sync::oneshot;

use super::observation::QueuedObservation;
use super::queue_wait::QueueTicket;
use crate::{Call, CallOutput, Request, Response, Result};

/// A command in the queue, with the ticket a worker claims before running it.
#[cfg_attr(
    not(any(feature = "boa", feature = "quickjs", feature = "v8")),
    expect(
        dead_code,
        reason = "only an engine runs the worker that reads commands"
    )
)]
pub(super) struct Queued {
    pub command: Command,
    pub ticket: QueueTicket,
    pub observation: QueuedObservation,
}

/// Work sent from an [`AppHandle`](super::AppHandle) to its worker thread.
#[cfg_attr(
    not(any(feature = "boa", feature = "quickjs", feature = "v8")),
    expect(
        dead_code,
        reason = "only an engine runs the worker that reads commands"
    )
)]
pub(super) enum Command {
    Call {
        call: Call,
        reply: oneshot::Sender<Result<CallOutput>>,
    },
    Fetch {
        request: Box<Request>,
        context: Option<Value>,
        reply: oneshot::Sender<Result<Response>>,
    },
}
