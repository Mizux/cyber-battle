# Workflows

Cyber Battle uses GitHub Actions workflows in [`.github/workflows/`](../.github/workflows) for CI and WebAssembly deployment.
For general GitHub Actions guidance (branch rulesets, private repository minute limits, or optional desktop/itch.io release pipelines), see the upstream [`bevy_new_2d` Workflows documentation](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/workflows.md).

## CI ([`.github/workflows/ci.yml`](../.github/workflows/ci.yml))

Runs on pushes to `main`, pull requests, and manual `workflow_dispatch`:

- **Format**: Runs `cargo fmt --all -- --check`.
- **Build & Test** (`ubuntu-latest`, `macos-latest`, `windows-latest`, with `RUSTFLAGS=-Dwarnings` and `--profile ci`):
  - Runs `cargo clippy --locked --all-targets --profile ci` (Linux).
  - Builds all targets with `cargo build --locked --all-targets --profile ci`.
  - Runs the test suite with default features (`dev_native`) on all OSes, and with `--no-default-features` on Linux to verify non-dev/release code paths.
- **Check WebAssembly Build**: Runs `cargo check --locked --no-default-features --profile ci --target wasm32-unknown-unknown` with `getrandom_backend="wasm_js"`.

## GitHub Pages CD ([`.github/workflows/pages.yml`](../.github/workflows/pages.yml))

Runs on pushes to `main` and manual `workflow_dispatch`:

1. Builds the WebAssembly binary with `--locked --no-default-features --profile web-release --target wasm32-unknown-unknown`.
2. Reads the exact `wasm-bindgen` crate version from `Cargo.lock` and installs the matching `wasm-bindgen-cli` version.
3. Generates the JS/Wasm bundle into `dist/` and runs `wasm-opt -Oz` with an explicit WebAssembly 2.0 feature set (avoiding `--all-features`, which can emit unshipped proposals rejected by browsers).
4. Validates `dist/cyber-battle_bg.wasm` with `WebAssembly.compile` in Node.js.
5. Copies [`web/index.html`](../web/index.html), [`icon.png`](../icon.png), and [`assets/`](../assets) into `dist/`, creates `dist/.nojekyll`, and deploys via GitHub Pages.

### Enabling GitHub Pages

In your repository settings, navigate to **Settings → Pages → Build and deployment** and set **Source** to **GitHub Actions**.
See the [`bevy_new_2d` GitHub Pages setup section](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/workflows.md#set-up-github-pages-deployment) for screenshots and branch environment instructions.
