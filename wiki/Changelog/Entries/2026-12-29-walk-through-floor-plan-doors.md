---
date: 2026-12-29
---
- **Characters walk through floor plan doors** (`procedural` `lib.rs`): a door's or window's `Casing` no longer collides. It's one swept MeshPart round three sides of the opening, and a MeshPart collides as its model's hull, so the hull filled the doorway and nobody could walk through an open floor plan door. The frame and the wall either side still collide. Generated parts are made again when a project opens, so saved houses get it too; a baked plan keeps the old casing until it's baked again. Test `a_doors_casing_lets_you_walk_through_the_doorway`. `docs/editor/floor-plans.md`.
