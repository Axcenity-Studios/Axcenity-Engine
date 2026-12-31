---
date: 2026-12-31
---
- **Lashes stay smooth as a blink opens** (`crates/render/src/temporal.wgsl`). Where TAA drops a pixel's history (something uncovered), it kept the first frame after for about 20 frames, so a hair card's hashed cut-outs, uncovered, stayed dots: lashes for several frames as a blink's lid swept off the eye. The history now counts the frames it holds (its alpha) and a pixel that starts again averages them evenly, and on a character's pixels the 3×3 around stands in for the first frame. Settled pixels are unchanged; what moving parts uncover elsewhere stays sharp (the ghost test's counts are the same). Test: `a_characters_hair_card_uncovered_is_not_bare_dots` (smooth again in 6 frames, 17 before). See `docs/rendering/temporal.md`.
