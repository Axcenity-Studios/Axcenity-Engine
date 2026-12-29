---
date: 2026-12-25
history: Sketch features are made from the shapes their Shapes names, and only when the user picks them
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Sketches stay flat until a solid is picked; every operation previews until kept** (`editor` `app/shaping.rs` `Shaping`, `app/sketches/making.rs`, `history.rs` `take_back_above`/`drop_above`; `procedural` `sketch.rs` `feature_outlines`; `core` `class.rs` Extrude/Sweep/Revolve `Shapes`): drawing a shape no longer adds an Extrude (Paul: "I do not want the sketch to automatically extrude"); the Sketch panel's Make row adds Extrude, Cut, Sweep, Revolve or Loft from the picked shapes, and the feature stays open (arrow on it, red for a Cut, typed depth, Through all) until Enter/Done records it as one world step or Escape takes every step since back. Cuts into ordinary parts are made on confirm (unions are saved models); sketch solids and floor plan walls cut live. Ribbon draw tools draw into the active sketch instead of one new sketch per shape; an empty sketch is taken away. A Cut Extrude now has its arrow (`viewport/pull.rs` `far_cap`). `docs/editor/sketches.md`.
