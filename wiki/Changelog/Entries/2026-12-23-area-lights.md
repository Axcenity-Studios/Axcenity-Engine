---
date: 2026-12-23
history: Rendering: area lights (RectLight over its whole face, SourceRadius bulbs)
pages: Engine-Systems/Rendering
by: Claude
---
- **Area lights: RectLights lit over their whole rectangle, sized bulbs** (`render` `lighting.wgsl` `LampLobes`, `rect_lobes`, `bulb_lobes`, `area_edge`, `area_spread`, `shade_lobes_apart`; `Light::radius` in `LightRaw::rect.w`; PointLight and SpotLight `SourceRadius`; Paul 2026-12-23 "dynamic area lights"; `docs/rendering/lights.md`). **Decision:** analytic area lighting without lookup tables (horizon-clipped polygon irradiance for diffuse, Karis's representative point for specular), not LTC, since the item shader has no texture slot for its tables; the rect light's radiance is its brightness over its area so its far-field light is unchanged. Surfaces' main and see-through paths only; skin, hair, cloth, toon and volumetric fog keep `lamp_reach`'s nearest point. Tests: `renderer/tests/area_lights.rs`.
