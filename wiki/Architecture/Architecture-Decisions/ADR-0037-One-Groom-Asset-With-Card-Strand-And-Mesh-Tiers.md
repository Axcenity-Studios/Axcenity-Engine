---
title: "ADR-0037: Hair is one groom asset with card, strand and mesh tiers; cards first, strands optional"
type: adr
adr: 37
adr_status: Accepted
date: 2026-11-14
supersedes:
superseded_by:
affects: [avatar, convert, anim, scene, render]
source: [crates/avatar/src/item.rs]
docs: [docs/development/character-studio/architecture.md, docs/development/character-studio/research.md]
tags: [adr, characters, hair, rendering]
---

# ADR-0037: Hair is one groom asset with card, strand and mesh tiers; cards first, strands optional

- **Status:** Accepted (Paul, 2026-11-14: plan D10 and section 0 decision 3)
- **Date:** 2026-11-14
- **Affected systems:** Character Data (`avatar`: groom items), `convert` (the groom converter, editor only), `anim` (spring bones, guide simulation), `scene` and `render` (card shading, the strand pipeline)

## Context and problem

Today's hair styles are voxel-remeshed solid masses (audit §2.2 defect 4): lumpy, floating off the scalp or sinking into the cheeks, with no strand detail. Production characters use cards for most hardware and strands where affordable (research §B.1). Paul decided: cards first, strands second, in three quality levels; strands are optional and scale independently, and a character always loads and draws without them.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Strands first | Most visible win | Most risk; no help for crowds or low-end GPUs |
| Separate assets per tier | Simple | Tiers drift apart; three things to author per style |
| One groom with card, strand and mesh tiers made from the same strands (chosen) | One authoring source; the runtime picks a tier per machine and distance | A converter and a binary groom file |
| TressFX, HairWorks | Existing | Frozen or closed |

## Decision

A hairstyle is one **groom item** (`kind: groom`) with up to three tiers: **cards** (alpha-clipped cards with hair shading and spring bones), **strands** (an optional `*.groom` file of strands, guides and scalp roots, drawn by a compute pipeline, CO14), and **mesh** (a solid fallback). A groom must have cards or a mesh. Cards are generated offline from the same strands. Grooms come from Blender hair curves or USD `BasisCurves`, converted on import by the editor-only `convert` crate (ADR-0027). A legal review of hair-rasterizer patents comes before strands ship.

## Reasons

- Every GPU and every NPC needs cards; strands then improve hero characters without becoming a dependency.
- One strand source keeps the tiers consistent.
- The groom file format is fixed in `architecture.md` §11 before Agent 3 starts, so the converter and runtime agree.

## Consequences

- The stylized hair styles are grooms with only a `mesh` tier today.
- Hair cards need cut-out-aware shadows and TAA-friendly alpha (CO7) to avoid slab shadows.
- Revisit tiers if mesh shaders become broadly available in wgpu, or if the patent review blocks the strand rasterizer.

## Amendment (2026-12-24): the strand tier is drawn as ribbons

Paul asked (2026-12-23) for strand hair whose single strands can be seen up close, with performance first. The strand tier is built, with these changes to the decision above, which otherwise stands (a groom still needs cards or a mesh, and draws without strands):

- **Drawn through the ordinary item pipelines, not a compute rasterizer.** Each strand is a ribbon of two corners a point that the vertex shaders spread to at least a pixel across, its true width becoming its opacity (hashed under TAA, alpha to coverage under MSAA; `docs/rendering/hair.md`, "Strands"). Lighting, shadows, motion vectors and posing are the hair cards' own, so nothing new runs per pixel. A compute rasterizer stays the way to revisit if strand counts must grow past about 30,000 a head.
- **Grown from the shipped hairstyles, not converted from Blender or USD curves.** `hair_strands.py` grows each style's strands over its own shell. The converter path (ADR-0027) is still the way in for an artist's groom; the file format is §11's version 1, unchanged.
- **Strands follow the body through anchors.** A strand point borrows the blend shapes of the shell corner nearest it (`Primitive::anchors`), not shapes of its own.
- **The patent review this decision asks for before strands ship has not been done.** The technique used (camera-facing strips widened to a minimum pixel width, with coverage as alpha) is long published and used in open source (AMD's TressFX, MIT licence). That is no legal opinion: Paul decides whether the review is needed before a release.
- Shown at distance by levels: all strands, then 30% of them drawn wider, then the hairstyle's own mesh. Movement and hats are follow-up work.

## Implementation references

- `crates/assets/src/model/groom.rs` (reading the file, `attach`, anchors), `crates/render/src/hair.wgsl` (`strand_spread`), `crates/render/src/posing.wgsl` (anchored jobs), `assets/characters/human/hair_strands.py` (the grower)
- `crates/avatar/src/item.rs` (`Groom`, `ItemKind::Groom`; the cards-or-mesh rule in `ItemManifest::validate`)
- Plan: D10, CO11 (cards), CO14 (strands)
