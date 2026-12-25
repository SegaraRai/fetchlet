# @fetchlet-crates/fetchlet-web

## 0.3.0

## 0.2.0

### Minor Changes

- **Breaking:** `Error::LimitExceeded` holds the new enum `LimitKind` instead of a string: match `LimitKind::RequestBodyBytes` instead of `"request body bytes"`. Host services report bounds of their own as `LimitKind::Service("name")`. In `fetchlet-web`, it holds `fetchlet_web::LimitKind`.

  **Breaking:** `fetchlet::Error` and the error enums of `fetchlet-http` are `#[non_exhaustive]`: add a wildcard arm to matches on them.

## 0.1.2

## 0.1.1

## 0.1.0

### Minor Changes

- Initial release.
