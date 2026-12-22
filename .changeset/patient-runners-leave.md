---
"fetchlet": patch
---

`vite dev` with fetchlet no longer hangs after a browser leaves a page that is still loading. Modules that request was importing never finished, and every later request that needed them on the same instance waited until its timeout.
