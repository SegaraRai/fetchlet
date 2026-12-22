---
"@fetchlet-crates/fetchlet": minor
"@fetchlet-crates/fetchlet-http": minor
---

**Breaking:** `HostServices::env`, `process_env`, `service`, `channel` and `functions` return `Self` instead of a `Result`. A duplicate name or an invalid function method fails with `Error::Configuration` when the app is built or spawned. Remove the `?` after these calls, and wrap the value in `Ok` in `Server::host_services`.
