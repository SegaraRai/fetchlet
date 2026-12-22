---
"@fetchlet-crates/fetchlet": minor
"@fetchlet-crates/fetchlet-http": minor
---

`WorkerOptions::queue_timeout` and `Server::queue_timeout` bound how long a call waits for an instance. Past it, the call fails with `Error::Overloaded`, which `fetchlet-http` answers with `503 Service Unavailable`, and `PoolState::queue_timeouts` counts it. The default stays unbounded.

**Breaking:** `WorkerOptions` is `#[non_exhaustive]`: start from `WorkerOptions::new` and set the fields to change, instead of a struct literal.
