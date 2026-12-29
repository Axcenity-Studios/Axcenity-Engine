# Code signing

How Axcenity's downloads are signed, by whom, and what each operating system shows. Releases also carry a minisign-signed manifest that the editor's updater checks ([releases.md](releases.md)); that signature proves a file came from this project, but Windows and macOS don't read it.

## Code signing policy

> **Status (2026-12-25):** applying to SignPath Foundation. Until a release says otherwise, Windows downloads are unsigned: SmartScreen shows "Windows protected your PC" (**More info**, then **Run anyway**).

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **What is signed:** the Windows setup wizard (`AxcenityEditor-<version>-windows-x86_64.exe`) and the four Axcenity programs it installs (`axcenity-editor.exe`, `axcenity-player.exe`, `axcenity-server.exe`, `axcenity-updater.exe`), all built from this repository's source by the [Release workflow](../../.github/workflows/release.yml) on GitHub-hosted runners. Upstream open source programs shipped beside them (`tools/luau-lsp.exe`) are included unsigned.
- **Committers and reviewers:** Paul Janota ([PaulJanota](https://github.com/PaulJanota)). Most code is written by AI coding agents working on Paul's instructions; they push branches and open pull requests, and nothing reaches `main` or a release branch unless Paul merges it.
- **Approvers:** Paul Janota. Every signing request is approved by hand in SignPath, after the release's checks ([releases.md](releases.md)).
- **Privacy:** [PRIVACY.md](../../PRIVACY.md). This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it, except the update check described there, which Settings > Updates turns off.
- Team members use multi-factor authentication for GitHub and SignPath.

## What each system shows

| System | Today | With signing |
|---|---|---|
| Windows | "Unknown publisher"; SmartScreen warns | Publisher "SignPath Foundation"; SmartScreen may still warn until the download has a reputation |
| macOS | Ad hoc signed only; the Terminal install command opens without a warning ([install.md](install.md#from-the-terminal-no-warning)), a browser download needs **Open Anyway** | Not planned: Apple's Developer ID costs $99 a year (Paul, 2026-12-25) |
| Linux | No warning | Nothing needed |

Games made with Axcenity are their developers' products: Axcenity's signature doesn't cover them. A developer who wants a signed game signs it with their own certificate (and, for Mac, iPhone or iPad, their own Apple Developer membership).

## How the release workflow signs

Everything is in `.github/workflows/release.yml` and runs only once SignPath is set up; until then the steps are skipped and the release is built unsigned, as before.

1. **Build** (Windows runner): `axcenity-exe-stamp` (`crates/exe-stamp`) writes each program's version resource: product name `Axcenity Engine`, the release version, and its own description. SignPath Foundation requires the product name and version on every signed file, and checks them against the artifact configuration. The installer gets the same from `installer.nsi`'s `VIAddVersionKey`.
2. **Sign the Windows programs** (`sign-windows-programs`, `release` environment): uploads the four programs, submits them to SignPath with the artifact configuration `windows-programs` ([packaging/signpath/windows-programs.xml](../../packaging/signpath/windows-programs.xml)), waits for approval (up to 6 hours), checks the signatures with `osslsigncode` and hands them to `package-windows`, which builds the installer and the update zip from the signed programs.
3. **Draft** (`release` environment): before the manifest and checksums are written, submits the setup wizard with `windows-installer` ([packaging/signpath/windows-installer.xml](../../packaging/signpath/windows-installer.xml)) and puts the signed one in its place.

So a signed release asks for four approvals: the `release` environment twice in GitHub, and each signing request in SignPath.

Not signed yet: the uninstaller the setup wizard writes (NSIS makes it at install time), the Windows player inside the Linux and macOS packages (used only when those editors build a Windows game), and Windows games built with a custom icon (Build Game changes the player's resources, which would break a signature, so a signed player must lose its signature there first: follow-up).

## Setting up SignPath (once, by Paul)

1. Apply at [signpath.org/apply](https://signpath.org/apply) with the project's details.
2. Once accepted: in SignPath, add the predefined **GitHub.com** trusted build system to the organization and link it to the project; install the SignPath GitHub App on `Axcenity-Studios/Axcenity-Engine`.
3. In the project, add the artifact configurations `windows-programs` and `windows-installer` from `packaging/signpath/`, and a signing policy `release-signing` with Paul as approver. Turn on SignPath's GitHub-hosted runners policy if offered.
4. Create a CI user and its API token. In GitHub: the `release` environment gets the secret `SIGNPATH_API_TOKEN`; the repository gets the variable `SIGNPATH_ORGANIZATION_ID` (and `SIGNPATH_PROJECT_SLUG` / `SIGNPATH_POLICY_SLUG` if they aren't `axcenity-engine` and `release-signing`).
5. The next tag runs signing. Tell Paul before tagging, as for every release.
