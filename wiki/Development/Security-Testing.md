---
title: Security testing
type: guide
status: current
verified: 2026-12-02
verified_commit: c1f3d6d
source: [.claude/skills/security-hunt/SKILL.md, .claude/skills/security-hunt/classes.md, scripts/security-check.py, docs/security/attack-surface.md, docs/security/ledger.md, crates/net/src/decode_fuzz_tests.rs, crates/collab/src/wire_fuzz_tests.rs]
docs: [docs/security/README.md, SECURITY.md]
tags: [development, testing, security]
---

# Security testing

> [!summary]
> Vulnerability hunting in the engine's own code follows the **security-hunt** method (`.claude/skills/security-hunt/`, added 2026-12-02), adapted from Claude-BugHunter's web bug-bounty method to a Rust engine. The attack surface is sixteen trust boundaries (B1–B16 in `docs/security/attack-surface.md`), each with the vulnerability classes that apply (H1–H16) and the tests that already guard it. A finding is real only when a test drives the real entry point with hostile input and fails; it then passes a seven-question gate, is recorded in `docs/security/ledger.md` with an `SH-NNN` ID, fixed at the boundary, and its variants are hunted in sibling code. `scripts/security-check.py` runs the local checks. Everything is local: no GitHub Actions workflow runs it ([ADR-0018](../Architecture/Architecture-Decisions/ADR-0018-Actions-For-Release-Tags-Only.md)).

## How a hunt runs

```mermaid
flowchart LR
  L[Ledger: last hunt, open cells] --> S["security-check.py surface --since REF"]
  S --> P[Pick boundary x class]
  P --> T[Trace entry to sink]
  T --> F[Failing test]
  F --> G{7-question gate}
  G -- killed --> P
  G -- kept --> R[Ledger row SH-NNN]
  R --> X[Fix at the boundary]
  X --> V[Variants in sibling code]
  V --> P
```

- **Modes**: change review (the boundaries a diff touches), regression (changed since the last hunt, plus every fixed finding's test), sweep (every "not yet hunted" cell), focused (one boundary or class).
- **Proof is a test.** The web method's "copy-paste HTTP request" becomes a `#[test]` that sends the hostile bytes, file or script through the real entry point and asserts the safe outcome. No test, no finding: it stays a lead.
- **The layer-ordering trap**: a decoder's error proves nothing about the checks after it; probe each layer with the smallest well-formed input. SEC-011 (password checked before the rate limit) was this.
- **Variants**: the same pattern is searched for in every sibling (the other unpackers, client and server sides, editor and player). SEC-010 was one archive bug in four unpackers.
- **Scope**: only this repository's code, run locally against loopback, temp folders and the existing fakes (`apply::Host`, `http::Fixture`, `steam::fake`). Never other people's hosts or services.

## Local checks

| Command | Does |
|---|---|
| `python scripts/security-check.py surface --since origin/main` | Maps changed files to boundaries (reads the attack-surface table's backticked paths) and lists the classes and tests for each |
| `python scripts/security-check.py tests [--rounds N]` | The security test set: `net` and `collab` fuzzers, `secure_tests`, sandbox and memory cap, relay, updater, plugins, archive guards, Shield. `--rounds` sets `AXCENITY_FUZZ_ROUNDS` |
| `python scripts/security-check.py secrets` | Credential patterns (GitHub, Anthropic, OpenAI-style, AWS, Google, Slack, private keys, minisign secret keys, provider keys) in tracked and new files; fixtures listed in `docs/security/secrets-allow.txt` |
| `python scripts/security-check.py deps` | `cargo audit` or `cargo deny check advisories` when installed; neither is a project dependency |
| `python scripts/security-check.py check` / `self-test` | The table's paths and classes exist; the script's own tests |

Fuzzers are seeded loops inside ordinary tests (`crates/net/src/decode_fuzz_tests.rs`, `crates/collab/src/wire_fuzz_tests.rs`), not `cargo-fuzz`, so they need no nightly toolchain and run with every `cargo test` (see [Testing strategy](Testing-Strategy.md)).

## Where things stand

The 2026-11-22 and 2026-12-01 audits' security findings (SEC-001 to SEC-012 and the networking EA items) were all fixed by PRs #584–#622 and #681; the ledger maps each to its regression tests. The ledger's coverage table lists the cells no one has hunted yet, for example asset importers (OBJ and FBX through the C library ufbx, images, audio) with hand-made broken files but no fuzz loop (B12).

## Hunts

| Date | Mode | Found | PR |
|---|---|---|---|
| 2026-12-02 | Focused: relay (B3), USD import (B12) | SH-001 Low: a bound address's repeated `Bind`s were answered at any rate (reflection); SH-002 Medium: USD texture paths read files outside the model's folder, devices and network shares; SH-003 Medium: USD layer references opened pipes, devices and shares. All fixed with tests that fail on the old code. Relay fuzzers added | first hunt PR |

## Related

- [Testing strategy](Testing-Strategy.md) · [Networking](../Engine-Systems/Networking.md) · [MCP server](../Editor/MCP-Server.md) · [Release process](Release-Process.md)
- `SECURITY.md` (reporting), `docs/research/shield.md` (anti-cheat threat model)
