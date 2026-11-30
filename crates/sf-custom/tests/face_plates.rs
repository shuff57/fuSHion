//! Side studs on printed bricks and the face plates that plug onto them (R05's joint).
//! `build` checks every stage's volume against its closed form, the SideStuds stage too.
//! Set `FACE_PLATE_OUT=<dir>` to keep the STLs.

use sf_core::face::{FaceDot, FaceLine, FacePlate, SOCKET_DEPTH};
use sf_core::{Face, SideStud};
use sf_custom::{CustomShape, StudProfile, analyze_stl, build, face_plate, inside_mesh, plan, side_stud_volume};

fn printed(cells: Vec<(i32, i32)>, plates: u32, side_studs: Vec<SideStud>) -> CustomShape {
    let units = cells.iter().map(|&c| vec![c]).collect();
    CustomShape::Printed { cells, plates, units, label: Some("B001".into()), trim: None, sockets: None, side_studs }
}

fn stud(cell: (u8, u8), face: Face) -> SideStud {
    SideStud { cell, face, below_top_mm: 4.0 }
}

fn save(name: &str, stl: &[u8]) {
    if let Some(dir) = std::env::var_os("FACE_PLATE_OUT").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}.stl")), stl).unwrap();
    }
}

#[test]
fn bricks_with_side_studs_build_with_exact_stage_volumes() {
    let p = StudProfile::split_fit();
    let liner = p.split.unwrap().liner(&p);
    let cases = [
        // A 2×2 brick: the front cells have a tube at a corner, so a plain 1.2 mm wall.
        ("2x2 two front studs", printed(vec![(0, 0), (1, 0), (0, 1), (1, 1)], 3, vec![stud((0, 0), Face::Front), stud((1, 0), Face::Front)]), 2.0 * side_stud_volume(p.wall)),
        // A 1×3 brick: no tubes, every wall lined (E3), so the bore goes through the lining too.
        ("1x3 lined front and side", printed(vec![(0, 0), (0, 1), (0, 2)], 3, vec![stud((0, 0), Face::Front), stud((0, 1), Face::Left)]), 2.0 * side_stud_volume(p.wall + liner)),
        // A taller part: a stud a course lower too.
        ("2x2x6 two heights", printed(vec![(0, 0), (1, 0), (0, 1), (1, 1)], 6, vec![stud((0, 0), Face::Front), SideStud { cell: (1, 0), face: Face::Front, below_top_mm: 13.6 }]), 2.0 * side_stud_volume(p.wall)),
    ];
    for (name, shape, want) in cases {
        let pl = plan(&shape, &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        let k = pl.stages.iter().position(|s| s.name == "SideStuds").unwrap_or_else(|| panic!("{name}: no SideStuds stage"));
        let delta = pl.stages[k].volume_mm3 - pl.stages[k - 1].volume_mm3;
        assert!((delta - want).abs() < 1e-9, "{name}: {delta} vs {want}");
        // Studs reach 1.6 mm past the front wall (at 0.1 mm clearance): the box grows.
        assert!((pl.bbox_mm.0[1] - (0.1 - 1.6)).abs() < 1e-6, "{name}: {:?}", pl.bbox_mm);
        let t = std::time::Instant::now();
        let part = build(&shape, &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(analyze_stl(&part.stl).unwrap().is_watertight(), "{name}");
        let stages: Vec<&str> = part.stage_volumes_mm3.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(stages.last(), Some(&"SideStuds"), "{name}: {stages:?}");
        eprintln!("{name}: {:.1} mm³ in {:.1} s", part.volume_mm3, t.elapsed().as_secs_f64());
        // The bore is open from the tip through the wall: a point on its axis in the wall is
        // empty, and the stud's ring beside it is solid.
        let h = p.body_height(shape.plates());
        let z = h - 4.0;
        assert!(!inside_mesh(&part.stl, [4.0, 0.1 - 0.8, z]), "{name}: bore blocked in the stud");
        assert!(!inside_mesh(&part.stl, [4.0, 0.7, z]), "{name}: bore blocked in the wall");
        assert!(inside_mesh(&part.stl, [4.0 + 2.0, 0.1 - 0.8, z]), "{name}: no stud ring");
        save(&name.replace(' ', "-"), &part.stl);
    }
}

#[test]
fn side_studs_are_refused_where_they_cannot_go() {
    let p = StudProfile::split_fit();
    let sq = vec![(0, 0), (1, 0), (0, 1), (1, 1)];
    for (why, shape) in [
        ("a plate", printed(sq.clone(), 2, vec![stud((0, 0), Face::Front)])),
        ("an inner wall", printed(sq.clone(), 3, vec![stud((0, 0), Face::Right)])),
        ("too near the top", printed(sq.clone(), 3, vec![SideStud { cell: (0, 0), face: Face::Front, below_top_mm: 2.0 }])),
        ("too near the bottom", printed(sq.clone(), 3, vec![SideStud { cell: (0, 0), face: Face::Front, below_top_mm: 8.0 }])),
        ("not a cell", printed(sq.clone(), 3, vec![stud((3, 0), Face::Front)])),
        ("twice", printed(sq.clone(), 3, vec![stud((0, 0), Face::Front), stud((0, 0), Face::Front)])),
    ] {
        assert!(plan(&shape, &p).is_err(), "{why} should be refused");
    }
    // Not on a curved brick.
    let mut s = printed(sq, 3, vec![stud((0, 0), Face::Front)]);
    if let CustomShape::Printed { trim, .. } = &mut s {
        *trim = Some(sf_core::Trim { shapes: Vec::new(), protect: Vec::new(), overhang: false });
    }
    assert!(build(&s, &p).is_err());
}

fn leaf(boss: f64) -> FacePlate {
    // A 26 × 20 mm leaf-ish oval with two sockets, a midrib and a closed-eye arc.
    let outline = (0..40)
        .map(|k| {
            let a = k as f64 / 40.0 * std::f64::consts::TAU;
            [13.0 * a.cos() * (1.0 - 0.15 * a.sin()), 10.0 * a.sin()]
        })
        .collect();
    FacePlate {
        outline,
        thickness: 4.0,
        lines: vec![
            FaceLine { points: vec![[-9.0, -3.0], [0.0, 0.0], [9.0, 3.0]], width: 0.8, depth: 0.6 },
            FaceLine { points: vec![[-5.0, 4.0], [-2.5, 2.8], [0.0, 2.5], [2.5, 2.8], [5.0, 4.0]], width: 1.0, depth: 0.6 },
        ],
        dots: vec![FaceDot { at: [6.0, -5.0], diameter: 1.6, raised: true }, FaceDot { at: [-6.0, -5.0], diameter: 1.6, raised: false }],
        sockets: vec![[-4.0, -2.0], [4.0, -2.0]],
        boss,
    }
}

#[test]
fn face_plates_print_as_one_watertight_body_with_open_sockets() {
    for (name, boss) in [("leaf layer 0", 0.0), ("leaf layer 1", 4.36)] {
        let plate = leaf(boss);
        let t = std::time::Instant::now();
        let part = face_plate(&plate).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mesh = analyze_stl(&part.stl).unwrap();
        assert!(mesh.is_watertight(), "{name}");
        eprintln!("{name}: {:.0} mm³ in {:.1} s", part.volume_mm3, t.elapsed().as_secs_f64());
        // Face up on the bed: z from 0 to the front (plus a raised dot).
        assert!(part.bbox_mm.0[2].abs() < 1e-6, "{name}: {:?}", part.bbox_mm);
        let top = part.bbox_mm.1[2];
        assert!(top > plate.front() - 0.05 && top < plate.front() + 0.65, "{name}: {:?}", part.bbox_mm);
        // Sockets open to their floor (`face_plate` checks this too), solid beside them.
        for s in &plate.sockets {
            assert!(!inside_mesh(&part.stl, [s[0], s[1], SOCKET_DEPTH - 0.3]), "{name}");
            assert!(inside_mesh(&part.stl, [s[0] + 3.2, s[1], 1.0]), "{name}: no wall round the socket");
        }
        // The midrib groove is cut into the front.
        assert!(!inside_mesh(&part.stl, [4.5, 1.5, plate.front() - 0.3]), "{name}: no groove");
        assert!(inside_mesh(&part.stl, [4.5, -4.5, plate.front() - 0.8]), "{name}: front not solid off the groove");
        save(&name.replace(' ', "-"), &part.stl);
        // Rebuilds from a recorded source, as the print set does.
        let again = sf_custom::rebuild_detail(&serde_json::json!({"face_plate": plate})).unwrap();
        assert!((again.volume_mm3 - part.volume_mm3).abs() < 1e-6);
    }
    let mut none = leaf(0.0);
    none.sockets.clear();
    assert!(face_plate(&none).is_err(), "a plate needs a socket");
}
