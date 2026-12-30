# Cyber Battle

Fangame project with Terra Battle-inspired mechanics built with Rust and [Bevy](https://bevyengine.org/) (ported from the original Godot 3.5.1 release, [available on itch.io](https://illusorybread.itch.io/genso-battle)).

## Project Layout

Structured following the canonical [`bevy_new_2d`](https://github.com/TheBevyFlock/bevy_new_2d) layout:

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

## Running

Default builds enable the `dev_native` feature (`bevy/dynamic_linking`, `bevy/file_watcher`, `bevy/bevy_dev_tools`, `bevy/bevy_ui_debug`). Press `` ` `` (backtick) in dev builds to toggle the UI debug overlay, and `Esc` / `P` in battle to pause.

```bash
cargo run
```

For an optimized native release build without dev tools:

```bash
cargo run --release --no-default-features
```

To run the test suite:

```bash
cargo test
```

## Web Build (WebAssembly / GitHub Pages)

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
Pushes to `main` also build and deploy this static bundle automatically via `.github/workflows/pages.yml` (enable **Settings → Pages → Source: GitHub Actions** in your repository).

## License

The source code in this repository is licensed under any of the following at your option:

- [CC0-1.0 License](./LICENSE-CC0-1.0.txt)
- [MIT License](./LICENSE-MIT.txt)
- [Apache License, Version 2.0](./LICENSE-Apache-2.0.txt)

The CC0 license explicitly does not waive patent rights, but we confirm that we hold no patent rights to anything presented in this repository.

The license for the assets varies, please see the following subsections for more information.

## Credits

- [Panchamon](https://www.instagram.com/pancha_mon/): Character art.
- [Saishoo](https://saishoo.itch.io/): Music.
- [Mizux](https://mizux.net): Programming, UI

### Graphics

The following assets and their derivatives belong to [Panchamon](https://www.instagram.com/pancha_mon/) and are not allowed for reuse or redistribution:
- `big_mayumi.png`
- `eagle_1_full.png`
- `otter_1_full.png`
- `saki_full.png`
- `wolf_1_full.png`
- `yachie_full.png`
- `yuuma_full.png`

Additional graphics:
- City background: Shinjuku Station South Entrance area at night, Tokyo, Japan (2015-01-24 by calvision @Pixabay [617590](https://pixabay.com/photos/city-night-view-tokyo-building-617590/)).
- [Florentine24](https://lospec.com/palette-list/florentine24) palette by Haboo.
- Fonts from Google Fonts: Cinzel Decorative, EB Garamond, Exo 2 (licenses included next to the font files).
- [Kenney Particles Pack](https://www.kenney.nl/assets/particle-pack).

All other original graphics are licensed under the [CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/) license.

### Sounds and music

The following assets and belong to [Saishoo](https://saishoo.itch.io/) and are not allowed for reuse or redistribution:
- `Unlocated_Hell.mp3`

Sounds:
- [Duelyst](https://github.com/Duelers/resources).
- freesound.org: adambar, Bane_Sound, Barone026, cedarstudios, Clearwavsound, EminYILDIRIM, InspectorJ, kessir, Kinoton, lukabea, opticaillusions, Rock Savage, Timbre. See the [sound effects credits file](./assets/sfx/credits.md) for more information.
- [Kenney Casino Audio](https://kenney.nl/assets/casino-audio).
