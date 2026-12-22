mod policy;

#[cfg_attr(not(fetchlet_web), allow(dead_code))]
mod service;

pub use policy::{SocketAddress, SocketPolicy};
pub use service::{SecureTransport, SocketRequest, SocketService, SocketTransport, socket_fn};
