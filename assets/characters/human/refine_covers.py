"""Keeps the cover maps hiding the hands' and feet's skin as they did
before `refine.py` divided it.

A cover map (ADR-0045) is painted over the body's faces as MakeHuman made
them, and the engine leaves out a body triangle by the cover's pixel at
the middle of the triangle's texture coordinates. `refine.py` divides a
hand's or foot's triangle in up to four: where a cover's edge crosses it,
the old triangle went or stayed by its one middle, and each of its pieces
now goes or stays by its own. At a shoe's opening that drew a strip of
toe skin the shoe had hidden, which stood through the shoe by up to 5 mm
(the fit gate, 2026-12-19). So each piece's middle pixel is given the
red its old triangle's middle had, in every cover map here: what each
cover hides is again exactly what it hid.

Plain Python (NumPy, Pillow):

    python -I refine_covers.py            (after refine.py, and after any
                                           script that writes cover maps)
    python -I refine_covers.py --check    (fails if a map is out of date)

The old triangles are found from the divided body alone: each new corner
is the middle of two old ones (its texture coordinates are theirs
halved), so a piece's old triangle is its old corners and the two each of
its new corners was made between. A second run changes nothing.
"""

import argparse
import glob
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import BODY, PARTS, marked, read  # noqa: E402

#: The cover maps of the base's items.
COVERS = ("items/*/*.cover.png", "wardrobe/*/*.cover.png")
#: How near (in texture coordinates) a new corner's are to the middle of
#: the two old corners it was made between.
MIDDLE = 1e-5


def pieces(path):
    """(each divided triangle's middle, its old triangle's middle), as
    texture coordinates (glTF's: v down), for the body in `path`."""
    model = Glb(path)
    if not marked(model):
        raise SystemExit(f"{path} isn't divided yet: run refine.py first")
    node = next(n for n in model.json["nodes"] if n.get("name") == BODY and "mesh" in n)
    primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
    uv = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    count = len(uv)

    # Each corner's neighbours along the triangles' edges.
    around = [set() for _ in range(count)]
    for a, b, c in triangles:
        around[a].update((b, c))
        around[b].update((a, c))
        around[c].update((a, b))

    def made_from(m, old):
        """The two corners below `old` among `m`'s neighbours whose middle `m` is."""
        near = [c for c in around[m] if c < old]
        for i, a in enumerate(near):
            for b in near[i + 1:]:
                if np.abs(uv[a] + uv[b] - 2 * uv[m]).max() <= 2 * MIDDLE:
                    return a, b
        return None

    # The new corners are the last ones (refine.py adds them after the
    # body's own), each the middle of two before them.
    first = count
    while first > 0 and made_from(first - 1, first - 1) is not None:
        first -= 1
    if first == count:
        raise SystemExit(f"{path}: no divided corners found")
    pair = {m: made_from(m, first) for m in range(first, count)}
    if any(p is None for p in pair.values()):
        raise SystemExit(f"{path}: a new corner isn't the middle of two old ones")

    out_piece, out_old = [], []
    for tri in triangles:
        if all(c < first for c in tri):
            continue
        old = set()
        for c in tri:
            old.update(pair[c] if c >= first else (c,))
        if len(old) != 3:
            raise SystemExit(f"{path}: a piece {tuple(tri)} comes from {sorted(old)}, not one triangle")
        out_piece.append(uv[tri].mean(axis=0))
        out_old.append(uv[sorted(old)].mean(axis=0))
    return np.array(out_piece), np.array(out_old), count - first


def pixel(uvs, size):
    """The pixel the engine reads a cover at (`hidden.rs` `lit`)."""
    width, height = size
    x = np.minimum((np.mod(uvs[:, 0], 1.0) * width).astype(np.int64), width - 1)
    y = np.minimum((np.mod(uvs[:, 1], 1.0) * height).astype(np.int64), height - 1)
    return y, x


def fix(path, piece, old, check):
    """Gives each piece's middle pixel its old triangle's red. Returns how
    many pixels it changed (would change, with `check`)."""
    from PIL import Image
    image = Image.open(path)
    mode = image.mode
    pixels = np.array(image.convert("RGBA") if mode not in ("RGB", "RGBA") else image)
    red = pixels[..., 0]
    size = (pixels.shape[1], pixels.shape[0])
    y, x = pixel(piece, size)
    # Where pieces of two old triangles, one hidden and one not, read one
    # pixel (three pixels of a shoe's map), the pixel hides: a speck of
    # skin left out under the cloth's edge, rather than one through it.
    want = np.zeros_like(red)
    np.maximum.at(want, (y, x), red[pixel(old, size)])
    changed = int((red[y, x] != want[y, x]).sum())
    if changed and not check:
        red[y, x] = want[y, x]
        Image.fromarray(pixels).save(path)
    return changed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="change nothing; fail if a cover map is out of date")
    args = parser.parse_args()
    piece, old, added = pieces(os.path.join(args.folder, PARTS))
    stale = []
    total = 0
    for pattern in COVERS:
        for path in sorted(glob.glob(os.path.join(args.folder, pattern))):
            changed = fix(path, piece, old, args.check)
            total += changed
            if changed:
                stale.append(os.path.relpath(path, args.folder))
    print(f"refine_covers: {len(piece)} divided triangles ({added} new corners); "
          f"{total} pixels in {len(stale)} cover maps "
          f"{'to change' if args.check else 'changed'}")
    if args.check and stale:
        sys.exit(1)


if __name__ == "__main__":
    main()
