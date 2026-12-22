---
"@fetchlet-crates/fetchlet": patch
---

On V8, `Limits::heap_bytes` and `V8Options::array_buffer_limit_bytes` now also bound resizable `ArrayBuffer`s and WebAssembly memory, which scripts could use to take memory far past the limit. Going past it fails the call with `LimitExceeded("engine heap")` and retires the instance. V8 allows the check only now and then, so an instance may briefly exceed the limit; use process isolation where memory needs a strict bound. With either limit set, growable `SharedArrayBuffer`s throw a `RangeError`.
