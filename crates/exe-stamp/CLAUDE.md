# `exe-stamp`

- `axcenity-exe-stamp`: release tooling that writes a Windows program's version resource (product name, version, description) with `editpe`, run by `.github/workflows/release.yml` on the built `.exe`s before they're signed. Code signing (SignPath) refuses a program whose details are missing or don't match. Topic: `docs/project/code-signing.md`.
- Never shipped and no engine crates: it only edits files the release builds. Works on any OS, so it's tested on Linux with a stand-in program.
