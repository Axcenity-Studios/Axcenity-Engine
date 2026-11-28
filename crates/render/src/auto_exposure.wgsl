// Automatic exposure's metering (renderer/auto_exposure.rs): how bright
// the drawn scene is, before exposure, as one number the CPU eases the
// exposure toward. A histogram of the scene's log brightness, weighted
// toward the middle of the picture, then its mean between two shares of
// it, so a few very dark or very bright pixels (a black doorway, the sun's
// disk) don't swing the exposure.

// Must match `MeterUniform` in renderer/auto_exposure.rs.
struct Meter {
    // x, y: the scene's size in pixels, z: pixels between samples.
    size: vec4<u32>,
    // x: the darkest log2 brightness binned, y: bins per stop, z: the
    // share of the darkest left out, w: of the brightest.
    range: vec4<f32>,
}

const BINS: u32 = 64u;

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var<uniform> meter: Meter;
@group(0) @binding(2) var<storage, read_write> histogram: array<atomic<u32>, 64>;
// x: the mean log2 brightness, y: 1 when there was anything to measure.
@group(0) @binding(3) var<storage, read_write> result: vec4<f32>;

var<workgroup> local: array<atomic<u32>, 64>;

// Rec. 709 brightness of linear light.
fn brightness(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// One sample a thread, every `meter.size.z` pixels; each counts 1 to 4
// times, more toward the middle, where what the camera looks at is.
@compute @workgroup_size(16, 16)
fn cs_histogram(@builtin(global_invocation_id) id: vec3<u32>,
                @builtin(local_invocation_index) lane: u32) {
    if lane < BINS {
        atomicStore(&local[lane], 0u);
    }
    workgroupBarrier();
    let step = meter.size.z;
    let pixel = id.xy * step + vec2<u32>(step / 2u);
    if all(pixel < meter.size.xy) {
        let light = brightness(textureLoad(scene, vec2<i32>(pixel), 0).rgb);
        // Not a number, infinite or black: left out.
        if light > 0.0 && light < 3.0e38 {
            let place = (log2(light) - meter.range.x) * meter.range.y;
            let bin = u32(clamp(place, 0.0, f32(BINS - 1u)));
            let uv = (vec2<f32>(pixel) + 0.5) / vec2<f32>(meter.size.xy);
            let off = length((uv - 0.5) * vec2<f32>(1.0, f32(meter.size.y) / f32(meter.size.x)) * 2.0);
            let weight = 1u + u32(round(3.0 * (1.0 - smoothstep(0.0, 0.9, off))));
            atomicAdd(&local[bin], weight);
        }
    }
    workgroupBarrier();
    if lane < BINS {
        let count = atomicLoad(&local[lane]);
        if count > 0u {
            atomicAdd(&histogram[lane], count);
        }
    }
}

var<workgroup> counts: array<u32, 64>;

// The histogram's mean log2 brightness between its darkest and brightest
// shares, then the histogram emptied for the next frame.
@compute @workgroup_size(64)
fn cs_reduce(@builtin(local_invocation_index) lane: u32) {
    counts[lane] = atomicLoad(&histogram[lane]);
    atomicStore(&histogram[lane], 0u);
    workgroupBarrier();
    if lane != 0u {
        return;
    }
    var total = 0.0;
    for (var bin = 0u; bin < BINS; bin++) {
        total += f32(counts[bin]);
    }
    if total <= 0.0 {
        result = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        return;
    }
    let low = total * meter.range.z;
    let high = total * (1.0 - meter.range.w);
    var below = 0.0;
    var sum = 0.0;
    var weight = 0.0;
    for (var bin = 0u; bin < BINS; bin++) {
        let count = f32(counts[bin]);
        // The part of this bin's count between the two shares.
        let kept = max(0.0, min(below + count, high) - max(below, low));
        let centre = meter.range.x + (f32(bin) + 0.5) / meter.range.y;
        sum += kept * centre;
        weight += kept;
        below += count;
    }
    if weight <= 0.0 {
        result = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        return;
    }
    result = vec4<f32>(sum / weight, 1.0, 0.0, 0.0);
}
