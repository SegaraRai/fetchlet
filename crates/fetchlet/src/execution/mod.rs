mod timeout;

#[cfg(fetchlet_engine)]
mod interrupt;
#[cfg(fetchlet_engine)]
mod outcome;
#[cfg(any(fetchlet_web, test))]
mod scheduler;
#[cfg(fetchlet_engine)]
mod script;

#[cfg(fetchlet_engine)]
pub(crate) use timeout::{deadline_after, sleep, with_deadline};
pub(crate) use timeout::{sleep_until, with_timeout};

#[cfg(any(feature = "quickjs", feature = "v8", fetchlet_process))]
pub(crate) use interrupt::StopReason;
#[cfg(fetchlet_engine)]
pub(crate) use interrupt::{Interrupt, Interrupted};
#[cfg(fetchlet_engine)]
pub(crate) use outcome::{described, execution_error, settled};
#[cfg(fetchlet_engine)]
pub(crate) use scheduler::LoopState;
#[cfg(any(fetchlet_web, test))]
pub(crate) use scheduler::WakeSignal;
#[cfg(any(feature = "boa", feature = "quickjs"))]
pub(crate) use script::STACK_TRACE;
#[cfg(fetchlet_engine)]
pub(crate) use script::{
    BACKGROUND_SETTLE, FLUSH_REJECTIONS, HOST_BOOTSTRAP, LOOP_STEP, PRELUDE, ResponseBodyOperation,
    SEAL_HOST, connection_invocation, fetch_invocation, observed, placed_invocation,
    response_body_operation,
};

#[cfg(test)]
mod tests;
