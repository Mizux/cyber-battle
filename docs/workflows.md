# Workflows

Cyber Battle uses GitHub Actions workflows in [`.github/workflows/`](../.github/workflows) for CI, continuous GitHub Pages deployment, and versioned multi-platform releases.
For general GitHub Actions guidance (branch rulesets, private repository minute limits, itch.io credentials, and GitHub Pages UI screenshots), see the upstream [`bevy_new_2d` Workflows documentation](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/workflows.md).

## CI ([`.github/workflows/ci.yml`](../.github/workflows/ci.yml))

Runs on pushes to `main`, pull requests, and manual `workflow_dispatch`, structured into parallel jobs modeled on `bevy_new_2d`:

- **Format**: Runs `cargo fmt --all -- --check`.
- **Docs**: Runs `cargo doc --locked --workspace --profile ci --all-features --document-private-items --no-deps` with `RUSTDOCFLAGS=-Dwarnings`.
- **Clippy lints**: Runs `cargo clippy --locked --workspace --all-targets --profile ci --all-features` with `RUSTFLAGS=-Dwarnings`.
- **Bevy lints**: Runs [`bevy_lint`](https://thebevyflock.github.io/bevy_cli/bevy_lint/) via `TheBevyFlock/bevy_cli/bevy_lint@main` (`--locked --workspace --all-targets --profile ci --all-features`).
- **Tests** (`ubuntu-latest`, `macos-latest`, `windows-latest`, with `RUSTFLAGS=-Dwarnings` and `--profile ci`):
  - Runs `cargo test --locked --workspace --all-targets --profile ci --no-fail-fast`.
  - Also runs `cargo test --locked --workspace --all-targets --no-default-features --profile ci --no-fail-fast` on Linux to verify non-dev/release code paths.
- **Check web**: Checks `wasm32-unknown-unknown` with `getrandom_backend="wasm_js"` for both release (`--no-default-features`) and web dev (`--no-default-features --features dev`) feature sets.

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

## Cross-Platform Releases ([`.github/workflows/release.yml`](../.github/workflows/release.yml))

Triggered manually via **Actions → Release → Run workflow** with a version tag (e.g. `v0.1.0`):

- Builds optional release packages for **Linux** (`.zip`), **Windows** (`.zip`), **macOS** (universal `x86_64` + `aarch64` `.dmg`), and **Web** (`.zip`, using the same `Cargo.lock`-pinned `wasm-bindgen` and Wasm 2.0 `wasm-opt` pipeline as `pages.yml`).
- Uploads all built packages as workflow artifacts (1-day retention) and, when `upload_to_github` is checked, creates or updates the corresponding GitHub Release via `gh release`.
- Supports optional [itch.io](https://itch.io) deployment via `butler`: uncomment `itch_page: mizux/cyber-battle` in `release.yml`, add the `BUTLER_CREDENTIALS` secret (see [`bevy_new_2d`'s itch.io setup guide](https://github.com/TheBevyFlock/bevy_new_2d/blob/main/docs/workflows.md#set-up-itchio-deployment)), and check `deploy_to_itch` when running the workflow.
