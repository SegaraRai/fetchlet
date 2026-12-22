# Research: process isolation

fetchlet runs JavaScript in the embedder's process. Stopping JavaScript and
bounding its memory therefore depend on the engine
([interrupts and heap limits](interrupts-and-heap-limits.md)):

- Boa cannot stop JavaScript that never yields, and has no heap limit.
- V8 stops some allocating loops only with `reliable_termination`.
- A bug in any engine's native code, or an allocation larger than V8's
  unwinding headroom, takes the embedder's process with it.

`Requirements::preemption` and the Boa refusal of `Limits::heap_bytes` make
these gaps explicit at build time. They do not close them. This document
designs an isolation mode that runs each instance's engine in a child
process. The parent then enforces deadlines, cancellation and memory
budgets by killing the child or through OS limits, the same way on every
engine. Optionally, an OS sandbox removes the child's authority beyond its
connection to the parent.

Status: process isolation is implemented behind the `process` feature
([Implementation phases](#implementation-phases)), with the memory budget
on Windows, Linux and macOS, tested on Windows and Linux; on macOS it is
only compiled, since no macOS machine or CI runner is available. Next are
the measurements on Linux, the sandbox profiles and the remaining cost
reductions.

## Goals

- **Engine-independent enforcement.** The invocation deadline,
  `busy_timeout`, `startup_timeout`, a cancelled call and a memory budget
  stop an instance on Boa, QuickJS and V8 alike. Under isolation,
  `Requirements::preemption` is met on every engine.
- **Containment.** An engine crash, an abort or an out-of-memory error ends
  one instance, not the embedder. The pool replaces it, as it replaces a
  retired instance today.
- **No authority in the child.** Host services, policies, credentials,
  transports, bindings and `Functions` stay in the parent. A compromised
  engine can do only what the guest's host operations already allow.
- **The same API.** The Request → Response API, generic function calls,
  pools, streaming bodies, channels and background work behave as they do
  in-process. Isolation is one setting, independent of the engine choice.

Non-goals: isolating tenants from one another inside one pool (one app per
authority configuration remains the rule), and isolating the embedder from
its own host services.

## Where the boundary goes

There are two candidate cuts.

**Around the whole App, at the `AppHandle` command queue.** The child runs
the worker, the bridge and the host services. Host services are Rust
values the embedder built (closures, transports, routers), so the child
would have to rebuild them by running the embedder's own setup code. The
child would also hold the network and every credential, so a sandbox could
not take them away. This cut contains crashes but leaves the child's
authority equal to the parent's.

**Around the engine, at the bridge.** An engine reaches the host through a
narrow surface of `HostBridge`:

- `dispatch(operation, input) -> String`: every host operation, as a name
  and a JSON message;
- `put_guest_bytes` and `take_guest_bytes`: the invocation's byte store;
- `wake_signal`: the notification the engine waits on between host steps.

Everything else stays in the parent:

- the invocation lifecycle (`begin`, `open_body`, upgrades, channels,
  disconnects), which `App` calls;
- the deadlines;
- the wire encoding of requests and responses;
- response streaming.

The `Engine` enum's interface is just as small: `new`,
`evaluate(expression, deadline)`, `call_json` and `is_reusable`.

This design takes the second cut. The child holds an engine, the module
and a proxy of the bridge surface. The parent keeps `App`, `HostBridge` and
every service, and drives the child through a remote `Engine`. Under this
cut:

- host operations reach the same dispatcher, with the same checks and the
  same fuzzing, as they do in-process;
- the child needs no network and no file system, so a sandbox can remove
  them;
- pools, retirement and body streaming need no change, because they sit
  above `Engine`.

```text
parent process                                   child process
─────────────────────────────────────────────    ──────────────────────────
AppHandle → worker → App ─ Invocation             engine (Boa/QuickJS/V8)
                      │                             │ host functions
                      ▼                             ▼
                 Engine::Process ◀═══ frames ═══▶ GuestLink::Remote
                      │  evaluate / reply           dispatch, bytes, wake
                      ▼
                 HostBridge ─ HostServices
                 (policy, transports, Functions, byte store, tickets)
```

## Configuration

Isolation is an `AppBuilder` setting, not a `Backend` variant. The engine
choice (`Backend`) and where the engine runs are independent design
parameters:

```rust
App::builder(Backend::boa())
    .module(module)
    .isolation(Isolation::Process(
        ProcessOptions::new()
            .program(Program::CurrentExe)
            .memory_bytes(256 << 20)
            .kill_grace(Duration::from_millis(100)),
    ))
    .spawn(workers)
    .await?;
```

| Setting                        | Owner and rationale                                                                                                                                                                                                   |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Isolation::InProcess`         | The default; today's behavior                                                                                                                                                                                         |
| `ProcessOptions::program`      | The caller: `CurrentExe` re-runs the embedder's binary in child mode; `Path` names a separate executable built with the same engine features                                                                          |
| `ProcessOptions::memory_bytes` | Caller budget for the whole child (engine heap, code, stacks), bounded by a Job Object on Windows, `RLIMIT_DATA` on Linux, the parent sampling the physical footprint on macOS. Refused on other platforms            |
| `ProcessOptions::stack_bytes`  | Caller budget: the native stack of the child's engine thread, which engine stack limits must fit. Rust's default for spawned threads unless set; fetchlet-http's `Server` passes its worker stack                     |
| `ProcessOptions::kill_grace`   | Caller policy: how long past `busy_timeout` and `startup_timeout` the parent waits for the engine's own interrupt before it kills the child. The engine's interrupt keeps the error precise; the kill is the backstop |
| `ProcessOptions::sandbox`      | Phase 4. Caller policy: `None`, or an OS profile ([Sandboxing](#sandboxing))                                                                                                                                          |

`Limits` keeps its meaning: `heap_bytes` still maps to the engine's own
limit where the engine has one, and remains refused on Boa. `memory_bytes`
is the process budget that every engine can have. `Backend::preemption()`
and `static_unmet` take the isolation into account: the parent asks the
child to probe the module's requirements without preemption. Under
`Isolation::Process` the preemption requirement is met on every engine,
because the parent can always kill the child.

### Starting the child

With `Program::CurrentExe` the embedder calls
`fetchlet::serve_if_child()` first thing in `main`. When the process was
started as a fetchlet child (its first argument marks it), the call serves
the parent and never returns. The engine runs on a thread with Rust's
default stack size, as an in-process engine does, not on the main
thread. Otherwise it
returns at once. This keeps one binary to deploy, which a desktop app such
as the Tauri example needs. `Program::Path` suits deployments that ship a
dedicated, smaller engine executable. Test binaries use a `harness = false`
integration test whose `main` calls `serve_if_child` before running the
tests.

The child receives its configuration over the connection, not on the
command line:

- the `Backend` options (serializable behind the `process` feature);
- the module source and name;
- the requirements to probe;
- the `Limits` that the engine applies itself.

It builds the engine with a remote `GuestLink` and reports the probe
result, so `AppBuilder::build` fails the same way it does in-process.
Each instance of a pool has a child of its own.

## The connection

The connection uses the child's standard input and output, inherited
anonymous pipes on every platform. Nothing is named or listening, so the
sandbox can deny every other channel. Standard error carries the engine's
own diagnostics; the child inherits the parent's.

Frames carry a header and a payload: a one-byte kind and a four-byte
length. A reader never reserves more than the bytes that arrived. The
child has at most one request outstanding, so frames need no request id.
Payloads are JSON for operations and replies, and raw bytes for the byte
store (`crates/fetchlet/src/isolation/frame.rs`).

| Direction      | Frame                   | Meaning                                                                |
| -------------- | ----------------------- | ---------------------------------------------------------------------- |
| parent → child | `Init`                  | Backend options, module, requirements, engine limits                   |
| child → parent | `Ready` / `Failed`      | The probe result, or the build error                                   |
| parent → child | `Evaluate`, `Call`      | One evaluation, with its deadline for the engine's own interrupt       |
| child → parent | `Outcome`               | The value, an interrupt, or a JavaScript error; `reusable` flag        |
| child → parent | `Dispatch`              | A host operation; the engine thread blocks until the reply             |
| parent → child | `Reply`                 | The dispatcher's JSON reply                                            |
| child → parent | `PutBytes`, `TakeBytes` | The byte store, which lives in the parent's invocation                 |
| parent → child | `Wake`                  | The parent's `WakeSignal` fired: a transport, channel or body is ready |

The child runs a reader thread that routes replies to the waiting engine
call and turns `Wake` into a notification of its local `WakeSignal`, so the
engine's event loop waits as it does in-process. Host operations remain
synchronous for the engine; async work still goes through tickets and
`host.poll`.

Everything the child sends is untrusted, as guest input is today. The
parent decodes frames within the size bound and hands operations to the
same `HostBridge` that the bridge fuzzer already covers. A frame the parent
does not expect, or cannot read, ends the child, not the parent. The
`isolation_frames` fuzz target reads arbitrary bytes as frames and checks
that each frame read writes back to bytes that read to the same frame.

## Enforcement

- **Deadline and `busy_timeout`.** The parent arms the same timer it arms
  today. The child's engine gets the deadline too, so QuickJS and V8 stop
  with a precise `Interrupted`. At the deadline `App` drops the call, which
  kills the child at once, and reports `DeadlineExceeded`. When the child
  sends no frame for `busy_timeout` plus `kill_grace`, the parent kills it
  and reports `LimitExceeded(LimitKind::BusyTimeout)`. On Boa the kill is the
  only stop for code that never yields.
- **`startup_timeout`.** It works the same way around `Init` → `Ready`.
- **Cancellation.** Under `CancelledCalls::Retire`, dropping the call kills
  the child at once. Under `Finish`, the parent waits within the deadline,
  as today.
- **Memory.** The child is bounded to `memory_bytes`, and the parent
  reports `LimitExceeded(LimitKind::ProcessMemory)` and retires the instance:
  - Windows: a Job Object limits the committed memory; the parent reads
    its `JOB_OBJECT_MSG_PROCESS_MEMORY_LIMIT`.
  - Linux: the child sets `RLIMIT_DATA` on itself before it builds the
    engine. It bounds the heap, anonymous writable mappings and thread
    stacks, but not the address space an engine only reserves, which
    `RLIMIT_AS` would count and V8 could not start under. V8 on x64 still
    reserves its code range writable, so it starts under 768 MiB but not
    under 512 MiB. Rust's allocator and V8 report a failed allocation on
    standard error before they abort, which the parent reads; QuickJS
    throws "out of memory", which the child reports. A cgroup v2
    `memory.max` would also bound file-backed memory, but needs a
    delegated cgroup, which a process cannot count on.
  - macOS: the kernel enforces no per-process limit (`RLIMIT_DATA` and
    `RLIMIT_AS` are not applied to allocations), so the parent samples the
    child's physical footprint (`proc_pid_rusage`, `ri_phys_footprint`,
    the figure macOS reports and applies memory pressure by) every 10 ms
    and ends the child once it reaches the budget. The child can pass the
    budget by what it allocates within one interval. This path is
    compiled for `aarch64-apple-darwin` but has not run on macOS.

  The engine's own `heap_bytes` still stops the instance earlier with
  `LimitExceeded(LimitKind::HeapBytes)` where it applies.

- **Crashes.** Any other end of the child reports a new
  `Error::InstanceLost` with the exit status and the child's last line of
  standard error that is not part of a backtrace, and retires the
  instance. The parent passes the child's standard error on to its own.
  The pool builds a replacement as it does for any retirement.

Every stop retires the instance, as in-process stops do. A child is never
reused after a kill, so its state never needs repair.

## Sandboxing

The process boundary alone contains crashes and makes enforcement
engine-independent. A sandbox profile also removes the child's authority,
so native code run through an engine bug can reach only the connection to
the parent:

| Platform | Profile                                                                                                                                                           |
| -------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux    | New user and network namespaces with no interfaces, Landlock with no file access after start, seccomp-bpf allowing memory, threads, futex, time and the two pipes |
| Windows  | A Job Object with kill-on-close, one active process and UI restrictions, and an AppContainer or restricted low-integrity token with no capabilities               |
| macOS    | `sandbox_init` with a deny-default profile; the API is deprecated but still what Chromium uses                                                                    |

The engine loads everything it needs before the sandbox closes: V8's
snapshot and ICU data, and QuickJS and Boa's statically linked code. After
`Ready`, the child needs only memory, threads, clocks and its pipes. Tests
assert on each platform that the child can open neither a file nor a
socket.

## Costs

Each crossing of the connection costs a round trip: a host operation, an
evaluation the parent starts, or a transfer through the byte store. Two
tools in `tools/bench` measure what that adds
([its README](../../tools/bench/README.md#process-isolation)).

### Crossings per request

`host-operations` counts the crossings of each request to the bench
endpoints, after two unmeasured requests. It uses the artifacts of
`vp run bench` and fetchlet's hidden `operation-counts` feature. The counts
are the same on QuickJS, Boa and V8. Server-rendered pages make 9 to 33
crossings and carry 1.5 to 15 KB in all. The JSON endpoints make 3 to 30.

| Application    | Page | of them URL | JSON endpoint |
| -------------- | ---: | ----------: | ------------: |
| bare           |   10 |           3 |             4 |
| HonoX          |    9 |           2 |             3 |
| SvelteKit      |   13 |           5 |             5 |
| TanStack Start |   12 |           4 |             5 |
| SolidStart     |   15 |           8 |             5 |
| Nuxt           |   17 |           7 |             5 |
| Waku           |   21 |           6 |            11 |
| Astro          |   23 |          13 |             8 |
| Qwik City      |   28 |          15 |             7 |
| React Router   |   32 |          24 |            18 |
| vinext         |   33 |          20 |            29 |

Each page makes five crossings that need the parent:

- the evaluation;
- one `bytes.put` and one `bytes.take`;
- `fetch.start` and `host.poll` for the call to the RUST service.

Everything else carries no authority:

- `url.parse` and `url.set`, which are most of the rest;
- `clock`, `crypto.random` and `fetch.limits`;
- `invocation.disconnected`, which the parent can push to the child
  instead of being asked.

No page waited on a wake: the service answers within the poll.

### Round trips and process starts

`ipc` measured on Windows 11 with a 16-thread desktop CPU, in a release
build:

| Frame, request → reply | Blocking parent, p50 / p99 | tokio parent, p50 / p99 |
| ---------------------- | -------------------------: | ----------------------: |
| 64 B → 64 B            |             13.1 / 34.4 µs |          27.2 / 69.0 µs |
| 256 B → 1 KiB          |             12.8 / 34.2 µs |          26.4 / 57.1 µs |
| 64 B → 16 KiB          |             15.4 / 36.3 µs |          29.6 / 56.6 µs |
| 64 KiB → 64 B          |             35.5 / 49.8 µs |         42.1 / 105.5 µs |

Starting a child and reading its first byte takes:

- 4.3 ms at p50 for a 0.8 MB binary;
- 7.3 ms at p50 for the 69 MB `host-operations` binary, which links all
  three engines as an embedder's binary would.

Against the 25 to 140 ms an engine needs to start
([startup and memory](startup-and-memory.md)), the process start is
small. Linux remains to be measured.

### What it adds to a page

Alone, a page takes 0.35 to 2.98 ms at p50 on V8, and more on QuickJS and
Boa ([startup and memory](startup-and-memory.md#latency)). If every
crossing goes to the parent, the round trips add 0.12 to 0.43 ms per page
with a blocking parent, or 0.24 to 0.89 ms with tokio's pipes. That is
10 to 38 % of the page on V8, and up to 80 % with tokio. If the child
serves the crossings that carry no authority itself, five remain on every
page. They add 0.07 ms with a blocking parent and 0.14 ms with tokio:

- 2 to 10 % on V8 for the framework pages;
- 16 to 19 % for the smallest pages, bare and HonoX;
- less on QuickJS and Boa, whose pages take longer.

This leads to three decisions for the implementation:

- **The child serves operations that carry no authority.** It runs
  fetchlet-web's stateless operations (URL parsing, URL patterns,
  `crypto.random`, digests and other crypto) with the same crate and
  `WebLimits`, and keeps its own clock. Compression, which keeps
  per-invocation state, stays in the parent. The child also answers
  `fetch.limits` from the limits in `Init`, and `invocation.disconnected`
  from a `Disconnected` frame the parent sends once when the client of the
  invocation goes away.
- **The parent's end of each child blocks on a thread of its own.** It
  answers the child's host calls from that thread. It talks to the async
  worker only for evaluations and wakes, which halves the round trip
  against tokio's pipes.
- **Bytes go in the frames.** The byte store's bytes travel as raw frame
  payloads. A `bytes.put` needs no reply: the child picks the handle from
  a range above 2^52 that the parent's own handles never reach, and the
  parent stores the buffer before it reads the frame that carries the
  handle, with the same budget check and the same rule that one guest
  buffer waits at a time. A `bytes.take` remains a round trip; a reply
  that names bytes could carry them, which is next. Shared memory is not
  needed at these sizes: a 64 KiB frame takes 36 µs.

These measures reduce the cost further:

- **Batched polls.** `host.poll` already returns every ready completion at
  once.
- **Warm processes.** A pool's `min` keeps built children. V8's code cache
  is produced in the child and can be returned to the parent for the next
  child.

One child per instance keeps the kill granular to one invocation. A child
holding several instances would save memory but make a kill end unrelated
work, so this design does not offer it.

## Implementation phases

1. **Measurement.** Done on Windows ([Costs](#costs)). Linux remains to
   be measured with the same tools before phase 3 settles the parent's
   threading.
2. **The `GuestLink` seam.** Done. Engines take a `GuestLink`
   (`crates/fetchlet/src/bridge/guest_link.rs`) in place of `HostBridge`:
   host operations, the byte store and the wake signal, and nothing else
   of the bridge. Its only variant is `Local(HostBridge)`, so behavior is
   unchanged; phase 3 adds `Remote`.
3. **Process isolation.** Done (`crates/fetchlet/src/isolation/`): the
   `process` feature, `AppBuilder::isolation`, `Isolation`,
   `ProcessOptions`, the frame codec, `serve_if_child`, the remote
   `Engine`, the kill timer, the memory limits on Windows, Linux and
   macOS,
   `ProcessOptions::stack_bytes` and `Error::InstanceLost`. The child
   serves the operations that carry no authority, `fetch.limits` and
   `invocation.disconnected`, and sends stored bytes without waiting.
   fetchlet-http's `Server::isolation` runs a server's instances this way.
   `crates/fetchlet/tests/isolation.rs` covers on each engine, on Windows
   and Linux:
   - calls, host functions that resolve later and Fetch bodies across the
     boundary;
   - a loop that never yields stops at the deadline and at the busy
     timeout, Boa included;
   - `Requirements::preemption` is met on Boa;
   - a memory bomb ends with `LimitExceeded(LimitKind::ProcessMemory)`, whether
     the engine aborts or throws;
   - a dropped call retires the instance, and a child that ends at startup
     reports `InstanceLost`;
   - channels carry text and bytes both ways;
   - a pool streams bodies and replaces a stopped instance;
   - a client that goes away aborts the handler's request signal.

   `crates/fetchlet-http/tests/server_isolation.rs` serves an artifact on
   each engine and replaces an instance stopped in a loop. The
   `isolation_frames` fuzz target reads frames.

4. **Sandbox profiles.** Linux and Windows first, each with tests that file
   and socket access fail in the child, then macOS.
5. **Cost reductions.** Carrying taken bytes in the reply that names
   them, returning V8's code cache to the parent, and whatever a profile
   of the isolated examples shows.

The phases change the published crates as follows, each with a changeset:

- `fetchlet`: `AppBuilder::isolation`, `Isolation`, `ProcessOptions`,
  `serve_if_child` and `Error::InstanceLost`;
- `fetchlet-http`: an isolation setting on `Server`.

## Effect on the design matrix

In-process, the stop and budget requirements depend on the engine:

- FR5 (stop and cancel) ← DP2 (engine)
- FR7 (budgets) ← DP2 (engine)

Under `Isolation::Process`, the parent's kill timer and the OS memory limit
satisfy them, and neither depends on which engine runs in the child. The
engine's own interrupt and heap limit remain as refinements that give more
precise errors. They are no longer what makes the guarantee hold. The
in-process mode keeps the build-time checks that B1 introduced.
