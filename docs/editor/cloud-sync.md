# Axcenity Account and cloud sync

**File › Axcenity Account…** (also in the command palette) signs the editor in to an
axcenity.com account and syncs project folders with that account's private **cloud
projects**, so the same project can be worked on from several computers. The Hub's side
(API, storage, quotas) is the Hub repository's `docs/architecture/cloud.md`.

Code: the `cloud` crate (`crates/cloud`, no engine or egui dependency) and the window,
`crates/editor/src/app/cloud_account.rs`.

## Signing in

1. **Sign in with Axcenity…** asks the Hub for a code (`POST /api/v1/editor/sign-in/`,
   `signin::start`) and opens the browser at the Hub's approval page (`axcenity.com/connect/`).
2. The member signs in there if needed, re-enters their password (a fresh sign-in), checks
   the code matches the one the window shows, and approves "Editor on <computer>".
3. The editor asks every few seconds (`signin::poll`, slowing down when the Hub says so).
   Once approved it gets an ordinary Hub API token, named after the computer, that the
   member can revoke under Account settings › API tokens. The code lasts 10 minutes.

The token is kept in Git's credential store (the system keychain where Git has a helper),
under host `axcenity.com`, through `axcenity-repo`'s `CredentialStore`, the same way the
GitHub token is. With no credential helper it lasts for this run only, and the window says
so. It is never written to a project, a log or a URL. **Sign out** revokes it on the Hub
(`DELETE /api/v1/me/`) and forgets it here. A token revoked on the site signs the editor
out the next time it's used.

`AXCENITY_HUB_URL` points the editor at another Hub (a local `runserver`): `https://`, or
`http://` on a loopback address only.

## Syncing a project

**Sync to Axcenity** (first time) saves the project, makes a cloud project with its name,
writes the link to `.axcenity/cloud.json` and syncs. After that the button is **Sync Now**.
**Stop syncing** removes the link; the cloud copy stays in the account. Syncing is by hand:
nothing runs in the background.

One pass (`sync::sync`) compares three views of every file: here (the folder now), base
(both sides at the last sync, kept in `cloud.json`) and there (the cloud project's newest
revision):

| Here vs base | There vs base | Result |
|---|---|---|
| same | same | nothing |
| same | changed or deleted | take theirs: download, or delete here |
| changed or deleted | same | keep ours: upload, or leave it out |
| changed | changed differently | keep ours; theirs is saved beside it as `<stem> (cloud copy N).<ext>` |

Conflict copies are listed in Output; the member keeps the one they want and deletes the
other. They are never uploaded. Files the account already holds aren't sent again (the Hub
keeps one copy of each file for everyone, but an account gains a file only by uploading
its bytes). A revision names its parent; if another computer saved first (409) the pass
starts over from that revision, up to 3 times. Downloads go to a `.cloud-download` file,
are checked against their SHA-256 and then renamed into place. Every path from the Hub is
checked (`scan::safe_path`) before anything is written. When files came down into the
open project, the editor opens it again.

Left out of sync: `.axcenity/`, `.git/`, `movies/`, `Thumbs.db`, `desktop.ini`,
`.DS_Store`, and files ending `.tmp`, `.part` or `.cloud-download`. A file over the Hub's
per-file limit (1 GB) stays local and is listed in Output. Hashes are cached by size and
modified time in `cloud.json`, so an unchanged project isn't read again.

## Opening a cloud project on another computer

**Your cloud projects** lists the account's projects with their size. **Download…** asks
for a parent folder, makes a new folder named after the project (characters Windows or
macOS refuse become `-`), downloads it (`sync::download_project`, which refuses a folder
that isn't empty) and opens it. From then on it syncs like any linked project.

## Limits

Each account has 5 GB for cloud projects (the Hub's `HUB_CLOUD_QUOTA_GB`) and at most 50
of them; the window shows the space used. Uploads over the limit fail with the space used
and the limit. Cloud projects are private: only their owner sees them, and they are not
public model uploads. Manage or delete them at axcenity.com/accounts/cloud/.

## Tests

`cargo test -p axcenity-cloud`: sign-in, the token store, and sync passes (first upload,
downloads, deletes both ways, conflicts, a 409 retry, unsafe paths, too-large files) run
against `testing::FakeHub`, an in-memory Hub, never the network.
