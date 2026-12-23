---
title: "ADR-0067: Section views cut in the pixel shader and fill the back faces they open"
type: adr
adr: 67
adr_status: Accepted
date: 2026-12-23
supersedes:
superseded_by:
affects: [render, scene, editor]
source: [crates/render/src/draw_list.rs, crates/render/src/lighting.wgsl, crates/render/src/shader.wgsl, crates/render/src/terrain.wgsl, crates/render/src/renderer/scene.rs, crates/editor/src/viewport/section.rs, crates/editor/src/app/sections.rs]
docs: [docs/editor/measure.md]
tags: [adr, rendering, editor, engineering]
---

# ADR-0067: Section views cut in the pixel shader and fill the back faces they open

- **Status:** Accepted (milestone M2 of the engineering toolkit plan, built in the plan's order with its recommended choices, Paul 2026-12-23)
- **Date:** 2026-12-23
- **Affected systems:** `render` (the draw list, the frame uniform, the scene and terrain shaders, one more item pipeline), the editor's viewport and Measure group

## Context and problem

Architecture work needs to see inside a building: a plan view cut at a height, and a box around a room. The floor plan tools wanted a cutaway too, and agreed to use this one rather than hide their own parts. Cut walls must read as solid, not as hollow shells, and a click must reach what's inside.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Hardware clip distances (`CLIP_DISTANCES`) | Cut before the pixel shader, cheapest | Not on DX12 in wgpu 30; the cut faces still show hollow |
| Hide whole parts above the cut (the editor's own visibility) | No renderer change | A wall that crosses the cut vanishes or stays whole; no plan view |
| Stencil caps (draw back faces into stencil, then a cap quad per plane) | Exact caps in any colour | A stencil buffer and two more passes per plane; harder with six planes |
| **`discard` past the planes, and draw solid one-sided items from both sides with back faces filled flat** | One uniform, one pipeline, works on every backend; caps come for free where a solid is closed | `discard` turns off early depth for those items while a section is on |

## Decision

`DrawList::section` holds up to six planes (`Section`, `SectionPlane`; `Section::below`, `Section::inside`). The frame uniform carries them, and `sectioned_out` in `lighting.wgsl` discards what's past one in the scene, depth-only, cut-out depth, prepass and terrain pixel shaders. While a section is on, solid one-sided items are drawn by `ItemPipelines::capped` (`fs_capped`, no culling): a back face, which only shows where the cut opened the item, is filled flat in the item's colour at a share of the scene's light, and drawn a hair toward the eye (`SECTION_FILL_LIFT`, 0.005 units plus 0.0005 per unit away, written as `frag_depth`). Without that, a wall's back face at its foot lies in the floor it stands on and loses to it, so the floor showed through the cut (the first GPU run of the picture test, on an RX 9070 XT). Moving the fill all the way to the cut fixed that but was wrong for items the cut doesn't open: a floor below the section height then showed its back face's fill over its own top (second GPU run), and the shader has no room left (16 inter-stage values) to pass an item's frame for an inside test. Writing depth turns off early depth testing for the capped pipeline, which only runs while a section is on. The no-`discard` `whole` pipelines are skipped while sectioned. Only the editor sets a section; a game never does.

The editor leaves out items cut away whole (`Section::hides_box`), so they cast no shadow into what's kept, and clicks are clipped to the kept stretch of the ray (`Section::clip`).

## Reasons

- Works on DX12, Vulkan and Metal with no new features, in the pipelines that already exist.
- A closed solid gets a filled cut face without knowing the plane, so six planes cost no more than one.
- A list with no section draws exactly as before: the planes' count is 0 and the `whole` pipelines stay.

## Consequences

- Items the cut goes through still cast whole shadows (the shadow passes aren't cut); items wholly cut away don't, as the editor leaves them out.
- Open meshes (a single plane, a leaf) show no fill, and see-through, cut-out and two-sided items aren't filled.
- Grass, water and sky aren't cut.
- While a section is on, solids lose early depth (their pixel shader may discard). The editor's view is the only user.

## Implementation references

- `crates/render/src/draw_list.rs` (`Section`, `SectionPlane`, `MAX_SECTION_PLANES`), `crates/render/src/renderer/lighting.rs` (`section_uniform`)
- `crates/render/src/lighting.wgsl` (`sectioned_out`), `crates/render/src/shader.wgsl` (`fs_capped`), `crates/render/src/terrain.wgsl`
- `crates/render/src/renderer/scene.rs` (`ScenePipeline::sectioned`, `ItemPipelines::of`)
- `crates/editor/src/viewport/section.rs` (`SectionCut`, `cut_open`, `pick_kept`), `crates/editor/src/app/sections.rs` (panel, `set_section_height`)
- Tests: `render` `renderer::tests::section`, editor `viewport::section::tests`, `app::sections::tests`
