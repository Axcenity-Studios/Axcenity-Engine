// Ray traced GI's last step (renderer/ray_gi.rs): writes each probe of the
// batch, as `ray_gi.wgsl` traced or relit it, over its place in the light
// probes' buffer, which the frame's scene reads. One thread a probe.

// The batch's size: `RayGi.relight.w` in ray_gi.wgsl (the rest unused).
struct Scatter {
    counts: vec4<u32>,
    settings: vec4<f32>,
    relight: vec4<u32>,
    // x: where the probes' visibility starts in `light_probes` (0: none).
    visibility: vec4<u32>,
}

@group(0) @binding(0) var<uniform> gi: Scatter;
// Two a probe: xyz where it stands, w its place (the bits of a u32), then
// its cache slot.
@group(0) @binding(1) var<storage, read> gi_batch: array<vec4<f32>>;
// `GI_TRACED_ENTRIES` a probe of the batch: its four coefficients, then
// its visibility and where it was moved (`SEEN_ENTRIES`).
@group(0) @binding(2) var<storage, read> gi_traced: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> light_probes: array<vec4<f32>>;

// Must match ray_gi.wgsl's and lighting.wgsl's.
const GI_TRACED_ENTRIES: u32 = 37u;
const SEEN_ENTRIES: u32 = 33u;

@compute @workgroup_size(64)
fn cs_scatter_probes(@builtin(global_invocation_id) id: vec3<u32>) {
    let entry = id.x;
    if entry >= gi.relight.w {
        return;
    }
    let place = 4u * bitcast<u32>(gi_batch[2u * entry].w);
    if place + 4u > arrayLength(&light_probes) {
        return;
    }
    for (var k = 0u; k < 4u; k++) {
        light_probes[place + k] = gi_traced[GI_TRACED_ENTRIES * entry + k];
    }
    let seen = gi.visibility.x + SEEN_ENTRIES * (place / 4u);
    if gi.visibility.x != 0u && seen + SEEN_ENTRIES <= arrayLength(&light_probes) {
        for (var k = 0u; k < SEEN_ENTRIES; k++) {
            light_probes[seen + k] = gi_traced[GI_TRACED_ENTRIES * entry + 4u + k];
        }
    }
}
