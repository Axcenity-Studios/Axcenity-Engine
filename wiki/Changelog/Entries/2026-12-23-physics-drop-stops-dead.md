---
date: 2026-12-23
history: Physics Drop falls smoothly and stops dead; thin parts no longer rest half inside Terrain (FIX_INTERNAL_EDGES)
pages: Architecture/System-Inventory
by: Claude
---
- **Physics Drop stops dead** (`editor` `physics_drop.rs`, `physics` `shapes.rs`): Paul saw dropped objects "glitch and stutter rather than just drop dead and stop". Three causes: the editor drew the drop's 60 Hz steps as they came, so at 144 fps a fall moved on only some frames (now blended between steps); a debris rock kept rocking and creeping on its hull for over 12 s (dropped parts no longer bounce, and each welded group is anchored in the drop's copy once it has barely moved for 0.3 s); and a thin plank landing tumbling on Terrain rested with one end up to 1.2 units inside it, never on a Part floor (the Terrain heightfield now uses parry's `FIX_INTERNAL_EDGES`). A boulder and a plank now settle in about 1.2 s. Details: `docs/editor/physics-drop.md`, `docs/architecture/physics.md` (Terrain ground).
