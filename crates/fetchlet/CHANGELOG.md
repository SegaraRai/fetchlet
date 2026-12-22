# @fetchlet-crates/fetchlet

## 0.1.2

### Patch Changes

- On V8, `Limits::heap_bytes` and `V8Options::array_buffer_limit_bytes` now also bound resizable `ArrayBuffer`s and WebAssembly memory, which scripts could use to take memory far past the limit. Going past it fails the call with `LimitExceeded("engine heap")` and retires the instance. V8 allows the check only now and then, so an instance may briefly exceed the limit; use process isolation where memory needs a strict bound. With either limit set, growable `SharedArrayBuffer`s throw a `RangeError`.

- The QuickJS backend runs scripts that contain a raw NUL character, such as packages that ship one inside a template literal, instead of refusing them.

- A script on the V8 backend can no longer end the host process by creating an `ArrayBuffer` of 32 GiB or more on a host whose memory settings allow the allocation; it gets a `RangeError` instead.

## 0.1.1

## 0.1.0

### Minor Changes

- Initial release.
