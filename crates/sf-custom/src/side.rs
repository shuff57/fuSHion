//! Side studs on a printed brick's walls (the **SideStuds** stage), which face plates plug
//! onto (see [`sf_core::face`]), and the face plates themselves ([`face_plate`]).
//!
//! A side stud is R05's: a cylinder of radius [`SIDE_STUD_RADIUS`] standing out of the wall,
//! from [`SIDE_STUD_EMBED`] inside the wall's outer face to [`SIDE_STUD_STRAIGHT`] out, then
//! tapering to [`SIDE_STUD_TIP_RADIUS`] at [`SIDE_STUD_HEIGHT`]; a Ø3.2 bore runs from its tip
//! through the stud and the wall (and the E3 lining where the wall has one) into the hollow.
//! Its volume has a closed form: the part outside the wall, `π·R²·straight + frustum(tip)`,
//! less the bore through solid, `π·r²·(height + wall)` (the embedded part lies in the wall
//! and adds nothing; past the wall the bore is in the hollow and takes nothing).

use crate::plan::{OVERRUN, cmd, round6};
use crate::shape::P2;
use crate::{CustomError, CustomPart, Result, StudProfile};
use serde_json::{Value, json};
use sf_core::face::{
    BOSS_RADIUS, DOT_RELIEF, FacePlate, SIDE_STUD_BORE_RADIUS, SIDE_STUD_EMBED, SIDE_STUD_HEIGHT, SIDE_STUD_RADIUS,
    SIDE_STUD_STRAIGHT, SIDE_STUD_TIP_RADIUS, SOCKET_DEPTH, SOCKET_LEAD, SOCKET_RADIUS,
};
use sf_core::{Face, SideStud};
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// How far the bore reaches past the wall's inner face into the hollow, mm.
const BORE_PAST: f64 = 0.5;
/// Room kept between a side stud and the top face, a corner round or the bottom chamfer, mm.
const STUD_MARGIN: f64 = 0.2;

/// The volume a side stud adds through a wall `wall` mm thick.
pub fn side_stud_volume(wall: f64) -> f64 {
    let (r, rt, s, hh) = (SIDE_STUD_RADIUS, SIDE_STUD_TIP_RADIUS, SIDE_STUD_STRAIGHT, SIDE_STUD_HEIGHT);
    let rb = SIDE_STUD_BORE_RADIUS;
    PI * r * r * s + PI * (hh - s) / 3.0 * (r * r + r * rt + rt * rt) - PI * rb * rb * (hh + wall)
}

/// A side stud placed on the brick: its base point on the wall's outer face (mm), its
/// outward normal, and the wall's thickness there (with any lining).
pub(crate) struct Site {
    pub base: [f64; 3],
    pub n: [f64; 2],
    pub wall: f64,
}

/// Checks `studs` (cells already moved to start at 0) against the brick and works out where
/// each goes. `cells` are the brick's cells, `tubes` its tube points, `h` its body height.
pub(crate) fn sites(
    p: &StudProfile,
    cells: &BTreeSet<(i32, i32)>,
    tubes: &[(i32, i32)],
    studs: &[(SideStud, (i32, i32))],
    plates: u32,
    h: f64,
) -> Result<Vec<Site>> {
    if studs.is_empty() {
        return Ok(Vec::new());
    }
    let bad = |why: String| Err(CustomError::InvalidShape(format!("side studs: {why}")));
    if plates < 3 {
        return bad(format!("a {plates}-plate part is too low for a side stud (at least 3 plates)"));
    }
    if p.wall_ribs || p.socket.is_some() {
        return Err(CustomError::InvalidProfile(
            "side studs are made for profiles without wall ribs or compliant sockets".into(),
        ));
    }
    // The stud's edge must keep clear of the corner rounds at the ends of its wall: a cell's
    // wall ends within `clearance` of the cell's edge, 4 mm from the stud's axis.
    let side_room = p.pitch / 2.0 - p.clearance - SIDE_STUD_RADIUS - p.edge_radius;
    if side_room < STUD_MARGIN {
        return bad(format!("a stud would run into the corner rounds ({side_room:.2} mm clear)"));
    }
    let lined: BTreeSet<(i32, i32)> = match &p.split {
        Some(_) => crate::split::gripless(cells, tubes).into_iter().collect(),
        None => BTreeSet::new(),
    };
    let liner = p.split.map(|s| s.liner(p)).unwrap_or(0.0);
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &(s, (i, j)) in studs {
        let below = f64::from(s.below_top_mm);
        if !cells.contains(&(i, j)) {
            return bad(format!("({i}, {j}) is not one of the part's cells"));
        }
        let (nx, nz) = s.face.normal();
        if cells.contains(&(i + nx, j + nz)) {
            return bad(format!("the {:?} wall of ({i}, {j}) is inside the part (a cell is there)", s.face));
        }
        let lo = SIDE_STUD_RADIUS + p.top_thickness.max(1.0) + STUD_MARGIN;
        let hi = h - SIDE_STUD_RADIUS - p.bottom_chamfer - STUD_MARGIN;
        if !(below.is_finite() && below >= lo && below <= hi) {
            return bad(format!(
                "a stud {below:.2} mm under the top of a {h:.1} mm part would cut its top or bottom ({lo:.2}–{hi:.2} mm allowed)"
            ));
        }
        if !seen.insert((i, j, s.face)) {
            return bad(format!("two studs on the {:?} wall of ({i}, {j})", s.face));
        }
        let (cx, cy) = ((f64::from(i) + 0.5) * p.pitch, (f64::from(j) + 0.5) * p.pitch);
        let half = p.pitch / 2.0 - p.clearance;
        let base = match s.face {
            Face::Front => [cx, cy - half, h - below],
            Face::Back => [cx, cy + half, h - below],
            Face::Left => [cx - half, cy, h - below],
            Face::Right => [cx + half, cy, h - below],
        };
        let wall = p.wall + if lined.contains(&(i, j)) { liner } else { 0.0 };
        out.push(Site { base, n: [f64::from(nx), f64::from(nz)], wall });
    }
    Ok(out)
}

/// The SideStuds stage: commands and volume change for `sites`.
pub(crate) fn stage(sites: &[Site]) -> (Vec<Value>, f64) {
    let mut c = Vec::new();
    let mut delta = 0.0;
    let at = |b: [f64; 3], n: [f64; 2], t: f64| json!([round6(b[0] + n[0] * t), round6(b[1] + n[1] * t), round6(b[2])]);
    for (k, s) in sites.iter().enumerate() {
        let axis = json!([s.n[0], s.n[1], 0.0]);
        let back = json!([-s.n[0], -s.n[1], 0.0]);
        c.push(cmd(
            "solid.cylinder",
            json!({"radius": SIDE_STUD_RADIUS, "height": round6(SIDE_STUD_EMBED + SIDE_STUD_STRAIGHT), "base": at(s.base, s.n, -SIDE_STUD_EMBED), "axis": axis, "operation": "join", "name": format!("SideStud{k}")}),
        ));
        c.push(cmd(
            "solid.cone",
            json!({"radius": SIDE_STUD_RADIUS, "top_radius": SIDE_STUD_TIP_RADIUS, "height": round6(SIDE_STUD_HEIGHT - SIDE_STUD_STRAIGHT), "base": at(s.base, s.n, SIDE_STUD_STRAIGHT), "axis": axis, "operation": "join", "name": format!("SideStudTip{k}")}),
        ));
        let reach = SIDE_STUD_HEIGHT + OVERRUN / 4.0;
        c.push(cmd(
            "solid.cylinder",
            json!({"radius": SIDE_STUD_BORE_RADIUS, "height": round6(reach + s.wall + BORE_PAST), "base": at(s.base, s.n, reach), "axis": back, "operation": "cut", "name": format!("SideStudBore{k}")}),
        ));
        delta += side_stud_volume(s.wall);
    }
    (c, delta)
}

/// The plan-view box the side studs reach, to widen the part's box with.
pub(crate) fn extent(sites: &[Site]) -> Option<([f64; 2], [f64; 2])> {
    let mut lo = [f64::MAX; 2];
    let mut hi = [f64::MIN; 2];
    for s in sites {
        let tip = [s.base[0] + s.n[0] * SIDE_STUD_HEIGHT, s.base[1] + s.n[1] * SIDE_STUD_HEIGHT];
        for k in 0..2 {
            // Across the axis the stud is R wide either side.
            let across = if s.n[k] == 0.0 { SIDE_STUD_RADIUS } else { 0.0 };
            lo[k] = lo[k].min(tip[k] - across).min(s.base[k] - across);
            hi[k] = hi[k].max(tip[k] + across).max(s.base[k] + across);
        }
    }
    (!sites.is_empty()).then_some((lo, hi))
}

// ---------------------------------------------------------------- face plates

/// Trace the two sides and rounded ends of one continuous engraving cutter.
fn groove_outline(points: &[P2], half_width: f64) -> Vec<P2> {
    let mut points = points.to_vec();
    points.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3);
    if points.len() < 2 {
        return Vec::new();
    }
    let normals: Vec<_> = points.windows(2).map(|w| {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let length = dx.hypot(dy);
        [-dy / length, dx / length]
    }).collect();
    let end = points.len() - 1;
    let offsets: Vec<_> = (0..=end).map(|i| {
        let a = normals[i.saturating_sub(1)];
        let b = normals[i.min(end - 1)];
        let sum = [a[0] + b[0], a[1] + b[1]];
        let scale = half_width / (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.8);
        [sum[0] * scale, sum[1] * scale]
    }).collect();
    let mut outline: Vec<_> = points.iter().zip(&offsets)
        .map(|(p, o)| [p[0] + o[0], p[1] + o[1]]).collect();
    let cap = |at: P2, normal: P2, first: f64, samples: usize| {
        (1..=samples).map(move |k| {
            let angle = normal[1].atan2(normal[0]) + first - std::f64::consts::PI * k as f64 / 8.0;
            [at[0] + half_width * angle.cos(), at[1] + half_width * angle.sin()]
        })
    };
    outline.extend(cap(points[end], normals[end-1], 0.0, 8));
    outline.extend(points[..end].iter().zip(&offsets).rev()
        .map(|(p, o)| [p[0] - o[0], p[1] - o[1]]));
    outline.extend(cap(points[0], normals[0], std::f64::consts::PI, 7));
    outline
}

/// A face plate printed and checked: one closed body with a watertight mesh, its sockets
/// open (each socket's axis is empty from its mouth to its floor), laid face up on `z = 0`.
pub fn face_plate(plate: &FacePlate) -> Result<CustomPart> {
    use crate::detail::{closed, cmd as dcmd, extrude, finish_sketch, sketch_xy};
    let bad = |why: String| Err(CustomError::InvalidShape(format!("face plate: {why}")));
    if plate.outline.len() < 3 || !(sf_core::face::MIN_THICKNESS..=sf_core::face::MAX_THICKNESS).contains(&plate.thickness) {
        return bad("needs an outline and a thickness of 3.6–10 mm".into());
    }
    if plate.sockets.is_empty() {
        return bad("no socket: it would not hold".into());
    }
    let mut outline = plate.outline.clone();
    if sf_core::face::area(&outline) < 0.0 {
        outline.reverse();
    }
    if sf_core::face::self_intersects(&outline) {
        return bad("the outline crosses itself".into());
    }
    for s in &plate.sockets {
        if !sf_core::face::point_in_polygon(*s, &outline) && plate.boss <= 0.0 {
            return bad(format!("socket at [{:.1}, {:.1}] is outside the outline", s[0], s[1]));
        }
    }
    let plate = FacePlate { outline, ..plate.clone() };
    let mut c: Vec<Value> = Vec::new();
    // Slabs, back to front, each joined onto the last.
    for (k, s) in plate.slabs().iter().enumerate() {
        let name = format!("Slab{k}");
        let sk = format!("{name}Sketch");
        c.push(sketch_xy(&sk, s.z0));
        c.push(closed(&plate.slab_outline(s)));
        c.push(finish_sketch());
        c.push(extrude(&sk, &name, s.z1 - s.z0, if k == 0 { "new" } else { "join" }));
    }
    // Bosses (layer 1): from the sockets' mouths into the plate's back.
    if plate.boss > 0.0 {
        for (k, s) in plate.sockets.iter().enumerate() {
            c.push(dcmd(
                "solid.cylinder",
                json!({"radius": BOSS_RADIUS, "height": round6(plate.boss + 0.3), "base": [round6(s[0]), round6(s[1]), 0.0], "operation": "join", "name": format!("Boss{k}")}),
            ));
        }
    }
    // Raised dots, then grooves and sunk dots cut from the front.
    for (k, d) in plate.dots.iter().enumerate() {
        let Some(top) = plate.surface_at(d.at) else { continue };
        let r = d.diameter / 2.0;
        let (z, h, op) = if d.raised { (top - 0.2, 0.2 + DOT_RELIEF, "join") } else { (top - DOT_RELIEF, DOT_RELIEF + OVERRUN, "cut") };
        c.push(dcmd(
            "solid.cylinder",
            json!({"radius": round6(r), "height": round6(h), "base": [round6(d.at[0]), round6(d.at[1]), round6(z)], "operation": op, "name": format!("Dot{k}")}),
        ));
    }
    let max_depth = plate.max_groove_depth();
    for (i, line) in plate.lines.iter().enumerate() {
        let outline = groove_outline(&line.points, line.width / 2.0);
        if outline.is_empty() {
            continue;
        }
        if sf_core::face::self_intersects(&outline) {
            return bad(format!("engraving {} crosses itself", i + 1));
        }
        let Some(top) = line.points.iter().filter_map(|&p| plate.surface_at(p))
            .min_by(f64::total_cmp) else { continue; };
        let floor = top - line.depth.min(max_depth);
        let sketch = format!("Groove{i}Sketch");
        c.push(sketch_xy(&sketch, floor));
        c.push(closed(&outline));
        c.push(finish_sketch());
        c.push(extrude(&sketch, &format!("Groove{i}"), plate.front() + OVERRUN - floor, "cut"));
    }
    // Sockets: a lead-in at the mouth, then a press fit tapering to the floor.
    let r = SOCKET_RADIUS;
    for (k, s) in plate.sockets.iter().enumerate() {
        let base = |z: f64| json!([round6(s[0]), round6(s[1]), round6(z)]);
        c.push(dcmd("solid.cylinder", json!({"radius": round6(r + SOCKET_LEAD), "height": round6(0.33 + 0.06), "base": base(-0.33), "operation": "cut", "name": format!("SocketMouth{k}")})));
        c.push(dcmd("solid.cone", json!({"radius": round6(r + SOCKET_LEAD), "top_radius": round6(r), "height": 0.3, "base": base(0.06), "operation": "cut", "name": format!("SocketLead{k}")})));
        c.push(dcmd("solid.cylinder", json!({"radius": round6(r), "height": round6(SOCKET_DEPTH - 0.12 - 0.36), "base": base(0.36), "operation": "cut", "name": format!("Socket{k}")})));
        c.push(dcmd("solid.cone", json!({"radius": round6(r), "top_radius": round6(r - 0.12), "height": 0.12, "base": base(SOCKET_DEPTH - 0.12), "operation": "cut", "name": format!("SocketFloor{k}")})));
    }
    if c.len() > crate::MAX_COMMANDS {
        return bad(format!("{} commands; at most {}", c.len(), crate::MAX_COMMANDS));
    }
    let mut session = solidcraft_engine::Session::default();
    for (i, step) in c.iter().enumerate() {
        crate::run::check_step(step).map_err(|why| CustomError::Refused(format!("step {i}: {why}")))?;
        crate::run::run_step(&mut session, "FacePlate", i, step)?;
    }
    let m = crate::run::measure(&mut session, "FacePlate")?;
    if m.bodies != 1 {
        return Err(CustomError::Mismatch { stage: "FacePlate".into(), details: format!("{} bodies, expected 1", m.bodies) });
    }
    let part = crate::run::finish(&mut session, "FacePlate", None, None)?;
    // Every socket is open from its mouth to its floor, and solid just past the floor.
    for s in &plate.sockets {
        for z in [0.2, 1.0, SOCKET_DEPTH - 0.2] {
            if crate::trim::inside_mesh(&part.stl, [s[0] + 0.3, s[1] + 0.2, z]) {
                return Err(CustomError::Mismatch {
                    stage: "FacePlate".into(),
                    details: format!("socket at [{:.1}, {:.1}] is blocked {z:.1} mm in", s[0], s[1]),
                });
            }
        }
        if !crate::trim::inside_mesh(&part.stl, [s[0] + 0.3, s[1] + 0.2, SOCKET_DEPTH + 0.3]) {
            return Err(CustomError::Mismatch {
                stage: "FacePlate".into(),
                details: format!("socket at [{:.1}, {:.1}] has no floor", s[0], s[1]),
            });
        }
    }
    Ok(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_stud_volume_by_hand() {
        // Through a plain 1.2 mm wall: stud 24.97 + tip 3.87 − bore 22.52 mm³.
        let v = side_stud_volume(1.2);
        let by_hand = PI * 2.4 * 2.4 * 1.38 + PI * 0.22 / 3.0 * (2.4 * 2.4 + 2.4 * 2.33 + 2.33 * 2.33) - PI * 1.6 * 1.6 * 2.8;
        assert!((v - by_hand).abs() < 1e-9);
        assert!(v > 0.0);
    }
}
