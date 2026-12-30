// Automatic exposure's metering (renderer/auto_exposure.rs): how bright
// the drawn scene is, before exposure, as one number the CPU eases the
// exposure toward. A histogram of the scene's log brightness, weighted
// toward the middle of the picture, then its mean between two shares of
// it, so a few very dark or very bright pixels (a black doorway, the sun's
// disk) don't swing the exposure.
//
// With local exposure on (`Lighting.LocalExposure`), the same samples also
// go into a coarse bilateral grid (across the picture and by brightness,
// after Chen, Paris and Durand 2007): `cs_grid` blurs it and writes, for
// each place and brightness, how many stops the composite pass
// (post.wgsl) moves pixels there toward the picture's mean. Pixels are
// moved by the mean of their like-bright neighbours, so bright snow comes
// down and a dark wood up as wholes, each keeping its own detail, and the
// edge between them doesn't halo.

// Must match `MeterUniform` in renderer/auto_exposure.rs.
struct Meter {
    // x, y: the scene's size in pixels, z: pixels between samples.
    size: vec4<u32>,
    // x: the darkest log2 brightness binned, y: bins per stop, z: the
    // share of the darkest left out, w: of the brightest.
    range: vec4<f32>,
    // x: the share of the gap to the mean evened out (local exposure),
    // y: 1 when the grid is made this frame, z: the most stops a pixel is
    // moved, w: 1 when the light's colour is metered (white balance).
    local: vec4<f32>,
}

const BINS: u32 = 64u;

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var<uniform> meter: Meter;
@group(0) @binding(2) var<storage, read_write> histogram: array<atomic<u32>, 64>;
// x: the mean log2 brightness, y: 1 when there was anything to measure,
// z and w: the mean log2 of red over green and of blue over green among
// the near-grey samples (automatic white balance; 0 with none).
@group(0) @binding(3) var<storage, read_write> result: vec4<f32>;
// Automatic white balance's sums over the near-grey samples: each one's
// log2 red over green and blue over green (times BALANCE_SCALE) by its
// weight, then the weights. Emptied by cs_reduce.
@group(0) @binding(6) var<storage, read_write> balance: array<atomic<i32>, 4>;

// Local exposure's grid, `GRID_X` × `GRID_Y` places by `GRID_Z`
// brightness levels over the histogram's range: for each cell the sum of
// its samples' log2 brightness above the darkest binned (in 1/64 stops),
// then their count. Emptied by the CPU before each frame.
const GRID_X: u32 = 32u;
const GRID_Y: u32 = 18u;
const GRID_Z: u32 = 10u;
const GRID_SCALE: f32 = 64.0;
@group(0) @binding(4) var<storage, read_write> grid: array<atomic<u32>>;
// x: the stops a pixel of this place and brightness is moved, times y:
// how sure the grid is of it (0 where it saw nothing), for the composite
// pass to blend by.
@group(0) @binding(5) var local_exposure: texture_storage_3d<rgba16float, write>;

var<workgroup> local: array<atomic<u32>, 64>;
var<workgroup> local_balance: array<atomic<i32>, 3>;

const BALANCE_SCALE: f32 = 256.0;
// The way a grey's colour moves under warmer or cooler light, in log2 of
// red over green and of blue over green (linear sRGB): from a white
// lamp's 2,700 K, about (1.3, -2.1), through daylight's 6,500 K at 0, to
// a blue sky's 10,000 K, about (-0.3, 0.5). Across it is green against
// magenta.
const WARM: vec2<f32> = vec2<f32>(0.5, -0.866);
const GREEN: vec2<f32> = vec2<f32>(-0.866, -0.5);
// How far along the warm-to-cool line a sample may be (stops), and how
// far across it, and still count as a grey under some light: a white
// tile under a 2,700 K lamp is about 2.5 along and nothing across; a
// lawn is 4.5 across and a red car 2.9.
const BALANCE_ALONG: f32 = 3.0;
const BALANCE_ACROSS: f32 = 0.6;

// How much a sample tells of the light's colour, 0 to 1: whole for a grey
// under white, warm or cool light, less the farther it is from the
// warm-to-cool line, none for a green or a red that's no grey at all.
fn balance_weight(chroma: vec2<f32>) -> f32 {
    let along = abs(dot(chroma, WARM));
    let across = abs(dot(chroma, GREEN));
    return (1.0 - smoothstep(0.4 * BALANCE_ACROSS, BALANCE_ACROSS, across))
        * (1.0 - smoothstep(0.7 * BALANCE_ALONG, BALANCE_ALONG, along));
}

fn grid_cell(at: vec3<u32>) -> u32 {
    return 2u * ((at.z * GRID_Y + at.y) * GRID_X + at.x);
}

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
    if lane < 3u {
        atomicStore(&local_balance[lane], 0);
    }
    workgroupBarrier();
    let step = meter.size.z;
    let pixel = id.xy * step + vec2<u32>(step / 2u);
    if all(pixel < meter.size.xy) {
        let color = textureLoad(scene, vec2<i32>(pixel), 0).rgb;
        let light = brightness(color);
        // Not a number, infinite or black: left out.
        if light > 0.0 && light < 3.0e38 {
            if meter.local.w > 0.5 && min(color.r, min(color.g, color.b)) > 0.0 {
                let chroma = log2(vec2<f32>(color.r, color.b) / color.g);
                let weight = balance_weight(chroma);
                if weight > 0.0 {
                    let w = round(weight * 64.0);
                    atomicAdd(&local_balance[0], i32(round(chroma.x * BALANCE_SCALE * w / 64.0)));
                    atomicAdd(&local_balance[1], i32(round(chroma.y * BALANCE_SCALE * w / 64.0)));
                    atomicAdd(&local_balance[2], i32(w));
                }
            }
            let place = (log2(light) - meter.range.x) * meter.range.y;
            let bin = u32(clamp(place, 0.0, f32(BINS - 1u)));
            let uv = (vec2<f32>(pixel) + 0.5) / vec2<f32>(meter.size.xy);
            let off = length((uv - 0.5) * vec2<f32>(1.0, f32(meter.size.y) / f32(meter.size.x)) * 2.0);
            let weight = 1u + u32(round(3.0 * (1.0 - smoothstep(0.0, 0.9, off))));
            atomicAdd(&local[bin], weight);
            if meter.local.y > 0.5 {
                let above = clamp(log2(light) - meter.range.x, 0.0, f32(BINS) / meter.range.y);
                let level = above * meter.range.y / f32(BINS);
                let at = min(
                    vec3<u32>(vec3<f32>(uv, level) * vec3<f32>(f32(GRID_X), f32(GRID_Y), f32(GRID_Z))),
                    vec3<u32>(GRID_X - 1u, GRID_Y - 1u, GRID_Z - 1u),
                );
                let cell = grid_cell(at);
                atomicAdd(&grid[cell], u32(round(above * GRID_SCALE)));
                atomicAdd(&grid[cell + 1u], 1u);
            }
        }
    }
    workgroupBarrier();
    if lane < BINS {
        let count = atomicLoad(&local[lane]);
        if count > 0u {
            atomicAdd(&histogram[lane], count);
        }
    }
    if lane < 3u {
        let sum = atomicLoad(&local_balance[lane]);
        if sum != 0 {
            atomicAdd(&balance[lane], sum);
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
    // The light's colour from the near-grey samples (in 64ths of a
    // sample's weight), the sums emptied for the next frame.
    let red = f32(atomicExchange(&balance[0], 0));
    let blue = f32(atomicExchange(&balance[1], 0));
    let weights = f32(atomicExchange(&balance[2], 0)) / 64.0;
    var tint = vec2<f32>(0.0);
    if weights > 0.0 {
        tint = vec2<f32>(red, blue) / (weights * BALANCE_SCALE);
    }
    var total = 0.0;
    for (var bin = 0u; bin < BINS; bin++) {
        total += f32(counts[bin]);
    }
    if total <= 0.0 {
        result = vec4<f32>(0.0, 0.0, tint);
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
        result = vec4<f32>(0.0, 0.0, tint);
        return;
    }
    result = vec4<f32>(sum / weight, 1.0, tint);
}

// Local exposure's grid blurred, a cell's neighbours across the picture
// (about a sixth of it) and in the next brightness levels up and down,
// then each cell's mean against the picture's (`result`, cs_reduce's):
// the stops pixels there move toward it.
@compute @workgroup_size(8, 8, 4)
fn cs_grid(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id >= vec3<u32>(GRID_X, GRID_Y, GRID_Z)) {
        return;
    }
    var sum = 0.0;
    var count = 0.0;
    for (var dz = -1; dz <= 1; dz++) {
        let z = i32(id.z) + dz;
        if z < 0 || z >= i32(GRID_Z) {
            continue;
        }
        let wz = select(0.5, 1.0, dz == 0);
        for (var dy = -2; dy <= 2; dy++) {
            let y = i32(id.y) + dy;
            if y < 0 || y >= i32(GRID_Y) {
                continue;
            }
            for (var dx = -2; dx <= 2; dx++) {
                let x = i32(id.x) + dx;
                if x < 0 || x >= i32(GRID_X) {
                    continue;
                }
                let w = wz * exp(-f32(dx * dx + dy * dy) / 2.9);
                let cell = grid_cell(vec3<u32>(u32(x), u32(y), u32(z)));
                sum += w * f32(atomicLoad(&grid[cell])) / GRID_SCALE;
                count += w * f32(atomicLoad(&grid[cell + 1u]));
            }
        }
    }
    var out = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if count > 0.0 && result.y > 0.5 {
        let mean = meter.range.x + sum / count;
        let stops = clamp((result.x - mean) * meter.local.x, -meter.local.z, meter.local.z);
        let sure = count / (count + 1.0);
        out = vec4<f32>(stops * sure, sure, 0.0, 1.0);
    }
    textureStore(local_exposure, id, out);
}
