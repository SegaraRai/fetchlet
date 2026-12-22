---
"@fetchlet-crates/fetchlet": minor
"@fetchlet-crates/fetchlet-http": minor
---

**Breaking:** `Error::JavaScript` holds a boxed `JsError` instead of a string: read the exception's `name`, `message`, `code` and `stack`, which are the same fields on every engine. Its text no longer includes the stack; `fetchlet_http::Server` logs the stack below the message.

**Breaking:** Calling a name the module does not export fails with `Error::UnknownExport`, and a result that is not JSON, does not deserialize or is not a Fetch response with `Error::InvalidResult`. Both were `Error::JavaScript`, except that `FetchApp` reported a malformed response as `Error::InvalidRequest`.
