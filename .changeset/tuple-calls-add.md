---
"@fetchlet-crates/fetchlet": minor
---

**Breaking:** `App::call` and `AppHandle::call` take the arguments as a tuple with one element per argument, such as `app.call("add", (20, 22))`, or `()` for none. Replace `call(name, &value)` with `call(name, (value,))`: an array passed without the tuple becomes one argument per element, and any other single value fails with `Error::InvalidRequest`. `Call::args` adds arguments to a `Call` the same way.

**Breaking:** `Call::json`, `bytes`, `bytes_at` and `context` take and return `Call` by value, so that a call can be built in one expression. Chain them, or assign the result: `call = call.json(value)`.
