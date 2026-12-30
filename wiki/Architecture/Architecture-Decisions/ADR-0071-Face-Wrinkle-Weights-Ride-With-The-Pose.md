---
title: "ADR-0071: A face's wrinkle weights ride with the pose"
type: adr
adr: 71
adr_status: Proposed
date: 2026-12-30
supersedes:
superseded_by:
affects: [render, scene, assets]
source: [crates/render/src/renderer/posing.rs, crates/render/src/posing.wgsl, crates/render/src/shader.wgsl, crates/render/src/skin.wgsl, crates/render/src/renderer/lighting.rs, crates/scene/src/mesh_cache.rs, crates/assets/src/model.rs, assets/characters/human/wrinkles.py]
docs: [docs/rendering/skin.md, docs/rendering/animation.md]
tags: [adr, rendering, characters]
---

# ADR-0071: A face's wrinkle weights ride with the pose

- **Status:** Proposed (the facial expressions thread, 2026-12-30, after the coordinator passed the wrinkle previews; Paul asked for wrinkles that follow the expression).
- **Date:** 2026-12-30
- **Affected systems:** Render (posing pass, item shader, skin shading), Scene (per-pose strengths), Assets (material extras).

## Context and problem

A frown, a smile or a squint folds the skin in lines a few millimetres apart: between the brows, across the forehead, beside the nose, at the eyes' outer corners. The human base's mesh has a corner every 6 mm or so there, so blend shapes can move the skin but can't fold it, and the faces looked smooth in every expression.

A wrinkle map (a texture of the folds) is the usual answer, but its strength has to change with the expression, region by region and side by side, every frame, while the face keeps one material: a material per strength would break batching and fill the material cache with one-frame copies. The item shader also had no texture slot free and no room for another varying (16 values from vertex to pixel, counting the facing, were all used).

## Decision

1. **One map per skin, in the slot skin had free.** The map (slope in red and green, the region in blue as `15 × (index + 1)`, the crease's darkness in alpha) is bound in the specular map's place, which skin shading never read; a skin with a defined normal map (which uses that place) has no wrinkles. Its slope rides in `MapsUniform::specular.x`, also unread for skin. The region code is read from the nearest texel and spaced 15 apart, so a BC7 copy reads the same region.
2. **Strengths come from the blend shapes, on the CPU.** The material's extras (`axcenity_wrinkles`) list, per region, terms of named shapes' weights (`gain × Π weight^power`, summed, at most 1). `scene` works them out from each pose's weights, so any face that moves by blend shapes, an animation, a script or the Character Studio, wrinkles alike, and a model maker sets what shows each region in the file.
3. **The strengths ride with the pose, not the material.** They are set on the pose's `render::Skin` (16 bytes) and the posing pass writes them, with a mark, into one extra posed corner just before the item's own (`wrinkle_header`). The vertex shader reads that corner (it already reads the posed buffer) and passes the four words to the pixel flat. To free the varying, `hangs` became a flag on `role`.
4. **Zero is exact.** Weights of 0, no weights, or no map draw the skin bit for bit as before (tested).

## Consequences

- A face's expression shows its folds region by region with no new pass and no new material per frame; 20 bytes of posed buffer per wrinkled item, a few reads per pixel of wrinkled skin.
- The posed buffer is no longer corners only: a range may start one corner early. `cs_pose` leaves a corner no job holds, and new readers must skip the header (only `item_wrinkles` reads it).
- The specular slot is shared: a skin can't have both a defined normal map and wrinkles. If skin ever needs its own specular map, the wrinkle map needs another place.
- The varyings are full again; the next per-item value from vertex to pixel has to be packed into an existing one.
- Ray traced reflections and GI see the skin without its wrinkles; garments, beards and makeup over a crease don't fold with it.
