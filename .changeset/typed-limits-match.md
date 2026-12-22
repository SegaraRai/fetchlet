---
"@fetchlet-crates/fetchlet": minor
"@fetchlet-crates/fetchlet-http": minor
"@fetchlet-crates/fetchlet-web": minor
---

**Breaking:** `Error::LimitExceeded` holds the new enum `LimitKind` instead of a string: match `LimitKind::RequestBodyBytes` instead of `"request body bytes"`. Host services report bounds of their own as `LimitKind::Service("name")`. In `fetchlet-web`, it holds `fetchlet_web::LimitKind`.

**Breaking:** `fetchlet::Error` and the error enums of `fetchlet-http` are `#[non_exhaustive]`: add a wildcard arm to matches on them.
