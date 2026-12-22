//! The heap and array buffer limits of a V8 isolate. `Limits::heap_bytes`
//! caps the managed heap; just before V8 would fail, a near-heap-limit
//! callback records the stop, terminates the isolate and raises the limit
//! once so that the termination can unwind instead of ending the process.
//! `ArrayBuffer` backing stores live outside the managed heap, so an array
//! buffer allocator counts them against `array_buffer_limit_bytes` and
//! refuses past it, which JavaScript sees as a catchable `RangeError`. The
//! allocator also caps each buffer below the size at which V8 aborts.
//!
//! V8 allocates the pages of resizable buffers and WebAssembly memories
//! itself, past the allocator, and only reports them as external memory.
//! [`watch`] stops the isolate once those exceed the same limit.

use std::alloc::{self, Layout};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use deno_core::{JsRuntime, v8};

use super::V8Options;
use crate::execution::{Interrupt, StopReason};

/// The least extra heap the termination may use to unwind. A single
/// allocation larger than the headroom can still exhaust it, which V8
/// reports as a fatal error.
const MIN_HEADROOM: usize = 8 << 20;

/// The largest `ArrayBuffer`. V8 ends the process when external memory grows
/// by 32 GiB at once (`--external-memory-max-reasonable-size`), which a host
/// that overcommits memory or has enough of it would let a script reach.
const MAX_ARRAY_BUFFER: usize = (32 << 30) - 1;

/// The isolate's creation parameters for the heap limit `heap` and
/// `options`' array buffer limit, and the budget for [`watch`].
pub(super) fn create_params(
    heap: Option<usize>,
    options: &V8Options,
) -> (v8::CreateParams, Arc<ArrayBufferBudget>) {
    let mut params = v8::CreateParams::default();
    if let Some(max) = heap {
        params = params.heap_limits(0, max);
    }
    let budget = Arc::new(ArrayBufferBudget {
        used: AtomicUsize::new(0),
        limit: options
            .array_buffer_limit_bytes
            .or(heap)
            .unwrap_or(usize::MAX),
        interrupt: OnceLock::new(),
        checking: AtomicBool::new(false),
    });
    // SAFETY: the handle is a leaked `Arc` that `VTABLE.drop` releases
    // once V8 drops the allocator, and the vtable expects that type.
    let allocator = unsafe { v8::new_rust_allocator(Arc::into_raw(budget.clone()), &VTABLE) };
    let params = params.array_buffer_allocator(allocator.make_shared());
    (params, budget)
}

/// Stop the isolate when it nears the heap limit `heap`, or when the memory
/// V8 allocates past the array buffer allocator exceeds `budget`'s limit.
pub(super) fn watch(
    runtime: &mut JsRuntime,
    heap: Option<usize>,
    budget: &Arc<ArrayBufferBudget>,
    interrupt: Interrupt,
) {
    if budget.is_limited() && budget.interrupt.set(interrupt.clone()).is_ok() {
        // V8 starts or finishes a collection while it allocates external
        // memory, at the latest each time that has grown by 64 MiB.
        runtime.v8_isolate().add_gc_epilogue_callback(
            suspect_external_memory,
            // The allocator, which the isolate owns, keeps the budget alive.
            Arc::as_ptr(budget).cast_mut().cast(),
            v8::GCType::kGCTypeAll,
        );
    }
    if heap.is_none() {
        return;
    }
    let isolate = runtime.v8_isolate().thread_safe_handle();
    let mut raised = false;
    runtime.add_near_heap_limit_callback(move |current, _initial| {
        interrupt.stop(StopReason::Heap);
        isolate.terminate_execution();
        // The headroom is granted once. If unwinding exhausts it too, V8
        // ends the process rather than letting the heap grow without bound.
        if raised {
            return current;
        }
        raised = true;
        current.saturating_add((current / 4).max(MIN_HEADROOM))
    });
}

/// Ask for [`check_external_memory`] when external memory looks past the
/// budget. It still includes buffers that this collection found dead.
unsafe extern "C" fn suspect_external_memory(
    isolate: v8::UnsafeRawIsolatePtr,
    _type: v8::GCType,
    _flags: v8::GCCallbackFlags,
    data: *mut c_void,
) {
    // SAFETY: `watch` passed the budget, which outlives the isolate, and V8
    // passes the isolate that is collecting.
    let (isolate, budget) = unsafe {
        (
            v8::Isolate::from_raw_isolate_ptr(isolate),
            &*data.cast::<ArrayBufferBudget>(),
        )
    };
    let mut isolate = isolate;
    if budget.is_exceeded_by(&mut isolate) && !budget.checking.swap(true, Ordering::Relaxed) {
        isolate
            .thread_safe_handle()
            .request_interrupt(check_external_memory, data);
    }
}

/// Free every dead buffer, then stop the isolate if it is still past the
/// budget. V8 calls this between two JavaScript operations.
unsafe extern "C" fn check_external_memory(isolate: v8::UnsafeRawIsolatePtr, data: *mut c_void) {
    // SAFETY: as in `suspect_external_memory`.
    let (mut isolate, budget) = unsafe {
        (
            v8::Isolate::from_raw_isolate_ptr(isolate),
            &*data.cast::<ArrayBufferBudget>(),
        )
    };
    isolate.low_memory_notification();
    if budget.is_exceeded_by(&mut isolate)
        && let Some(interrupt) = budget.interrupt.get()
    {
        interrupt.stop(StopReason::Heap);
        isolate.thread_safe_handle().terminate_execution();
    }
    budget.checking.store(false, Ordering::Relaxed);
}

/// The bytes of `ArrayBuffer` backing stores one isolate holds.
pub(super) struct ArrayBufferBudget {
    used: AtomicUsize,
    limit: usize,
    /// Where [`check_external_memory`] records its stop, set by [`watch`].
    interrupt: OnceLock<Interrupt>,
    /// Whether a [`check_external_memory`] is requested or running.
    checking: AtomicBool,
}

impl ArrayBufferBudget {
    pub(super) fn is_limited(&self) -> bool {
        self.limit != usize::MAX
    }

    /// Whether `isolate`'s external memory that did not come from this
    /// allocator exceeds the limit.
    fn is_exceeded_by(&self, isolate: &mut v8::Isolate) -> bool {
        // Adjusting by nothing returns the current amount.
        let external = isolate.adjust_amount_of_external_allocated_memory(0);
        usize::try_from(external)
            .unwrap_or(0)
            .saturating_sub(self.used.load(Ordering::Relaxed))
            > self.limit
    }

    fn take(&self, len: usize) -> bool {
        self.used
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                used.checked_add(len).filter(|total| *total <= self.limit)
            })
            .is_ok()
    }

    fn give(&self, len: usize) {
        self.used.fetch_sub(len, Ordering::Relaxed);
    }
}

/// Backing stores are aligned as V8's default allocator aligns them.
fn layout(len: usize) -> Option<Layout> {
    Layout::from_size_align(len.max(1), 16).ok()
}

fn allocate_with(budget: &ArrayBufferBudget, len: usize, zeroed: bool) -> *mut c_void {
    let Some(layout) = layout(len) else {
        return ptr::null_mut();
    };
    if !budget.take(len) {
        return ptr::null_mut();
    }
    // SAFETY: the layout has a nonzero size.
    let data = unsafe {
        if zeroed {
            alloc::alloc_zeroed(layout)
        } else {
            alloc::alloc(layout)
        }
    };
    if data.is_null() {
        budget.give(len);
    }
    data.cast()
}

unsafe extern "C" fn allocate(budget: &ArrayBufferBudget, len: usize) -> *mut c_void {
    allocate_with(budget, len, true)
}

unsafe extern "C" fn allocate_uninitialized(budget: &ArrayBufferBudget, len: usize) -> *mut c_void {
    allocate_with(budget, len, false)
}

unsafe extern "C" fn free(budget: &ArrayBufferBudget, data: *mut c_void, len: usize) {
    if data.is_null() {
        return;
    }
    if let Some(layout) = layout(len) {
        // SAFETY: V8 frees a backing store with the length it allocated, so
        // the layout matches the one `allocate_with` used.
        unsafe { alloc::dealloc(data.cast(), layout) };
    }
    budget.give(len);
}

unsafe extern "C" fn drop_budget(budget: *const ArrayBufferBudget) {
    // SAFETY: the handle came from `Arc::into_raw` in `create_params`, and V8
    // drops the allocator once.
    drop(unsafe { Arc::from_raw(budget) });
}

unsafe extern "C" fn max_allocation_size(_budget: &ArrayBufferBudget) -> usize {
    MAX_ARRAY_BUFFER
}

static VTABLE: v8::RustAllocatorVtable<ArrayBufferBudget> = v8::RustAllocatorVtable {
    allocate,
    allocate_uninitialized,
    free,
    drop: drop_budget,
    max_allocation_size: Some(max_allocation_size),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_array_buffer_budget_refuses_past_its_limit() {
        let budget = ArrayBufferBudget {
            used: AtomicUsize::new(0),
            limit: 100,
            interrupt: OnceLock::new(),
            checking: AtomicBool::new(false),
        };
        let first = allocate_with(&budget, 60, true);
        assert!(!first.is_null());
        assert!(allocate_with(&budget, 60, false).is_null());
        assert!(allocate_with(&budget, usize::MAX, true).is_null());
        // SAFETY: `first` was allocated with 60 bytes above.
        unsafe { free(&budget, first, 60) };
        assert_eq!(budget.used.load(Ordering::Relaxed), 0);
        let second = allocate_with(&budget, 100, false);
        assert!(!second.is_null());
        // SAFETY: as above, with 100 bytes.
        unsafe { free(&budget, second, 100) };
    }
}
