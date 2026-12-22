use bytes::Bytes;
use serde_json::Value;

use super::path::{self, Placed};
use crate::host::GuestEnd;
use crate::{ChannelEnd, Limits, Result};

/// The byte arrays and channels Rust places in one JSON value, each at a
/// position of its own, where the value holds `null`.
#[derive(Default)]
pub(crate) struct Resources {
    pub bytes: Placed<Bytes>,
    pub channels: Placed<GuestEnd>,
}

impl Resources {
    /// Clear the value at `pointer` in `root` for a resource, if no other
    /// holds it, and return its path.
    pub fn place(&self, root: &mut Value, pointer: &str) -> Result<Vec<String>> {
        let path = path::parse(pointer)?;
        if path::overlaps(self.byte_paths().chain(self.channel_paths()), &path) {
            return Err(path::invalid(
                "the pointer overlaps another byte array or channel",
            ));
        }
        if !path::clear(root, &path) {
            return Err(path::invalid("the pointer names no value"));
        }
        Ok(path)
    }

    /// Lend a channel at `path`, with the budgets of `limits`, and return
    /// Rust's end of it.
    pub fn lend(&mut self, path: Vec<String>, limits: &Limits) -> ChannelEnd {
        let (end, guest) = crate::host::pair(limits);
        self.channels.push((path, guest));
        end
    }

    pub fn byte_paths(&self) -> impl Iterator<Item = &[String]> {
        self.bytes.iter().map(|(path, _)| path.as_slice())
    }

    pub fn channel_paths(&self) -> impl Iterator<Item = &[String]> {
        self.channels.iter().map(|(path, _)| path.as_slice())
    }
}
