## What and why

<!-- What this changes, and the issue or plan item it comes from. -->

## How it was checked

Nothing runs on a pull request, so say what you ran and on which operating system ([CONTRIBUTING.md](../CONTRIBUTING.md#check-your-change-locally)).

- [ ] `cargo fmt --all`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo nextest run --workspace` (or the crates it touches: `-p axcenity-x`)
- [ ] By hand in the editor or player, if it changes what people see
- Operating system(s):

## Docs

- [ ] The topic file under `docs/` describes the new behaviour
- [ ] The wiki is updated if this changes the architecture, a decision, performance or a known limitation (`python3 scripts/check-wiki.py`)
- [ ] A release note in `releases/unreleased/` if users will notice it
