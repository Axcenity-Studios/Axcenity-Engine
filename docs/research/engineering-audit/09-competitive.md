# 09: Competitive research and developer experience

Agent 09, audit of 2026-12-01, main at `6044416` (PR #575 "Build Game: compile a fresh player…" merged later the same day, 2026-12-01 04:39Z, and is not in this snapshot). Repository read only; no builds. Peer facts are **claimed** (vendor docs, changelogs, forum posts fetched 2026-12-01, listed under Sources); no peer engine was run for this document.

## Summary

Verdict: Axcenity's **feature breadth** now matches Godot 4.6/4.7 and beats Roblox Studio as a standalone tool. Since the 11 Nov comparison it has added secure netcode, a relay, Steam P2P, motion matching, optional hardware ray tracing and an AI connection layer through MCP with 42 tools. The gap users will feel is no longer features. It is the **path from first launch to a shipped, shared game**, and the **community scaffolding** an open-source project needs before outside contributors arrive. Much of the competitive documentation is now stale.

Strongest parts:

- **Ownership and licensing.** Apache-2.0, no royalty, and standalone export without anyone's approval. s&box needs Valve and Facepunch approval for each standalone game.
- **A Studio-familiar workflow in plain-text Git projects.** Five playable genre templates, user templates, version history and AutoRecover.
- **The MCP server is the most complete local, model-agnostic one among the peers.** It has profiles with token budgets, confirm tokens and a checkpoint before each AI session. Unreal's is experimental and has no authentication on loopback; Unity's is pre-release.
- **Built-in game tests with input simulation.**

Top 3 problems:

1. **Learn is broken in the installed editor** (EA09-01). Every tutorial and chapter "Open sample" button is disabled in a packaged build, because the samples ship only in the source tree.
2. **The open-source community workflow is missing** (EA09-02, EA09-03). There is no CONTRIBUTING, Code of Conduct, issue or PR template, private vulnerability reporting or real SECURITY.md. GitHub's community health score is 37%. Three different repository owners appear across 28 files, including the updater's `REPOSITORY` constant.
3. **"Shipped" stops at a zipped folder** (EA09-06 to EA09-11). Games get no installer and no own `.exe` icon resource. There is no Steam or itch upload step and no update manifest (O1). There are no Steam achievements or cloud saves. Playing over the internet needs Steam or a relay you host yourself. There is no way to debug or profile a built game.

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Project creation and templates | 1 | `crates/project/src/templates.rs`, `templates/`, `docs/project/templates.md` | 5 genre templates plus Ground and Empty; user `.axtemplate`; templates embedded by `build.rs`, so they work in packaged builds |
| Learn page and tutorials | 3 | `crates/editor/src/start/learn.rs:344`, `start/learn/tutorials.rs` | 11 static step lists, each tied to a sample that a packaged editor doesn't have; no progress tracking |
| User docs (`documentation/`) | 1 | `documentation/SUMMARY.md`, `docs/editor/learn-and-docs.md` | Embedded offline, link- and code-checked by tests, published at axcenity.com/docs |
| HTML guides (`guides/`) | 2 | `guides/README.md:19` | 11 illustrated guides; not linked from `documentation/` or the editor; the Hub sync refuses HTML |
| Engineering docs (`docs/`, `wiki/`) | 1 | `docs/README.md`, `wiki/Home.md` | Good for agents and contributors; separate audience |
| GitBook config | 3 | `gitbook-docs.yaml:21-31` | Points at `./landing-page`, which doesn't exist |
| Script editing | 1 | `docs/editor/scripts.md:7-11`, `packaging/luau-lsp.toml:1-6` | Built-in completion; luau-lsp bundled; VS Code setup command |
| Debugging (editor Play) | 1 | `crates/script/src/debugger.rs`, `docs/architecture/play-mode.md:24` | Breakpoints, stepping, watches |
| Debugging built games | 6 | `docs/developer-console.md:42`, `crates/player/Cargo.toml:52-53` | Log plus F9 console only; Tracy only from a source build |
| Profiler, Performance Advisor | 1 | `crates/editor-advisor`, `crates/usage` | Measured and rule-of-thumb findings are kept apart |
| Game tests | 1 | `crates/testing/src/runner.lua:209-261` | `Test.press/click/type`, JUnit XML, `axcenity-test` |
| Build Game | 2 | `crates/editor/src/build_game.rs`, `docs/project/export.md` | Profiles, reports, branding, Steam library copy; no installer, `.exe` resource icon stays Axcenity's (`export.md:24`), macOS ad hoc only (`export.md:14`) |
| Store publishing (Steam/itch) | 6 | none | No SteamPipe or butler step |
| Game updates (R19 O1) | 5 | `docs/research/online-services.md:109` | Designed, not built |
| Editor release and updater | 2 | `crates/release`, `crates/updater` | Signed manifest and rollback; installers unsigned (`docs/project/install.md:7`) |
| Steam platform layer | 2 | `crates/steam/src/lib.rs:218-327` | P2P, lobbies, invites, rich presence; no achievements, stats, cloud or Workshop |
| Relay and NAT traversal | 1 | `crates/relay`, `docs/architecture/networking.md:121-135` | Self-hosted only; "Axcenity runs no public relay" (`export.md:28`) |
| Asset discovery (Toolbox, shown as "Depot") | 2 | `crates/toolbox/src/{ambientcg,polyhaven,openverse}.rs` | CC0 textures, HDRIs and Poly Haven/ambientCG models; Openverse sounds; no community uploads |
| Editor plugins | 1 | `crates/plugins`, `docs/editor/plugins.md:12-41` | Lua, sandboxed, API v3, `.axcenity-plugin` packs; no discovery index |
| MCP server | 1 | `crates/mcp`, `crates/editor/src/app/mcp/` (42 tool files), `docs/editor/mcp.md` | stdio, headless or live editor, profiles, confirm tokens |
| Community workflow | 6 | `SECURITY.md:1-7`, `.github/` (workflows only) | No CONTRIBUTING, CoC or templates; private vulnerability reporting off |
| Hosted services (R19) | 5 | `docs/research/online-services.md` | Design only, by policy |
| Editor localization | 6 | none found | English-only editor |

## (a) Refreshed parity matrix

This replaces `competitive-development-roadmap.md` §11.1 where that section is stale. It also adds the **Roblox Studio** column, since Roblox is the stated model and §11.1 omits it. Axcenity statuses were checked in code on `6044416`.

Peer versions:

- **Unreal:** UE 5.8 (17 Jun 2026); 5.9 Preview (Nov 2026).
- **Unity:** 6.5 (Jun 2026); 6.6 is in beta.
- **Godot:** 4.7 (Jun 2026); 4.6 is the brief's baseline.
- **Roblox Studio:** as of Dec 2026.
- **s&box:** live on Steam since 28 Apr 2026.

The matrix lists only the rows this audit covers (DX, ecosystem, platforms) plus rows whose status changed. Rows not listed are still correct in §11.1.

### Scripting, debugging, AI

| Feature | Axcenity (verified) | Unreal | Unity | Godot | Roblox | s&box | Δ vs §11.1 |
|---|---|---|---|---|---|---|---|
| Inline diagnostics in the built-in editor | **1**: luau-lsp ships in every package (`packaging/luau-lsp.toml:1-6`, `NOTICE`) | IDE | IDE | Built-in | Built-in type solver | IDE | §11.1 says "needs luau-lsp installed": stale |
| External code editor | **2**: Set Up VS Code writes definitions and settings (`docs/scripting/language.md:8`); no "open script in external editor"; no DAP | IDE | External Script Editor | External editor + LSP/DAP | Script Sync (files ↔ Studio) | IDE | new row |
| Debug a built or deployed game | **6**: Play only; built game has log + F9 | Attach, Insights | Dev build + autoconnect profiler | Remote debug of deployed builds | n/a (platform) | IDE attach | new row |
| Automated game tests with input | **1**: `Test.press/click/type` (`crates/testing/src/runner.lua:222-235`), JUnit | Automation, new Modular Test Framework (5.9) | Test Framework | Addons (GUT) | New Studio testing APIs (2026) | Unit tests | new row |
| MCP / AI connections | **1**: 42 tools, stdio, headless or live editor, profiles and token budgets, confirm tokens, auto checkpoint (`docs/editor/mcp.md`) | UE 5.8+ experimental in-editor MCP, HTTP on loopback, **no auth** | Unity AI Assistant pre-release with MCP client and server | Community plugins | Built-in Studio MCP with Luau exec, playtest and input | — | §11.1 shows MCP only as a note under "AI assistant" |
| In-editor AI assistant (vendor-hosted) | **Deferred** (§9) | Assistant | Unity AI (pre-release) | — | Assistant, planning, playtest agent (beta) | — | unchanged; see EA09-13 |
| Motion matching | **1**: MM1–MM6 built (`crates/anim/src/motion_match.rs`, `docs/research/motion-matching.md:62-67`) | Pose Search | community | — | — | — | §9 and §8.5 say "Deferred": stale |

### Assets, builds, shipping

| Feature | Axcenity (verified) | Unreal | Unity | Godot | Roblox | s&box | Δ |
|---|---|---|---|---|---|---|---|
| Built-in asset discovery | **2**: Depot with ambientCG, Poly Haven, Openverse; packs; no Freesound; no community uploads | Fab | Asset Store | **New in-editor Asset Store (4.7)** | Creator Store | sbox.game | Godot moved ahead |
| Plugin discovery and install | **2**: install from file (`docs/editor/plugins.md:16`); no index | Fab | Asset Store, Package Manager | Asset Store | Creator Store | sbox.game | new row |
| Game installer and own `.exe` icon | **6**: folder plus zip; `.exe` resource icon stays Axcenity's (`docs/project/export.md:24`) | Packaging | Build | Icon set automatically; signtool or osslsigncode signing on export | n/a | Wizard with icon and splash | new row |
| Code-signed / notarized game builds | **6**: macOS ad hoc only (`export.md:14`) | Platform tools | Platform tools | Built into the export preset (Windows and macOS) | n/a | Steam | new row |
| Store upload (Steam, itch) | **6** | Manual / BuildPatchTool | Manual / Build Automation | Manual | One-click Publish | Steam (approved games) | new row |
| Game update delivery | **5** (R19 O1) | Patching | Addressables | Patch PCKs | Platform | Steam | §11.1 lacks it |
| Smallest shipped game | **3**: Ground template 136.5 MB (`QA-024`) | — | — | — | n/a | — | new row; see EA09-17 |

### Multiplayer, platforms, online

| Feature | Axcenity (verified) | Unreal | Unity | Godot | Roblox | s&box | Δ |
|---|---|---|---|---|---|---|---|
| Secure connections | **1**: MP4, netcode tokens over TLS (`docs/architecture/networking.md:121`) | Yes | Transport | DTLS | Platform | Platform | engine-comparison.md says "unsecured": stale |
| NAT traversal and relay | **1** self-hosted (`crates/relay`); no public relay | EOS | Relay service | — | Platform | Steam | new row |
| Steam P2P, lobbies, invites | **1** (`crates/steam/src/lib.rs:262-322`) | OSS Steam | community | GodotSteam (community) | — | Native | new row |
| Steam achievements, stats, cloud saves, Workshop | **6** | OSS Steam | community | GodotSteam | n/a | Native | new row |
| Game publishing platform | **6** (R19 design); §11.1's "(Build Game, installers)" is wrong: games get no installers | — | — | — | Yes | sbox.game | fix text |
| Ray tracing | **4**: RT shaders on main (`crates/render/src/ray_{shadows,gi,ao,reflections}.wgsl`), off by default, hardware validation is the RT thread's | Yes | HDRP | — | — | — | §11.1 says "Planned": stale |
| Mobile | **5**: AXP0 merged, AXP1 proposed (`docs/research/cross-platform-expansion/README.md:23-32`) | Yes | Yes | Yes | Yes | No | §11.1 says "Deferred (unified Phases 82–88)": stale owner |
| Web | **6** (R20 research) | **5.9 Preview: WASM + WebGPU, experimental** | Yes | Yes (no C#) | n/a | No | peer changed |
| VR | **5** (AXP4/AXP6) | OpenXR | XR | OpenXR, Android XR (4.7) | Yes | VR | owner changed |
| Editor localization | **6** | Yes | Yes (CJK) | Yes (community) | Yes | ? | new row |

## (b) Implement, exclude, differentiate

### Differentiate on (and protect)

1. **Free, Apache-2.0, ship anywhere, services optional.** Roblox keeps games on its platform. s&box standalone export needs a Steam page, Valve approval and a Facepunch licence, and the game must release on Steam first (sbox exporting doc). Unity and Unreal carry revenue terms. Axcenity is the only one with a Roblox-style workflow and no gatekeeper. *Why:* it's the reason a Roblox creator would switch. *Protect it with:* the R19 principles P1–P5 (`docs/research/online-services.md:28-34`). Make the first hosted pieces things that remove friction without lock-in: a public relay (EA09-10) and update hosting on any static host (EA09-08).
2. **Roblox-style approachability with ownership.** Templates, blocks that round-trip to Lua, Studio layout, crash isolation, version history and AutoRecover, all in plain-text Git projects with a Linux editor. *Why:* Roblox Script Sync syncs only scripts ([Script Sync](https://create.roblox.com/docs/scripting/sync)); Axcenity projects are wholly files. *Close the gaps that undercut it:* EA09-01 and EA09-05 (learning) and EA09-10 (playing with friends).
3. **Local, model-agnostic, safe MCP: AI-ready and AI-optional.** Compared with the peers:

   - **Axcenity** works with any client, including local models (token-budgeted profiles). It puts a checkpoint before each AI session, writes an audit log, uses confirm tokens and has no `run_lua` (MCP research D3, D5, D6). Shipped games contain no AI code (README §AI disclosure).
   - **Unreal's MCP** is experimental, HTTP only, and has no authentication on loopback ([Epic docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-mcp-in-unreal-editor)).
   - **Unity's** is pre-release, inside Unity AI ([changelog](https://docs.unity3d.com/Packages/com.unity.ai.assistant@2.11/changelog/CHANGELOG.html)).
   - **Roblox's** is built into Studio, with Luau execution, playtesting and input ([Roblox docs](https://create.roblox.com/docs/studio/mcp)).

   *Why:* this is a real lead today. Extend it (EA09-13) rather than build a vendor-hosted assistant, which stays deferred (§9).
4. **Tests as a first-class workflow.** `axcenity-test` with input simulation and JUnit is ahead of Godot (addons) and only recently matched by Roblox. *Why:* it's what makes agent-driven and community contributions safe. Tutorials and templates should teach it (templates already ship `tests/`).

### Implement (ordered)

| ID | What | Why |
|---|---|---|
| EA09-01 | Ship the Learn samples in packages | Learn is the first thing a new user opens |
| EA09-02/03 | Community scaffolding and one repository identity | Prerequisite for any outside contribution or security report |
| EA09-05 | One "first game to shared build" Learn track | Peers all have an end-to-end beginner path |
| EA09-06/07/08 | Shipping polish, store upload helpers, O1 updates | Shipping is the last mile where Godot and s&box are now clearly ahead |
| EA09-09 | Steam achievements, stats, cloud saves | Steam is the realistic store; the Steam crate makes this cheap |
| EA09-10 | Optional public relay | Roblox-style "play with a friend" without Steam |
| EA09-11 | Attach to a Development build | No way to debug a bug that only shows in a built game |
| EA09-14 | First-party asset and plugin index (static, no website) | The Godot 4.7 Asset Store raised the bar |
| EA09-17 | Leave out unused assets (opt-in) | 136.5 MB minimum game |

### Deliberately exclude or keep deferred

These are listed with reasons under "Deliberately not recommended": an Axcenity-hosted AI assistant, a game discovery storefront, a paid marketplace, a native plugin ABI, web export before AXP1's single-threaded runtime, console work, and mandatory accounts.

## (c) Developer journey: first launch to shipped game

| Stage | Today on `6044416` | Gap | Finding |
|---|---|---|---|
| Download and install | Installers for 3 OSes; signed update manifest | Unsigned: SmartScreen and Gatekeeper prompts (`install.md:7-27`) | EA09-15 |
| First launch | Start screen: Projects, Learn, Documentation, API Reference | Learn tutorials can't open their samples in a packaged editor | EA09-01 |
| First project | 7 templates, typed location (QA-001/002 fixed) | First open copies 77 MB and cooks skins for about 40 s (QA-012, won't fix) | noted |
| Learn | 21 chapters, 11 tutorials, 11 HTML guides | Guides are orphaned; no end-to-end track; no progress | EA09-04, EA09-05 |
| Script | Completion, diagnostics, go to definition, debugger | No DAP or external-editor open | EA09-12 |
| Test | Play with several clients, game tests | — | strength |
| Build | Profiles, report, branding, Asset Check | No installer, Axcenity `.exe` icon, 136.5 MB minimum | EA09-06, EA09-17 |
| Debug the build | Log and F9 console | No attach, profiler or debugger | EA09-11 |
| Ship | Zip the folder | No Steam or itch step, no updates, no achievements or cloud | EA09-07, EA09-08, EA09-09 |
| Share multiplayer | LAN, direct, Steam, self-hosted relay | No public relay | EA09-10 |
| Contribute back | Apache-2.0, good docs for agents | No CONTRIBUTING, CoC, templates or security process | EA09-02, EA09-03 |

## Findings

### EA09-01: The Learn page's samples are missing from every installed editor

- **Status:** 3
- **Evidence:**
  - `crates/editor/src/start/learn.rs:344` ("A packaged editor has no samples beside it"); its `find_sample` searches only source-tree roots (`learn.rs:345-361`).
  - `crates/samples/src/lib.rs:7-9`.
  - The disabled button's tooltip "The engine's samples weren't found near the editor." (`learn.rs:298-300`).
  - `packaging/` and `.github/workflows/release.yml` contain no `samples` reference (grep).
  - All 11 tutorials name a sample (`start/learn/tutorials.rs`).
  - `documentation/learn/getting-started.md:52-53` sends users to a GitHub tree URL and says samples open "in an editor built from source".
- **Impact:** a new user who installs the alpha and clicks Learn gets 11 tutorials whose first step, "Open the sample", is greyed out. This is the first-run experience for every non-developer.
- **Recommendation:**
  - Stage the samples that Learn and the docs name into the package (`<install>/samples/`), and have `find_sample` look there first.
  - Those samples total 226 MB, but 212 MB is `character`, `events` and `primitives`; the other 35 total about 14 MB. Ship the small ones. Offer the three large ones as a one-click download, a Toolbox pack verified by SHA-256, or rebuild them leaner.
  - Fix getting-started.md:52-53.
- **Acceptance criteria:**
  - In a package built by `release.yml` on Windows and Linux, every tutorial's and chapter's "Open sample" is enabled (a test enumerates `TUTORIALS[*].sample` and every `samples:` front-matter entry and resolves each against a staged package folder).
  - `scripts/check-packages.py` fails if any named sample is missing.
  - The package grows by at most 20 MB.
  - Opening a sample from an installed editor copies it to a user folder first, so the install folder is never written.
- **Priority:** P1. **Size:** S–M.
- **Extends:** C8 (docs and starter games); guides thread (doc text); release packaging.
- **Compares:** Godot's project manager downloads demo projects from its Asset Library. Unity Hub ships templates and learning projects. Roblox's Creator Hub tutorials open templates in Studio.

### EA09-02: No community contribution or security workflow

- **Status:** 6
- **Evidence:**
  - Repo root has no CONTRIBUTING, CODE_OF_CONDUCT or `.github/ISSUE_TEMPLATE`; `.github/` holds only `workflows/` (ls).
  - GitHub community profile health is 37% (`code_of_conduct`, `contributing`, `issue_template` and `pull_request_template` all null; REST `community/profile`).
  - `SECURITY.md:1-7` is one sentence pointing to `axcenity.com/report`, with no scope, supported versions or response time.
  - Private vulnerability reporting: `{"enabled":false}`. Discussions are disabled. 0 open issues, though the labels `good first issue` and `help wanted` exist.
  - No per-PR CI by policy (`docs/development-policy.md:33-38`), so contributors must be told what to run.
- **Impact:** an outside contributor can't find how to build, test or propose. A security researcher has no private channel on GitHub. This blocks the "open source" differentiator from producing contributions.
- **Recommendation:**
  - Add CONTRIBUTING.md (build RAM and disk needs from README; the local test, clippy and fmt commands; "say in the PR what you ran and on which OS", since CI doesn't run per PR; the ADR and wiki rules from AGENTS.md; inbound = outbound under Apache-2.0 §5; trademark note; AI disclosure).
  - Add CODE_OF_CONDUCT.md (Contributor Covenant 2.1), issue forms (bug: version from Help ▸ About, OS, GPU, `logs/latest.log`; feature: problem first), and a PR template that mirrors `development-policy.md` §"Before merging".
  - Enable private vulnerability reporting, and expand SECURITY.md (supported versions = latest alpha, acknowledgement within 7 days, scope including the sandbox escape, Collaborate, netcode, updater and Toolbox downloads).
  - Seed 10 or more `good first issue` items, for example from QA-0xx "won't fix for now" rows and stale-doc fixes in this audit.
- **Acceptance criteria:**
  - Community profile reports 100%.
  - `gh api repos/…/private-vulnerability-reporting` returns `enabled: true`.
  - 10 or more open issues labelled `good first issue`, each naming files and a test.
  - A test in `scripts/check-wiki.py` or a docs check fails if CONTRIBUTING's commands differ from CLAUDE.md's Commands section.
- **Priority:** P1. **Size:** S.
- **Extends:** NEW.
- **Compares:** Godot has CONTRIBUTING, a Code of Conduct, issue forms and a separate proposals repo. Unreal and Unity are closed, but both run bug-report and security-disclosure processes.

### EA09-03: Three repository identities across code and docs, including the updater

- **Status:** 3
- **Evidence:**
  - `crates/release/src/updates.rs:16` has `REPOSITORY = "MrBearson321/Axcenity-Engine"`, used for the API and download URLs (`updates.rs:20,25`). `git remote` is `Axcenity-Studios/axcenity-engine`.
  - 14 files say `MrBearson321/Axcenity-Engine` (README.md:17,73,111; `packaging/windows/installer.nsi`, `packaging/linux/nfpm.yaml.tpl`, …).
  - 14 files say `PaulJanota/Axcenity-Engine` (`documentation/README.md:47`, `documentation/learn/getting-started.md:16,52`, 12 reference pages).
  - 0 files say the real owner.
- **Impact:** the editor's update check and every docs and installer link depend on GitHub's rename redirects. If either old name is ever re-created, update checks fail. The minisign signature still prevents a malicious update. Users meet three names for one project.
- **Recommendation:** one constant for code, a `{repo}` substitution in packaging templates, and a docs check.
- **Acceptance criteria:**
  - `grep -r "MrBearson321/Axcenity-Engine\|PaulJanota/Axcenity-Engine"` outside `releases/` history and dated research snapshots returns 0.
  - A test asserts that `REPOSITORY` matches the owner in `packaging/release-notes.md.tpl`.
  - On the next release tag, the editor's update check finds it against the live API without a redirect.
- **Priority:** P1. **Size:** S.
- **Extends:** release-system; naming thread for wording.

### EA09-04: User-facing docs are split, and the HTML guides are orphaned

- **Status:** 3
- **Evidence:**
  - Four doc trees serve three audiences: `documentation/` (users; embedded and published), `guides/` (users; HTML), `docs/` (contributors) and `wiki/` (engineering). That split by audience is fine.
  - Users, however, have two disconnected sets. `guides/README.md:19` says the guides "sit beside `documentation/`" because the Hub sync refuses HTML. `grep` finds no link to `guides/` from `documentation/` or from `crates/editor/src`.
  - `gitbook-docs.yaml:21-31` declares a `landing-page` space whose directory doesn't exist.
  - Overlap: build instructions appear in `README.md:83-131`, `docs/development.md` and `wiki/Getting-Started/Build-and-Run.md`.
  - Toolbox is called "Depot" in the UI and user docs (`docs/editor/assets.md:22`, `documentation/learn/publishing.md`) but "Toolbox" in crates and the roadmap.
- **Impact:** a learner on axcenity.com/docs or in the editor never finds the 11 illustrated guides, the best beginner material in the repo. There is no single coherent docs site.
- **Recommendation (route to the guides thread):**
  - Make axcenity.com/docs the one site: publish `guides/` under it (have the Hub accept the generated HTML, or generate Markdown plus WebP from `guides/source/build.py`).
  - Link each guide from the matching Learn chapter's "Read next".
  - Delete or fix `gitbook-docs.yaml`.
  - Keep `docs/` and `wiki/` as contributor docs, linked from CONTRIBUTING (EA09-02).
- **Acceptance criteria:**
  - Every guide in `guides/README.md` is reachable from `documentation/SUMMARY.md` or a Learn chapter, checked by a new case in `start::docs::tests`.
  - Every directory named in `gitbook-docs.yaml` exists, or the file is gone.
  - One build-from-source section, with the others linking to it.
- **Priority:** P2. **Size:** M.
- **Extends:** C8; guides thread.
- **Compares:** docs.godotengine.org, Unity Learn plus the Manual, the Roblox Creator Hub and dev.epicgames.com each give users one site.

### EA09-05: No end-to-end beginner track, and tutorials don't track progress

- **Status:** 2
- **Evidence:**
  - The tutorials are static text (`start/learn/tutorials.rs:8-27`, the `Tutorial`/`Step` structs with no completion check). `START_HERE = 4` (`:29`).
  - None of the 11 goes from New Project to Build Game; the titles cover parts, scripts, Play, samples, blocks, wait, menu, lights, sound and remotes.
  - Templates already carry "START HERE" comments and `tests/` (`docs/project/templates.md`, "What each has").
- **Impact:** nothing teaches the whole loop (template → change → test → build → share), which is what ownership means. Roblox's main draw is that loop in about 10 minutes.
- **Recommendation:**
  - A "Make and share your first game" track on the Third Person template: edit the START HERE script, Play, run the template's test, Build Game, run the build, host for a friend.
  - Each step completes from editor state that already exists (a Part inserted via undo history; a Play session ended; the Tests panel green; `build-report.json` written).
  - Text goes to the guides thread; step detection goes to the editor.
- **Acceptance criteria:**
  - The track's steps each show ✓ when their condition holds; an editor UI test drives it to the end headlessly.
  - In a hallway test with 5 people who have never used Axcenity, at least 4 reach a running built game within 30 minutes on a packaged build.
- **Priority:** P1. **Size:** M.
- **Extends:** C8; guides thread; EA09-01.
- **Compares:** Unity's in-editor tutorials and microgames; the Roblox Creator Hub's "Create your first experience" course.

### EA09-06: Built games lack basic shipping polish

- **Status:** 2
- **Evidence:**
  - `docs/project/export.md:24`: "the `.exe`'s own file icon is a resource and stays Axcenity's".
  - `export.md:14`: macOS is ad hoc signed at most and not notarized.
  - Output is a folder plus a zip (`documentation/learn/publishing.md`). Installers exist only for the editor (`packaging/windows/installer.nsi`, nfpm).
  - The executable is always `AxcenityPlayer[.exe]` (`export.md:7`).
  - PR #575 (merged 2026-12-01) says its next PRs are "tidy output folder with the game's name and icon; building several systems at once".
- **Impact:** a shipped Windows game shows the engine's icon in Explorer and Steam's library and is named after the engine. Unsigned builds trip SmartScreen and Gatekeeper for players. These are the details that make an engine feel amateur to its users' players.
- **Recommendation (route to the Build Game thread, after #575's follow-ups):**
  - Rewrite the Windows executable's icon and VERSIONINFO resources at build time with a pure-Rust PE resource editor (check licensing), or rename the player to the game's name.
  - Add optional signing hooks in the build profile (`sign_command` for signtool, osslsigncode or codesign/notarytool), with secrets outside the project (R19 P3).
  - Add an optional per-OS installer: NSIS for Windows, reusing `packaging/windows/installer.nsi`, and AppImage for Linux.
- **Acceptance criteria:**
  - A Windows build's `.exe` shows the project's branding icon and the game's name and version in Properties ▸ Details (test reads the PE resources back).
  - A profile with a signing command produces a signed binary (`signtool verify /pa` in a manual check).
  - A per-OS installer is produced when the profile asks.
  - The default build is unchanged when nothing is set.
- **Priority:** P2. **Size:** M.
- **Extends:** R13; Build Game thread (#575 follow-ups).
- **Compares:** Godot sets the icon automatically and supports signtool or osslsigncode signing on export ([Godot: Exporting for Windows](https://docs.godotengine.org/ja/4.5/_sources/tutorials/export/exporting_for_windows.rst.txt)) and macOS notarization ([Godot: Exporting for macOS](https://docs.godotengine.org/en/4.7/tutorials/export/exporting_for_macos.html)). s&box's export wizard takes an icon and splash ([sbox exporting](https://sbox.game/dev/doc/exporting.md)).

### EA09-07: No store upload step (Steam, itch.io)

- **Status:** 6
- **Evidence:**
  - No `steamcmd`, `butler` or VDF anywhere (grep of `crates/`, `packaging/`).
  - Build Game already knows the Steam App ID (`docs/project/export.md:29`) and the per-OS outputs.
- **Impact:** every developer writes SteamPipe VDFs or butler commands by hand. This is the step where hobbyists stall.
- **Recommendation:**
  - Add a **Publish** step, editor menu plus `--publish` CLI, built on Build Game. For Steam, write `app_build_<appid>.vdf` and one depot VDF per OS target and run `steamcmd +run_app_build` when found. For itch, run `butler push <folder> <user/game>:<os>-<channel>` when found.
  - It never stores credentials. The tools ask for their own logins.
  - No Axcenity service is involved, which keeps R19 P2.
- **Acceptance criteria:**
  - With fake `steamcmd`/`butler` on PATH, tests check the generated VDF fields (AppID, DepotID per OS, ContentRoot, FileMapping) and the butler arguments.
  - A missing tool gives a one-line instruction, not a failure.
  - Nothing new is written into the project except optional `publish.json` (no secrets; a test greps for token-like strings).
- **Priority:** P2. **Size:** M.
- **Extends:** R19 §4.3 ("leaving a folder to zip for itch.io or Steam"); Build Game thread; SH5.
- **Compares:** none of Unity, Unreal or Godot has a built-in Steam upload ([Steam uploading](https://partner.steamgames.com/doc/sdk/uploading), [butler](https://itch.io/docs/butler/pushing)), so this would put Axcenity ahead. Roblox and s&box publish to their own platforms in one click.

### EA09-08: Game update manifest (R19 O1) not built

- **Status:** 5
- **Evidence:**
  - `docs/research/online-services.md:51-56,109,119` say O1 "needs no website" and is a candidate to build early.
  - No `game-manifest` in `crates/` (grep).
  - The engine's own signed manifest and rollback exist (`crates/release`, `crates/updater`).
- **Impact:** itch and Steam do their own updates, but direct-download games can't update without a full re-download.
- **Recommendation:** build O1 as designed, after EA09-07. It reuses `release`'s manifest shape and the `updater`'s swap and rollback (the player depends on `release` already).
- **Acceptance criteria:** as in online-services.md §4.3 and §6, plus:
  - A test: a 2-file change in a 100-file game downloads only those 2 files.
  - A wrong hash leaves the old game running.
  - With no manifest URL set, the built game makes no network request (offline test, P1).
- **Priority:** P2. **Size:** L.
- **Extends:** R19 O1.
- **Compares:** Godot 4.6 delta patch PCKs; Steam and itch handle this for their own stores.

### EA09-09: Steam layer stops at networking

- **Status:** 6
- **Evidence:**
  - `crates/steam/src/lib.rs:218-327` exposes start, P2P sockets, lobbies, invites and rich presence only.
  - `docs/research/player-hosted-multiplayer.md:93` lists "achievements, stats, Workshop and voice chat" as Paul's call that would "fit the same crate when asked for".
- **Impact:** Steam is the realistic store for Axcenity games (s&box's standalone route is Steam-first too). Without achievements and cloud saves, every developer writes FFI themselves, and the crate keeps all `unsafe` in one place by design (crate CLAUDE.md).
- **Recommendation:** add `SteamService` achievements and stats (`ISteamUserStats`) and Steam Cloud as an optional backend for `SaveService` slots (`ISteamRemoteStorage`). Do both on the fake backend first, as SH2–SH5 did. Workshop comes later, only when a game asks.
- **Acceptance criteria:**
  - `SteamService:SetAchievement/GetStat/SetStat/StoreStats`, with fake-backend tests (several accounts in one process).
  - `sdk_tests.rs` binds every new symbol.
  - A game without Steam gets an `Err` with a reason, never a panic.
  - `SaveService` with `steam.cloud = true` round-trips a slot through the fake backend, and falls back to local saves when Steam isn't running.
- **Priority:** P2. **Size:** M.
- **Extends:** SH (ADR-0054); Paul's decision per player-hosted-multiplayer §4.
- **Compares:** Unreal's OnlineSubsystemSteam has these built in; Godot relies on the community GodotSteam extension; s&box is Steam-native.

### EA09-10: Internet multiplayer without Steam needs a self-hosted relay

- **Status:** 5 (decision pending)
- **Evidence:**
  - `docs/project/export.md:28` ("Axcenity runs no public relay").
  - `wiki/Architecture/Architecture-Decisions/ADR-0026-Secure-Game-Connections-And-Relay.md:48` ("a public relay costs money to run; that's Paul's decision").
  - The relay can't read game traffic (`crates/relay/CLAUDE.md`; netcode encryption) and has built-in limits (`docs/architecture/networking.md:135`).
- **Impact:** the Roblox-style moment of "send a friend a code and play" requires a Steam App ID ($100 Steam Direct fee and a store page) or running a server. This is the single biggest approachability gap against Roblox and s&box for the target audience.
- **Recommendation:** make an Axcenity-run public relay the **first** optional hosted service, ahead of accounts.
  - It needs no accounts and stores no data, which fits R19 principles P1 and P4.
  - It's opt-in per game (Project Settings ▸ Multiplayer ▸ "Use Axcenity's public relay"), and the game falls back to direct, LAN and Steam when it's down.
  - Gate it on a cost document measured from the MP5 tests: bytes per relayed player and connections per core.
- **Acceptance criteria:**
  - A cost model with measured bytes/s per relayed player and players per vCPU.
  - The opt-in is unset by default, and a test proves no connection is made without it.
  - Two built games on separate NATs join by code through the public relay within 10 s, with hole punching tried first.
  - A status line in the editor when the relay is unreachable.
- **Priority:** P2. **Size:** M (plus running cost).
- **Extends:** R19 (hosting stage A); MP5; ADR-0026.
- **Compares:** Roblox and s&box host for you; Unity Relay and Epic Online Services are vendor services.

### EA09-11: No way to debug or profile a built game

- **Status:** 6
- **Evidence:**
  - The script debugger is editor-Play only (`docs/architecture/play-mode.md:24`; no `debugger` reference in `crates/player/src` or `crates/server/src`).
  - Built games have `logs/latest.log` and a panic hook (`docs/developer-console.md:42`).
  - Tracy only with `--features profile-tracy` from source (`crates/player/Cargo.toml:52-53`).
  - The Development profile only turns on the console and Steam's appid file (`docs/project/export.md:11`).
- **Impact:** bugs that appear only in a built game (cooked-only assets, a missing file, a GPU difference, the dedicated server) can't be stepped through or profiled. Users fall back to `print`.
- **Recommendation:**
  - A Development build's player and `axcenity-server` open a loopback debug port, with a token in a file beside the game.
  - The editor's **Attach to Running Game** then shows Output, the Profiler (spans the player already records) and the script debugger over the same `Job` style the MCP live host uses.
  - Release builds never include it; a profile test checks this.
- **Acceptance criteria:**
  - A Development build run with `--debug-wait` stops at a breakpoint set in the editor (integration test with a headless player).
  - The Profiler shows the built game's frame spans within 1 s of attaching.
  - A Release build opens no port (test).
- **Priority:** P2. **Size:** L.
- **Extends:** G6, G7, R13.
- **Compares:** Godot debugs deployed builds remotely ([debugging tools](https://docs.godotengine.org/en/stable/tutorials/scripting/debug/overview_of_debugging_tools.html)); Unity development builds autoconnect the profiler and script debugger (general knowledge, not re-fetched).

### EA09-12: External editors get types but no debugger or "open in editor"

- **Status:** 2
- **Evidence:**
  - Set Up VS Code exists (`crates/editor/src/app/chrome/menus.rs:341`; `docs/scripting/language.md:8`).
  - No DAP anywhere (grep).
  - The only external-open is for engine sources (`crates/editor/src/rebuild.rs:316-330`).
  - Settings ▸ Tools has Blender and the Steamworks SDK but no code editor (`crates/editor/src/app/settings/search.rs:163-179`).
- **Impact:** experienced scripters, the people who build larger games, debug through `print` in VS Code or switch back to the built-in tab.
- **Recommendation:**
  - A "Script editor: Built-in / VS Code / custom command" setting that opens a script at its line (reuse `rebuild::open_source`'s approach).
  - Later, a small DAP adapter over the existing debugger protocol, served by the editor during Play.
- **Acceptance criteria:**
  - With the setting on VS Code, double-clicking an Output error opens `file:line` in `code --goto` (unit test on the command line built).
  - With DAP, a breakpoint set in VS Code pauses Play, and Step Over and variables work (integration test with a DAP client library).
- **Priority:** P3. **Size:** S (open) + M (DAP).
- **Extends:** C3, G4, G6.
- **Compares:** Godot serves LSP and DAP to external editors ([external editor](https://docs.godotengine.org/en/stable/getting_started/editor/external_editor.html)); Roblox Script Sync ([docs](https://create.roblox.com/docs/scripting/sync)).

### EA09-13: Extend the MCP lead instead of building a hosted assistant

- **Status:** 1 (base), 6 (the extensions)
- **Evidence:**
  - 42 tool files in `crates/editor/src/app/mcp/`.
  - `game_run` plays for N seconds or runs tests but takes no input (`game_run.rs:17-30`), while game tests can press, click and type (`crates/testing/src/runner.lua:222-235`).
  - `view_capture.rs` exists.
  - §9 defers a general AI assistant (`competitive-development-roadmap.md:966`); MCP research D6 rejects `run_lua`.
  - Peers: Roblox's MCP can run Luau, playtest, simulate input and capture screenshots or video, and Roblox has a playtesting agent in beta ([Roblox newsroom, Apr 2026](https://about.roblox.com/en-au/newsroom/2026/04/roblox-studio-going-agentic)). Unreal 5.8 and 5.9 ship an experimental in-editor MCP with no authentication on loopback ([Epic docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-mcp-in-unreal-editor), [UE 5.9 Preview](https://digitalproduction.com/2026/11/16/unreal-engine-5-9-preview-agents-canvas-and-a-browser-sized-ambition/)). Unity AI Assistant (pre-release) has an MCP client and server ([changelog](https://docs.unity3d.com/Packages/com.unity.ai.assistant@2.11/changelog/CHANGELOG.html)).
- **Impact:** Axcenity's safer, local, client-agnostic design is a differentiator, but agents can't yet playtest with input in one call, which Roblox now markets.
- **Recommendation:**
  - Add an optional `inputs` list to `game_run` play mode that reuses the runner's `Test.press/click` semantics, plus an end-of-run screenshot through `view_capture`.
  - Keep no `run_lua` (D6).
  - Publish a short "AI-ready, AI-optional" page, routed to the guides thread: what tools exist, the safety model, and that shipped games contain no AI code.
- **Acceptance criteria:**
  - `game_run {mode: play, seconds: 5, inputs: [{press: "W", seconds: 2}]}` moves the Third Person template's character more than 5 studs (test).
  - Lite profile `tools/list` stays within its budget (about 2,100 tokens; `every_tool_is_short_flat_and_in_budget`).
  - No new tool runs arbitrary Lua.
- **Priority:** P2. **Size:** M.
- **Extends:** `docs/research/mcp` (D6, D7); keeps §9's deferral.

### EA09-14: Asset and plugin ecosystem is thin, and the bar moved

- **Status:** 2
- **Evidence:**
  - Sources are ambientCG, Poly Haven and Openverse only (`crates/toolbox/src/{ambientcg,polyhaven,openverse}.rs`).
  - Models come from Poly Haven and ambientCG (`docs/editor/assets.md:22`). Packs are imported from a file.
  - Plugins install from file only (`docs/editor/plugins.md:16`). §11.1 row "Asset marketplace: Partial".
  - Godot 4.7 replaced its Asset Library with an in-editor Asset Store ([alternativeto](https://alternativeto.net/news/2026/6/godot-4-7-adds-arealight3d-asset-store-overhaul-gabe-support-and-hdr-output/), [Godot](https://godotengine.org/article/introducing-the-godot-asset-store/)).
- **Impact:** game-ready rigged and animated props, characters and kits, the things Roblox's Creator Store is full of, are hard to find. Plugins have no discovery.
- **Recommendation (no website needed):**
  - A first-party **static index**: a signed JSON listing of CC0 packs (for example Quaternius sets, already credited in `NOTICE`, after a licence check) and community plugins, hosted on GitHub Releases. It's read by a new Toolbox source and a Depot "Plugins" kind.
  - Show permissions (`plugin.json` file access) before install.
  - The R19 O6 marketplace stays later.
- **Acceptance criteria:**
  - The Depot Models tab lists 200 or more CC0 game-ready models from the index, each with licence and author shown before Get.
  - Plugins from the index install with a preview of their files and permissions.
  - The index signature is checked with the release minisign key or a separate one (a bad signature is refused, tested).
  - Everything works offline after the first fetch.
- **Priority:** P2. **Size:** M.
- **Extends:** G1, G10, R19 O6.
- **Compares:** Fab, Asset Store, Godot Asset Store, Creator Store, sbox.game.

### EA09-15: Unsigned editor installers greet every new user with OS warnings

- **Status:** 5 (deferred on cost)
- **Evidence:** `docs/project/install.md:7-27`, `README.md:81`, `docs/research/release-system/architecture.md:323,369` (deferred until certificates are bought).
- **Impact:** SmartScreen's "Windows protected your PC" and macOS's Control-click workaround are the first thing a newcomer sees. Unity 6.5 now ships a signed and notarized macOS editor ([Unity 6.5](https://docs.unity.com/en-us/engine/current/manual/whats-new/unity65)).
- **Recommendation:** keep it deferred through alpha, but make it a **beta gate**: Windows Authenticode (a cloud signing service or an OV certificate) and Apple Developer ID plus notarization, added to `release.yml`.
- **Acceptance criteria:**
  - `signtool verify /pa` passes on the Windows installer and editor.
  - `spctl -a -vv` accepts the macOS app.
  - `install.md`'s workaround steps are removed.
- **Priority:** P2. **Size:** S (plus yearly cost).
- **Extends:** release-system D7 follow-up.

### EA09-16: The editor is English-only

- **Status:** 6
- **Evidence:** no i18n or Fluent dependency in `Cargo.toml` and no locale code in `crates/editor/src` or `crates/editor-kit/src` (grep). Games do have `LocalizationService` (`documentation/api/types/LocalizationService.md`).
- **Impact:** Roblox's creator base is young and international. Roblox Studio and Godot ship translated editors.
- **Recommendation:**
  - After the docs and rename threads settle, extract editor strings (Fluent), add a pseudo-locale, and accept community translations.
  - Translate the Learn track (EA09-05) first.
- **Acceptance criteria:**
  - A pseudo-locale snapshot test finds no untranslated string on the start screen and Learn.
  - One complete community locale.
- **Priority:** P3. **Size:** L.
- **Extends:** NEW.

### EA09-17: Smallest shipped game is 136.5 MB, and builds ship every asset

- **Status:** 3
- **Evidence:**
  - `docs/research/qa-audit/findings.md:30` (QA-024): a one-part Ground game is 136.5 MB; models ship both as `.glb` and cooked `.axmodel` (about 25 MB avoidable).
  - Build Game packs every project file except the editor folders (`crates/project/src/packed.rs:428`); Unused (`project::unused_assets`) is a report only.
- **Impact:** large downloads hurt itch and web-style sharing, and any future mobile or web target (AXP).
- **Recommendation:**
  - Do QA-024's proposed piece: cooked models carry animation takes, so the `.glb` can be left out.
  - Add an opt-in profile field `leave_out_unused: true`. It uses Asset Check's reference graph, plus a project-declared "always include" folder for assets scripts load by string, as Unity's `Resources/` works.
- **Acceptance criteria:**
  - The Ground template Release build is at most 112 MB.
  - With `leave_out_unused` on and the character removed, `game.axgame` is at most 5 MB.
  - A game test that loads an asset by string from the always-include folder passes in the built game.
- **Priority:** P2. **Size:** M.
- **Extends:** QA-024 follow-up; G12; R13.
- **Compares:** Godot's "export selected scenes and dependencies"; Unity strips unreferenced assets.

### EA09-18: Competitive documents are stale on main

- **Status:** 3
- **Evidence:** see Outdated docs. `engine-comparison.md` (11 Nov) predates G2–G16, MP4/MP5, SH and RT. Roadmap §9 and §8.5 list motion matching as deferred, although MM1–MM6 are built. Several §11.1 rows are stale.
- **Impact:** future agents (the brief requires checking these) will propose work that's done, or skip gaps that are real.
- **Recommendation:**
  - Replace §11.1 with the matrix above (adding the Roblox column).
  - Mark `engine-comparison.md` as a dated snapshot with a pointer to §11.1, and update §9's motion-matching row to "Built (MM1–MM6, 2026-11-29)".
  - Record the peer versions checked: UE 5.8 / 5.9 Preview, Unity 6.5, Godot 4.7, Roblox Dec 2026.
- **Acceptance criteria:**
  - Each Axcenity cell in §11.1 cites a file or PR.
  - The `wiki/Changelog/Documentation-History.md` entry is added.
  - `python scripts/check-wiki.py` passes.
- **Priority:** P2. **Size:** S.
- **Extends:** roadmap §11 maintenance rule.

## Outdated docs

| Doc | What it says | What the code does |
|---|---|---|
| `docs/research/engine-comparison.md:106` | No autocomplete or type errors in the built-in editor | G4 completion, diagnostics and go to definition (`crates/editor/src/script_completion.rs`, `luau_check.rs`); luau-lsp bundled |
| `engine-comparison.md:124` | "AI assistance: None in the editor" | MCP server with 42 tools, live-editor mode (`docs/editor/mcp.md`) |
| `engine-comparison.md:137` | No physics render interpolation | G3 implemented (`crates/physics/src/blend.rs`) |
| `engine-comparison.md:69` | Ray tracing: none | RT shaders and settings on main (`crates/render/src/ray_*.wgsl`, `docs/rendering/ray-tracing.md`) |
| `engine-comparison.md:155` | Connections unsecured; M11 deferred | MP4 secure connections built (`docs/architecture/networking.md:121`) |
| `engine-comparison.md:3` | "living copy is the Claude Doc" | The repo file is the only one maintained; it hasn't been refreshed since 11 Nov |
| `competitive-development-roadmap.md:1062` | Inline diagnostics "needs luau-lsp installed" | Bundled in packages (`packaging/luau-lsp.toml:1-6`, `NOTICE`) |
| `competitive-development-roadmap.md:943,965` (§8.5, §9) | Motion matching deferred | MM1–MM6 built (`crates/anim/src/motion_match.rs`; `docs/research/motion-matching.md:62-67`; wiki changelog 2026-11-29) |
| `competitive-development-roadmap.md:1109` | Ray tracing "Planned" | Implemented as an option; hardware validation open |
| `competitive-development-roadmap.md:1125` | Publishing "Missing (Build Game, installers)" | Games get no installers; only the editor does |
| `competitive-development-roadmap.md:1130,1132` | Mobile owner "unified Phases 82–88 (R20)"; VR "R20" | Owned by AXP (`docs/research/cross-platform-expansion/README.md`; `platform-expansion.md:3`) |
| `documentation/learn/getting-started.md:16,52` | Releases and the tutorial at `github.com/PaulJanota/…` | Remote is `Axcenity-Studios/axcenity-engine` (EA09-03) |
| `documentation/learn/getting-started.md:53` | Samples open from Learn "in an editor built from source" | Correct, but this is the user doc for the packaged editor, where they never open (EA09-01) |
| `README.md:17,73,111`, `crates/release/src/updates.rs:16` | `MrBearson321/Axcenity-Engine` | Repo moved (EA09-03) |
| `gitbook-docs.yaml:21-31` | `landing-page` space at `./landing-page` | Directory absent |
| `docs/editor/assets.md:22` vs `crates/toolbox/CLAUDE.md`, roadmap G1 | "Depot" vs "Toolbox" for the same feature | UI says Depot; route to naming thread |
| `docs/research/online-services.md:22` | Build Game makes "installers per OS" | Installers are the editor's packaging; Build Game writes a folder and zip |

## Deliberately not recommended

- **An Axcenity-hosted AI assistant or chat panel in the editor.** §9 defers it for service, privacy and cost reasons, and that still holds. Unity, Unreal and Roblox tie theirs to their accounts and clouds. Axcenity's better position is "bring any client, including local models" through MCP (EA09-13).
- **A game discovery storefront or player platform (R19 §7.3 "optional player discovery").** There's no audience to discover games yet. Steam and itch already provide one, and Roblox and s&box win on network effects Axcenity can't buy. Integrate with stores instead (EA09-07, EA09-09).
- **A paid asset marketplace.** It needs accounts, payouts and tax, which online-services §4.6 already leaves out. Use a free static index first (EA09-14).
- **A native plugin ABI or GDExtension equivalent.** §9 defers it. The Lua plugin API reached v3 (G10), and no plugin in the repo needs native code. Revisit only if a Toolbox provider or importer can't be written in Lua.
- **Web export now.** The UE 5.9 Preview's WebGPU target is experimental. `platform-expansion.md` §4's preconditions (single-threaded runtime, Luau in wasm, WebGPU in every browser) still aren't met. Keep it behind AXP.
- **Console support.** It needs platform programs (R20 §6).
- **Mandatory accounts, or an account for Publish.** Excluded by §9 and R19 P2. EA09-07 needs no Axcenity account.
- **Copying Roblox's platform features** (avatars marketplace, Robux-style economy, cloud DataStores as a default). These conflict with "developer ownership" and "no mandatory services". Steam Cloud saves through EA09-09 cover the need optionally.
- **Moving the docs to a third-party hosted docs platform.** The editor-embedded, test-checked `documentation/` pipeline is a strength. Fix the split (EA09-04) rather than change platforms.
- **An ECS or Parallel Luau for parity.** Out of this agent's scope, and already decided (ADR-0002, §9).

## Sources

Axcenity: repository at `6044416` (paths cited inline); GitHub REST for `Axcenity-Studios/axcenity-engine` (community profile, labels, releases, PR #575, private-vulnerability-reporting), fetched 2026-12-01.

Peers (fetched 2026-12-01):

- Unreal: [UE 5.8 released (GameFromScratch)](https://gamefromscratch.com/unreal-engine-5-8-released/), [Unreal MCP in Unreal Editor](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-mcp-in-unreal-editor), [UE 5.9 Preview (Digital Production)](https://digitalproduction.com/2026/11/16/unreal-engine-5-9-preview-agents-canvas-and-a-browser-sized-ambition/)
- Unity: [New in Unity 6.5](https://docs.unity.com/en-us/engine/current/manual/whats-new/unity65), [New in Unity 6.4](https://docs.unity.com/en-us/engine/6000.6/manual/whats-new/unity64), [AI Assistant changelog](https://docs.unity3d.com/Packages/com.unity.ai.assistant@2.11/changelog/CHANGELOG.html)
- Godot: [4.6 release](https://godotengine.org/releases/4.6/), [4.7 summary (AlternativeTo)](https://alternativeto.net/news/2026/6/godot-4-7-adds-arealight3d-asset-store-overhaul-gabe-support-and-hdr-output/), [Introducing the Godot Asset Store](https://godotengine.org/article/introducing-the-godot-asset-store/), [Exporting for Windows](https://docs.godotengine.org/ja/4.5/_sources/tutorials/export/exporting_for_windows.rst.txt), [Exporting for macOS](https://docs.godotengine.org/en/4.7/tutorials/export/exporting_for_macos.html), [External editor (LSP/DAP)](https://docs.godotengine.org/en/stable/getting_started/editor/external_editor.html), [Debugging tools](https://docs.godotengine.org/en/stable/tutorials/scripting/debug/overview_of_debugging_tools.html)
- Roblox: [Studio MCP server](https://create.roblox.com/docs/studio/mcp), [Roblox Studio going agentic (Apr 2026)](https://about.roblox.com/en-au/newsroom/2026/04/roblox-studio-going-agentic), [Script Sync](https://create.roblox.com/docs/scripting/sync)
- s&box: [Exporting Standalone](https://sbox.game/dev/doc/exporting.md), [Valve Developer Community](https://developer.valvesoftware.com/wiki/S%26box), [Facepunch–Valve licence (GamingOnLinux)](https://www.gamingonlinux.com/2026/03/facepunch-signed-a-license-with-valve-to-allow-standalone-releases-from-sandbox)
- Stores: [Steamworks uploading](https://partner.steamgames.com/doc/sdk/uploading), [itch.io butler pushing](https://itch.io/docs/butler/pushing)

Not verified from a fetched page: Unity development-build autoconnect behaviour, Unreal OnlineSubsystemSteam feature list, GodotSteam scope, and which peer editors ship translations. These come from general knowledge and are marked where used.
