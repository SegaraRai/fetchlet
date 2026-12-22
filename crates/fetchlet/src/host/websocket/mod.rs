#[cfg_attr(not(fetchlet_web), allow(dead_code))]
mod service;

pub use service::{
    WebSocketAccept, WebSocketFuture, WebSocketRequest, WebSocketService, WebSocketTransport,
    websocket_fn,
};
