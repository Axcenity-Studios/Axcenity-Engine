#!/usr/bin/env python3
"""Makes the roof coverings' textures (PlanRoof `Covering`): asphalt
shingles, clay barrel tiles, concrete tiles, natural slate, synthetic
slate, standing seam metal, corrugated metal, cedar shakes, aged copper
and gravel. Nothing is downloaded: every map is worked out here from
random numbers with a fixed seed, so the files are our own (CC0, see
README.md) and the same each run.

For each covering it writes three 1024 x 1024 JPEGs:

  <name>_color.jpg     the pattern (sRGB), near grey: the roof's Color
                       tints it, so a covering never changes the colour
                       you pick. Its brightness averages TARGET in linear
                       light (as the built-in materials do); a little hue
                       is left in (one clay tile redder than the next) and
                       averages out to grey.
  <name>_normal.jpg    the OpenGL normal map (green up the image).
  <name>_rough_ao.jpg  roughness in red, ambient occlusion in green
                       (linear), metalness in blue.

One copy covers 8 x 8 units (2.8 m, a part's TileSize) and holds whole
courses and whole tiles each way, so copies meet without a seam and the
roof's eave and ridge pieces (`crates/procedural/src/floor_plan/roofing.rs`)
can line up with the courses. The image's top is up the slope, its
bottom the eave; courses run across. LAYOUT below gives each covering's
course and column spacing, and `roofing.rs` has the same numbers.

    python3 assets/roofing/make.py [name ...]

With names, only those are made. `--preview` also writes a lit preview
of each into the folder given after it.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
# Metres one copy covers: 8 units of 0.35 m.
TILE_M = 8 * 0.35
PX = TILE_M / SIZE  # metres a pixel
TARGET = 0.62  # average brightness of the grey, linear
HERE = Path(__file__).resolve().parent

# Each covering: (courses up a copy, columns across a copy). A column is
# a tile, a pan or a corrugation; 0 where pieces vary in width.
LAYOUT = {
    "asphalt_shingles": (20, 3),
    "clay_tiles": (8, 10),
    "concrete_tiles": (8, 9),
    "slate": (13, 11),
    "synthetic_slate": (12, 9),
    "standing_seam": (1, 7),
    "corrugated": (1, 36),
    "cedar_shakes": (11, 0),
    "copper": (1, 8),
    "gravel": (0, 0),
}


# --- small tools ----------------------------------------------------------


def grid():
    """Pixel centres in metres: x across, y UP the image (0 at the bottom
    row, the eave side)."""
    i = (np.arange(SIZE) + 0.5) * PX
    x = np.broadcast_to(i[None, :], (SIZE, SIZE))
    y = np.broadcast_to(i[::-1][:, None], (SIZE, SIZE))
    return x, y


def blur(a, metres_x, metres_y=None):
    """`a` blurred with a Gaussian `metres` wide (sigma), wrapping round
    the edges (so it stays seamless). An FFT: no SciPy needed."""
    if metres_y is None:
        metres_y = metres_x
    fx = np.fft.fftfreq(SIZE, d=PX)
    sx = metres_x
    sy = metres_y
    kernel = np.exp(-2 * (np.pi**2) * ((fx[None, :] * sx) ** 2 + (fx[:, None] * sy) ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(a) * kernel))


def noise(rng, metres_x, metres_y=None):
    """Seamless smooth noise about `metres` across, scaled to -1..1-ish
    (unit standard deviation)."""
    n = blur(rng.standard_normal((SIZE, SIZE)), metres_x, metres_y)
    return (n - n.mean()) / (n.std() + 1e-9)


def fbm(rng, metres, octaves=5, gain=0.55):
    out = np.zeros((SIZE, SIZE))
    amp, total = 1.0, 0.0
    for _ in range(octaves):
        out += amp * noise(rng, metres)
        total += amp
        amp *= gain
        metres /= 2.0
        if metres < PX:
            break
    return out / total


def line_noise(rng, count, metres):
    """A seamless smooth 1-D noise across the copy, `count` values (one a
    pixel column), unit deviation, about `metres` long waves."""
    fx = np.fft.fftfreq(count, d=TILE_M / count)
    kernel = np.exp(-2 * (np.pi**2) * (fx * metres) ** 2)
    n = np.real(np.fft.ifft(np.fft.fft(rng.standard_normal(count)) * kernel))
    return (n - n.mean()) / (n.std() + 1e-9)


def widths(rng, total, low, high):
    """Random piece widths between `low` and `high` adding up to `total`."""
    out = []
    while sum(out) < total - high:
        out.append(rng.uniform(low, high))
    rest = total - sum(out)
    if rest < low:
        # Share what's left out over the others.
        out = [w + rest / len(out) for w in out]
    else:
        out.append(rest)
    return np.array(out)


def wrap(a):
    return np.mod(a, TILE_M)


def courses(y, count, butt=None):
    """For a covering laid in `count` courses up the copy: each pixel's
    course (the one on top there), how far up it the pixel is (from its
    butt edge) and the course's exposure. `butt(k)` gives course k's butt
    edge offset per pixel column (ragged edges), in metres, |offset| <
    exposure / 2."""
    e = TILE_M / count
    k0 = np.floor(y / e).astype(int)
    course = np.full(y.shape, -1)
    up = np.zeros(y.shape)
    # The highest course whose butt edge is at or below the pixel.
    for dk in (1, 0, -1):
        k = k0 + dk
        edge = k * e + (butt(np.mod(k, count)) if butt else 0.0)
        hit = (course < 0) & (y >= edge)
        course = np.where(hit, k, course)
        up = np.where(hit, y - edge, up)
    return np.mod(course, count), up, e


def hashed(rng, n):
    """`n` random values 0..1, one per piece."""
    return rng.random(n)


# --- maps out -----------------------------------------------------------


def to_srgb(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.power(linear, 1 / 2.4) - 0.055)


def normals(height, strength=1.0):
    """OpenGL normal map from `height` (metres): green points up the image."""
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2 * PX)
    # Up the image is towards row 0.
    dup = (np.roll(height, 1, axis=0) - np.roll(height, -1, axis=0)) / (2 * PX)
    n = np.stack([-dx * strength, -dup * strength, np.ones_like(dx)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n


def occlusion(height, reach, depth):
    """Ambient occlusion from how far below its surroundings (within
    `reach` metres) a point lies, `depth` metres of that being fully dark."""
    around = blur(height, reach)
    return np.clip(1.0 - np.maximum(around - height, 0.0) / depth, 0.25, 1.0)


def save(name, grey, tint, height, rough, metal, ao_extra=None, strength=1.0, reach=0.01, depth=0.02, folder=HERE, ao_map_only=None):
    """Writes a covering's three maps. `grey` is the brightness pattern
    (any scale), `tint` per-pixel RGB multipliers about 1 (hue only).
    `ao_map_only` darkens the occlusion map without shading the colour
    (where rust should start, not a shadow)."""
    ao = occlusion(height, reach, depth)
    if ao_extra is not None:
        ao = ao * ao_extra
    # The grey with its average set to TARGET (in linear light), shaded by
    # its occlusion as a photo would be (half of it: the renderer adds the
    # rest from the occlusion map).
    g = grey * (0.5 + 0.5 * ao)
    g = g / g.mean() * TARGET
    rgb = g[..., None] * tint
    # Keep each channel's average at TARGET, so the hue averages grey.
    rgb = rgb / rgb.reshape(-1, 3).mean(axis=0) * TARGET
    color = (to_srgb(rgb) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(color, "RGB").save(folder / f"{name}_color.jpg", quality=90)
    n = normals(height, strength)
    Image.fromarray(((n * 0.5 + 0.5) * 255 + 0.5).astype(np.uint8), "RGB").save(
        folder / f"{name}_normal.jpg", quality=92
    )
    if ao_map_only is not None:
        ao = ao * ao_map_only
    packed = np.stack([np.clip(rough, 0, 1), np.clip(ao, 0, 1), np.clip(metal, 0, 1)], axis=-1)
    Image.fromarray((packed * 255 + 0.5).astype(np.uint8), "RGB").save(
        folder / f"{name}_rough_ao.jpg", quality=92
    )
    return rgb, n, ao


def flat_tint():
    return np.ones((SIZE, SIZE, 3))


def piece_tint(values, amount, axis):
    """Per-pixel RGB multipliers from per-pixel random `values` (-1..1),
    `amount` along the hue `axis` (an RGB direction; mean 0)."""
    axis = np.asarray(axis, dtype=float)
    axis = axis - axis.mean()
    return 1.0 + values[..., None] * amount * axis[None, None, :]


# --- coverings ------------------------------------------------------------


def asphalt_shingles(rng):
    """Laminated (architectural) shingles: 20 courses of 140 mm, each
    course of tabs of random widths, some cut short so the darker shadow
    layer under them shows, the granules speckled."""
    x, y = grid()
    count = LAYOUT["asphalt_shingles"][0]
    course, up, e = courses(y, count)
    thick = 0.006
    # Tabs: per course, random widths, the course slid sideways.
    tab = np.zeros(y.shape, dtype=int)
    tab_left = np.zeros(y.shape)
    tab_w = np.ones(y.shape)
    tone = np.zeros(y.shape)
    short = np.zeros(y.shape)
    slot_w = np.full(y.shape, 0.0025)
    ids = 0
    for k in range(count):
        ws = widths(rng, TILE_M, 0.09, 0.32)
        edges = np.concatenate([[0], np.cumsum(ws)])
        slide = rng.uniform(0, TILE_M)
        rows = course == k
        u = wrap(x[rows] - slide)
        j = np.searchsorted(edges, u, side="right") - 1
        j = np.clip(j, 0, len(ws) - 1)
        tab[rows] = ids + j
        tab_left[rows] = u - edges[j]
        tab_w[rows] = ws[j]
        tones = rng.normal(0, 1, len(ws))
        tone[rows] = tones[j]
        # Some tabs end higher up: the shadow band under them shows.
        cut = np.where(rng.random(len(ws)) < 0.45, rng.uniform(0.02, 0.05, len(ws)), 0.0)
        short[rows] = cut[j]
        # Some joints are wide gaps (the top layer's teeth apart).
        gaps = np.where(rng.random(len(ws)) < 0.3, rng.uniform(0.008, 0.02, len(ws)), 0.0025)
        slot_w[rows] = gaps[j]
        ids += len(ws)
    # Slots between tabs (only through the top layer: dark shadow layer).
    slot = tab_left < slot_w
    shadow_band = (up < short) | slot
    # Height: each course a step at its butt and a slight fall up the course.
    h = thick * (1.0 - up / e)
    h = np.where(shadow_band, h - thick * 0.6, h)
    granules = noise(rng, 0.0012)
    coarse = noise(rng, 0.004)
    h = h + 0.0004 * granules + 0.0003 * coarse
    h = blur(h, 0.0012)
    # Brightness: per-tab tone (the blend of granule colours), darker
    # shadow band, speckled granules, a dark line under each butt.
    g = 1.0 + 0.16 * tone + 0.22 * granules + 0.08 * noise(rng, 0.25)
    g = np.where(shadow_band, g * 0.4, g)
    under_butt = np.exp(-((e - up) / 0.008) ** 2)  # just below the next butt
    g = g * (1.0 - 0.55 * under_butt)
    speck = noise(rng, 0.0009)
    tint = piece_tint(np.clip(speck, -2, 2) * 0.5 + 0.3 * tone[...], 0.05, [1.0, 0.95, 0.85])
    rough = 0.82 + 0.06 * granules
    ao_extra = 1.0 - 0.4 * under_butt
    save("asphalt_shingles", np.maximum(g, 0.05), tint, h, rough, np.zeros_like(h), ao_extra, reach=0.008, depth=0.006)


def clay_tiles(rng):
    """Spanish S (barrel) tiles: 8 courses of 350 mm, 10 across of 280 mm,
    each an S across (a round cap rising out of a hollow pan), 70 mm from
    pan to cap; the tiles' noses round over the course below."""
    x, y = grid()
    count, cols = LAYOUT["clay_tiles"]
    course, up, e = courses(y, count)
    pitch = TILE_M / cols
    rise = 0.07
    # Across one tile (0..1): the cap's crown at 0.25, the pan's hollow at 0.75.
    s = np.mod(x / pitch, 1.0)
    col = np.floor(x / pitch).astype(int) % cols
    profile = 0.5 + 0.5 * np.cos(2 * np.pi * (s - 0.25))
    # Caps rounder than pans: lift the top half.
    profile = np.power(profile, 0.75)
    # A tile narrows a little up its length; its nose rounds over.
    nose = np.clip(up / 0.03, 0, 1)
    nose = np.sqrt(1 - (1 - nose) ** 2)
    h = rise * profile * (0.88 + 0.12 * nose) + 0.012 * (1.0 - up / e)
    # Per tile: tone and hue, a little lift and a crack-free glaze wobble.
    tile_id = course * cols + col
    tones = rng.normal(0, 1, count * cols)
    hues = rng.normal(0, 1, count * cols)
    tone = tones[tile_id]
    hue = hues[tile_id]
    surface = fbm(rng, 0.05, 4)
    h = h + 0.0015 * surface + 0.002 * tones[tile_id] * 0.0
    h = blur(h, 0.0015)
    g = 1.0 + 0.14 * tone + 0.06 * surface + 0.08 * noise(rng, 0.004)
    # Darker where water runs in the pans, lighter on the caps' crowns.
    g = g * (0.9 + 0.2 * profile)
    # Under each tile's nose: the open end of the cap above (a dark
    # crescent where the barrel arches over the tile below) and a shadow
    # across the pan.
    below = e - up  # how far under the next course's nose
    arch = np.clip(profile - 0.35, 0, 1) / 0.65
    hole = (below < 0.045 * arch) & (arch > 0)
    under_nose = np.exp(-(below / 0.025) ** 2)
    g = g * (1.0 - 0.4 * under_nose)
    g = np.where(hole, g * 0.15, g)
    h = np.where(hole, h - 0.03, h)
    g = g * (1.0 + 0.12 * tone)
    tint = piece_tint(np.clip(hue, -2.5, 2.5) + 0.4 * noise(rng, 0.03), 0.16, [1.0, 0.55, 0.15])
    rough = 0.72 + 0.08 * surface
    ao_extra = (1.0 - 0.5 * under_nose) * np.where(hole, 0.3, 1.0)
    save("clay_tiles", np.maximum(g, 0.05), tint, h, rough, np.zeros_like(h), ao_extra, reach=0.05, depth=0.05, strength=1.0)


def concrete_tiles(rng):
    """Flat interlocking concrete tiles: 8 courses of 350 mm, 9 across of
    311 mm, laid broken-bond, a thick rounded butt and a raised lock along
    one side."""
    x, y = grid()
    count, cols = LAYOUT["concrete_tiles"]
    course, up, e = courses(y, count)
    w = TILE_M / cols
    slide = np.where(course % 2 == 1, w / 2, 0.0)
    u = wrap(x - slide)
    col = np.floor(u / w).astype(int) % cols
    s = u - col * w
    thick = 0.022
    # The face falls gently up the course (each tile lies on the one below).
    h = thick * (1.0 - 0.55 * up / e)
    # Rounded butt.
    h = h - thick * 0.35 * (1 - np.clip(up / 0.012, 0, 1)) ** 2
    # The side lock: a narrow groove at one edge, a bead beside it.
    groove = (s < 0.006) | (s > w - 0.004)
    bead = (s > 0.006) & (s < 0.016)
    h = np.where(groove, h - 0.008, h)
    h = np.where(bead, h + 0.002, h)
    tile_id = course * cols + col
    tones = rng.normal(0, 1, count * cols)
    tone = tones[tile_id]
    grain = noise(rng, 0.0012)
    pits = np.maximum(noise(rng, 0.0015) - 2.2, 0)
    h = h + 0.0003 * grain - 0.0015 * pits
    h = blur(h, 0.001)
    streak = noise(rng, 0.004, 0.08)
    g = 1.0 + 0.07 * tone + 0.07 * grain + 0.05 * streak + 0.04 * noise(rng, 0.3)
    g = np.where(groove, g * 0.55, g)
    under = np.exp(-((e - up) / 0.012) ** 2)
    g = g * (1.0 - 0.35 * under) * (1.0 - 0.6 * pits)
    tint = piece_tint(tone * 0.3 + 0.3 * noise(rng, 0.2), 0.03, [1.0, 0.95, 0.85])
    rough = 0.88 + 0.05 * grain
    save("concrete_tiles", np.maximum(g, 0.05), tint, h, rough, np.zeros_like(h), 1.0 - 0.4 * under, reach=0.015, depth=0.015)


def _slates(rng, name, count, cols, ragged, riven, tone_spread, hue_spread, joint, sheen, tilt_m=0.0008, warm_cool=0.0):
    """Slates laid broken-bond: `count` courses, `cols` slates across
    (widths vary a little when `ragged`), each a thin step with dressed
    (chipped) or straight edges, the face riven or moulded. Each slate
    tilts up to about `tilt_m` metres across and along it (natural slates
    don't lie flat), and is warmer or cooler by up to `warm_cool`."""
    x, y = grid()
    e = TILE_M / count
    # Butt edges: chipped on natural slate.
    butt_lines = [ragged * (0.0035 * line_noise(rng, SIZE, 0.004) + 0.004 * line_noise(rng, SIZE, 0.05)) for _ in range(count)]
    cols_x = (np.arange(SIZE) + 0.5) * PX

    def butt(k):
        k = np.asarray(k)
        out = np.zeros(k.shape)
        for c in range(count):
            out = np.where(k == c, np.broadcast_to(butt_lines[c][None, :], k.shape), out)
        return out

    course, up, _ = courses(y, count, butt)
    piece = np.zeros(y.shape, dtype=int)
    s = np.zeros(y.shape)
    pw = np.ones(y.shape)
    ids = 0
    for k in range(count):
        if ragged:
            ws = widths(rng, TILE_M, TILE_M / cols * 0.8, TILE_M / cols * 1.25)
        else:
            ws = np.full(cols, TILE_M / cols)
        edges = np.concatenate([[0], np.cumsum(ws)])
        slide = (k % 2) * TILE_M / cols / 2 + rng.uniform(-0.02, 0.02) * ragged
        rows = course == k
        u = wrap(x[rows] - slide)
        j = np.clip(np.searchsorted(edges, u, side="right") - 1, 0, len(ws) - 1)
        piece[rows] = ids + j
        s[rows] = u - edges[j]
        pw[rows] = ws[j]
        ids += len(ws)
    tones = rng.normal(0, 1, ids)
    hues = rng.normal(0, 1, ids)
    tilt = rng.normal(0, 1, ids)
    tilt_up = rng.normal(0, 1, ids)
    warmth = np.clip(rng.normal(0, 1, ids), -2.5, 2.5)
    sheens = rng.normal(0, 1, ids)
    tone, hue = tones[piece], hues[piece]
    # Side joints, wobbling on dressed slate.
    wobble = ragged * 0.0014 * noise(rng, 0.003, 0.02)
    gap = (s < joint + wobble) | (s > pw - joint + wobble)
    thick = 0.007
    # Each slate's own tilt: across it, and its butt kicked up or down.
    lean = tilt_m * (tilt[piece] * (s / pw - 0.5) + 0.6 * tilt_up[piece] * (0.5 - up / e))
    h = thick * (1.0 - 0.5 * up / e) + lean
    h = np.where(gap, h - thick * 1.2, h)
    # The face: riven layers (streaky along the grain, which runs up) or
    # a moulded copy of them.
    layers = noise(rng, 0.03, 0.01) * 0.6 + fbm(rng, 0.02, 4) * 0.4
    steps = np.floor(layers * 3) / 3 if riven else layers
    face = riven * 0.0012 * (0.6 * steps + 0.4 * layers) + (1 - riven) * 0.0005 * layers
    h = h + face
    # Chipped edges: a bevel along the butt.
    chip = np.clip(1 - up / (0.004 + ragged * 0.009 * np.abs(noise(rng, 0.006))), 0, 1)
    h = h - thick * 0.5 * chip
    h = blur(h, 0.0008)
    g = 1.0 + tone_spread * tone + 0.06 * layers + 0.04 * noise(rng, 0.0015)
    g = np.where(gap, g * 0.35, g)
    under = np.exp(-((e - up) / 0.007) ** 2)
    g = g * (1.0 - 0.4 * under) * (1 - 0.15 * chip)
    # Natural slate: blue-grey, green-grey or purple per slate.
    axis = [0.3, 0.5, 1.0]
    tint = piece_tint(np.clip(hue, -2.5, 2.5), hue_spread, axis)
    if hue_spread > 0:
        tint = tint * piece_tint(np.clip(rng.normal(0, 1, ids)[piece], -2, 2), hue_spread * 0.6, [1.0, 0.4, 1.0])
    # Warm (rusty brown-grey) or cool (blue-grey) stone, slate by slate.
    if warm_cool > 0:
        tint = tint * piece_tint(warmth[piece], warm_cool, [1.0, 0.8, 0.5])
    rough = sheen + 0.08 * layers + ragged * 0.04 * np.clip(sheens[piece], -2, 2) + 0.06 * chip
    save(name, np.maximum(g, 0.05), tint, h, rough, np.zeros_like(h), 1.0 - 0.45 * under, reach=0.006, depth=0.006)


def slate(rng):
    count, cols = LAYOUT["slate"]
    _slates(rng, "slate", count, cols, ragged=1.0, riven=1.0, tone_spread=0.18, hue_spread=0.05, joint=0.002, sheen=0.62, tilt_m=0.0025, warm_cool=0.05)


def synthetic_slate(rng):
    count, cols = LAYOUT["synthetic_slate"]
    _slates(rng, "synthetic_slate", count, cols, ragged=0.0, riven=0.0, tone_spread=0.04, hue_spread=0.0, joint=0.003, sheen=0.55, tilt_m=0.0)


def _seamed(rng, name, cols, seam_h, metal, patina):
    """Metal pans running up the slope, `cols` across, with a raised seam
    between each two (the roof's seams are also real ribs, drawn by
    roofing.rs; this is their foot and the pans' faint ribs and waves)."""
    x, y = grid()
    w = TILE_M / cols
    s = np.mod(x, w)
    pan = np.floor(x / w).astype(int) % cols
    # Seam centred on each pan edge, 25 mm wide.
    d = np.minimum(s, w - s)
    seam = np.clip(1 - d / 0.0125, 0, 1)
    h = seam_h * np.sqrt(seam)
    # Two faint stiffening ribs in each pan, and "oil canning" waves.
    for at in (w / 3, 2 * w / 3):
        h = h + 0.0012 * np.exp(-((s - at) / 0.002) ** 2)
    canning = noise(rng, 0.06, 0.25)
    h = h + 0.0008 * canning
    h = blur(h, 0.0008)
    tones = rng.normal(0, 1, cols)
    g = 1.0 + 0.03 * tones[pan] + 0.03 * noise(rng, 0.3, 0.6)
    if patina:
        # Aged copper: verdigris runs down from the seams and in streaks,
        # brown where it's thinner.
        streaks = noise(rng, 0.01, 0.2)
        blotch = fbm(rng, 0.15, 5)
        green = np.clip(0.72 + 0.4 * blotch + 0.3 * streaks + 0.3 * seam, 0, 1)
        g = g * (0.85 + 0.3 * green) * (1 + 0.08 * noise(rng, 0.002))
        # The roof's Color is the verdigris; where the patina is thin the
        # copper's brown shows through.
        brown = np.array([1.6, 0.8, 0.62])
        tint = 1.0 + ((1 - green[..., None]) ** 1.5) * (brown - 1.0)[None, None, :]
        rough = 0.55 + 0.25 * green
        m = np.clip(0.6 - green, 0, 1) * 0.6
    else:
        g = g * (1 + 0.012 * noise(rng, 0.0015))
        tint = flat_tint()
        rough = 0.38 + 0.04 * noise(rng, 0.05)
        m = np.full(h.shape, metal)
    save(name, g, tint, h, rough, m, reach=0.01, depth=0.01)


def standing_seam(rng):
    _seamed(rng, "standing_seam", LAYOUT["standing_seam"][1], 0.004, 0.0, False)


def copper(rng):
    _seamed(rng, "copper", LAYOUT["copper"][1], 0.004, 1.0, True)


def corrugated(rng):
    """Galvanised corrugated sheet: 36 corrugations of 78 mm, 17 mm deep,
    the zinc spangled, a row of fixings along each purlin (3 a copy) and
    the sheets' end lap at the copy's foot."""
    x, y = grid()
    cols = LAYOUT["corrugated"][1]
    p = TILE_M / cols
    wave = np.cos(2 * np.pi * x / p)
    depth = 0.017
    h = depth / 2 * wave
    # End lap: the upper sheet's edge 150 mm up from the copy's foot.
    lap = np.exp(-(((y - 0.15)) / 0.002) ** 2)
    upper = y > 0.15
    h = h + np.where(upper, 0.0012, 0.0)
    # Fixings on every third crest along three purlin lines.
    crest = np.mod(np.round(x / p), 3) == 0
    near = np.zeros(h.shape)
    for row in (0.17, 0.17 + TILE_M / 3, 0.17 + 2 * TILE_M / 3):
        cx = np.round(x / p) * p
        r = np.hypot(x - cx, y - row)
        near = np.maximum(near, np.where(crest, np.clip(1 - r / 0.007, 0, 1), 0))
    h = h + 0.003 * np.sqrt(near)
    h = blur(h, 0.0008)
    # Spangle: patchy crystals of zinc, a few cm across, each a shade.
    cells = np.floor(noise(rng, 0.012) * 3 + noise(rng, 0.004))
    spangle = np.sin(cells * 12.9898) * 0.5
    g = 1.0 + 0.05 * spangle + 0.05 * noise(rng, 0.2, 0.5) + 0.03 * noise(rng, 0.003, 0.05)
    g = g * (1 - 0.25 * lap) * (1 - 0.4 * near * (near < 0.6))
    # Runs of dulled zinc down the sheet.
    dull = np.clip(noise(rng, 0.03, 0.5), 0, None)
    rough = 0.38 + 0.08 * dull + 0.04 * spangle
    m = np.full(h.shape, 1.0) - 0.15 * dull
    # Where rust starts (the renderer's Weathering rusts what its occlusion
    # map darkens): the end lap, where water sits between the sheets (and
    # the eave, which is a copy's foot too), and round each fixing; the
    # corrugations' own troughs only a little, or it rusts in stripes.
    held = np.exp(-np.maximum(y - 0.15, 0.0) / 0.05) * (y < 0.16)
    ring = np.clip(1 - np.abs(np.sqrt(near) - 0.25) / 0.6, 0, 1) * (near > 0)
    for row in (0.17, 0.17 + TILE_M / 3, 0.17 + 2 * TILE_M / 3):
        ring = np.maximum(ring, np.exp(-((y - row) / 0.03) ** 2) * np.exp(-(((x - np.round(x / p) * p)) / 0.02) ** 2) * crest)
    # Faint runs down the slope (towards smaller y) from some of the fixings
    # and from the troughs at the lap edge, where water leaves them.
    streak = np.zeros(h.shape)
    sources = [(k * p, row) for row in (0.17, 0.17 + TILE_M / 3, 0.17 + 2 * TILE_M / 3) for k in range(0, cols, 3)]
    sources = [s for s in sources if rng.random() < 0.4]
    sources += [((k + 0.5) * p, 0.15) for k in range(cols) if rng.random() < 0.25]
    wobble = noise(rng, 0.004, 0.08)
    breaks = np.clip(0.8 + 0.5 * noise(rng, 0.01, 0.03), 0, 1)
    for sx, sy in sources:
        width = rng.uniform(0.008, 0.016)
        length = rng.uniform(0.25, 0.7)
        dx = np.mod(x - sx + 0.0015 * wobble + TILE_M / 2, TILE_M) - TILE_M / 2
        down = np.mod(sy - y, TILE_M)
        along = np.clip(1 - down / length, 0, 1) ** 0.7 * np.clip(down / 0.01, 0, 1)
        across = np.exp(-(dx / (width * (1 + 0.5 * down / length))) ** 2)
        streak = np.maximum(streak, along * across * rng.uniform(0.6, 1.0))
    streak = streak * breaks
    extra = (1.0 - 0.4 * held - 0.45 * ring) * (1.0 - 0.75 * streak)
    save("corrugated", g, flat_tint(), h, rough, m, reach=0.012, depth=0.06, ao_map_only=extra)


def cedar_shakes(rng):
    """Hand-split cedar shakes: 11 courses of 255 mm, random widths of 90
    to 300 mm with 6 mm keyways, thick uneven butts, split grain along the
    slope, each shake a shade between silvered and brown."""
    x, y = grid()
    count = LAYOUT["cedar_shakes"][0]
    e = TILE_M / count
    butt_lines = [0.008 * line_noise(rng, SIZE, 0.02) for _ in range(count)]

    def butt(k):
        out = np.zeros(k.shape)
        for c in range(count):
            out = np.where(k == c, np.broadcast_to(butt_lines[c][None, :], k.shape), out)
        return out

    course, up, _ = courses(y, count, butt)
    piece = np.zeros(y.shape, dtype=int)
    s = np.zeros(y.shape)
    pw = np.ones(y.shape)
    ids = 0
    for k in range(count):
        ws = widths(rng, TILE_M, 0.09, 0.3)
        edges = np.concatenate([[0], np.cumsum(ws)])
        slide = rng.uniform(0, TILE_M)
        rows = course == k
        u = wrap(x[rows] - slide)
        j = np.clip(np.searchsorted(edges, u, side="right") - 1, 0, len(ws) - 1)
        piece[rows] = ids + j
        s[rows] = u - edges[j]
        pw[rows] = ws[j]
        ids += len(ws)
    tones = rng.normal(0, 1, ids)
    hues = rng.normal(0, 1, ids)
    thick_each = rng.uniform(0.014, 0.024, ids)
    tilt = rng.normal(0, 1, ids)
    gap = (s < 0.003) | (s > pw - 0.003)
    thick = thick_each[piece]
    h = thick * (1.0 - up / e) + 0.002 * tilt[piece] * (s / pw - 0.5)
    # Split grain: deep grooves running up the slope, offset per shake.
    phase = rng.uniform(0, 100, ids)[piece]
    grain = noise(rng, 0.0015, 0.05) * 0.7 + noise(rng, 0.004, 0.12) * 0.3
    grooves = np.sin((x * 400 + phase) + grain * 3) * 0.3 + grain
    h = h + 0.0018 * grooves
    # Cupping: edges up a touch.
    h = h + 0.0015 * ((s / pw - 0.5) * 2) ** 2
    h = np.where(gap, h - 0.02, h)
    h = blur(h, 0.0007)
    g = 1.0 + 0.14 * tones[piece] + 0.1 * grain + 0.05 * noise(rng, 0.25)
    g = np.where(gap, g * 0.25, g)
    under = np.exp(-((e - up) / 0.012) ** 2)
    g = g * (1.0 - 0.45 * under)
    # Silvered to brown per shake; the butts weather darker.
    tint = piece_tint(np.clip(hues[piece], -2.5, 2.5) + 0.3 * grain, 0.09, [1.0, 0.75, 0.45])
    rough = 0.85 + 0.05 * grain
    save("cedar_shakes", np.maximum(g, 0.03), tint, h, rough, np.zeros_like(h), 1.0 - 0.5 * under, reach=0.01, depth=0.012)


def gravel(rng):
    """Roof ballast: rounded pebbles of 8 to 25 mm packed on a flat roof,
    each its own shade of grey or buff."""
    x, y = grid()
    h = np.full((SIZE, SIZE), -0.02)
    g = np.full((SIZE, SIZE), 0.4)
    hue = np.zeros((SIZE, SIZE))
    # Stamp pebbles (ellipsoid domes) in random order; the higher one wins.
    total = 90000
    rs = rng.uniform(0.004, 0.011, total)
    cx = rng.uniform(0, TILE_M, total)
    cy = rng.uniform(0, TILE_M, total)
    shade = rng.normal(1.0, 0.18, total)
    hues = rng.normal(0, 1, total)
    stretch = rng.uniform(0.7, 1.0, total)
    angle = rng.uniform(0, np.pi, total)
    lift = rng.uniform(-0.004, 0.002, total)
    for i in range(total):
        r = rs[i]
        n = int(np.ceil(r / PX)) + 1
        px = int(cx[i] / PX)
        py = int(cy[i] / PX)
        iy = (np.arange(py - n, py + n + 1)) % SIZE
        ix = (np.arange(px - n, px + n + 1)) % SIZE
        oy = (np.arange(-n, n + 1) * PX)[:, None]
        ox = (np.arange(-n, n + 1) * PX)[None, :]
        c, sn = np.cos(angle[i]), np.sin(angle[i])
        a = (ox * c + oy * sn) / r
        b = (-ox * sn + oy * c) / (r * stretch[i])
        d = 1 - a * a - b * b
        dome = np.where(d > 0, np.sqrt(np.maximum(d, 0)) * r * 0.6 + lift[i], -1)
        rows = (np.arange(py - n, py + n + 1)) % SIZE
        # The image's y runs down; ours up: flip the row index.
        rows = (SIZE - 1 - rows) % SIZE
        block = np.ix_(rows, ix)
        here = h[block]
        win = dome > here
        h[block] = np.where(win, dome, here)
        g[block] = np.where(win, shade[i] * (0.9 + 0.1 * np.clip(d, 0, 1)), g[block])
        hue[block] = np.where(win, hues[i], hue[block])
    h = blur(h, 0.0007)
    g = g * (1 + 0.05 * noise(rng, 0.0012))
    tint = piece_tint(np.clip(hue, -2.5, 2.5), 0.05, [1.0, 0.85, 0.6])
    rough = np.full(h.shape, 0.9)
    save("gravel", np.maximum(g, 0.05), tint, h, rough, np.zeros_like(h), reach=0.006, depth=0.006)


MAKERS = {
    "asphalt_shingles": asphalt_shingles,
    "clay_tiles": clay_tiles,
    "concrete_tiles": concrete_tiles,
    "slate": slate,
    "synthetic_slate": synthetic_slate,
    "standing_seam": standing_seam,
    "corrugated": corrugated,
    "cedar_shakes": cedar_shakes,
    "copper": copper,
    "gravel": gravel,
}


def main(argv):
    names = [a for a in argv if not a.startswith("-")]
    for i, (name, make) in enumerate(MAKERS.items()):
        if names and name not in names:
            continue
        # A seed of its own each, so remaking one doesn't change the others.
        make(np.random.default_rng(1000 + i))
        print("made", name)


if __name__ == "__main__":
    main(sys.argv[1:])
