# Tooling

For recommended third-party Bevy crates, CLI tools (`bevy_lint`, `oxipng`, `gifski`), and IDE setup (VS Code extensions, RustRover tips), see the upstream [`bevy_new_2d` Tooling documentation](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/tooling.md).

This document covers tooling details specific to **Cyber Battle**.

## Build Features & Dev Tools

[`Cargo.toml`](../Cargo.toml) follows the `bevy_new_2d` feature layout:

- Default builds enable `dev_native` (`bevy/dynamic_linking`, `bevy/file_watcher`, `bevy/embedded_watcher`, `bevy/bevy_dev_tools`, `bevy/bevy_ui_debug`, `bevy/track_location`).
- Release and WebAssembly builds must disable default features (`--no-default-features`). `[package.metadata.bevy_cli]` is also configured if you prefer running via [`bevy_cli`](https://github.com/TheBevyFlock/bevy_cli).
- In dev builds, [`src/dev_tools.rs`](../src/dev_tools.rs) logs `Screen`, `Menu`, and `Pause` transitions and toggles the UI debug overlay with `` ` `` (backtick).

## Faster Local Builds

[`.cargo/config_fast_builds.toml`](../.cargo/config_fast_builds.toml) provides optional linker (`mold` / `rust-lld`) and nightly Rust compiler flags adapted from `bevy_new_2d`.

> [!IMPORTANT]
> Unlike `bevy_new_2d`, Cyber Battle already commits [`.cargo/config.toml`](../.cargo/config.toml) with the `[target.wasm32-unknown-unknown]` `getrandom_backend="wasm_js"` flag.
> Do **not** overwrite `.cargo/config.toml` — merge only the host target section(s) you want while keeping the `wasm32-unknown-unknown` entry intact.

## WebAssembly Tools

To build and test the web bundle locally (matching [`.github/workflows/pages.yml`](../.github/workflows/pages.yml)):

- Rust target: `rustup target add wasm32-unknown-unknown`
- [`wasm-bindgen-cli`](https://rustwasm.github.io/wasm-bindgen/): install the exact version matching `wasm-bindgen` in `Cargo.lock`.
- Optional [`wasm-opt`](https://github.com/WebAssembly/binaryen): shrinks the `.wasm` binary for release deployments (see [Workflows](./workflows.md)).

## Formatting & Lints

- Formatting and editor defaults: [`.editorconfig`](../.editorconfig) and `cargo fmt`.
- Clippy & Bevy lints: [`clippy.toml`](../clippy.toml), `[lints.rust]`, `[lints.clippy]`, and `[package.metadata.bevy_lint]` in [`Cargo.toml`](../Cargo.toml).

## VS Code

This repository includes `bevy_new_2d`'s VS Code configuration under [`.vscode/`](../.vscode):

- [`.vscode/settings.json`](../.vscode/settings.json): separate `rust-analyzer` target directory (`rust-analyzer.cargo.targetDir`) and `dirname/mod.rs` tab labels.
- [`.vscode/extensions.json`](../.vscode/extensions.json): recommended Rust, TOML, Dependi, and EditorConfig extensions.
- [`.vscode/tasks.json`](../.vscode/tasks.json): tasks for native/web dev & release builds (via `bevy_cli`) and `cargo test`.
- [`.vscode/bevy.code-snippets`](../.vscode/bevy.code-snippets): snippets for Bevy plugins, components, resources, events, system sets, schedules, and states.
