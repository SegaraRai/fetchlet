# @fetchlet-crates/fetchlet

## 0.3.0

## 0.2.0

### Minor Changes

- `fetchlet-http` answers requests that fail before or after JavaScript with statuses that name the side at fault:

  - An invalid response of the application, such as a status out of range or a body on a 204, gets 500 instead of 400. `fetchlet` reports it as `Error::InvalidResult` instead of `Error::InvalidRequest`.
  - Request headers over `Limits::header_bytes` get 431 instead of 500. `LimitKind` tells them apart from response headers, as `RequestHeaderBytes` and `ResponseHeaderBytes`.
  - `CONNECT`, `TRACE` and `TRACK` requests, which Fetch forbids, get 501 instead of 403.

  **Breaking:** Errors and limits are named after what they report. JavaScript sees the new names in `error.code`, such as `UNKNOWN_BINDING`:

  - `Error::PermissionDenied` is left to refusals of the host's policy, including operations it configures no service for. An unknown function, channel, named service or operation is `Error::UnknownBinding`, a method that Fetch forbids is `Error::UnsupportedMethod`, and a redirect under `redirect: "error"` is `Error::Transport`.
  - A redirect with an invalid or repeated `Location` is `Error::Transport` instead of `Error::InvalidRequest`.
  - `Error::InstanceUnavailable` is now `Error::InstanceRetired`.
  - Sending on a closed channel fails with `Error::ChannelClosed` instead of `Error::InvocationClosed`.
  - A missing system facility, such as the random source, is `Error::Unavailable` instead of `Error::Transport`.
  - `Limits::open_channels` is now `channel_opens`: it bounds the opens of an invocation, not the channels open at once.
  - `fetchlet_http::Error::Body` is now `Error::RequestBody`.

- **Breaking:** The callback of `HostServices::console` receives a `&ConsoleMessage` instead of a `ConsoleLevel` and a `&str`. `message.context()` is the trusted `Context` of the invocation that logged the message, such as its request ID. Replace `|level, message|` with `|message|`, and read `message.level()` and `message.text()`.

- **Breaking:** The low-level engine API is gone: the `Instance` trait, `FetchApp`, and the `QuickJs`, `Boa` and `V8` types with their constructors. It ran modules without deadlines, limits or host services. Use `App`: `App::builder(Backend::quickjs()).module(Module::new(source)).build()?`, then `call_json` and `fetch`.

- `WorkerOptions::queue_timeout` and `Server::queue_timeout` bound how long a call waits for an instance. Past it, the call fails with `Error::Overloaded`, which `fetchlet-http` answers with `503 Service Unavailable`, and `PoolState::queue_timeouts` counts it. The default stays unbounded.

  **Breaking:** `WorkerOptions` is `#[non_exhaustive]`: start from `WorkerOptions::new` and set the fields to change, instead of a struct literal.

- **Breaking:** `HostServices::env`, `process_env`, `service`, `channel` and `functions` return `Self` instead of a `Result`. A duplicate name or an invalid function method fails with `Error::Configuration` when the app is built or spawned. Remove the `?` after these calls, and wrap the value in `Ok` in `Server::host_services`.

- `WorkerOptions::observer` and `Server::observer` receive one `InvocationReport` when each call or request ends: what ran, its trusted `Context`, how long it waited and ran, the response status, and whether it completed, failed or was cancelled. Work left to `waitUntil` reports separately, including its rejections, which were discarded before.

- **Breaking:** `Error::JavaScript` holds a boxed `JsError` instead of a string: read the exception's `name`, `message`, `code` and `stack`, which are the same fields on every engine. Its text no longer includes the stack; `fetchlet_http::Server` logs the stack below the message.

  **Breaking:** Calling a name the module does not export fails with `Error::UnknownExport`, and a result that is not JSON, does not deserialize or is not a Fetch response with `Error::InvalidResult`. Both were `Error::JavaScript`.

- **Breaking:** `App::call` and `AppHandle::call` take the arguments as a tuple with one element per argument, such as `app.call("add", (20, 22))`, or `()` for none. Replace `call(name, &value)` with `call(name, (value,))`: an array passed without the tuple becomes one argument per element, and any other single value fails with `Error::InvalidRequest`. `Call::args` adds arguments to a `Call` the same way.

  **Breaking:** `Call::json`, `bytes`, `bytes_at` and `context` take and return `Call` by value, so that a call can be built in one expression. Chain them, or assign the result: `call = call.json(value)`.

- `Functions::typed` and `Functions::sync_typed` register functions from their deserialized arguments to a serializable result, such as `.typed("get", |(id,): (u64,)| async move { ... })`. `method` and `sync_method` remain for functions that need the `FunctionRequest`, or return byte arrays or channels. `FunctionRequest::args` reads `()` from an empty argument list.

- **Breaking:** `Error::LimitExceeded` holds the new enum `LimitKind` instead of a string: match `LimitKind::RequestBodyBytes` instead of `"request body bytes"`. Host services report bounds of their own as `LimitKind::Service("name")`. In `fetchlet-web`, it holds `fetchlet_web::LimitKind`.

  **Breaking:** `fetchlet::Error` and the error enums of `fetchlet-http` are `#[non_exhaustive]`: add a wildcard arm to matches on them.

## 0.1.2

### Patch Changes

- On V8, `Limits::heap_bytes` and `V8Options::array_buffer_limit_bytes` now also bound resizable `ArrayBuffer`s and WebAssembly memory, which scripts could use to take memory far past the limit. Going past it fails the call with `LimitExceeded("engine heap")` and retires the instance. V8 allows the check only now and then, so an instance may briefly exceed the limit; use process isolation where memory needs a strict bound. With either limit set, growable `SharedArrayBuffer`s throw a `RangeError`.

- The QuickJS backend runs scripts that contain a raw NUL character, such as packages that ship one inside a template literal, instead of refusing them.

- A script on the V8 backend can no longer end the host process by creating an `ArrayBuffer` of 32 GiB or more on a host whose memory settings allow the allocation; it gets a `RangeError` instead.

## 0.1.1

## 0.1.0

### Minor Changes

- Initial release.
