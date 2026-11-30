//! Face plates on side studs: flat printed plates (a leaf mask, a nose, an emblem) clipped
//! onto the front of a printed body, the way the hand-made "Leaf Sprout R05" kit carries its
//! leaves.
//!
//! The joint is R05's: a **side stud** on the outer wall of a body brick (a hollow stud
//! standing [`SIDE_STUD_HEIGHT`] out of the wall, its centre [`SIDE_STUD_BELOW_TOP`] under the
//! brick's top, in the middle of a grid column), and a blind **socket** in the back of the
//! plate. The plate's back stands [`SIDE_GAP`] off the wall. A plate laid over other plates
//! (layer 1) stands forward on **bosses**: cylinders from its back to the body that carry its
//! sockets.
//!
//! [`FacePlate`] is a plate's whole geometry in its **print frame** (mm): `x` right, `y` up
//! (as on the model's front), `z` out of the front, the sockets' mouths (the boss tips, or
//! the plate's back when it has no bosses) on `z = 0`. It prints face up, lying on that
//! plane. `sf-custom` builds the print from it; [`FacePlate::display_mesh`] is the quick
//! mesh the engine shows.

use crate::placement::Rot;
use serde::{Deserialize, Serialize};

/// Radius of a side stud, mm (a stud's 4.8 mm).
pub const SIDE_STUD_RADIUS: f64 = 2.40;
/// How far a side stud stands out of the wall, mm.
pub const SIDE_STUD_HEIGHT: f64 = 1.60;
/// Where the side stud's straight part ends and its tip taper starts, mm from the wall.
pub const SIDE_STUD_STRAIGHT: f64 = 1.38;
/// The side stud's radius at its tip, mm.
pub const SIDE_STUD_TIP_RADIUS: f64 = 2.33;
/// How far the side stud's solid reaches back into the wall (so it fuses), mm.
pub const SIDE_STUD_EMBED: f64 = 0.35;
/// Radius of the side stud's bore (Ø3.2, a bar fits), mm. It runs from the tip through the
/// wall into the brick's hollow.
pub const SIDE_STUD_BORE_RADIUS: f64 = 1.6;
/// Height of a side stud's centre under its brick's top face, mm.
pub const SIDE_STUD_BELOW_TOP: f64 = 4.0;
/// Gap between the body's wall and a plate's back (or a boss tip), mm.
pub const SIDE_GAP: f64 = 0.16;
/// Diametral fit of a socket over its stud, mm.
pub const SOCKET_FIT: f64 = 0.08;
/// Socket radius: the stud's plus half the fit, mm.
pub const SOCKET_RADIUS: f64 = SIDE_STUD_RADIUS + SOCKET_FIT / 2.0;
/// Socket depth from its mouth, mm.
pub const SOCKET_DEPTH: f64 = 2.16;
/// How much wider than the socket its mouth's lead-in is, mm (per side).
pub const SOCKET_LEAD: f64 = 0.28;
/// Material kept round a socket inside the plate's outline, mm.
pub const SOCKET_MARGIN: f64 = 1.0;
/// Radius of the bosses a layer-1 plate stands on, mm.
pub const BOSS_RADIUS: f64 = 4.22;
/// Room kept between a boss and the outline of a plate under its plate, mm.
pub const BOSS_CLEAR: f64 = 0.3;
/// Gap between a layer-1 plate's back and the front of the plates under it, mm.
pub const LAYER_GAP: f64 = 0.2;
/// How far a printed brick's walls are pulled in from the grid lines, mm (the split-fit
/// profile's `clearance`).
pub const BRICK_CLEARANCE: f64 = 0.1;
/// The thinnest plate: a socket and a floor over it, mm.
pub const MIN_THICKNESS: f64 = 3.6;
/// The thickest plate, mm.
pub const MAX_THICKNESS: f64 = 10.0;
/// The default plate thickness, mm.
pub const DEFAULT_THICKNESS: f64 = 4.0;

/// Which wall of a brick a side stud stands on, in the brick's local frame: `Front` faces
/// `−lz` (the model's front, toward the viewer, when the brick is not turned), `Back` `+lz`,
/// `Left` `−lx`, `Right` `+lx`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    Front,
    Back,
    Left,
    Right,
}

impl Face {
    /// The outward normal `(x, z)` in the local frame.
    pub fn normal(self) -> (i32, i32) {
        match self {
            Face::Front => (0, -1),
            Face::Back => (0, 1),
            Face::Left => (-1, 0),
            Face::Right => (1, 0),
        }
    }

    /// The face whose outward normal is `(x, z)` (an axis unit vector).
    pub fn from_normal(n: (i32, i32)) -> Option<Face> {
        match n {
            (0, -1) => Some(Face::Front),
            (0, 1) => Some(Face::Back),
            (-1, 0) => Some(Face::Left),
            (1, 0) => Some(Face::Right),
            _ => None,
        }
    }

    /// The face after turning the part by `rot` (as `Placement::local_to_grid` turns cells).
    pub fn rotated(self, rot: Rot) -> Face {
        let (x, z) = self.normal();
        // `Rot::apply` works on doubled coordinates; directions scale the same.
        Face::from_normal(rot.apply(x, z)).expect("a quarter turn keeps an axis direction on an axis")
    }
}

/// A side stud on a printed brick's wall: the column it stands on (local, like
/// `CustomDef::cells`), the wall it stands out of, and its centre's height under the brick's
/// top face (mm).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SideStud {
    pub cell: (u8, u8),
    pub face: Face,
    pub below_top_mm: f32,
}

/// A groove engraved in a plate's front: a polyline (print frame, mm) `width` wide and
/// `depth` deep under the surface it crosses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceLine {
    pub points: Vec<[f64; 2]>,
    pub width: f64,
    pub depth: f64,
}

/// A dot on a plate's front: raised 0.6 mm, or sunk 0.6 mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceDot {
    pub at: [f64; 2],
    pub diameter: f64,
    pub raised: bool,
}

/// How high a raised dot stands, and how deep a sunk one goes, mm.
pub const DOT_RELIEF: f64 = 0.6;

/// A face plate's geometry, in its print frame (see the module docs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacePlate {
    /// The outline, counter-clockwise, mm.
    pub outline: Vec<[f64; 2]>,
    /// Thickness from back to the top of the pillow, mm.
    pub thickness: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<FaceLine>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dots: Vec<FaceDot>,
    /// Socket centres, mm.
    pub sockets: Vec<[f64; 2]>,
    /// Length of the bosses carrying the sockets, from the sockets' mouths (z = 0) to the
    /// plate's back; 0 when the plate lies on the body.
    #[serde(default)]
    pub boss: f64,
}

/// One slab of a plate: `[z0, z1]` (print frame) and the scale of the outline about its
/// centroid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slab {
    pub z0: f64,
    pub z1: f64,
    pub scale: f64,
}

impl FacePlate {
    /// The full-outline slab's top: under it the plate is a flat slab (deep enough for a
    /// socket and a floor), over it the front is pillowed.
    pub fn base(&self) -> f64 {
        (self.thickness - 1.2).max(3.2).min(self.thickness)
    }

    /// The deepest a groove may go under the base (so a socket keeps a floor), mm.
    pub fn max_groove_depth(&self) -> f64 {
        (self.base() - SOCKET_DEPTH - 0.25).max(0.2)
    }

    /// The outline's area (positive) and centroid.
    pub fn centroid(&self) -> [f64; 2] {
        centroid(&self.outline)
    }

    /// The outline's "radius": that of a disc of the same area.
    pub fn radius(&self) -> f64 {
        (area(&self.outline).abs() / std::f64::consts::PI).sqrt()
    }

    /// The slabs from back to front: a 0.4 mm bevel at the back, the full outline up to
    /// [`FacePlate::base`], then three pillow slabs shrinking toward the front (stacked
    /// outlines scaled about the centroid, as R05's leaves are). The plate's back is at
    /// `z = boss`.
    pub fn slabs(&self) -> Vec<Slab> {
        let r = self.radius().max(1.0);
        let z = self.boss;
        let base = self.base();
        let s = |inset: f64| (1.0 - inset / r).clamp(0.3, 1.0);
        let mut out = vec![Slab { z0: z, z1: z + 0.4, scale: s(0.45) }, Slab { z0: z + 0.4, z1: z + base, scale: 1.0 }];
        let pillow = self.thickness - base;
        if pillow > 1e-6 {
            for (k, inset) in [0.5, 1.4, 2.8].into_iter().enumerate() {
                let z0 = z + base + pillow * k as f64 / 3.0;
                out.push(Slab { z0, z1: z0 + pillow / 3.0, scale: s(inset) });
            }
        }
        out
    }

    /// The outline of a slab.
    pub fn slab_outline(&self, slab: &Slab) -> Vec<[f64; 2]> {
        let c = self.centroid();
        self.outline.iter().map(|p| [c[0] + (p[0] - c[0]) * slab.scale, c[1] + (p[1] - c[1]) * slab.scale]).collect()
    }

    /// The height of the front surface over `p` (print frame), or `None` outside the plate:
    /// the top of the highest slab in the unbroken stack over `p` (from the full slab up).
    pub fn surface_at(&self, p: [f64; 2]) -> Option<f64> {
        let slabs = self.slabs();
        let mut top = None;
        for s in slabs.iter().skip(1) {
            if point_in_polygon(p, &self.slab_outline(s)) {
                top = Some(s.z1);
            } else {
                break;
            }
        }
        top
    }

    /// The front's z (the plate's back plus its thickness).
    pub fn front(&self) -> f64 {
        self.boss + self.thickness
    }

    /// Vertices before the engraved-line markers in the display mesh.
    pub fn display_marking_start(&self) -> usize {
        let bosses = if self.boss > 0.0 { self.sockets.len() } else { 0 };
        let dots = self.dots.iter().filter(|d| d.raised && self.surface_at(d.at).is_some()).count();
        self.slabs().len() * self.outline.len() * 2 + (bosses + dots) * 48
    }

    /// A display mesh: each slab a closed prism, a cylinder per boss and per raised dot
    /// (grooves, sunk dots and sockets are left out). Vertices in the print frame (mm);
    /// counter-clockwise outside faces.
    pub fn display_mesh(&self) -> (Vec<[f64; 3]>, Vec<u32>) {
        let mut pos: Vec<[f64; 3]> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        let mut outline = self.outline.clone();
        if area(&outline) < 0.0 {
            outline.reverse();
        }
        let tris = triangulate(&outline);
        let c = self.centroid();
        for s in self.slabs() {
            let ring: Vec<[f64; 2]> =
                outline.iter().map(|p| [c[0] + (p[0] - c[0]) * s.scale, c[1] + (p[1] - c[1]) * s.scale]).collect();
            prism(&mut pos, &mut idx, &ring, &tris, s.z0, s.z1);
        }
        let circle = |at: [f64; 2], r: f64| -> Vec<[f64; 2]> {
            (0..24)
                .map(|k| {
                    let a = k as f64 / 24.0 * std::f64::consts::TAU;
                    [at[0] + r * a.cos(), at[1] + r * a.sin()]
                })
                .collect()
        };
        let fan: Vec<[usize; 3]> = (1..23).map(|k| [0, k, k + 1]).collect();
        if self.boss > 0.0 {
            for &s in &self.sockets {
                prism(&mut pos, &mut idx, &circle(s, BOSS_RADIUS), &fan, 0.0, self.boss + 0.3);
            }
        }
        for d in self.dots.iter().filter(|d| d.raised) {
            if let Some(top) = self.surface_at(d.at) {
                prism(&mut pos, &mut idx, &circle(d.at, d.diameter / 2.0), &fan, top - 0.2, top + DOT_RELIEF);
            }
        }
        // Grooves (eyes, veins, mouths) as thin strips on the surface, in pieces of at most
        // 2 mm so each follows the pillow's step under it. The renderer shades these
        // markers darker. The print file cuts the actual grooves.
        let quad: Vec<[usize; 3]> = vec![[0, 1, 2], [0, 2, 3]];
        for line in &self.lines {
            let h = line.width / 2.0;
            for w in line.points.windows(2) {
                let (a, b) = (w[0], w[1]);
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                if len < 1e-6 {
                    continue;
                }
                let (ux, uy) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
                let pieces = (len / 2.0).ceil().max(1.0) as usize;
                for k in 0..pieces {
                    let t0 = k as f64 / pieces as f64;
                    let t1 = (k + 1) as f64 / pieces as f64;
                    let p0 = [a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0];
                    let p1 = [a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1];
                    let mid = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0];
                    let Some(top) = self.surface_at(mid) else { continue };
                    // A little past each end, so pieces meet without gaps.
                    let (e0, e1) = ([p0[0] - ux * h, p0[1] - uy * h], [p1[0] + ux * h, p1[1] + uy * h]);
                    let ring = vec![
                        [e0[0] + uy * h, e0[1] - ux * h],
                        [e1[0] + uy * h, e1[1] - ux * h],
                        [e1[0] - uy * h, e1[1] + ux * h],
                        [e0[0] - uy * h, e0[1] + ux * h],
                    ];
                    prism(&mut pos, &mut idx, &ring, &quad, top - 0.2, top + 0.15);
                }
            }
        }
        (pos, idx)
    }
}

/// A closed prism over `ring` (counter-clockwise) from `z0` to `z1`, caps from `tris`.
fn prism(pos: &mut Vec<[f64; 3]>, idx: &mut Vec<u32>, ring: &[[f64; 2]], tris: &[[usize; 3]], z0: f64, z1: f64) {
    let n = ring.len();
    let b = pos.len() as u32;
    pos.extend(ring.iter().map(|p| [p[0], p[1], z0]));
    pos.extend(ring.iter().map(|p| [p[0], p[1], z1]));
    for t in tris {
        // Bottom faces −z: reversed; top faces +z.
        idx.extend([b + t[0] as u32, b + t[2] as u32, b + t[1] as u32]);
        idx.extend([b + n as u32 + t[0] as u32, b + n as u32 + t[1] as u32, b + n as u32 + t[2] as u32]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (a0, a1, b0, b1) = (b + i as u32, b + j as u32, b + (n + i) as u32, b + (n + j) as u32);
        idx.extend([a0, a1, b1, a0, b1, b0]);
    }
}

// ---------------------------------------------------------------- plane geometry

/// Signed area of a polygon (positive counter-clockwise).
pub fn area(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        a[0] * b[1] - b[0] * a[1]
    }).sum::<f64>()
        / 2.0
}

/// A polygon's centroid (its vertices' mean when it has no area).
pub fn centroid(poly: &[[f64; 2]]) -> [f64; 2] {
    let a = area(poly);
    let n = poly.len();
    if a.abs() < 1e-12 {
        let k = n.max(1) as f64;
        return [poly.iter().map(|p| p[0]).sum::<f64>() / k, poly.iter().map(|p| p[1]).sum::<f64>() / k];
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        let c = p[0] * q[1] - q[0] * p[1];
        cx += (p[0] + q[0]) * c;
        cy += (p[1] + q[1]) * c;
    }
    [cx / (6.0 * a), cy / (6.0 * a)]
}

/// Is `p` inside `poly` (even-odd rule)?
pub fn point_in_polygon(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let n = poly.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Distance from `p` to the segment `a`–`b`.
pub fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}

/// Distance from `p` to a polygon's boundary.
pub fn edge_distance(p: [f64; 2], poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| segment_distance(p, poly[i], poly[(i + 1) % n])).fold(f64::INFINITY, f64::min)
}

/// Do segments `a`–`b` and `c`–`d` cross (properly, or touching)?
pub fn segments_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0)) && d1 != 0.0 && d2 != 0.0 && d3 != 0.0 && d4 != 0.0
}

/// Whether a closed polygon crosses itself (non-neighbouring edges cross).
pub fn self_intersects(poly: &[[f64; 2]]) -> bool {
    let n = poly.len();
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if segments_cross(poly[i], poly[(i + 1) % n], poly[j], poly[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

/// Whether two polygons overlap (an edge crosses, or one holds a vertex of the other).
pub fn polygons_overlap(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    let (na, nb) = (a.len(), b.len());
    for i in 0..na {
        for j in 0..nb {
            if segments_cross(a[i], a[(i + 1) % na], b[j], b[(j + 1) % nb]) {
                return true;
            }
        }
    }
    a.iter().any(|&p| point_in_polygon(p, b)) || b.iter().any(|&p| point_in_polygon(p, a))
}

/// A closed cavalier polyline through `p`, counter-clockwise.
fn pline(p: &[[f64; 2]]) -> cavalier_contours::polyline::Polyline<f64> {
    use cavalier_contours::polyline::{PlineSourceMut, Polyline};
    let mut pl = Polyline::new_closed();
    let pts: Vec<[f64; 2]> = if area(p) >= 0.0 { p.to_vec() } else { p.iter().rev().copied().collect() };
    for q in pts {
        pl.add(q[0], q[1], 0.0);
    }
    pl
}

/// Points of a polyline (arcs replaced by chords within 0.05 mm), counter-clockwise.
fn pline_points(pl: &cavalier_contours::polyline::Polyline<f64>) -> Vec<[f64; 2]> {
    use cavalier_contours::polyline::PlineSource;
    let flat = pl.arcs_to_approx_lines(0.05).unwrap_or_else(|| pl.clone());
    let pts: Vec<[f64; 2]> = flat.iter_vertexes().map(|v| [v.x, v.y]).collect();
    if area(&pts) < 0.0 { pts.into_iter().rev().collect() } else { pts }
}

/// `a` less `b` grown by `gap` mm: the largest piece left (counter-clockwise), or `None` when
/// nothing is left or the cut would leave a hole inside `a` (a plate is one outline).
pub fn subtract(a: &[[f64; 2]], b: &[[f64; 2]], gap: f64) -> Option<Vec<[f64; 2]>> {
    use cavalier_contours::polyline::{BooleanOp, PlineSource};
    let pa = pline(a);
    let mut pb = pline(b);
    if gap > 0.0 {
        // Grow `b`: of the two offsets, the one with more area.
        pb = [gap, -gap]
            .into_iter()
            .flat_map(|d| pb.parallel_offset(d))
            .max_by(|x, y| x.area().abs().total_cmp(&y.area().abs()))
            .filter(|g| g.area().abs() > pb.area().abs())?;
    }
    let r = pa.boolean(&pb, BooleanOp::Not);
    if !r.neg_plines.is_empty() {
        return None;
    }
    r.pos_plines
        .iter()
        .map(|p| pline_points(&p.pline))
        .filter(|p| p.len() >= 3)
        .max_by(|x, y| area(x).total_cmp(&area(y)))
}

/// A circle as a polygon of `n` points, counter-clockwise.
pub fn circle(c: [f64; 2], r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|i| {
        let t = std::f64::consts::TAU * i as f64 / n as f64;
        [c[0] + r * t.cos(), c[1] + r * t.sin()]
    }).collect()
}

/// Triangulates a simple counter-clockwise polygon by ear clipping (indices into `poly`).
pub fn triangulate(poly: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let mut v: Vec<usize> = (0..poly.len()).collect();
    let mut out = Vec::new();
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut guard = 0;
    while v.len() > 3 && guard < 10 * poly.len() * poly.len() + 10 {
        guard += 1;
        let n = v.len();
        let mut clipped = false;
        for k in 0..n {
            let (i0, i1, i2) = (v[(k + n - 1) % n], v[k], v[(k + 1) % n]);
            let (a, b, c) = (poly[i0], poly[i1], poly[i2]);
            if cross(a, b, c) <= 1e-12 {
                continue;
            }
            let inside = v.iter().any(|&m| {
                if m == i0 || m == i1 || m == i2 {
                    return false;
                }
                let p = poly[m];
                cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
            });
            if inside {
                continue;
            }
            out.push([i0, i1, i2]);
            v.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            // Degenerate leftovers (collinear runs): fan the rest.
            break;
        }
    }
    for k in 1..v.len().saturating_sub(1) {
        out.push([v[0], v[k], v[k + 1]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(s: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [s, 0.0], [s, s], [0.0, s]]
    }

    #[test]
    fn faces_turn_with_the_part() {
        // Turn 1 maps +x → −z, so a front (−z) stud ends up on the grid's −x side.
        assert_eq!(Face::Front.rotated(Rot(0)), Face::Front);
        assert_eq!(Face::Front.rotated(Rot(1)), Face::Left);
        assert_eq!(Face::Front.rotated(Rot(2)), Face::Back);
        assert_eq!(Face::Right.rotated(Rot(1)), Face::Front);
        for f in [Face::Front, Face::Back, Face::Left, Face::Right] {
            assert_eq!(f.rotated(Rot(1)).rotated(Rot(3)), f);
        }
    }

    #[test]
    fn subtract_trims_a_seam_and_notches_but_refuses_a_hole() {
        let sq = square(10.0);
        // A neighbour overlapping the right 2 mm: 0.3 mm gap → 7.7 mm wide.
        let right: Vec<[f64; 2]> = sq.iter().map(|p| [p[0] + 8.0, p[1]]).collect();
        let t = subtract(&sq, &right, 0.3).unwrap();
        assert!((area(&t) - 77.0).abs() < 0.5, "{}", area(&t));
        assert!(t.iter().all(|p| p[0] <= 7.7 + 1e-6));
        // A disc on the edge cuts a notch; one inside would leave a hole.
        let notch = subtract(&sq, &circle([10.0, 5.0], 2.0, 32), 0.0).unwrap();
        assert!(area(&notch) < 100.0 - 5.0 && area(&notch) > 90.0, "{}", area(&notch));
        assert!(subtract(&sq, &circle([5.0, 5.0], 2.0, 32), 0.0).is_none());
        // Nothing left.
        assert!(subtract(&sq, &square(20.0), 0.0).is_none());
    }

    #[test]
    fn plane_helpers() {
        let sq = square(10.0);
        assert!((area(&sq) - 100.0).abs() < 1e-9);
        assert_eq!(centroid(&sq), [5.0, 5.0]);
        assert!(point_in_polygon([5.0, 5.0], &sq) && !point_in_polygon([11.0, 5.0], &sq));
        assert!((edge_distance([5.0, 2.0], &sq) - 2.0).abs() < 1e-9);
        assert!(!self_intersects(&sq));
        assert!(self_intersects(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]]));
        let moved: Vec<[f64; 2]> = sq.iter().map(|p| [p[0] + 9.0, p[1]]).collect();
        assert!(polygons_overlap(&sq, &moved));
        let apart: Vec<[f64; 2]> = sq.iter().map(|p| [p[0] + 11.0, p[1]]).collect();
        assert!(!polygons_overlap(&sq, &apart));
        // An L triangulates into n − 2 triangles covering its area.
        let l = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];
        let t = triangulate(&l);
        assert_eq!(t.len(), 4);
        let sum: f64 = t.iter().map(|t| area(&[l[t[0]], l[t[1]], l[t[2]]])).sum();
        assert!((sum - 3.0).abs() < 1e-9);
    }

    #[test]
    fn plate_slabs_and_display_mesh_are_closed() {
        let p = FacePlate {
            outline: (0..32)
                .map(|k| {
                    let a = k as f64 / 32.0 * std::f64::consts::TAU;
                    [10.0 * a.cos(), 8.0 * a.sin()]
                })
                .collect(),
            thickness: 4.0,
            lines: Vec::new(),
            dots: vec![FaceDot { at: [2.0, 2.0], diameter: 1.5, raised: true }],
            sockets: vec![[0.0, 0.0]],
            boss: 4.5,
        };
        let slabs = p.slabs();
        assert_eq!(slabs[0].z0, 4.5);
        assert!((slabs.last().unwrap().z1 - p.front()).abs() < 1e-9);
        assert!(p.surface_at([0.0, 0.0]).is_some_and(|z| (z - p.front()).abs() < 1e-9));
        assert!(p.surface_at([30.0, 0.0]).is_none());
        let (pos, idx) = p.display_mesh();
        // Every edge is shared by exactly two triangles, in opposite directions.
        let mut edges = std::collections::HashMap::new();
        for t in idx.chunks(3) {
            for k in 0..3 {
                *edges.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
        for (&(a, b), &n) in &edges {
            assert_eq!(n, 1);
            assert_eq!(edges.get(&(b, a)), Some(&1), "open edge {a}-{b}");
        }
        assert!(pos.iter().all(|v| v[2] >= -1e-9 && v[2] <= p.front() + DOT_RELIEF + 1e-9));
    }
}
