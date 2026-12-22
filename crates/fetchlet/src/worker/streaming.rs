use std::time::Instant;

use super::observation::Observation;
use super::runtime::finish;
use crate::app::OpenResponseBody;
use crate::bridge::Disconnect;
use crate::fetch::BodySender;
use crate::{App, Error};

/// Pump a JavaScript response body into a Rust body channel.
///
/// Production follows demand: the next chunk is pulled only after the channel
/// has room. Dropping the Rust body between pulls cancels the JavaScript
/// stream and keeps the instance; dropping it during a pull abandons that
/// evaluation and retires the instance, unless `disconnect` is given: then the
/// pull returns first, after the request's signal is aborted through it
/// ([`CancelledCalls::Finish`](crate::CancelledCalls::Finish)). The
/// invocation deadline covers the whole body, including time spent waiting
/// for the consumer.
///
/// `observation` ends with the body; a consumer that leaves drops it, which
/// reports the invocation as cancelled.
pub(super) async fn stream_response_body(
    app: &mut App,
    mut open: OpenResponseBody,
    sender: BodySender,
    disconnect: Option<Disconnect>,
    observation: Option<Observation>,
) {
    loop {
        let permit = tokio::select! {
            permit = sender.reserve() => Some(permit),
            () = sleep_until(open.deadline()) => None,
        };
        let Some(permit) = permit else {
            // The consumer stalled past the deadline with the queue full. The
            // instance is released now; the consumer receives DeadlineExceeded
            // after the chunks queued before it, or InvocationClosed if the
            // worker stops first.
            app.cancel_response_body(open).await;
            finish(observation, Some(&Error::DeadlineExceeded));
            let sender = sender.clone();
            tokio::spawn(async move {
                if let Ok(permit) = sender.reserve().await {
                    permit.send(Err(Error::DeadlineExceeded));
                }
            });
            return;
        };
        let Ok(permit) = permit else {
            app.cancel_response_body(open).await;
            return;
        };
        let pulled = if let Some(disconnect) = &disconnect {
            // A consumer that leaves meanwhile aborts the request's signal and
            // fails the next reservation, which cancels the stream.
            let pull = app.pull_response_body(open);
            tokio::pin!(pull);
            tokio::select! {
                pulled = &mut pull => pulled,
                () = sender.closed() => {
                    disconnect.signal();
                    pull.await
                }
            }
        } else {
            tokio::select! {
                pulled = app.pull_response_body(open) => pulled,
                () = sender.closed() => return,
            }
        };
        match pulled {
            Err(error) => {
                finish(observation, Some(&error));
                permit.send(Err(error));
                return;
            }
            Ok(pulled) => {
                let Some(next) = pulled.next else {
                    finish(observation, None);
                    permit.send(Ok((pulled.chunk, true)));
                    return;
                };
                permit.send(Ok((pulled.chunk, false)));
                open = next;
            }
        }
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
        None => std::future::pending().await,
    }
}
