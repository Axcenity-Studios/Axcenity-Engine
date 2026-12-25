---
date: 2026-12-25
by: Claude
---
- **Ray traced GI's coarse probes are held to the weather field's open sky** (`render` lighting.wgsl `surroundings`, `PROBES_FIELD_FINER`; Paul: "The lighting in this shot magically changes when I get close to it"). Past 24 units the camera's 12-unit probe grid lit a wall under an eave as the open beside it, so with ray tracing on a house's shaded walls brightened by a quarter from far away. A grid coarser than 4 units now gives a surface no more than the field's open sky; light it already darkened is kept. Details: `docs/rendering/ray-tracing.md`.
