/// Call an exported function. The invocation ends when its Promise settles.
pub(crate) fn invocation(export: &str, args: &[serde_json::Value]) -> anyhow::Result<String> {
    let export_name = serde_json::to_string(export)?;
    let arguments = parsed(args)?;
    Ok(format!(
        "globalThis.__fetchletInvocation.call({export_name}, {arguments}, false)"
    ))
}

/// Call an exported function with resources placed in its arguments: each
/// byte array and lent channel, by its path in the arguments and its
/// handle, becomes a `Uint8Array` or a channel object there. The result is
/// `{ value, bytes? }`, with the layout of the byte arrays JavaScript left
/// out of the value's JSON.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) fn placed_invocation(
    export: &str,
    args: &[serde_json::Value],
    bytes: &[(Vec<String>, u64)],
    channels: &[(Vec<String>, u64)],
) -> anyhow::Result<String> {
    let export_name = serde_json::to_string(export)?;
    let arguments = parsed(args)?;
    let bytes: Vec<_> = bytes
        .iter()
        .map(|(path, handle)| serde_json::json!({ "path": path, "handle": handle }))
        .collect();
    let channels: Vec<_> = channels
        .iter()
        .map(|(path, channel)| serde_json::json!({ "path": path, "channel": channel }))
        .collect();
    let places = serde_json::json!({ "bytes": bytes, "channels": channels });
    Ok(format!(
        "globalThis.__fetchletInvocation.call({export_name}, {arguments}, false, {places}, true)"
    ))
}

/// Call a Fetch handler that may leave its response body open for streaming.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) fn fetch_invocation(export: &str, args: &[serde_json::Value]) -> anyhow::Result<String> {
    export_invocation(export, args, true)
}

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
fn export_invocation(
    export: &str,
    args: &[serde_json::Value],
    stream_response_body: bool,
) -> anyhow::Result<String> {
    let export_name = serde_json::to_string(export)?;
    let arguments = parsed(args)?;

    Ok(format!(
        "globalThis.__fetchletInvocation.call({export_name}, {arguments}, {stream_response_body})"
    ))
}

/// An expression that parses `args` as JSON. A JSON text read as an object
/// literal would make a `"__proto__"` key set the prototype; `JSON.parse`
/// makes it an own property, as it is in the JSON.
fn parsed(args: &[serde_json::Value]) -> anyhow::Result<String> {
    Ok(format!(
        "JSON.parse({})",
        serde_json::to_string(&serde_json::to_string(args)?)?
    ))
}

/// Pull from or cancel a response body left open by a Fetch invocation.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) fn response_body_operation(operation: ResponseBodyOperation, body: u64) -> String {
    let operation = match operation {
        ResponseBodyOperation::Pull => "pull",
        ResponseBodyOperation::Cancel => "cancel",
    };
    format!("globalThis.__fetchletInvocation.responseBody({operation:?}, {body})")
}

/// Hold the connection a Fetch invocation accepted until it closes.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) fn connection_invocation(channel: u64) -> String {
    format!("globalThis.__fetchletInvocation.connection({channel})")
}

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
#[derive(Clone, Copy)]
pub(crate) enum ResponseBodyOperation {
    Pull,
    Cancel,
}

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) const PRELUDE: &str = include_str!("../../js/runtime.js");

/// Completes V8's stack trace API on QuickJS and Boa, before the prelude.
#[cfg(any(feature = "boa", feature = "quickjs"))]
pub(crate) const STACK_TRACE: &str = include_str!("../../js/stack-trace.js");

#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) const HOST_BOOTSTRAP: &str = include_str!("../../js/host-bridge.js");

/// Remove the bridge's one-time host claim once the bundle is evaluated. The
/// bundle's runtime claims the host functions while it loads; code that runs
/// later finds neither the claim nor the functions.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) const SEAL_HOST: &str = "delete globalThis.__fetchletClaimHost;";

pub(crate) const LOOP_STEP: &str = include_str!("../../js/event-loop.js");

/// Notify rejections that stayed unhandled through the last microtask
/// checkpoint. Engines run it when an invocation settles; the loop step runs
/// it before each step.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) const FLUSH_REJECTIONS: &str = "globalThis.__fetchletFlushRejections?.()";

/// An invocation expression whose Promise resolves to a description of the
/// failure (`execution::settled` reads it) instead of rejecting. The host
/// reports the failure as the call's error, so it is not also an unhandled
/// rejection in JavaScript.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) fn observed(expression: &str) -> String {
    let expression = expression.trim_end().trim_end_matches(';');
    format!(
        "(async () => {{ try {{ return await ({expression}); }} \
         catch (error) {{ return globalThis.__fetchletInvocation.describeFailure(error); }} }})()"
    )
}

/// Settle the background work of the open invocation.
#[cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]
pub(crate) const BACKGROUND_SETTLE: &str = include_str!("../../js/background.js");
