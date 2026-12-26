---
date: 2026-12-25
history: Stair styles look more like real stairs: galvanized Industrial, granite Stone, formed Concrete sides, light new Deck lumber, and three new library materials
pages: Architecture/Splines-and-Procedural
by: Claude
---
- **Stair style looks** (`procedural` `floor_plan/stair_styles.rs`; editor `app/architectural_materials.rs`; maps `assets/architecture/`): compared with real photos, Industrial is now galvanized steel all through (neutral grey and only partly metal: fully metal it mirrored the sky and read blue), Stone is honed granite (no grain, so its underside no longer shows wood-like bands), Concrete's core, risers and waist are formed concrete (panel lines, tie holes, pits) under a thin troweled top in the treads' look and Deck is new pressure-treated lumber. New library materials in Porch & site: Galvanized steel (drawn), Formed concrete (Poly Haven concrete_wall_008), Honed granite (ambientCG Granite002A) and New deck boards (Poly Haven wood_floor_deck, light); `bake.py --only` bakes just the named sets. Stairs already placed keep their own colours and files; only a style picked from now on gets the new ones. `docs/editor/floor-plans.md`, `docs/editor/building.md`.
