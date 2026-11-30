#!/usr/bin/env python3
"""Writes crates/ui/src/kit/themes.css, the UI kit's theme presets.

Each theme names its surfaces, text and eight tones; the hover, soft and
text-on-tone colours are worked out here so every theme gets readable
contrast. Run it after changing a theme:

    python scripts/ui-kit/themes.py
"""

from pathlib import Path

TONES = ["primary", "secondary", "accent", "neutral", "info", "success", "warning", "danger"]

# name, dark, surfaces (base-1 cards, base-2 insets, base-3 tracks), text,
# muted text, border, tones, body font, display font, radii (box, field,
# chip), border width, what it's like.
THEMES = [
    dict(name="Axcenity", dark=True, base=("#1f232b", "#171a21", "#2c313b"), text="#e9ecf2",
         muted="#9aa3b2", border="#353b47",
         tones=("#3b82f6", "#8b5cf6", "#22d3ee", "#3a414e", "#38bdf8", "#22c55e", "#f59e0b", "#ef4444"),
         font="Montserrat", display="Montserrat", radii=(12, 8, 999), border_width=1,
         about="Charcoal and blue, like the editor"),
    dict(name="Daylight", dark=False, base=("#ffffff", "#f3f4f7", "#e2e5eb"), text="#1c2230",
         muted="#5f6879", border="#d9dde5",
         tones=("#2563eb", "#7c3aed", "#0891b2", "#2b303b", "#0284c7", "#16a34a", "#d97706", "#dc2626"),
         font="Inter", display="Inter", radii=(14, 10, 999), border_width=1,
         about="Bright and clean, white cards on soft grey"),
    dict(name="Midnight", dark=True, base=("#151b30", "#0e1324", "#232b47"), text="#e1e7ff",
         muted="#8d97bd", border="#2b3456",
         tones=("#7c6cff", "#e879f9", "#2dd4bf", "#323b5e", "#60a5fa", "#34d399", "#fbbf24", "#fb7185"),
         font="Poppins", display="Poppins", radii=(16, 12, 999), border_width=1,
         about="Deep navy with violet and neon touches"),
    dict(name="Ember", dark=True, base=("#251b17", "#1a1210", "#3b2b24"), text="#f7e8e0",
         muted="#b39a8d", border="#47352d",
         tones=("#f97316", "#e11d48", "#facc15", "#4a3830", "#fb923c", "#84cc16", "#fbbf24", "#ef4444"),
         font="Oswald", display="Bebas Neue", radii=(6, 4, 4), border_width=1,
         about="Warm charcoal, fire orange, bold condensed type"),
    dict(name="Forest", dark=True, base=("#1b2520", "#131a17", "#2a3831"), text="#e4efe7",
         muted="#93a89a", border="#33443b",
         tones=("#3fbf73", "#a3c43a", "#e6b422", "#36463d", "#4fb3c9", "#4ade80", "#f2a93b", "#e5534b"),
         font="Inter", display="Poppins", radii=(14, 10, 999), border_width=1,
         about="Moss and pine greens with golden accents"),
    dict(name="Ocean", dark=True, base=("#0f2a33", "#0a1f26", "#1a3d48"), text="#ddf5fa",
         muted="#86aeb9", border="#214955",
         tones=("#06b6d4", "#3b82f6", "#f472b6", "#1f4753", "#38bdf8", "#2dd4bf", "#fbbf24", "#f87171"),
         font="Inter", display="Poppins", radii=(12, 8, 999), border_width=1,
         about="Deep teal water with coral highlights"),
    dict(name="Candy", dark=False, base=("#fff6fb", "#fde8f3", "#f6cfe5"), text="#4a1f3f",
         muted="#8e5a80", border="#f1c6de",
         tones=("#ec4899", "#a78bfa", "#2bc6a0", "#5b2f50", "#60a5fa", "#22c55e", "#f59e0b", "#f43f5e"),
         font="Poppins", display="Poppins", radii=(22, 999, 999), border_width=1,
         about="Pastel pinks, round and playful"),
    dict(name="Arcade", dark=True, base=("#12121f", "#08080f", "#22223a"), text="#f2f2ff",
         muted="#9a9ac8", border="#3a3a66",
         tones=("#ff2bd6", "#00e5ff", "#fff200", "#2c2c4a", "#00b3ff", "#39ff88", "#ffb000", "#ff3b3b"),
         font="Montserrat", display="Press Start 2P", radii=(0, 0, 0), border_width=2,
         about="Neon on black, square pixel corners"),
    dict(name="Parchment", dark=False, base=("#f6edd9", "#ecdfc2", "#dccaa5"), text="#3b2e20",
         muted="#7a6650", border="#cdb88f",
         tones=("#8b5a2b", "#5f7a33", "#b8860b", "#4a3b2b", "#3f7a8c", "#4f7f2f", "#c27c0e", "#a8322a"),
         font="Lora", display="Lora", radii=(6, 4, 999), border_width=1,
         about="Old paper and ink, for fantasy and story games"),
    dict(name="Terminal", dark=True, base=("#0d110d", "#070907", "#1a231a"), text="#b9f8bd",
         muted="#6fa275", border="#2a3a2b",
         tones=("#39ff6a", "#00c8ff", "#ffd23f", "#203020", "#00c8ff", "#39ff6a", "#ffd23f", "#ff4d4d"),
         font="JetBrains Mono", display="JetBrains Mono", radii=(2, 2, 2), border_width=1,
         about="Green phosphor on black, monospaced"),
    dict(name="Frost", dark=False, base=("#f5faff", "#e7f0fb", "#d0e1f4"), text="#16314f",
         muted="#56708f", border="#c8daee",
         tones=("#2b7fd8", "#14b8a6", "#818cf8", "#2a4261", "#0ea5e9", "#10b981", "#f59e0b", "#e11d48"),
         font="Poppins", display="Poppins", radii=(14, 10, 999), border_width=1,
         about="Icy blues and white, calm and airy"),
    dict(name="Royal", dark=True, base=("#20172f", "#170f23", "#33264b"), text="#f2eaff",
         muted="#a596c0", border="#3f3058",
         tones=("#a855f7", "#f5c542", "#ec4899", "#3b2d55", "#818cf8", "#34d399", "#f5c542", "#f43f5e"),
         font="Montserrat", display="Lora", radii=(12, 8, 999), border_width=1,
         about="Purple and gold, rich and regal"),
]


def rgb(hex_colour):
    h = hex_colour.lstrip("#")
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


def hex_of(c):
    return "#" + "".join(f"{max(0, min(255, round(v))):02x}" for v in c)


def mix(a, b, t):
    a, b = rgb(a), rgb(b)
    return hex_of(tuple(x + (y - x) * t for x, y in zip(a, b)))


def luminance(c):
    def channel(v):
        v /= 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4

    r, g, b = (channel(v) for v in rgb(c))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a, b):
    la, lb = sorted((luminance(a), luminance(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def rgba(c, alpha):
    r, g, b = rgb(c)
    return f"rgba({r}, {g}, {b}, {alpha})"


def text_on(colour, dark_text, light_text):
    """White on `colour` when it reads well enough for bold button text
    (WCAG's 3:1 for large text), else dark."""
    return light_text if contrast(colour, light_text) >= 3.0 else dark_text


def theme_css(t):
    dark = t["dark"]
    base1, base2, base3 = t["base"]
    lines = []
    put = lines.append
    slug = t["name"].lower().replace(" ", "-")
    put(f"/* {t['name']}: {t['about']}. */")
    put(f".theme-{slug} {{")
    put(f"    --ax-theme: {t['name']};")
    put(f"    --ax-font: \"{t['font']}\";")
    put(f"    --ax-font-display: \"{t['display']}\";")
    put(f"    --ax-base-1: {base1};")
    put(f"    --ax-base-2: {base2};")
    put(f"    --ax-base-3: {base3};")
    put(f"    --ax-text: {t['text']};")
    put(f"    --ax-muted: {t['muted']};")
    put(f"    --ax-border: {t['border']};")
    put(f"    --ax-glass: {rgba(base1, 0.72)};")
    put(f"    --ax-backdrop: {'rgba(0, 0, 0, 0.6)' if dark else 'rgba(15, 20, 30, 0.45)'};")
    shadow = "rgba(0, 0, 0, 0.45)" if dark else "rgba(20, 30, 50, 0.14)"
    put(f"    --ax-shadow: 0px 2px 8px {shadow};")
    put(f"    --ax-shadow-lg: 0px 12px 32px {shadow};")
    box, field, chip = t["radii"]
    put(f"    --ax-radius-box: {box}px;")
    put(f"    --ax-radius-field: {field}px;")
    put(f"    --ax-radius-chip: {chip}px;")
    put(f"    --ax-border-width: {t['border_width']}px;")
    put(f"    --ax-focus: {rgba(t['tones'][0], 0.55)};")
    dark_text, light_text = "#111318", "#ffffff"
    for tone, colour in zip(TONES, t["tones"]):
        hover = mix(colour, "#ffffff" if dark else "#000000", 0.14)
        on = text_on(colour, dark_text, light_text)
        if tone == "neutral":
            ink = t["text"]
        else:
            ink = colour
            # Text in the tone's colour must read on a card.
            step = 0
            while contrast(ink, base1) < 3.0 and step < 10:
                ink = mix(ink, t["text"], 0.15)
                step += 1
        soft_alpha, soft_hover_alpha = (0.18, 0.3) if dark else (0.13, 0.22)
        put(f"    --ax-{tone}: {colour};")
        put(f"    --ax-{tone}-hover: {hover};")
        put(f"    --ax-{tone}-soft: {rgba(colour, soft_alpha)};")
        put(f"    --ax-{tone}-soft-hover: {rgba(colour, soft_hover_alpha)};")
        put(f"    --ax-{tone}-text: {on};")
        put(f"    --ax-{tone}-ink: {ink};")
    put("}")
    return "\n".join(lines)


def main():
    out = Path(__file__).resolve().parents[2] / "crates" / "ui" / "src" / "kit" / "themes.css"
    parts = [
        "/* The UI kit's theme presets. Written by scripts/ui-kit/themes.py:",
        "   change the themes there and run it again. */",
        "",
        "/* Any element with a Theme matches `.themed`, then its own",
        "   `.theme-<name>`: the first theme is everyone's starting point, so a",
        "   project's own theme only needs the variables it changes. */",
    ]
    first = theme_css(THEMES[0]).split("\n", 2)[2]
    tone = "".join(
        f"    --tone{suffix}: var(--ax-primary{suffix});\n"
        for suffix in ("", "-hover", "-soft", "-soft-hover", "-text", "-ink")
    )
    parts.append(".themed {\n    --ax-kit: on;\n" + tone + first)
    for theme in THEMES:
        parts.append("")
        parts.append(theme_css(theme))
    out.write_text("\n".join(parts) + "\n")
    names = ", ".join(f'("{t["name"]}", "{t["about"]}")' for t in THEMES)
    print(f"wrote {out}\nTHEMES: {names}")


if __name__ == "__main__":
    main()
