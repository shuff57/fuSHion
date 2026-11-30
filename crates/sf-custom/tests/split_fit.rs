//! Split-fit bricks (the default profile): X2 flared studs on top, L2 split tubes with root
//! cones and E3 lined walls underneath. Every stage's volume is checked against its closed
//! form by `build`; here, which stages each brick gets, its size, and that it prints as one
//! closed mesh. Set `SPLIT_FIT_OUT=<dir>` to keep the STLs.

use sf_custom::{CustomShape, StudProfile, analyze_stl, build};

fn rect(w: i32, d: i32) -> Vec<(i32, i32)> {
    (0..w).flat_map(|i| (0..d).map(move |j| (i, j))).collect()
}

fn units(cells: &[(i32, i32)]) -> Vec<Vec<(i32, i32)>> {
    cells.iter().map(|&c| vec![c]).collect()
}

#[test]
fn split_fit_bricks_build_with_exact_stage_volumes() {
    let p = StudProfile::split_fit();
    assert_eq!(StudProfile::default(), p);
    let l = vec![(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (0, 2)];
    let cases: Vec<(&str, CustomShape, &[&str], &[&str])> = vec![
        // name, shape, stages it must have, stages it must not
        ("2x4x3", CustomShape::Box { w: 2, d: 4, plates: 3 }, &["TubeCones", "TubeSlits", "Grooves", "Studs", "StudSlits"], &["WallGrips", "Ribs"]),
        ("1x1x3", CustomShape::Box { w: 1, d: 1, plates: 3 }, &["WallGrips", "WallGripsY", "GripLeadIns", "Studs"], &["Tubes", "TubeSlits"]),
        ("1x4x3", CustomShape::Box { w: 1, d: 4, plates: 3 }, &["WallGrips", "WallGripsY", "GripLeadIns"], &["Tubes"]),
        ("2x2x1", CustomShape::Box { w: 2, d: 2, plates: 1 }, &["TubeSlits", "Studs"], &["TubeCones", "WallGrips"]),
        ("1x2x1", CustomShape::Box { w: 1, d: 2, plates: 1 }, &["WallGrips", "GripLeadIns"], &["Tubes"]),
        ("4x4x2", CustomShape::Box { w: 4, d: 4, plates: 2 }, &["TubeCones", "TubeSlits"], &["WallGrips"]),
        ("slope2x2", CustomShape::Slope45 { w: 2, d: 2, plates: 3 }, &["TubeSlits", "Roof"], &["TubeCones", "WallGrips"]),
        (
            "L6x3 labelled",
            CustomShape::Printed { cells: l.clone(), plates: 3, units: units(&l), label: Some("B017".into()), trim: None, sockets: None, side_studs: Vec::new() },
            &["TubeCones", "TubeSlits", "WallGrips", "GripLeadIns", "Studs"],
            &[],
        ),
        (
            "1x3 two studs",
            CustomShape::Printed { cells: rect(1, 3), plates: 3, units: vec![vec![(0, 0)], vec![(0, 2)]], label: None, trim: None, sockets: None, side_studs: Vec::new() },
            &["WallGrips", "Studs"],
            &[],
        ),
    ];
    let out = std::env::var_os("SPLIT_FIT_OUT").map(std::path::PathBuf::from);
    for (name, shape, must, never) in cases {
        let t = std::time::Instant::now();
        let part = build(&shape, &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mesh = analyze_stl(&part.stl).unwrap();
        assert!(mesh.is_watertight(), "{name}");
        let stages: Vec<&str> = part.stage_volumes_mm3.iter().map(|s| s.0.as_str()).collect();
        eprintln!("{name}: {:.1} mm³ in {:.1} s, stages {stages:?}", part.volume_mm3, t.elapsed().as_secs_f64());
        for s in must {
            assert!(stages.contains(s), "{name}: no {s} stage in {stages:?}");
        }
        for s in never {
            assert!(!stages.contains(s), "{name}: unexpected {s} stage");
        }
        // Studs stand 1.7 mm over the top.
        if stages.contains(&"Studs") {
            let plates = match shape {
                CustomShape::Box { plates, .. } | CustomShape::Slope45 { plates, .. } | CustomShape::Printed { plates, .. } => plates,
                _ => unreachable!(),
            };
            assert!((part.bbox_mm.1[2] - (p.body_height(plates) + 1.7)).abs() < 1e-6, "{name}");
        }
        if let Some(dir) = &out {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("{}.stl", name.replace(' ', "-"))), &part.stl).unwrap();
        }
    }
}

#[test]
fn split_fit_refuses_a_one_wide_slope() {
    let e = build(&CustomShape::Slope45 { w: 1, d: 2, plates: 3 }, &StudProfile::split_fit()).unwrap_err();
    assert!(e.to_string().contains("1-wide"), "{e}");
}
