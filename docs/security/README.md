# Security testing

How the engine's own code is tested for vulnerabilities. Reporting a vulnerability is [SECURITY.md](../../SECURITY.md).

| Piece | What it is |
|---|---|
| [security-hunt skill](../../.claude/skills/security-hunt/SKILL.md) | The method agents follow: rules of engagement (our code only, run locally), the hunt loop, proof as a failing test, the validation gate, severity, evidence hygiene, variant hunting |
| [Hunt classes](../../.claude/skills/security-hunt/classes.md) | H1–H16: what each vulnerability class looks like in this engine, where to look, past findings, the test that proves it |
| [attack-surface.md](attack-surface.md) | Trust boundaries B1–B16: attacker, entry points, classes, existing tests. Read by the script |
| [ledger.md](ledger.md) | Open and fixed findings with their regression tests, coverage per boundary, the hunt log |
| `scripts/security-check.py` | Local checks: `surface --since REF` (boundaries a diff touches), `tests` (the security test set; `--rounds N` for longer fuzzing), `secrets`, `deps` (cargo-audit or cargo-deny if installed), `check` (the table matches the repo), `self-test` |
| [secrets-allow.txt](secrets-allow.txt) | Test fixtures the secrets scan ignores |

## When to hunt

- **A change that touches a boundary**: before opening the PR, `python scripts/security-check.py surface --since origin/main`, hunt the listed classes for the changed code, and put security notes in the PR body.
- **After a run of feature work**: a regression hunt from the ledger's last-hunt commit.
- **When asked for a sweep**: the ledger's "Not yet hunted" cells, highest-severity boundaries first (B6, B1, B9, B11, B8).

Everything runs locally. No GitHub Actions workflow runs these checks, in keeping with the [development policy](../development-policy.md).

## Fuzzing

The decoders' fuzzers are plain seeded loops in ordinary tests (`net` `decode_fuzz_tests`, `shield_fuzz_tests`, `collab` `wire_fuzz_tests`), so they need no nightly toolchain or extra crate and run with every `cargo test`. `AXCENITY_FUZZ_ROUNDS` sets the rounds (100,000 by default); `security-check.py tests --rounds 2000000` is a long run. New fuzzers follow the same pattern (`Rng`, `mutate` in `crates/net/src/decode_fuzz_tests.rs`).

## Origin

The method adapts [Claude-BugHunter](https://github.com/elementalsouls/Claude-BugHunter) (Sachin Sharma; skill content CC BY 4.0, code MIT) from web bug bounty to a Rust engine: its 7-question validation gate, layer-ordering trap, coverage discipline, diff-based regression hunting, variant hunting and evidence hygiene. Its web, cloud and enterprise attack material, scanners and live-target tooling aren't used: they test other people's systems, and this repository tests only its own code. No code was copied. Attribution is in [NOTICE](../../NOTICE).
