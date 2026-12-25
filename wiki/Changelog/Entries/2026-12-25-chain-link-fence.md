---
date: 2026-12-25
history: Floor plans: chain link fences
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Chain link fences** (building gap list item 9): PlanFence `Style` ChainLink, built by `floor_plan/fences/chain_link.rs`: galvanized 2 inch woven wire as one see-through sheet a bay (a generated 128-pixel picture of the weave with its holes cut out, alpha mask, drawn from both sides), round pipe posts with loop and dome caps, a pipe top rail and a tension wire, and pipe-frame gates. `building::Swept` gained `cutout` (`Cutout::ChainLink`), which `swept_model` turns into that material under its own name so a built-in material's look doesn't replace it. `docs/editor/floor-plans.md`, PlanFence.
