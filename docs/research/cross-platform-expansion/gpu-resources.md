# Shader resources against a small GPU (AXP1-F)

What each entry point of every shader the player builds binds, per shader stage, counted by `renderer/tests/gpu_limits.rs` (`AXCENITY_GPU_REPORT=<file> cargo test -p axcenity-render --lib gpu_limits`) on the AXP1-F branch, 2026-12-01. Each fits WebGPU's default limits, the `small_gpu` profile (`docs/architecture/portability.md`, "Smaller GPUs"): 8 storage buffers, 12 uniform buffers, 16 sampled textures, 4 storage textures and 16 samplers a stage, 4 bind groups and 16 vertex attributes. **Bold** counts are over wgpu's downlevel limits (4 storage buffers and 4 storage textures a stage), which some older Android Vulkan drivers report; AXP2 compares this table with the reference devices' real limits (decision D6).

These are the resources a shader reads. A bind group layout visible to more stages than read it counts there too, which wgpu checks whenever a device with these limits makes the layout (every render test does). An entry point that's the same in several modules (the scene's template is in the scene, grass and both water modules) is listed once, where it's first seen. The editor's debug views, Path Traced view and Ray Hits view are left out.

| Shader | Entry point | Storage buffers | Uniform buffers | Sampled textures | Storage textures | Samplers | Acceleration structures | Bind groups | Vertex attributes |
|---|---|---|---|---|---|---|---|---|---|
| scene | vs_main (Vertex) | 3 | 2 | 0 | 0 | 0 | 0 | 2 | 16 |
| scene | vs_outline (Vertex) | 3 | 2 | 0 | 0 | 0 | 0 | 2 | 16 |
| scene | fs_outline (Fragment) | 0 | 2 | 0 | 0 | 0 | 0 | 2 | 0 |
| scene | vs_shadow (Vertex) | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 7 |
| scene | vs_shadow_cut_out (Vertex) | 2 | 3 | 0 | 0 | 0 | 0 | 2 | 11 |
| scene | fs_shadow_cut_out (Fragment) | 0 | 1 | 2 | 0 | 1 | 0 | 2 | 0 |
| scene | fs_main (Fragment) | **6** | 2 | 15 | 0 | 5 | 0 | 2 | 0 |
| scene | fs_see_through (Fragment) | **6** | 2 | 15 | 0 | 5 | 0 | 2 | 0 |
| scene | fs_prefilled (Fragment) | **6** | 2 | 15 | 0 | 5 | 0 | 2 | 0 |
| scene | fs_probe_flat (Fragment) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| scene | fs_probe_carried (Fragment) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| scene | fs_probe_surface (Fragment) | 1 | 2 | 8 | 0 | 2 | 0 | 2 | 0 |
| scene | fs_depth_only (Fragment) | 0 | 2 | 3 | 0 | 2 | 0 | 2 | 0 |
| scene | fs_depth_coverage (Fragment) | 0 | 1 | 2 | 0 | 1 | 0 | 2 | 0 |
| scene | fs_prepass (Fragment) | 1 | 2 | 8 | 0 | 2 | 0 | 2 | 0 |
| scene | fs_prepass_standard (Fragment) | 1 | 2 | 8 | 0 | 2 | 0 | 2 | 0 |
| scene | vs_motion (Vertex) | 3 | 2 | 0 | 0 | 0 | 0 | 4 | 12 |
| scene | fs_motion (Fragment) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| scene | vs_sky (Vertex) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| scene | fs_sky (Fragment) | 0 | 1 | 2 | 0 | 1 | 0 | 3 | 0 |
| grass | vs_grass (Vertex) | 1 | 2 | 0 | 0 | 0 | 0 | 3 | 0 |
| grass | fs_grass (Fragment) | **6** | 2 | 7 | 0 | 3 | 0 | 3 | 0 |
| grass | fs_grass_depth (Fragment) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| grass | fs_grass_prepass (Fragment) | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| grass placing | grass_place (Compute) | 2 | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| grass placing | grass_cap (Compute) | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| water | vs_water (Vertex) | 0 | 2 | 1 | 0 | 1 | 0 | 2 | 16 |
| water | fs_water (Fragment) | **6** | 2 | 7 | 0 | 3 | 0 | 2 | 0 |
| ray traced water | fs_water (Fragment) | **7** | 3 | 7 | 0 | 3 | 1 | 4 | 0 |
| terrain | vs_terrain (Vertex) | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 7 |
| terrain | fs_terrain (Fragment) | **6** | 2 | 12 | 0 | 5 | 0 | 2 | 0 |
| terrain | fs_terrain_prepass (Fragment) | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| decals | vs_decal (Vertex) | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 10 |
| decals | fs_decal (Fragment) | **6** | 1 | 9 | 0 | 4 | 0 | 3 | 0 |
| sprites | vs_main (Vertex) | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 3 |
| sprites | fs_main (Fragment) | 0 | 1 | 1 | 0 | 1 | 0 | 2 | 0 |
| particles | simulate (Compute) | 2 | 2 | 2 | 0 | 0 | 0 | 3 | 0 |
| particles | sort (Compute) | 1 | 2 | 0 | 0 | 0 | 0 | 2 | 0 |
| particles | write (Compute) | 3 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| volumetric fog | cs_scatter (Compute) | 4 | 2 | 4 | 1 | 2 | 0 | 2 | 0 |
| volumetric fog | cs_gather (Compute) | 0 | 1 | 1 | 1 | 0 | 0 | 2 | 0 |
| volumetric fog | vs_composite (Vertex) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| volumetric fog | fs_composite (Fragment) | 0 | 1 | 2 | 0 | 1 | 0 | 2 | 0 |
| cloud trace | vs_screen (Vertex) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| cloud trace | fs_fill (Fragment) | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| cloud trace | fs_trace (Fragment) | 0 | 1 | 2 | 0 | 2 | 0 | 2 | 0 |
| cloud trace | fs_resolve (Fragment) | 0 | 1 | 3 | 0 | 1 | 0 | 3 | 0 |
| sun rays | vs_main (Vertex) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| sun rays | fs_sun_rays (Fragment) | 0 | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| ray traced GI | cs_trace_probes (Compute) | **8** | 2 | 3 | 0 | 3 | 1 | 2 | 0 |
| ray traced GI | cs_relight_probes (Compute) | **5** | 2 | 2 | 0 | 2 | 0 | 2 | 0 |
| ray traced GI (software) | cs_trace_probes (Compute) | **7** | 2 | 2 | 0 | 2 | 0 | 2 | 0 |
| ray traced reflections | cs_trace_reflections (Compute) | **6** | 2 | 3 | 0 | 1 | 1 | 2 | 0 |
| screen reflections | cs_screen_reflections (Compute) | 1 | 1 | 3 | 0 | 1 | 0 | 1 | 0 |
| ray sway | cs_bend (Compute) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| posing | cs_shapes (Compute) | 4 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| posing | cs_pose (Compute) | **6** | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| ray traced AO | fs_ray_occlusion (Fragment) | 2 | 2 | 3 | 0 | 1 | 1 | 2 | 0 |
| environment bake | vs_face (Vertex) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| environment bake | fs_sky_face (Fragment) | 0 | 1 | 1 | 0 | 1 | 0 | 1 | 0 |
| environment bake | fs_downsample (Fragment) | 0 | 0 | 1 | 0 | 1 | 0 | 1 | 0 |
| environment bake | fs_prefilter (Fragment) | 0 | 1 | 1 | 0 | 1 | 0 | 1 | 0 |
| post | fs_upsample (Fragment) | 0 | 0 | 1 | 0 | 1 | 0 | 1 | 0 |
| post | fs_composite (Fragment) | 0 | 2 | 3 | 0 | 1 | 0 | 2 | 0 |
| post | fs_fxaa (Fragment) | 0 | 0 | 1 | 0 | 1 | 0 | 1 | 0 |
| upscale | fs_easu (Fragment) | 0 | 0 | 1 | 0 | 0 | 0 | 1 | 0 |
| upscale | fs_rcas (Fragment) | 0 | 0 | 1 | 0 | 0 | 0 | 1 | 0 |
| ambient occlusion | fs_occlusion (Fragment) | 0 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| ambient occlusion | fs_occlusion_classic (Fragment) | 0 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| ambient occlusion | fs_blur (Fragment) | 0 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| edges | fs_edges (Fragment) | 0 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| depth of field | fs_depth_of_field (Fragment) | 0 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| temporal | fs_camera_motion (Fragment) | 0 | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| temporal | fs_taa (Fragment) | 0 | 1 | 5 | 0 | 1 | 0 | 1 | 0 |
| temporal | fs_taau (Fragment) | 0 | 1 | 5 | 0 | 1 | 0 | 1 | 0 |
| temporal | fs_tile_max (Fragment) | 0 | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| temporal | fs_motion_blur (Fragment) | 0 | 1 | 4 | 0 | 0 | 0 | 1 | 0 |
| ray traced GI (scatter) | cs_scatter_probes (Compute) | 3 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| depth start | fs_main (Fragment) | 0 | 0 | 2 | 0 | 0 | 0 | 1 | 0 |
| ui | vs_main (Vertex) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 14 |
| ui | fs_main (Fragment) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| ui | fs_image (Fragment) | 0 | 0 | 1 | 0 | 1 | 0 | 1 | 0 |
| ui | fs_sheet (Fragment) | 0 | 0 | 1 | 0 | 1 | 0 | 1 | 0 |
| light probe sum | sum_probe (Compute) | 1 | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| ray traced cut-outs | cs_extract (Compute) | 3 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| ray traced shadows | cs_trace (Compute) | **6** | 1 | 3 | 0 | 1 | 1 | 1 | 0 |
| ray traced shadows | cs_fill (Compute) | 3 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| ray traced shadows | cs_blur_across (Compute) | 2 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| ray traced shadows | cs_blur_down (Compute) | 2 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| ray traced shadows | cs_air (Compute) | 3 | 1 | 1 | 0 | 1 | 1 | 1 | 0 |
| automatic exposure | cs_histogram (Compute) | 1 | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| automatic exposure | cs_reduce (Compute) | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| grid | vs_main (Vertex) | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| grid | fs_main (Fragment) | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| water copy | vs_copy (Vertex) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| water copy | fs_copy (Fragment) | 0 | 1 | 2 | 0 | 0 | 0 | 1 | 0 |
| camera probe mirror | fs_mirror (Fragment) | 0 | 0 | 1 | 0 | 0 | 0 | 1 | 0 |
| material that doesn't compile | fs_main (Fragment) | **6** | 2 | 13 | 0 | 4 | 0 | 2 | 0 |
| material that doesn't compile | fs_see_through (Fragment) | **6** | 2 | 13 | 0 | 4 | 0 | 2 | 0 |
| material that doesn't compile | fs_prefilled (Fragment) | **6** | 2 | 11 | 0 | 4 | 0 | 2 | 0 |
| material that doesn't compile | fs_probe_surface (Fragment) | 1 | 1 | 3 | 0 | 1 | 0 | 2 | 0 |
| material that doesn't compile | fs_prepass (Fragment) | 1 | 2 | 3 | 0 | 1 | 0 | 2 | 0 |
| material that doesn't compile | fs_prepass_standard (Fragment) | 1 | 2 | 3 | 0 | 1 | 0 | 2 | 0 |
