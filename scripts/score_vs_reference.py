#!/usr/bin/env python3
"""Score a fuSHion build against a reference assembly (the Leaf Sprout R05 kit by default).

How close is the app's own build of a picture to the hand-made kit? Five measures, each 0–1:

* front: overlap (IoU) of the front silhouettes, both scaled to the same height and centred;
* side:  the same seen from the side (the better of left and right);
* size:  how near the build's height is to the reference's (1 at equal, 0 at 2× off);
* parts: how near its part count is (1 at equal or fewer, falling on a log scale);
* colour: how near its colours are, area-weighted: for each reference colour (by front-view
  area) the nearest build colour, CIEDE2000, 0 dE → 1, 30 dE → 0.

score = 0.40 front + 0.15 side + 0.15 size + 0.15 parts + 0.15 colour.

R05 is one reading of the picture (its front overlaps the picture's subject only ~0.78), so a
build that follows the picture closely can't score well against it. `picture_score` measures
against the session's own picture (`source.png`) instead, keeping R05 only for what the
picture can't show:

picture_score = 0.45 front (vs the picture) + 0.15 side (vs R05) + 0.10 size (vs the session's
height.txt, default 165 mm) + 0.15 parts (vs R05's 43) + 0.15 colour (vs the picture: both
fronts cut into 24 x 24 blocks, mean colour per block, CIE76 dE where both have subject;
0 dE -> 1, 30 dE -> 0).

The build is read from a session folder: `render.png` (the app's six orthographic tiles; FRONT
and RIGHT are used), `report.json` (size and part count) and `model.json` + palette colours
via `report.json`'s colour counts. The reference is a GLB (z-up after conversion: the glTF is
y-up, its front faces +z).

Usage: score_vs_reference.py <session> [--reference R05.glb|zip] [--out report.png]
Needs numpy, trimesh, pillow (run with `uv run --with numpy --with trimesh --with pillow`).
"""
import argparse
import io
import json
import math
import re
import sys
import zipfile
from pathlib import Path

import numpy as np
import trimesh
from PIL import Image, ImageDraw

R05 = Path.home() / "Desktop/Leaf Sprout - R05 Print Kit.zip"
PX = 400  # silhouette canvas height after scaling
BG = np.array([236, 238, 241])
# The app's tile layout: 3 × 2 tiles, a 20 px label strip on each.
TILE_W, TILE_H, LABEL = 386, 404, 20


def srgb_to_lab(rgb):
    def lin(c):
        c = c / 255.0
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = (lin(float(c)) for c in rgb)
    x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047
    y = 0.2126 * r + 0.7152 * g + 0.0722 * b
    z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883
    f = lambda t: t ** (1 / 3) if t > 216 / 24389 else (24389 / 27 * t + 16) / 116
    fx, fy, fz = f(x), f(y), f(z)
    return (116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz))


def ciede2000(l1, l2):
    L1, a1, b1 = l1
    L2, a2, b2 = l2
    C1, C2 = math.hypot(a1, b1), math.hypot(a2, b2)
    Cb = (C1 + C2) / 2
    G = 0.5 * (1 - math.sqrt(Cb ** 7 / (Cb ** 7 + 25 ** 7)))
    a1p, a2p = (1 + G) * a1, (1 + G) * a2
    C1p, C2p = math.hypot(a1p, b1), math.hypot(a2p, b2)
    h1p = math.degrees(math.atan2(b1, a1p)) % 360
    h2p = math.degrees(math.atan2(b2, a2p)) % 360
    dLp, dCp = L2 - L1, C2p - C1p
    dhp = 0 if C1p * C2p == 0 else (h2p - h1p if abs(h2p - h1p) <= 180 else h2p - h1p - 360 if h2p > h1p else h2p - h1p + 360)
    dHp = 2 * math.sqrt(C1p * C2p) * math.sin(math.radians(dhp / 2))
    Lbp, Cbp = (L1 + L2) / 2, (C1p + C2p) / 2
    hbp = h1p + h2p if C1p * C2p == 0 else ((h1p + h2p) / 2 if abs(h1p - h2p) <= 180 else (h1p + h2p + 360) / 2 if h1p + h2p < 360 else (h1p + h2p - 360) / 2)
    T = 1 - 0.17 * math.cos(math.radians(hbp - 30)) + 0.24 * math.cos(math.radians(2 * hbp)) + 0.32 * math.cos(math.radians(3 * hbp + 6)) - 0.2 * math.cos(math.radians(4 * hbp - 63))
    SL = 1 + 0.015 * (Lbp - 50) ** 2 / math.sqrt(20 + (Lbp - 50) ** 2)
    SC, SH = 1 + 0.045 * Cbp, 1 + 0.015 * Cbp * T
    RT = -2 * math.sqrt(Cbp ** 7 / (Cbp ** 7 + 25 ** 7)) * math.sin(math.radians(60 * math.exp(-(((hbp - 275) / 25) ** 2))))
    return math.sqrt((dLp / SL) ** 2 + (dCp / SC) ** 2 + (dHp / SH) ** 2 + RT * (dCp / SC) * (dHp / SH))


def normalise(mask):
    """Crops a boolean silhouette to its box, scales it to PX tall, centres it on a canvas."""
    ys, xs = np.nonzero(mask)
    if len(ys) == 0:
        return np.zeros((PX, PX), bool)
    crop = Image.fromarray((mask[ys.min():ys.max() + 1, xs.min():xs.max() + 1] * 255).astype(np.uint8))
    s = PX / crop.height
    crop = crop.resize((max(1, round(crop.width * s)), PX), Image.NEAREST)
    canvas = Image.new("L", (PX, PX), 0)
    canvas.paste(crop, ((PX - crop.width) // 2, 0))
    return np.array(canvas) > 127


def iou(a, b):
    return float((a & b).sum() / max(1, (a | b).sum()))


def reference_scene(path):
    data = path.read_bytes()
    if path.suffix == ".zip":
        with zipfile.ZipFile(path) as z:
            data = z.read("Assembly.glb")
    return trimesh.load(io.BytesIO(data), file_type="glb")


def reference_views(scene):
    """Front and side silhouettes (front: x right, y up, seen from +z; side: z right, y up),
    the front colours by area, and the height in mm."""
    tris, cols = [], []
    for node in scene.graph.nodes_geometry:
        tf, gname = scene.graph[node]
        g = scene.geometry[gname]
        v = trimesh.transform_points(g.vertices, tf)
        rgb = [200, 200, 200]
        try:
            m = g.visual.material
            c = getattr(m, "baseColorFactor", None)
            if c is None and hasattr(m, "main_color"):
                c = m.main_color
            if c is not None:
                c = np.asarray(c, float)
                rgb = list((c[:3] * (255 if c.max() <= 1.0 else 1)).astype(int))
        except Exception:
            pass
        t = v[g.faces]
        tris.append(t)
        cols.append(np.tile(rgb, (len(t), 1)))
    T = np.concatenate(tris)
    C = np.concatenate(cols)
    lo, hi = T.reshape(-1, 3).min(0), T.reshape(-1, 3).max(0)
    unit = 1000.0 if (hi - lo).max() < 2.0 else 1.0  # metres → mm
    height = (hi[1] - lo[1]) * unit
    res = 1400 / (hi[1] - lo[1])

    def draw(axes, colour, depth_axis):
        w = int((hi[axes[0]] - lo[axes[0]]) * res) + 4
        h = int((hi[1] - lo[1]) * res) + 4
        im = Image.new("RGB", (w, h), (0, 0, 0))
        mask = Image.new("L", (w, h), 0)
        d, dm = ImageDraw.Draw(im), ImageDraw.Draw(mask)
        order = np.argsort(T[:, :, depth_axis].mean(1)) if colour else range(len(T))
        for k in order:
            p = [((q[axes[0]] - lo[axes[0]]) * res + 2, (hi[1] - q[1]) * res + 2) for q in T[k]]
            if colour:
                d.polygon(p, fill=tuple(int(c) for c in C[k]))
            dm.polygon(p, fill=255)
        return np.array(mask) > 127, np.array(im)

    front, front_rgb = draw((0, 2), True, 2)
    side, _ = draw((2, 1), False, 0)
    # Front colours by area.
    px = front_rgb[front]
    keys, counts = np.unique((px // 8) * 8 + 4, axis=0, return_counts=True)
    colours = [(tuple(int(x) for x in k), int(n)) for k, n in zip(keys, counts) if n > counts.sum() * 0.005]
    return front, side, colours, height


def build_views(session, rgb=False):
    im = np.array(Image.open(session / "render.png").convert("RGB")).astype(int)

    def tile(col, row):
        x0, y0 = col * (TILE_W + 1), row * (TILE_H + 1) + LABEL
        t = im[y0:y0 + TILE_H - LABEL - 2, x0 + 2:x0 + TILE_W - 2]
        return np.abs(t - BG).sum(-1) > 24, t

    (f, frgb), (sd, _) = tile(0, 0), tile(1, 0)
    return (f, sd, frgb) if rgb else (f, sd)


def picture_subject(path):
    """The picture's subject: pixels that differ from the border's median colour."""
    im = np.array(Image.open(path).convert("RGBA")).astype(int)
    rgb = im[..., :3]
    border = np.concatenate([rgb[0], rgb[-1], rgb[:, 0], rgb[:, -1]])
    bg = np.median(border, axis=0)
    return (np.abs(rgb - bg).max(-1) > 38) & (im[..., 3] > 127), rgb


def lab_array(rgb):
    c = rgb / 255.0
    c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    x = (c @ np.array([0.4124, 0.3576, 0.1805])) / 0.95047
    y = c @ np.array([0.2126, 0.7152, 0.0722])
    z = (c @ np.array([0.0193, 0.1192, 0.9505])) / 1.08883
    f = lambda t: np.where(t > 216 / 24389, np.cbrt(t), (24389 / 27 * t + 16) / 116)
    fx, fy, fz = f(x), f(y), f(z)
    return np.stack([116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)], -1)


def block_colours(mask, rgb, n=24):
    """Crop to the mask's box and average the subject's colour in n x n blocks."""
    ys, xs = np.nonzero(mask)
    m = mask[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    c = rgb[ys.min():ys.max() + 1, xs.min():xs.max() + 1].astype(float)
    h, w = m.shape
    out = np.zeros((n, n, 3))
    cover = np.zeros((n, n))
    for i in range(n):
        for j in range(n):
            bm = m[i * h // n:(i + 1) * h // n, j * w // n:(j + 1) * w // n]
            bc = c[i * h // n:(i + 1) * h // n, j * w // n:(j + 1) * w // n]
            if bm.size and bm.mean() > 0.5:
                out[i, j] = bc[bm].mean(0)
                cover[i, j] = 1
    return out, cover > 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("session", type=Path)
    ap.add_argument("--reference", type=Path, default=R05)
    ap.add_argument("--out", type=Path)
    a = ap.parse_args()
    report = json.loads((a.session / "report.json").read_text())
    ref_front, ref_side, ref_colours, ref_h = reference_views(reference_scene(a.reference))
    ref_parts = 43
    b_front, b_side = build_views(a.session)
    rf, rs, bf, bs = normalise(ref_front), normalise(ref_side), normalise(b_front), normalise(b_side)
    front = iou(rf, bf)
    side = max(iou(rs, bs), iou(rs, bs[:, ::-1]))
    h = float(report["size_mm"][2])
    size = max(0.0, 1 - abs(math.log2(h / ref_h)))
    parts = int(report["parts"])
    part_score = 1.0 if parts <= ref_parts else max(0.0, 1 - math.log(parts / ref_parts) / math.log(10))
    # Picture-matched print colours are session-specific and encode their RGB in the name.
    table = (Path(__file__).resolve().parent.parent / "crates/sf-core/src/color.rs").read_text()
    palette = {int(c): int(h, 16) for c, h in re.findall(r"\((\d+), \"[^\"]+\", 0x([0-9A-Fa-f]{6})", table)}
    names, rgbs = [], []
    for c in report.get("colors", []):
        names.append(c.get("color"))
        hx = palette.get(int(c.get("code", -1)))
        if hx is None:
            match = re.fullmatch(r"Picture \d+ \(([0-9A-Fa-f]{6})\)", c.get("color") or "")
            if match:
                hx = int(match.group(1), 16)
        if hx is not None:
            rgbs.append(((hx >> 16) & 255, (hx >> 8) & 255, hx & 255))
    total = sum(n for _, n in ref_colours)
    if rgbs:
        de = sum(n * min(ciede2000(srgb_to_lab(rc), srgb_to_lab(bc)) for bc in rgbs) for rc, n in ref_colours) / total
        colour = max(0.0, 1 - de / 30)
    else:
        de, colour = float("nan"), 0.0
    score = 0.40 * front + 0.15 * side + 0.15 * size + 0.15 * part_score + 0.15 * colour
    # Against the session's own picture.
    pic_front, pic_rgb = picture_subject(a.session / "source.png")
    _, _, b_rgb = build_views(a.session, rgb=True)
    pfront = iou(normalise(pic_front), bf)
    try:
        target_h = float((a.session / "height.txt").read_text().strip())
    except (OSError, ValueError):
        target_h = 165.0
    psize = max(0.0, 1 - abs(math.log2(h / target_h)))
    pc, pm = block_colours(pic_front, pic_rgb)
    # Colours are read from the unlit front (`render_flat.png`, written with every sheet) when
    # there is one, so lighting and outlines don't count against the build; else the lit render.
    flat_png = a.session / "render_flat.png"
    if flat_png.exists():
        flat = np.array(Image.open(flat_png).convert("RGB")).astype(int)
        flat_mask = np.abs(flat - BG).sum(-1) > 24
        bc, bm = block_colours(flat_mask, flat)
    else:
        bc, bm = block_colours(b_front, b_rgb)
    both = pm & bm
    pde = float(np.linalg.norm(lab_array(pc[both]) - lab_array(bc[both]), axis=-1).mean()) if both.any() else float("nan")
    pcolour = 0.0 if math.isnan(pde) else max(0.0, 1 - pde / 30)
    pscore = 0.45 * pfront + 0.15 * side + 0.10 * psize + 0.15 * part_score + 0.15 * pcolour
    result = {
        "score": round(score, 3), "front_iou": round(front, 3), "side_iou": round(side, 3),
        "height_mm": round(h, 1), "reference_height_mm": round(ref_h, 1), "size": round(size, 3),
        "parts": parts, "reference_parts": ref_parts, "parts_score": round(part_score, 3),
        "colour_de": None if math.isnan(de) else round(de, 1), "colour": round(colour, 3), "colours": names,
        "picture_score": round(pscore, 3), "picture_front_iou": round(pfront, 3), "target_height_mm": target_h,
        "picture_size": round(psize, 3), "picture_colour_de": None if math.isnan(pde) else round(pde, 1),
        "picture_colour": round(pcolour, 3),
    }
    print(json.dumps(result, indent=1))
    if a.out:
        def pic(m, tint):
            out = np.full(m.shape + (3,), 255, np.uint8)
            out[m] = tint
            return out
        over = np.full(rf.shape + (3,), 255, np.uint8)
        over[rf & ~bf] = (230, 120, 110)
        over[bf & ~rf] = (110, 150, 230)
        over[rf & bf] = (120, 120, 120)
        over_s = np.full(rs.shape + (3,), 255, np.uint8)
        over_s[rs & ~bs] = (230, 120, 110)
        over_s[bs & ~rs] = (110, 150, 230)
        over_s[rs & bs] = (120, 120, 120)
        row = np.concatenate([pic(rf, (90, 90, 90)), pic(bf, (90, 90, 90)), over, over_s], 1)
        Image.fromarray(row).save(a.out)
    return result


if __name__ == "__main__":
    main()
