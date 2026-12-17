# Realmforge

Realmforge is an original turn-based fantasy strategy game written in Rust. You lead heroes and armies across an adventure map, grow towns, recruit creatures and fight hex-grid battles against computer opponents or against another player on the same machine. Play is local only: single player against the computer, or hot-seat. The game has no networking. All factions, creatures, heroes, spells and text are original. The game targets macOS, and a browser (wasm) build is also supported.

## Features

- Three factions: Emberkin, Tidewardens and Thornfolk, each with its own units, buildings and music.
- Content defined as RON data files: units, buildings, upgrades, spells, heroes, artifacts, item sets, weekly events and scenarios.
- Generated adventure maps with fog of war, pathfinding, a surface and an underground layer, water and boats, and map sites and landmarks.
- Three authored scenarios (`beneath_the_cairn`, `hollowmere_ransom`, `saltreach_light`) in addition to generated maps.
- Towns with buildings, recruitment, creature growth and income.
- Hex-grid battles with spells, sieges and walls, and an auto-resolve option.
- Computer player at Easy, Normal and Hard difficulty.
- Hot-seat play with a handover screen between turns.
- Saves, with autosave rotation.
- Painted art and synthesized music and sound effects, loaded at run time.

## Requirements

- A recent stable Rust toolchain (edition 2021).
- macOS for the packaged app (`build.sh`). The code also builds with `cargo` on other desktop platforms through macroquad, but only macOS is what the project targets. I could not confirm other platforms from the repository.
- For the web build: the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`), `zip`, and a prior `cargo fetch` or build so that the macroquad sources exist in the Cargo registry.

## Build, run and test

Run from the repository root.

```sh
# Run the game from source (art and audio are found under crates/app/assets)
cargo run --release -p realmforge

# Install an ad-hoc signed app bundle as ~/Applications/Realmforge.app (macOS)
./build.sh

# Tests and lints for the whole workspace
cargo test --workspace
cargo clippy --workspace -- -D warnings
```

### Web (wasm)

```sh
./build-web.sh
```

This compiles the `realmforge` crate for `wasm32-unknown-unknown` and writes `dist-web/` and `dist-web.zip`: the `.wasm` file, macroquad's JS loader, `web/index.html`, `web/realm_storage.js`, the art and audio folders, and the font licence (`Fonts-OFL.txt`). The loader is copied from the macroquad version in `Cargo.lock`, so the script needs macroquad's sources in the local Cargo registry. Serve `dist-web/` over HTTP, for example with `python3 -m http.server -d dist-web`. The `.cargo/config.toml` in the repository passes `--allow-undefined` to the linker for the wasm target, which the JS imports need.

### Simulation tools

Two examples in `realm-game` play computer-versus-computer games for balance and robustness checks:

```sh
cargo run --release -p realm-game --example sim [-- --seeds N --multi-seeds N --max-day N]
cargo run --release -p realm-game --example replay -- SAVE.json [--days N]
```

`sim` also accepts `--trace`, `--seed-base`, `--wipe`, `--idle` and `--difficulty 0|1|2`; see the header of `crates/game/examples/sim.rs`.

## Controls

Found in the source; this list may be incomplete.

Adventure map:

| Input | Action |
|---|---|
| Arrow keys, `W` `A` `D`, mouse at the screen edge | Scroll the map |
| `+` / `=` / Page Up, `-` / Page Down, mouse wheel | Zoom in and out |
| `B` | Switch between the surface and underground layer |
| `Space`, `Esc`, `Enter` or a click | Skip an animation or message |
| `M` | Toggle sound |

Battle:

| Key | Command |
|---|---|
| `W` | Wait |
| `D` | Defend |
| `C` | Cast a spell; `1`-`9` pick a spell |
| `R` | Retreat |
| `A` | Auto-resolve |
| `Enter` or `Y` | Confirm |
| `Esc` or `N` | Cancel |
| Shift while attacking | Melee instead of ranged attack |

The remaining interaction is by mouse.

## Workspace layout

| Crate | Package | Role |
|---|---|---|
| `crates/core` | `realm-core` | Shared types: ids, resources, hex coordinates, tiles, unit stats, armies, heroes, players, dates, spells. |
| `crates/content` | `realm-content` | Factions, units, buildings, spells, heroes, artifacts and scenarios as RON data (`data/`) and the loader. |
| `crates/combat` | `realm-combat` | Hex battle rules and battle AI. Pure logic. |
| `crates/adventure` | `realm-adventure` | Adventure map, generation, pathfinding, turns. Pure logic. |
| `crates/town` | `realm-town` | Buildings, recruitment, growth, income. Pure logic. |
| `crates/game` | `realm-game` | `GameSession`, where the rule crates meet: new game, move, build, recruit, hire, end turn, battles, saves. Includes the `sim` and `replay` examples. |
| `crates/ai` | `realm-ai` | Computer player, entry point `play_turn(&mut GameSession)`. |
| `crates/app` | `realmforge` | The macroquad application: screens, battle and map drawing, art and audio loading, settings. |

Other directories:

| Path | Contents |
|---|---|
| `tools/audio/` | Python scripts that synthesize the music and sound effects. |
| `tools/icon.sh` | Builds the macOS icon. |
| `web/` | HTML page and storage shim for the web build. |
| `itch/` | Store page images. |
| `ASSETS.md` | Provenance and licences of art, sound and fonts. |

The logic crates do not render and take an explicit seeded `ChaCha8Rng`, so results are reproducible.

## Saves and settings

On macOS saves and `settings.json` are stored in `~/Library/Application Support/Realmforge`. In the browser build they use a `/saves` virtual path kept in the page's `localStorage` (`crates/app/src/vfs.rs`, `web/realm_storage.js`).

## Assets and credits

- Art: generated for this project with the Z-Image-Turbo model (Apache 2.0) from prompts in `assets-src/gen/manifest.py`, then processed by `assets-src/gen/post.py` into `crates/app/assets/art/`. No third-party art is used.
- Sound: synthesized from code by `tools/audio/synth.py`; no samples.
- Font: Alegreya Sans, by The Alegreya Sans Project Authors (Huerta Tipográfica), SIL Open Font License 1.1. The licence text is `crates/app/assets/font-alegreya/OFL.txt`. The font files are modified as described in `ASSETS.md` (lining figures made the default). It is the only third-party asset that ships with the game. Full details are in `ASSETS.md`.

## License

The code and the game's own content are released under the [MIT License](LICENSE), Copyright (c) 2026 Marcel Carabin. The Alegreya Sans font keeps its own licence (SIL OFL 1.1, see above); the art and sound are original to this project.
