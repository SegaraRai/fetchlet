---
"@fetchlet-crates/fetchlet": minor
---

**Breaking:** The low-level engine API is gone: the `Instance` trait, `FetchApp`, and the `QuickJs`, `Boa` and `V8` types with their constructors. It ran modules without deadlines, limits or host services. Use `App`: `App::builder(Backend::quickjs()).module(Module::new(source)).build()?`, then `call_json` and `fetch`.
