---
date: 2026-12-29
history: Ferry engine hum is a nine-second loop of two engines
pages: Engine-Systems/Terrain
by: Claude
---
- **The ferry's engine hum no longer sounds like a short repeating pattern** (coordinator's review of the sounds PR: the two-second loop was heard as one). `ferry/sounds.rs` `engine()` is now nine seconds (`ENGINE_LOOP`). Two engines fire at 36 and 36.44 Hz (324 and 328 firings a loop), half a firing apart, so the pair beat slowly. Each engine swells on two slow sines of different lengths (9 s and 3 s; 4.5 s and 1.8 s), which change its loudness by up to about 10% and its pitch by a few tenths of a percent. Its firing count is worked out whole (the pitch swell integrated), so every tone comes back to a whole cycle at the seam. Each firing's thump now swells in rather than starting on an edge, and the rumble is filtered twice. The loudness is the same as before. Test: `the_engines_hum_rises_and_falls_slowly_and_unevenly`. `docs/editor/ferries.md`.
