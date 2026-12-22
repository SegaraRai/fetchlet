use anyhow::Result;
use bytes::Bytes;
use rquickjs::function::Func;
use rquickjs::{
    Context, Ctx, Error, Exception, Function, IntoJs, Object, Persistent, Promise, Runtime,
    TypedArray, Value as JsValue, qjs,
};
use serde_json::Value;

use super::QuickJsOptions;
use super::heap::HeapLimit;
use crate::backend::{CodeCache, Script, Startup};
use crate::bridge::GuestLink;
use crate::execution::{
    FLUSH_REJECTIONS, HOST_BOOTSTRAP, Interrupt, Interrupted, LOOP_STEP, LoopState, PRELUDE,
    SEAL_HOST, STACK_TRACE, WakeSignal, described, invocation, observed, settled,
};
use crate::{Instance, JsError};

pub struct QuickJs {
    // Owns the runtime as well.
    context: Context,
    wake: WakeSignal,
    interrupt: Interrupt,
    poisoned: bool,
}

impl QuickJs {
    pub fn new(source: &str) -> Result<Self> {
        Self::with_options(source, QuickJsOptions::default())
    }

    pub fn with_options(source: &str, options: QuickJsOptions) -> Result<Self> {
        Self::with_host(&Startup::unchecked(source), GuestLink::default(), options)
    }

    pub(crate) fn with_host(
        startup: &Startup<'_>,
        host: GuestLink,
        options: QuickJsOptions,
    ) -> Result<Self> {
        options.validate()?;
        let interrupt = startup.interrupt();
        let runtime = match startup.heap_bytes() {
            Some(limit) => Runtime::new_with_alloc(HeapLimit::new(limit, interrupt.clone()))?,
            None => Runtime::new()?,
        };
        if let Some(limit) = options.stack_limit_bytes {
            runtime.set_max_stack_size(limit);
        }

        runtime.set_host_promise_rejection_tracker(Some(Box::new(track_rejection)));
        // QuickJS calls the handler every 10,000 interpreter polls (calls,
        // backward jumps, regular expression steps). Stopping throws an
        // uncatchable `InternalError: interrupted`.
        let handler = interrupt.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || handler.expired())));

        let wake = host.wake_signal();
        let context = Context::full(&runtime)?;
        interrupt.arm_startup(startup.deadline());
        let loaded = context.with(|context| -> Result<()> {
            let take = host.clone();
            context.globals().set(
                "__fetchletTakeBytes",
                Func::from(move |ctx: Ctx<'_>, handle: f64| {
                    let bytes = take
                        .take_guest_bytes(handle)
                        .map_err(|error| Exception::throw_type(&ctx, error.guest_message()))?;
                    Ok::<_, Error>(Uint8Bytes(bytes))
                }),
            )?;
            let put = host.clone();
            context.globals().set(
                "__fetchletPutBytes",
                Func::from(move |ctx: Ctx<'_>, view: TypedArray<'_, u8>| {
                    let raw = view
                        .as_raw()
                        .ok_or_else(|| Exception::throw_type(&ctx, "detached byte array"))?;
                    // SAFETY: the view is alive and no JavaScript runs while
                    // its bytes are copied into the store.
                    let bytes = unsafe { raw.as_ref() };
                    put.put_guest_bytes(bytes)
                        .map(|handle| handle as f64)
                        .map_err(|error| Exception::throw_type(&ctx, error.guest_message()))
                }),
            )?;
            context.globals().set(
                "__fetchletHost",
                Func::from(move |operation: String, input: String| host.dispatch(operation, input)),
            )?;
            let cache = startup.code_cache().map(|cache| &**cache);
            context.eval::<(), _>(STACK_TRACE)?;
            evaluate_script(&context, cache, Script::Prelude, PRELUDE)?;
            evaluate_script(&context, cache, Script::Bridge, HOST_BOOTSTRAP)?;
            let report = match startup.check().probe() {
                Some(probe) => Some(context.eval::<String, _>(probe)?),
                None => None,
            };
            startup.check().admit(report.as_deref())?;
            evaluate_script(&context, cache, Script::Module, startup.source())
                .map_err(|error| with_exception(&context, error))?;
            context.eval::<(), _>(SEAL_HOST)?;
            Ok(())
        });
        interrupt.disarm();
        if let Err(error) = loaded {
            return Err(match interrupt.stopped() {
                Some(reason) => Interrupted(reason).into(),
                None => error,
            });
        }

        Ok(Self {
            context,
            wake,
            interrupt,
            poisoned: false,
        })
    }
}

impl Instance for QuickJs {
    fn is_reusable(&self) -> bool {
        !self.poisoned
    }

    async fn call_json(&mut self, export: &str, args: &[Value]) -> Result<Value> {
        self.evaluate_until(invocation(export, args)?, None).await
    }
}

impl QuickJs {
    /// Evaluate an invocation expression and drive its Promise to completion,
    /// stopping JavaScript still running at `deadline`, or running past the
    /// busy timeout without returning to the loop, with [`Interrupted`]. A
    /// stopped instance is not reusable.
    pub(crate) async fn evaluate_until(
        &mut self,
        expression: String,
        deadline: Option<std::time::Instant>,
    ) -> Result<Value> {
        self.interrupt.arm(deadline);
        let result = self.evaluate(expression).await;
        self.interrupt.disarm();
        // A heap stop retires the instance even when JavaScript caught the
        // out-of-memory error and finished.
        match self.interrupt.stopped() {
            Some(reason) => {
                self.poisoned = true;
                Err(Interrupted(reason).into())
            }
            None => result,
        }
    }

    /// Evaluate an invocation expression and drive its Promise to completion.
    /// The invocation script owns timer and response-body cleanup.
    async fn evaluate(&mut self, expression: String) -> Result<Value> {
        if self.poisoned {
            anyhow::bail!("Instance cannot be reused after an interrupted call");
        }

        self.poisoned = true;
        self.interrupt.enter();
        let promise = self.context.with(|context| -> Result<_> {
            let promise: Promise = context
                .eval(observed(&expression))
                .map_err(|error| with_exception(&context, error))?;
            Ok(Persistent::save(&context, promise))
        })?;

        // The busy clock runs from each entry into JavaScript, the first
        // evaluation or a return from the loop's wait, until the next wait.
        loop {
            let step = self.context.with(|context| -> Result<_> {
                let promise = promise.clone().restore(&context)?;
                match finish(&promise, &self.interrupt) {
                    Ok(json) => {
                        self.poisoned = false;
                        Ok((Some(json), None))
                    }
                    Err(Error::WouldBlock) => {
                        let json: String = context
                            .eval(LOOP_STEP)
                            .map_err(|error| with_exception(&context, error))?;
                        let state: LoopState = serde_json::from_str(&json)?;
                        Ok((None, Some(state)))
                    }
                    Err(error) => {
                        let error = with_exception(&context, error);
                        // A stopped invocation leaves its state unknown, so
                        // the instance stays poisoned and runs nothing more.
                        if self.interrupt.stopped().is_none() {
                            self.poisoned = false;
                        }
                        Err(error)
                    }
                }
            });
            let (result, state) = match step {
                Ok(step) => step,
                Err(error) => {
                    if !self.poisoned {
                        self.flush_rejections();
                    }
                    return Err(error);
                }
            };

            if let Some(json) = result {
                self.flush_rejections();
                return settled(&json);
            }

            self.interrupt.leave();
            if let Some(state) = state {
                if state.progress {
                    tokio::task::yield_now().await;
                } else {
                    self.wake.wait(state.timer_delay()).await;
                }
            }
            self.interrupt.enter();
        }
    }
}

impl QuickJs {
    /// Notify unhandled rejections once an invocation settles, and run the
    /// jobs their listeners queue.
    fn flush_rejections(&mut self) {
        self.context.with(|context| {
            if context.eval::<(), _>(FLUSH_REJECTIONS).is_err() {
                let _ = context.catch();
            }
            // `drain_jobs` stops at a job that throws; the jobs after it still run.
            while context.drain_jobs().is_err() {}
        });
    }
}

/// Describe `error` with the exception pending in `context`, which `error` itself
/// does not carry. The isolated child recognizes a spent memory budget by its message.
fn with_exception(context: &Ctx<'_>, error: Error) -> anyhow::Error {
    let exception = context.catch();
    let description = context
        .globals()
        .get::<_, Object<'_>>("__fetchletInvocation")
        .and_then(|invocation| invocation.get::<_, Function<'_>>("describeFailure"))
        .and_then(|describe| describe.call::<_, String>((exception.clone(),)));
    match description {
        Ok(description) => described(&description).into(),
        // Without memory, or before the bridge is evaluated.
        Err(_) => {
            let _ = context.catch();
            crate::Error::from(JsError::new(format!("{error}: {exception:?}"))).into()
        }
    }
}

/// Run pending jobs until `promise` settles, as `Promise::finish` does, but
/// stop once `interrupt` expires. `Ctx::drain_jobs` stops at a job that
/// threw, the interrupt's included, so the expiry is checked after each
/// throw; a job that threw for another reason does not stop the others.
fn finish(promise: &Promise<'_>, interrupt: &Interrupt) -> rquickjs::Result<String> {
    loop {
        if let Some(result) = promise.result() {
            return result;
        }
        if interrupt.expired() {
            return Err(Error::Exception);
        }
        if promise.ctx().drain_jobs().is_ok() {
            return promise.result().unwrap_or(Err(Error::WouldBlock));
        }
    }
}

/// The engine name compiled code is cached under.
const ENGINE: &str = "quickjs";

/// Evaluate a global script as `Ctx::eval` does, in strict mode, through the
/// application's bytecode for it when another instance compiled it, or
/// compiling it and keeping its bytecode otherwise.
fn evaluate_script(
    ctx: &Ctx<'_>,
    cache: Option<&CodeCache>,
    script: Script,
    source: &str,
) -> rquickjs::Result<()> {
    let raw = ctx.as_raw().as_ptr();
    let function = match cache.and_then(|cache| cache.get(ENGINE, script)) {
        // SAFETY: the bytes are what `JS_WriteObject` wrote for this script
        // in this process, with this QuickJS, so they are well formed.
        Some(code) => unsafe {
            qjs::JS_ReadObject(
                raw,
                code.as_ptr(),
                code.len() as _,
                qjs::JS_READ_OBJ_BYTECODE as i32,
            )
        },
        None => {
            let function = compile_script(raw, source);
            if let Some(cache) = cache
                && !is_exception(function)
            {
                keep_bytecode(ctx, cache, script, function);
            }
            function
        }
    };
    if is_exception(function) {
        return Err(Error::Exception);
    }
    // SAFETY: `JS_EvalFunction` takes ownership of the compiled function and
    // returns a new value, which `JsValue` then owns.
    let result = unsafe { qjs::JS_EvalFunction(raw, function) };
    if is_exception(result) {
        return Err(Error::Exception);
    }
    drop(unsafe { JsValue::from_raw(ctx.clone(), result) });
    Ok(())
}

/// Compile `source` as a strict global script without running it.
///
/// QuickJS reads the source up to the length it is given, so a bundle may
/// contain a raw NUL character, as some packages ship inside template
/// literals; `Ctx::eval` refuses one because it copies the source into a C
/// string.
fn compile_script(raw: *mut qjs::JSContext, source: &str) -> qjs::JSValue {
    // QuickJS also requires a NUL after the last byte it reads.
    let mut text = Vec::with_capacity(source.len() + 1);
    text.extend_from_slice(source.as_bytes());
    text.push(0);
    // SAFETY: `text` holds `source.len()` bytes and a terminating NUL, alive
    // for the call.
    unsafe {
        qjs::JS_Eval(
            raw,
            text.as_ptr().cast(),
            source.len() as _,
            c"eval_script".as_ptr(),
            (qjs::JS_EVAL_TYPE_GLOBAL | qjs::JS_EVAL_FLAG_STRICT | qjs::JS_EVAL_FLAG_COMPILE_ONLY)
                as i32,
        )
    }
}

/// Write `function`'s bytecode into the cache. A failed write, such as one
/// past the memory limit, leaves the script uncached.
fn keep_bytecode(ctx: &Ctx<'_>, cache: &CodeCache, script: Script, function: qjs::JSValue) {
    let raw = ctx.as_raw().as_ptr();
    let mut size: qjs::size_t = 0;
    // SAFETY: `function` is a live compiled script; the returned buffer is
    // `size` bytes allocated in this context, freed below.
    unsafe {
        let bytes =
            qjs::JS_WriteObject(raw, &mut size, function, qjs::JS_WRITE_OBJ_BYTECODE as i32);
        if bytes.is_null() {
            qjs::JS_FreeValue(raw, qjs::JS_GetException(raw));
            return;
        }
        cache.put(
            ENGINE,
            script,
            std::slice::from_raw_parts(bytes, size as usize),
        );
        qjs::js_free(raw, bytes.cast());
    }
}

fn is_exception(value: qjs::JSValue) -> bool {
    // SAFETY: reading a value's tag has no other effect.
    unsafe { qjs::JS_VALUE_GET_NORM_TAG(value) == qjs::JS_TAG_EXCEPTION }
}

/// HostPromiseRejectionTracker: hands each rejection without a handler, and
/// each handler added after one, to the profile's tracking hook.
fn track_rejection<'js>(ctx: Ctx<'js>, promise: JsValue<'js>, reason: JsValue<'js>, handled: bool) {
    let Ok(Some(hook)) = ctx
        .globals()
        .get::<_, Option<Function<'js>>>("__fetchletPromiseRejection")
    else {
        return;
    };
    if hook.call::<_, ()>((promise, reason, handled)).is_err() {
        let _ = ctx.catch();
    }
}

/// Bytes returned to JavaScript as a new Uint8Array.
struct Uint8Bytes(Bytes);

impl<'js> IntoJs<'js> for Uint8Bytes {
    fn into_js(self, ctx: &Ctx<'js>) -> rquickjs::Result<JsValue<'js>> {
        TypedArray::<u8>::new_copy(ctx.clone(), &self.0).map(TypedArray::into_value)
    }
}
