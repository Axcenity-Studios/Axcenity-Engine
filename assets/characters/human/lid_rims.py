"""Evens the red-brown rim painted round each eye in the human base's skins.

MakeHuman's skins are photographs laid onto the base mesh, eyes and all:
round each eye's slit they paint the photographed person's lid margins,
lash line and inner lids, redder and darker than the skin round them
(the young Caucasian female's by R/G 1.6 against 1.22, about half as
light). Our lids open wider than the photographs' and their edges and
corners show that paint: in the engine (2026-12-25 capture) it read as
an orange-red rim along the lid edge and at the outer corners, on every
face and worst on the female skins.

`evened` takes the paint within `NEAR` of each eye's slit (the line from
its inner to its outer corner on the base's texture coordinates, which
every MakeHuman skin shares) to the colour of the skin in a ring round
it (`RING`), keeping `DARK_KEPT` of its darkness (as a power of its
lightness over the ring's) so the lash line stays a soft shadow, and
fades back to the photograph by `FAR`. The bodysuit skins paint eye
make-up there as part of the costume and are left as they are.

`skins.write` calls `evened` on every skin it writes; run on a skin once,
it evens the rim, and a second run changes little. Plain numpy and Pillow.
"""

import numpy as np
from PIL import Image

#: Each eye's inner and outer corners on the base's texture (u, v as a
#: share of the image, v down), from the body mesh's lid-edge vertices.
EYES = (((0.8383, 0.4965), (0.8347, 0.4697)), ((0.8383, 0.5372), (0.8361, 0.5651)))
#: Evened fully within `NEAR` of the slit, not at all past `FAR` (a
#: share of the image's width): the photographs' redness falls to the
#: skin's by 0.0125.
NEAR, FAR = 0.004, 0.013
#: The skin round the eye whose colour the rim takes.
RING = (0.017, 0.027)
#: The power of the rim's lightness over the ring's that stays.
DARK_KEPT = 0.4
#: Skins whose painting round the eyes is part of a costume.
LEFT_AS_PAINTED = ("_special_suit",)
LUMA = np.array([0.2126, 0.7152, 0.0722], np.float32)


def slit_distance(size, inner, outer, box):
    """Each pixel's distance in `box` (x0, y0, x1, y1) from the line
    between `inner` and `outer`, as a share of the image."""
    x0, y0, x1, y1 = box
    ys, xs = np.mgrid[y0:y1, x0:x1]
    point = np.stack([(xs + 0.5) / size, (ys + 0.5) / size], -1)
    a, b = np.array(inner), np.array(outer)
    along = np.clip(((point - a) @ (b - a)) / ((b - a) @ (b - a)), 0.0, 1.0)
    return np.linalg.norm(point - (a + along[..., None] * (b - a)), axis=-1)


def evened(image, name=""):
    """`image` (a skin, RGB) with the rim round its eyes evened, or as it
    was for a skin `name` that paints make-up there."""
    if any(mark in name for mark in LEFT_AS_PAINTED):
        return image.convert("RGB")
    pixels = np.asarray(image.convert("RGB")).astype(np.float32)
    size = pixels.shape[0]
    reach = RING[1] + 0.005
    for inner, outer in EYES:
        box = (int((min(inner[0], outer[0]) - reach) * size), int((min(inner[1], outer[1]) - reach) * size),
               int((max(inner[0], outer[0]) + reach) * size), int((max(inner[1], outer[1]) + reach) * size))
        x0, y0, x1, y1 = box
        patch = pixels[y0:y1, x0:x1]
        away = slit_distance(size, inner, outer, box)
        ring = np.median(patch[(away > RING[0]) & (away < RING[1])], axis=0)
        light = patch @ LUMA / (ring @ LUMA)
        wanted = ring * (np.clip(light, 0.05, 1.5) ** DARK_KEPT)[..., None]
        share = np.clip((FAR - away) / (FAR - NEAR), 0.0, 1.0)
        share = share * share * (3 - 2 * share)
        pixels[y0:y1, x0:x1] = patch + (wanted - patch) * share[..., None]
    return Image.fromarray(np.clip(pixels, 0, 255).astype(np.uint8))
