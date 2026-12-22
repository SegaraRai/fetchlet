// JavaScript's end of a channel lives in the bridge, which only an engine,
// the fuzzing harness and the unit tests compile.

mod message;
mod service;

#[cfg_attr(not(any(fetchlet_web, test)), allow(dead_code))]
mod end;
#[cfg_attr(not(fetchlet_engine), allow(dead_code))]
mod upgrade;

pub use end::{ChannelEnd, ChannelEvent};
pub use message::{CloseFrame, Message};
pub use service::{ChannelFuture, ChannelRequest, ChannelService, channel_fn};
pub use upgrade::ServerWebSocket;

#[cfg(any(fetchlet_web, test))]
pub(crate) use end::Refused;
pub(crate) use end::{GuestEnd, pair};
