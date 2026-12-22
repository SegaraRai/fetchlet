# Project conventions

[docs/README.md](docs/README.md) indexes the maintainer documentation. Before finishing a change, run `vp run check` and the suites that cover it ([docs/verification.md](docs/verification.md)).

## Repository layout

- Put Rust libraries in `crates/<crate>/`, shared JavaScript packages in `packages/<package>/`, the project's own sites in `apps/<site>/`, repository tooling in `tools/<name>/`, shared test inputs in `fixtures/`, and runnable applications in `examples/<framework>-<rust-server>/`.
- Keep framework runners, mock transports and benchmark scaffolding in test or tool directories.
- Keep paths, user names and other details of a local machine out of tracked files. Refer to files relative to the repository root.

## Rust

- Put each module with children in `name/mod.rs`. Keep `lib.rs` and `mod.rs` limited to module declarations and reexports.
- Keep modules private and expose public APIs through `pub use`.
- Group implementation by responsibility. Use descriptive names and ordinary control flow.
- Put engine implementations and options under `crates/fetchlet/src/backend/<engine>/`.
- Put host implementations of Web APIs in `crates/fetchlet-web/`, one module and Cargo feature per optional API, independent of any engine.
- Define the host protocol's version and operation names in `crates/fetchlet-web/protocol.json`. Raise the version when an operation's name or message changes, and run `vp run build:protocol`.
- Give each production limit an explicit owner and rationale: caller policy, external specification, or underlying capacity. Put caller budgets in configuration.
- Preserve generic function calls alongside the primary Request → Response API.
- Verify ownership, cancellation and permission boundaries with meaningful regression tests and fuzzing.

## JavaScript and TypeScript

- Write TypeScript for package sources, tools, example scripts and tests. Engine fixtures, which run inside the engines as written, stay JavaScript.
- Write ESM only, in `"type": "module"` packages: use `.js` and `.d.ts`, not `.mjs`, `.cjs` or `.d.mts`. Generated files a tool writes outside such a package may keep `.mjs`.
- Use `#` private members instead of TypeScript `private`. Keep `protected` only for members subclasses use.
- When code needs another module of its package as a file, publish that module as a subpath and resolve it with `createRequire(import.meta.url).resolve`; do not build paths relative to `import.meta.url`.

### Packages

- Name private workspace packages `@fetchlet-internal/*` and published supporting packages `@fetchlet/*`.
- Publish the user-facing JavaScript as `fetchlet` (`packages/fetchlet`), with one subpath per framework and the integrations under `src/integrations/<framework>/`. Keep them independent from Rust HTTP integrations.
- Put the guest Web API implementations in `@fetchlet/web` (`packages/web`), the counterpart of `crates/fetchlet-web`, and the guest `node:*` modules in `@fetchlet/node` (`packages/node`). `fetchlet` depends on both and imports them by package name; it neither bundles their modules nor relays their subpaths.
- Point each package's subpaths at its TypeScript sources in the workspace. `vp pack` compiles them to `dist/`, which `publishConfig.exports` names.
- Write the scripts a crate embeds under `crates/<crate>/js-src/`, type-checked by the crate's `tsconfig.json`. `vp run build:scripts` compiles them into the committed `js/`, which `include_str!` reads, so Cargo needs no JavaScript toolchain.

### Tasks and tools

- Use Vite+ with pnpm: `vp i` for dependencies and `vp run` for tasks, which `vite.config.ts` defines.
- Name tasks by effect: `build:*` produces local outputs, `test:*` asserts behavior, `check:*` verifies static consistency, `fetch:*` restores pinned inputs, `refresh:*` updates them, and `setup:*` installs optional toolchains. `check` and `verify` aggregate with an empty command and `dependsOn`.
- Declare prerequisites such as `build:lab` and `build:fixtures` in `dependsOn`. Disable caching for tasks whose inputs Vite+ cannot track, such as Cargo builds, servers and browser runs.
- Make each tool group a private package `@fetchlet-internal/tools-<name>`, with flat files and no `src/`. Node runs the tools directly with type stripping: import files with their `.ts` extension and use erasable syntax only. Keep them cross-platform; do not add shell or PowerShell scripts.
- Import the shared path, process, Cargo, result and host protocol helpers from `@fetchlet-internal/tools-workspace`. Resolve paths from the `root` it exports, not from the working directory, and run Cargo through `tools/workspace/cargo.ts`, which sets the native compiler environment.

### Tests

- Test with Vitest through `vp test`, importing from `vite-plus/test`.
- Put unit tests next to their module as `*.test.ts` and broader suites in the package's `tests/`.
- Give each package with tests a `vite.config.ts` with a `test` section, and list it in the root `test.projects` unless it needs prerequisites such as `build:lab`.

## Examples

- Give each example its own source, build output, run instructions and end-to-end checks. Check browser hydration and assets along with SSR, endpoints and actions.
- Keep an example's Rust and JavaScript sources in separate directories. When the framework's convention puts its sources in `src/`, put the Rust host in a directory named for its role, such as `server/` for an HTTP server or `cli/` for a command line program, and point Cargo at it with `[[bin]] path`.
- Add an example for a framework once its adapter supports a usable profile.

## Documentation

- Describe the supported behavior, configuration and next work affirmatively. State material compatibility and security limitations precisely, with their scope and evidence.
- Write documentation, comments, user-facing strings and sample content in English. Non-ASCII text belongs only in tests and fixtures that exercise Unicode handling.
- Write user documentation as pages of the website in `apps/website/src/content/docs/` ([apps/website/DEVELOPMENT.md](apps/website/DEVELOPMENT.md)). The site is published at https://fetchlet.roundtrip.dev, and the `fetchlet` package ships its pages as Markdown.
- Keep documentation for maintainers in `docs/`, indexed by `docs/README.md`: next work in `docs/TODO.md` and investigations under `docs/research/`. Remove an item from `docs/TODO.md` when it is done.

## Generated files and results

- Do not edit generated files by hand. Regenerate them after changing their source; `vp run check:generated` fails when they are stale. `docs/reference/` comes from `results/` through `vp run build:reference`.
- Write `results/` with the helpers in `tools/workspace/results.ts`, which record the toolchain, engine and package versions and strip local paths. Leave out anything that varies between identical runs, such as times, durations and iteration counts, so that a rerun with the same versions and outcomes changes nothing.
- Write measurements such as benchmarks to the untracked `.cache/`.

## Releases

- Release the npm packages under `packages/` and the published crates under one version ([docs/releasing.md](docs/releasing.md)). Do not edit versions by hand; `pnpm version -r` and `tools/release/sync-version.ts` write them.
- Record each user-observable change with `pnpm change`, naming the npm package or the crate placeholder `@fetchlet-crates/<crate>`. The placeholder, `crates/<crate>/package.json`, holds the crate's version for pnpm change and is excluded from the crate package.
- A new published crate needs `publish = true`, an entry in `publishedCrates` (`tools/release/versioning.ts`), a placeholder and a place in `versioning.fixed`; `vp run check:release` verifies them.

## GitHub Actions

- Refer to each action by an exact version tag, and update `.github/workflows/actions.lock` with `gh actions-lock` whenever a workflow or a `uses:` value changes.
