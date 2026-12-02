---
name: security-hunt
description: Hunts security vulnerabilities in Axcenity Engine's own code and records what was tested. Use when asked to security-test, look for vulnerabilities, review a change or PR for security, re-test after fixes ("what changed since the last hunt?"), or extend fuzzing. Covers the attack-surface map, hunt classes adapted to a Rust engine (archives, decoders, identity, sandbox, MCP, release), proof as a failing test, a validation gate, the findings ledger and variant hunting.
---

# Security hunt

A method for finding real vulnerabilities in **this repository's code**, adapted from Claude-BugHunter (credit and licence at the end). Its web bug-bounty material is translated to a desktop engine: the "request" is bytes a peer, a file or a script can hand us, and the proof is a test.

## Rules of engagement

- **Our code only.** Targets are the crates in this repo, run locally: loopback sockets, temp folders, fake hosts (`apply::Host`, `http::Fixture`, `steam::fake`). Never scan, probe or send payloads to a third-party host, a real player, a Steam or GitHub service, or Paul's machines beyond running the repo's own tests there.
- **Third-party code** (wgpu, mlua/Luau, ufbx, zip, rustls...) is in scope only where *we* feed it input. A suspected upstream bug is written up for Paul; never report it upstream or publish a PoC without his go.
- **No secrets in evidence.** Tests and ledger rows use made-up tokens, keys and names. No real GitHub tokens, minisign keys, Steam IDs, user names or home paths (`/home/<name>`, `C:\Users\<name>`). See [evidence](#evidence).
- **No disclosure.** Findings stay in the PR and `docs/security/ledger.md` until fixed. A finding that is still open and Critical or High goes to Paul in the thread, not into a public PR body, until the fix PR is up (the repo is public).

## Start here

1. Read `docs/security/ledger.md` (what was tested, open findings, last hunt's commit) and `docs/security/attack-surface.md` (every trust boundary, its entry points and existing tests).
2. Run `python scripts/security-check.py surface --since <last hunt commit>` (or `--since origin/main` for a PR). It maps changed files to boundaries and hunt classes, so a re-run spends time on new surface, not ground already cleared.
3. Pick the mode:
   - **Change review**: the boundaries the diff touches, every class listed for them.
   - **Regression**: boundaries changed since the last hunt, plus every fixed finding's regression test still present and passing.
   - **Sweep**: every boundary × class cell in the ledger that says `not yet` or is older than its code.
   - **Focused**: one boundary or one class, as asked.

## The hunt loop

For each boundary × class cell:

1. **Trace entry to sink.** Start where untrusted bytes enter (the attack-surface row) and follow them to what they control: a path written, an allocation sized, an identity trusted, a script run, a command line, a lock held. Read the real code; don't infer from names.
2. **Use the class guide.** [classes.md](classes.md) lists, per class, what to look for in Axcenity, `rg` patterns, past findings (SEC/EA IDs) and the test shape that proves it.
3. **Prove it with a test** (the gate's Q1). Write the smallest `#[test]` that drives the real entry point with hostile input and asserts the safe outcome (an error, a refusal, a cap). It must **fail on the current code**. If you can't write it, it isn't a finding yet: record it as a lead.
4. **Run the gate** below. Kill what fails; keep hunting the next cell.
5. **Record** every cell you finished in the ledger: `tested` (with the test that covers it), `n/a` (why), or a finding ID.
6. **Fix** in a separate commit: the failing test turns green, nothing else changes behaviour. Fix at the boundary (validate and bound where bytes enter), not deep inside.
7. **Hunt variants.** A bug is rarely alone. Search for the same pattern in sibling code: the other archive unpackers, the other decoders of the same format, the client and the server side, the editor and the player. "Fixed in one unpacker, missed in three" is how SEC-010 happened.

A killed finding ends that finding, not the hunt. Discipline is about the correctness of findings, not about doing fewer checks: finish the cells you picked.

## The validation gate

Ask in order; one "no" kills the finding (or downgrades it where noted).

1. **Can an attacker do it, step by step?** Who is the attacker (another player, a game's host, a Collaborate host or member, a downloaded project, model or plugin, a release mirror, a prompt in a file an MCP client reads), what exact bytes or file do they send, and what happens? The failing test is the answer.
2. **Is it a real trust boundary?** It must cross one in `attack-surface.md`. A project's own scripts doing what their author wrote, or an attacker who already controls the computer, is out of scope (`SECURITY.md`).
3. **Is the root cause in our code?** If it is purely upstream, it is a dependency note, not our finding (but our missing bound around it is ours).
4. **Does it need access the attacker can't get?** "The host can kick players" is the host's right. "A player can make the host kick someone" is a finding.
5. **Is it already known or decided?** Check the ledger, `docs/engineering/audit/TECHNICAL_DEBT_REGISTER.md` (SEC), `docs/research/engineering-audit/findings.md` (EA), the Shield docs and the ADRs. A documented trade-off (for example UserId keys being trust-on-first-use outside Steam) is not a new finding.
6. **Is the impact proven, not just possible?** A file written outside the folder, a process killed by allocation, a token sent to the wrong host. "Could potentially" is a downgrade, not a finding.
7. **Is it a never-a-finding class?** See below.

**The layer-ordering trap.** An error does not prove the check after it ran. A malformed packet rejected by the decoder says nothing about whether the rate limit or the password check comes first. Probe each layer with the smallest *well-formed* input that reaches it. This was a real bug here: the join password was checked before the token rate limit (SEC-011).

**Never a finding on its own:** a panic in a test-only path; `unwrap` on data we wrote ourselves in the same process; a debug log of a non-secret; a missing hardening flag with no exploit; slow performance without a resource bound being crossed; a theoretical timing side channel without a measurement.

## Severity

| Level | Means here | Example |
|---|---|---|
| Critical (P0) | Code execution or file write on another person's computer, or theft of their credentials, without them doing anything unusual | Collaborate host writes `plugins/x/init.lua` on a member (SEC-001 with SEC-002) |
| High (P0/P1) | Take over another player's identity or saves; crash or hang any host or server remotely; bypass Shield or a signature check | UserId spoofing to the admin console (SEC-003) |
| Medium (P1/P2) | Needs a user action (open a project, install a plugin) or a position on the path (same LAN, the relay); bounded denial of service | Zip bomb in a template (SEC-010) |
| Low (P2/P3) | Leaks non-secret internals; hardening a proven gap that has no attack yet | A file path in an error sent to a peer |

## Evidence

- Ledger and PR text: name the file and line, the attacker, the input and the outcome. Quote the test name.
- Redact: tokens, keys, passwords, Steam IDs, user names, home paths, IP addresses other than loopback or documentation ranges (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24).
- Run `python scripts/security-check.py secrets` before pushing.

## Report

One ledger row per finding (`SH-NNN`), and in the PR body per finding: title as `[Class] in [file or system] lets [attacker] [impact]`, severity, the failing-then-passing test, the fix in one or two sentences, and the variants checked. Then update `docs/security/ledger.md`'s coverage table and "last hunt" commit, and the wiki ([Security testing](../../../wiki/Development/Security-Testing.md)) if the method or a boundary changed.

## Local checks

`python scripts/security-check.py` with:

- `surface [--since REF]`: boundaries and classes a diff touches.
- `tests [--rounds N]`: the security test set (fuzzers, sandbox, archive, identity, Shield abuse), with `AXCENITY_FUZZ_ROUNDS=N` for longer fuzzing.
- `secrets`: credential patterns in tracked files.
- `deps`: `cargo audit` / `cargo deny check advisories` if installed (they aren't vendored; the script says how to install).

Nothing here runs on GitHub Actions; these are local checks like the rest of the project's tests.

## Credit

Adapted from [Claude-BugHunter](https://github.com/elementalsouls/Claude-BugHunter) by Sachin Sharma: the 7-question gate, layer-ordering trap, coverage discipline, regression (diff-based) hunting, variant hunting and evidence hygiene, rewritten for this engine. Its skill content is licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/); changes were made. No code was copied.
