mod body;
mod types;

pub use body::Body;
pub use types::{Request, Response};

#[cfg(fetchlet_web)]
pub(crate) use body::BodySender;
