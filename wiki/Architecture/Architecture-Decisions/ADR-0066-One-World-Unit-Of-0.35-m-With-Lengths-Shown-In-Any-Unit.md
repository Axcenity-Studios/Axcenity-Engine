---
title: "ADR-0066: One world unit of 0.35 m, written once, with lengths shown and typed in any unit"
type: adr
adr: 66
adr_status: Accepted
date: 2026-12-23
supersedes:
superseded_by:
affects: [core, editor, editor-kit, gameplay, project, vr-play]
source: [crates/core/src/units.rs, crates/editor-kit/src/lengths.rs, crates/editor-kit/src/number_math.rs, crates/editor/src/import_dialog/settings.rs]
docs: [docs/editor/units.md]
tags: [adr, units, editor, engineering]
---

# ADR-0066: One world unit of 0.35 m, written once, with lengths shown and typed in any unit

- **Status:** Accepted (Paul picked the engineering toolkit plan's recommended choices on 2026-12-23, keeping 1 unit = 0.35 m)
- **Date:** 2026-12-23
- **Affected systems:** `core` (the constant), the editor's overlays, number boxes and import dialog, and the crates that had their own copy

## Context and problem

The engineering toolkit (measuring, takeoffs, CAD imports, physical cameras) needs lengths that mean something in metres and feet. The audit found the unit written in four places (`5.0 / 1.75` in sound, firearms, the default humanoid and VR) and two looks tuned to 0.28 m. Model imports treat a file's metre as one unit, so a 1 m CAD box came in 2.86 times too small beside a character.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Change the world unit to 1 m | Imports and CAD numbers match without a factor | Re-tunes physics (gravity 196.2), characters, speeds and every saved world |
| **Keep 0.35 m, write it once, convert only at the edges** | Nothing saved changes; games behave as before | A factor (2.857) wherever metres meet units |
| A per-project unit | Each project picks | Every system would read the setting; worlds stop being portable between projects |

## Decision

`core::units::UNITS_PER_METRE` is the one unit, and every copy reads it. Lengths are stored in units. The editor shows them in a chosen unit (`editor_kit::lengths`, Settings > Units, saved between runs), and number boxes take a unit after a length (`2m`, `5' 6 1/2"`). The import dialog offers Real size (×2.857) beside the default 1.

## Reasons

- No saved project, physics tuning or script changes meaning.
- Converting only where people read or type lengths keeps the engine's maths in one unit.

## Consequences

- Imports stay at 1 file metre = 1 unit by default, so old presets and imports behave as before; CAD and building models need Real size (or a preset that saves it).
- Water waves' gravity and distance haze keep their tuned 0.28 m and 2 m figures until physical light units (milestone M7) revisit the atmosphere.
- The grid's row numbers stay in units; only its corner label follows the chosen unit.

## Implementation references

- `crates/core/src/units.rs` (`UNITS_PER_METRE`, `LengthUnit`, `format_length`, `suffix_factor`)
- `crates/editor-kit/src/lengths.rs`, `crates/editor-kit/src/number_math.rs`
- `crates/editor/src/app/settings.rs` (Units section), `crates/editor/src/import_dialog/settings.rs` (Real size)
