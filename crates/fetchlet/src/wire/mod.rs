#[cfg(any(fetchlet_web, test))]
mod byte_store;
mod codec;

pub(crate) use codec::{normalize_fetch_method, validate_headers};

#[cfg(test)]
pub(crate) use byte_store::InlineBytes;
#[cfg(any(fetchlet_web, test))]
pub(crate) use byte_store::{BodyTransfer, BridgeBytes, ByteStore, WireBytes};
#[cfg(fetchlet_process)]
pub(crate) use byte_store::{GUEST_HANDLES_END, GUEST_HANDLES_START};
#[cfg(any(fetchlet_web, test))]
pub(crate) use codec::{WireRequest, WireResponse};

#[cfg(test)]
mod tests;
