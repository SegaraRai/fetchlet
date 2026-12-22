use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::Instant;

/// How long one command may wait for an instance: the caller's side.
pub(super) struct QueueWait {
    started: oneshot::Receiver<()>,
    deadline: Option<Instant>,
}

/// The worker's side, queued with the command.
pub(super) struct QueueTicket(oneshot::Sender<()>);

impl QueueWait {
    /// Start counting `timeout`. None waits without a bound, as does a
    /// timeout past the clock's range.
    pub fn new(timeout: Option<Duration>) -> (Self, QueueTicket) {
        let (ticket, started) = oneshot::channel();
        let deadline = timeout.and_then(|timeout| Instant::now().checked_add(timeout));
        (Self { started, deadline }, QueueTicket(ticket))
    }

    /// Resolves when the timeout passes.
    pub async fn expired(&self) {
        match self.deadline {
            Some(deadline) => tokio::time::sleep_until(deadline).await,
            None => std::future::pending().await,
        }
    }

    /// Withdraw the command unless a worker has started it. Either this or
    /// [`QueueTicket::start`] succeeds, never both.
    pub fn withdraw(&mut self) -> bool {
        self.started.close();
        self.started.try_recv().is_err()
    }
}

impl QueueTicket {
    /// Claim the command for a worker. False when its caller withdrew it.
    #[cfg_attr(
        not(any(feature = "boa", feature = "quickjs", feature = "v8", test)),
        expect(dead_code, reason = "only an engine runs the worker")
    )]
    pub fn start(self) -> bool {
        self.0.send(()).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_either_started_or_withdrawn() {
        let (mut wait, ticket) = QueueWait::new(None);
        assert!(ticket.start());
        assert!(!wait.withdraw());

        let (mut wait, ticket) = QueueWait::new(None);
        assert!(wait.withdraw());
        assert!(!ticket.start());
    }
}
