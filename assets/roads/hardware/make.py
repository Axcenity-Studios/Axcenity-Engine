#!/usr/bin/env python3
"""Makes the roadside hardware's maps: the galvanized steel a guardrail,
its posts and its end terminals are drawn with
(`crates/procedural/src/road_props/guardrails.rs`), the same zinc
weathered, with rust where water and soil sit, and the precast concrete of
a Jersey barrier (`crates/procedural/src/road_props/jersey.rs`). Nothing is downloaded:
every map is worked out here from random numbers with a fixed seed, so
the files are our own (CC0, see README.md) and the same each run.

For each it writes three 1024 x 1024 JPEGs, seamless, one copy covering
8 units (2.8 m):

  <name>_color.jpg     the colour (sRGB). The zinc is near grey, so a
                       part's Color tints it; the rust is brown.
  <name>_normal.jpg    the OpenGL normal map (green up the image).
  <name>_rough_ao.jpg  roughness in red, ambient occlusion in green
                       (linear), metalness in blue.

galvanized: hot-dip zinc. Spangle (crystals of zinc 5 to 20 mm across,
each a shade lighter or darker, their edges faintly raised), soft broad
mottling where the coat cooled unevenly, dull grey runs of zinc oxide
down it, and roughness varying with all three.

galvanized_weathered: the same zinc, rusting along the image's foot (the
bottom 300 mm, most in the last 50) in runs that climb a little way up,
as a post rusts where it leaves the ground. Texture V runs down the
picture, so a post's coordinates put the ground at the bottom row.

precast_concrete: smooth concrete cast in steel forms, as precast barrier
segments are. Fine sand grain, broad mottling where the mix and the form
oil varied, bug holes (small air pockets 2 to 10 mm across left on the
face), faint rain streaks down it, and road spray along its foot: a
grimy band, darkest at the ground, ragged up to about 250 mm, freckled
with splashes above it. Not metal; rough, a little less so where smooth.

moulded_plastic: rotomoulded polyethylene, as water-filled barriers are,
after a season on the road. Near white (a part's Color gives its colour),
a little uneven, a faint orange-peel texture, grey scuffs where it was
kicked and dragged (commoner low down), road grime splashed up the
image's foot to a ragged edge 100 to 230 mm up with specks higher, and
satin, rougher where scuffed or grimy. Not metal.

noise_wall_concrete: the face of a precast noise wall panel, cast against
a form liner and years beside a highway. Fine sand grain and specks of
aggregate, many bug holes 2 to 8 mm across, only faint mottling (no broad
clouds: the wall's ribs and joints give it its larger pattern), and dark
rain streaks hanging from the image's top row, where a panel's joint lets
water run down its face: a ragged damp band along the top and drips of
different lengths, a few of them pale with lime. Its top row is a panel's
top (`fences/noise_wall.rs` lays V from there down). Not metal; rough.

cast_iron: sand-cast grey iron as storm drain grates and curb boxes are
(`crates/procedural/src/storm_drains.rs`), years in the street. Dark
brown-grey, its skin pebbled by the sand mould and pitted, rust in
patches (orange where fresh, dark where old) with freckles round them,
darker grime in broad blotches, rough and a little metallic where bare.
Its maps cover 4 units (1.4 m) a copy, not 8.

cast_iron_worn: the same iron where tyres and feet run over it: rubbed
smooth and lighter, a dull metal shine, scratched along one way, with
only stains of rust and grime left in its pits.

    python3 -I assets/roads/hardware/make.py [noise_wall_concrete]
"""

from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
TILE_M = 8 * 0.35
PX = TILE_M / SIZE
TARGET = 0.62
# The street iron's maps cover 4 units a copy.
IRON_TILE_M = 4 * 0.35
HERE = Path(__file__).resolve().parent


def blur(a, sx, sy=None):
    sy = sx if sy is None else sy
    f = np.fft.fftfreq(SIZE, d=PX)
    k = np.exp(-2 * np.pi**2 * ((f[None, :] * sx) ** 2 + (f[:, None] * sy) ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(a) * k))


def noise(rng, sx, sy=None):
    n = blur(rng.standard_normal((SIZE, SIZE)), sx, sy)
    return (n - n.mean()) / (n.std() + 1e-9)


def to_srgb(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.power(linear, 1 / 2.4) - 0.055)


def normals(height):
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2 * PX)
    dup = (np.roll(height, 1, axis=0) - np.roll(height, -1, axis=0)) / (2 * PX)
    n = np.stack([-dx, -dup, np.ones_like(dx)], axis=-1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def spangle(rng, cell_m):
    """Zinc crystals: a seamless Voronoi of jittered points about `cell_m`
    apart. Gives each pixel its crystal's shade (-1..1) and how near it is
    to a crystal's edge (1 on it)."""
    cells = int(round(TILE_M / cell_m))
    pitch = SIZE / cells
    jitter = rng.random((cells, cells, 2))
    shade = rng.uniform(-1, 1, (cells, cells))
    yy, xx = np.mgrid[0:SIZE, 0:SIZE] + 0.5
    cx, cy = (xx // pitch).astype(int), (yy // pitch).astype(int)
    best = np.full((SIZE, SIZE), np.inf)
    second = np.full((SIZE, SIZE), np.inf)
    out = np.zeros((SIZE, SIZE))
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            gx, gy = cx + dx, cy + dy
            wx, wy = gx % cells, gy % cells
            px = (gx + jitter[wy, wx, 0]) * pitch
            py = (gy + jitter[wy, wx, 1]) * pitch
            d = np.hypot(xx - px, yy - py)
            nearer = d < best
            second = np.where(nearer, best, np.minimum(second, d))
            out = np.where(nearer, shade[wy, wx], out)
            best = np.where(nearer, d, best)
    edge = np.clip(1.0 - (second - best) / 2.0, 0.0, 1.0)
    return out, edge


def zinc(rng):
    big, big_edge = spangle(rng, 0.016)
    small, small_edge = spangle(rng, 0.006)
    crystals = 0.7 * big + 0.3 * small
    edges = np.maximum(big_edge, 0.5 * small_edge)
    mottle = noise(rng, 0.12, 0.2)
    cloud = noise(rng, 0.035)
    # Runs of dull oxide down the steel (along the image's height).
    runs = np.clip(noise(rng, 0.06, 0.3) - 0.5, 0, None)
    grey = 1.0 + 0.07 * crystals + 0.05 * mottle + 0.025 * cloud - 0.05 * runs - 0.04 * edges
    rough = 0.58 + 0.05 * crystals + 0.06 * np.clip(mottle, -1.5, 1.5) + 0.12 * runs
    # Weathered zinc's dull oxide scatters as much as it mirrors.
    metal = 0.8 - 0.2 * runs
    height = 0.00004 * edges + 0.00002 * noise(rng, 0.002)
    return grey, rough, metal, height


def bug_holes(rng, count):
    """Air pockets: `count` small round pits, seamless. Gives each pixel how
    deep in a pit it is (0 to 1)."""
    holes = np.zeros((SIZE, SIZE))
    for _ in range(count):
        r = rng.uniform(0.001, 0.005) / PX
        cx, cy = rng.uniform(0, SIZE, 2)
        reach = int(np.ceil(r)) + 1
        xs = (np.arange(int(cx) - reach, int(cx) + reach + 1)) % SIZE
        ys = (np.arange(int(cy) - reach, int(cy) + reach + 1)) % SIZE
        gx, gy = np.meshgrid(np.arange(-reach, reach + 1) + int(cx) - cx + 0.5,
                             np.arange(-reach, reach + 1) + int(cy) - cy + 0.5)
        pit = np.clip(1.0 - np.hypot(gx, gy) / r, 0.0, 1.0) ** 0.6
        holes[np.ix_(ys, xs)] = np.maximum(holes[np.ix_(ys, xs)], pit)
    return holes


def concrete(rng):
    grain = noise(rng, 0.0012)
    sand = noise(rng, 0.004)
    mottle = noise(rng, 0.15, 0.09)
    cloud = noise(rng, 0.04)
    holes = bug_holes(rng, 900)
    streaks = np.clip(noise(rng, 0.008, 0.5) - 0.6, 0, None)
    grey = 1.0 + 0.035 * grain + 0.03 * sand + 0.06 * mottle + 0.03 * cloud
    grey = grey - 0.45 * holes - 0.05 * streaks
    rough = 0.86 + 0.03 * grain - 0.04 * np.clip(mottle, -1.5, 1.5) + 0.08 * holes
    height = 0.00012 * grain + 0.00008 * sand - 0.0015 * holes
    ao = 1.0 - 0.5 * holes
    return grey, rough, ao, height


def noise_wall(rng):
    """A noise wall panel's face: (rgb, rough, ao, height), its top row a
    panel's top."""
    grain = noise(rng, 0.0012)
    sand = noise(rng, 0.004)
    mottle = noise(rng, 0.3, 0.2)
    specks = noise(rng, 0.0025)
    dark_specks = np.clip(specks - 2.0, 0, None)
    light_specks = np.clip(-specks - 2.2, 0, None)
    # Bug holes, thicker in patches as air gathered against the form.
    holes = np.maximum(bug_holes(rng, 2200), 0.7 * bug_holes(rng, 2000))
    holes = holes * np.clip(0.55 + 0.5 * noise(rng, 0.12), 0, 1)
    # Metres down from the image's top row (a panel's top).
    down = (np.arange(SIZE) + 0.5)[:, None] * PX * np.ones((1, SIZE))
    # The damp band under the joint: 30 to 90 mm, ragged.
    band = 0.06 + 0.03 * noise(rng, 0.05, 0.3)[0][None, :]
    damp = np.clip(1.0 - down / np.maximum(band, 0.01), 0, 1) ** 0.8
    # Broken along the joint, heavier and lighter by turns, so stacked
    # courses don't each show the same even dashed line at 40 m.
    patchy = np.clip(0.35 + 0.9 * noise(rng, 0.25, 0.4)[0][None, :], 0, 1)
    damp = damp * patchy
    # Drips: runs down from the joint, a few millimetres to 3 cm wide,
    # each its own length (0.15 to 1.2 m), broken and wandering as water
    # leaves them, fading as they go.
    wide = np.clip(noise(rng, 0.006, 0.9)[0][None, :] - 0.3, 0, None)
    thin = np.clip(noise(rng, 0.0018, 0.9)[0][None, :] - 1.0, 0, None)
    broken = np.clip(0.75 + 0.45 * noise(rng, 0.004, 0.05), 0, 1)
    length = 0.15 + 1.05 * np.clip(0.45 + 0.4 * noise(rng, 0.015, 0.5)[0][None, :], 0, 1)
    fade = np.clip(1.0 - down / length, 0, 1) ** 1.6
    drips = np.clip((0.8 * wide + 0.9 * thin) * broken * fade, 0, 1)
    lime = np.clip(noise(rng, 0.006, 0.4) - 2.0, 0, None) * fade
    blotch = noise(rng, 0.05)
    # Little broad mottling: each panel takes its own part of the picture,
    # so broad clouds ended in hard steps at the joints, blocky at 40 m.
    grey = 1.0 + 0.05 * grain + 0.045 * sand + 0.01 * mottle + 0.018 * blotch
    grey = grey - 0.1 * dark_specks + 0.07 * light_specks
    grey = grey / grey.mean() * 0.5
    rgb = np.repeat(grey[..., None], 3, axis=-1) * np.array([1.02, 1.0, 0.96])
    dirt = np.array([0.17, 0.165, 0.15])
    stain = np.clip(0.4 * damp + 0.5 * drips, 0, 0.75)
    rgb = rgb * (1 - stain[..., None]) + dirt * stain[..., None]
    rgb = rgb + 0.12 * np.clip(lime, 0, 1)[..., None]
    rgb = rgb * (1 - 0.65 * holes[..., None])
    rough = np.clip(0.9 + 0.03 * grain + 0.06 * holes - 0.06 * stain, 0, 1)
    height = 0.00012 * grain + 0.0001 * sand - 0.002 * holes
    ao = 1.0 - 0.55 * holes
    return rgb, rough, ao, height


def save(name, rgb, rough, ao, metal, height):
    color = (to_srgb(rgb) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(color, "RGB").save(HERE / f"{name}_color.jpg", quality=88)
    n = normals(height)
    Image.fromarray(((n * 0.5 + 0.5) * 255 + 0.5).astype(np.uint8), "RGB").save(
        HERE / f"{name}_normal.jpg", quality=90
    )
    packed = np.stack([np.clip(rough, 0, 1), np.clip(ao, 0, 1), np.clip(metal, 0, 1)], axis=-1)
    Image.fromarray((packed * 255 + 0.5).astype(np.uint8), "RGB").save(
        HERE / f"{name}_rough_ao.jpg", quality=90
    )


def main(only=None):
    if only == "noise_wall_concrete":
        # Its own seed, so it can be made again alone without touching
        # the others.
        rgb, rough, ao, height = noise_wall(np.random.default_rng(1970))
        save("noise_wall_concrete", rgb, rough, ao, np.zeros((SIZE, SIZE)), height)
        return
    rng = np.random.default_rng(1905)
    grey, rough, metal, height = zinc(rng)
    grey = grey / grey.mean() * TARGET
    rgb = np.repeat(grey[..., None], 3, axis=-1) * np.array([0.99, 1.0, 1.01])
    ao = np.ones((SIZE, SIZE))
    save("galvanized", rgb, rough, ao, metal, height)

    # Rust from the foot up: metres above the image's bottom row.
    up = (SIZE - 1 - np.arange(SIZE) + 0.5)[:, None] * PX * np.ones((1, SIZE))
    # A ragged line the rust reaches, higher in runs.
    reach = 0.05 + 0.025 * noise(rng, 0.03, 0.5)[0][None, :]
    runs = np.clip(noise(rng, 0.02, 0.6)[0][None, :] - 0.8, 0, None)
    reach = reach + 0.08 * runs
    speckle = noise(rng, 0.004)
    rust = np.clip(1.0 - up / np.maximum(reach, 0.01), 0.0, 1.0) ** 0.5
    rust = rust * np.clip(0.75 + 0.35 * speckle, 0, 1)
    # Freckles of rust a little higher, fading by 300 mm.
    freckles = np.clip(noise(rng, 0.003) - 2.0, 0, None) * np.clip(1.0 - up / 0.3, 0, 1)
    rust = np.clip(np.maximum(rust, 1.5 * freckles), 0, 1)
    shade = 0.75 + 0.25 * noise(rng, 0.01)
    brown = np.stack([0.32 * shade, 0.13 * shade, 0.05 * shade], axis=-1)
    weathered = rgb * (1 - rust[..., None]) + brown * rust[..., None]
    w_rough = rough * (1 - rust) + 0.85 * rust
    w_metal = metal * (1 - rust)
    w_ao = 1.0 - 0.25 * rust
    w_height = height + 0.0002 * rust * (1 + 0.5 * speckle)
    save("galvanized_weathered", weathered, w_rough, w_ao, w_metal, w_height)

    grey, rough, ao, height = concrete(rng)
    # Concrete is a little darker than zinc (about 0.52 in linear light).
    grey = grey / grey.mean() * 0.52
    rgb = np.repeat(grey[..., None], 3, axis=-1) * np.array([1.0, 0.995, 0.98])
    # Road spray along the foot: metres above the image's bottom row.
    reach = 0.16 + 0.025 * noise(rng, 0.12, 0.4)[0][None, :]
    spray = np.clip(1.0 - up / np.maximum(reach, 0.02), 0.0, 1.0) ** 0.7
    splashes = np.clip(noise(rng, 0.003) - 1.6, 0, None) * np.clip(1.0 - up / 0.45, 0, 1)
    grime = np.clip(0.75 * spray + 0.6 * splashes, 0, 0.85)
    dirt = np.array([0.2, 0.18, 0.15]) * (0.85 + 0.15 * noise(rng, 0.01))[..., None]
    rgb = rgb * (1 - grime[..., None]) + dirt * grime[..., None]
    rough = np.clip(rough + 0.05 * grime, 0, 1)
    save("precast_concrete", rgb, rough, ao, np.zeros((SIZE, SIZE)), height)

    rgb, rough, height = plastic(rng, up)
    save("moulded_plastic", rgb, rough, np.ones((SIZE, SIZE)), np.zeros((SIZE, SIZE)), height)

    # Its own seed, so the maps above stay as they were.
    for name, maps in cast_iron(np.random.default_rng(1856)).items():
        save(name, *maps)

    main("noise_wall_concrete")


def scuffs(rng, up):
    """Scuff marks, seamless: short tilted strokes 40 to 160 mm long,
    commoner under 400 mm. Gives each pixel how rubbed it is (0 to 1)."""
    rubbed = np.zeros((SIZE, SIZE))
    for _ in range(260):
        low = rng.random() < 0.7
        cy = SIZE - 1 - rng.uniform(0, 0.4 if low else TILE_M) / PX
        cx = rng.uniform(0, SIZE)
        long = rng.uniform(0.04, 0.16) / PX
        tilt = rng.uniform(-0.35, 0.35)
        thick = rng.uniform(0.002, 0.006) / PX
        reach = int(long + 2 * thick) + 2
        xs = np.arange(int(cx) - 2, int(cx) + reach) % SIZE
        ys = np.arange(int(cy - tilt * long) - reach // 3 - 4, int(cy) + reach // 3 + 4) % SIZE
        gx, gy = np.meshgrid(np.arange(int(cx) - 2, int(cx) + reach) - cx,
                             np.arange(int(cy - tilt * long) - reach // 3 - 4, int(cy) + reach // 3 + 4) - cy)
        along = np.clip(gx, 0, long)
        off = np.abs(gy + along * tilt)
        stroke = np.clip(1 - off / thick, 0, 1) * (gx >= 0) * (gx <= long)
        stroke *= rng.uniform(0.4, 1.0) * (0.6 + 0.4 * np.sin(np.pi * np.clip(gx / long, 0, 1)))
        rubbed[np.ix_(ys, xs)] = np.maximum(rubbed[np.ix_(ys, xs)], stroke)
    return rubbed


def plastic(rng, up):
    mottle = noise(rng, 0.12)
    cloud = noise(rng, 0.03)
    peel = noise(rng, 0.0015)
    rubbed = scuffs(rng, up)
    grey = 0.86 * (1 + 0.022 * mottle + 0.012 * cloud) * (1 - 0.3 * rubbed)
    rgb = np.repeat(grey[..., None], 3, axis=-1)
    # Grime splashed up the foot: metres above the image's bottom row.
    reach = 0.1 + 0.13 * np.clip(noise(rng, 0.15, 0.4)[0][None, :] * 0.5 + 0.5, 0, 1)
    spray = np.clip(1.0 - up / np.maximum(reach, 0.02), 0.0, 1.0) ** 0.7
    spray = spray * np.clip(0.7 + 0.3 * noise(rng, 0.01), 0, 1)
    specks = np.clip(noise(rng, 0.002) - 1.9, 0, None) * np.clip(1.0 - up / 0.5, 0, 1)
    grime = np.clip(0.8 * spray + 0.9 * specks, 0, 0.85)
    dirt = np.array([0.26, 0.22, 0.17]) * (0.85 + 0.15 * noise(rng, 0.01))[..., None]
    rgb = rgb * (1 - grime[..., None]) + dirt * grime[..., None]
    rough = np.clip(0.5 + 0.04 * mottle + 0.25 * rubbed + 0.3 * grime, 0, 1)
    height = 0.00003 * peel - 0.00008 * rubbed
    return rgb, rough, height


def cast_iron(rng):
    """The street iron's two looks, as save()'s maps by name. One copy
    covers IRON_TILE_M, so every size here is scaled to it."""
    k = IRON_TILE_M / TILE_M
    pebble = noise(rng, 0.0016 * 1 / k)
    grain = noise(rng, 0.0006 * 1 / k)
    pits = bug_holes(rng, 700)
    # Rust over most of it, thicker in broad patches and freckled round
    # them; bare dark iron shows only here and there.
    broad = noise(rng, 0.12 / k, 0.09 / k)
    patches = noise(rng, 0.025 / k)
    patchy = np.clip(0.55 + 0.25 * broad + 0.2 * patches, 0, 1)
    rust = np.clip(patchy * (0.85 + 0.15 * noise(rng, 0.003 / k)), 0, 1)
    old = np.clip(noise(rng, 0.05 / k) * 0.35 + 0.5, 0, 1)
    grime = np.clip(noise(rng, 0.1 / k, 0.07 / k) * 0.25 + 0.15, 0, 1)
    grime = np.maximum(grime, 0.8 * pits)
    shade = 1 + 0.1 * pebble + 0.05 * grain
    iron = np.array([0.07, 0.062, 0.055])
    fresh = np.array([0.2, 0.085, 0.035])
    dark_rust = np.array([0.1, 0.052, 0.03])
    dirt = np.array([0.03, 0.027, 0.022])
    rust_rgb = fresh * (1 - old[..., None]) + dark_rust * old[..., None]
    rgb = iron * (1 - rust[..., None]) + rust_rgb * rust[..., None]
    rgb = rgb * shade[..., None]
    rgb = rgb * (1 - grime[..., None]) + dirt * grime[..., None]
    rough = np.clip(0.6 + 0.05 * pebble + 0.25 * rust + 0.1 * grime, 0, 1)
    metal = np.clip(0.35 * (1 - rust) * (1 - grime), 0, 1)
    ao = 1.0 - 0.45 * pits
    # Heights in metres; normals() measures slope over TILE_M's pixels.
    height = (0.00018 * pebble + 0.00005 * grain - 0.0008 * pits + 0.00012 * rust) / k
    out = {"cast_iron": (rgb, rough, ao, metal, height)}

    # Rubbed by tyres: smooth, lighter, scratched along the image's width,
    # with the same rust patches as the unworn iron left in the hollows.
    scratches = np.clip(noise(rng, 0.03 / k, 0.0004 / k) - 1.2, 0, None)
    rub = 1 + 0.05 * noise(rng, 0.02 / k) + 0.12 * scratches
    bare = np.array([0.21, 0.14, 0.09]) * rub[..., None]
    patch = np.clip(2.5 * (patchy - 0.52), 0, 1) * (0.8 + 0.2 * rust)
    stain = np.clip(patch + 0.9 * pits, 0, 1)
    worn = bare * (1 - stain[..., None]) + rust_rgb * 1.15 * stain[..., None]
    w_rough = np.clip(0.5 - 0.08 * scratches + 0.3 * stain, 0, 1)
    w_metal = np.clip(0.45 * (1 - stain), 0, 1)
    w_height = (0.00005 * pebble - 0.0006 * pits) / k
    out["cast_iron_worn"] = (worn, w_rough, ao, w_metal, w_height)
    return out


if __name__ == "__main__":
    import sys

    main(sys.argv[1] if len(sys.argv) > 1 else None)
