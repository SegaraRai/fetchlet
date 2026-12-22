---
"@fetchlet-crates/fetchlet-http": minor
---

**Breaking:** `Server::worker` replaces every worker option, including those that `queue_capacity` and `instances` set before it. Call it first, then the methods that set one option.
