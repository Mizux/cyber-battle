# Known Issues

For general Bevy issues and workarounds (stuttering web audio, Windows startup white flash, choppy camera/character movement), see the upstream [`bevy_new_2d` Known Issues document](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/known-issues.md).

Below are platform and WebAssembly quirks specifically addressed in **Cyber Battle**:

## Browser Audio Autoplay Policy

Browsers suspend `AudioContext` until the first user interaction.
[`web/index.html`](../web/index.html) wraps `AudioContext` and automatically resumes suspended contexts on the first `pointerdown`, `keydown`, or `touchstart` event.

## `winit` Control-Flow Exception on WebAssembly

On WebAssembly, `winit` throws a sentinel exception (`"Using exceptions for control flow"`) once the browser event loop starts.
[`web/index.html`](../web/index.html) explicitly catches and ignores this error so the loading spinner hides cleanly instead of displaying a false startup failure.

## Touch Devices & MSAA

WebGL2 / mobile GPUs can exhibit artifacts or high frame-time overhead with MSAA enabled on touch devices.
`setup_camera` and `disable_msaa_on_touch` in [`src/main.rs`](../src/main.rs) automatically switch the 2D camera to `Msaa::Off` when touch support is detected at startup (on Wasm) or on the first touch event.

## `wasm-opt` Feature Flags

Running `wasm-opt --all-features` can emit unshipped WebAssembly proposals (such as `compact-imports`) that browsers reject at compile time.
[`.github/workflows/pages.yml`](../.github/workflows/pages.yml) restricts `wasm-opt -Oz` to standard Wasm 2.0 features and verifies the output with `WebAssembly.compile`.

## `getrandom` Backend on WebAssembly

Both `getrandom 0.3` and `0.4` appear in Cyber Battle's Wasm dependency graph.
[`.cargo/config.toml`](../.cargo/config.toml) sets `--cfg getrandom_backend="wasm_js"` for `wasm32-unknown-unknown`; removing or overriding `RUSTFLAGS` without this flag will break Wasm builds.

## Missing `.meta` Files on Static Hosts

Static web hosts (such as GitHub Pages) return `404` for absent `.meta` sidecar files.
`AppPlugin` in [`src/main.rs`](../src/main.rs) sets `AssetMetaCheck::Never` to avoid noisy network errors during asset loading.
