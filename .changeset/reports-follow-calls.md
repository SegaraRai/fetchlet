---
"@fetchlet-crates/fetchlet": minor
"@fetchlet-crates/fetchlet-http": minor
---

`WorkerOptions::observer` and `Server::observer` receive one `InvocationReport` when each call or request ends: what ran, its trusted `Context`, how long it waited and ran, the response status, and whether it completed, failed or was cancelled. Work left to `waitUntil` reports separately, including its rejections, which were discarded before.

**Breaking:** `WorkerOptions` has the new field `observer`: start from `WorkerOptions::new` instead of a struct literal.
