---
title: "ADR-0065: The editor signs in to axcenity.com by a code approved in the browser, and syncs projects with private cloud projects by hand"
type: adr
adr: 65
adr_status: Accepted
date: 2026-12-22
supersedes:
superseded_by:
affects: [cloud, repo, editor]
source: [crates/cloud/src/sync.rs, crates/cloud/src/signin.rs, crates/cloud/src/account.rs, crates/editor/src/app/cloud_account.rs]
docs: [docs/editor/cloud-sync.md]
tags: [adr, editor, accounts, sync]
---

# ADR-0065: The editor signs in to axcenity.com by a code approved in the browser, and syncs projects with private cloud projects by hand

- **Status:** Accepted (Paul asked on 2026-12-22 to "connect their axcenity account to the actual game engine allowing them to sync projects textures etc"; he chose the Hub's own disk with 5 GB per account, and one stored copy of each file across all accounts)
- **Date:** 2026-12-22
- **Affected systems:** a new `cloud` crate, the editor's File menu, the Hub (`cloud` app, Hub repository)

## Context and problem

Members wanted one account across the website and the editor, and their projects on more than one computer. Collaborate 2.0 already syncs through Git and GitHub (ADR-0022), but that needs a GitHub account and Git's model of commits; most members just want their files in their Axcenity account. Projects hold large binary files (textures, models) that are often the same across projects and members.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Password typed into the editor | Simple | The editor would handle the password; no two-factor; phishing-shaped |
| **Device code approved in the browser (RFC 8628 shape)** | The password and two-factor stay on the website; the editor gets an ordinary, revocable API token | A browser round trip |
| Git LFS on the Hub | Reuses ADR-0022's machinery | A Git server to run; members still meet commits and LFS |
| **Content-addressed files plus revisions (manifests of path, SHA-256, size)** | Each file stored once for everyone; unchanged files never sent again; simple HTTP | Own sync logic and its tests |
| Background sync on every save | Nothing to remember | Surprises mid-edit; harder to explain conflicts |
| **Sync by hand, three-way against the last synced state** | Predictable; conflicts keep both sides | The member presses Sync |

## Decision

The editor signs in by a device code the member approves on axcenity.com after a fresh sign-in; the token goes to Git's credential store under `axcenity.com`, through `axcenity-repo`'s `CredentialStore`. A cloud project is a list of revisions; a sync pass compares here, base (`.axcenity/cloud.json`) and there, uploads only files the account doesn't hold, and saves a revision whose parent must be the newest (409 otherwise, then the pass starts over). When both sides changed a file, ours stays and theirs is saved beside it as `(cloud copy N)`. The Hub keeps one copy of each file across all accounts, but an account gains a file only by uploading its bytes, so a hash can't be used to read someone else's file.

## Reasons

- No password or two-factor code ever passes through the editor, and every editor shows as its own token on the website.
- Shared textures and models cost storage once, and a second project with the same files uploads nothing.
- Keeping both sides of a conflict never loses work, the same rule as ADR-0022.

## Consequences

- Cloud projects are private storage only; publishing models for others stays out of scope (the Hub's no-member-model-uploads rule for public content).
- Two cloud services now exist for a project (Git remote and cloud project); they don't know about each other, and `.git/` is never synced.
- A live background sync, sharing a cloud project with other members, and syncing textures made on the website into a project are later steps.

## Implementation references

- `crates/cloud/src/`: `signin.rs`, `account.rs`, `client.rs`, `http.rs`, `sync.rs`, `scan.rs`, `state.rs`, `testing.rs` (`FakeHub`), `tests.rs`
- `crates/editor/src/app/cloud_account.rs` (File › Axcenity Account…)
- Hub repository (Axcenity-Hub): its `cloud` app and its architecture page for cloud projects
