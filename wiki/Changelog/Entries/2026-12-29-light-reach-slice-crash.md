---
date: 2026-12-29
pages: Engine-Systems/Rendering
by: Claude
---
- **No panic when a light's reach just misses a depth slice** (`render/src/renderer/lighting.rs` `light_spans`; the furniture thread's evening house, a streetlight RectLight with Range 48 seen from about 30 m). `light_slices` takes a slice a hair past each end of a light's sphere, and `slice_reach` pads each slice by 1%: when the sphere began just past a slice's padded far edge (45.70821 against 45.707382), the narrowed `near` passed `far` and `grazing.clamp(near, far)` panicked, in release builds too. Such a slice now takes the sphere's nearest end, so a pixel there still finds the light; a light that isn't a number takes its whole tiles. The renderer also puts dynamic resolution's scales in order (`DynamicResolution::checked`) before its own `clamp`. Test `light_spans_tests` sweeps 32,000 distances and ranges.
