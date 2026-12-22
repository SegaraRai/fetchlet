use std::any::Any;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot, watch};

use super::lifecycle::WorkerStatus;
use super::observation::{BackgroundObservation, Observation};
use super::protocol::{Command, Queued};
use super::streaming::stream_response_body;
use super::{CancelledCalls, PoolState, WorkerOptions};
use crate::app::Opened;
use crate::{App, AppBuilder, Body, Error, LimitKind, Response, Result};

/// The worker threads of one [`AppHandle`](super::AppHandle), each owning one
/// instance, and the queue they share.
pub(super) struct Pool {
    builder: AppBuilder,
    options: WorkerOptions,
    /// The shared queue. A worker holds the lock only while it waits for the
    /// next command, so commands go to whichever worker is free.
    receiver: tokio::sync::Mutex<mpsc::Receiver<Queued>>,
    shutdown: Arc<watch::Sender<bool>>,
    status: watch::Sender<WorkerStatus>,
    state: Mutex<Workers>,
}

#[derive(Default)]
struct Workers {
    /// Worker threads alive, including those still building their instance.
    workers: usize,
    /// Workers building their first instance.
    starting: usize,
    /// Workers building the replacement of a retired instance.
    rebuilding: usize,
    /// Workers waiting for a command.
    idle: usize,
    /// Idle workers above `min` that are exiting.
    retiring: usize,
    /// The first worker panic, reported as the pool's final state.
    failure: Option<String>,
    finished: bool,
    /// Totals since the spawn, for [`PoolState`].
    builds: u64,
    failed_builds: u64,
    build_time: Duration,
    replaced: u64,
    idle_retirements: u64,
}

impl Pool {
    /// Start the pool's `min` workers and wait until each has built its
    /// instance, so that a module that fails to initialize fails the spawn.
    pub async fn start(
        builder: AppBuilder,
        options: WorkerOptions,
        receiver: mpsc::Receiver<Queued>,
        shutdown: Arc<watch::Sender<bool>>,
        status: watch::Sender<WorkerStatus>,
    ) -> Result<Arc<Self>> {
        let instances = options.instances;
        if instances.min > instances.max {
            return Err(Error::Configuration(
                "worker instances: min exceeds max".into(),
            ));
        }
        if instances.max_held_connections >= instances.max.get()
            && instances.max_held_connections > 0
        {
            return Err(Error::Configuration(
                "worker instances: max_held_connections must be below max".into(),
            ));
        }
        if options
            .queue_timeout
            .is_some_and(|timeout| timeout.is_zero())
        {
            return Err(Error::Configuration(
                "worker options: queue_timeout must be positive".into(),
            ));
        }
        let pool = Arc::new(Self {
            builder,
            options,
            receiver: tokio::sync::Mutex::new(receiver),
            shutdown,
            status,
            state: Mutex::new(Workers::default()),
        });
        // One build at a time: QuickJS seeds Math.random and its hash seed
        // from the time in microseconds, so contexts created at the same
        // moment on two threads would share both.
        let mut result = Ok(());
        for _ in 0..instances.min.get() {
            pool.lock_state().reserve_worker();
            let initialized = match pool.start_worker() {
                Ok(initialized) => initialized,
                Err(error) => {
                    let mut state = pool.lock_state();
                    state.starting -= 1;
                    state.workers -= 1;
                    result = Err(error);
                    break;
                }
            };
            result = match initialized.await {
                Ok(outcome) => outcome,
                // The worker panicked while it built its instance.
                Err(_) => Err(Error::WorkerClosed),
            };
            if result.is_err() {
                break;
            }
        }
        if let Err(error) = result {
            // Workers that did start stop once the handle drops the sender.
            pool.shutdown.send_replace(true);
            return Err(error);
        }
        Ok(pool)
    }

    /// Start another worker when the queue holds more commands than idle and
    /// starting workers can take and the pool is below `max`.
    pub fn grow(self: &Arc<Self>, queued: usize) {
        let mut state = self.lock_state();
        if state.finished
            || *self.shutdown.borrow()
            || state.workers - state.retiring >= self.options.instances.max.get()
            || queued <= state.idle + state.starting
        {
            return;
        }
        state.reserve_worker();
        drop(state);
        // A worker that fails to build exits; the queue keeps its commands
        // for the others.
        if self.start_worker().is_err() {
            let mut state = self.lock_state();
            state.starting -= 1;
            state.workers -= 1;
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, Workers> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// The instance counts and totals of [`PoolState`]; the handle adds the
    /// queue and held connections.
    pub fn state(&self) -> PoolState {
        let state = self.lock_state();
        let instances = self.options.instances;
        let building = state.starting + state.rebuilding;
        PoolState {
            building,
            idle: state.idle,
            // A worker between two counts, such as one exiting after a
            // failed build, reads as busy for that moment.
            busy: state
                .workers
                .saturating_sub(building + state.idle + state.retiring),
            retiring: state.retiring,
            min: instances.min.get(),
            max: instances.max.get(),
            queue_capacity: self.options.queue_capacity.get(),
            max_held_connections: instances.max_held_connections,
            builds: state.builds,
            failed_builds: state.failed_builds,
            build_time: state.build_time,
            replaced: state.replaced,
            idle_retirements: state.idle_retirements,
            ..PoolState::default()
        }
    }

    /// Build an instance, counting it in the totals.
    fn build(&self) -> Result<App> {
        let started = Instant::now();
        let built = self.builder.clone().build();
        let mut state = self.lock_state();
        state.build_time += started.elapsed();
        match built {
            Ok(_) => state.builds += 1,
            Err(_) => state.failed_builds += 1,
        }
        built
    }

    /// Build the replacement of a retired instance while counted as
    /// rebuilding.
    fn rebuild(&self) -> Result<App> {
        self.lock_state().rebuilding += 1;
        let built = self.build();
        self.lock_state().rebuilding -= 1;
        built
    }

    /// Spawn a worker counted by [`Workers::reserve_worker`].
    fn start_worker(self: &Arc<Self>) -> Result<oneshot::Receiver<Result<()>>> {
        let (initialized, ready) = oneshot::channel();
        let mut thread = thread::Builder::new().name("fetchlet-app".into());
        if let Some(size) = self.options.stack_size_bytes {
            thread = thread.stack_size(size.get());
        }
        let pool = self.clone();
        thread
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| pool.run_worker(initialized)));
                let retired = match result {
                    Ok(retired) => retired,
                    Err(payload) => {
                        pool.fail(panic_message(payload));
                        false
                    }
                };
                pool.exit_worker(retired);
            })
            .map_err(|error| Error::WorkerFailed(error.to_string()))?;
        Ok(ready)
    }

    /// Returns whether the worker retired as idle.
    fn run_worker(self: &Arc<Self>, initialized: oneshot::Sender<Result<()>>) -> bool {
        let executor = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(executor) => executor,
            Err(error) => {
                self.lock_state().starting -= 1;
                let _ = initialized.send(Err(Error::WorkerFailed(error.to_string())));
                return false;
            }
        };
        let _entered = executor.enter();
        let built = self.build();
        self.lock_state().starting -= 1;
        let app = match built {
            Ok(app) => app,
            Err(error) => {
                let _ = initialized.send(Err(error));
                return false;
            }
        };
        let _ = initialized.send(Ok(()));
        executor.block_on(self.serve(app))
    }

    /// Take commands from the shared queue until it closes, or until this
    /// worker retires as idle, which it returns.
    async fn serve(self: &Arc<Self>, app: App) -> bool {
        let execution = Execution {
            response_body_queue: self.options.response_body_queue.get(),
            cancelled_calls: self.options.cancelled_calls,
        };
        let idle_timeout = self.options.instances.idle_timeout;
        let mut stopping = self.shutdown.subscribe();
        let mut draining = *stopping.borrow();
        if draining {
            // Shutdown began before this worker started: close the queue
            // itself, since it will not see the request as an event. A worker
            // holding the queue while it waits sees the request and lets go.
            self.receiver.lock().await.close();
        }
        let mut app = Some(app);
        loop {
            self.lock_state().idle += 1;
            let next = tokio::select! {
                command = async { self.receiver.lock().await.recv().await } => Next::Command(command),
                _ = stopping.wait_for(|requested| *requested), if !draining => Next::Shutdown,
                () = sleep(idle_timeout), if idle_timeout.is_some() => Next::Idle,
            };
            self.lock_state().idle -= 1;
            let Queued {
                command,
                ticket,
                observation,
            } = match next {
                Next::Shutdown => {
                    // Accepted commands still run; no new ones arrive.
                    self.receiver.lock().await.close();
                    draining = true;
                    continue;
                }
                Next::Idle => {
                    if self.retire_idle() {
                        return true;
                    }
                    continue;
                }
                Next::Command(None) => return false,
                Next::Command(Some(queued)) => queued,
            };
            if command.is_cancelled() || !ticket.start() {
                continue;
            }
            let observation = observation.start();
            let instance = match app.as_mut() {
                Some(instance) => instance,
                None => match self.rebuild() {
                    Ok(instance) => app.insert(instance),
                    Err(error) => {
                        finish(observation, Some(&error));
                        command.reject(error);
                        continue;
                    }
                },
            };
            let background = observation.as_ref().and_then(Observation::background);
            command
                .execute(instance, execution, stopping.clone(), observation)
                .await;
            // Background work runs after the reply, before the next command.
            finish_background(instance, background).await;
            // A retired instance is replaced now, while other workers serve
            // the queue, rather than when the next command arrives. A build
            // that fails is retried, and reported, by the next command.
            if !instance.is_reusable() {
                self.lock_state().replaced += 1;
                app = self.rebuild().ok();
            }
        }
    }

    /// Whether an idle worker above `min` may exit, reserving its exit so
    /// that workers timing out together leave `min` running.
    fn retire_idle(&self) -> bool {
        let mut state = self.lock_state();
        if state.workers - state.starting - state.retiring > self.options.instances.min.get() {
            state.retiring += 1;
            state.idle_retirements += 1;
            return true;
        }
        false
    }

    fn fail(&self, message: String) {
        self.lock_state().failure.get_or_insert(message);
        // The other workers finish what was accepted, then stop.
        self.shutdown.send_replace(true);
    }

    /// Count an exiting worker out. The last one closes the queue, so that
    /// commands left in it fail instead of waiting, and reports the final state.
    fn exit_worker(&self, retired: bool) {
        let mut state = self.lock_state();
        state.workers -= 1;
        if retired {
            state.retiring -= 1;
        }
        if state.workers > 0 || state.finished {
            return;
        }
        state.finished = true;
        let outcome = match state.failure.clone() {
            Some(message) => Err(message),
            None => Ok(()),
        };
        drop(state);
        if let Ok(mut receiver) = self.receiver.try_lock() {
            receiver.close();
            while receiver.try_recv().is_ok() {}
        }
        self.status.send_replace(WorkerStatus::Finished(outcome));
    }
}

impl Workers {
    fn reserve_worker(&mut self) {
        self.workers += 1;
        self.starting += 1;
    }
}

enum Next {
    Command(Option<Queued>),
    Shutdown,
    Idle,
}

async fn sleep(duration: Option<std::time::Duration>) {
    match duration {
        Some(duration) => tokio::time::sleep(duration).await,
        None => std::future::pending().await,
    }
}

/// How the worker runs each command.
#[derive(Clone, Copy)]
pub struct Execution {
    /// See [`WorkerOptions::response_body_queue`].
    pub response_body_queue: usize,
    pub cancelled_calls: CancelledCalls,
}

impl Command {
    pub fn is_cancelled(&self) -> bool {
        match self {
            Self::Call { reply, .. } => reply.is_closed(),
            Self::Fetch { reply, .. } => reply.is_closed(),
        }
    }

    pub fn reject(self, error: Error) {
        match self {
            Self::Call { reply, .. } => {
                let _ = reply.send(Err(error));
            }
            Self::Fetch { reply, .. } => {
                let _ = reply.send(Err(error));
            }
        }
    }

    /// Execute on the worker. A streaming Fetch response keeps the worker,
    /// and with it the instance, until its body finishes or is dropped; an
    /// accepted connection keeps them until it closes, or `stopping` asks
    /// it to close.
    pub async fn execute(
        self,
        app: &mut App,
        execution: Execution,
        stopping: watch::Receiver<bool>,
        mut observation: Option<Observation>,
    ) {
        let finish_cancelled = execution.cancelled_calls == CancelledCalls::Finish;
        match self {
            Self::Call { call, reply } => {
                complete(reply, app.call_with(call), finish_cancelled, observation).await;
            }
            Self::Fetch {
                request,
                context,
                mut reply,
            } => {
                let disconnect = app.disconnect();
                let head = if finish_cancelled {
                    // The handler sees its request's signal abort when the
                    // caller leaves, and the closed reply fails the send
                    // below, which cancels an open body.
                    let head = app.fetch_head(*request, context, Some(disconnect.clone()), true);
                    tokio::pin!(head);
                    tokio::select! {
                        head = &mut head => head,
                        () = reply.closed() => {
                            disconnect.signal();
                            head.await
                        }
                    }
                } else {
                    tokio::select! {
                        head = app.fetch_head(*request, context, None, true) => head,
                        () = reply.closed() => return,
                    }
                };
                let (response, open) = match head {
                    Ok(head) => head,
                    Err(error) => {
                        settle(observation, &reply, Some(&error));
                        let _ = reply.send(Err(error));
                        return;
                    }
                };
                if let Some(observation) = &mut observation {
                    observation.head(response.status());
                }
                let open = match open {
                    None => {
                        settle(observation, &reply, None);
                        let _ = reply.send(Ok(response));
                        return;
                    }
                    Some(Opened::Body(open)) => open,
                    Some(Opened::Connection(open)) => {
                        // A caller that left drops the response and with it
                        // Rust's end, which closes the connection at once.
                        let left = reply.send(Ok(response)).is_err();
                        let held = app
                            .hold_connection(open, shutdown_requested(stopping))
                            .await;
                        if !left {
                            finish(observation, held.as_ref().err());
                        }
                        return;
                    }
                };
                let (parts, body) = response.into_parts();
                let prefix = match body
                    .collect_within(None, LimitKind::ResponseBodyBytes)
                    .await
                {
                    Ok(prefix) => prefix,
                    Err(error) => {
                        app.cancel_response_body(open).await;
                        settle(observation, &reply, Some(&error));
                        let _ = reply.send(Err(error));
                        return;
                    }
                };
                let (sender, body) = Body::channel(prefix, execution.response_body_queue);
                if reply.send(Ok(Response::from_parts(parts, body))).is_err() {
                    app.cancel_response_body(open).await;
                    return;
                }
                stream_response_body(
                    app,
                    open,
                    sender,
                    finish_cancelled.then_some(disconnect),
                    observation,
                )
                .await;
            }
        }
    }
}

/// Report how an invocation ended, if it is observed: completed without a
/// `failure`.
pub(super) fn finish(observation: Option<Observation>, failure: Option<&Error>) {
    if let Some(observation) = observation {
        observation.finish(failure);
    }
}

/// As [`finish`], before `reply` is sent. A caller that left cancelled the
/// invocation, whichever way it ended.
fn settle<R>(
    observation: Option<Observation>,
    reply: &oneshot::Sender<R>,
    failure: Option<&Error>,
) {
    // Otherwise the dropped observation reports `Cancelled`.
    if !reply.is_closed() {
        finish(observation, failure);
    }
}

/// Run the background work of the command that ended, and report it if there
/// was any that ran or rejected.
async fn finish_background(app: &mut App, background: Option<BackgroundObservation>) {
    let ran = app.has_background();
    // Started now, so that a panic while the work runs is reported.
    let (mut running, mut settled) = (None, background);
    if ran {
        running = settled.take().map(BackgroundObservation::start);
    }
    let result = app.finish_background().await;
    let rejection = app.take_background_failure();
    let failure = result.err().or(rejection);
    // Tasks that rejected before the result or body ended leave nothing to
    // run, but still report.
    if failure.is_some() {
        running = running.or_else(|| settled.map(BackgroundObservation::start));
    }
    finish(running, failure.as_ref());
}

/// Completes once shutdown is requested.
async fn shutdown_requested(mut stopping: watch::Receiver<bool>) {
    if stopping.wait_for(|requested| *requested).await.is_err() {
        // The pool keeps the sender while any worker runs.
        std::future::pending::<()>().await;
    }
}

async fn complete<T>(
    mut reply: oneshot::Sender<Result<T>>,
    execution: impl Future<Output = Result<T>>,
    finish: bool,
    observation: Option<Observation>,
) {
    if finish {
        let result = execution.await;
        settle(observation, &reply, result.as_ref().err());
        let _ = reply.send(result);
        return;
    }
    tokio::select! {
        result = execution => {
            settle(observation, &reply, result.as_ref().err());
            let _ = reply.send(result);
        }
        () = reply.closed() => {}
    }
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_owned();
    }
    "Rust worker panicked".into()
}
