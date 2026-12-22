# Open work

Unresolved design and validation work: each item names a remaining limitation
and the evidence needed to resolve it. Supported behavior is documented on the
[website](https://fetchlet.roundtrip.dev/docs), and finished designs under
[research](README.md#planning-and-research). Remove an item when it is done.

## Future framework support

### Nitro 3 and h3 2

`fetchlet/nitro` is a Nitro 2 preset. Its runtime imports `toWebHandler` from
h3 and its declarations augment h3's event context, so the package declares
`h3` ^1.0.0 as an optional peer that shares the h3 instance nitropack 2 uses.
Nuxt 4.7.1 runs on nitropack 2, which `examples/nuxt-axum` verifies.

h3 2 belongs to Nitro 3 (`nitro` on npm, a release candidate since
October 2026), which no framework release depends on yet; SolidStart 2 and
TanStack Start use h3 2 without Nitro, and their adapters do not import h3.
[A Nitro 3 preset](research/nitro-3.md) records what changes: the `nitro`
package, `nitroApp.fetch`, the context on the Request as h3 2 reads it, and
the renamed bundler hook. Build it as `fetchlet/nitro3` against the release
candidate with an example built with `nitro/vite`, and publish it once
Nitro 3 is stable. Widen the `h3` peer to `^1.0.0 || ^2.0.0` only when both
presets are verified.

Sources: [shared Vite plugin](../packages/fetchlet/src/integrations/vite/server-environment.ts),
[exportedHandler](../packages/fetchlet/src/build/exported-handler.ts),
[artifact manifest](../crates/fetchlet-http/src/artifact.rs),
[Nitro runtime](../packages/fetchlet/src/integrations/nitro/runtime/nitro.ts),
[Nitro declarations](../packages/fetchlet/src/integrations/nitro/types.d.ts).

## Runtime

### Framework runtime needs beyond WinterTC

Framework servers and their common dependencies also expect APIs outside
the Minimum Common API. Each item needs a decision, an implementation or a
documented refusal, and a check in a framework example:

- Concurrent request context. Next.js, SvelteKit's `getRequestEvent`, Nuxt
  through unctx, SolidStart and TanStack Start keep the request in
  `AsyncLocalStorage`. `asyncContext: "propagated"` isolates concurrent
  `run` calls on V8 and Boa ([async context design](research/async-context.md)),
  but every framework adapter still builds with `"serialized"`, which shares
  the last started store (see
  [Asynchronous SvelteKit SSR](#asynchronous-sveltekit-ssr)). QuickJS has
  no async context slot, so `"serialized"` stays as the mode every engine
  runs until QuickJS gains one.
  - Wait for quickjs-ng to merge and release a way to carry a value through
    promise jobs ([issue #1919](https://github.com/quickjs-ng/quickjs/issues/1919),
    [pull request #1920](https://github.com/quickjs-ng/quickjs/pull/1920))
    and for an rquickjs release that includes it.
  - Once that rquickjs release is out, in one change: update rquickjs,
    implement the QuickJS slot over the new API with the engine tests and
    matrix check passing on QuickJS, switch every adapter to
    `"propagated"`, and remove `"serialized"`: the option value,
    `packages/node/src/async-hooks-serialized.ts`, its
    `@fetchlet/node/async-hooks/serialized` export, its tests and the
    documentation that describes it. Propagation then applies to every
    artifact, so the `asyncContext` option, its `fetchlet.json` field and
    the `node:async_hooks` stub for builds without it go too.
  - In the same change, verify the asynchronous SvelteKit example on every
    engine with an end-to-end check that two concurrent `getRequestEvent`
    readers each see their own request.
  - In the same change, measure the QuickJS slot with fetchlet-bench's
    `async-context` tool against the serialized implementation, as
    [measured on V8 and Boa](research/async-context.md#cost).

Intl coverage checks and legacy multi-byte encodings are tracked under
[Capability negotiation](#capability-negotiation) and
[Conformance](#conformance).

Deferred until an adapter or application needs them:

- The Cache API (`caches`), which some edge adapters use for ISR and fetch
  caching. It would map to a cache store configured in Rust, with an
  in-memory default, as an optional fetchlet-web API.

### Several connections per instance

An instance serves one held connection at a time. Serving several needs
async context on every engine to attribute host operations, budgets and
`Context` to each connection
([concurrent request context](#framework-runtime-needs-beyond-wintertc),
[design](research/host-channels.md#later-work)). Concurrent invocations
within one instance wait for the same.

### Capability negotiation

The polyfill catalog (`@fetchlet/web/gaps`) covers every Intl API FormatJS
implements. Following [capability negotiation](research/capability-negotiation.md),
add polyfills beyond Intl as applications need them, each with its tests on
every engine.

### Enforcement and isolation

- Boa stops JavaScript only at its next promise job or host call and has no
  heap limit, so there untrusted code needs
  [process isolation](research/process-isolation.md).
- On V8, some hot loops that allocate are stopped only with
  `V8Options::reliable_termination`, which is off by default. Report that
  gap to V8 with the loop as a reproduction
  ([the V8 termination gap](research/interrupts-and-heap-limits.md#the-v8-termination-gap)).
- For process isolation, take the measurements on Linux, run the isolation
  tests on macOS, then add the sandbox profiles and carry taken bytes in
  replies ([phases](research/process-isolation.md#implementation-phases)).

### Seeding QuickJS instances

QuickJS seeds `Math.random` and its property hash seed from the time in
microseconds, and quickjs-ng has no API to set them, so instances that a
[pool](research/instance-pools.md) builds at the same moment on two threads,
such as a replacement and a new instance, can share both. The spawn builds
its instances one after another for this reason. quickjs-ng
[pull request #1931](https://github.com/quickjs-ng/quickjs/pull/1931) seeds
both from operating system entropy and adds a `random_bytes` hook for
embedders. Once an rquickjs release includes it, update rquickjs and start
the spawn's instances together again.

### vinext 1.4.9 and `node:stream`

The server bundle of vinext 1.4.9 calls `require("stream")` while it
starts, and fetchlet answers that it is not available, so the vinext example
does not start. The workspace keeps vinext at 1.4.6. Provide `node:stream`
to CommonJS requires, or find what vinext needs it for, then lift the pin.

Sources: [vinext integration](../packages/fetchlet/src/integrations/vinext/index.ts).

### Waku example after the dependency update

Since the dependency update of December 2026, the Waku example answers its
page with a 500 error page whose digest is empty, on QuickJS and V8 alike.
The previous lockfile passes. Pinning waku, `@vitejs/plugin-rsc`, React,
Hono, Vite+, srvx, `@hono/node-server`, magic-string or
`@vitejs/plugin-react` back one at a time does not restore it, so bisect the
lockfile to find the package or combination, and fix the adapter or pin it.
Waku 1.0.0-rc.7 also stopped passing `notFoundHtml` to server entry
adapters, so `fetchlet/waku` leaves unmatched routes to Waku's handler.

Sources: [Waku adapter](../packages/fetchlet/src/integrations/waku/adapter.ts),
[Waku example](../examples/waku-axum).

### Boa with core-js-pure 3.52

With core-js-pure 3.52, Boa loops on the runtime matrix's
`boa/hono/jsx-escaping` request until it runs out of memory, and the Boa host
fails the checks after it; QuickJS and V8 pass. The workspace keeps
core-js-pure at 3.51. Find the polyfill that 3.52 changed and whether Boa or
the polyfill is at fault, then lift the pin.

Sources: [runtime matrix](../tools/matrix/runtime.ts).

### Post-quantum TLS for outbound connections

`fetchlet-net` verifies TLS servers with rustls' ring provider, which rustls
0.23.48 deprecates because ring has no post-quantum key exchange. The
connector and the TLS tests allow the deprecation for now. Move them to a
provider with hybrid post-quantum groups, such as aws-lc-rs, once its build
requirements are checked on every target the crates support.

Sources: [connector](../crates/fetchlet-net/src/network/connector.rs).

### zstd for outbound fetch

`HttpClient` asks for and decodes gzip, deflate and Brotli. Browsers also
accept `zstd`; adding it needs a pure Rust decoder, or a C dependency the
release builds accept, with output bounded per piece as the other codings
are.

### Moving JavaScript channels to Rust

Byte arrays cross both ways in calls and function bindings, and Rust lends
channels to both, but a channel JavaScript holds cannot move to Rust: not
as an argument of a `Functions` method, nor in the result of an exported
function. Both need the same relay in the handle table between
JavaScript's end and a new `ChannelEnd`, as
[the design](research/host-channels.md#values-beyond-json) describes, and
rules for sockets, whose ends also carry `startTls` and the end of writes,
and for an accepted upgrade. Until then a method can return a channel that
JavaScript writes to, and Rust can lend one to a call, which covers the
known uses. Add it when a binding needs to take over a channel JavaScript
opened, such as a WebSocket the handler accepted.

## Frameworks

### Development reload per framework

Two integrations are inconsistent under `vite build --watch`
([results](research/dev-loop.md#a-watch-build-and-artifact-reload)): vinext
writes the manifest before its frontend, and SvelteKit does not build new
routes. [Both need upstream changes](research/dev-loop.md#why-the-integrations-differ-under---watch).
Their examples' `dev` tasks run full builds until then.

### React Router

[React Router build modes](research/react-router-modes.md) records what
each needs. Split server bundles stay refused until an application needs
one App per bundle, and RSC mode needs a Vite plugin like `fetchlet/vinext`
once React Router stabilizes it.

### Asynchronous SvelteKit SSR

`rendering: "async"` runs Svelte's experimental async SSR with the
serialized `AsyncLocalStorage`. Concurrent `run` calls within one invocation
share the last started store. Building it with `asyncContext: "propagated"`
isolates them on V8 and Boa; see
[concurrent request context](#framework-runtime-needs-beyond-wintertc).

## Distribution

### Tauri

Installers built with `tauri build`, bundling the build directory as a
resource, and builds on macOS (WKWebView) and Linux (WebKitGTK) are not
verified. examples/sveltekit-axum-tauri also reads its configuration from a
file next to the binary; defaults compiled into the binary would make `mdw`
distributable alone.

### Engine memory

[Startup and memory](research/startup-and-memory.md) recommends limits from a
page per request on fresh instances. Measure the heap of a long-running
instance under varied pages before raising them.

## Conformance

Test262 host features, negative and module tests, writable, transform and
piping Streams, the no-cors header guard, legacy multi-byte encodings, and
fuzzing of JavaScript multipart and Body parsing are next
([conformance](conformance.md#next)).

## Website

The landing page has no animated diagram of the request flow yet.
