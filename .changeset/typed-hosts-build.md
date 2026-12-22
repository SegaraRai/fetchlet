---
"@fetchlet-crates/fetchlet": minor
---

`Functions::typed` and `Functions::sync_typed` register functions from their deserialized arguments to a serializable result, such as `.typed("get", |(id,): (u64,)| async move { ... })`. `method` and `sync_method` remain for functions that need the `FunctionRequest`, or return byte arrays or channels. `FunctionRequest::args` reads `()` from an empty argument list.
