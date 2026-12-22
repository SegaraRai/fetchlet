---
"@fetchlet-crates/fetchlet": patch
---

A script on the V8 backend can no longer end the host process by creating an `ArrayBuffer` of 32 GiB or more on a host whose memory settings allow the allocation; it gets a `RangeError` instead.
