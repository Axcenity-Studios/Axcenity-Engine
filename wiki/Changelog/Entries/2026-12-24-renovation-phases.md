---
date: 2026-12-24
---
- **Renovation phases** (`editor` `phases.rs`, `app/phases.rs`): Model > Measure > Phases marks the selection Existing, Demolish or New with the `RenovationPhase` attribute (one undo step; a mark covers everything inside and everything a generator builds, unmarked is Existing), and picks a phase view: Phases in Color, Before, Demolition or After. A left-out phase joins the hidden-layer sets (not drawn, not in the Explorer, clicked through); the colours are laid over the draw list after the section cut. Tool comparison stage 6. `docs/editor/measure.md`.
