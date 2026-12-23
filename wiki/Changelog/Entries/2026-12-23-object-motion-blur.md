---
date: 2026-12-23
history: Rendering: object motion blur (CameraBlur, per-pixel streak direction)
pages: Engine-Systems/Rendering
by: Claude
---
- **Object motion blur: CameraBlur and each pixel's own streak direction** (`render` `temporal.wgsl` `blurred_motion`, `camera_motion_at`, `fs_motion_blur`; `LensEffects::motion_blur_camera`; `MotionBlurEffect.CameraBlur`; Paul 2026-12-23 "object based motion blur"; `docs/rendering/temporal.md`). **Decision:** per-object blur already existed (motion vectors per moving item); this adds a camera share instead of a separate object-only pass, computed in the blur pass from depth and last frame's camera, and dual-direction sampling inside the existing McGuire filter. The share is its own field, so the movie window's strength and a physical camera's shutter angle scale `motion_blur` as before. Tests: `renderer/temporal.rs`.
