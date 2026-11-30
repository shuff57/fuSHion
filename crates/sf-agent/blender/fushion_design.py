"""fuSHion design kit for Blender.

A design script draws the subject the way a hand-made generator does: outlines traced from
the picture, extruded into a shallow body, face plates (leaves, masks, eyes) laid over its
front with engraved lines, and colour bands by brick course. Every call builds preview
geometry in Blender and records the same thing as a fuSHion shape spec, which the app then
packs into printable split-fit bricks (curved where the outline is curved) and face plates
on side studs.

Frame (millimetres): x across (the viewer's right is +x), z up from the ground (z = 0),
y depth with the FRONT toward -y (the viewer stands at -y). Outlines are lists of (x, z).

    from fushion_design import *
    setup("Owl", height_mm=150, top_px=40, bottom_px=980, centre_px=512)
    body("torso", px_path((512, 300), [((700, 300), (760, 700), (512, 980)), ...]),
         front=-8, back=8, colour="Reddish Brown")
    bands("torso", ["Reddish Brown", "Dark Brown"])          # alternate by course
    leaf = plate("left_eye", circle(px(430, 380), 14), colour="White", layer=0)
    groove(leaf, bezier(...), width=1.0)
"""

import math
import os
import json

import bpy
from mathutils import Vector

COURSE = 9.6        # one brick course, mm
PITCH = 8.0         # one stud, mm
PLATE_THICKNESS = 4.0

PALETTE = {
    "Black": "05131D", "Blue": "0055BF", "Green": "237841", "Dark Turquoise": "008F9B",
    "Red": "C91A09", "Dark Pink": "C870A0", "Brown": "583927", "Bright Green": "4B9F4A",
    "Yellow": "F2CD37", "White": "FFFFFF", "Tan": "E4CD9E", "Orange": "FE8A18",
    "Magenta": "923978", "Lime": "BBE90B", "Dark Tan": "958A73", "Bright Pink": "E4ADC8",
    "Medium Lavender": "AC78BA", "Lavender": "E1D5ED", "Reddish Brown": "582A12",
    "Light Bluish Gray": "A0A5A9", "Dark Bluish Gray": "6C6E68", "Medium Blue": "5A93DB",
    "Light Nougat": "F6D7B3", "Medium Nougat": "AA7D55", "Dark Purple": "3F3691",
    "Nougat": "D09168", "Bright Light Orange": "F8BB3D", "Bright Light Blue": "9FC3E9",
    "Bright Light Yellow": "FFF03A", "Dark Blue": "0A3463", "Dark Green": "184632",
    "Dark Brown": "352100", "Dark Red": "720E0F", "Dark Azure": "078BC9",
    "Medium Azure": "36AEBF", "Olive Green": "9B9A5A", "Sand Green": "A0BCAC",
    "Sand Blue": "6074A1", "Sand Red": "D67572", "Medium Lime": "C7D23C",
    "Very Light Bluish Gray": "E6E3E0",
}


def _load_picture_colours():
    """Colours taken from the picture (printed parts can be any filament): the app writes them
    next to this file as palette_extra.json, named `Picture N (RRGGBB)`."""
    try:
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "palette_extra.json")) as f:
            for name, hexv in json.load(f).items():
                PALETTE[str(name)] = str(hexv).lstrip("#").upper()
    except (OSError, ValueError):
        pass


_load_picture_colours()

__all__ = [
    "setup", "px", "px_path", "bezier", "circle", "ellipse", "mirror",
    "colour_of", "colour_at", "nearest_colour",
    "body", "box", "ellipsoid", "cylinder", "cone", "capsule", "paint",
    "bands", "plate", "groove", "dot", "finish", "COURSE", "PITCH",
]


class DesignError(Exception):
    pass


_state = {
    "title": "Design", "height_mm": None, "default": "Tan", "frame": None,
    "shapes": [], "bodies": [], "plates": [], "bands": [], "finished": False,
    "notes": "",
}


# ---------------------------------------------------------------- frame and curves

def setup(title, height_mm, top_px=None, bottom_px=None, centre_px=None, default_colour="Tan", notes=""):
    """Name the design and fix its real size: `height_mm` from the ground to the highest
    point. Give the picture's top and bottom (pixel rows of the subject's highest point and
    its feet) and the pixel column of its centre line to trace in picture pixels with
    `px`/`px_path`; the picture then sits under the front render at the same scale."""
    fixed = os.environ.get("FUSHION_HEIGHT_MM")
    if fixed:
        # The user chose the figure's height in the app; it wins over the script's.
        if abs(float(fixed) - float(height_mm)) > 0.5:
            _state["notes_for_designer"] = f"height_mm {height_mm} replaced by the user's {fixed} mm"
        height_mm = float(fixed)
    if not 20 <= height_mm <= 600:
        raise DesignError("height_mm must be between 20 and 600")
    _state.update(title=title, height_mm=float(height_mm), default=_colour(default_colour), notes=notes)
    if top_px is not None and bottom_px is not None:
        if bottom_px <= top_px:
            raise DesignError("bottom_px must be below top_px (pixel rows grow downward)")
        scale = height_mm / (bottom_px - top_px)
        _state["frame"] = {"top": top_px, "bottom": bottom_px,
                           "centre": centre_px if centre_px is not None else None, "scale": scale}


def _frame():
    f = _state["frame"]
    if f is None:
        raise DesignError("call setup(..., top_px=, bottom_px=, centre_px=) before tracing in pixels")
    if f["centre"] is None:
        w = _source_size()[0] if _source_size() else 0
        f["centre"] = w / 2
    return f


def px(u, v):
    """A picture pixel (column u, row v) as a design point (x, z) in mm."""
    f = _frame()
    return ((u - f["centre"]) * f["scale"], (f["bottom"] - v) * f["scale"])


def bezier(start, segments, steps=12):
    """Points along cubic Bezier segments: start, then [(c1, c2, end), ...]."""
    cur = Vector((start[0], start[1]))
    out = [tuple(cur)]
    for c1, c2, end in segments:
        a, b, c = Vector(c1), Vector(c2), Vector(end)
        for j in range(1, steps + 1):
            t = j / steps
            q = 1 - t
            out.append(tuple(q ** 3 * cur + 3 * q * q * t * a + 3 * q * t * t * b + t ** 3 * c))
        cur = c
    if len(out) > 2 and math.dist(out[0], out[-1]) < 1e-3:
        out.pop()
    return out


def px_path(start, segments=None, steps=12):
    """`bezier` (or a plain polygon when `segments` is None and `start` is a point list)
    drawn in picture pixels, returned in mm."""
    if segments is None:
        return [px(*p) for p in start]
    return [px(*p) for p in bezier(start, segments, steps)]


def circle(centre, radius, n=24):
    return ellipse(centre, radius, radius, n)


def ellipse(centre, rx, rz, n=24, turn_deg=0.0):
    t = math.radians(turn_deg)
    pts = []
    for i in range(n):
        a = 2 * math.pi * i / n
        x, z = rx * math.cos(a), rz * math.sin(a)
        pts.append((centre[0] + x * math.cos(t) - z * math.sin(t), centre[1] + x * math.sin(t) + z * math.cos(t)))
    return pts


def mirror(points):
    """The outline mirrored across x = 0 (for the other side of a symmetric subject)."""
    return [(-x, z) for x, z in reversed(points)]


# ---------------------------------------------------------------- body

def _colour(name):
    if name is None:
        return None
    if name.startswith("#"):
        return name
    if name not in PALETTE:
        raise DesignError(f"unknown colour {name!r}; use one of: {', '.join(PALETTE)}")
    return name


def _clean(outline, what):
    pts = [(float(x), float(z)) for x, z in outline]
    if len(pts) < 3:
        raise DesignError(f"{what}: an outline needs at least 3 points")
    if _area(pts) < 1.0:
        raise DesignError(f"{what}: the outline has no area")
    if _self_crossing(pts):
        raise DesignError(f"{what}: the outline crosses itself")
    return pts


def body(name, outline, front=-8.0, back=8.0, colour=None, op="add"):
    """A body part: the front outline (x, z mm) extruded from y = front to y = back.
    Bricks fill it; where the outline is curved or slanted the engine prints curved bricks
    that follow it. Keep figures from flat art shallow (two studs, 16 mm: front=-8, back=8) and their front
    flat where plates go."""
    pts = _clean(outline, name)
    if back <= front:
        raise DesignError(f"{name}: back must be greater than front")
    rec = {"kind": "extrude", "name": name, "points": pts, "front": float(front), "back": float(back),
           "colour": _colour(colour), "op": op}
    _state["shapes"].append(rec)
    if op == "add":
        _state["bodies"].append(rec)
    return rec


def box(name, centre, size, colour=None, op="add"):
    """An axis-aligned box: centre (x, y, z) and size (x, y, z) in mm."""
    return _prim(name, "box", colour, op, centre=centre, size=size)


def ellipsoid(name, centre, size, colour=None, op="add"):
    return _prim(name, "ellipsoid", colour, op, centre=centre, size=size)


def cylinder(name, centre, size, axis="z", colour=None, op="add"):
    """`size` is (x, y, z); the length is the size along `axis`."""
    return _prim(name, "cylinder", colour, op, centre=centre, size=size, axis=axis)


def cone(name, centre, size, axis="z", top_scale=0.0, down=False, colour=None, op="add"):
    return _prim(name, "cone", colour, op, centre=centre, size=size, axis=axis, top_scale=top_scale, down=down)


def capsule(name, start, end, radius, colour=None, op="add"):
    """A rod from start (x, y, z) to end, for arms, legs, horns."""
    return _prim(name, "capsule", colour, op, start=start, end=end, radius=radius)


def _prim(name, kind, colour, op, **kw):
    rec = {"kind": kind, "name": name, "colour": _colour(colour), "op": op, **kw}
    _state["shapes"].append(rec)
    return rec


def paint(name, outline, colour, front=-1000.0, back=1000.0):
    """Recolour the body inside an outline (stripes, patches, a belly) without adding volume."""
    pts = _clean(outline, name)
    rec = {"kind": "extrude", "name": name, "points": pts, "front": front, "back": back,
           "colour": _colour(colour), "op": "paint"}
    _state["shapes"].append(rec)
    return rec


def bands(part, colours, start_course=0, end_course=None, choices=None, across=False):
    """Colour a body part by brick course (9.6 mm rows from the ground), cycling through
    `colours`: e.g. ["Tan", "Dark Tan", "Tan", "Light Nougat"], from the part's lowest
    course. `colours="picture"` gives each course the colour of `choices` nearest the picture
    there (its stripes and shading): e.g. bands("torso", "picture", choices=["Tan", "Dark
    Tan"]). Without choices any palette colour may come out. Courses are counted from the
    ground; give start/end_course to band only part. With `across=True` (picture colours only)
    each course also changes along its width, one stud at a time (a lighter belly, darker
    sides), as far as the picture clearly does; that costs a few more parts."""
    rec = next((b for b in _state["bodies"] if b["name"] == part), None)
    if rec is None:
        raise DesignError(f"bands: no body called {part!r}")
    if colours == "picture":
        if _picture() is None:
            raise DesignError('bands(..., "picture") needs the picture traced with setup(top_px=..., bottom_px=...)')
        listed = None
    elif not colours or isinstance(colours, str):
        raise DesignError('bands: give a list of colours, or "picture"')
    else:
        listed = [_colour(c) for c in colours]
    if choices is not None and (isinstance(choices, str) or not choices):
        raise DesignError("bands: `choices` is a list of colour names")
    _state["bands"].append({"part": part, "colours": listed, "start": int(start_course), "end": end_course,
                            "resolved": {}, "choices": [_colour(c) for c in choices] if choices else None,
                            "across": bool(across) and listed is None})


# ---------------------------------------------------------------- colours from the picture

_pic_cache = {}


def _picture():
    """The picture as an RGB array (rows from the top), or None."""
    if "img" in _pic_cache:
        return _pic_cache["img"]
    src = os.environ.get("FUSHION_SOURCE")
    if not src or not os.path.exists(src) or _state["frame"] is None:
        _pic_cache["img"] = None
        return None
    import numpy as np
    img = bpy.data.images.load(src, check_existing=True)
    w, h = img.size
    a = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)[::-1]
    # Blender loads colour as linear for some files; pixels[] are in the image's own space
    # for 8-bit PNGs (sRGB), which is what the palette uses.
    _pic_cache["img"] = a
    return a


def _lab(rgb):
    def lin(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = (lin(c) for c in rgb)
    x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047
    y = 0.2126 * r + 0.7152 * g + 0.0722 * b
    z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883
    f = lambda t: t ** (1 / 3) if t > 216 / 24389 else (24389 / 27 * t + 16) / 116
    return (116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z)))


def nearest_colour(rgb, choices=None):
    """The palette colour (or the one of `choices`) nearest an (r, g, b) in 0-1 (CIE76)."""
    lab = _lab(rgb)
    best = None
    for name in choices or PALETTE:
        hexv = PALETTE[name]
        c = [int(hexv[i:i + 2], 16) / 255 for i in (0, 2, 4)]
        d = math.dist(lab, _lab(c))
        if best is None or d < best[0]:
            best = (d, name)
    return best[1]


def _lab_np(rgb):
    """CIE Lab of an (n, 3) array of sRGB in 0-1."""
    import numpy as np
    c = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    x = (c @ np.array([0.4124, 0.3576, 0.1805])) / 0.95047
    y = c @ np.array([0.2126, 0.7152, 0.0722])
    z = (c @ np.array([0.0193, 0.1192, 0.9505])) / 1.08883
    f = lambda t: np.where(t > 216 / 24389, np.cbrt(t), (24389 / 27 * t + 16) / 116)
    return np.stack([116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z))], -1)


def _nearest_np(rgb):
    """Nearest palette names for an (n, 3) array of sRGB in 0-1."""
    import numpy as np
    names = list(PALETTE)
    pal = np.array([[int(PALETTE[n][i:i + 2], 16) / 255 for i in (0, 2, 4)] for n in names])
    d = np.linalg.norm(_lab_np(rgb)[:, None, :] - _lab_np(pal)[None, :, :], axis=-1)
    return [names[k] for k in d.argmin(1)]


def _sample(outline, exclude=(), avoid=()):
    """Median colour (0-1) of the picture's subject inside an outline (mm): the background
    (the border's colour), anything inside the `exclude` outlines and the darkest fifth (ink
    lines, eyes) left out. None when nothing is left."""
    import numpy as np
    img = _picture()
    if img is None:
        return None
    f = _frame()
    h, w = img.shape[:2]
    if "bg" not in _pic_cache:
        rgb = img[..., :3]
        border = np.concatenate([rgb[0], rgb[-1], rgb[:, 0], rgb[:, -1]])
        _pic_cache["bg"] = np.median(border, axis=0)
    bg = _pic_cache["bg"]
    to_px = lambda poly: [((x / f["scale"]) + f["centre"], f["bottom"] - z / f["scale"]) for x, z in poly]
    pts = to_px(outline)
    skip = [to_px(e) for e in exclude]
    u0, u1 = max(0, int(min(p[0] for p in pts))), min(w - 1, int(max(p[0] for p in pts)) + 1)
    v0, v1 = max(0, int(min(p[1] for p in pts))), min(h - 1, int(max(p[1] for p in pts)) + 1)
    step = max(1, int(max(u1 - u0, v1 - v0) / 60))
    got = [img[v, u, :3] for v in range(v0, v1 + 1, step) for u in range(u0, u1 + 1, step)
           if _inside((u + 0.5, v + 0.5), pts) and np.abs(img[v, u, :3] - bg).max() > 0.15
           and not any(_inside((u + 0.5, v + 0.5), e) for e in skip)]
    if not got:
        return None
    got = np.array(got, dtype=float)
    # Ink (outlines, closed eyes) is no colour of the part; nor are the `avoid` colours (a
    # face plate's, seen past its outline).
    lab = _lab_np(got)
    ok = lab[:, 0] > 30
    for name in avoid:
        c = np.array([[int(PALETTE[name][i:i + 2], 16) / 255 for i in (0, 2, 4)]])
        ok &= np.linalg.norm(lab - _lab_np(c), axis=-1) > 20
    got = got[ok]
    if len(got) < 4:
        return None
    lum = got @ np.array([0.2126, 0.7152, 0.0722])
    keep = got[lum >= np.quantile(lum, 0.3)] if len(got) >= 5 else got
    return tuple(float(c) for c in np.median(keep, axis=0))


def colour_of(outline, exclude=()):
    """The palette colour nearest the picture inside an outline (mm), background and the
    `exclude` outlines left out: use it to colour a part, plate or band like the picture
    instead of guessing a name."""
    rgb = _sample(outline, exclude)
    if rgb is None:
        raise DesignError("colour_of: the outline misses the picture (or the picture wasn't traced with setup(top_px=, bottom_px=))")
    return nearest_colour(rgb)


def colour_at(point, radius=2.0):
    """The palette colour nearest the picture around a point (mm)."""
    return colour_of(circle(point, radius, 12))


# ---------------------------------------------------------------- face plates

def plate(name, outline, colour, layer=0, thickness=PLATE_THICKNESS):
    """A face plate: a flat printed piece with a softly domed front, plugged onto side
    studs on the body's front (faces, masks, leaves, eyes, cheeks, badges, a nose).
    Layer 1 stands forward over layer-0 plates and may overlap them; layer 2 stands over
    both (a nose where leaves meet: the plates under it get a hidden notch for its boss).
    Plates of one layer that touch are trimmed apart at the seam (keep overlaps small).
    A plate needs about 8 mm of width to hold its side-stud socket; make a nose or a
    button at least 9-10 mm across."""
    pts = _clean(outline, name)
    if layer not in (0, 1, 2):
        raise DesignError(f"{name}: layer must be 0, 1 or 2")
    if not 3.6 <= thickness <= 10:
        raise DesignError(f"{name}: thickness must be 3.6-10 mm")
    if any(p["name"] == name for p in _state["plates"]):
        raise DesignError(f"plate {name!r} already exists")
    rec = {"name": name, "points": pts, "colour": _colour(colour), "layer": layer,
           "thickness": float(thickness), "lines": [], "dots": []}
    _state["plates"].append(rec)
    return rec


def groove(plate_rec, points, width=0.8, depth=0.6):
    """Engrave a line into a plate's front: a closed eye, a mouth, a brow, a vein. Draw
    eyes and mouths wider (1.0-1.4 mm) than veins (0.5-0.8 mm) so the face reads first."""
    if len(points) < 2:
        raise DesignError("groove: needs at least 2 points")
    plate_rec["lines"].append({"points": [(float(x), float(z)) for x, z in points],
                               "width": float(width), "depth": float(depth)})


def dot(plate_rec, at, diameter=1.6, raised=False):
    plate_rec["dots"].append({"at": (float(at[0]), float(at[1])), "diameter": float(diameter), "raised": bool(raised)})


# ---------------------------------------------------------------- geometry helpers

def _area(poly):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1]))) / 2


def _segments_cross(p1, p2, p3, p4):
    def orient(a, b, c):
        return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    d1, d2 = orient(p3, p4, p1), orient(p3, p4, p2)
    d3, d4 = orient(p1, p2, p3), orient(p1, p2, p4)
    return d1 * d2 < 0 and d3 * d4 < 0


def _self_crossing(pts):
    n = len(pts)
    for i in range(n):
        a, b = pts[i], pts[(i + 1) % n]
        for j in range(i + 2, n):
            if i == 0 and j == n - 1:
                continue
            if _segments_cross(a, b, pts[j], pts[(j + 1) % n]):
                return True
    return False


def _inside(pt, poly):
    x, z = pt
    hit = False
    for (x1, z1), (x2, z2) in zip(poly, poly[1:] + poly[:1]):
        if (z1 > z) != (z2 > z) and x < x1 + (z - z1) * (x2 - x1) / (z2 - z1):
            hit = not hit
    return hit


def _centroid(poly):
    a = cx = cz = 0.0
    for (x1, z1), (x2, z2) in zip(poly, poly[1:] + poly[:1]):
        c = x1 * z2 - x2 * z1
        a += c
        cx += (x1 + x2) * c
        cz += (z1 + z2) * c
    if abs(a) < 1e-9:
        return (sum(p[0] for p in poly) / len(poly), sum(p[1] for p in poly) / len(poly))
    return (cx / (3 * a), cz / (3 * a))


def _clip(poly, axis, edge, keep_high):
    out = []
    for a, b in zip(poly[-1:] + poly[:-1], poly):
        ina = a[axis] >= edge if keep_high else a[axis] <= edge
        inb = b[axis] >= edge if keep_high else b[axis] <= edge
        if ina != inb:
            t = (edge - a[axis]) / (b[axis] - a[axis])
            out.append(tuple(a[i] + t * (b[i] - a[i]) for i in (0, 1)))
        if inb:
            out.append(b)
    return out


def _crop(poly, x0, z0, x1, z1):
    for axis, edge, high in ((0, x0, True), (0, x1, False), (1, z0, True), (1, z1, False)):
        poly = _clip(poly, axis, edge, high)
        if not poly:
            return []
    return poly


# ---------------------------------------------------------------- spec

def _extent():
    lo = [math.inf] * 3
    hi = [-math.inf] * 3

    def grow(x, y, z):
        for k, v in enumerate((x, y, z)):
            lo[k] = min(lo[k], v)
            hi[k] = max(hi[k], v)

    for s in _state["shapes"]:
        if s["op"] != "add":
            continue
        if s["kind"] == "extrude":
            for x, z in s["points"]:
                grow(x, s["front"], z)
                grow(x, s["back"], z)
        elif s["kind"] == "capsule":
            r = s["radius"]
            for p in (s["start"], s["end"]):
                grow(p[0] - r, p[1] - r, p[2] - r)
                grow(p[0] + r, p[1] + r, p[2] + r)
        else:
            c, sz = s["centre"], s["size"]
            grow(*(c[k] - sz[k] / 2 for k in range(3)))
            grow(*(c[k] + sz[k] / 2 for k in range(3)))
    if lo[0] == math.inf:
        raise DesignError("the design has no body: add at least one body() or primitive")
    return lo, hi


HYSTERESIS = 6.0   # a stud takes a new colour only if it is this much (Lab) nearer than its neighbour's


def _de(rgb, name):
    hexv = PALETTE[name]
    return math.dist(_lab(rgb), _lab([int(hexv[i:i + 2], 16) / 255 for i in (0, 2, 4)]))


def _across_band(shapes, b, part, band, course, z0, z1, k_mm, u, p2, prev_row):
    """One course painted stud by stud from the picture. A stud keeps its left or lower
    neighbour's colour unless the picture is clearly nearer another, so the colour areas are
    few and large (every change of colour in a course costs a brick)."""
    cw = PITCH / k_mm                                    # one stud, in drawn mm
    xs = [x for x, _ in band]
    i0, i1 = int(math.floor(min(xs) / cw)), int(math.ceil(max(xs) / cw))
    own = part["colour"] or _state["default"]
    avoid = {pl["colour"] for pl in _state["plates"] if _area(pl["points"]) >= 300} - {own}
    skip = [pl["points"] for pl in _state["plates"]]
    row, left = {}, None
    for i in range(i0, i1):
        cell = _crop(band, i * cw, z0, (i + 1) * cw, z1)
        if len(cell) < 3 or _area(cell) < 0.25 * cw * (z1 - z0):
            left = None
            continue
        rgb = _sample(cell, exclude=skip, avoid=avoid)
        cands = [c for c in (left, prev_row.get(i)) if c]
        if rgb is None:
            colour = cands[0] if cands else own
        else:
            colour = nearest_colour(rgb, b["choices"])
            if cands:
                cur = min(cands, key=lambda c: _de(rgb, c))
                if colour != cur and _de(rgb, cur) - _de(rgb, colour) <= HYSTERESIS:
                    colour = cur
        row[i] = colour
        left = colour
    prev_row.clear()
    prev_row.update(row)
    if row:
        b["resolved"][course] = max(set(row.values()), key=list(row.values()).count)
    pad = 0.02 / u
    i = i0
    while i < i1:
        if i not in row:
            i += 1
            continue
        j = i
        while j + 1 < i1 and row.get(j + 1) == row[i]:
            j += 1
        # The ends of the row run to the part's edge, so nothing is left unpainted.
        x0 = (i * cw) - (1 if i == i0 else 0)
        x1 = ((j + 1) * cw) + (1 if j + 1 >= i1 else 0)
        box = [(x0 - pad, z0 - pad), (x1 + pad, z0 - pad), (x1 + pad, z1 + pad), (x0 - pad, z1 + pad)]
        shapes.append({"id": f"{b['part']}_band_{course}_{i}", "op": "paint", "color": row[i],
                       "shape": "extrude", "plane": "xy", "points": [p2(x, z) for x, z in box],
                       "depth": [round((part["front"] - 1) * u, 4), round((part["back"] + 1) * u, 4)]})
        i = j + 1


def _spec():
    lo, hi = _extent()
    longest = max(hi[k] - lo[k] for k in range(3))
    height = hi[2] - lo[2]
    target = _state["height_mm"] or height
    k_mm = target / height              # the drawing scaled to the requested height
    res = max(2, round(longest * k_mm / PITCH))
    # The engine makes the longest side exactly `res` studs, so one spec unit is one stud
    # and a drawn mm becomes k_mm real mm (within half a stud of the requested height).
    k_mm = res * PITCH / longest
    u = res / longest                    # spec units (studs) per drawn mm

    def p2(x, z):
        return [round(x * u, 4), round((z - lo[2]) * u, 4)]

    def p3(x, y, z):
        return [round(x * u, 4), round((z - lo[2]) * u, 4), round(y * u, 4)]

    def s3(sx, sy, sz):
        return [round(sx * u, 4), round(sz * u, 4), round(sy * u, 4)]

    axis_map = {"x": "x", "y": "z", "z": "y"}
    shapes = []
    for s in _state["shapes"]:
        out = {"id": s["name"], "op": s["op"]}
        if s["colour"]:
            out["color"] = s["colour"]
        if s["kind"] == "extrude":
            out.update(shape="extrude", plane="xy", points=[p2(x, z) for x, z in s["points"]],
                       depth=[round(s["front"] * u, 4), round(s["back"] * u, 4)])
        elif s["kind"] == "capsule":
            out.update(shape="capsule", **{"from": p3(*s["start"]), "to": p3(*s["end"])}, radius=round(s["radius"] * u, 4))
        else:
            out.update(shape=s["kind"], center=p3(*s["centre"]), size=s3(*s["size"]))
            if s["kind"] in ("cylinder", "cone"):
                out["axis"] = axis_map[s["axis"]]
            if s["kind"] == "cone":
                out["top_scale"] = s["top_scale"]
                if s["down"]:
                    out["rotate"] = [180, 0, 0]
        shapes.append(out)
    # Course bands: paint boxes over the part's outline, one per course.
    for b in _state["bands"]:
        part = next(x for x in _state["bodies"] if x["name"] == b["part"])
        zs = [z for _, z in part["points"]]
        first = max(b["start"], int((min(zs) - lo[2]) * k_mm // COURSE))
        last = int(math.ceil((max(zs) - lo[2]) * k_mm / COURSE))
        if b["end"] is not None:
            last = min(last, int(b["end"]))
        prev_row = {}
        for i, course in enumerate(range(first, last)):
            z0 = course * COURSE / k_mm + lo[2]
            z1 = (course + 1) * COURSE / k_mm + lo[2]
            band = _crop(part["points"], -1e6, z0, 1e6, z1)
            if len(band) < 3 or _area(band) < 1e-3:
                continue
            if b["colours"] is None and b.get("across"):
                _across_band(shapes, b, part, band, course, z0, z1, k_mm, u, p2, prev_row)
                continue
            if b["colours"] is None:
                # Past a plate's outline the picture still shows the plate (a leaf drawn
                # bigger than its plate): leave out the colours of big plates, never the
                # part's own.
                own = part["colour"] or _state["default"]
                avoid = {pl["colour"] for pl in _state["plates"] if _area(pl["points"]) >= 300} - {own}
                rgb = _sample(band, exclude=[pl["points"] for pl in _state["plates"]], avoid=avoid)
                colour = nearest_colour(rgb, b["choices"]) if rgb else (part["colour"] or _state["default"])
            else:
                colour = b["colours"][i % len(b["colours"])]
            b["resolved"][course] = colour
            # Grow the band a hair so neighbouring courses meet without a gap.
            pad = 0.02 / u
            box_pts = [(min(x for x, _ in band) - 1, z0 - pad), (max(x for x, _ in band) + 1, z0 - pad),
                       (max(x for x, _ in band) + 1, z1 + pad), (min(x for x, _ in band) - 1, z1 + pad)]
            shapes.append({"id": f"{b['part']}_band_{course}", "op": "paint", "color": colour,
                           "shape": "extrude", "plane": "xy", "points": [p2(x, z) for x, z in box_pts],
                           "depth": [round((part["front"] - 1) * u, 4), round((part["back"] + 1) * u, 4)]})
    faces = []
    for p in _state["plates"]:
        f = {"name": p["name"], "color": p["colour"], "layer": p["layer"], "thickness_mm": p["thickness"],
             "outline": [p2(x, z) for x, z in p["points"]]}
        if p["lines"]:
            f["lines"] = [{"points": [p2(x, z) for x, z in l["points"]], "width_mm": l["width"],
                           "depth_mm": l["depth"]} for l in p["lines"]]
        if p["dots"]:
            f["dots"] = [{"at": p2(*d["at"]), "diameter_mm": d["diameter"], "raised": d["raised"]} for d in p["dots"]]
        faces.append(f)
    spec = {"version": 1, "title": _state["title"], "mode": "sculpture", "resolution": res,
            "default_color": _state["default"], "shapes": shapes, "faces": faces,
            "notes": (_state["notes"] + " " if _state["notes"] else "") + "Designed in Blender with fushion_design."}
    size = [(hi[k] - lo[k]) * k_mm for k in range(3)]
    return spec, size, k_mm


# ---------------------------------------------------------------- preview geometry

_mats = {}


def _mat(colour, shade=1.0):
    key = (colour, shade)
    if key in _mats:
        return _mats[key]
    hexv = colour[1:] if colour.startswith("#") else PALETTE[colour]
    rgb = [int(hexv[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    rgb = [(c ** 2.2) * shade for c in rgb]
    m = bpy.data.materials.new(f"{colour} {shade}")
    m.diffuse_color = (*rgb, 1)
    _mats[key] = m
    return m


def _mesh(name, verts, faces, mat):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.update()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    ob.data.materials.append(mat)
    return ob


def _prism(name, poly, y0, y1, mat, bevel=0.5):
    if _area(poly) < 0.5:
        return None
    signed = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1]))
    if signed < 0:
        poly = list(reversed(poly))
    n = len(poly)
    verts = [(x, y, z) for y in (y0, y1) for x, z in poly]
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    ob = _mesh(name, verts, faces, mat)
    if bevel:
        m = ob.modifiers.new("bevel", "BEVEL")
        m.width = bevel
        m.segments = 2
        m.limit_method = "ANGLE"
    return ob


def _band_colour(part_name, course, default):
    for b in _state["bands"]:
        if b["part"] != part_name:
            continue
        if course in b["resolved"]:
            return b["resolved"][course]
    return default


def _build_preview(k_mm, z0):
    """Bodies as staggered courses of bricks (8 mm grid, 9.6 mm courses) so the preview
    reads like the build; plates domed on the body front; grooves as dark lines."""
    s = 1.0 / k_mm   # drawn mm per real mm
    bodies = []
    for rec in _state["shapes"]:
        if rec["op"] != "add":
            continue
        colour = rec["colour"] or _state["default"]
        if rec["kind"] == "extrude":
            pts = rec["points"]
            zs = [z for _, z in pts]
            xs = [x for x, _ in pts]
            c0 = int((min(zs) - z0) * k_mm // COURSE)
            c1 = int(math.ceil((max(zs) - z0) * k_mm / COURSE))
            for c in range(c0, c1):
                zb, zt = z0 + c * COURSE * s, z0 + (c + 1) * COURSE * s
                span = 4 * PITCH * s
                shift = (2 * PITCH * s) if c % 2 else 0
                x = math.floor((min(xs) - shift) / span) * span + shift
                while x < max(xs):
                    piece = _crop(pts, x + 0.25 * s, zb + 0.25 * s, x + span - 0.25 * s, zt - 0.25 * s)
                    if len(piece) >= 3:
                        _prism(f"{rec['name']} c{c}", piece, rec["front"], rec["back"],
                               _mat(_band_colour(rec["name"], c, colour)), bevel=0.4 * s)
                    x += span
            bodies.append(rec)
        else:
            _primitive_preview(rec, _mat(colour))
    # Plates: back on the frontmost body under the plate's centre (layer 1: one plate further).
    plate_obs = {}
    for p in sorted(_state["plates"], key=lambda r: r["layer"]):
        cx, cz = _centroid(p["points"])
        fronts = [b["front"] for b in bodies if _inside((cx, cz), b["points"])]
        base = min(fronts) if fronts else min((b["front"] for b in bodies), default=0.0)
        t = p["thickness"] * s
        back = base - PLATE_THICKNESS * s * p["layer"]
        plate_obs[p["name"]] = _dome(p["name"], p["points"], (cx, cz), back, t, _mat(p["colour"]))
    bpy.context.view_layer.update()
    for p in _state["plates"]:
        ob = plate_obs[p["name"]]
        dark = _mat(p["colour"], 0.22)
        for i, l in enumerate(p["lines"]):
            _groove_preview(f"{p['name']} line {i}", l["points"], ob, l["width"] * s / 2, dark)
        for i, d in enumerate(p["dots"]):
            y = _surface(ob, *d["at"])
            if y is None:
                continue
            bpy.ops.mesh.primitive_cylinder_add(vertices=20, radius=d["diameter"] * s / 2, depth=0.6 * s,
                                                location=(d["at"][0], y, d["at"][1]), rotation=(math.pi / 2, 0, 0))
            bpy.context.object.data.materials.append(_mat(p["colour"], 0.6 if d["raised"] else 0.25))


def _primitive_preview(rec, mat):
    if rec["kind"] == "capsule":
        a, b = Vector(rec["start"]), Vector(rec["end"])
        d = b - a
        bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=rec["radius"], depth=max(d.length, 1e-3),
                                            location=(a + b) / 2)
        ob = bpy.context.object
        ob.rotation_euler = d.to_track_quat("Z", "Y").to_euler() if d.length > 1e-6 else ob.rotation_euler
        ob.data.materials.append(mat)
        for p in (a, b):
            bpy.ops.mesh.primitive_uv_sphere_add(radius=rec["radius"], location=p)
            bpy.context.object.data.materials.append(mat)
        return
    c, sz = rec["centre"], rec["size"]
    if rec["kind"] == "box":
        bpy.ops.mesh.primitive_cube_add(size=1, location=c)
        bpy.context.object.scale = sz
    elif rec["kind"] == "ellipsoid":
        bpy.ops.mesh.primitive_uv_sphere_add(radius=0.5, location=c)
        bpy.context.object.scale = sz
    else:
        rot = {"x": (0, math.pi / 2, 0), "y": (math.pi / 2, 0, 0), "z": (0, 0, 0)}[rec["axis"]]
        if rec["kind"] == "cylinder":
            bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=0.5, depth=1, location=c, rotation=rot)
        else:
            bpy.ops.mesh.primitive_cone_add(vertices=32, radius1=0.5, radius2=0.5 * rec["top_scale"], depth=1,
                                            location=c, rotation=rot)
            if rec["down"]:
                bpy.context.object.rotation_euler.x += math.pi
        bpy.context.object.scale = (sz[0], sz[1], sz[2]) if rec["axis"] == "z" else \
            ((sz[2], sz[1], sz[0]) if rec["axis"] == "x" else (sz[0], sz[2], sz[1]))
    bpy.context.object.data.materials.append(mat)


def _dome(name, outline, centre, back, t, mat):
    levels = [(0.90, 0.0), (0.98, 0.18), (1.0, 0.40), (0.99, 0.62), (0.955, 0.76),
              (0.90, 0.86), (0.73, 0.94), (0.40, 0.99), (0.12, 1.0)]
    n = len(outline)
    verts = []
    for scale, f in levels:
        for u, v in outline:
            verts.append((centre[0] + (u - centre[0]) * scale, back - f * t, centre[1] + (v - centre[1]) * scale))
    verts += [(centre[0], back, centre[1]), (centre[0], back - t, centre[1])]
    faces = []
    for r in range(len(levels) - 1):
        for i in range(n):
            j = (i + 1) % n
            faces.append((r * n + i, r * n + j, (r + 1) * n + j, (r + 1) * n + i))
    last = (len(levels) - 1) * n
    for i in range(n):
        j = (i + 1) % n
        faces.append((len(verts) - 2, j, i))
        faces.append((len(verts) - 1, last + i, last + j))
    ob = _mesh(name, verts, faces, mat)
    me = ob.data
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    for poly in me.polygons:
        poly.use_smooth = True
    return ob


def _surface(ob, x, z):
    inv = ob.matrix_world.inverted()
    hit, loc, _, _ = ob.ray_cast(inv @ Vector((x, -1e4, z)), Vector((0, 1, 0)))
    return loc.y - 0.05 if hit else None


def _groove_preview(name, points, ob, radius, mat):
    pts = []
    for x, z in points:
        y = _surface(ob, x, z)
        if y is not None:
            pts.append((x, y, z))
    if len(pts) < 2:
        return
    cu = bpy.data.curves.new(name, "CURVE")
    cu.dimensions = "3D"
    cu.bevel_depth = radius
    cu.bevel_resolution = 3
    cu.use_fill_caps = True
    sp = cu.splines.new("POLY")
    sp.points.add(len(pts) - 1)
    for pt, (x, y, z) in zip(sp.points, pts):
        pt.co = (x, y, z, 1)
    ob2 = bpy.data.objects.new(name, cu)
    bpy.context.scene.collection.objects.link(ob2)
    ob2.data.materials.append(mat)


# ---------------------------------------------------------------- render

def _source_size():
    src = os.environ.get("FUSHION_SOURCE")
    if not src or not os.path.exists(src):
        return None
    img = bpy.data.images.load(src, check_existing=True)
    return tuple(img.size)


def _camera(name, loc, target, ortho):
    cam = bpy.data.objects.new(name, bpy.data.cameras.new(name))
    bpy.context.scene.collection.objects.link(cam)
    cam.location = loc
    cam.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = ortho
    cam.data.clip_end = 1e5
    return cam


def _render(cam, path, w, h, transparent=False):
    sc = bpy.context.scene
    sc.camera = cam
    sc.render.resolution_x, sc.render.resolution_y = int(w), int(h)
    sc.render.resolution_percentage = 100
    sc.render.film_transparent = transparent
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)


def _pixels(path):
    import numpy as np
    img = bpy.data.images.load(path)
    w, h = img.size
    a = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
    bpy.data.images.remove(img)
    return a


def _save(arr, path):
    import numpy as np
    h, w = arr.shape[:2]
    img = bpy.data.images.new("out", w, h, alpha=True)
    img.pixels = np.ascontiguousarray(arr, dtype=np.float32).ravel()
    img.filepath_raw = path
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)


def _renders(out, k_mm, lo, hi):
    import numpy as np
    sc = bpy.context.scene
    sc.render.engine = "BLENDER_WORKBENCH"
    sh = sc.display.shading
    sh.light = "STUDIO"
    sh.color_type = "MATERIAL"
    sh.show_cavity = True
    sh.cavity_type = "BOTH"
    sh.show_object_outline = True
    sh.object_outline_color = (0.1, 0.1, 0.1)
    sc.display.render_aa = "8"
    sc.view_settings.view_transform = "Standard"
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.color = (0.85, 0.85, 0.82)
    cx = (lo[0] + hi[0]) / 2
    cz = (lo[2] + hi[2]) / 2
    size = max(hi[0] - lo[0], hi[2] - lo[2]) * 1.12
    # Front, matched to the picture when it was traced in pixels.
    src = os.environ.get("FUSHION_SOURCE")
    f = _state["frame"]
    files = {}
    if src and os.path.exists(src) and f:
        w, h = _source_size()
        scale = f["scale"]
        mx = 900 / max(w, h)
        rw, rh = round(w * mx), round(h * mx)
        ccx = (w / 2 - f["centre"]) * scale
        ccz = (f["bottom"] - h / 2) * scale
        cam = _camera("front", (ccx, -5000, ccz), (ccx, 0, ccz), max(w, h) * scale)
        tmp = os.path.join(out, "_front.png")
        _render(cam, tmp, rw, rh, transparent=True)
        design = _pixels(tmp)
        os.remove(tmp)
        img = bpy.data.images.load(src)
        img.scale(rw, rh)
        pic = np.array(img.pixels[:], dtype=np.float32).reshape(rh, rw, 4)
        a = design[..., 3:4]
        white = np.ones_like(pic)
        faded = pic * 0.5 + white * 0.5
        plain = design[..., :3] * a + 1.0 * (1 - a)
        over = design[..., :3] * a * 0.6 + faded[..., :3] * (1 - a * 0.6)
        gap = np.ones((rh, 12, 3), dtype=np.float32)
        diff, silhouette = _silhouette(pic, design, mx, f, scale)
        _state["silhouette"] = silhouette
        sheet = np.concatenate([pic[..., :3], gap, plain, gap, over, gap, diff], axis=1)
        sheet = np.concatenate([sheet, np.ones((rh, sheet.shape[1], 1), dtype=np.float32)], axis=2)
        _save(sheet, os.path.join(out, "front.png"))
        files["front"] = ("picture | design front | design over the picture | silhouette difference "
                          "(grey: both, red: picture only, blue: design only)")
    else:
        cam = _camera("front", (cx, -5000, cz), (cx, 0, cz), size)
        _render(cam, os.path.join(out, "front.png"), 800, 800)
        files["front"] = "design front"
    # Three-quarter and side views.
    d = size * 3
    views = []
    for name, loc in (("three_quarter", (cx + d * 0.55, -d * 0.8, cz + d * 0.35)), ("side", (cx + d, 0, cz))):
        cam = _camera(name, loc, (cx, 0, cz), size * 1.05)
        p = os.path.join(out, f"_{name}.png")
        _render(cam, p, 640, 640)
        views.append(_pixels(p))
        os.remove(p)
    gap = np.ones((640, 12, 4), dtype=np.float32)
    _save(np.concatenate([views[0], gap, views[1]], axis=1), os.path.join(out, "views.png"))
    files["views"] = "three-quarter | right side"
    return files


def _close(mask, r):
    """Morphological closing by a (2r+1)-pixel square: fills thin gaps."""
    import numpy as np

    def grow(m, keep_any):
        out = m.copy()
        for dy in range(-r, r + 1):
            for dx in range(-r, r + 1):
                sh = np.roll(np.roll(m, dy, axis=0), dx, axis=1)
                out = (out | sh) if keep_any else (out & sh)
        return out
    return grow(grow(mask, True), False)


def _silhouette(pic, design, mx, f, scale):
    """Compare the picture's subject with the design's front, both at the picture's scale.
    Returns the difference image and a summary with notes on where the outlines part,
    band by band from the top (mm, x the viewer's right, z up from the ground)."""
    import numpy as np
    rh, rw = pic.shape[:2]
    rgb = pic[..., :3]
    border = np.concatenate([rgb[0], rgb[-1], rgb[:, 0], rgb[:, -1]])
    bg = np.median(border, axis=0)
    subject = (np.abs(rgb - bg).max(axis=2) > 0.15) & (pic[..., 3] > 0.5)
    ours = _close(design[..., 3] > 0.5, 2)     # brick seams in the render are not gaps
    both, p_only, d_only = subject & ours, subject & ~ours, ours & ~subject
    union = (subject | ours).sum()
    diff = np.ones((rh, rw, 3), dtype=np.float32)
    diff[both] = (0.72, 0.72, 0.72)
    diff[p_only] = (0.92, 0.25, 0.22)
    diff[d_only] = (0.22, 0.42, 0.95)
    # Arrays run bottom-up: row r is picture row (rh - 1 - r) / mx from the top.
    def z_of(r):
        return (f["bottom"] - (rh - 1 - r) / mx) * scale

    def x_of(c):
        return (c / mx - f["centre"]) * scale

    rows = np.where((subject | ours).any(axis=1))[0]
    notes = []
    if len(rows):
        r0, r1 = rows.min(), rows.max() + 1
        nb = 12
        edges = np.linspace(r0, r1, nb + 1).astype(int)
        for i in reversed(range(nb)):
            a, b = edges[i], max(edges[i + 1], edges[i] + 1)
            ps, ds = subject[a:b], ours[a:b]
            pc = np.where(ps.sum(axis=0) >= 2)[0]
            dc = np.where(ds.sum(axis=0) >= 2)[0]
            band = f"z {z_of(a):.0f}-{z_of(b):.0f} mm"
            if len(pc) == 0 and len(dc) == 0:
                continue
            if len(dc) == 0:
                notes.append((ps.sum(), f"{band}: the picture has x {x_of(pc[0]):.0f}..{x_of(pc[-1]):.0f} mm, the design nothing"))
                continue
            if len(pc) == 0:
                notes.append((ds.sum(), f"{band}: the design reaches x {x_of(dc[0]):.0f}..{x_of(dc[-1]):.0f} mm where the picture has nothing"))
                continue
            parts = []
            for side, pe, de, sign in (("left", pc[0], dc[0], -1), ("right", pc[-1], dc[-1], 1)):
                d = (x_of(de) - x_of(pe)) * sign     # + : the design sticks out
                if abs(d) > 4:
                    parts.append(f"{side} edge {abs(d):.0f} mm {'past' if d > 0 else 'short of'} the picture's")
            iou = (ps & ds).sum() / max((ps | ds).sum(), 1)
            if parts or iou < 0.6:
                text = f"{band}: picture x {x_of(pc[0]):.0f}..{x_of(pc[-1]):.0f}, design {x_of(dc[0]):.0f}..{x_of(dc[-1]):.0f} mm"
                text += ("; " + ", ".join(parts)) if parts else ""
                text += f"; overlap {iou:.0%}" if iou < 0.6 else ""
                notes.append(((ps ^ ds).sum(), text))
    worst = [t for _, t in sorted(notes, key=lambda n: -n[0])[:8]]
    return diff, {
        "match": round(float(both.sum() / max(union, 1)), 3),
        "picture_only_pct": round(float(100 * p_only.sum() / max(subject.sum(), 1)), 1),
        "design_only_pct": round(float(100 * d_only.sum() / max(ours.sum(), 1)), 1),
        "worst_bands": worst,
    }


def finish():
    """Write the spec and the preview renders. Called for you at the end of the script."""
    if _state["finished"]:
        return
    _state["finished"] = True
    out = os.environ.get("FUSHION_OUT", os.path.abspath("design-out"))
    os.makedirs(out, exist_ok=True)
    spec, size, k_mm = _spec()
    lo, hi = _extent()
    for ob in list(bpy.context.scene.objects):
        bpy.data.objects.remove(ob, do_unlink=True)
    _build_preview(k_mm, lo[2])
    files = _renders(out, k_mm, lo, hi)
    summary = {
        "size_mm": [round(v, 1) for v in size],
        "resolution": spec["resolution"],
        "bodies": [s["name"] for s in _state["shapes"] if s["op"] == "add"],
        "plates": [{"name": p["name"], "layer": p["layer"], "lines": len(p["lines"]), "dots": len(p["dots"]),
                    "width_mm": round((max(x for x, _ in p["points"]) - min(x for x, _ in p["points"])) * k_mm, 1),
                    "height_mm": round((max(z for _, z in p["points"]) - min(z for _, z in p["points"])) * k_mm, 1)}
                   for p in _state["plates"]],
        "bands": [b["part"] for b in _state["bands"]],
        "renders": files,
    }
    if _picture() is not None:
        plain = [b["name"] for b in _state["bodies"] if not any(x["part"] == b["name"] for x in _state["bands"])]
        if plain:
            summary["colour_hint"] = (
                f"{', '.join(plain)}: no picture colours yet. Colour each body the picture's way with "
                'bands(part, "picture", across=True) (stripes and shading by course and stud); '
                "`choices=[...]` limits it to a few colours.")
    if "silhouette" in _state:
        summary["silhouette"] = _state["silhouette"]
    if "notes_for_designer" in _state:
        summary["note"] = _state["notes_for_designer"]
    # Flat-art figures are two studs deep; a deeper body also costs parts and the side view.
    deep = [(b["name"], b["back"] - b["front"]) for b in _state["bodies"] if b["back"] - b["front"] > 20.0]
    if deep:
        warn = "; ".join(f"`{n}` is {d:.0f} mm deep" for n, d in deep)
        summary["depth_warning"] = (
            f"{warn}. A figure from flat art should be 16 mm (two studs) deep, front=-8, back=8: "
            "the Leaf Sprout kit is, and a deeper body costs parts and the side view. Make it "
            "shallower unless the picture shows a round, deep subject.")
    with open(os.path.join(out, "spec.json"), "w") as fh:
        json.dump(spec, fh, indent=1)
    with open(os.path.join(out, "summary.json"), "w") as fh:
        json.dump(summary, fh, indent=1)
