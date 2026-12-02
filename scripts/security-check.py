#!/usr/bin/env python3
"""Local security checks for the security-hunt method (.claude/skills/security-hunt).

    python scripts/security-check.py surface [--since REF]  boundaries a diff touches
    python scripts/security-check.py tests [--rounds N]     the security test set
    python scripts/security-check.py secrets                credentials in tracked files
    python scripts/security-check.py deps                   advisories (cargo audit / deny)
    python scripts/security-check.py check                  the attack-surface table is valid

The boundaries come from docs/security/attack-surface.md, so the table and
this script can't drift. Nothing here talks to the network except `deps`,
which runs cargo-audit or cargo-deny if they are installed (they fetch the
RustSec advisory database). Local only: no GitHub Actions run this.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SURFACE = ROOT / "docs" / "security" / "attack-surface.md"
CLASSES = ROOT / ".claude" / "skills" / "security-hunt" / "classes.md"
SECRETS_ALLOW = ROOT / "docs" / "security" / "secrets-allow.txt"

# The security test set: (package, test name filter or None for all).
# Each is a seeded or deterministic test that already runs with `cargo test`.
TESTS = [
    ("axcenity-net", "decode_fuzz_tests"),
    ("axcenity-net", "shield_fuzz_tests"),
    ("axcenity-net", "secure_tests"),
    ("axcenity-net", "validation_tests"),
    ("axcenity-collab", "wire_fuzz_tests"),
    ("axcenity-collab", "security_tests"),
    ("axcenity-collab", "files_tests"),
    ("axcenity-relay", None),
    ("axcenity-script", "sandbox_tests"),
    ("axcenity-script", "memory_limit_tests"),
    ("axcenity-updater", None),
    ("axcenity-plugins", None),
    ("axcenity-convert", None),
    ("axcenity-toolbox", "guard"),
    ("axcenity-toolbox", "download"),
    ("axcenity-project", "user_templates"),
    ("axcenity-project", "package"),
    ("axcenity-project", "packed"),
    ("axcenity-shield", None),
]

# Credential shapes. Each is (name, regex). Matches in files or lines listed
# in docs/security/secrets-allow.txt are ignored.
SECRET_PATTERNS = [
    ("GitHub token", r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{36,}\b"),
    ("GitHub fine-grained token", r"\bgithub_pat_[A-Za-z0-9_]{40,}\b"),
    ("Anthropic API key", r"\bsk-ant-[A-Za-z0-9_\-]{20,}"),
    ("OpenAI-style API key", r"\bsk-(?:proj-)?[A-Za-z0-9]{32,}\b"),
    ("AWS access key", r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
    ("Google API key", r"\bAIza[0-9A-Za-z_\-]{35}\b"),
    ("Slack token", r"\bxox[abprs]-[A-Za-z0-9-]{10,}"),
    ("Private key block", r"-----BEGIN (?:RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----"),
    # The comment line alone is in the release workflow; a key has its base64 line after it.
    ("minisign secret key", r"untrusted comment: minisign (?:encrypted )?secret key[^\n]*\r?\n[A-Za-z0-9+/]{100,}={0,2}"),
    ("Steam Web API key", r"(?i)steam[_-]?(?:web[_-]?)?api[_-]?key\s*[:=]\s*['\"]?[0-9A-F]{32}\b"),
    ("Freesound or provider key", r"(?i)(?:freesound|openverse|polyhaven|ambientcg)[_-]?(?:api[_-]?)?(?:key|token)\s*[:=]\s*['\"][A-Za-z0-9]{20,}['\"]"),
]

# Skip binary and generated files when scanning for secrets.
SKIP_SUFFIXES = {
    ".png", ".jpg", ".jpeg", ".webp", ".ktx2", ".dds", ".hdr", ".exr", ".glb", ".gltf",
    ".fbx", ".obj", ".bin", ".ogg", ".wav", ".mp3", ".flac", ".ttf", ".otf", ".woff",
    ".woff2", ".zip", ".gz", ".ico", ".icns", ".blend", ".usdc", ".lock", ".pdf",
}


@dataclass
class Boundary:
    id: str
    name: str
    paths: list[str] = field(default_factory=list)
    classes: list[str] = field(default_factory=list)
    tests: str = ""


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout


def boundaries(text: str | None = None) -> list[Boundary]:
    """Rows of the attack-surface table that start with `| B<n> |`."""
    if text is None:
        text = SURFACE.read_text(encoding="utf-8")
    out = []
    for line in text.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 6 or not re.fullmatch(r"B\d+", cells[0]):
            continue
        out.append(
            Boundary(
                id=cells[0],
                name=cells[1],
                paths=re.findall(r"`([^`]+)`", cells[3]),
                classes=re.findall(r"\bH\d+\b", cells[4]),
                tests=cells[5],
            )
        )
    return out


def class_titles() -> dict[str, str]:
    titles = {}
    for line in CLASSES.read_text(encoding="utf-8").splitlines():
        m = re.match(r"## (H\d+)\. (.+)", line)
        if m:
            titles[m.group(1)] = m.group(2)
    return titles


def touched(files: list[str], table: list[Boundary]) -> dict[str, list[str]]:
    """Boundary ID -> the changed files under its entry points."""
    hits: dict[str, list[str]] = {}
    for b in table:
        for f in files:
            if any(f == p or f.startswith(p.rstrip("/") + "/") for p in b.paths):
                hits.setdefault(b.id, []).append(f)
    return hits


def changed_files(since: str | None) -> list[str]:
    files: set[str] = set()
    if since:
        files.update(git("diff", "--name-only", f"{since}...HEAD").split())
    # Uncommitted work counts too.
    files.update(git("diff", "--name-only", "HEAD").split())
    files.update(git("ls-files", "--others", "--exclude-standard").split())
    return sorted(files)


def cmd_surface(args: argparse.Namespace) -> int:
    table = boundaries()
    titles = class_titles()
    files = changed_files(args.since)
    if not files:
        print("No changed files: nothing new to hunt.")
        return 0
    hits = touched(files, table)
    if not hits:
        print(f"{len(files)} changed files; none under a trust boundary in {SURFACE.relative_to(ROOT)}.")
        print("If a change adds a new way in for outside bytes, add a row there.")
        return 0
    print(f"{len(files)} changed files; {len(hits)} boundaries touched.\n")
    for b in table:
        if b.id not in hits:
            continue
        print(f"{b.id}  {b.name}")
        for f in hits[b.id][:12]:
            print(f"    {f}")
        if len(hits[b.id]) > 12:
            print(f"    ... and {len(hits[b.id]) - 12} more")
        print("  hunt: " + "; ".join(f"{c} {titles.get(c, '?')}" for c in b.classes))
        print(f"  tests: {b.tests}\n")
    unmatched = [f for f in files if f.startswith("crates/") and f.endswith(".rs")
                 and not any(f in v for v in hits.values())]
    if unmatched and args.verbose:
        print("Rust files outside every boundary (check none reads outside input):")
        for f in unmatched:
            print(f"    {f}")
    return 0


def cmd_check(_: argparse.Namespace) -> int:
    table = boundaries()
    titles = class_titles()
    errors = []
    if not table:
        errors.append(f"no boundary rows found in {SURFACE}")
    seen = set()
    for b in table:
        if b.id in seen:
            errors.append(f"{b.id} appears twice")
        seen.add(b.id)
        if not b.paths:
            errors.append(f"{b.id} has no entry-point paths")
        for p in b.paths:
            if not (ROOT / p).exists():
                errors.append(f"{b.id}: {p} doesn't exist")
        for c in b.classes:
            if c not in titles:
                errors.append(f"{b.id}: class {c} isn't in {CLASSES.relative_to(ROOT)}")
    for pkg, _ in TESTS:
        crate = pkg.removeprefix("axcenity-")
        if not (ROOT / "crates" / crate / "Cargo.toml").exists():
            errors.append(f"test set names {pkg}, which has no crates/{crate}")
    for e in errors:
        print(f"error: {e}")
    if not errors:
        print(f"ok: {len(table)} boundaries, {len(titles)} classes, {len(TESTS)} test groups")
    return 1 if errors else 0


def cmd_tests(args: argparse.Namespace) -> int:
    env = dict(os.environ)
    if args.rounds:
        env["AXCENITY_FUZZ_ROUNDS"] = str(args.rounds)
    wanted = set(args.package or [])
    failed = []
    for pkg, name in TESTS:
        if wanted and pkg not in wanted and pkg.removeprefix("axcenity-") not in wanted:
            continue
        cmd = ["cargo", "test", "-p", pkg, "--lib"]
        if pkg in ("axcenity-relay", "axcenity-updater", "axcenity-shield", "axcenity-plugins", "axcenity-convert"):
            cmd = ["cargo", "test", "-p", pkg]
        if name:
            cmd.append(name)
        print("$ " + " ".join(cmd), flush=True)
        if subprocess.run(cmd, cwd=ROOT, env=env).returncode != 0:
            failed.append(" ".join(cmd))
    if failed:
        print("\nFailed:")
        for f in failed:
            print(f"    {f}")
        return 1
    print("\nAll security tests passed.")
    return 0


def allowed() -> tuple[set[str], set[str]]:
    """Files and exact matched strings that are known not to be secrets."""
    files: set[str] = set()
    values: set[str] = set()
    if SECRETS_ALLOW.exists():
        for line in SECRETS_ALLOW.read_text(encoding="utf-8").splitlines():
            line = line.split("#", 1)[0].strip()
            if line.startswith("file:"):
                files.add(line[5:].strip())
            elif line.startswith("value:"):
                values.add(line[6:].strip())
    return files, values


def scan_text(path: str, text: str, allow_values: set[str]) -> list[tuple[str, int, str, str]]:
    hits = []
    for name, pattern in SECRET_PATTERNS:
        for m in re.finditer(pattern, text):
            if m.group(0) in allow_values:
                continue
            number = text.count("\n", 0, m.start()) + 1
            hits.append((path, number, name, m.group(0)))
    return hits


def redact(value: str) -> str:
    return value[:6] + "..." + f"({len(value)} chars)"


def cmd_secrets(_: argparse.Namespace) -> int:
    allow_files, allow_values = allowed()
    files = git("ls-files", "-z").split("\0")
    files += git("ls-files", "-z", "--others", "--exclude-standard").split("\0")
    hits = []
    for f in files:
        if not f or f in allow_files or Path(f).suffix.lower() in SKIP_SUFFIXES:
            continue
        if f.startswith(("vendor/", "target/")):
            continue
        path = ROOT / f
        try:
            if path.stat().st_size > 4 * 1024 * 1024:
                continue
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        hits += scan_text(f, text, allow_values)
    for path, number, name, value in hits:
        print(f"{path}:{number}: {name}: {redact(value)}")
    if hits:
        print(f"\n{len(hits)} possible secrets. Remove and rotate real ones; list test values in "
              f"{SECRETS_ALLOW.relative_to(ROOT)} as `value: ...`.")
        return 1
    print("No credentials found in tracked or new files.")
    return 0


def have(tool: str) -> bool:
    try:
        return subprocess.run(["cargo", tool, "--version"], cwd=ROOT, capture_output=True).returncode == 0
    except OSError:
        return False


def cmd_deps(_: argparse.Namespace) -> int:
    ran = False
    status = 0
    if have("audit"):
        ran = True
        print("$ cargo audit", flush=True)
        status |= subprocess.run(["cargo", "audit"], cwd=ROOT).returncode
    if have("deny"):
        ran = True
        print("$ cargo deny check advisories", flush=True)
        status |= subprocess.run(["cargo", "deny", "check", "advisories"], cwd=ROOT).returncode
    if not ran:
        print("Neither cargo-audit nor cargo-deny is installed. Install one, then run this again:")
        print("    cargo install cargo-audit --locked")
        print("    cargo install cargo-deny --locked")
        print("Both read the RustSec advisory database (https://rustsec.org) against Cargo.lock.")
        return 2
    return 1 if status else 0


def self_test() -> int:
    table = boundaries(
        "| B1 | Net | x | `crates/net/src/wire.rs` `crates/server/src/` | H2 H4 | t |\n"
        "| B2 | Relay | x | `crates/relay/src/` | H6 | t |\n"
        "| not a row |\n"
    )
    assert [b.id for b in table] == ["B1", "B2"], table
    assert table[0].classes == ["H2", "H4"]
    hits = touched(
        ["crates/net/src/wire.rs", "crates/server/src/main.rs", "crates/relay/src/lib.rs",
         "crates/net/src/wire_tests.rs", "crates/relayx/src/lib.rs"],
        table,
    )
    assert hits == {
        "B1": ["crates/net/src/wire.rs", "crates/server/src/main.rs"],
        "B2": ["crates/relay/src/lib.rs"],
    }, hits
    fake = "ghp_" + "A" * 36
    assert scan_text("x", f"token = '{fake}'", set())[0][2] == "GitHub token"
    assert scan_text("x", f"token = '{fake}'", {fake}) == []
    assert scan_text("x", "let key = SecretKey::generate();", set()) == []
    assert redact(fake).startswith("ghp_AA...")
    comment = "untrusted comment: minisign secret key"
    assert scan_text("x", comment + "\n", set()) == []
    key = comment + "\n" + "RWRTY0Iy" * 20 + "\n"
    assert scan_text("x", "a\n" + key, set())[0][1:3] == (2, "minisign secret key")
    print("self-test ok")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    s = sub.add_parser("surface", help="boundaries and hunt classes a diff touches")
    s.add_argument("--since", help="compare against this commit or branch (for example origin/main)")
    s.add_argument("-v", "--verbose", action="store_true", help="also list Rust files outside every boundary")
    t = sub.add_parser("tests", help="run the security test set")
    t.add_argument("--rounds", type=int, help="AXCENITY_FUZZ_ROUNDS for the fuzzers (default 100000)")
    t.add_argument("-p", "--package", action="append", help="only this package (repeatable)")
    sub.add_parser("secrets", help="scan tracked and new files for credentials")
    sub.add_parser("deps", help="RustSec advisories with cargo-audit or cargo-deny")
    sub.add_parser("check", help="check the attack-surface table against the repo")
    sub.add_parser("self-test", help="test this script")
    args = parser.parse_args()
    return {
        "surface": cmd_surface,
        "tests": cmd_tests,
        "secrets": cmd_secrets,
        "deps": cmd_deps,
        "check": cmd_check,
        "self-test": lambda _: self_test(),
    }[args.command](args)


if __name__ == "__main__":
    sys.exit(main())
