---
title: "ADR-0059: One schema of Instance properties in core"
type: adr
adr: 59
adr_status: Accepted
date: 2026-12-02
supersedes:
superseded_by:
affects: [core, script, editor, project, net]
source: [crates/core/src/schema.rs, crates/core/src/class.rs, crates/script/src/types.rs, crates/editor/src/properties/values.rs, crates/project/src/world_file.rs]
docs: [docs/architecture/data-model.md, docs/research/feature-expansion/README.md, docs/research/engineering-audit/README.md]
tags: [adr, core, scripting, editor]
---

# ADR-0059: One schema of Instance properties in core

- **Status:** Accepted (Paul approved the feature expansion order, AE-00 first, with decision AE-D1 on 2026-12-02)
- **Date:** 2026-12-02
- **Affected systems:** core, script, editor, project, net

## Context and problem

What a class's properties are, which enum each holds, which are read-only to scripts, which the editor shows where, and how they are described to luau-lsp is kept by hand in at least five places: `core/src/class.rs` (names, types, defaults), `script/src/definitions/docs.rs`, the editor's `properties/groups.rs` and `values.rs`, `script/src/types.rs`, and `project/src/world_file.rs` (engineering audit EA01-7, roadmap R25). The enum item lists were written twice (script and editor), and world files and `World::set_property` took any `"Enum.Item"` text: `ActuatorType.Rocket`, or a `FracturePattern` item in an `ActuatorType` property.

The feature expansion program (AE-01: items, combat, progression, crafting, game modes) adds many classes and enums. Each would be another five hand edits.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Keep the copies and add tests that compare them | No new structure | Every new class still means five edits; the tests only find a miss after it happens |
| A schema in `core`, read by every other crate; storage unchanged | One edit per property; core can check values itself; L1 typed slots can build on it later | A migration across crates, done in steps |
| Generate the copies from a separate description file (JSON or a build script) | One source | A second language for class definitions; build-script cost; defaults are Rust values today |
| L1 typed property slots now | Faster lookups | Measured at about 9% of an S10k frame (PR #59), parked; it needs the schema first anyway |

## Decision

`core::schema` is the engine's one description of Instance properties. Other crates read it instead of keeping their own lists. Storage stays as it is: the per-Instance property map and `Value`.

It is built in steps, each its own pull request:

1. **Property enums** (this ADR's first step): `schema::PROPERTY_ENUMS` lists every enum a property holds as `Value::EnumItem`, with its items. `World::set_property` and world files refuse an item that isn't in its property's enum, or that belongs to another enum, with a message that lists the items. Scripts' `Enum.X:GetEnumItems()` and the editor's dropdowns read it.
2. **Property info**: a `PropertyInfo` per class property (name, default and so kind, enum items, motion, and why scripts may only read it), derived from `default_properties` plus tables in `schema.rs`, with tests that each table entry names a real property. Facts that belong to one reader (an editor section, the replicated list) join it with that reader in step 3.
3. **Readers**: script definitions, the editor's sections and read-only rules, and the network's motion and replicated lists read `PropertyInfo`, one crate per pull request, each removing its copy.

Enums with a Rust type of their own (`Material`, `PartType`, `TextureChannel`, `ParticleType`, `ToneMapping`) stay typed. Enums no property holds (`KeyCode`, graphics settings, `RaycastFilterType`, `HumanoidStateType`) stay with the scripts that use them, since `core` has no engine-crate dependencies.

## Reasons

- One edit per property is what makes AE-01's new classes cheap and keeps the editor, scripts and files agreeing.
- A value check in `core` protects every path into the World (scripts, the editor, MCP, world files, Collaborate) at once.
- Leaving storage alone keeps the risk low and leaves L1 open, measured, for later.

## Consequences

- A world file with an enum item its enum lacks no longer loads silently with a value nothing understands; it fails with `World.Hinge.ActuatorType: ActuatorType has no item ...`, like any other badly typed property. Files the engine wrote are unaffected (its tests check every default).
- A script that sets an item of the wrong enum (`hinge.ActuatorType = Enum.FracturePattern.Uniform`) gets an error instead of a value nothing reads.
- The check runs only for enum-item values, so physics' position writes cost nothing more.
- A new enum-valued property needs its enum in `schema.rs`; `schema_tests` fails until it is there.
- Revisit if typed property slots (L1) are taken up: they would read the same table.

## Implementation references

- `crates/core/src/schema.rs`, `schema_tests.rs`; `World::set_known_property` (`PropertyError::BadEnumItem`)
- `crates/script/src/types.rs` (`EnumType::item_names`), `crates/editor/src/properties/values.rs` (`enum_items`), `crates/project/src/world_file.rs` (`apply_properties`)
- Feature expansion AE-00.1 (`docs/research/feature-expansion/README.md`), engineering audit EA01-7, roadmap R25
