# Cyber Battle

Fangame project with Terra Battle-inspired mechanics built with Rust and [Bevy](https://bevyengine.org/) (ported from the original Godot 3.5.1 release, [available on itch.io](https://illusorybread.itch.io/genso-battle)).

## Project Layout

Structured following the canonical [`bevy_new_2d`](https://github.com/TheBevyFlock/bevy_new_2d) layout.
See the [Design Notes](./docs/design.md) for Cyber Battle-specific architecture details (and [`bevy_new_2d`'s Design Document](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/design.md) for the underlying template patterns).

| Path | Description |
| --- | --- |
| [`src/main.rs`](./src/main.rs) | `AppPlugin`, `AppSystems`, `Pause`/`PausableSystems`, and camera/UI-scale setup |
| [`src/asset_tracking.rs`](./src/asset_tracking.rs) | `LoadResource` trait and `ResourceHandles` preloading queue |
| [`src/assets.rs`](./src/assets.rs) | Preloaded `GameAssets` collection |
| [`src/audio.rs`](./src/audio.rs) | Music and SFX playback with independent Music/SFX volume and fade-out |
| [`src/dev_tools.rs`](./src/dev_tools.rs) | Dev-only tools (`dev` feature): state transition logging & UI debug overlay (`` ` ``) |
| [`src/theme/`](./src/theme) | Florentine24 palette, button interaction styling, and reusable UI widgets |
| [`src/menus/`](./src/menus) | Main menu, tabbed settings menu, credits menu, and in-battle pause menu (`Menu` state) |
| [`src/screens/`](./src/screens) | Loading, title, pre-battle, squad, cutscenes, gameplay, and fade transitions (`Screen` state) |
| [`src/battle/`](./src/battle) | Battle gameplay domain (grid, combat, AI, VFX, dissolve shader, HUD, input, rendering) |
| [`src/data/`](./src/data) | TOML-backed game definitions (chapters, characters, skills, weapons, cutscenes, supports) |
| [`docs/`](./docs/README.md) | Internal documentation index (design notes, unit authoring, tooling, workflows, known issues) |

## Documentation

See the [Documentation Index](./docs/README.md) for all internal guides (architecture, adding new units, local tooling, CI/CD workflows, and known issues).

> [!TIP]
> See [Tooling](./docs/tooling.md) for faster local build setup ([`.cargo/config_fast_builds.toml`](./.cargo/config_fast_builds.toml)), WebAssembly CLI tools, and recommended Bevy tooling.

## Running

Default builds enable the `dev_native` feature (`bevy/dynamic_linking`, `bevy/file_watcher`, `bevy/bevy_dev_tools`, `bevy/bevy_ui_debug`). Press `` ` `` (backtick) in dev builds to toggle the UI debug overlay, and `Esc` / `P` in battle to pause.

```bash
cargo run
```

This repository also includes [VS Code tasks](./.vscode/tasks.json) (using [`bevy_cli`](https://github.com/TheBevyFlock/bevy_cli)) to run native/web builds and tests from your editor.

<details>
  <summary><ins>Running release builds &amp; tests</ins></summary>

  For an optimized native release build without dev tools:

  ```bash
  cargo run --release --no-default-features
  # Or with bevy_cli:
  bevy run --release
  ```

  To run the test suite:

  ```bash
  cargo test
  ```
</details>

<details>
  <summary><ins>Installing Linux dependencies</ins></summary>

  If you're using Linux, make sure you've installed Bevy's [Linux dependencies](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).
  On Debian/Ubuntu:

  ```bash
  sudo apt-get install -y --no-install-recommends \
    pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libx11-dev
  ```
</details>

<details>
  <summary><ins>(Optional) Improving compile times</ins></summary>

  [`.cargo/config_fast_builds.toml`](./.cargo/config_fast_builds.toml) contains linker (`mold` / `rust-lld`) and nightly Rust tips for faster local builds.
  Merge the target section(s) you need into [`.cargo/config.toml`](./.cargo/config.toml) while keeping the existing `[target.wasm32-unknown-unknown]` `getrandom_backend="wasm_js"` entry intact.
</details>

<details>
  <summary><ins>(Optional) Hot-patching with <code>subsecond</code></ins></summary>

  Hot-patching is an experimental feature that allows you to edit game code _while it's running_ and see changes without recompiling or restarting.
  Follow the setup instructions in the [Bevy release announcement](https://bevy.org/news/bevy-0-17/#hot-patching-systems-in-a-running-app), then run:

  ```bash
  BEVY_ASSET_ROOT='.' dx serve --hot-patch --features "bevy/hotpatching"
  ```
</details>

## Web Build & Workflows

Install the WASM target and `wasm-bindgen-cli` (matching the `wasm-bindgen` version in `Cargo.lock`):

```bash
rustup target add wasm32-unknown-unknown
cargo build --no-default-features --profile web-release --target wasm32-unknown-unknown
wasm-bindgen --out-dir dist --out-name cyber-battle --target web --no-typescript \
  target/wasm32-unknown-unknown/web-release/cyber-battle.wasm
cp web/index.html icon.png dist/
cp -r assets dist/assets
```

Then serve `dist/` with any static HTTP server (e.g. `python3 -m http.server --directory dist`).
CI checks and automatic GitHub Pages deployments are documented in [Workflows](./docs/workflows.md).

## Known Issues

See [Known Issues](./docs/known-issues.md) for platform and WebAssembly notes (along with [`bevy_new_2d`'s Known Issues](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/known-issues.md)).

## License

The source code in this repository is licensed under any of the following at your option:

- [CC0-1.0 License](./LICENSE-CC0-1.0.txt)
- [MIT License](./LICENSE-MIT.txt)
- [Apache License, Version 2.0](./LICENSE-Apache-2.0.txt)

The CC0 license explicitly does not waive patent rights, but we confirm that we hold no patent rights to anything presented in this repository.

Asset licensing varies per asset; see [`assets/credits.md`](./assets/credits.md) and each asset directory's `credits.md`.

## Credits

Asset attributions live alongside the assets in [`assets/credits.md`](./assets/credits.md) (and each asset subdirectory's `credits.md`), as well as in the in-game [credits menu](./src/menus/credits.rs).
