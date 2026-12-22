use std::future::Future;
use std::time::Duration;
#[cfg(fetchlet_engine)]
use std::time::Instant;

use crate::{Error, Result};

pub(crate) async fn with_timeout<F>(timeout: Option<Duration>, future: F) -> Result<F::Output>
where
    F: Future,
{
    match timeout {
        Some(timeout) if timeout.is_zero() => Err(Error::DeadlineExceeded),
        Some(timeout) => tokio::time::timeout(timeout, future)
            .await
            .map_err(|_| Error::DeadlineExceeded),
        None => Ok(future.await),
    }
}

#[cfg(fetchlet_engine)]
/// The deadline of an invocation that spans several engine evaluations.
pub(crate) fn deadline_after(timeout: Option<Duration>) -> Option<Instant> {
    // Limits::validate rejects timeouts beyond the platform clock range.
    timeout.and_then(|timeout| Instant::now().checked_add(timeout))
}

#[cfg(fetchlet_engine)]
pub(crate) async fn with_deadline<F>(deadline: Option<Instant>, future: F) -> Result<F::Output>
where
    F: Future,
{
    match deadline {
        Some(deadline) if deadline <= Instant::now() => Err(Error::DeadlineExceeded),
        Some(deadline) => tokio::time::timeout_at(deadline.into(), future)
            .await
            .map_err(|_| Error::DeadlineExceeded),
        None => Ok(future.await),
    }
}

/// Sleep for `duration`, or forever without one.
#[cfg(fetchlet_engine)]
pub(crate) async fn sleep(duration: Option<Duration>) {
    match duration {
        Some(duration) => tokio::time::sleep(duration).await,
        None => std::future::pending().await,
    }
}

/// Sleep until `deadline`, or forever without one.
pub(crate) async fn sleep_until(deadline: Option<tokio::time::Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}
