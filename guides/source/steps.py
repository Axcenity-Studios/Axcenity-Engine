"""Turns the guide_steps test's pictures into the guides' step close-ups.

    python3 guides/source/steps.py <folder the test saved in> guides/images [parts of names]

Each step-<guide>-<name>.png with a .json beside it (the rectangles to
circle) is cropped to the part of the window that matters, the rectangles
are circled (and numbered when there are several, in the order to click
them) and saved as images/<guide>/steps/<name>.webp.
"""

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

# The test's short names for the guides, and the guides' own.
GUIDES = {
    "scripting": "scripting",
    "blocks": "visual-scripting",
    "animation": "animation",
    "rigging": "rigging-and-ik",
    "states": "state-machines",
    "sequencer": "sequencer-and-film",
    "materials": "materials",
    "terrain": "terrain",
    "ui": "ui-designer",
    "character": "character-studio",
    "collaborate": "collaborate",
    "weathering": "weathering-and-breakage",
}

RING = (245, 165, 36)
SHADOW = (10, 10, 12)
FONTS = [
    "/usr/share/fonts/opentype/inter/Inter-Bold.otf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "C:/Windows/Fonts/segoeuib.ttf",
    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
]


def font(size):
    for path in FONTS:
        if Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default(size)


def crop_box(marks, size):
    """A 16:9 box around every mark, at least 880 wide, inside the picture."""
    width, height = size
    if not marks:
        return (0, 0, width, height)
    x0 = min(m[0] for m in marks) - 40
    y0 = min(m[1] for m in marks) - 40
    x1 = max(m[2] for m in marks) + 40
    y1 = max(m[3] for m in marks) + 40
    w = max(880, x1 - x0 + 120)
    h = w * 9 / 16
    if y1 - y0 + 80 > h:
        h = y1 - y0 + 80
        w = h * 16 / 9
    w, h = min(w, width), min(h, height)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    left = min(max(cx - w / 2, 0), width - w)
    top = min(max(cy - h / 2, 0), height - h)
    return tuple(round(v) for v in (left, top, left + w, top + h))


def draw_marks(image, marks, offset=(0, 0)):
    draw = ImageDraw.Draw(image)
    numbers = font(15)
    for index, (x0, y0, x1, y1) in enumerate(marks, 1):
        box = [x0 - offset[0] - 6, y0 - offset[1] - 5, x1 - offset[0] + 6, y1 - offset[1] + 5]
        draw.rounded_rectangle([box[0] - 2, box[1] - 2, box[2] + 2, box[3] + 2], 9, outline=SHADOW, width=2)
        draw.rounded_rectangle(box, 7, outline=RING, width=3)
        if len(marks) > 1:
            cx, cy = box[0] - 2, box[1] - 2
            if cx < 14:  # no room on the left: the badge goes just past the right
                cx = box[2] + 16
            cy = max(cy, 14)
            draw.ellipse([cx - 12, cy - 12, cx + 12, cy + 12], fill=RING, outline=SHADOW, width=2)
            draw.text((cx, cy), str(index), fill=SHADOW, font=numbers, anchor="mm")


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    only = sys.argv[3:]
    for png in sorted(src.glob("step-*.png")):
        if only and not any(part in png.name for part in only):
            continue
        short, name = png.stem[len("step-"):].split("-", 1)
        marks_file = png.with_suffix(".json")
        marks = json.loads(marks_file.read_text())["marks"] if marks_file.exists() else []
        image = Image.open(png).convert("RGB")
        box = crop_box(marks, image.size)
        image = image.crop(box)
        draw_marks(image, marks, box[:2])
        target = out / GUIDES[short] / "steps" / f"{name}.webp"
        target.parent.mkdir(parents=True, exist_ok=True)
        image.save(target, "WEBP", quality=82, method=6)
        print(png.name, "->", target, image.size)


if __name__ == "__main__":
    main()
