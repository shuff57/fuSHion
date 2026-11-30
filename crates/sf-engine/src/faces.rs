//! Face plates from the spec's `faces` (print mode): each is hung on side studs on the front
//! of the printed body (see `sf_core::face`).
//!
//! For each plate, in layer order: the body's front behind it is the frontmost face of
//! anything in the columns its box covers (so the plate never runs into the body); the
//! plate's back stands [`SIDE_GAP`] in front of it (a layer-1 plate over layer-0 plates
//! stands [`LAYER_GAP`] in front of theirs, on bosses). Mount points are cell centres on
//! printed bricks at least 3 plates tall whose front wall lies on that face with nothing in
//! front of it, [`SIDE_STUD_BELOW_TOP`] under a course top, where the socket (with
//! [`SOCKET_MARGIN`]) fits inside the outline; a layer-1 plate's bosses must also keep clear
//! of the plates under it. Of those the two farthest apart are used (or the only one). A small
//! plate with none in reach is moved (at most [`NUDGE_MM`]) onto the nearest. A plate that
//! still can't be held is left off with a warning, never silently.
//!
//! Plates in one layer that meet (leaves drawn touching at a seam) are trimmed apart: the
//! later one loses the overlap plus [`SEAM_GAP`], as long as [`MIN_KEPT`] of it is left. A
//! plate in a higher layer whose boss only the plates under it block (a nose where four
//! leaves meet) gets a notch cut for the boss in those plates, as a hand-made kit relieves
//! its leaves for the nose's carrier.

use crate::details::{column_floors, occupied_cells};
use serde_json::json;
use sf_core::face::{
    BOSS_CLEAR, BOSS_RADIUS, BRICK_CLEARANCE, DOT_RELIEF, FaceDot, FaceLine, FacePlate, LAYER_GAP, SIDE_GAP,
    SIDE_STUD_BELOW_TOP, SOCKET_MARGIN, SOCKET_RADIUS, area, circle, edge_distance, point_in_polygon, polygons_overlap,
    subtract,
};
use sf_core::{Cell, CustomDef, CustomKind, DetailMesh, DetailSource, Face, Placement, Rot, SideStud};
use sf_spec::GridFace;
use std::collections::{BTreeMap, HashMap, HashSet};

/// How far a small plate may be moved to reach a side stud, mm: studs stand 8 mm apart
/// across and 9.6 mm (a course) down, so any point is within 6.25 mm of one.
pub const NUDGE_MM: f64 = 6.3;
/// The body is flattened behind a plate's outline and this far round it, mm (see
/// [`flatten_behind`]).
const FLATTEN_MARGIN: f64 = 4.0;
/// Plates up to this "radius" (that of a disc of equal area) may be moved, mm.
const NUDGE_RADIUS: f64 = 8.0;
/// A course: side studs sit this far apart down a tall part, mm.
const COURSE_MM: f64 = 9.6;
/// The longest side of a printed plate, mm (sf-custom's limit).
const MAX_PLATE_MM: f64 = 64.0;
/// Gap left between two plates of one layer trimmed apart where they met, mm.
pub const SEAM_GAP: f64 = 0.3;
/// A plate trimmed to keep less than this share of its area is left off instead.
pub const MIN_KEPT: f64 = 0.6;
/// Radius of the notch cut in lower plates for a boss passing through them, mm.
const NOTCH_RADIUS: f64 = BOSS_RADIUS + BOSS_CLEAR + 0.05;

/// What [`mount_faces`] made.
#[derive(Default)]
pub struct MountedFaces {
    /// One placement per plate held.
    pub placements: Vec<Placement>,
    /// Their display meshes, by their `CustomKind::Detail::mesh` key.
    pub meshes: BTreeMap<String, DetailMesh>,
    /// Their print sources (`{"face_plate": FacePlate, "name": ...}`), by the same key.
    pub sources: BTreeMap<String, DetailSource>,
    /// Side studs added to bricks.
    pub studs: usize,
    pub warnings: Vec<String>,
}

/// A mount point: a brick, its local cell, the stud's centre (grid-mm) and height under the
/// brick's top.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mount {
    brick: usize,
    cell: (u8, u8),
    at: [f64; 2],
    below: f64,
}

/// A plate placed so far: its outline (grid-mm), layer and front (model mm, `−Z` forward).
struct Placed {
    name: String,
    outline: Vec<[f64; 2]>,
    layer: u8,
    front: f64,
}

/// Whether a placement is a printed body brick a side stud can go on.
fn stud_brick(p: &Placement) -> bool {
    p.rot == Rot(0)
        && p.custom.as_deref().is_some_and(|c| matches!(c.kind, CustomKind::Brick) && c.trim.is_none() && c.plates >= 3)
}

/// Hangs the spec's face plates on `ps` (the packed body and details; bricks at `Rot(0)`),
/// adding side studs to the bricks that hold them. `meshes` are the detail meshes by name.
pub fn mount_faces(faces: &[GridFace], ps: &mut [Placement], meshes: &BTreeMap<String, DetailMesh>) -> MountedFaces {
    if faces.is_empty() {
        return MountedFaces::default();
    }
    let mut first = ps.to_vec();
    let (out, through) = mount_pass(faces, &mut first, meshes);
    if through.is_empty() {
        ps.clone_from_slice(&first);
        return out;
    }
    // Notch the lower plates for each boss that only they block, and mount again.
    let mut notched = faces.to_vec();
    let mut notes = Vec::new();
    for (k, spot) in &through {
        let top = &faces[*k];
        for g in notched.iter_mut().filter(|g| g.layer < top.layer) {
            if !point_in_polygon(*spot, &g.outline) && edge_distance(*spot, &g.outline) >= NOTCH_RADIUS {
                continue;
            }
            if let Some(cut) = subtract(&g.outline, &circle(*spot, NOTCH_RADIUS, 32), 0.0) {
                notes.push(format!("face plate `{}` notched for the boss behind `{}`", g.name, top.name));
                g.outline = cut;
            }
        }
    }
    let mut second = ps.to_vec();
    let (mut again, _) = mount_pass(&notched, &mut second, meshes);
    if again.placements.len() > out.placements.len() {
        again.warnings.extend(notes);
        ps.clone_from_slice(&second);
        again
    } else {
        ps.clone_from_slice(&first);
        out
    }
}

/// One mounting pass. Also returns, for each plate left off only because plates under it
/// block its boss, the stud spot nearest its centre (grid-mm) and the plate's index.
fn mount_pass(faces: &[GridFace], ps: &mut [Placement], meshes: &BTreeMap<String, DetailMesh>) -> (MountedFaces, Vec<(usize, [f64; 2])>) {
    let mut out = MountedFaces::default();
    let mut through = Vec::new();
    // What fills each cell, and the frontmost filled z in each (x, y) row.
    let mut owner: HashMap<Cell, usize> = HashMap::new();
    let mut front: HashMap<(i32, i32), i32> = HashMap::new();
    for (i, p) in ps.iter().enumerate() {
        for c in occupied_cells(p, meshes) {
            owner.insert(c, i);
            let f = front.entry((c.x, c.y)).or_insert(c.z);
            *f = (*f).min(c.z);
        }
    }
    let mut used: HashSet<(usize, (u8, u8), i64)> = HashSet::new();
    let mut placed: Vec<Placed> = Vec::new();
    let mut order: Vec<usize> = (0..faces.len()).collect();
    order.sort_by_key(|&k| (faces[k].layer, k));
    for k in order {
        let f = &faces[k];
        match mount_one(f, ps, &owner, &front, &used, &placed) {
            Ok((plan, moved)) => {
                if let Some(d) = moved {
                    out.warnings.push(format!(
                        "face plate `{}` moved {:.1} mm ({:+.1}, {:+.1}) to sit on a side stud",
                        f.name,
                        d[0].hypot(d[1]),
                        d[0],
                        d[1]
                    ));
                }
                out.warnings.extend(plan.notes.iter().cloned());
                let n = out.placements.len() + 1;
                let id = format!("F{n:03}");
                for m in &plan.mounts {
                    used.insert((m.brick, m.cell, (m.below * 100.0).round() as i64));
                    let def = ps[m.brick].custom.as_mut().expect("a printed brick");
                    def.side_studs.push(SideStud { cell: m.cell, face: Face::Front, below_top_mm: m.below as f32 });
                    out.studs += 1;
                }
                let key = format!("face:{}:{:08x}", f.name, hash(&plan.plate));
                let def = CustomDef {
                    id,
                    kind: CustomKind::Detail { mesh: key.clone(), name: format!("face plate {}", f.name) },
                    cells: plan.cells.clone(),
                    colors: BTreeMap::new(),
                    plates: plan.plates,
                    studs: Vec::new(),
                    units: Vec::new(),
                    sockets: Vec::new(),
                    trim: None,
                    mesh: None,
                    side_studs: plan.sockets.clone(),
                    face_plate: true,
                };
                out.placements.push(Placement::printed(def, f.color, plan.origin, Rot(0)));
                out.meshes.insert(key.clone(), plan.mesh);
                out.sources.insert(
                    key,
                    DetailSource { source: json!({"face_plate": plan.plate, "name": f.name, "layer": f.layer}) },
                );
                placed.push(Placed { name: f.name.clone(), outline: plan.outline, layer: f.layer, front: plan.front });
            }
            Err((why, spot)) => {
                if let Some(spot) = spot {
                    through.push((k, spot));
                }
                out.warnings.push(format!("face plate `{}` left off: {why}", f.name));
            }
        }
    }
    (out, through)
}

fn hash(p: &FacePlate) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(p).unwrap_or_default().hash(&mut h);
    h.finish() & 0xffff_ffff
}

/// A plate worked out for its spot.
struct Plan {
    mounts: Vec<Mount>,
    plate: FacePlate,
    outline: Vec<[f64; 2]>,
    /// The plate's front, model mm.
    front: f64,
    origin: Cell,
    cells: Vec<(u8, u8)>,
    plates: u8,
    sockets: Vec<SideStud>,
    mesh: DetailMesh,
    notes: Vec<String>,
}

type Moved = Option<[f64; 2]>;

fn mount_one(
    f: &GridFace,
    ps: &[Placement],
    owner: &HashMap<Cell, usize>,
    front: &HashMap<(i32, i32), i32>,
    used: &HashSet<(usize, (u8, u8), i64)>,
    placed: &[Placed],
) -> Result<(Plan, Moved), (String, Option<[f64; 2]>)> {
    let first = plan_at(f, [0.0, 0.0], ps, owner, front, used, placed);
    let why = match first {
        Ok(p) => return Ok((p, None)),
        Err(e) => e,
    };
    let c = sf_core::face::centroid(&f.outline);
    let near = |spots: &[[f64; 2]]| spots.iter().copied().min_by(|a, b| (a[0] - c[0]).hypot(a[1] - c[1]).total_cmp(&(b[0] - c[0]).hypot(b[1] - c[1])));
    let plate_r = (sf_core::face::area(&f.outline).abs() / std::f64::consts::PI).sqrt();
    if !why.no_mount || plate_r > NUDGE_RADIUS {
        return Err((why.text, near(&why.through)));
    }
    // A small plate: try moving it onto a nearby stud spot.
    let mut through = why.through.clone();
    let mut offsets: Vec<[f64; 2]> = why.spots.iter().map(|s| [s[0] - c[0], s[1] - c[1]]).filter(|d| d[0].hypot(d[1]) <= NUDGE_MM).collect();
    offsets.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
    for d in offsets {
        match plan_at(f, d, ps, owner, front, used, placed) {
            Ok(p) => return Ok((p, Some(d))),
            Err(e) => through.extend(e.through),
        }
    }
    Err((why.text, near(&through)))
}

/// Why a plate couldn't go at one offset: the message, whether it was only for want of a
/// mount point, and the stud spots on its face plane (for moving a small plate).
struct NoFit {
    text: String,
    no_mount: bool,
    spots: Vec<[f64; 2]>,
    /// Mount points inside the outline that only the plates under it block.
    through: Vec<[f64; 2]>,
}

fn fail(text: String) -> NoFit {
    NoFit { text, no_mount: false, spots: Vec::new(), through: Vec::new() }
}

#[allow(clippy::too_many_arguments)]
fn plan_at(
    f: &GridFace,
    offset: [f64; 2],
    ps: &[Placement],
    owner: &HashMap<Cell, usize>,
    front: &HashMap<(i32, i32), i32>,
    used: &HashSet<(usize, (u8, u8), i64)>,
    placed: &[Placed],
) -> Result<Plan, NoFit> {
    let mv = |p: [f64; 2]| [p[0] + offset[0], p[1] + offset[1]];
    let mut outline: Vec<[f64; 2]> = f.outline.iter().map(|&p| mv(p)).collect();
    let mut notes = Vec::new();
    // Trim it off the plates it meets in its own layer.
    let full = area(&outline).abs();
    for q in placed.iter().filter(|q| q.layer == f.layer) {
        if !polygons_overlap(&outline, &q.outline) {
            continue;
        }
        match subtract(&outline, &q.outline, SEAM_GAP) {
            Some(t) if area(&t).abs() >= MIN_KEPT * full => {
                notes.push(format!("face plate `{}` trimmed where it meets `{}` (a {SEAM_GAP} mm seam)", f.name, q.name));
                outline = t;
            }
            _ => {
                return Err(fail(format!(
                    "it overlaps face plate `{}` in the same layer too much to trim apart; move it apart, or put one in a higher layer (over the other)",
                    q.name
                )));
            }
        }
    }
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &outline {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    if hi[0] - lo[0] > MAX_PLATE_MM || hi[1] - lo[1] > MAX_PLATE_MM {
        return Err(fail(format!(
            "it measures {:.0} × {:.0} mm; a printed plate is at most {MAX_PLATE_MM:.0} mm a side (split it in two)",
            hi[0] - lo[0],
            hi[1] - lo[1]
        )));
    }
    // Grid columns (x) and plate rows (y) the box covers.
    let (x0, x1) = ((lo[0] / 8.0 + 0.0125).floor() as i32, (hi[0] / 8.0 - 0.0125).ceil() as i32);
    let (y0, y1) = ((lo[1] / 3.2 + 0.01).floor() as i32, (hi[1] / 3.2 - 0.01).ceil() as i32);
    let zf = (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).filter_map(|c| front.get(&c).copied()).min();
    let Some(zf) = zf else {
        return Err(fail("there is no body behind it; draw it over the front of the body".into()));
    };
    let face_z = 8.0 * f64::from(zf) + BRICK_CLEARANCE;
    let mouth = face_z - SIDE_GAP;
    // Plates under a layer-1 plate, and where its back goes.
    let under: Vec<&Placed> = placed.iter().filter(|q| q.layer < f.layer && polygons_overlap(&outline, &q.outline)).collect();
    let back = under.iter().map(|q| q.front - LAYER_GAP).fold(mouth, f64::min);
    let boss = mouth - back;
    if f.layer >= 1 && under.is_empty() {
        notes.push(format!("face plate `{}` is in layer {} but over no lower plate; it lies on the body", f.name, f.layer));
    }
    // Mount points.
    let mut spots = Vec::new();
    let mut mounts = Vec::new();
    let mut through = Vec::new();
    for (i, p) in ps.iter().enumerate() {
        if !stud_brick(p) {
            continue;
        }
        let def = p.custom.as_deref().expect("a printed brick");
        let cells: HashSet<(u8, u8)> = def.cells.iter().copied().collect();
        let top_mm = 3.2 * f64::from(p.top());
        let h = 3.2 * f64::from(def.plates);
        for &(lx, lz) in &def.cells {
            let (x, z) = p.local_to_grid(lx, lz);
            if z != zf || !(x0..x1).contains(&x) || (lz > 0 && cells.contains(&(lx, lz - 1))) {
                continue;
            }
            let mut below = SIDE_STUD_BELOW_TOP;
            while below <= h - 3.2 + 1e-9 {
                let at = [8.0 * f64::from(x) + 4.0, top_mm - below];
                let key = (i, (lx, lz), (below * 100.0).round() as i64);
                let rows = ((at[1] - SOCKET_RADIUS) / 3.2).floor() as i32..=((at[1] + SOCKET_RADIUS) / 3.2).floor() as i32;
                let clear = rows.clone().all(|y| owner.get(&Cell::new(x, y, zf - 1)).is_none());
                if clear && !used.contains(&key) {
                    spots.push(at);
                    let inside = point_in_polygon(at, &outline) && edge_distance(at, &outline) >= SOCKET_RADIUS + SOCKET_MARGIN;
                    let boss_ok = boss <= 0.0
                        || placed.iter().filter(|q| q.layer < f.layer).all(|q| {
                            !point_in_polygon(at, &q.outline) && edge_distance(at, &q.outline) >= BOSS_RADIUS + BOSS_CLEAR
                        });
                    if inside && boss_ok {
                        mounts.push(Mount { brick: i, cell: (lx, lz), at, below });
                    } else if inside {
                        through.push(at);
                    }
                }
                below += COURSE_MM;
            }
        }
    }
    if std::env::var_os("FUSHION_TRACE").is_some() {
        let tall: Vec<String> = ps
            .iter()
            .filter(|p| stud_brick(p) && p.cells().any(|c| c.z == zf && (x0..x1).contains(&c.x) && (y0..y1).contains(&c.y)))
            .map(|p| format!("{}@{:?}h{}", p.part, p.origin, p.height()))
            .collect();
        let any: Vec<String> = ps
            .iter()
            .filter(|p| p.cells().any(|c| c.z == zf && (x0..x1).contains(&c.x) && (y0..y1).contains(&c.y)))
            .map(|p| format!("{}@{:?}h{}", p.part, p.origin, p.height()))
            .collect();
        eprintln!(
            "face `{}` offset {offset:?}: box x {x0}..{x1} y {y0}..{y1} (mm {lo:?}–{hi:?}), front z {zf}, boss {boss:.2}; {} spots, {} mounts; tall bricks on the front: {tall:?}; all parts on the front: {any:?}",
            f.name,
            spots.len(),
            mounts.len()
        );
    }
    if mounts.is_empty() {
        let text = if boss > 0.0 {
            "no side stud fits under it clear of the plates below (a socket needs a 3.4 mm radius inside the outline and its boss 4.5 mm clear of the lower plates); make it bigger or let it reach past the plates under it"
        } else {
            "no side stud fits under it (a socket needs a 3.4 mm radius inside the outline over a printed brick at least 3 plates tall, at a cell centre 4 mm under a course top); make it bigger, or move it over the body's flat front"
        };
        return Err(NoFit { text: text.into(), no_mount: true, spots, through });
    }
    // The two farthest apart (the first found on a tie), or the only one.
    let mut pick = vec![mounts[0]];
    let mut best = -1.0;
    for a in 0..mounts.len() {
        for b in a + 1..mounts.len() {
            let d = (mounts[a].at[0] - mounts[b].at[0]).hypot(mounts[a].at[1] - mounts[b].at[1]);
            if d > best + 1e-9 {
                best = d;
                pick = vec![mounts[a], mounts[b]];
            }
        }
    }
    // The plate in its print frame: grid-mm less the outline's low corner.
    let o = lo;
    let rel = |p: [f64; 2]| [p[0] - o[0], p[1] - o[1]];
    let mut lines = Vec::new();
    let mut cut = 0;
    for l in &f.lines {
        // Keep the runs of points inside the outline (a groove can't leave the plate).
        let mut run: Vec<[f64; 2]> = Vec::new();
        for &q in &l.points {
            let q = mv(q);
            if point_in_polygon(q, &outline) && edge_distance(q, &outline) >= l.width / 2.0 {
                run.push(rel(q));
            } else {
                cut += 1;
                if run.len() >= 2 {
                    lines.push(FaceLine { points: std::mem::take(&mut run), width: l.width, depth: l.depth });
                }
                run.clear();
            }
        }
        if run.len() >= 2 {
            lines.push(FaceLine { points: run, width: l.width, depth: l.depth });
        }
    }
    let mut dots = Vec::new();
    for d in &f.dots {
        let q = mv(d.at);
        if point_in_polygon(q, &outline) && edge_distance(q, &outline) >= d.diameter / 2.0 {
            dots.push(FaceDot { at: rel(q), diameter: d.diameter, raised: d.raised });
        } else {
            cut += 1;
        }
    }
    if cut > 0 {
        notes.push(format!("face plate `{}`: {cut} line point(s) or dot(s) off the plate were left out", f.name));
    }
    let plate = FacePlate {
        outline: outline.iter().map(|&p| rel(p)).collect(),
        thickness: f.thickness,
        lines,
        dots,
        sockets: pick.iter().map(|m| rel(m.at)).collect(),
        boss,
    };
    let depth = plate.max_groove_depth();
    if f.lines.iter().any(|l| l.depth > depth + 1e-9) {
        notes.push(format!("face plate `{}`: grooves made {depth:.2} mm deep at most, so the sockets keep a floor", f.name));
    }
    // The placement's box: columns, plate rows and depth (z) rows it reaches.
    let plate_front = back - f.thickness;
    let z_lo = plate_front - if plate.dots.iter().any(|d| d.raised) { DOT_RELIEF } else { 0.0 };
    let (cz0, cz1) = ((z_lo / 8.0).floor() as i32, (mouth / 8.0 - 1e-9).ceil() as i32);
    let (w, d, plates) = (x1 - x0, cz1 - cz0, y1 - y0);
    if !(1..=255).contains(&w) || !(1..=255).contains(&d) || !(1..=255).contains(&plates) {
        return Err(fail("it is too large".into()));
    }
    let cells: Vec<(u8, u8)> = (0..d).flat_map(|lz| (0..w).map(move |lx| (lx as u8, lz as u8))).collect();
    let top_mm = 3.2 * f64::from(y1);
    let sockets: Vec<SideStud> = pick
        .iter()
        .map(|m| SideStud {
            cell: ((((m.at[0] / 8.0).floor() as i32) - x0) as u8, ((zf - 1) - cz0) as u8),
            face: Face::Back,
            below_top_mm: (top_mm - m.at[1]) as f32,
        })
        .collect();
    // Display mesh: print frame → grid-mm (`Z` = mouth − z) → LDU about the box's top centre.
    let (cx, cz) = (8.0 * (f64::from(x0) + f64::from(w) / 2.0), 8.0 * (f64::from(cz0) + f64::from(d) / 2.0));
    let (pos, idx) = plate.display_mesh();
    let mesh = DetailMesh {
        positions: pos
            .iter()
            .map(|v| {
                let (x, y, z) = (v[0] + o[0], v[1] + o[1], mouth - v[2]);
                [((x - cx) * 2.5) as f32, ((top_mm - y) * 2.5) as f32, ((z - cz) * 2.5) as f32]
            })
            .collect(),
        indices: idx,
    };
    // Nothing but other plates may be in the cells it fills.
    let floors = column_floors(&cells, plates as u8, &[], &mesh);
    for (&(lx, lz), &fl) in &floors {
        for k in fl as i32..plates {
            let c = Cell::new(x0 + lx as i32, y0 + k, cz0 + lz as i32);
            if let Some(&j) = owner.get(&c) {
                return Err(fail(format!("it would run into {} at cell ({}, {}, {})", ps[j].name(), c.x, c.y, c.z)));
            }
        }
    }
    Ok(Plan {
        mounts: pick,
        plate,
        outline,
        front: plate_front,
        origin: Cell::new(x0, y0, cz0),
        cells,
        plates: plates as u8,
        sockets,
        mesh,
        notes,
    })
}

/// The body flattened behind the face plates, so they have a wall of bricks to hang on:
/// in each plate's box, every cell row `(x, y)` whose centre is inside the plate's outline
/// (or within [`FLATTEN_MARGIN`] of it) and that has body in it is filled forward to the frontmost body in the box, in the
/// colour of its own front cell. Hidden behind the plate, it turns a round front (a head, a
/// belly) into a flat one. `None` when nothing changes.
pub fn flatten_behind(c: &sf_spec::Compiled) -> Option<sf_spec::Compiled> {
    use sf_core::Fill;
    if c.faces.is_empty() {
        return None;
    }
    let [dx, dy, dz] = c.grid.dims;
    let full = u32::MAX >> (32 - sf_spec::SAMPLES);
    let mut out = c.clone();
    let mut changed = false;
    // The filled runs, (x, z from, z to) by row y: added to the trim surface too, so a brick
    // cut to the curve keeps the flat wall behind the plate.
    let mut runs: Vec<(i32, i32, i32, i32)> = Vec::new();
    for f in &c.faces {
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &f.outline {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let xs = ((lo[0] / 8.0).floor() as i32).max(0)..((hi[0] / 8.0).ceil() as i32).min(dx);
        let ys = ((lo[1] / 3.2).floor() as i32).max(0)..((hi[1] / 3.2).ceil() as i32).min(dy);
        // The frontmost filled z of each row, and of the whole box.
        let front = |g: &sf_core::VoxelGrid, x: i32, y: i32| (0..dz).find(|&z| g.get(Cell::new(x, y, z)).is_filled());
        let rows: Vec<(i32, i32, i32)> = xs
            .clone()
            .flat_map(|x| ys.clone().map(move |y| (x, y)))
            .filter_map(|(x, y)| front(&out.grid, x, y).map(|z| (x, y, z)))
            .collect();
        let Some(zf) = rows.iter().map(|r| r.2).min() else { continue };
        for &(x, y, z) in &rows {
            let centre = [8.0 * f64::from(x) + 4.0, 3.2 * f64::from(y) + 1.6];
            // Inside the outline, or near it: so the courses holding studs are whole.
            let near = point_in_polygon(centre, &f.outline) || edge_distance(centre, &f.outline) <= FLATTEN_MARGIN;
            if z == zf || !near {
                continue;
            }
            let Fill::Solid(col) = out.grid.get(Cell::new(x, y, z)) else { continue };
            for zz in zf..z {
                let cell = Cell::new(x, y, zz);
                out.grid.set(cell, Fill::Solid(col));
                out.samples[((y * dz + zz) * dx + x) as usize] = full;
                changed = true;
            }
            runs.push((x, y, zf, z));
        }
    }
    if !changed {
        return None;
    }
    // Rows of one column with the same run merge into one box (reaching half a cell into the
    // body behind, so they join it).
    runs.sort_by_key(|&(x, y, z0, z1)| (x, z0, z1, y));
    let mut k = 0;
    while k < runs.len() {
        let (x, y0, z0, z1) = runs[k];
        let mut y1 = y0 + 1;
        while k + 1 < runs.len() && runs[k + 1] == (x, y1, z0, z1) {
            y1 += 1;
            k += 1;
        }
        k += 1;
        let lo = [8.0 * f64::from(x), 3.2 * f64::from(y0), 8.0 * f64::from(z0)];
        let hi = [lo[0] + 8.0, 3.2 * f64::from(y1), 8.0 * f64::from(z1) + 4.0];
        let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        out.surface.push(sf_spec::SurfaceShape {
            op: sf_core::TrimOp::Add,
            kind: sf_core::TrimKind::Box { size },
            m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            t: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0],
            aabb: (lo, hi),
        });
    }
    out.grid.mark_interior();
    Some(out)
}

/// Moves every face plate into one last step: plugged onto the side studs once the body
/// is built.
pub fn faces_last(model: &mut sf_core::Model) {
    let plates: Vec<usize> = (0..model.placements.len()).filter(|&i| model.placements[i].is_face_plate()).collect();
    if plates.is_empty() {
        return;
    }
    for s in model.steps.iter_mut() {
        s.retain(|i| !plates.contains(i));
    }
    model.steps.retain(|s| !s.is_empty());
    model.steps.push(plates);
}

#[cfg(test)]
mod tests {
    use crate::{BuildOptions, build};
    use sf_spec::Spec;

    fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
        let pts: Vec<String> = (0..24)
            .map(|k| {
                let a = k as f32 / 24.0 * std::f32::consts::TAU;
                format!("[{:.3},{:.3}]", cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect();
        format!("[{}]", pts.join(","))
    }

    fn figure(faces: &str) -> Spec {
        // A flat figure 8 studs wide, 3 deep, 12 tall (one unit per stud at resolution 12).
        Spec::from_json(&format!(
            r#"{{"title":"plate test","default_color":"Tan","shapes":[{{"shape":"box","center":[0,6,0],"size":[8,12,3]}}],"faces":{faces}}}"#
        ))
        .unwrap()
    }

    fn opts() -> BuildOptions {
        BuildOptions { print: true, resolution: Some(12), ..Default::default() }
    }

    #[test]
    fn a_plate_is_mounted_on_side_studs_and_held() {
        let spec = figure(&format!(
            r#"[{{"name":"leaf","outline":{},"color":"Green","lines":[{{"points":[[-2,8],[0,8.2],[2,8]]}}],"dots":[{{"at":[1.5,7],"raised":true}}]}}]"#,
            ellipse(0.0, 8.0, 2.6, 2.0)
        ));
        let r = build(&spec, &opts(), None).unwrap();
        let m = &r.model;
        let plates: Vec<usize> = (0..m.placements.len()).filter(|&i| m.placements[i].is_face_plate()).collect();
        assert_eq!(plates.len(), 1, "{}", r.report.to_text());
        let plate = &m.placements[plates[0]];
        let def = plate.custom.as_deref().unwrap();
        assert_eq!(def.id, "F001");
        assert_eq!(plate.color, sf_core::Palette::builtin().resolve("Green").unwrap());
        // Two sockets, far apart, and as many side studs on the bricks behind.
        assert_eq!(def.side_studs.len(), 2);
        let studs: Vec<_> = m.placements.iter().flat_map(|p| p.side_studs().into_iter().map(move |s| (p.clone(), s))).filter(|(p, _)| !p.is_face_plate()).collect();
        assert_eq!(studs.len(), 2);
        for (p, (_, face, below)) in &studs {
            assert_eq!(*face, sf_core::Face::Front);
            // 4 mm under a course top, and inside the part.
            let k = (*below as f64 - 4.0) / 9.6;
            assert!(p.height() >= 3 && (k - k.round()).abs() < 1e-4 && (*below as f64) <= 3.2 * p.height() as f64 - 3.2, "{below}");
        }
        // Its mesh and print source are in the model.
        let sf_core::CustomKind::Detail { mesh, .. } = &def.kind else { panic!() };
        assert!(m.meshes.contains_key(mesh));
        let src = &m.details[mesh].source;
        let fp: sf_core::FacePlate = serde_json::from_value(src["face_plate"].clone()).unwrap();
        assert_eq!(fp.sockets.len(), 2);
        assert_eq!(fp.boss, 0.0);
        assert_eq!(fp.lines.len(), 1);
        // Held by the studs (not floating), no overlaps, plugged on in the last step.
        assert!(r.analysis.overlaps.is_empty(), "{:?}", r.analysis.overlaps);
        assert!(!r.analysis.floating.contains(&plates[0]), "{}", r.report.to_text());
        assert!(r.analysis.connections.iter().any(|&(a, b, n)| b == plates[0] && n == 2 && !m.placements[a].is_face_plate()));
        assert_eq!(m.steps.last().unwrap(), &plates);
        let p = r.report.printed.as_ref().unwrap();
        assert_eq!((p.face_plates, p.side_studs), (1, 2));
        assert!(r.report.to_text().contains("Face plates: 1"), "{}", r.report.to_text());
        // The plate stands in front of the body: its cells are all in front of z = 0's face.
        let body_front = m.placements.iter().filter(|p| !p.is_face_plate()).flat_map(|p| p.cells()).map(|c| c.z).min().unwrap();
        assert!(plate.cells().all(|c| c.z < body_front));
        // Bricks with side studs get their own ids.
        let with: Vec<&str> = m.placements.iter().filter(|p| p.custom.as_ref().is_some_and(|c| !c.face_plate && !c.side_studs.is_empty())).map(|p| p.part.as_str()).collect();
        let without: Vec<&str> = m.placements.iter().filter(|p| p.custom.as_ref().is_some_and(|c| !c.face_plate && c.side_studs.is_empty())).map(|p| p.part.as_str()).collect();
        assert!(with.iter().all(|id| !without.contains(id)));
    }

    #[test]
    fn layer_one_stands_on_bosses_and_a_small_nose_is_moved_onto_a_stud() {
        // Two layer-0 leaves side by side, a layer-1 leaf over both, a small nose.
        let spec = figure(&format!(
            r#"[{{"name":"left","outline":{},"color":"Green"}},
                {{"name":"right","outline":{},"color":"Green"}},
                {{"name":"top","outline":{},"layer":1,"color":"Bright Green"}},
                {{"name":"nose","outline":{},"color":"Yellow"}}]"#,
            ellipse(-2.0, 4.0, 1.8, 1.6),
            ellipse(2.0, 4.0, 1.8, 1.6),
            ellipse(0.0, 6.6, 3.5, 1.8),
            ellipse(0.3, 9.4, 0.6, 0.6),
        ));
        let r = build(&spec, &opts(), None).unwrap();
        let m = &r.model;
        let text = r.report.to_text();
        let plate = |name: &str| {
            m.placements
                .iter()
                .find(|p| p.custom.as_ref().is_some_and(|c| matches!(&c.kind, sf_core::CustomKind::Detail { name: n, .. } if n == &format!("face plate {name}"))))
                .unwrap_or_else(|| panic!("no plate {name}: {text}"))
        };
        let src = |name: &str| -> sf_core::FacePlate {
            let sf_core::CustomKind::Detail { mesh, .. } = &plate(name).custom.as_ref().unwrap().kind else { panic!() };
            serde_json::from_value(m.details[mesh].source["face_plate"].clone()).unwrap()
        };
        assert_eq!(src("left").boss, 0.0);
        let top = src("top");
        // Over a 4 mm leaf, plus the gap.
        assert!((top.boss - (4.0 + sf_core::face::LAYER_GAP)).abs() < 1e-6, "{}", top.boss);
        assert!(!top.sockets.is_empty());
        // The nose (9.6 mm across) needs its stud within 1.4 mm of its centre: it is moved
        // onto one unless it happens to sit on one.
        let nose = src("nose");
        assert_eq!(nose.sockets.len(), 1);
        let c = sf_core::face::centroid(&nose.outline);
        assert!((nose.sockets[0][0] - c[0]).hypot(nose.sockets[0][1] - c[1]) < 1.4, "{text}");
        assert!(r.analysis.overlaps.is_empty(), "{:?}", r.analysis.overlaps);
        assert!(r.analysis.floating.is_empty(), "{text}");
    }

    #[test]
    fn plates_that_cannot_be_held_are_left_off_with_a_warning() {
        let spec = figure(&format!(
            r#"[{{"name":"speck","outline":{}}},{{"name":"far","outline":{}}},{{"name":"twin","outline":{}}},{{"name":"twin2","outline":{}}}]"#,
            ellipse(-3.0, 1.0, 0.3, 0.3),
            ellipse(20.0, 20.0, 2.0, 2.0),
            ellipse(1.5, 8.0, 2.0, 2.0),
            ellipse(2.5, 8.0, 2.0, 2.0),
        ));
        let r = build(&spec, &opts(), None).unwrap();
        let w = r.report.warnings.join("\n");
        assert!(w.contains("face plate `speck` left off"), "{w}");
        assert!(w.contains("face plate `far` left off: there is no body"), "{w}");
        assert!(w.contains("face plate `twin2` left off: it overlaps face plate `twin`"), "{w}");
        assert_eq!(r.model.placements.iter().filter(|p| p.is_face_plate()).count(), 1);
        // Catalog mode skips faces with a note.
        let r = build(&spec, &BuildOptions { resolution: Some(12), ..Default::default() }, None).unwrap();
        assert!(r.report.warnings.iter().any(|w| w.contains("need print mode")));
    }
}
