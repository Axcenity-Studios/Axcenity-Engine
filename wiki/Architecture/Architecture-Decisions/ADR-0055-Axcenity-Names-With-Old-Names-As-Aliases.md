---
title: "ADR-0055: The engine uses names of its own, and the older Roblox-style names stay as deprecated aliases"
type: adr
adr: 55
adr_status: Accepted
date: 2026-12-01
supersedes:
superseded_by:
affects: [script, core, editor, blocks, project]
source: [crates/core/src/class.rs, crates/script/src/definitions.rs]
docs: [docs/research/naming.md, docs/development-policy.md]
tags: [adr, scripting, editor, naming]
---

# ADR-0055: The engine uses names of its own, and the older Roblox-style names stay as deprecated aliases

- **Status:** Accepted (Paul asked on 2026-12-01 for every likeness to Roblox Studio to leave the editor, and chose "rename, keep old names as aliases")
- **Date:** 2026-12-01
- **Affected systems:** the script API and its definitions, Instance classes, the editor's wording, Blocks, project files

## Context and problem

Since 2026-11-10 the script API used Roblox-familiar names (`workspace`, `ReplicatedStorage`, `CFrame`, `ScreenGui`, `Humanoid`, `LocalScript`…) and the editor Roblox Studio's words (Baseplate, units, Toolbox, the Home, Model and Test tabs), with the rule "never Roblox branding". Paul asked for Axcenity to have names of its own that are memorable and approachable. Projects store class names in their world files, and scripts, Blocks, samples, templates and guides use the API names, so a rename breaks them unless something carries the old names.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Change only the editor's words | No breaking change | The API, the largest likeness, stays |
| **Rename, keep the old names as deprecated aliases, upgrade projects when opened** | Distinct names; existing projects, scripts and guides keep working | Two names for a while; the aliases are code to keep |
| Rename with no aliases | One name for everything | Old scripts the upgrade misses stop working |

## Decision

Rename the distinctive names to Axcenity's own (the table in `docs/research/naming.md`). Each old name keeps working as a deprecated alias; project files are upgraded on open and an **Update scripts** command rewrites scripts and Blocks. Plain words most engines share (Part, Instance, Vector3, Enum, `GetService`, `Touched`, `task`) stay.

## Reasons

- Axcenity is its own engine; its words should be too.
- Aliases keep every existing project and guide working while content moves over.

## Consequences

- Definitions and API pages carry both names until the aliases are dropped (Paul's call).
- New APIs take Axcenity names; `wiki/Guides/Recipes/Add-a-Script-API.md` and `wiki/Development/Coding-Standards.md` say so.
- A project upgraded by a newer editor can't be opened by an older one.

## Implementation references

- `docs/research/naming.md` (the names, the migration and the pull-request order)
- `crates/core/src/renames.rs`: every old name and its name now (classes, services, globals, value types, members, `RunService` events), which the script runtime, world and save readers and CSS selectors look up
- `crates/core/src/renames/lua.rs`, `crates/project/src/update_scripts.rs`, `crates/editor/src/app/update_scripts.rs`: **Edit ▸ Update Scripts…**, which rewrites a project's Lua and block scripts to the names now
- Blocks and UI Event Graphs write the names now (`crates/blocks-runtime/src/translate.rs`, `ui_graph.rs`); old-name Lua opens in the Blocks view as code blocks
- Samples, templates, the Learn and reference pages (`documentation/`) and the guides use the names now; `documentation/reference/scripting.md` ("Older names") lists the old ones for game makers
