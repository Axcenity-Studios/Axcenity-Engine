---
date: 2026-12-25
history: Floor plans: chain link fences
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Chain link fences** (building gap list item 9): PlanFence `Style` ChainLink, built by `floor_plan/fences/chain_link.rs`: galvanized 2 inch fabric woven from real 3.4 mm wire (zigzag pickets hooked through each other at every knuckle) as a `building::Wire` solid, which `swept_model` draws with `ModelMaterial::wire_radius` so the renderer keeps it a pixel wide and fades it far off (an even haze, not wire breaking up), with its own simpler copy, and past ~57 m (the renderer's last level) a `Haze` instead: one blended see-through sheet as opaque as the wire's share of it, so a 500 m run seen from 245 m is ~75,000 triangles, not ~2.8 million (100 m from its end: 1.07 million with shadows, build ~40 ms); tension bars, bands, bolts and rail end cups at the run's ends, ties to the top rail and line posts, hog rings to the tension wire; round pipe posts with loop and dome caps, a pipe top rail, pipe-frame gates with the fabric tied inside, hung on galvanized band-and-clamp pipe hinges with a fork latch; posts, rails and caps 16 sides, shaded smooth. A flat cut-out picture was tried first: its mipmaps averaged the holes away, so far runs and gates vanished, and its shadow went with them. `docs/editor/floor-plans.md`, PlanFence.
