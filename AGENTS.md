# AGENTS.md (oc-router)

## What this is
- Small Rust desktop UI (`routing-ui`) built with **Rune** for the OC Router concept.
- Single source file: `src/main.rs` (state + pure helpers + `view` + `rune::run`/`AppSpec`). `main()` registers a `"working"` scene (used by Rune headless/snap flows).
- `ui-preview.html` is a static HTML design mock (richer layout: tabs/slots/sessions, mock data); it is **not** the Rune app. Keep the Rune UI and the mock in sync only when asked.
- Code comment notes routing logic is modeled in Blood in sibling `../hello/main.blood`; this repo holds the Rune UI side.

## Commands
- Build (release): `cargo build --release` (binary: `target/release/routing-ui`)
- Run UI: `cargo run`
- Headless snapshot (Rune): `cargo run -- --snap out.png` (see header in `src/main.rs`)
- Tests: `cargo test` (2 unit tests in `src/main.rs`: `toggle_cycles_tiers`, `phase_cycles`)
- Package script: `./build-linux.sh` (builds release; AppImage packaging steps are commented/manual and need `linuxdeploy`/`appimagetool`)

No CI, no formatter/lint config, no README in this repo. Verify changes with `cargo test` (and `cargo build --release` when the environment has Rune deps).

## Rune dependency / build gotchas
- Only dep: `rune` from `https://github.com/anomalyco/rune`, pinned to a specific `rev` in `Cargo.toml` (Cargo.lock committed). Update the rev deliberately; Rune is pre-release (pin a `dev` rev).
- Building requires Rust toolchain + Rune system deps (see the Rune repo). On a machine missing those deps, compilation will fail before app code.

## Conventions (from existing code)
- `#![forbid(unsafe_code)]`.
- Intentional temporary/hardcoded behavior is marked with a code comment: `shortcut: <the limit>, <when to upgrade>` (keep this form).
- UI text/labels are Italian; model/tier/phase values are small fixed enums/strings cycled by pure helpers — extend helpers + tests together.
- Prefer small, pure state-transition functions (testable without the UI) for routing behavior.

## RUNE and BLOOD (how they work)

### Rune (https://github.com/anomalyco/rune)
- Native, GPU-rendered Rust UI framework (macOS/Windows/Linux/iOS/Android/web) with its own renderer, text, layout, and spring/motion system (not a webview).
- App model: define state + a `view(state, cx) -> El` function that builds an element tree (`col/row/el/text`, styling, `.on_press(...)` handlers that mutate state). Run with `rune::run(AppSpec::new(name, size, State::default, view))`.
- Headless/agent-friendly: apps can render to PNG and dump/inspect the element tree and be driven with scripted input (e.g. `--snap out.png`, `scenes` for named states). This is why UI logic should stay deterministic/pure where possible.
- Pre-release; consume by pinning a git `rev` of `dev` (or the published `rune-ui` crate). System/native deps are required to build.

### Blood (https://github.com/anomalyco/blood)
- General-purpose programming language compiling to native code and WebAssembly (early pre-alpha, breaking changes before 1.0).
- Key model/features (per project docs): memory safety via compile-time ownership checking (no GC, no lifetime params); structured concurrency (scopes that wait for tasks; race/parallel/time-limit); effects/“services” declared by functions (e.g. FS/clock) so tests can `provide` deterministic/in-memory replacements; incremental `blood check`/`blood test`; compile-time codegen (`@derive` for JSON/CLI/HTTP/SQL etc.); property-based testing and model checking; batteries-included libs (UI, SQL, HTTP, crypto/TLS, etc.).
- In this workspace's context, Blood is used to model the routing logic (see sibling `../hello/main.blood`), while Rune renders the UI.
