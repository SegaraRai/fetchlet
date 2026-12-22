#![cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]

//! The reports of `WorkerOptions::observer`: one for each invocation,
//! whichever way it ends.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use tokio::sync::mpsc;

use fetchlet::{
    App, AppHandle, Backend, Body, Call, CancelledCalls, Context, Error, FetchPolicy, FetchService,
    HostServices, InvocationOutcome, InvocationReport, InvocationTarget, Limits, Module, Request,
    Response, WorkerOptions, http, transport_fn,
};

const FUNCTIONS: &str = include_str!("fixtures/handle.js");

const STREAMING: &str = include_str!("fixtures/streaming.js");

const PATIENCE: Duration = Duration::from_secs(5);

fn backends() -> Vec<Backend> {
    vec![
        #[cfg(feature = "quickjs")]
        Backend::quickjs(),
        #[cfg(feature = "boa")]
        Backend::boa(),
        #[cfg(feature = "v8")]
        Backend::v8(),
    ]
}

#[derive(Clone, Debug, PartialEq)]
struct RequestId(u32);

/// What a test keeps of a report.
#[derive(Debug)]
struct Seen {
    target: String,
    outcome: String,
    status: Option<u16>,
    id: Option<RequestId>,
    started_at: SystemTime,
    queued: Duration,
    head: Option<Duration>,
    total: Duration,
}

fn target(target: InvocationTarget<'_>) -> String {
    match target {
        InvocationTarget::Call { export } => export.to_owned(),
        InvocationTarget::Fetch { method, uri } => format!("{method} {uri}"),
        InvocationTarget::Background(origin) => format!("background of {}", self::target(*origin)),
        other => panic!("unexpected {other:?}"),
    }
}

impl Seen {
    fn new(report: &InvocationReport<'_>) -> Self {
        Self {
            target: target(report.target()),
            outcome: match report.outcome() {
                InvocationOutcome::Completed => "completed".into(),
                InvocationOutcome::Cancelled => "cancelled".into(),
                InvocationOutcome::Failed(error) => error.to_string(),
                other => panic!("unexpected {other:?}"),
            },
            status: report.status().map(|status| status.as_u16()),
            id: report.context().get().cloned(),
            started_at: report.started_at(),
            queued: report.queued(),
            head: report.head(),
            total: report.total(),
        }
    }
}

struct Observed {
    handle: AppHandle,
    reports: mpsc::UnboundedReceiver<Seen>,
}

impl Observed {
    async fn spawn(
        backend: Backend,
        source: &'static str,
        limits: Limits,
        services: HostServices,
        configure: impl FnOnce(&mut WorkerOptions),
    ) -> fetchlet::Result<Self> {
        let (sender, reports) = mpsc::unbounded_channel();
        let mut options =
            WorkerOptions::new(NonZeroUsize::new(4).unwrap()).observer(move |report| {
                let _ = sender.send(Seen::new(report));
            });
        configure(&mut options);
        let handle = App::builder(backend)
            .module(Module::new(source))
            .limits(limits)
            .host_services(services)
            .spawn(options)
            .await?;
        Ok(Self { handle, reports })
    }

    async fn next(&mut self) -> Seen {
        tokio::time::timeout(PATIENCE, self.reports.recv())
            .await
            .expect("a report arrives")
            .expect("the observer lives")
    }

    /// Stop the pool; nothing may have reported beyond what the test read.
    async fn finish(mut self) -> fetchlet::Result<()> {
        self.handle.shutdown().await?;
        if let Ok(extra) = self.reports.try_recv() {
            panic!("unexpected report {extra:?}");
        }
        Ok(())
    }
}

fn limits() -> Limits {
    Limits {
        timeout: Some(PATIENCE),
        background_timeout: Some(PATIENCE),
        ..Limits::default()
    }
}

fn get(path: &str) -> Request {
    http::Request::builder()
        .uri(format!("https://stream.test{path}"))
        .extension(Context::new().with(RequestId(7)))
        .body(Body::empty())
        .unwrap()
}

/// A `SIGNAL` service that tells the test when a call runs.
fn signal() -> anyhow::Result<(HostServices, mpsc::UnboundedReceiver<()>)> {
    let (started, receive) = mpsc::unbounded_channel();
    let service = FetchService::new(
        transport_fn(move |_| {
            let started = started.clone();
            async move {
                let _ = started.send(());
                Ok(Response::new(Body::empty()))
            }
        }),
        FetchPolicy::deny_all().allow_origin("https://signal.test")?,
    );
    Ok((HostServices::new().service("SIGNAL", service), receive))
}

#[tokio::test(flavor = "current_thread")]
async fn calls_report_their_result_and_context() -> anyhow::Result<()> {
    for backend in backends() {
        let mut app =
            Observed::spawn(backend, FUNCTIONS, limits(), HostServices::new(), |_| {}).await?;
        let before = SystemTime::now();
        app.handle
            .call_with(
                Call::new("add")
                    .args((20, 22))?
                    .context(Context::new().with(RequestId(1))),
            )
            .await?;
        // The report precedes the result.
        let seen = app.reports.try_recv()?;
        assert_eq!((&*seen.target, &*seen.outcome), ("add", "completed"));
        assert_eq!(seen.id, Some(RequestId(1)));
        assert_eq!((seen.status, seen.head), (None, None));
        assert!(seen.queued <= seen.total);
        assert!(seen.started_at >= before && seen.started_at <= SystemTime::now());

        let error = app.handle.call_json("fail", &[]).await.unwrap_err();
        let seen = app.next().await;
        assert_eq!(
            (seen.target, seen.outcome),
            ("fail".into(), error.to_string())
        );
        assert_eq!(seen.id, None);

        app.handle.shutdown().await?;
        let error = app.handle.call_json("add", &[]).await.unwrap_err();
        assert!(matches!(error, Error::WorkerClosed));
        let seen = app.next().await;
        assert_eq!(seen.outcome, error.to_string());
        // No instance took it.
        assert_eq!(seen.queued, seen.total);
        app.finish().await?;
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn a_response_reports_when_its_body_ends() -> anyhow::Result<()> {
    for backend in backends() {
        let mut app =
            Observed::spawn(backend, STREAMING, limits(), HostServices::new(), |_| {}).await?;
        let url = "/ticks?count=3&wait=20";
        let response = app.handle.fetch(get(url)).await?;
        assert!(app.reports.try_recv().is_err(), "the body is still open");
        response.into_body().collect(1024).await?;
        let seen = app.next().await;
        assert_eq!(seen.target, format!("GET https://stream.test{url}"));
        assert_eq!((&*seen.outcome, seen.status), ("completed", Some(200)));
        assert_eq!(seen.id, Some(RequestId(7)));
        assert!(seen.queued <= seen.head.unwrap());
        assert!(seen.head.unwrap() < seen.total);

        // A client that leaves during the body.
        let response = app.handle.fetch(get("/ticks?count=1000&wait=5")).await?;
        drop(response);
        let seen = app.next().await;
        assert_eq!((&*seen.outcome, seen.status), ("cancelled", Some(200)));
        app.finish().await?;
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn calls_whose_caller_leaves_report_once() -> anyhow::Result<()> {
    for cancelled_calls in [CancelledCalls::Retire, CancelledCalls::Finish] {
        for backend in backends() {
            let (services, mut started) = signal()?;
            let limits = Limits {
                timeout: Some(Duration::from_millis(500)),
                ..limits()
            };
            let mut app = Observed::spawn(backend, FUNCTIONS, limits, services, |options| {
                options.cancelled_calls = cancelled_calls;
            })
            .await?;
            let handle = app.handle.clone();
            let running = tokio::spawn(async move { handle.call_json("never", &[]).await });
            tokio::time::timeout(PATIENCE, started.recv())
                .await?
                .unwrap();

            // A call still in the queue reports at once, while the instance
            // runs the other.
            let handle = app.handle.clone();
            let queued =
                tokio::time::timeout(Duration::from_millis(20), handle.call_json("sequence", &[]));
            assert!(queued.await.is_err());
            let seen = app.reports.try_recv()?;
            assert_eq!((&*seen.target, &*seen.outcome), ("sequence", "cancelled"));
            assert_eq!(seen.queued, seen.total);

            running.abort();
            let seen = app.next().await;
            assert_eq!((&*seen.target, &*seen.outcome), ("never", "cancelled"));
            app.finish().await?;
        }
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn deadlines_and_queue_timeouts_report_their_error() -> anyhow::Result<()> {
    for backend in backends() {
        let (services, mut started) = signal()?;
        let limits = Limits {
            timeout: Some(Duration::from_millis(500)),
            ..limits()
        };
        let mut app = Observed::spawn(backend, FUNCTIONS, limits, services, |options| {
            options.queue_timeout = Some(Duration::from_millis(50));
        })
        .await?;
        let handle = app.handle.clone();
        let running = tokio::spawn(async move { handle.call_json("never", &[]).await });
        tokio::time::timeout(PATIENCE, started.recv())
            .await?
            .unwrap();
        assert!(matches!(
            app.handle.call_json("sequence", &[]).await,
            Err(Error::Overloaded)
        ));
        let seen = app.next().await;
        assert_eq!(seen.outcome, Error::Overloaded.to_string());
        assert!(seen.total >= Duration::from_millis(50));

        assert!(matches!(running.await?, Err(Error::DeadlineExceeded)));
        let seen = app.next().await;
        assert_eq!(seen.outcome, Error::DeadlineExceeded.to_string());
        assert!(seen.total - seen.queued >= Duration::from_millis(400));
        app.finish().await?;
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn background_work_reports_after_its_request() -> anyhow::Result<()> {
    for backend in backends() {
        let limits = Limits {
            background_timeout: Some(Duration::from_millis(200)),
            ..limits()
        };
        let mut app =
            Observed::spawn(backend, STREAMING, limits, HostServices::new(), |_| {}).await?;
        for (path, outcome) in [
            ("/background?wait=20", "completed"),
            // One task rejects, the other fulfills.
            (
                "/background-rejected",
                "JavaScript execution failed: Error: ignored",
            ),
            // The rejection settles before the response, so nothing is left to run.
            (
                "/background-only-rejected",
                "JavaScript execution failed: Error: early",
            ),
            // A reason that throws when it is read.
            (
                "/background-hostile",
                "JavaScript execution failed: an exception that does not convert to a string",
            ),
            ("/background-forever", "invocation deadline exceeded"),
        ] {
            app.handle.fetch(get(path)).await?;
            let request = app.next().await;
            assert_eq!(request.outcome, "completed", "{path}");
            let background = app.next().await;
            assert_eq!(
                background.target,
                format!("background of {}", request.target)
            );
            assert_eq!(background.outcome, outcome, "{path}");
            assert_eq!(background.id, Some(RequestId(7)));
            assert_eq!(background.queued, Duration::ZERO);
            assert_eq!((background.status, background.head), (None, None));
        }
        app.finish().await?;
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn a_rejection_over_the_message_budget_still_settles() -> anyhow::Result<()> {
    for backend in backends() {
        let limits = Limits {
            bridge_message_bytes: Some(4096),
            ..limits()
        };
        let mut app =
            Observed::spawn(backend, STREAMING, limits, HostServices::new(), |_| {}).await?;
        app.handle.fetch(get("/background-large-rejection")).await?;
        app.next().await;
        let seen = app.next().await;
        assert!(seen.outcome.contains("cannot be reported"), "{seen:?}");
        // The task settled, so the instance serves on.
        assert_eq!(app.handle.pool_state().replaced, 0);
        app.finish().await?;
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn a_panicking_observer_leaves_the_call_alone() -> anyhow::Result<()> {
    for backend in backends() {
        let count = Arc::new(AtomicUsize::new(0));
        let calls = count.clone();
        let handle = App::builder(backend)
            .module(Module::new(FUNCTIONS))
            .spawn(WorkerOptions::new(NonZeroUsize::MIN).observer(move |_| {
                calls.fetch_add(1, Ordering::Relaxed);
                panic!("an observer that panics");
            }))
            .await?;
        assert_eq!(handle.call_args::<_, i64>("add", (1, 2)).await?, 3);
        assert_eq!(handle.call_json("sequence", &[]).await?, 1);
        handle.shutdown().await?;
        assert_eq!(count.load(Ordering::Relaxed), 2);
    }
    Ok(())
}
