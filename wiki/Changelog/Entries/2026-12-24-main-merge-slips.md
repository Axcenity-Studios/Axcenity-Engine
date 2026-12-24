---
date: 2026-12-24
by: Claude
---
- **Slips from the 2026-12-24 merges fixed.** `cargo fmt --all --check` passes again: module lines merged out of order in `editor/src/app.rs` and `procedural/src/lib.rs`, and lines in four test files, are formatted. `releases/unreleased/cut-out-clusters.toml` and `closed-rooms-dark-without-gi.toml` said `subsystem = "rendering"`, which `axcenity-release check` refuses, so it now says `renderer` (the editor already skips such a note since #1340). The eye-view test in `crates/player/src/eyes_tests.rs` masked a `u16` joint index with `0xffff`, which clippy refuses as having no effect, so it now reads the index as it is. Tree Studio's Oak recipe asked for the leaf look "Broad (any colour)", which the US-spelling pass renamed "Broad (any color)", so every test that grew a tree panicked; it now asks for the new name. No behaviour changed.
