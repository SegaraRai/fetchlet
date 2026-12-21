---
"fetchlet": patch
---

The SvelteKit adapter empties its output directory before writing, so the client files of earlier builds no longer pile up beside the new ones and get packed into the artifact.
