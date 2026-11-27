# Realmforge

Original turn-based fantasy strategy game for macOS, in Rust. Local play only: single player vs computer and hot-seat. No networking of any kind.

## Layout
- `crates/core` (`realm-core`): shared types (ids, `Resources`, `Hex`, `Tile`, `UnitStats`, `Army`, `Hero`, `Player`, `Date`, spells). The contract between crates; change only on purpose.
- `crates/content`: factions, units, buildings, spells, heroes as RON data + loader.
- `crates/combat`: hex battle rules and battle AI. Pure logic.
- `crates/adventure`: adventure map, generation, pathfinding, turns. Pure logic.
- `crates/town`: buildings, recruitment, growth, income. Pure logic.
- `crates/game` (`realm-game`): `GameSession`, the only place the rule crates meet: new game, move, build, recruit, hire, end turn, battles, saves. Pure logic.
- `crates/ai` (`realm-ai`): computer player; `play_turn(&mut GameSession) -> AiStatus`.
- `crates/app` (`realmforge` binary): macroquad UI. `app.rs` holds `App` and the `Screen` state machine; `world/` draws every screen but battles; `battle/` draws battles; `art.rs` loads the painted art and `audio.rs` the sound at run time.
- Art is our own: generated locally from `assets-src/gen/manifest.py` (`batch.py`), processed by `post.py` into `crates/app/assets/art/`. Sound is synthesized by `tools/audio/synth.py`. See ASSETS.md.
- `./build.sh` installs `~/Applications/Realmforge.app`.

## Rules
- Logic crates never render, never touch the filesystem except `content`'s loader, and take an explicit seeded RNG (`rand_chacha::ChaCha8Rng`) so results are reproducible.
- All content is original. Do not use names, factions, creatures, heroes, stats tables, maps, art or text from Heroes of Might and Magic or any other existing game.
- Verify with `cargo test --workspace` and `cargo clippy --workspace -- -D warnings`.
