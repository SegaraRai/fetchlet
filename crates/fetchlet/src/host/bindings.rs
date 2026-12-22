use std::collections::BTreeMap;
use std::sync::Arc;

use super::FetchService;
use super::channel::ChannelService;
use super::console::{ConsoleMessage, ConsoleSink};
use super::function::Functions;
use super::socket::SocketService;
use super::websocket::WebSocketService;
use crate::{Error, Result};

/// Fixed bindings and services for one App. No process environment is inherited.
///
/// Env values, services, channels and functions share the names of `env`. A
/// name bound twice, or a [`Functions`] binding with an invalid method, fails
/// with `Configuration` when an App is built or spawned with these services.
#[derive(Clone, Default)]
pub struct HostServices {
    pub(crate) outbound: Option<FetchService>,
    pub(crate) services: BTreeMap<String, FetchService>,
    pub(crate) channels: BTreeMap<String, Arc<dyn ChannelService>>,
    pub(crate) sockets: Option<SocketService>,
    pub(crate) websockets: Option<WebSocketService>,
    pub(crate) env: BTreeMap<String, String>,
    pub(crate) process_env: BTreeMap<String, String>,
    pub(crate) functions: BTreeMap<String, Functions>,
    pub(crate) console: Option<ConsoleSink>,
    /// The first invalid binding, reported when an App is built.
    invalid: Option<String>,
}

impl HostServices {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn outbound(mut self, service: FetchService) -> Self {
        self.outbound = Some(service);
        self
    }

    pub fn service(mut self, name: impl Into<String>, service: FetchService) -> Self {
        let name = self.bind(name.into());
        self.services.insert(name, service);
        self
    }

    /// Serve `connect(address, options)` from `fetchlet/runtime`: each
    /// connection the service's policy allows opens through its transport,
    /// as a channel of the invocation. Without a socket service, `connect`
    /// fails with `PermissionDenied`.
    pub fn sockets(mut self, service: SocketService) -> Self {
        self.sockets = Some(service);
        self
    }

    /// Serve the global `WebSocket` of the Web API profile: each connection
    /// to an origin the service's policy allows opens through its
    /// transport, as a channel of the invocation. Without a WebSocket
    /// service, a `WebSocket` fails as a refused connection.
    pub fn websockets(mut self, service: WebSocketService) -> Self {
        self.websockets = Some(service);
        self
    }

    /// Bind a channel service under `name` in `env`. JavaScript opens a
    /// channel with `env.NAME.connect(options)`; the channel belongs to that
    /// invocation and closes when it ends.
    pub fn channel(mut self, name: impl Into<String>, service: impl ChannelService) -> Self {
        let name = self.bind(name.into());
        self.channels.insert(name, Arc::new(service));
        self
    }

    /// Bind Rust functions under `name` in `env`. JavaScript calls each
    /// method as `env.NAME.method(...args)`; see [`Functions`] for how
    /// arguments, results and errors cross. A method cannot be named
    /// `then` or added twice.
    pub fn functions(mut self, name: impl Into<String>, functions: Functions) -> Self {
        let name = self.bind(name.into());
        if let Err(message) = functions.validate() {
            self.invalid
                .get_or_insert_with(|| format!("binding {name}: {message}"));
        }
        self.functions.insert(name, functions);
        self
    }

    /// `name`, recorded as invalid if a binding has it already.
    fn bind(&mut self, name: String) -> String {
        let bound = self.services.contains_key(&name)
            || self.env.contains_key(&name)
            || self.channels.contains_key(&name)
            || self.functions.contains_key(&name);
        if bound {
            self.invalid
                .get_or_insert_with(|| format!("duplicate binding {name}"));
        }
        name
    }

    /// Fail with the first invalid binding.
    #[cfg_attr(
        not(any(feature = "boa", feature = "quickjs", feature = "v8", test)),
        allow(dead_code, reason = "only an App checks its bindings")
    )]
    pub(crate) fn validate(&self) -> Result<()> {
        match &self.invalid {
            Some(message) => Err(Error::Configuration(message.clone())),
            None => Ok(()),
        }
    }

    /// Sends `console.debug`, `log`, `info`, `warn` and `error` of the App's
    /// JavaScript to `sink`, each with the trusted `Context` of the invocation
    /// that logged it. Without a sink, console output is discarded.
    /// Each message is one bridge message, so `Limits::bridge_message_bytes`
    /// bounds its size; a longer message arrives as a notice that it was dropped.
    ///
    /// The sink runs on the thread that runs the JavaScript, so hand
    /// messages on rather than block in it.
    pub fn console(mut self, sink: impl Fn(&ConsoleMessage<'_>) + Send + Sync + 'static) -> Self {
        self.console = Some(ConsoleSink::new(sink));
        self
    }

    pub fn env(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = self.bind(name.into());
        let value = value.into();
        self.env.insert(name, value);
        self
    }

    /// Bind a string value in `fetchlet.env` and also expose it on Node's
    /// `process.env`. Use this opt-in method for third-party libraries that
    /// read `process.env.KEY` directly; ordinary [`env`](Self::env) bindings
    /// stay out of `process.env`.
    pub fn process_env(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = self.bind(name.into());
        let value = value.into();
        self.env.insert(name.clone(), value.clone());
        self.process_env.insert(name, value);
        self
    }
}
