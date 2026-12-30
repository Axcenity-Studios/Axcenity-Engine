---
date: 2026-12-30
---
- **Debug builds stop writing shader source lines into SPIR-V** (`vendor/wgpu-hal` `vulkan/device.rs` `keep_shader_debug_info`): wgpu's debug flag, on in every debug build, made naga write each WGSL line into the SPIR-V, finding it by counting from the top of the source for every statement. Opening a forest project in a debug editor went from 89 s to 70 s (cloud, lavapipe, cold), about 28 s less CPU. `AXCENITY_SHADER_DEBUG_INFO=1` keeps the lines for RenderDoc. Release builds never wrote them. `docs/development.md`, `vendor/README.md`.
