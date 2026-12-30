# Design Notes

Cyber Battle follows the architecture and conventions of the [`bevy_new_2d`](https://github.com/TheBevyFlock/bevy_new_2d) template.
For the general rationale behind function plugins, screen states, `DespawnOnExit`, asset preloading, and dev tools, see the upstream [`bevy_new_2d` Design Document](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/design.md).

This document summarizes the design decisions specific to **Cyber Battle**.

## App Entry & Headless Testability

[`src/main.rs`](../src/main.rs) splits startup into two layers:

- **`AppPlugin`**: Configures Bevy's `DefaultPlugins` (`AssetMetaCheck::Never`, `720 × 960` portrait window bound to `#bevy`, linear image sampling) and installs `game_plugin`.
- **`game_plugin`**: Registers all game plugins, system sets, pause state, and camera/UI-scale systems.

The headless integration tests in [`src/tests.rs`](../src/tests.rs) mount `game_plugin` directly inside a minimal Bevy `App`, allowing end-to-end verification of screens, menus, input, save data, and asset loading without a window or GPU.

## System Ordering & Pausing

- **`AppSystems`** ([`src/main.rs`](../src/main.rs)): Chains `TickTimers` → `RecordInput` → `Update` in the `Update` schedule.
- **`Pause(pub bool)` & `PausableSystems`**: Systems in `PausableSystems` run only while `Pause(false)` is active.
- **`BattleSystems`** ([`src/battle/mod.rs`](../src/battle/mod.rs)): Chains `Restart` → `Input` → `Combat` → `Render` → `Dissolve` → `Vfx` → `Hud` inside `AppSystems::Update` and `PausableSystems`, gated on `in_state(Screen::Gameplay)`.

## Screens, Menus & Transitions

- **`Screen`** ([`src/screens/mod.rs`](../src/screens/mod.rs)): Defaults to `Screen::Loading` (waits for `ResourceHandles::is_all_done()`) and transitions to `Screen::Title`, followed by `PreBattle`, `Squad`, `ChangeUnit`, `ViewUnit`, cutscenes, `Gameplay`, and support screens.
- **`NavigationContext`**: Carries the screen return stack and active chapter/unit/support selection across transitions, paired with fade overlays in [`src/screens/transition.rs`](../src/screens/transition.rs).
- **`Menu`** ([`src/menus/mod.rs`](../src/menus/mod.rs)): Overlays (`Main`, `Settings`, `Credits`, `Pause`) layered above screens. Pressing `Esc` or `P` during `Screen::Gameplay` enters `Pause(true)` and opens `Menu::Pause`.

## Asset Preloading & Embedded Data

- **Runtime assets** ([`src/asset_tracking.rs`](../src/asset_tracking.rs), [`src/assets.rs`](../src/assets.rs)): `GameAssets` is preloaded via `app.load_resource::<GameAssets>()` with a `VisitAssetDependencies` implementation covering fonts, portraits, UI sprites, VFX sprite sheets, music, and SFX.
- **Static data & localization** ([`src/data/`](../src/data), [`src/localization.rs`](../src/localization.rs)): Game tables under `assets/data/*.toml` and translations under `assets/locale/{en,es}/*.toml` are embedded with `include_str!` so native and WebAssembly builds behave identically without async text loading.

## Audio & Save Data

- **Audio** ([`src/audio.rs`](../src/audio.rs)): Message-driven playback (`PlaySfxEvent`, `MusicCommand`) with independent Music and SFX volumes in `SaveData`, dB-to-linear gain conversion, per-effect playback speed, and smooth music fade-out.
- **Persistence** ([`src/save_data.rs`](../src/save_data.rs)): Saves JSON to `save-data.json` on native platforms and `window.localStorage` (`cyber-battle-save-data`) on WebAssembly.

## Viewport Scaling & Custom Shader

- **Portrait scaling** ([`src/main.rs`](../src/main.rs)): `Camera2d` uses `ScalingMode::AutoMin { min_width: 720, min_height: 960 }`, and `sync_ui_scale` adjusts `UiScale` to match the logical window size on desktop and mobile viewports.
- **Portrait dissolve VFX** ([`src/battle/dissolve.rs`](../src/battle/dissolve.rs), [`assets/shaders/portrait_dissolve.wesl`](../assets/shaders/portrait_dissolve.wesl)): Unit defeats render a custom `Material2d` fragment shader whose uniform buffer uses five 16-byte-aligned `vec4<f32>` fields for WebGL2, WebGPU, and native portability.
