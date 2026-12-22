/// The smallest `Limits::heap_bytes` a V8 instance accepts: underlying
/// capacity. V8 and
/// deno_core's bootstrap fill about 8 MiB of heap while the isolate is
/// created, before the near-heap-limit callback that turns exhaustion into
/// an error is installed, and V8 ends the process when that runs out. Twice
/// that leaves room for changes between V8 versions.
pub const MIN_V8_HEAP_LIMIT_BYTES: usize = 16 << 20;

/// Native worker and memory settings for a V8 isolate.
#[derive(Debug, Clone, Copy, Default)]
#[cfg_attr(feature = "process", derive(serde::Serialize, serde::Deserialize))]
pub struct V8Options {
    /// None uses the platform's thread-stack setting.
    pub worker_stack_bytes: Option<usize>,
    /// The bytes of `ArrayBuffer` storage, which lives outside the managed
    /// heap, a caller budget. An allocation past it throws a `RangeError`.
    /// None uses `Limits::heap_bytes`, and without either the total is
    /// unlimited. One buffer is always smaller than 32 GiB, where V8 would
    /// end the process.
    ///
    /// V8 allocates resizable buffers and WebAssembly memory itself. That
    /// memory, together with the bytes the host passes in, has a second
    /// budget of the same size, which V8 lets fetchlet check only now and
    /// then: past it the call fails with
    /// `LimitExceeded(LimitKind::HeapBytes)` and the instance retires, but it may first exceed the budget by about
    /// 64 MiB and by one allocation of any size. Growable
    /// `SharedArrayBuffer`s, which V8 does not report, throw a `RangeError`.
    /// Where memory needs a strict bound, use process isolation with
    /// `ProcessOptions::memory_bytes`.
    ///
    /// The managed heap itself is bounded by `Limits::heap_bytes`, at least
    /// [`MIN_V8_HEAP_LIMIT_BYTES`]. Near it the isolate is stopped, the call
    /// fails with `LimitExceeded(LimitKind::HeapBytes)` and the instance retires;
    /// the isolate may briefly use a quarter more, at least 8 MiB, to
    /// unwind. Without it V8 keeps its own limit, whose exhaustion ends the
    /// process.
    pub array_buffer_limit_bytes: Option<usize>,
    /// Compile on-stack replacement code on the isolate's own thread
    /// (V8's `--no-concurrent-osr`), so that the time limits and the heap
    /// limit stop every loop. Without it, V8 does not stop some hot loops
    /// that allocate, such as one around `new Array(1000).fill(0)`, until
    /// they return. Off by default: it trades some optimizing work on the
    /// request's thread for that guarantee, which matters only to code that
    /// may never return.
    ///
    /// The flag is process-wide and V8 reads it once, so it applies to every
    /// V8 instance when the first one fetchlet starts in the process sets
    /// it; setting it on a later one fails with `Error::Configuration`. An
    /// embedder that initializes V8 itself passes `--no-concurrent-osr`
    /// instead.
    pub reliable_termination: bool,
}

impl V8Options {
    pub(crate) fn validate(&self) -> crate::Result<()> {
        if self.worker_stack_bytes == Some(0) || self.array_buffer_limit_bytes == Some(0) {
            return Err(crate::Error::Configuration(
                "engine resource sizes must be positive".into(),
            ));
        }
        Ok(())
    }
}
