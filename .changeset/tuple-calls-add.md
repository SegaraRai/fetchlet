---
"@fetchlet-crates/fetchlet": minor
---

`App::call_args` and `AppHandle::call_args` call a function with several typed arguments and deserialize its result, such as `app.call_args("add", (20, 22))`. `Call::args` adds typed arguments to a `Call`.

**Breaking:** `Call::json`, `bytes`, `bytes_at` and `context` take and return `Call` by value, so that a call can be built in one expression. Chain them, or assign the result: `call = call.json(value)`.
