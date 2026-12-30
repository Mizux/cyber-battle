# Documentation

Internal development, architecture, and content-authoring guides for **Cyber Battle**.

| Document | Description |
| --- | --- |
| [Adding a New Unit](./adding-a-unit.md) | Step-by-step guide to adding playable units, `1×1` enemies, and `2×2` bosses (required art sizes, `CharacterId`, `characters.toml`, localization, AI, chapters, and tests) |
| [Design Notes](./design.md) | Cyber Battle architecture: app entry & headless tests, system ordering, screens/menus, asset preloading, audio, save data, viewport scaling, and shaders |
| [Tooling](./tooling.md) | Build features, dev tools, faster local builds (`.cargo/config_fast_builds.toml`), and WebAssembly CLI tooling |
| [Workflows](./workflows.md) | GitHub Actions CI checks, GitHub Pages Wasm deployments, and release workflows |
| [Known Issues](./known-issues.md) | Platform and WebAssembly quirks handled by Cyber Battle (audio autoplay, `winit`, touch MSAA, `wasm-opt`, `getrandom`) |
