---
"@fetchlet-crates/fetchlet": minor
"@fetchlet-crates/fetchlet-http": minor
---

`fetchlet-http` answers requests that fail before or after JavaScript with statuses that name the side at fault:

- An invalid response of the application, such as a status out of range or a body on a 204, gets 500 instead of 400. `fetchlet` reports it as `Error::InvalidResult` instead of `Error::InvalidRequest`.
- Request headers over `Limits::header_bytes` get 431 instead of 500. `LimitKind` tells them apart from response headers, as `RequestHeaderBytes` and `ResponseHeaderBytes`.
- `CONNECT`, `TRACE` and `TRACK` requests, which Fetch forbids, get 501 instead of 403.

**Breaking:** Errors and limits are named after what they report. JavaScript sees the new names in `error.code`, such as `UNKNOWN_BINDING`:

- `Error::PermissionDenied` is left to refusals of the host's policy, including operations it configures no service for. An unknown function, channel, named service or operation is `Error::UnknownBinding`, a method that Fetch forbids is `Error::UnsupportedMethod`, and a redirect under `redirect: "error"` is `Error::Transport`.
- A redirect with an invalid or repeated `Location` is `Error::Transport` instead of `Error::InvalidRequest`.
- `Error::InstanceUnavailable` is now `Error::InstanceRetired`.
- Sending on a closed channel fails with `Error::ChannelClosed` instead of `Error::InvocationClosed`.
- A missing system facility, such as the random source, is `Error::Unavailable` instead of `Error::Transport`.
- `Limits::open_channels` and `LimitKind::OpenChannels` are now `channel_opens` and `ChannelOpens`: they bound the opens of an invocation, not the channels open at once.
- `fetchlet_http::Error::Body` is now `Error::RequestBody`.
