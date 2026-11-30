//! Face plates in a spec: flat printed plates (a face, a mask, leaf faces, an emblem) that
//! plug onto side studs on the front of the body (see `sf_core::face`). Claude draws each as
//! an outline on the body's front plane; the engine finds the side studs that hold it.

use crate::{GridMap, resolve_color};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use sf_core::{ColorId, Palette, face};

/// Most face plates one spec may have.
pub const MAX_FACES: usize = 16;
/// Most points in a plate's outline.
pub const MAX_OUTLINE: usize = 256;
/// The highest layer: 2 stands over layers 0 and 1 (a nose over a leaf mask).
pub const MAX_LAYER: u8 = 2;

/// One face plate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacePlateSpec {
    /// A short unique name, e.g. `"leaf_upper_left"`.
    pub name: String,
    /// The plate's outline: a closed polygon of `[x, y]` points on the body's front plane,
    /// in spec units (x across, the viewer's right; y up), as the shapes use.
    pub outline: Vec<[f32; 2]>,
    /// Colour (default: the spec's `default_color`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// 0: lies on the body. 1: lies over layer-0 plates (stands forward by their thickness
    /// on bosses, so it may overlap them). 2: over layers 0 and 1 (a nose on a leaf mask).
    #[serde(default)]
    pub layer: u8,
    /// Thickness in mm (default 4.0; 3.6–10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_mm: Option<f32>,
    /// Grooves engraved in the front: veins, closed-eye arcs, a mouth.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<FaceLineSpec>,
    /// Dots on the front, raised or sunk.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dots: Vec<FaceDotSpec>,
    /// Which side of the body the plate faces. Only `"front"` is made for now.
    #[serde(default)]
    pub facing: Facing,
}

/// An engraved groove: a polyline in spec units on the front plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceLineSpec {
    pub points: Vec<[f32; 2]>,
    /// Groove width, mm (default 0.8; 0.4–3).
    #[serde(default = "line_width")]
    pub width_mm: f32,
    /// Groove depth, mm (default 0.6; 0.2–1).
    #[serde(default = "line_depth")]
    pub depth_mm: f32,
}

/// A dot on the front.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceDotSpec {
    /// Centre, spec units on the front plane.
    pub at: [f32; 2],
    /// Diameter, mm (default 1.6; 0.8–8).
    #[serde(default = "dot_diameter")]
    pub diameter_mm: f32,
    /// Raised 0.6 mm (true) or sunk 0.6 mm (false, the default).
    #[serde(default)]
    pub raised: bool,
}

fn line_width() -> f32 {
    0.8
}
fn line_depth() -> f32 {
    0.6
}
fn dot_diameter() -> f32 {
    1.6
}

/// Which way a plate faces.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    #[default]
    Front,
    Back,
    Left,
    Right,
}

/// A face plate mapped onto the model's front plane, in **grid-mm** (`X = 8·x`, `Y = 3.2·y`
/// for grid position `(x, y)`, as `SurfaceShape`), the outline counter-clockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct GridFace {
    pub name: String,
    pub outline: Vec<[f64; 2]>,
    pub color: ColorId,
    pub layer: u8,
    pub thickness: f64,
    pub lines: Vec<GridFaceLine>,
    pub dots: Vec<GridFaceDot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridFaceLine {
    pub points: Vec<[f64; 2]>,
    pub width: f64,
    pub depth: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridFaceDot {
    pub at: [f64; 2],
    pub diameter: f64,
    pub raised: bool,
}

/// Checks the spec's faces and maps them onto the grid.
pub(crate) fn compile(
    faces: &[FacePlateSpec],
    map: &GridMap,
    palette: &Palette,
    default_color: ColorId,
    warnings: &mut Vec<String>,
) -> Result<Vec<GridFace>> {
    if faces.is_empty() {
        return Ok(Vec::new());
    }
    if matches!(map, GridMap::Relief { .. }) {
        warnings.push("`faces` are for sculptures (shapes), not reliefs; skipped them".into());
        return Ok(Vec::new());
    }
    if faces.len() > MAX_FACES {
        bail!("{} face plates; at most {MAX_FACES}", faces.len());
    }
    let to_mm = |p: [f32; 2]| -> [f64; 2] {
        let g = map.to_grid([p[0], p[1], 0.0]);
        [8.0 * f64::from(g[0]), 3.2 * f64::from(g[1])]
    };
    let finite = |p: &[f32; 2]| p.iter().all(|v| v.is_finite());
    let mut names = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for f in faces {
        let n = &f.name;
        if n.trim().is_empty() {
            bail!("every face plate needs a `name`");
        }
        if !names.insert(n.clone()) {
            bail!("two face plates are named `{n}`; names must be unique");
        }
        if f.facing != Facing::Front {
            bail!("face plate `{n}`: only `\"facing\": \"front\"` is made for now (plates on the front of the body)");
        }
        if f.layer > MAX_LAYER {
            bail!("face plate `{n}`: `layer` is 0 (on the body), 1 (over layer-0 plates) or 2 (over both, e.g. a nose), got {}", f.layer);
        }
        if !(3..=MAX_OUTLINE).contains(&f.outline.len()) {
            bail!("face plate `{n}`: `outline` needs 3 to {MAX_OUTLINE} points, got {}", f.outline.len());
        }
        if !f.outline.iter().all(finite) {
            bail!("face plate `{n}`: outline points must be finite numbers");
        }
        let mut outline: Vec<[f64; 2]> = f.outline.iter().map(|&p| to_mm(p)).collect();
        // Drop repeated points (a closing point equal to the first, say).
        outline.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6);
        if outline.len() > 3 && (outline[0][0] - outline[outline.len() - 1][0]).hypot(outline[0][1] - outline[outline.len() - 1][1]) < 1e-6 {
            outline.pop();
        }
        if face::self_intersects(&outline) {
            bail!("face plate `{n}`: the outline crosses itself; draw it as one simple closed loop");
        }
        let a = face::area(&outline);
        if a.abs() < 4.0 {
            bail!("face plate `{n}`: the outline encloses {:.1} mm², too small to print (at least 4 mm²)", a.abs());
        }
        if a < 0.0 {
            outline.reverse();
        }
        let thickness = f64::from(f.thickness_mm.unwrap_or(face::DEFAULT_THICKNESS as f32));
        if !(face::MIN_THICKNESS..=face::MAX_THICKNESS).contains(&thickness) {
            bail!(
                "face plate `{n}`: `thickness_mm` is {thickness} mm; it must be {}–{} mm (a socket needs the room)",
                face::MIN_THICKNESS,
                face::MAX_THICKNESS
            );
        }
        let mut lines = Vec::new();
        for (k, l) in f.lines.iter().enumerate() {
            if l.points.len() < 2 || !l.points.iter().all(finite) {
                bail!("face plate `{n}` line {}: give at least 2 finite points", k + 1);
            }
            if !(0.4..=3.0).contains(&l.width_mm) {
                bail!("face plate `{n}` line {}: `width_mm` must be 0.4–3 mm, got {}", k + 1, l.width_mm);
            }
            if !(0.2..=1.0).contains(&l.depth_mm) {
                bail!("face plate `{n}` line {}: `depth_mm` must be 0.2–1 mm, got {}", k + 1, l.depth_mm);
            }
            lines.push(GridFaceLine {
                points: l.points.iter().map(|&p| to_mm(p)).collect(),
                width: f64::from(l.width_mm),
                depth: f64::from(l.depth_mm),
            });
        }
        let mut dots = Vec::new();
        for (k, d) in f.dots.iter().enumerate() {
            if !finite(&d.at) {
                bail!("face plate `{n}` dot {}: `at` must be finite numbers", k + 1);
            }
            if !(0.8..=8.0).contains(&d.diameter_mm) {
                bail!("face plate `{n}` dot {}: `diameter_mm` must be 0.8–8 mm, got {}", k + 1, d.diameter_mm);
            }
            dots.push(GridFaceDot { at: to_mm(d.at), diameter: f64::from(d.diameter_mm), raised: d.raised });
        }
        let color = match &f.color {
            Some(c) => resolve_color(palette, c, warnings),
            None => default_color,
        };
        out.push(GridFace { name: n.clone(), outline, color, layer: f.layer, thickness, lines, dots });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use crate::{CompileOptions, Spec, compile};
    use sf_core::Palette;

    const BODY: &str = r#"{"shape":"box","center":[0,2,0],"size":[4,4,2],"color":"Tan"}"#;

    fn build(faces: &str) -> anyhow::Result<crate::Compiled> {
        let s = Spec::from_json(&format!(r#"{{"shapes":[{BODY}],"faces":{faces}}}"#))?;
        compile(&s, &Palette::builtin(), &CompileOptions { resolution: Some(4), image: None, fill: None })
    }

    #[test]
    fn faces_parse_with_defaults_and_map_to_grid_mm() {
        // Drawn clockwise: compiled counter-clockwise.
        let c = build(
            r#"[{"name":"leaf","outline":[[-1,1],[-1,3],[1,3],[1,1]],"color":"Green",
                "lines":[{"points":[[-0.5,2],[0.5,2]]}],"dots":[{"at":[0,2.5],"raised":true}]}]"#,
        )
        .unwrap();
        assert_eq!(c.faces.len(), 1);
        let f = &c.faces[0];
        assert_eq!((f.layer, f.thickness), (0, 4.0));
        assert_eq!(f.color, Palette::builtin().resolve("Green").unwrap());
        assert!(sf_core::face::area(&f.outline) > 0.0);
        // Resolution 4 over a 4-unit box: 1 unit = 1 stud = 8 mm across, 2.5 plates = 8 mm up.
        let xs: Vec<f64> = f.outline.iter().map(|p| p[0]).collect();
        let w = xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
        assert!((w - 16.0).abs() < 1e-3, "{w}");
        let ys: Vec<f64> = f.outline.iter().map(|p| p[1]).collect();
        let h = ys.iter().cloned().fold(f64::MIN, f64::max) - ys.iter().cloned().fold(f64::MAX, f64::min);
        assert!((h - 16.0).abs() < 1e-3, "{h}");
        assert_eq!((f.lines[0].width, f.lines[0].depth), (0.8f32 as f64, 0.6f32 as f64));
        assert!(f.dots[0].raised && (f.dots[0].diameter - 1.6).abs() < 1e-6);
        // Round trip keeps it.
        let s = Spec::from_json(&format!(r#"{{"shapes":[{BODY}],"faces":[{{"name":"a","outline":[[0,0],[1,0],[0,1]]}}]}}"#)).unwrap();
        let back: Spec = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.faces, s.faces);
        // No faces: nothing in the JSON.
        let s = Spec::from_json(&format!(r#"{{"shapes":[{BODY}]}}"#)).unwrap();
        assert!(!serde_json::to_string(&s).unwrap().contains("faces"));
    }

    #[test]
    fn bad_faces_get_clear_errors() {
        let sq = r#"[[-1,1],[-1,3],[1,3],[1,1]]"#;
        for (faces, says) in [
            (format!(r#"[{{"name":"a","outline":{sq},"layer":3}}]"#), "layer"),
            (format!(r#"[{{"name":"a","outline":{sq},"thickness_mm":2}}]"#), "thickness_mm"),
            (format!(r#"[{{"name":"a","outline":{sq},"facing":"back"}}]"#), "facing"),
            (r#"[{"name":"a","outline":[[0,0],[1,1]]}]"#.to_string(), "3 to"),
            (r#"[{"name":"a","outline":[[0,0],[2,2],[2,0],[0,2]]}]"#.to_string(), "crosses itself"),
            (format!(r#"[{{"name":"a","outline":{sq}}},{{"name":"a","outline":{sq}}}]"#), "unique"),
            (format!(r#"[{{"name":"a","outline":{sq},"lines":[{{"points":[[0,2]]}}]}}]"#), "2 finite points"),
            (format!(r#"[{{"name":"a","outline":{sq},"lines":[{{"points":[[0,2],[0,1]],"depth_mm":3}}]}}]"#), "depth_mm"),
            (format!(r#"[{{"name":"a","outline":{sq},"dots":[{{"at":[0,2],"diameter_mm":20}}]}}]"#), "diameter_mm"),
        ] {
            let e = build(&faces).err().unwrap_or_else(|| panic!("{faces} should fail"));
            assert!(e.to_string().contains(says), "{faces}: {e}");
        }
        // Reliefs skip faces with a warning.
        let r = Spec::from_json(r#"{"mode":"relief","relief":{"rows":["ab"],"legend":{"a":"Red","b":"Blue"}},"faces":[{"name":"x","outline":[[0,0],[1,0],[0,1]]}]}"#).unwrap();
        let c = compile(&r, &Palette::builtin(), &CompileOptions::default()).unwrap();
        assert!(c.faces.is_empty() && c.warnings.iter().any(|w| w.contains("faces")));
    }

    #[test]
    fn the_guides_example_compiles() {
        let g = crate::GUIDE;
        let start = g.find("\"faces\": [\n").expect("the guide shows a faces example");
        let body = &g[start..];
        let end = body.find("\n```").unwrap();
        let s = Spec::from_json(&format!(r#"{{"shapes":[{{"shape":"box","center":[0,8,0],"size":[14,16,4]}}],{}}}"#, &body[..end])).unwrap();
        let c = compile(&s, &Palette::builtin(), &CompileOptions { resolution: Some(16), image: None, fill: None }).unwrap();
        assert_eq!(c.faces.len(), 2);
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    }
}
