# `exe-stamp`

- `axcenity-exe-stamp`: release tooling that writes a Windows program's version resource (product name, version, description) with `editpe`, run by `.github/workflows/release.yml` on the built `.exe`s. Rust leaves none, so Explorer's Details tab would be empty, and code signing checks these details. Topic: `docs/project/releases.md`.
- Never shipped and no engine crates: it only edits files the release builds. Works on any OS, so it's tested on Linux with a stand-in program.
