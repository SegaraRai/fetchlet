//! JavaScript functions and Fetch handlers hosted by Rust.

mod call;
mod config;
mod error;
mod execution;
mod fetch;
mod host;
mod js_error;
mod limit_kind;
mod placed;
mod reentry;
mod requirements;
mod wire;
mod worker;

#[cfg(feature = "operation-counts")]
mod diagnostics;
#[cfg(fetchlet_process)]
mod isolation;

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
mod app;
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
mod backend;
#[cfg(any(
    feature = "boa",
    feature = "quickjs",
    feature = "v8",
    feature = "fuzzing",
    test
))]
mod bridge;

pub use call::{Call, CallOutput};
pub use config::Limits;
pub use error::{Error, Result};
pub use execution::Instance;
pub use fetch::{Body, FetchApp, Request, Response};
pub use host::{
    ChannelEnd, ChannelEvent, ChannelFuture, ChannelRequest, ChannelService, CloseFrame,
    ConsoleLevel, ConsoleMessage, Context, FetchPolicy, FetchService, FetchTransport,
    FunctionError, FunctionFuture, FunctionRequest, FunctionResponse, Functions, HostServices,
    Message, OriginRouter, RequireHttp2, SecureTransport, ServerWebSocket, SocketAddress,
    SocketPolicy, SocketRequest, SocketService, SocketTransport, TransportFuture, WebSocketAccept,
    WebSocketFuture, WebSocketRequest, WebSocketService, WebSocketTransport, channel_fn, socket_fn,
    transport_fn, websocket_fn,
};
pub use http;
pub use js_error::JsError;
pub use limit_kind::LimitKind;
pub use requirements::Requirements;
pub use worker::{
    AppHandle, CancelledCalls, HeldConnection, Instances, InvocationObserver, InvocationOutcome,
    InvocationReport, InvocationTarget, PoolState, WorkerOptions,
};

#[cfg(all(feature = "fuzzing", fetchlet_process))]
#[doc(hidden)]
pub use isolation::fuzz_frames;
#[cfg(fetchlet_process)]
pub use isolation::{Isolation, ProcessOptions, Program, serve_if_child};

#[cfg(feature = "operation-counts")]
#[doc(hidden)]
pub use diagnostics::{OperationCount, start_operation_counts, take_operation_counts};

#[cfg(feature = "fuzzing")]
#[doc(hidden)]
pub use bridge::{
    BodyFeed, BridgeHarness, ChannelFeed, harness_channel_service, harness_socket_service,
    harness_websocket_service,
};

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub use app::{App, AppBuilder, Module};
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub use backend::Backend;
#[cfg(feature = "boa")]
pub use backend::{Boa, BoaOptions};
#[cfg(feature = "v8")]
pub use backend::{MIN_V8_HEAP_LIMIT_BYTES, V8, V8Options};
#[cfg(feature = "quickjs")]
pub use backend::{QuickJs, QuickJsOptions};
