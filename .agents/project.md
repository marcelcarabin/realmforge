# Realmforge worker rules

Repo: Cargo workspace for an original Rust strategy game (see CLAUDE.md, read it first).

- Edit ONLY the files your task names as owned. Never edit `crates/core`, the root `Cargo.toml` `[workspace]` member list, or another worker's crate. If you need a change in `realm-core`, stop and report BLOCKED with the exact change you need.
- You may add dependencies to your own crate's Cargo.toml. Prefer `workspace = true` deps listed in the root `[workspace.dependencies]` (serde, serde_json, ron, rand, rand_chacha). No networking crates, no async runtimes.
- Everything must be original: no names, creatures, factions, heroes, numbers or text from Heroes of Might and Magic or any other game.
- No `unsafe`, no `unwrap()` in non-test code paths that handle content or player input (return `Result`/`Option`).
- Done means: `cargo test -p <your crate>` and `cargo clippy -p <your crate> -- -D warnings` both pass, and the work is committed on your branch with a clear message.
- Public API gets short doc comments. Keep modules small and focused.
