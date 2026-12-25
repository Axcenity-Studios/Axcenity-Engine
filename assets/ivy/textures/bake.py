# Builds the ivy's leaf atlas from ambientCG's photographed ivy leaves (CC0):
# LeafSet017 (mature leaves) and LeafSet029 (young leaves). Each leaf is
# turned tip up with its stalk at the bottom middle of its cell, and graded
# towards the dark, glossy green of ivy outdoors. A 4 x 4 atlas, 1024 pixels
# square:
#
#   cells 0-7   mature leaves (two of them mirrored copies)
#   cells 8-14  young leaves, lighter and more pointed
#   cell 15     a mature leaf, mirrored
#
# The generator (crates/procedural/src/ivy) picks cells by that layout:
# change both together.
#
# Writes ivy_leaves.png (colour, cut-out in alpha), ivy_leaves_normal.jpg
# (OpenGL), ivy_leaves_orm.jpg (occlusion, roughness, metalness) and
# ivy_dead_leaves.png (the same leaves dried brown, for Dead Ivy).
#
#   pip install pillow numpy
#   python3 -I bake.py <folder with LeafSet017/ and LeafSet029/> [out folder]
#
# Each LeafSet folder holds the files of ambientCG's 2K-JPG download
# (https://ambientcg.com/get?file=LeafSet017_2K-JPG.zip), unzipped.
import sys
from collections import deque
import numpy as np
from PIL import Image, ImageFilter

acg = sys.argv[1]
out = sys.argv[2] if len(sys.argv) > 2 else '.'
CELL, N = 256, 4


def leaves(name, turn):
    base = f'{acg}/{name}/{name}_2K-JPG'
    col = Image.open(base + '_Color.jpg').convert('RGB')
    alpha = Image.open(base + '_Opacity.jpg').convert('L')
    nor = Image.open(base + '_NormalGL.jpg').convert('RGB')
    rough = Image.open(base + '_Roughness.jpg').convert('L')
    # Leaves: connected opaque blobs on a small copy of the mask.
    k = 8
    small = np.asarray(alpha.resize((alpha.width // k, alpha.height // k))) > 100
    seen = np.zeros_like(small)
    found = []
    for y in range(small.shape[0]):
        for x in range(small.shape[1]):
            if small[y, x] and not seen[y, x]:
                q = deque([(y, x)])
                seen[y, x] = True
                ys, xs = [], []
                while q:
                    cy, cx = q.popleft()
                    ys.append(cy)
                    xs.append(cx)
                    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        ny, nx = cy + dy, cx + dx
                        if 0 <= ny < small.shape[0] and 0 <= nx < small.shape[1] \
                                and small[ny, nx] and not seen[ny, nx]:
                            seen[ny, nx] = True
                            q.append((ny, nx))
                if len(ys) > 200:
                    found.append(((min(xs) - 1) * k, (min(ys) - 1) * k,
                                  (max(xs) + 2) * k, (max(ys) + 2) * k))
    found.sort(key=lambda b: (b[1] // 300, b[0]))
    result = []
    for b in found:
        c, a, n, r = col.crop(b), alpha.crop(b), nor.crop(b), rough.crop(b)
        if turn:
            # The scan's tips point right (+X): a quarter turn anticlockwise
            # puts them up. A normal map's vectors turn with it.
            c, a, n, r = (i.rotate(90, expand=True) for i in (c, a, n, r))
            na = np.asarray(n).astype(np.int16)
            na = np.stack([255 - na[:, :, 1], na[:, :, 0], na[:, :, 2]], axis=2)
            n = Image.fromarray(na.astype(np.uint8))
        result.append((c, a, n, r))
    return result


def grade(c, gamma, gain, sat):
    a = np.asarray(c).astype(np.float32) / 255
    a = a ** gamma * gain
    grey = a.mean(axis=2, keepdims=True)
    a = grey + (a - grey) * sat
    return Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8))


def mirror(leaf):
    c, a, n, r = (i.transpose(Image.FLIP_LEFT_RIGHT) for i in leaf)
    na = np.asarray(n).copy()
    na[:, :, 0] = 255 - na[:, :, 0]
    return c, a, Image.fromarray(na), r


def dried(c, seed):
    """A dead leaf's colour: the green taken out, browned, a little blotched."""
    a = np.asarray(c).astype(np.float32) / 255
    lum = (0.3 * a[:, :, 0] + 0.6 * a[:, :, 1] + 0.1 * a[:, :, 2])[:, :, None]
    rng = np.random.default_rng(seed)
    tone = np.array([0.58, 0.42, 0.26]) * rng.uniform(0.85, 1.15, 3) ** 0.3
    brown = lum ** 0.85 * tone * 2.1
    # Darker patches, as dead leaves rot unevenly.
    h, w = lum.shape[:2]
    blot = np.asarray(Image.fromarray((rng.random((h // 16 + 1, w // 16 + 1)) * 255).astype(np.uint8))
                      .resize((w, h), Image.BICUBIC)).astype(np.float32)[:, :, None] / 255
    brown *= 0.7 + 0.45 * blot
    return Image.fromarray((np.clip(brown, 0, 1) * 255).astype(np.uint8))


mature = leaves('LeafSet017', False)
young = leaves('LeafSet029', True)
print('found', len(mature), 'mature and', len(young), 'young leaves')
# The mature scans are pale (lit through): darker and a little richer.
mature = [(grade(c, 1.9, 0.95, 1.25), a, n, r) for c, a, n, r in mature]
# Healthy young leaves only (the scan's last two are yellowing).
young = [(grade(c, 1.55, 0.9, 0.95), a, n, r) for c, a, n, r in young[:7]]
cells = mature[:6] + [mirror(mature[0]), mirror(mature[2])] + young[:7] + [mirror(mature[3])]
assert len(cells) == N * N

size = CELL * N
atlas = {
    'colour': Image.new('RGBA', (size, size), (0, 0, 0, 0)),
    'dead': Image.new('RGBA', (size, size), (0, 0, 0, 0)),
    'normal': Image.new('RGB', (size, size), (128, 128, 255)),
    'rough': Image.new('L', (size, size), 140),
}
for i, (c, a, n, r) in enumerate(cells):
    row, col = divmod(i, N)
    # Fit it in its cell, tip up, stalk at the bottom middle.
    fit = CELL * 0.94 / max(c.width, c.height)
    dims = (max(1, int(c.width * fit)), max(1, int(c.height * fit)))
    c, a, n, r = (im.resize(dims, Image.LANCZOS) for im in (c, a, n, r))
    x = col * CELL + (CELL - dims[0]) // 2
    y = (row + 1) * CELL - dims[1] - int(CELL * 0.01)
    tile = c.copy()
    tile.putalpha(a)
    atlas['colour'].alpha_composite(tile, (x, y))
    dead = dried(c, i)
    dead.putalpha(a)
    atlas['dead'].alpha_composite(dead, (x, y))
    atlas['normal'].paste(n, (x, y), a)
    # Ivy is glossy: the scans' roughness, pulled down.
    rr = Image.fromarray((np.asarray(r).astype(np.float32) * 0.6).astype(np.uint8))
    atlas['rough'].paste(rr, (x, y), a)


def bleed(img):
    """Colour run out into the clear pixels, so filtered edges keep it."""
    arr = np.asarray(img).copy()
    solid = arr[:, :, 3] > 127
    rgb = arr[:, :, :3].copy()
    filled = solid.copy()
    for _ in range(8):
        s = np.asarray(Image.fromarray(np.where(filled[:, :, None], rgb, 0).astype(np.uint8))
                       .filter(ImageFilter.BoxBlur(2))).astype(np.float32)
        w = np.asarray(Image.fromarray((filled * 255).astype(np.uint8))
                       .filter(ImageFilter.BoxBlur(2))).astype(np.float32) / 255
        grow = (w > 0.01) & ~filled
        rgb[grow] = np.clip(s[grow] / w[grow][:, None], 0, 255)
        filled |= grow
    rgb[~filled] = rgb[solid].mean(axis=0)
    arr[:, :, :3] = rgb
    return Image.fromarray(arr, 'RGBA')


bleed(atlas['colour']).save(f'{out}/ivy_leaves.png')
bleed(atlas['dead']).save(f'{out}/ivy_dead_leaves.png')
atlas['normal'].save(f'{out}/ivy_leaves_normal.jpg', quality=90)
# ORM: occlusion 1 (red), roughness (green), no metal (blue).
o = np.full((size, size), 255, np.uint8)
orm = np.stack([o, np.asarray(atlas['rough']), np.zeros_like(o)], axis=2)
Image.fromarray(orm).save(f'{out}/ivy_leaves_orm.jpg', quality=90)
print('wrote', out)
