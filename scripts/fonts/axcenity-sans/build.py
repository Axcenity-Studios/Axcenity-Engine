"""Build Axcenity Sans from Inter's variable fonts.

    pip install -r requirements.txt
    python build.py            # writes assets/fonts/axcenity-sans/

Inter (SIL OFL 1.1, no Reserved Font Name) is downloaded once, checked
against a pinned SHA-256 and cached in .cache/. Its six masters (optical
size 14 and 32, weight 100, 400 and 900) are instanced, edited point by
point the same way in each, and built back into a variable font, so the
weight and optical-size axes keep working. Static TTF, OTF and WOFF2 files
are cut from that. The build is reproducible: the same inputs give the same
bytes (SOURCE_DATE_EPOCH pins the timestamps).
"""
import copy
import hashlib
import io
import math
import os
import sys
import urllib.request
import zipfile
from pathlib import Path

os.environ.setdefault("SOURCE_DATE_EPOCH", "1796083200")  # 2026-12-01, keeps head dates fixed

from fontTools import subset, varLib
from fontTools.designspaceLib import AxisDescriptor, DesignSpaceDocument, InstanceDescriptor, SourceDescriptor
from fontTools.fontBuilder import FontBuilder
from fontTools.otlLib.builder import buildStatTable
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

import outlines as ol

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
OUT = REPO / "assets" / "fonts" / "axcenity-sans"
CACHE = HERE / ".cache"

INTER_URL = "https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip"
INTER_SHA256 = "9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e"

FAMILY, PS = "Axcenity Sans", "AxcenitySans"
VERSION = "1.000"
COPYRIGHT = ("Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter). "
             "Copyright 2026 The Axcenity Sans Project Authors.")
LICENSE = ("This Font Software is licensed under the SIL Open Font License, Version 1.1. "
           "This license is available with a FAQ at: https://openfontlicense.org")
DESIGNER = "Rasmus Andersson (Inter); Axcenity Studios (Axcenity Sans)"

WEIGHTS = [(100, "Thin"), (200, "ExtraLight"), (300, "Light"), (400, "Regular"), (500, "Medium"),
           (600, "SemiBold"), (700, "Bold"), (800, "ExtraBold"), (900, "Black")]
MASTERS = [(o, w) for o in (14, 32) for w in (100, 400, 900)]
DEFAULT = (14, 400)
STATIC_TEXT = [300, 400, 500, 600, 700, 800]
STATIC_DISPLAY = [400, 500, 600, 700, 800]

# The design ------------------------------------------------------------
# The Axcenity cut: stem tops rise to the right at 30 degrees, like the mark.
CUT_SLOPE = math.tan(math.radians(30))
CUT_LOWER = ["b", "d", "h", "k", "l", "dotlessi", "uni0237", "m", "n", "p", "r", "u", "q", "g"]
CUT_CAPS = ["A"]  # the mark's clipped apex; other capitals stay square
# Upright: the logo's single-storey a becomes the default (cv11 gives the
# two-storey a back). Italic's default a is single-storey already.
ROMAN = dict(src="InterVariable.ttf", ps=PS, style_suffix="", freeze=["cv11"], a="a.1")
ITALIC = dict(src="InterVariable-Italic.ttf", ps=PS, style_suffix="Italic", freeze=[], a="a")


# Inter ------------------------------------------------------------------

def inter(name):
    CACHE.mkdir(exist_ok=True)
    z = CACHE / "Inter-4.1.zip"
    if not z.exists():
        print("downloading", INTER_URL)
        with urllib.request.urlopen(INTER_URL) as r:
            z.write_bytes(r.read())
    digest = hashlib.sha256(z.read_bytes()).hexdigest()
    if digest != INTER_SHA256:
        sys.exit(f"{z} has SHA-256 {digest}, expected {INTER_SHA256}: delete it and retry")
    with zipfile.ZipFile(z) as zf:
        return TTFont(io.BytesIO(zf.read(name)))


# Masters and edits --------------------------------------------------------

def freeze(font, tags):
    """Make a character variant the default by pointing the cmap at it, and
    turn the feature around so it gives the original glyph back."""
    gsub = font["GSUB"].table
    mapping = {}
    for fr in gsub.FeatureList.FeatureRecord:
        if fr.FeatureTag in tags:
            for li in fr.Feature.LookupListIndex:
                for st in gsub.LookupList.Lookup[li].SubTable:
                    mapping.update(st.mapping)
                    st.mapping = {v: k for k, v in st.mapping.items() if k != "uni0430"}
    for t in font["cmap"].tables:
        if t.isUnicode():
            for cp, g in list(t.cmap.items()):
                if g in mapping:
                    t.cmap[cp] = mapping[g]


def slant(font):
    return math.tan(math.radians(-font["post"].italicAngle))


def plan(font, style):
    """Decide every edit once, on the default master: {glyph: [(op, contour, arg)]}."""
    glyf, os2 = font["glyf"], font["OS/2"]
    l = ol.contours(glyf["l"])[0]
    asc = ol.bbox(l)[3]
    stem = ol.top_edge_width(l, asc)
    edits = {}
    for g in CUT_LOWER + [style["a"]]:
        for ci, c in enumerate(ol.contours(glyf[g])):
            for pi in ol.find_top_edges(c, [asc, os2.sxHeight], stem * 1.35):
                edits.setdefault(g, []).append(("cut", ci, pi))
    for g in CUT_CAPS:
        for ci, c in enumerate(ol.contours(glyf[g])):
            for pi in ol.find_top_edges(c, [ol.bbox(c)[3]], stem * 2.5):
                edits.setdefault(g, []).append(("cut", ci, pi))
    s = slant(font)
    for g in font.getGlyphOrder():
        gl = glyf[g]
        if gl.isComposite() or gl.numberOfContours <= 0:
            continue
        cs = ol.contours(gl)
        if s:  # judge dots upright
            cs = [[(x - (y - (ol.bbox(c)[1] + ol.bbox(c)[3]) / 2) * s, y, on) for x, y, on in c] for c in cs]
        for ci, c in enumerate(cs):
            if ol.is_dot(c, cs[:ci] + cs[ci + 1:], stem * 0.85, stem * 1.9):
                edits.setdefault(g, []).append(("dot", ci, None))
    edits["quoteright"] = [("comma", 0, False)]
    edits["quoteleft"] = [("comma", 0, True)]
    return edits


def apply(font, edits):
    glyf = font["glyf"]
    s = slant(font)
    p = ol.contours(glyf["period"])[0]
    dot = ol.bbox(p)[3] - ol.bbox(p)[1]
    for g, ops in edits.items():
        cs = ol.contours(glyf[g])
        for op, ci, arg in ops:
            if op == "cut":
                cs[ci] = ol.shear_top(cs[ci], arg, CUT_SLOPE)
            elif op == "dot":
                cs[ci] = ol.octagon(cs[ci], slant=s)
            elif op == "comma":
                cs[ci] = ol.comma(cs[ci], dot, flip=arg, slant=s)
        ol.set_contours(glyf[g], cs)


def variable(style):
    vf = inter(style["src"])
    avar = vf["avar"].segments["wght"]
    masters = {m: instancer.instantiateVariableFont(copy.deepcopy(vf), {"opsz": m[0], "wght": m[1]}) for m in MASTERS}
    for f in masters.values():
        freeze(f, style["freeze"])
    edits = plan(masters[DEFAULT], style)
    print(f"{style['src']}: {len(edits)} glyphs edited")
    for f in masters.values():
        apply(f, edits)

    ds = DesignSpaceDocument()
    user = lambda k: 400 + 300 * k if k <= 0 else 400 + 500 * k  # normalized -> user weight
    for tag, name, lo, de, hi in [("opsz", "Optical size", 14, 14, 32), ("wght", "Weight", 100, 400, 900)]:
        a = AxisDescriptor()
        a.tag, a.name, a.minimum, a.default, a.maximum = tag, name, lo, de, hi
        if tag == "wght":
            a.map = sorted({(round(user(k)), round(user(v), 2)) for k, v in avar.items()})
        ds.addAxis(a)
    for (o, w), f in masters.items():
        src = SourceDescriptor()
        src.font, src.location, src.filename = f, {"Optical size": o, "Weight": w}, f"master-{o}-{w}.ttf"
        ds.addSource(src)
    it = style["style_suffix"]
    for o in (14, 32):
        for w, n in WEIGHTS:
            parts = (["Display"] if o == 32 else []) + ([] if n == "Regular" else [n]) + ([it] if it else [])
            inst = InstanceDescriptor()
            inst.familyName, inst.styleName = FAMILY, " ".join(parts) or "Regular"
            inst.userLocation = {"Optical size": o, "Weight": w}
            ds.addInstance(inst)
    font, _, _ = varLib.build(ds, exclude=["STAT"])
    return font


# Names, STAT and files -------------------------------------------------------

def set_names(font, family, style, typo_family=None, typo_style=None, ps=None):
    name = font["name"]
    keep = set()
    if "fvar" in font:
        keep |= {a.axisNameID for a in font["fvar"].axes}
        keep |= {i.subfamilyNameID for i in font["fvar"].instances}
        keep |= {i.postscriptNameID for i in font["fvar"].instances if i.postscriptNameID != 0xFFFF}
    if "STAT" in font:
        st = font["STAT"].table
        keep |= {a.AxisNameID for a in st.DesignAxisRecord.Axis}
        keep |= {v.ValueNameID for v in (st.AxisValueArray.AxisValue if st.AxisValueArray else [])}
        keep.add(st.ElidedFallbackNameID)
    keep |= feature_name_ids(font)
    name.names = [n for n in name.names if n.nameID in keep]  # drops Inter's names and trademark
    tf, ts = typo_family or family, typo_style or style
    full = tf if ts == "Regular" else f"{tf} {ts}"
    rec = {0: COPYRIGHT, 1: family, 2: style, 3: f"{VERSION};AXCN;{ps}", 4: full, 5: f"Version {VERSION}",
           6: ps, 8: "Axcenity Studios", 9: DESIGNER, 13: LICENSE, 14: "https://openfontlicense.org"}
    if typo_family:
        rec[16], rec[17] = typo_family, typo_style
    for i, v in rec.items():
        name.setName(v, i, 3, 1, 0x409)


def feature_name_ids(font):
    """Name IDs that label stylistic sets and character variants in apps."""
    ids = set()
    for fr in font["GSUB"].table.FeatureList.FeatureRecord:
        p = fr.Feature.FeatureParams
        if p is None:
            continue
        for k, v in vars(p).items():
            if k.endswith("NameID") and v:
                ids.add(v)
        if getattr(p, "FirstParamUILabelNameID", 0):
            ids |= set(range(p.FirstParamUILabelNameID, p.FirstParamUILabelNameID + p.NumNamedParameters))
    return ids


def relabel_cv11(font):
    """cv11 now gives the two-storey a: say so in the app's feature list."""
    for fr in font["GSUB"].table.FeatureList.FeatureRecord:
        if fr.FeatureTag == "cv11" and fr.Feature.FeatureParams is not None:
            font["name"].setName("Two-storey a", fr.Feature.FeatureParams.FeatUILabelNameID, 3, 1, 0x409)


def stat_static(font, w, opsz, italic):
    buildStatTable(font, [
        dict(tag="wght", name="Weight", values=[dict(value=w, name=dict(WEIGHTS)[w], flags=2 if w == 400 else 0)]),
        dict(tag="opsz", name="Optical size", values=[dict(value=opsz, name="Text" if opsz == 14 else "Display",
                                                            flags=2 if opsz == 14 else 0)]),
        dict(tag="ital", name="Italic", values=[dict(value=1, name="Italic")] if italic else
             [dict(value=0, name="Roman", flags=2, linkedValue=1)]),
    ], elidedFallbackName="Regular")


def stat(font, italic):
    buildStatTable(font, [
        dict(tag="wght", name="Weight", values=[dict(value=v, name=n, flags=2 if v == 400 else 0) for v, n in WEIGHTS]),
        dict(tag="opsz", name="Optical size", values=[dict(value=14, name="Text", flags=2), dict(value=32, name="Display")]),
        dict(tag="ital", name="Italic", values=[dict(value=1, name="Italic")] if italic else
             [dict(value=0, name="Roman", flags=2, linkedValue=1)]),
    ], elidedFallbackName="Regular")


def drop_private_use(font):
    """The editor's Phosphor icons use the private-use range: leave it to them."""
    opts = subset.Options()
    opts.layout_features = ["*"]
    opts.name_IDs = ["*"]
    opts.name_languages = ["*"]
    opts.glyph_names = True
    opts.notdef_outline = True
    opts.hinting = True
    opts.drop_tables = []
    s = subset.Subsetter(opts)
    s.populate(unicodes=[cp for cp in font.getBestCmap() if not 0xE000 <= cp <= 0xF8FF])
    s.subset(font)


def to_otf(ttf, path):
    """The same outlines as cubic CFF, for apps that prefer .otf."""
    from cffsubr import subroutinize
    gs, order = ttf.getGlyphSet(), ttf.getGlyphOrder()
    charstrings = {}
    for g in order:
        pen = T2CharStringPen(ttf["hmtx"][g][0], gs)
        gs[g].draw(pen)
        charstrings[g] = pen.getCharString()
    names = {r.nameID: str(r) for r in ttf["name"].names if r.platformID == 3}
    fb = FontBuilder(ttf["head"].unitsPerEm, isTTF=False)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(ttf.getBestCmap())
    fb.setupCFF(names[6], {"FullName": names[4], "FamilyName": names.get(16, names[1]),
                           "Weight": names.get(17, names[2]), "Copyright": COPYRIGHT}, charstrings, {})
    fb.setupHorizontalMetrics({g: ttf["hmtx"][g] for g in order})
    fb.setupHorizontalHeader(ascent=ttf["hhea"].ascent, descent=ttf["hhea"].descent)
    fb.setupPost()
    otf = fb.font
    for t in ("OS/2", "name", "GDEF", "GPOS", "GSUB", "head", "hhea"):
        if t in ttf:
            otf[t] = ttf[t]
    for k in ("italicAngle", "underlinePosition", "underlineThickness", "isFixedPitch"):
        setattr(otf["post"], k, getattr(ttf["post"], k))
    subroutinize(otf)
    otf.save(path)


def woff2(src, dst):
    f = TTFont(src)
    f.flavor = "woff2"
    f.save(dst)


def statics(vf_path, style):
    italic = bool(style["style_suffix"])
    for opsz, weights, sub in [(14, STATIC_TEXT, ""), (32, STATIC_DISPLAY, "Display")]:
        for w in weights:
            wname = dict(WEIGHTS)[w]
            st = instancer.instantiateVariableFont(TTFont(vf_path), {"opsz": opsz, "wght": w},
                                                   overlap=instancer.OverlapMode.REMOVE)
            fam = FAMILY + (f" {sub}" if sub else "")
            ribbi = wname in ("Regular", "Bold")
            if italic:
                style_name = "Italic" if wname == "Regular" else f"{wname} Italic"
                ps_style = "Italic" if wname == "Regular" else f"{wname}Italic"
            else:
                style_name, ps_style = wname, wname
            if ribbi:
                set_names(st, fam, style_name, ps=f"{PS}{sub}-{ps_style}")
            else:
                set_names(st, f"{fam} {wname}", "Italic" if italic else "Regular",
                          typo_family=fam, typo_style=style_name, ps=f"{PS}{sub}-{ps_style}")
            stat_static(st, w, opsz, italic)
            os2 = st["OS/2"]
            os2.usWeightClass = w
            st["head"].fontRevision = float(VERSION)
            sel = os2.fsSelection & ~0b1100001  # clear ITALIC, BOLD, REGULAR
            sel |= 1 if italic else 0
            sel |= 0b100000 if wname == "Bold" else 0
            sel |= 0b1000000 if (wname == "Regular" and not italic) else 0
            os2.fsSelection = sel
            st["head"].macStyle = (1 if wname == "Bold" else 0) | (2 if italic else 0)
            base = f"{PS}{sub}-{ps_style}"
            for d in ("ttf", "otf", "woff2"):
                (OUT / d).mkdir(parents=True, exist_ok=True)
            st.save(OUT / "ttf" / f"{base}.ttf")
            woff2(OUT / "ttf" / f"{base}.ttf", OUT / "woff2" / f"{base}.woff2")
            to_otf(TTFont(OUT / "ttf" / f"{base}.ttf"), OUT / "otf" / f"{base}.otf")
            print("  ", base)


def main():
    (OUT / "variable").mkdir(parents=True, exist_ok=True)
    for style in (ROMAN, ITALIC):
        italic = bool(style["style_suffix"])
        vf = variable(style)
        stat(vf, italic)
        for inst in vf["fvar"].instances:
            sub = vf["name"].getDebugName(inst.subfamilyNameID)
            inst.postscriptNameID = vf["name"].addName(f"{PS}-{sub.replace(' ', '')}")
        set_names(vf, FAMILY, "Italic" if italic else "Regular", ps=f"{PS}-{'Italic' if italic else 'Regular'}")
        vf["name"].setName(PS + ("Italic" if italic else ""), 25, 3, 1, 0x409)
        vf["OS/2"].usWeightClass = 400
        vf["head"].fontRevision = float(VERSION)
        if not italic:
            relabel_cv11(vf)
        vf["OS/2"].fsSelection = (vf["OS/2"].fsSelection & ~0b1100001) | (1 if italic else 0b1000000)
        vf["head"].macStyle = 2 if italic else 0
        drop_private_use(vf)
        path = OUT / "variable" / f"{PS}{'-Italic' if italic else ''}[opsz,wght].ttf"
        vf.save(path)
        woff2(path, path.with_suffix(".woff2"))
        statics(path, style)


if __name__ == "__main__":
    main()
