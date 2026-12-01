"""Turns the guide_steps test's film folders into short videos.

    python3 guides/source/film.py <folder the test saved in> guides/videos [parts of names]

Each film-<guide>-<name>/ folder holds the settled pictures of one run and
film.json: what the mouse and keyboard did between them. This animates it:
the cursor glides to each button and clicks with a ripple, each new
picture fades in, keys and typing show as a caption, and each step's
buttons are circled for a moment. Needs Pillow and ffmpeg (with libx264);
writes <guide>/<name>.mp4 and a .webp poster beside it.
"""

import json
import math
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).parent))
from steps import GUIDES, RING, SHADOW, font  # noqa: E402

FPS = 30
# The cursor, as the arrow a desktop draws: tip at (0, 0).
ARROW = [(0, 0), (0, 21), (5, 16), (9, 25), (13, 23), (9, 15), (16, 15)]


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return 4 * t * t * t if t < 0.5 else 1 - (-2 * t + 2) ** 3 / 2


class Film:
    def __init__(self, path, size):
        self.size = size
        self.time = 0.0
        self.cursor = (size[0] * 0.5, size[1] * 0.72)
        self.pressed_at = -9.0
        self.ripples = []  # (x, y, start)
        self.chips = []  # (text, start, end)
        self.rings = None  # (rects, start, end)
        self.dragging = False
        self.ffmpeg = subprocess.Popen(
            ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
             "-s", f"{size[0]}x{size[1]}", "-r", str(FPS), "-i", "-",
             "-c:v", "libx264", "-preset", "slow", "-crf", "26", "-pix_fmt", "yuv420p",
             "-movflags", "+faststart", str(path)],
            stdin=subprocess.PIPE,
        )
        self.font = font(22)

    def frame(self, picture):
        image = picture.convert("RGBA")
        layer = Image.new("RGBA", self.size, (0, 0, 0, 0))
        draw = ImageDraw.Draw(layer)
        now = self.time
        if self.rings:
            rects, start, end = self.rings
            fade = min(ease((now - start) / 0.25), ease((end - now) / 0.25))
            if fade > 0:
                grow = (1 - ease((now - start) / 0.3)) * 10
                alpha = int(255 * fade)
                for x0, y0, x1, y1 in rects:
                    box = [x0 - 6 - grow, y0 - 5 - grow, x1 + 6 + grow, y1 + 5 + grow]
                    draw.rounded_rectangle([box[0] - 2, box[1] - 2, box[2] + 2, box[3] + 2], 9,
                                           outline=SHADOW + (alpha,), width=2)
                    draw.rounded_rectangle(box, 7, outline=RING + (alpha,), width=3)
        for x, y, start in self.ripples:
            t = (now - start) / 0.5
            if 0 <= t <= 1:
                r = 6 + 26 * ease(t)
                draw.ellipse([x - r, y - r, x + r, y + r], outline=RING + (int(230 * (1 - t)),), width=3)
        for text, start, end in self.chips:
            fade = min(ease((now - start) / 0.2), ease((end - now) / 0.2))
            if fade > 0:
                w = draw.textlength(text, font=self.font) + 36
                x0, y0 = (self.size[0] - w) / 2, self.size[1] - 92
                draw.rounded_rectangle([x0, y0, x0 + w, y0 + 44], 10, fill=(18, 18, 22, int(225 * fade)),
                                       outline=RING + (int(255 * fade),), width=2)
                draw.text((self.size[0] / 2, y0 + 22), text, fill=(255, 255, 255, int(255 * fade)),
                          font=self.font, anchor="mm")
        press = now - self.pressed_at
        scale = 1.25 * (0.86 if 0 <= press < 0.16 or self.dragging else 1.0)
        cx, cy = self.cursor
        arrow = [(cx + x * scale, cy + y * scale) for x, y in ARROW]
        draw.polygon([(x + 1.5, y + 2) for x, y in arrow], fill=(0, 0, 0, 90))
        draw.polygon(arrow, fill=(255, 255, 255, 255), outline=(0, 0, 0, 255), width=2)
        image.alpha_composite(layer)
        self.ffmpeg.stdin.write(image.convert("RGB").tobytes())
        self.time += 1 / FPS

    def hold(self, picture, seconds):
        for _ in range(max(1, round(seconds * FPS))):
            self.frame(picture)

    def fade(self, old, new, seconds):
        count = max(1, round(seconds * FPS))
        for i in range(1, count + 1):
            self.frame(Image.blend(old, new, ease(i / count)))

    def move_fade(self, old, new, to, seconds):
        """Moves the cursor to `to` while `new` fades in: one step of a drag."""
        (x0, y0), (x1, y1) = self.cursor, to
        count = max(1, round(seconds * FPS))
        for i in range(1, count + 1):
            t = i / count
            self.cursor = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
            self.frame(Image.blend(old, new, t))
        self.cursor = to

    def glide(self, picture, to):
        (x0, y0), (x1, y1) = self.cursor, to
        dist = math.hypot(x1 - x0, y1 - y0)
        if dist < 2:
            return
        seconds = min(max(0.35 + dist / 1800, 0.45), 1.0)
        count = round(seconds * FPS)
        # A slight arc, as a hand moves.
        bend = min(dist * 0.08, 40)
        for i in range(1, count + 1):
            t = ease(i / count)
            arc = math.sin(math.pi * t) * bend
            nx, ny = (-(y1 - y0) / dist, (x1 - x0) / dist)
            self.cursor = (x0 + (x1 - x0) * t + nx * arc, y0 + (y1 - y0) * t + ny * arc)
            self.frame(picture)
        self.cursor = to

    def close(self):
        self.ffmpeg.stdin.close()
        self.ffmpeg.wait()


def render(folder, target):
    events = json.loads((folder / "film.json").read_text())
    states = [e for e in events if "state" in e]
    first = Image.open(folder / states[0]["state"]).convert("RGB")
    film = Film(target, first.size)
    picture = first
    film.hold(picture, 0.8)
    after = None  # what led to the next state: a click, a key or typing
    drag_to = None
    for event in events[1:]:
        if "state" in event and drag_to:
            new = Image.open(folder / event["state"]).convert("RGB")
            film.move_fade(picture, new, drag_to, 0.14)
            picture, drag_to = new, None
        elif "state" in event:
            new = Image.open(folder / event["state"]).convert("RGB")
            if new.tobytes() != picture.tobytes():
                film.fade(picture, new, 0.22 if after == "click" else 0.32)
                picture = new
                film.hold(picture, 0.45)
            after = None
        elif "click" in event or "move" in event:
            x, y = event.get("click") or event.get("move")
            film.glide(picture, (x, y))
            if "click" in event:
                film.hold(picture, 0.12)
                film.pressed_at = film.time
                film.ripples.append((x, y, film.time))
                if event.get("right"):
                    film.chips.append(("Right-click", film.time, film.time + 0.9))
                elif event.get("double"):
                    film.chips.append(("Double-click", film.time, film.time + 0.9))
                film.hold(picture, 0.14)
                after = "click"
        elif "press" in event:
            film.hold(picture, 0.12)
            film.pressed_at = film.time
            film.ripples.append((*event["press"], film.time))
            film.dragging = True
            film.hold(picture, 0.2)
        elif "drag" in event:
            drag_to = tuple(event["drag"])
        elif "release" in event:
            film.dragging = False
            film.hold(picture, 0.15)
            after = "click"
        elif "key" in event:
            film.chips.append((event["key"], film.time, film.time + 1.0))
            film.hold(picture, 0.35)
            after = "key"
        elif "type" in event:
            film.chips.append((f"Type  {event['type']}", film.time, film.time + 1.2))
            film.hold(picture, 0.4)
            after = "type"
        elif "mark" in event and event["mark"]:
            film.rings = (event["mark"], film.time, film.time + 1.6)
            film.hold(picture, 1.6)
            film.rings = None
    film.hold(picture, 1.2)
    film.close()
    first.save(target.with_suffix(".webp"), "WEBP", quality=80, method=6)
    return film.time


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    only = sys.argv[3:]
    for folder in sorted(src.glob("film-*")):
        if not (folder / "film.json").exists():
            continue
        short, name = folder.name[len("film-"):].split("-", 1)
        if only and not any(part in folder.name for part in only):
            continue
        target = out / GUIDES[short] / f"{name}.mp4"
        target.parent.mkdir(parents=True, exist_ok=True)
        seconds = render(folder, target)
        print(folder.name, "->", target, f"{seconds:.1f} s", f"{target.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
