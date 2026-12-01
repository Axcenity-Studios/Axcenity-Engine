"""Point-level outline edits that keep every master compatible.

Each edit is planned once on the default master (which contour, which
point) and then applied to every master by index, measuring that
master's own geometry, so the variable font still interpolates.
"""
import math
from fontTools.ttLib.tables._g_l_y_f import GlyphCoordinates

ON = 1


def contours(glyph):
    """[(x, y, on)] lists, one per contour, of a simple glyph."""
    out, start = [], 0
    coords, flags = glyph.coordinates, glyph.flags
    for end in glyph.endPtsOfContours:
        out.append([(coords[i][0], coords[i][1], flags[i] & ON) for i in range(start, end + 1)])
        start = end + 1
    return out


def set_contours(glyph, cs):
    pts, flags, ends = [], [], []
    for c in cs:
        for x, y, on in c:
            pts.append((round(x), round(y)))
            flags.append(1 if on else 0)
        ends.append(len(pts) - 1)
    glyph.coordinates = GlyphCoordinates(pts)
    glyph.flags = bytearray(flags)
    glyph.endPtsOfContours = ends
    glyph.numberOfContours = len(ends)
    if hasattr(glyph, "program"):
        glyph.program.fromBytecode(b"")


def signed_area(c):
    a = 0
    for i in range(len(c)):
        x0, y0, _ = c[i]
        x1, y1, _ = c[(i + 1) % len(c)]
        a += x0 * y1 - x1 * y0
    return a / 2


def bbox(c):
    xs = [p[0] for p in c]
    ys = [p[1] for p in c]
    return min(xs), min(ys), max(xs), max(ys)


# ---------------------------------------------------------------- stem cut

def find_top_edges(c, levels, max_width, tol=4):
    """Indices i where point i -> i+1 is a flat top edge (the outline runs
    left to right along the top of filled area, as TrueType's clockwise
    outer contours do) at one of `levels`, no wider than `max_width`."""
    found = []
    n = len(c)
    for i in range(n):
        x0, y0, on0 = c[i]
        x1, y1, on1 = c[(i + 1) % n]
        if not (on0 and on1) or abs(y0 - y1) > 1 or x1 <= x0:
            continue
        if x1 - x0 > max_width:
            continue
        if any(abs(y0 - lv) <= tol for lv in levels):
            found.append(i)
    return found


def top_edge_width(c, top):
    """Width of the flat top edge at height `top` (a stem's thickness)."""
    xs = [x for x, y, on in c if on and abs(y - top) <= 1]
    return max(xs) - min(xs)


def shear_top(c, i, slope):
    """Slide the left point of top edge i -> i+1 down its other edge so the
    top rises to the right at `slope` (drop / edge width)."""
    n = len(c)
    x0, y0, _ = c[i]
    x1, _, _ = c[(i + 1) % n]
    drop = (x1 - x0) * slope
    px, py, _ = c[(i - 1) % n]
    dx, dy = px - x0, py - y0
    if dy >= -1:  # the other edge has to head downwards
        return c
    t = drop / -dy
    if not c[(i - 1) % n][2] and t > 0.8:  # don't slide past a curve's handle
        t = 0.8
    c = list(c)
    c[i] = (x0 + dx * t, y0 + dy * t, 1)
    return c


# ---------------------------------------------------------------- dots

def expand(c):
    """Insert TrueType's implied on-curve points between two off-curves."""
    out = []
    n = len(c)
    for i in range(n):
        p, q = c[i], c[(i + 1) % n]
        out.append(p)
        if not p[2] and not q[2]:
            out.append(((p[0] + q[0]) / 2, (p[1] + q[1]) / 2, 1))
    return out


def true_area(c):
    """Signed area enclosed by the quadratic contour."""
    e = expand(c)
    while not e[0][2]:
        e = e[1:] + e[:1]
    a = 0
    i, n = 0, len(e)
    while i < n:
        p0 = e[i]
        q = e[(i + 1) % n]
        if q[2]:
            a += (p0[0] * q[1] - q[0] * p0[1]) / 2
            i += 1
        else:
            p1 = e[(i + 2) % n]
            a += (p0[0] * p1[1] - p1[0] * p0[1]) / 2
            a += ((q[0] - p0[0]) * (p1[1] - p0[1]) - (p1[0] - p0[0]) * (q[1] - p0[1])) / 3
            i += 2
    return a


def is_dot(c, others, lo, hi):
    if all(p[2] for p in c):
        return False  # straight-sided: already not a round dot
    x0, y0, x1, y1 = bbox(c)
    w, h = x1 - x0, y1 - y0
    if not (lo <= w <= hi and lo <= h <= hi) or abs(w - h) > 0.12 * max(w, h):
        return False
    fill = abs(true_area(c)) / (w * h)
    if not 0.74 <= fill <= 0.83:  # a circle fills pi/4 = 0.785 of its box
        return False
    for o in others:  # not a ring's hole, and no hole of its own
        ox0, oy0, ox1, oy1 = bbox(o)
        if ox0 > x0 and oy0 > y0 and ox1 < x1 and oy1 < y1:
            return False
        if ox0 <= x0 and oy0 <= y0 and ox1 >= x1 and oy1 >= y1:
            return False
    return True


def skew(pts, cy, slant):
    """Lean shapes drawn upright by the italic angle (slant = tan)."""
    return [(x + (y - cy) * slant, y, on) for x, y, on in pts]


def octagon(c, chamfer=0.3, shrink=0.975, slant=0.0):
    """Same-direction chamfered square in the round dot's box."""
    x0, y0, x1, y1 = bbox(c)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    r = (y1 - y0) / 2 * shrink  # height: an italic dot's box is no wider
    k = 2 * r * chamfer
    pts = [(-r, r - k), (-r + k, r), (r - k, r), (r, r - k),
           (r, -r + k), (r - k, -r), (-r + k, -r), (-r, -r + k)]  # clockwise
    oct_ = skew([(cx + x, cy + y, 1) for x, y in pts], cy, slant)
    if signed_area(c) > 0:  # original counter-clockwise: keep it
        oct_ = oct_[::-1]
    return oct_


# ---------------------------------------------------------------- comma

def comma(c, d, flip=False, chamfer=0.3, slant=0.0):
    """A chamfered-square head (matching the octagon dots) with a straight
    tail, in the original comma's box. `d` is the dot's size; `flip`
    turns it upside down for an opening quote."""
    x0, y0, x1, y1 = bbox(c)
    r = d / 2 * 0.975
    k = 2 * r * chamfer
    depth = (y1 - y0) - 2 * r  # how far the tail hangs below the head
    t = -r - depth
    pts = [(-r, r - k), (-r + k, r), (r - k, r), (r, r - k), (r, -r + k * 0.6),
           (0.1 * r, t), (-0.62 * r, t), (-0.12 * r, -r), (-r + k, -r), (-r, -r + k)]
    if flip:
        pts = [(-x, -y) for x, y in pts]
        cy = y0 + r
        cx = x0 + r + r * slant  # and the bottom left on the old one
    else:
        cy = y1 - r
        cx = x1 - r - r * slant  # the head's top right sits on the old corner
    out = skew([(cx + x, cy + y, 1) for x, y in pts], cy, slant)
    if signed_area(c) > 0:
        out = out[::-1]
    return out
