# fetchlet

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @fetchlet/node@0.3.0
  - @fetchlet/web@0.3.0

## 0.2.0

### Patch Changes

- fetchlet/waku requires Waku 1.0.0-rc.7 or later. With rc.5, unmatched routes got a plain-text 404 response instead of the app's not-found page; upgrade Waku to restore it.

- Updated dependencies:
  - @fetchlet/node@0.2.0
  - @fetchlet/web@0.2.0

## 0.1.2

### Patch Changes

- The SvelteKit adapter empties its output directory before writing, so the client files of earlier builds no longer pile up beside the new ones and get packed into the artifact.

- `vite dev` with fetchlet no longer hangs after a browser leaves a page that is still loading. Modules that request was importing never finished, and every later request that needed them on the same instance waited until its timeout.

- fetchlet/waku works with Waku 1.0.0-rc.7, which no longer passes a not-found page to server entry adapters; Waku's handler answers unmatched routes.

- Updated dependencies:
  - @fetchlet/node@0.1.2
  - @fetchlet/web@0.1.2

## 0.1.1

### Patch Changes

- Published through npm trusted publishing with a provenance attestation, which links each version to the Release workflow run that built it.

- Updated dependencies:
  - @fetchlet/node@0.1.1
  - @fetchlet/web@0.1.1

## 0.1.0

### Minor Changes

- Initial release.

### Patch Changes

- Updated dependencies:
  - @fetchlet/node@0.1.0
  - @fetchlet/web@0.1.0
