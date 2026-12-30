"""Gives a garment whose cover map hides no skin a red channel: the skin
well inside it, set back from its openings.

A cover map (ADR-0045) hides the body's skin in red, and `wardrobe.py`
paints that red from the body corners the garment's clothes file deletes
(MakeHuman's `delete_verts`). Some files delete none, so the whole body
was drawn under them: the fisherman sweater, the polo, the tucked T-shirt
and the wool trousers (2026-12-30). Wherever their cloth came near the
skin, in a bent elbow or over the chest, the skin showed through it in
specks.

Their green says where the cloth lies over the skin, already set back
from the garment's openings (`build.cloth_cover`). Here a body triangle
is hidden when every corner of it is under that green and at least
`MARGIN` from the green's edge, measured along the skin (each corner's
shortest way over the body's edges to a corner outside the green, the
corners a texture seam splits counted as one). A small patch the green
misses inside it (`CREASE`: the front of an armpit) is no edge. Where
the fit gate's poses took the skin out from under the cloth (`KEEP`: the
armpit's hollow and front, inside the elbow, the back of the neck) it
stays drawn, in spots 2 cm across, so the back of the armpit, which
comes through the sleeve with the arms raised, is still hidden; and so
does a little more for one garment each (`KEEP_IN`), where drawn with
the cloth running one could see into the garment past where the skin had
been (the polo's front opening, the front of the hip in the wool
trousers). The garments' own red
from MakeHuman's files sits 3.5 to 5.6 cm in from that edge for all but
a few corners (the navy shirt, two T-shirts, the jeans); `MARGIN` keeps
5 cm, so a cuff that rides up a raised arm, a hem lifted by bending
forward or a collar pulled open doesn't show the skin missing under it.

A garment whose own red hides skin no cloth stays over can have spots of
it drawn (`DRAWN_IN`): the navy shirt under each armpit, where the arm
hanging in the idle leaves the hidden skin 48 mm from the cloth.

Plain Python (NumPy, Pillow):

    python -I skin_cover.py            (writes the red of each item below)
    python -I skin_cover.py --check    (fails if a map is out of date)

Run it after `wardrobe.py` (which writes the maps) and before
`refine_covers.py`. Changing the maps needs their lines in
`shipped-versions.txt` too.
"""

import argparse
import heapq
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import BODY, PARTS, read  # noqa: E402

#: The cover maps given a red here: those whose clothes files hide no skin.
ITEMS = (
    "wardrobe/sweater_fisherman/SweaterFisherman.cover.png",
    "wardrobe/polo-t-shirt/PoloTShirt.cover.png",
    "wardrobe/t-shirt_basic_tucked/TShirtBasicTucked.cover.png",
    "wardrobe/pants_wool/PantsWool.cover.png",
)
#: How far in from the edge of the cloth over the skin (the cover's green)
#: the hidden skin starts, along the skin, metres.
MARGIN = 0.05
#: Corners nearer than this (metres) are one corner a texture seam split.
WELD = 1e-5
#: Skin the green misses in a patch of at most this many places, all round
#: by skin it covers, counts as covered: a crease the cloth closes over (the
#: front of the armpit under a sleeve, where the line out of the skin runs
#: along the sleeve and meets no cloth) is not an opening.
CREASE = 500
#: Places on the body at rest (metres; each also mirrored across the
#: middle) and how far round each the skin stays drawn: where the fit
#: gate's poses took the skin out from under these garments' cloth, so
#: that hidden it would be a hole (`fit_gate_tests` `holes`, 2026-12-30).
#: Under the arm and at the front and back of the armpit as the arm swings
#: in a stride (every top here), inside the elbow (the sweater), the back
#: of the neck under the polo's collar and the crotch of the trousers.
KEEP = (
    # The armpit's hollow and front, where the stride's swung arm and the
    # T-pose take the skin out from under the sleeve.
    ((0.146, 1.294, 0.112), 0.02),
    ((0.160, 1.280, 0.067), 0.02),
    ((0.157, 1.295, 0.086), 0.02),
    ((0.167, 1.283, 0.045), 0.02),
    ((0.172, 1.289, 0.006), 0.02),
    ((0.183, 1.318, 0.005), 0.02),
    ((0.187, 1.323, -0.029), 0.02),
    ((0.197, 1.324, 0.044), 0.02),
    ((0.206, 1.302, -0.004), 0.02),
    ((0.217, 1.308, 0.035), 0.02),
    ((0.220, 1.290, -0.010), 0.02),
    # Inside the elbow.
    ((0.400, 1.186, 0.065), 0.02),
    # The polo's back collar.
    ((0.0, 1.347, -0.066), 0.02),
    # The back of the collar, as raised arms lift the shoulders.
    ((0.130, 1.462, -0.035), 0.035),
)
#: More of the same for one garment each: where, drawn with the cloth
#: running (the slim, average and heavy men and the average woman,
#: running, arms up and bent forward), hiding the skin let one see into the
#: garment, past where the skin had been (2026-12-30).
#: Spots of skin drawn under a garment whose own red (from its MakeHuman
#: file) hides them, where the arm takes the cloth off the skin hidden
#: there (`garment_checks` `holes`): any triangle with a corner within the
#: reach.
DRAWN_IN = {
    # Under the armpit, where the arm hangs over the side (the light
    # elder man's idle, 2026-12-30): eased 4 mm off the skin (PR 2031),
    # the sleeve's side left the hidden skin 48 mm from any cloth.
    "wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.cover.png": (((0.194, 1.318, 0.018), 0.02),),
}
KEEP_IN = {
    # The front opening below the collar, which the run pulls open.
    "wardrobe/polo-t-shirt/PoloTShirt.cover.png": (
        ((0.040, 1.362, 0.113), 0.045),
        # The back of the armpit, where the swung arm opens the sleeve.
        ((0.224, 1.355, -0.035), 0.06),
    ),
    # A small opening in the knit at the front of the chest.
    "wardrobe/sweater_fisherman/SweaterFisherman.cover.png": (((0.018, 1.340, 0.121), 0.03),),
    # The front of the shoulder, as the arm goes up the sleeve.
    "wardrobe/t-shirt_basic_tucked/TShirtBasicTucked.cover.png": (((0.235, 1.395, 0.060), 0.035),),
    # The front of the hip, where the skin rides up out of the waistband
    # as the leg lifts in a run (the women's frame).
    "wardrobe/pants_wool/PantsWool.cover.png": (((0.146, 0.954, 0.065), 0.045),),
}


def body(path):
    """The body's (positions, texture coordinates, triangles) from `path`."""
    model = Glb(path)
    node = next(n for n in model.json["nodes"] if n.get("name") == BODY and "mesh" in n)
    primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    return points, uvs, triangles


def pixel(uvs, size):
    """The pixel the engine reads a cover at (`hidden.rs` `lit`; glTF's
    texture coordinates, v down)."""
    width, height = size
    x = np.minimum((np.mod(uvs[:, 0], 1.0) * width).astype(np.int64), width - 1)
    y = np.minimum((np.mod(uvs[:, 1], 1.0) * height).astype(np.int64), height - 1)
    return y, x


def welded(points):
    """Each corner's index among the body's places (corners split by a
    texture seam share one), and how many places there are."""
    keys = {}
    ids = np.array([keys.setdefault(tuple(np.round(p / WELD).astype(np.int64)), len(keys)) for p in points])
    return ids, len(keys)


def edges(points, triangles, ids, count):
    """Each place's neighbours over the body's edges, and how far each is."""
    around = [dict() for _ in range(count)]
    for triangle in triangles:
        for a, b in ((0, 1), (1, 2), (2, 0)):
            x, y = triangle[a], triangle[b]
            p, q = ids[x], ids[y]
            if p != q:
                length = float(np.linalg.norm(points[x] - points[y]))
                around[p][q] = around[q][p] = length
    return around


def creases_closed(around, covered):
    """`covered`, with each patch of places it leaves out of at most
    `CREASE` places (joined by the body's edges) counted in."""
    covered = covered.copy()
    seen = covered.copy()
    for start in np.nonzero(~covered)[0]:
        if seen[start]:
            continue
        patch, stack = [], [int(start)]
        seen[start] = True
        while stack:
            p = stack.pop()
            patch.append(p)
            for q in around[p]:
                if not seen[q]:
                    seen[q] = True
                    stack.append(q)
        if len(patch) <= CREASE:
            covered[patch] = True
    return covered


def along_skin(around, count, start):
    """Each place's shortest way over the body's edges (`around`) to one of
    `start` (a flag per place), metres."""
    far = np.full(count, np.inf)
    queue = [(0.0, int(p)) for p in np.nonzero(start)[0]]
    for _, p in queue:
        far[p] = 0.0
    heapq.heapify(queue)
    while queue:
        d, p = heapq.heappop(queue)
        if d > far[p]:
            continue
        for q, length in around[p].items():
            if d + length < far[q]:
                far[q] = d + length
                heapq.heappush(queue, (d + length, q))
    return far


def hidden(points, around, uvs, triangles, ids, count, green, size, keep=KEEP):
    """Which body triangles the red hides, for a cover whose green is
    `green` (a pixel array). A triangle whose middle pixel the green
    leaves out stays drawn, so the red is never lit where the green isn't
    (cloth beneath is hidden wherever the skin is: the crotch of the wool
    trousers, a closed crease there)."""
    y, x = pixel(uvs, size)
    under = green[y, x] > 127
    # A place is under the cloth only if every corner at it is.
    covered = np.ones(count, dtype=bool)
    np.logical_and.at(covered, ids, under)
    covered = creases_closed(around, covered)
    far = along_skin(around, count, ~covered)
    kept = np.zeros(len(points), dtype=bool)
    mirrored = np.abs(points) * [1, 0, 0] + points * [0, 1, 1]
    for place, reach in keep:
        kept |= np.linalg.norm(mirrored - place, axis=1) < reach
    my, mx = pixel(uvs[triangles].mean(axis=1), size)
    return (
        np.all(far[ids[triangles]] >= MARGIN, axis=1)
        & ~np.any(kept[triangles], axis=1)
        & (green[my, mx] > 127)
    )


def in_spots(points, triangles, spots):
    """Which triangles have a corner within one of `spots` (each a place,
    also mirrored across the middle, and a reach)."""
    near = np.zeros(len(triangles), dtype=bool)
    for (x, y, z), reach in spots:
        for place in ((x, y, z), (-x, y, z)):
            close = np.linalg.norm(points - np.asarray(place), axis=1) < reach
            near |= close[triangles].any(axis=1)
    return near


def drawn_in(red, uvs, triangles, draw, size):
    """A garment's own `red` with the triangles `draw` drawn: each cleared
    over its texture coordinates, and every other triangle's middle pixel
    left as it read."""
    from PIL import Image, ImageDraw
    width, height = size
    y, x = pixel(uvs[triangles].mean(axis=1), size)
    was = red[y, x].copy()
    image = Image.new("L", size, 0)
    paint = ImageDraw.Draw(image)
    for triangle in triangles[draw]:
        paint.polygon([(u * width, v * height) for u, v in uvs[triangle]], fill=255)
    out = np.where(np.array(image) > 0, 0, red).astype(red.dtype)
    keep = ~draw
    out[y[keep], x[keep]] = was[keep]
    out[y[draw], x[draw]] = 0
    return out


def red_of(uvs, triangles, hide, size, green):
    """The red channel hiding the triangles `hide`: each painted over its
    texture coordinates, and each triangle's middle pixel (what the engine
    reads) set to whether it hides, where a neighbour's paint reached it;
    lit only where `green` is."""
    from PIL import Image, ImageDraw
    width, height = size
    image = Image.new("L", size, 0)
    draw = ImageDraw.Draw(image)
    for triangle in triangles[hide]:
        draw.polygon([(u * width, v * height) for u, v in uvs[triangle]], fill=255)
    red = np.array(image)
    y, x = pixel(uvs[triangles].mean(axis=1), size)
    # Where two triangles, one hidden and one not, read one pixel, it hides
    # (as `refine_covers.py`): a speck of skin left out under the cloth.
    want = np.zeros_like(red)
    np.maximum.at(want, (y, x), np.where(hide, 255, 0).astype(red.dtype))
    red[y, x] = want[y, x]
    return np.where(green > 127, red, 0).astype(red.dtype)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="change nothing; fail if a cover map is out of date")
    args = parser.parse_args()
    from PIL import Image
    points, uvs, triangles = body(os.path.join(args.folder, PARTS))
    ids, count = welded(points)
    around = edges(points, triangles, ids, count)
    stale = []
    for item in ITEMS:
        path = os.path.join(args.folder, item)
        pixels = np.array(Image.open(path).convert("RGB"))
        size = (pixels.shape[1], pixels.shape[0])
        keep = KEEP + KEEP_IN.get(item, ())
        hide = hidden(points, around, uvs, triangles, ids, count, pixels[..., 1], size, keep)
        red = red_of(uvs, triangles, hide, size, pixels[..., 1])
        if np.array_equal(red, pixels[..., 0]):
            print(f"{item}: {int(hide.sum())} triangles hidden, up to date")
            continue
        if args.check:
            stale.append(item)
            continue
        pixels[..., 0] = red
        Image.fromarray(pixels).save(path, optimize=True)
        print(f"{item}: {int(hide.sum())} triangles hidden")
    for item, spots in DRAWN_IN.items():
        path = os.path.join(args.folder, item)
        pixels = np.array(Image.open(path).convert("RGB"))
        size = (pixels.shape[1], pixels.shape[0])
        red = drawn_in(pixels[..., 0], uvs, triangles, in_spots(points, triangles, spots), size)
        if np.array_equal(red, pixels[..., 0]):
            print(f"{item}: spots drawn, up to date")
            continue
        if args.check:
            stale.append(item)
            continue
        pixels[..., 0] = red
        Image.fromarray(pixels).save(path, optimize=True)
        print(f"{item}: spots drawn")
    if stale:
        raise SystemExit("out of date (run skin_cover.py): " + ", ".join(stale))


if __name__ == "__main__":
    main()
