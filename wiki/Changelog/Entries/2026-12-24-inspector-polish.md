---
date: 2026-12-24
---
- **Inspector overhaul polish: every Lighting number is a scrub box, the fog is one range** (`editor-kit` `numeric.rs` `Scale`, `scrub_with`, `range_scaled`; `editor` `properties/values.rs` `scrub_rule`, `range_pair`, `fixed_exposure`; `groups.rs` `hidden_by`; Paul's 2026-12-24 polish notes on PR 1315). Sun Illuminance (lux), shadow and fog distances (length unit, by orders of size), Fixed Exposure (EV; stored as 2^EV), Environment and bloom amounts are scrub boxes; FogStart/FogEnd (and a FogEffect's Start/End) are one Distance range row; Sun Illuminance hides in Artistic units and shadow Distance/Softness with shadows off; a name equal to its class is written once in the header. `docs/editor/selection.md`, `docs/editor/shell.md`.
