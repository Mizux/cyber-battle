# Genso Battle

Touhou Project fangame with Terra Battle-inspired mechanics built with Rust and [Bevy](https://bevyengine.org/) (ported from the original Godot 3.5.1 release, [available on itch.io](https://illusorybread.itch.io/genso-battle)).

## Running

```bash
cargo run
```

To run the test suite:

```bash
cargo test
```

## Web Build (WebAssembly / GitHub Pages)

Install the WASM target and `wasm-bindgen-cli` (matching the `wasm-bindgen` version in `Cargo.lock`):

```bash
rustup target add wasm32-unknown-unknown
cargo build --profile wasm-release --target wasm32-unknown-unknown
wasm-bindgen --out-dir dist --out-name genso-battle --target web --no-typescript \
  target/wasm32-unknown-unknown/wasm-release/genso-battle.wasm
cp web/index.html icon.png dist/
cp -r assets dist/assets
```

Then serve `dist/` with any static HTTP server (e.g. `python3 -m http.server --directory dist`).
Pushes to `main` also build and deploy this static bundle automatically via `.github/workflows/pages.yml` (enable **Settings → Pages → Source: GitHub Actions** in your repository).

## License

The source code files (`.rs`) belonging to this project are licensed under the MIT license.

The license for the assets varies, please see the following subsections for more information.

The story text belongs to [Manwad](https://minmaximalistgames.itch.io/).

## Credits

- [Manwad](https://minmaximalistgames.itch.io/): Writing.
- [Panchamon](https://www.instagram.com/pancha_mon/): Character art.
- [Saishoo](https://saishoo.itch.io/): Music.
- [illusorybread / ax9880](https://illusorybread.itch.io/): Programming, UI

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
