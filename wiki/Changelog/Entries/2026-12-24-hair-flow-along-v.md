---
date: 2026-12-24
by: Claude
---
- **Hair strands run root to tip down the texture, as their flow maps say** (`render` `hair.wgsl` `hair_toward_root`): the shader took the texture's +V as `cross(normal, tangent) * w`, which points up the texture on imported meshes (glTF, `assets::tangents`). So on every shipped hairstyle the strands ran tip to root: the white primary highlight lay toward the tips, the tinted secondary toward the roots, and a flow map's V was mirrored. The built-in shapes took the same sign on 2026-12-23 (#1296, upright part textures), which broke four hair render tests on the test ball; they pass again. With the highlight in its place, a flat card lit whole as one rectangle, so each drawn strand of a card or cap is now up to 30% rougher or smoother than the next (`HAIR_ROUGH_SPREAD`) and the highlight lies along the strands. `docs/rendering/hair.md` "What it draws".
