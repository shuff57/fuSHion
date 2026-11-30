//! Split tubes, root cones, lined walls and flared studs: the fits confirmed by test prints
//! (2026-11-25), as [`StudProfile::split_fit`](crate::StudProfile::split_fit) builds them.
//!
//! * **L2 tubes.** Each tube between four studs is slit across (along Y) from its open end
//!   up to `root` under the top, so its two halves spring apart round the studs it grips.
//!   Where it hangs from the top a **cone** (cone L) widens it to stiffen the root: at most
//!   `cone_height` tall (and always above the reach of a stud pushed in from below, so it
//!   never touches one), growing `cone_grow`, but never closer than `cone_gap` to the next
//!   tube's cone.
//! * **E3 walls.** A stud with no tube at any of its cell's corners (every stud of a 1-wide
//!   brick, the arms of a footprint) is held by the walls instead: each wall of such a cell
//!   is lined on the inside so it stands `wall_grip` into a stud of the profile's
//!   `stud_diameter`, with a lead-in `lead_in` across and `lead_in_height` tall at the
//!   bottom.
//! * **X2 studs** ([`StudStyle::Flared`]): a groove round each stud, the stud itself (neck,
//!   flare, tip, bore), then the slits that split it into fingers.
//!
//! Each stage's volume is worked out here in closed form (or by Simpson's rule on an exact
//! integrand), as for every other stage of a build.

use crate::plan::{OVERRUN, cmd, disk_in_strip, extrude, finish, polyline, round6, simpson, sketch};
use crate::shape::P2;
use crate::{CustomError, Result, StudProfile, StudStyle};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// How far a stud pushed in from below can reach up into a hollow, mm (a LEGO stud is 1.7,
/// Slant 3D's 1.8). Cones start at least [`CONE_CLEAR`] above this.
pub const STUD_REACH: f64 = 1.8;
/// Room kept between a stud's reach and the foot of a cone, mm.
pub const CONE_CLEAR: f64 = 0.4;
/// The shortest cone worth making, mm.
const MIN_CONE: f64 = 0.5;

/// Split tubes, cones and lined walls, in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplitSpec {
    /// Width of the slit across each tube.
    pub slit: f64,
    /// Longest unslit length at the top of a tube; a short hollow keeps a third of its
    /// height unslit instead.
    pub root: f64,
    /// Tallest cone at a tube's root.
    pub cone_height: f64,
    /// How much a cone widens a tube's radius at the top.
    pub cone_grow: f64,
    /// Smallest gap kept between the cones of neighbouring tubes.
    pub cone_gap: f64,
    /// How far a lined wall reaches into a stud of the profile's diameter, per side.
    pub wall_grip: f64,
    /// How much wider than the lined hollow its mouth is, per side.
    pub lead_in: f64,
    /// How tall the lead-in is.
    pub lead_in_height: f64,
}

impl SplitSpec {
    /// The confirmed fits: tubes slit 0.75 mm to 2.15 mm under the top, a cone up to
    /// 4.0 mm tall growing 0.6 mm (capped 0.24 mm from the next), walls lined 0.15 mm into
    /// the stud with a 0.2 × 0.4 mm lead-in.
    pub fn l2_e3() -> Self {
        Self {
            slit: 0.75,
            root: 2.15,
            cone_height: 4.0,
            cone_grow: 0.6,
            cone_gap: 0.24,
            wall_grip: 0.15,
            lead_in: 0.2,
            lead_in_height: 0.4,
        }
    }

    /// Checks the numbers against the profile they go with.
    pub fn validate(&self, p: &StudProfile) -> Result<()> {
        let bad = |why: String| Err(CustomError::InvalidProfile(why));
        let named = [
            ("slit", self.slit),
            ("root", self.root),
            ("cone_height", self.cone_height),
            ("cone_grow", self.cone_grow),
            ("cone_gap", self.cone_gap),
            ("lead_in", self.lead_in),
            ("lead_in_height", self.lead_in_height),
        ];
        for (name, v) in named {
            if !(v.is_finite() && v > 0.0) {
                return bad(format!("{name} must be a positive number of mm, got {v}"));
            }
        }
        if !(self.wall_grip.is_finite() && (0.0..=0.5).contains(&self.wall_grip)) {
            return bad(format!("wall_grip must be 0–0.5 mm, got {}", self.wall_grip));
        }
        let ro = p.tube_outer_diameter / 2.0;
        if self.slit >= p.tube_inner_diameter / 2.0 {
            return bad("the tube slit is wider than the tube's bore radius".into());
        }
        if ro >= self.cone_top(p) {
            return bad("tubes are too close for a cone to widen them".into());
        }
        if self.reach(p) >= p.pitch / 2.0 {
            return bad("the slits of neighbouring tubes would meet".into());
        }
        let t = self.liner(p);
        if t < 0.3 {
            return bad(format!(
                "lined walls would be {t:.2} mm thick: walls and clearance already reach the stud"
            ));
        }
        if self.lead_in >= t - 0.1 {
            return bad("the lead-in would leave under 0.1 mm of lining at the mouth".into());
        }
        if p.bottom_chamfer >= self.slit_top(p.plate_height - p.top_thickness) {
            return bad("a one-plate tube is too short to slit".into());
        }
        Ok(())
    }

    /// The cone's top radius: grown `cone_grow`, but `cone_gap` clear of the next tube's.
    pub fn cone_top(&self, p: &StudProfile) -> f64 {
        (p.tube_outer_diameter / 2.0 + self.cone_grow).min((p.pitch - self.cone_gap) / 2.0)
    }

    /// Half the length of a tube's slit: past the widest part of the tube, short of the
    /// next tube's.
    pub fn reach(&self, p: &StudProfile) -> f64 {
        self.cone_top(p) + 0.1
    }

    /// The cone's height in a hollow `hollow_h` tall (0 when there is no room for one).
    pub fn cone_height_in(&self, hollow_h: f64) -> f64 {
        let h = self.cone_height.min(hollow_h - STUD_REACH - CONE_CLEAR);
        if h < MIN_CONE { 0.0 } else { h }
    }

    /// Where a tube's slit stops, under a ceiling `ceiling` mm up.
    pub fn slit_top(&self, ceiling: f64) -> f64 {
        ceiling - self.root.min(ceiling / 3.0)
    }

    /// Thickness of a lined wall's lining: from the wall's inner face to `wall_grip` into
    /// a stud.
    pub fn liner(&self, p: &StudProfile) -> f64 {
        self.lined_inset(p) - (p.clearance + p.wall)
    }

    /// How far a lined wall's face stands in from its cell's edge.
    fn lined_inset(&self, p: &StudProfile) -> f64 {
        p.pitch / 2.0 - (p.stud_diameter / 2.0 - self.wall_grip)
    }
}

/// The volume of a frustum `h` tall from radius `a` to `b`.
fn frustum(h: f64, a: f64, b: f64) -> f64 {
    PI * h / 3.0 * (a * a + a * b + b * b)
}

/// `∫ f` over `[a, b]` split at `cuts` (where `f` has kinks), Simpson's rule on each piece.
fn integrate(f: &dyn Fn(f64) -> f64, a: f64, b: f64, cuts: &[f64]) -> f64 {
    let mut pts = vec![a];
    pts.extend(cuts.iter().copied().filter(|&c| c > a + 1e-12 && c < b - 1e-12));
    pts.push(b);
    pts.sort_by(f64::total_cmp);
    pts.windows(2).map(|w| simpson(f, w[0], w[1], 400)).sum()
}

/// One stage: its name, commands and volume change.
pub(crate) type StageOut = (String, Vec<Value>, f64);

// ---------------------------------------------------------------- tubes

/// Cones at the roots of the tubes (flat-topped parts only): a frustum joined round each tube
/// up to the ceiling, then the bore cut through it again.
pub(crate) fn cone_stage(p: &StudProfile, s: &SplitSpec, tubes: &[P2], hollow_h: f64) -> Option<StageOut> {
    let hc = s.cone_height_in(hollow_h);
    if tubes.is_empty() || hc == 0.0 {
        return None;
    }
    let (ro, ri, rt) = (p.tube_outer_diameter / 2.0, p.tube_inner_diameter / 2.0, s.cone_top(p));
    let z0 = hollow_h - hc;
    let mut c = Vec::new();
    for (k, at) in tubes.iter().enumerate() {
        c.push(cmd(
            "solid.cone",
            json!({"radius": round6(ro), "top_radius": round6(rt), "height": round6(hc), "base": [round6(at[0]), round6(at[1]), round6(z0)], "name": format!("TubeCone{k}"), "operation": "join"}),
        ));
        // The bore again, from inside the old bore up to the ceiling.
        c.push(cmd(
            "solid.cylinder",
            json!({"radius": round6(ri), "height": round6(hc + 0.2), "base": [round6(at[0]), round6(at[1]), round6(z0 - 0.2)], "name": format!("TubeConeBore{k}"), "operation": "cut"}),
        ));
    }
    // The tube already fills r ≤ ro (its bore is cut again), so a cone adds the frustum less
    // that cylinder.
    let each = frustum(hc, ro, rt) - PI * ro * ro * hc;
    Some(("TubeCones".into(), c, each * tubes.len() as f64))
}

/// The slit across each tube: a strip `slit` wide along Y, from below the open end up to
/// [`SplitSpec::slit_top`] under the lowest ceiling the slit passes under (`ceiling(y0, y1)`
/// gives the lowest ceiling over `y0..y1`). The tube's radii, bottom chamfer `chamfer`
/// and cone (if `coned`) are as built.
pub(crate) fn slit_stage(
    p: &StudProfile,
    s: &SplitSpec,
    tubes: &[P2],
    hollow_h: f64,
    coned: bool,
    ceiling: &dyn Fn(f64, f64) -> f64,
) -> Result<Option<StageOut>> {
    if tubes.is_empty() {
        return Ok(None);
    }
    let (ro, ri, rt) = (p.tube_outer_diameter / 2.0, p.tube_inner_diameter / 2.0, s.cone_top(p));
    let c = p.bottom_chamfer;
    let hc = if coned { s.cone_height_in(hollow_h) } else { 0.0 };
    let zc = hollow_h - hc;
    let r_out = move |z: f64| {
        if z < c {
            ro - (c - z)
        } else if hc > 0.0 && z > zc {
            ro + (rt - ro) * (z - zc) / hc
        } else {
            ro
        }
    };
    let r_in = move |z: f64| if z < c { ri + (c - z) } else { ri };
    let half = s.slit / 2.0;
    let reach = s.reach(p);
    let mut sk = vec![sketch("TubeSlitSketch", "XY", -OVERRUN)];
    let mut volume = 0.0;
    // One extrusion for all: every slit is cut to the same height, the lowest any needs.
    let mut top = f64::MAX;
    for at in tubes {
        top = top.min(s.slit_top(ceiling(at[1] - reach, at[1] + reach)));
    }
    if top <= c + 0.5 {
        return Err(CustomError::InvalidShape(format!(
            "the tubes are too short to slit ({top:.2} mm)"
        )));
    }
    let strip = |z: f64| disk_in_strip(r_out(z), half) - disk_in_strip(r_in(z), half);
    let each = integrate(&strip, 0.0, top, &[c, zc]);
    for at in tubes {
        sk.push(polyline(&[
            [at[0] - half, at[1] - reach],
            [at[0] + half, at[1] - reach],
            [at[0] + half, at[1] + reach],
            [at[0] - half, at[1] + reach],
        ]));
        volume += each;
    }
    sk.push(finish());
    sk.push(extrude("TubeSlitSketch", "TubeSlits", top + OVERRUN, "cut"));
    Ok(Some(("TubeSlits".into(), sk, -volume)))
}

// ---------------------------------------------------------------- lined walls

/// A strip of lining along one wall: `lo..hi` along the wall, `face` the coordinate of its
/// inner (stud-side) face across it, `inward` +1 or −1 across, and whether each end is a
/// convex corner of the hollow (where a lining along the other axis meets it).
#[derive(Clone, Copy, Debug)]
struct Run {
    lo: f64,
    hi: f64,
    back: f64,
    face: f64,
    convex: [bool; 2],
}

impl Run {
    fn len(&self) -> f64 {
        self.hi - self.lo
    }
}

/// The cells whose studs have no tube at any corner: every cell of a 1-wide part.
pub(crate) fn gripless(cells: &BTreeSet<(i32, i32)>, tubes: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let tubes: BTreeSet<(i32, i32)> = tubes.iter().copied().collect();
    cells
        .iter()
        .copied()
        .filter(|&(i, j)| ![(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].iter().any(|c| tubes.contains(c)))
        .collect()
}

/// The lining strips of `cells` (gripless ones), along X (walls facing ±Y) and along Y, each
/// merged along its wall, and the number of convex corners where an X strip meets a Y one.
fn runs(p: &StudProfile, s: &SplitSpec, all: &BTreeSet<(i32, i32)>, cells: &[(i32, i32)]) -> (Vec<Run>, Vec<Run>, usize) {
    let (a, b) = (p.clearance + p.wall, s.lined_inset(p));
    let has = |i: i32, j: i32| all.contains(&(i, j));
    let mut xs: Vec<Run> = Vec::new();
    let mut ys: Vec<Run> = Vec::new();
    let mut corners = 0;
    for &(i, j) in cells {
        let (x0, y0) = (f64::from(i) * p.pitch, f64::from(j) * p.pitch);
        let (x1, y1) = (x0 + p.pitch, y0 + p.pitch);
        let (wb, wt, wl, wr) = (!has(i, j - 1), !has(i, j + 1), !has(i - 1, j), !has(i + 1, j));
        let along_x = |back: f64, face: f64| Run {
            lo: if wl { x0 + a } else { x0 },
            hi: if wr { x1 - a } else { x1 },
            back,
            face,
            convex: [wl, wr],
        };
        let along_y = |back: f64, face: f64| Run {
            lo: if wb { y0 + a } else { y0 },
            hi: if wt { y1 - a } else { y1 },
            back,
            face,
            convex: [wb, wt],
        };
        if wb {
            xs.push(along_x(y0 + a, y0 + b));
        }
        if wt {
            xs.push(along_x(y1 - a, y1 - b));
        }
        if wl {
            ys.push(along_y(x0 + a, x0 + b));
        }
        if wr {
            ys.push(along_y(x1 - a, x1 - b));
        }
        corners += usize::from(wb && wl) + usize::from(wb && wr) + usize::from(wt && wl) + usize::from(wt && wr);
    }
    (merge(xs), merge(ys), corners)
}

/// Joins strips on the same wall line that meet end to end.
fn merge(mut runs: Vec<Run>) -> Vec<Run> {
    let key = |r: &Run| ((r.face * 1e6).round() as i64, (r.back * 1e6).round() as i64);
    runs.sort_by(|p, q| key(p).cmp(&key(q)).then(p.lo.total_cmp(&q.lo)));
    let mut out: Vec<Run> = Vec::new();
    for r in runs {
        match out.last_mut() {
            Some(l) if key(l) == key(&r) && (l.hi - r.lo).abs() < 1e-9 => {
                l.hi = r.hi;
                l.convex[1] = r.convex[1];
            }
            _ => out.push(r),
        }
    }
    out
}

/// The plan-view rectangles of every lining strip (for keeping a label clear of them).
pub(crate) fn liner_rects(p: &StudProfile, s: &SplitSpec, all: &BTreeSet<(i32, i32)>, cells: &[(i32, i32)]) -> Vec<(P2, P2)> {
    let (xs, ys, _) = runs(p, s, all, cells);
    let span = |a: f64, b: f64| (a.min(b), a.max(b));
    let mut out = Vec::new();
    for r in &xs {
        let (y0, y1) = span(r.back, r.face);
        out.push(([r.lo, y0], [r.hi, y1]));
    }
    for r in &ys {
        let (x0, x1) = span(r.back, r.face);
        out.push(([x0, r.lo], [x1, r.hi]));
    }
    out
}

/// The lining of the gripless `cells` (of all the part's cells `all`), `height` tall: the
/// strips along X, then those along Y (less the corner squares the X strips already
/// filled), then the lead-in chamfered on every lining's inner bottom edge.
pub(crate) fn liner_stages(
    p: &StudProfile,
    s: &SplitSpec,
    all: &BTreeSet<(i32, i32)>,
    cells: &[(i32, i32)],
    height: f64,
) -> Vec<StageOut> {
    if cells.is_empty() {
        return Vec::new();
    }
    let t = s.liner(p);
    let (xs, ys, corners) = runs(p, s, all, cells);
    let span = |a: f64, b: f64| (a.min(b), a.max(b));
    let mut out = Vec::new();
    let mut strips = |name: &str, runs: &[Run], along_x: bool, less: f64| {
        let sk = format!("{name}Sketch");
        let mut c = vec![sketch(&sk, "XY", 0.0)];
        let mut area = 0.0;
        for r in runs {
            let (u0, u1) = span(r.back, r.face);
            let q = |u: f64, v: f64| if along_x { [u, v] } else { [v, u] };
            c.push(polyline(&[q(r.lo, u0), q(r.hi, u0), q(r.hi, u1), q(r.lo, u1)]));
            area += r.len() * t;
        }
        c.push(finish());
        c.push(extrude(&sk, name, height, "join"));
        out.push((name.to_string(), c, area * height - less));
    };
    if !xs.is_empty() {
        strips("WallGrips", &xs, true, 0.0);
    }
    if !ys.is_empty() {
        strips("WallGripsY", &ys, false, corners as f64 * t * t * height);
    }
    // Lead-in: each lining's inner bottom edge, where it shows (a convex corner hides `t` of
    // it under the lining along the other axis).
    let (la, lv) = (s.lead_in, s.lead_in_height);
    let mut picks = Vec::new();
    let mut len = 0.0;
    for (r, along_x) in xs.iter().map(|r| (r, true)).chain(ys.iter().map(|r| (r, false))) {
        let lo = r.lo + if r.convex[0] { t } else { 0.0 };
        let hi = r.hi - if r.convex[1] { t } else { 0.0 };
        let m = (lo + hi) / 2.0;
        let at = if along_x { [m, r.face] } else { [r.face, m] };
        picks.push(json!([round6(at[0]), round6(at[1]), 0.0]));
        len += hi - lo;
    }
    let removed = len * la * lv / 2.0 + corners as f64 * la * la * lv / 3.0;
    out.push((
        "GripLeadIns".into(),
        vec![cmd(
            "solid.chamfer",
            json!({"edges": picks, "distance": round6(la), "distance2": round6(lv), "flip": true, "name": "GripLeadIn"}),
        )],
        -removed,
    ));
    out
}

// ---------------------------------------------------------------- flared studs

/// The groove, stud and slit stages of flared studs at `centres` on a top face at `h`.
pub(crate) fn flared_stages(p: &StudProfile, centres: &[P2], h: f64) -> Vec<StageOut> {
    let StudStyle::Flared {
        flare_diameter,
        tip_diameter,
        neck_height,
        flare_height,
        bore_diameter,
        slit_width,
        slits,
        groove_diameter,
        groove_depth,
    } = p.stud_style
    else {
        return Vec::new();
    };
    if centres.is_empty() {
        return Vec::new();
    }
    let (rn, rf, rt, rb, rg) = (
        p.stud_diameter / 2.0,
        flare_diameter / 2.0,
        tip_diameter / 2.0,
        bore_diameter / 2.0,
        groove_diameter / 2.0,
    );
    let (gd, sh) = (groove_depth, p.stud_height);
    let n = centres.len() as f64;
    let floor = h - gd;
    let mut out = Vec::new();

    // Grooves.
    let mut c = vec![sketch("GrooveSketch", "XY", floor)];
    c.extend(centres.iter().map(|&at| cmd("sketch.circle.center", json!({"center": [round6(at[0]), round6(at[1])], "diameter": round6(groove_diameter)}))));
    c.push(finish());
    c.push(extrude("GrooveSketch", "Grooves", gd + OVERRUN, "cut"));
    out.push(("Grooves".into(), c, -PI * rg * rg * gd * n));

    // Studs: neck, flare, tip, then the bore.
    let mut c = Vec::new();
    for (k, at) in centres.iter().enumerate() {
        let base = |z: f64| json!([round6(at[0]), round6(at[1]), round6(z)]);
        c.push(cmd("solid.cylinder", json!({"radius": round6(rn), "height": round6(gd + neck_height), "base": base(floor), "name": format!("StudNeck{k}"), "operation": "join"})));
        c.push(cmd("solid.cone", json!({"radius": round6(rn), "top_radius": round6(rf), "height": round6(flare_height - neck_height), "base": base(h + neck_height), "name": format!("StudFlare{k}"), "operation": "join"})));
        c.push(cmd("solid.cone", json!({"radius": round6(rf), "top_radius": round6(rt), "height": round6(sh - flare_height), "base": base(h + flare_height), "name": format!("StudTip{k}"), "operation": "join"})));
        c.push(cmd("solid.cylinder", json!({"radius": round6(rb), "height": round6(gd + sh + OVERRUN), "base": base(floor), "name": format!("StudBore{k}"), "operation": "cut"})));
    }
    let each = PI * rn * rn * (gd + neck_height)
        + frustum(flare_height - neck_height, rn, rf)
        + frustum(sh - flare_height, rf, rt)
        - PI * rb * rb * (gd + sh);
    out.push(("Studs".into(), c, each * n));

    // Slits: one strip along X, and with two a strip along Y crossing it (as one outline);
    // they reach half-way between the flare and the groove's edge.
    let (w, l) = (slit_width / 2.0, (rf + rg) / 2.0);
    let mut c = vec![sketch("StudSlitSketch", "XY", floor)];
    for at in centres {
        let q = |u: f64, v: f64| [at[0] + u, at[1] + v];
        let outline: Vec<P2> = if slits == 2 {
            vec![
                q(w, -l), q(w, -w), q(l, -w), q(l, w), q(w, w), q(w, l),
                q(-w, l), q(-w, w), q(-l, w), q(-l, -w), q(-w, -w), q(-w, -l),
            ]
        } else {
            vec![q(-l, -w), q(l, -w), q(l, w), q(-l, w)]
        };
        c.push(polyline(&outline));
    }
    c.push(finish());
    c.push(extrude("StudSlitSketch", "StudSlits", gd + sh + OVERRUN, "cut"));
    let r_out = move |z: f64| {
        if z < h + neck_height {
            rn
        } else if z < h + flare_height {
            rn + (rf - rn) * (z - h - neck_height) / (flare_height - neck_height)
        } else {
            rf + (rt - rf) * (z - h - flare_height) / (sh - flare_height)
        }
    };
    let strip = |z: f64| disk_in_strip(r_out(z), w) - disk_in_strip(rb, w);
    let one = integrate(&strip, floor, h + sh, &[h + neck_height, h + flare_height]);
    out.push(("StudSlits".into(), c, -one * f64::from(slits) * n));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_numbers() {
        let p = StudProfile::split_fit();
        p.validate().unwrap();
        let s = p.split.unwrap();
        // L2: 0.12 mm into a Ø4.8 stud at the tube; cone L capped 0.24 mm from the next.
        let into = p.tube_outer_diameter / 2.0 - (p.pitch / 2.0 * 2f64.sqrt() - 2.4);
        assert!((into - 0.1231).abs() < 1e-3, "{into}");
        assert!((s.cone_top(&p) - 3.88).abs() < 1e-9);
        // E3: the lined hollow is 4.50 mm across.
        assert!((p.pitch - 2.0 * s.lined_inset(&p) - 4.5).abs() < 1e-9);
        assert!((s.liner(&p) - 0.45).abs() < 1e-9);
        // A brick: cone 4.0 mm, slit to 2.15 mm under the top; a plate: no cone.
        let brick = p.body_height(3) - p.top_thickness;
        assert_eq!(s.cone_height_in(brick), 4.0);
        assert!((s.slit_top(brick) - (brick - 2.15)).abs() < 1e-9);
        assert_eq!(s.cone_height_in(p.body_height(1) - p.top_thickness), 0.0);
    }

    #[test]
    fn gripless_cells() {
        let all: BTreeSet<(i32, i32)> = [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1)].into_iter().collect();
        // One tube, at (1, 1): (2, 0) has no tube corner.
        assert_eq!(gripless(&all, &[(1, 1)]), vec![(2, 0)]);
    }
}
