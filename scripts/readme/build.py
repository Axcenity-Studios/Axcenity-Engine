#!/usr/bin/env python3
"""Builds the README's pictures in `assets/readme/` from real engine captures.

    python3 scripts/readme/build.py <captures folder> [--only name,name]

The captures are what `crates/editor/src/app/readme_shots.rs` saves from
`scripts/readme/plan.json` on a desktop GPU (the editor with a real project
open, and that project's game, ray traced), plus the editor pictures the
guides already have (`guides/images/`). Each picture here is a page drawn in
the Axcenity Hub's look (its colour tokens, type and panel language: see
README.md) around those captures, rendered by headless Chrome at twice its
size and saved as WebP (PNG for the small buttons). Pictures with chrome of
their own come in a dark and a light version, for the README's <picture>
elements; the captures themselves are never retouched.

Needs Python 3.10+, Pillow (with WebP) and Google Chrome or Chromium.
"""

from __future__ import annotations

import argparse
import base64
import io
import json
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
FONTS = ROOT / "assets" / "fonts"
BRAND = ROOT / "assets" / "branding"
GUIDES = ROOT / "guides" / "images"
OUT = ROOT / "assets" / "readme"
# The engine's version, as the Hub's badge shows it.
VERSION = "v0.3.0-alpha.1"
SCALE = 2  # rendered at twice the CSS size, for sharp text on 2x screens

# The Hub's colour tokens (Axcenity-Hub styles/source.css): the editor's dark
# theme, and the Toolbox's light storm grey. Chrome is monochrome; the one
# accent is the editor's selection blue (darker in light, for contrast).
TOKENS = {
    "dark": {
        "app": "#171717", "panel": "#1E1E1E", "surface": "#242424", "elevated": "#292929",
        "inset": "#191919", "line": "#303030", "line-strong": "#424242", "fg": "#E8E8EA",
        "fg-strong": "#FAFAFA", "fg-secondary": "#A1A1AA", "fg-weak": "#8E8E96",
        "fg-muted": "#63636B", "accent": "#19A0FF", "on-accent": "#171717",
        "grid-dot": "rgba(255,255,255,0.05)",
    },
    "light": {
        "app": "#BEC0C2", "panel": "#CACCCE", "surface": "#D3D5D7", "elevated": "#DCDEE0",
        "inset": "#C4C6C8", "line": "#B5B7B9", "line-strong": "#9FA1A3", "fg": "#1F2022",
        "fg-strong": "#111214", "fg-secondary": "#3D3F43", "fg-weak": "#45474B",
        "fg-muted": "#6E7075", "accent": "#0B67B8", "on-accent": "#FFFFFF",
        "grid-dot": "rgba(24,24,27,0.08)",
    },
}
THEMES = ("dark", "light")

# The Hub's line icons (templates/partials/icon.html), 24-unit viewBox.
ICONS = {
    "build": '<path d="M12 2.5 19 6.5 12 10.5 5 6.5Z"/><path d="M5 6.5v8l7 4 7-4v-8M12 10.5v8"/><path d="M4 21.5h16"/>',
    "script": '<path d="M8 6 2.5 12 8 18"/><path d="M16 6l5.5 6-5.5 6"/><path d="M12 8v8"/>',
    "test": '<circle cx="12" cy="12" r="9"/><path d="M10 8.5 15.5 12 10 15.5Z"/>',
    "export": '<path d="M4 14v5a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-5"/><path d="M12 15V3.5M7.5 8 12 3.5 16.5 8"/>',
    "arrow": '<path d="M5 12h14M13 6l6 6-6 6"/>',
}


def icon(name: str, size: int = 22, width: float = 1.6) -> str:
    return (
        f'<svg width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" '
        f'stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round">{ICONS[name]}</svg>'
    )


def css(theme: str) -> str:
    tokens = "".join(f"--{k}:{v};" for k, v in TOKENS[theme].items())
    face = lambda family, file, weight: (  # noqa: E731
        f'@font-face{{font-family:"{family}";src:url("{(FONTS / file).as_uri()}");font-weight:{weight};}}'
    )
    return (
        face("Inter", "Inter-Regular.ttf", 400)
        + face("Inter", "Inter-Medium.ttf", 500)
        + face("Inter", "Inter-SemiBold.ttf", 600)
        + face("Inter", "Inter-Bold.ttf", 700)
        + face("JetBrains Mono", "JetBrainsMono-Regular.ttf", 400)
        + face("JetBrains Mono", "JetBrainsMono-Bold.ttf", 700)
        + face("Plus Jakarta Sans", "PlusJakartaSans-Bold.ttf", 700)
        + f":root{{{tokens}}}"
        + """
*{box-sizing:border-box;margin:0;padding:0}
html,body{background:transparent;font-family:"Inter",sans-serif;color:var(--fg);
  -webkit-font-smoothing:antialiased;overflow:hidden}
.display{font-family:"Plus Jakarta Sans";font-weight:700;letter-spacing:-0.035em;line-height:0.98}
.headline{font-family:"Plus Jakarta Sans";font-weight:700;letter-spacing:-0.025em;line-height:1.1}
.micro{font-family:"JetBrains Mono";font-size:10.5px;letter-spacing:0.14em;text-transform:uppercase}
.panel{background:var(--panel);box-shadow:inset 0 0 0 1px var(--line);border-radius:8px}
.grid-bg{background-image:radial-gradient(var(--grid-dot) 1px,transparent 1px);background-size:24px 24px}
.shot{display:block;width:100%;object-fit:cover;border-radius:5px;box-shadow:0 0 0 1px var(--line)}
.cap{position:absolute;left:8px;bottom:8px;padding:3px 7px;border-radius:3px;color:var(--fg-secondary);
  background:var(--app);box-shadow:inset 0 0 0 1px var(--line);font-size:9px}
.badge{display:inline-flex;align-items:center;gap:8px;padding:6px 10px;border-radius:4px;
  box-shadow:inset 0 0 0 1px var(--line-strong);color:var(--fg-secondary);background:var(--app)}
.dot{width:8px;height:8px;border-radius:50%;background:var(--accent)}
.link{display:inline-flex;align-items:center;gap:6px;color:var(--accent);font-weight:600;font-size:13px}
"""
    )


def data_uri(image: Image.Image, quality: int = 90) -> str:
    """`image` as an inline JPEG, so pages need no files beside them."""
    buffer = io.BytesIO()
    image.convert("RGB").save(buffer, "JPEG", quality=quality)
    return "data:image/jpeg;base64," + base64.b64encode(buffer.getvalue()).decode()


def logo(file: str) -> str:
    return "data:image/png;base64," + base64.b64encode((BRAND / file).read_bytes()).decode()


def crop(image: Image.Image, box: tuple[float, float, float, float] | None) -> Image.Image:
    """The part of `image` inside `box`, given as fractions of its width and
    height (left, top, right, bottom); all of it for `None`."""
    if box is None:
        return image
    w, h = image.size
    return image.crop((round(box[0] * w), round(box[1] * h), round(box[2] * w), round(box[3] * h)))


def fit(image: Image.Image, width: int, height: int, focus=(0.5, 0.5)) -> Image.Image:
    """`image` cropped to `width`:`height` around `focus` and scaled to
    `width` × `height` pixels (Lanczos)."""
    ratio = width / height
    w, h = image.size
    if w / h > ratio:
        crop_w, crop_h = round(h * ratio), h
    else:
        crop_w, crop_h = w, round(w / ratio)
    left = min(max(round(w * focus[0] - crop_w / 2), 0), w - crop_w)
    top = min(max(round(h * focus[1] - crop_h / 2), 0), h - crop_h)
    return image.crop((left, top, left + crop_w, top + crop_h)).resize(
        (width, height), Image.LANCZOS
    )


def chrome() -> str:
    for name in ("google-chrome", "chromium", "chromium-browser", "chrome"):
        if path := shutil.which(name):
            return path
    sys.exit("needs Google Chrome or Chromium on the PATH")


def render(body: str, theme: str, size: tuple[int, int], extra_css: str = "") -> Image.Image:
    """`body` drawn at `size` CSS pixels (times SCALE) on a transparent page."""
    page = (
        f"<!doctype html><html><head><meta charset='utf-8'><style>{css(theme)}{extra_css}"
        f"</style></head><body>{body}</body></html>"
    )
    with tempfile.TemporaryDirectory() as scratch:
        html = Path(scratch) / "page.html"
        png = Path(scratch) / "page.png"
        html.write_text(page, encoding="utf-8")
        subprocess.run(
            [
                chrome(), "--headless=new", "--disable-gpu", "--hide-scrollbars",
                "--allow-file-access-from-files", "--default-background-color=00000000",
                f"--force-device-scale-factor={SCALE}", f"--window-size={size[0]},{size[1]}",
                "--virtual-time-budget=3000", f"--screenshot={png}", html.as_uri(),
            ],
            check=True, capture_output=True,
        )
        return Image.open(png).convert("RGBA").copy()


def save(image: Image.Image, name: str, quality: int = 84) -> None:
    path = OUT / name
    if name.endswith(".png"):
        image.save(path, optimize=True)
    else:
        image.save(path, "WEBP", quality=quality, method=6)
    print(f"{name}: {image.size[0]}×{image.size[1]}, {path.stat().st_size // 1024} KB")


# ---------- The pictures ----------


@dataclass(frozen=True)
class Captures:
    folder: Path

    def get(self, name: str) -> Image.Image:
        for path in (self.folder / name, GUIDES / name):
            if path.is_file():
                return Image.open(path).convert("RGB")
        sys.exit(f"missing capture {name} (in {self.folder} or guides/images)")

    def labels(self, name: str) -> dict:
        path = self.folder / name
        return json.loads(path.read_text()) if path.is_file() else {"labels": {}}


def hero(caps: Captures) -> None:
    """The banner: a ray traced frame of Desert Homestead behind the Hub's
    hero copy. Photo-led, so one version serves both colour schemes."""
    w, h = 880, 440
    still = data_uri(fit(caps.get("homestead-crane.png"), w * SCALE, h * SCALE, (0.5, 0.5)))
    body = f"""
<div style="position:relative;width:{w}px;height:{h}px;border-radius:12px;overflow:hidden;background:#171717">
  <img src="{still}" style="position:absolute;inset:0;width:100%;height:100%;object-fit:cover">
  <div style="position:absolute;inset:0;background:
    linear-gradient(90deg,rgba(23,23,23,.86) 0%,rgba(23,23,23,.55) 42%,rgba(23,23,23,0) 70%),
    linear-gradient(0deg,rgba(23,23,23,.9) 0%,rgba(23,23,23,0) 45%)"></div>
  <img src="{logo('wordmark-white.png')}" style="position:absolute;left:36px;top:30px;height:30px">
  <div style="position:absolute;left:36px;bottom:38px;width:560px">
    <p class="badge micro" style="--app:#171717;--line-strong:#424242;--fg-secondary:#A1A1AA;--accent:#19A0FF">
      <span class="dot"></span>{VERSION} · Free and open source</p>
    <h1 class="display" style="margin-top:18px;font-size:58px;color:#FAFAFA">Axcenity Engine.</h1>
    <p style="margin-top:14px;font-size:16px;line-height:1.5;color:#D4D4D8;max-width:470px">
      A free, open-source 3D game engine and editor written in Rust. Build worlds,
      script in Luau, ray trace in real time and ship to every desktop.</p>
  </div>
  <p class="micro cap" style="left:auto;right:14px;bottom:14px;--app:#171717;--line:#303030;--fg-secondary:#A1A1AA">
    Engine capture · Desert Homestead · ray traced</p>
</div>"""
    save(render(body, "dark", (w, h)), "hero.webp", 86)


BUTTONS = [
    ("download", "Download alpha", True),
    ("docs", "Documentation", False),
    ("start", "Get started", False),
    ("website", "Website", False),
    ("forums", "Forums", False),
    ("releases", "Releases", False),
]


def buttons(caps: Captures) -> None:
    """The row of links under the banner, as the Hub's buttons: the accent
    for the main one, an outlined quiet one for the rest."""
    for key, label, primary in BUTTONS:
        for theme in THEMES:
            style = (
                "background:var(--accent);color:var(--on-accent);border:1px solid var(--accent)"
                if primary
                else "background:var(--panel);color:var(--fg-strong);border:1px solid var(--line-strong)"
            )
            body = f"""<div style="padding:4px;display:inline-block">
<span id="b" style="display:inline-flex;align-items:center;gap:8px;height:38px;padding:0 16px;
  border-radius:6px;font-weight:600;font-size:14px;{style}">{label}</span></div>"""
            image = render(body, theme, (400, 60))
            save(image.crop(image.getbbox()), f"button-{key}-{theme}.png")


FEATURES = [
    ("renderer", "01", "Renderer", "Ray traced, in real time.",
     "Optional ray traced shadows, reflections, ambient occlusion and global illumination, "
     "over a raster pipeline that still runs on integrated graphics.",
     "street-canopy.png", None, "Engine capture · Overgrown Street · ray traced",
     "Ray tracing"),
    ("world", "02", "World", "Sculpt terrain. Scatter life.",
     "Shape hills with the Terrain Studio's brushes, paint materials, then scatter grass, "
     "plants and trees over thousands of acres.",
     "editor-terrain.png", (0.30, 0.13, 1.0, 0.82), "Engine capture · Terrain Studio",
     "Terrain"),
    ("logic", "03", "Logic", "Blocks or Luau. Same game.",
     "Snap blocks together and they become Luau, or write Luau yourself. Scripts run on the "
     "server, LocalScripts on each player.",
     "visual-scripting/blocks.webp", (0.0, 0.18, 0.62, 0.82), "Engine capture · Blocks view",
     "Blocks and Luau"),
    ("editor", "04", "Editor", "Your layout, every monitor.",
     "Scene, Explorer, Properties and Console are tabs in one docking area. Split them, float "
     "any panel onto another monitor, or reset the layout.",
     "editor-homestead.png", None, "Engine capture · the editor",
     "Editor interface"),
]


def features(caps: Captures) -> None:
    """The four pillars, two by two: each a panel with its label, title,
    a real capture and where to read more."""
    w, h = 436, 416
    for key, number, label, title, text, capture, box, caption, more in FEATURES:
        still = data_uri(fit(crop(caps.get(capture), box), 404 * SCALE, 227 * SCALE))
        for theme in THEMES:
            body = f"""
<div class="panel grid-bg" style="position:relative;width:{w}px;height:{h}px;padding:18px 16px 16px">
  <p class="micro" style="display:flex;gap:12px;color:var(--fg-weak)"><span>{number}</span><span>{label}</span></p>
  <h3 class="headline" style="margin-top:8px;font-size:25px;color:var(--fg-strong)">{title}</h3>
  <div style="position:relative;margin-top:12px">
    <img class="shot" src="{still}" style="height:227px">
    <p class="micro cap" style="font-size:8.5px">{caption}</p>
  </div>
  <p style="margin-top:12px;font-size:12.5px;line-height:1.5;color:var(--fg-secondary)">{text}</p>
  <p class="link" style="position:absolute;left:16px;bottom:16px">{more} {icon('arrow', 14, 2)}</p>
</div>"""
            save(render(body, theme, (w, h)), f"feature-{key}-{theme}.webp")


STEPS = [
    ("build", "01", "Build", "Parts, models and terrain in the 3D Scene.",
     "editor-homestead.png", (0.0, 0.0, 0.5, 0.5)),
    ("script", "02", "Script", "Luau or visual blocks, on the server and on each player.",
     "scripting/script-tab.webp", (0.0, 0.12, 0.5, 0.62)),
    ("test", "03", "Test", "Press Play (F5) to play your game inside the editor.",
     "editor-play.png", (0.2, 0.0, 0.78, 0.55)),
    ("export", "04", "Export", "Standalone games for Windows, macOS and Linux.",
     "homestead-porch.png", None),
]


def steps(caps: Captures) -> None:
    """The workflow strip, one card a step: the Hub's oversized outlined
    numeral and line icon, the step, and a capture of it."""
    w, h = 214, 268
    for key, number, title, text, capture, box in STEPS:
        # A close look at the part of the editor the step is about.
        still = data_uri(fit(crop(caps.get(capture), box), 188 * SCALE, 112 * SCALE))
        for theme in THEMES:
            body = f"""
<div class="panel" style="position:relative;width:{w}px;height:{h}px;padding:14px 13px">
  <div style="display:flex;align-items:center;gap:10px">
    <span class="display" style="font-size:58px;letter-spacing:-0.05em;color:var(--panel);
      -webkit-text-stroke:2px var(--fg-weak);paint-order:stroke fill;line-height:0.9">{number}</span>
    <span style="color:var(--fg-secondary)">{icon(key, 34, 1.3)}</span>
  </div>
  <h3 style="margin-top:10px;font-size:17px;font-weight:600;color:var(--fg-strong)">{title}</h3>
  <p style="margin-top:4px;font-size:12px;line-height:1.45;color:var(--fg-secondary);height:35px">{text}</p>
  <img class="shot" src="{still}" style="position:absolute;left:13px;bottom:13px;width:188px;height:112px">
</div>"""
            save(render(body, theme, (w, h)), f"step-{key}-{theme}.webp")


# The editor tour's numbered places: the label the shot recorded, the
# callout's offset from it (CSS px at the shot's size), and the number.
# Callouts: (number, label the shot found, which side of it, nudge in px).
# A callout sits beside its label so the label stays readable; labels near
# the picture's left edge get theirs on the right, in empty space.
TOUR = [
    ("1", "Ctrl+K", "right", (10, 0)),       # header: menus, search, window
    ("2", "Play", "left", (-30, 0)),         # ribbon: gap before Play
    ("3", "Scene View", "right", (125, 46)), # in the scene, beside the speed pill
    ("4", "Explorer", "left", (-6, 0)),
    ("5", "Properties", "left", (-6, 0)),
    ("6", "Assets", "right", (82, 0)),       # tab strip, after Profiler
]

def editor_tour(caps: Captures) -> None:
    """The real editor with numbered callouts on its parts (the README's
    legend says what each is), placed where the shot drew each panel's tab."""
    w = 880
    for theme in THEMES:
        name = "editor-homestead-light" if theme == "light" else "editor-homestead"
        shot = caps.get(f"{name}.png")
        places = caps.labels(f"{name}.json")
        sw, sh = places.get("size", shot.size)
        h = round(w * sh / sw)
        k = w / sw
        still = data_uri(shot.resize((w * SCALE, h * SCALE), Image.LANCZOS), 92)
        marks = ""
        for number, label, side, (dx, dy) in TOUR:
            rect = places["labels"].get(label)
            if not rect:
                print(f"  (no place for {label} in {name}.json)")
                continue
            x = rect[0] * k + dx - 18 if side == "left" else rect[2] * k + dx
            y = (rect[1] + rect[3]) / 2 * k + dy
            marks += f"""<span style="position:absolute;left:{x:.1f}px;top:{y - 9:.1f}px;width:18px;height:18px;
  border-radius:50%;background:var(--accent);color:var(--on-accent);font:700 11px/18px Inter;text-align:center;
  box-shadow:0 0 0 2px var(--app)">{number}</span>"""
        body = f"""
<div style="position:relative;width:{w}px;height:{h}px;border-radius:10px;overflow:hidden;
  box-shadow:inset 0 0 0 1px var(--line)">
  <img src="{still}" style="display:block;width:{w}px;height:{h}px">
  {marks}
</div>"""
        save(render(body, theme, (w, h)), f"editor-tour-{theme}.webp", 88)


# (capture, crop box as fractions or None). The homestead-hero frame is
# cropped above the tour's title, which the sequence draws lower left.
GALLERY = (
    ("homestead-truck", None),
    ("homestead-porch", None),
    ("homestead-hero", (0.28, 0.0, 1.0, 0.72)),
    ("street-high", None),
)


def gallery(caps: Captures) -> None:
    """Full frames from the two showcase scenes, for the gallery: plain
    captures, scaled down, nothing drawn on them."""
    for name, box in GALLERY:
        image = caps.get(f"{name}.png")
        if box:
            x0, y0, x1, y1 = box
            image = image.crop((round(x0 * image.width), round(y0 * image.height),
                                round(x1 * image.width), round(y1 * image.height)))
        image = image.resize((1280, round(1280 * image.height / image.width)), Image.LANCZOS)
        save(image, f"gallery-{name}.webp", 82)


def clip(caps: Captures) -> None:
    """A few seconds of the Desert Homestead tour as an animated WebP:
    frames the movie renderer drew, nothing added."""
    folder = caps.folder / "homestead-tour"
    frames = sorted(folder.glob("*.png"))
    if not frames:
        print("homestead-tour: no frames, skipped")
        return
    images = [Image.open(f).convert("RGB").resize((720, 405), Image.LANCZOS) for f in frames]
    path = OUT / "homestead-tour.webp"
    images[0].save(
        path, "WEBP", save_all=True, append_images=images[1:], duration=50, loop=0,
        quality=60, method=6,
    )
    print(f"homestead-tour.webp: {len(images)} frames, {path.stat().st_size // 1024} KB")


PICTURES = {
    "hero": hero,
    "buttons": buttons,
    "features": features,
    "steps": steps,
    "editor-tour": editor_tour,
    "gallery": gallery,
    "clip": clip,
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("captures", type=Path, help="the folder readme_shots.rs saved to")
    parser.add_argument("--only", default="", help="comma-separated: " + ", ".join(PICTURES))
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    only = [name for name in args.only.split(",") if name]
    caps = Captures(args.captures)
    for name, make in PICTURES.items():
        if not only or name in only:
            make(caps)


if __name__ == "__main__":
    main()
