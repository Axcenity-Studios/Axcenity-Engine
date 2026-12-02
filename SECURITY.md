# Security Policy

## Reporting a vulnerability

Please **don't** report a security problem in a public issue.

- Preferred: GitHub's private reporting, from the repository's **Security** tab, **Report a vulnerability**.
- Or: [axcenity.com/report](https://axcenity.com/report).

Include what is affected, the version (the editor's Help ▸ About, or `--version`), the operating system, and the steps to reproduce it. A proof of concept helps.

The maintainers aim to acknowledge a report within 7 days, keep you informed while it is fixed, and credit you in the release notes unless you would rather not be named.

## Supported versions

Axcenity is in alpha. Security fixes go into the latest release on each channel; older releases don't get fixes. Update with the editor's built-in updater or from the [releases page](https://github.com/Axcenity-Studios/Axcenity-Engine/releases).

## Scope

In scope, among others:

- The Luau script sandbox: a game's or plugin's script reaching files, processes or the network beyond what its API allows.
- Multiplayer: the netcode handshake, connect tokens and TLS, the relay, and anything a player can make a host do (`crates/net`, `crates/relay`).
- Team Create and Collaborate: the collaboration server, invites, roles and keys (`crates/collab`, `crates/collab-server`, `crates/repo`).
- The updater: downloads, checksum and minisign signature checks, unpacking (`crates/updater`, `crates/release`).
- Asset downloads in the Depot (Toolbox), and opening untrusted projects, models and saves.

Out of scope: a project's own scripts doing what their author wrote, problems that need an attacker who already controls the computer, and third-party services the engine only links to.

## How we test

The maintainers hunt for vulnerabilities in these areas with a written method, a map of every trust boundary and a ledger of what was tested and fixed: [docs/security/](docs/security/README.md).
