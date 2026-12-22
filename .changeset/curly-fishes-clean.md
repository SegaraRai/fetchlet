---
"@fetchlet-crates/fetchlet": patch
---

The QuickJS backend runs scripts that contain a raw NUL character, such as packages that ship one inside a template literal, instead of refusing them.
