//! A build session: the source image, the current spec, the built model and
//! its report, all mirrored to files in one directory so the desktop app, the
//! CLI and the MCP server (a separate process) see the same state.
//!
//! Files: `source.png`, `spec.json`, `model.json`, `report.json`,
//! `report.txt`, `render.png`, `preview.png` (with its shape spec), `conversation.json`, `history/NNN-spec.json`,
//! `budget.txt`, `height.txt` (figure height in mm for Blender designs), `print.txt` ("1"/"0", build for 3D printing; missing means on),
//! `curves.txt` ("1"/"0", printed bricks follow curved surfaces; missing means off) and
//! `details/<name>.json` (detail designs) with `details/<name>.png` (their pictures).

use anyhow::{Context, Result, bail};
use sf_core::{Availability, DetailDesign, Model, Palette, UnknownAvailability};
use sf_engine::{BuildOptions, Report};
use sf_ldraw::MeshLibrary;
use sf_render::{RenderOptions, View};
use sf_spec::Spec;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PREVIEW_SPEC_KEY: &str = "fuSHion shape spec";

/// Output of one build, ready to hand to Claude.
pub struct BuildOutput {
    pub report: Report,
    pub report_text: String,
    /// PNG bytes of the multi-view render sheet.
    pub sheet_png: Vec<u8>,
}

pub struct Session {
    pub dir: PathBuf,
    /// Every colour a model may use: the colours common as LEGO bricks plus the rest of the
    /// built-in list (printed parts can be any colour). See [`Session::build_palette`].
    pub palette: Palette,
    pub availability: Arc<dyn Availability>,
    pub catalog: Option<Arc<sf_catalog::CatalogIndex>>,
    pub meshes: Arc<MeshLibrary>,
    pub image: Option<image::RgbaImage>,
    pub spec: Option<Spec>,
    pub model: Option<Model>,
    pub report: Option<Report>,
    /// Part budget the user chose (overrides the spec's).
    pub budget: Option<u32>,
    /// How tall a figure designed in Blender is, mm (the design kit enforces it).
    pub height_mm: u32,
    /// Build for 3D printing: every brick designed for its place (default on).
    pub print: bool,
    /// Printed bricks follow the true curved surface (default off: straight bricks step
    /// around curves, and only details get custom shapes).
    pub curves: bool,
    source_mtime: Option<std::time::SystemTime>,
}

/// Views in the render sheet, in order.
pub const SHEET_VIEWS: [View; 6] = [View::Front, View::Right, View::Back, View::Left, View::Top, View::Iso];
/// Views for reliefs (a picture lying flat): top and iso, larger.
pub const RELIEF_VIEWS: [View; 2] = [View::Top, View::Iso];

/// Default figure height for Blender designs, mm (a desk figure; the Leaf Sprout kit is 165).
pub const DEFAULT_HEIGHT_MM: u32 = 165;
/// Heights the user can choose, mm (the design kit accepts 20-600).
pub const HEIGHT_RANGE_MM: std::ops::RangeInclusive<u32> = 40..=400;

pub fn default_sessions_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("fushion").join("sessions")
}

/// Load the shared resources (catalog, meshes). Missing data degrades
/// gracefully: no catalog means unknown availability; no LDraw library means
/// procedural meshes.
/// The colours common enough as real bricks (the catalog's palette), for builds from LEGO parts.
fn lego_palette(catalog: Option<&sf_catalog::CatalogIndex>) -> Palette {
    catalog.map(|c| c.palette()).unwrap_or_else(Palette::builtin)
}

pub fn load_resources() -> (Palette, Arc<dyn Availability>, Option<Arc<sf_catalog::CatalogIndex>>, Arc<MeshLibrary>) {
    let catalog = sf_catalog::CatalogIndex::load_default().ok().flatten().map(Arc::new);
    let mut palette = lego_palette(catalog.as_deref());
    // Printed parts come in any filament colour, so keep the colours too rare as bricks.
    for c in Palette::builtin().colors {
        if palette.get(c.code).is_none() && palette.resolve(&c.name).is_none() {
            palette.colors.push(c);
        }
    }
    let availability: Arc<dyn Availability> = match &catalog {
        Some(c) => c.clone(),
        None => Arc::new(UnknownAvailability),
    };
    let meshes = sf_ldraw::ensure_installed()
        .ok()
        .and_then(|dir| MeshLibrary::open(&dir).ok())
        .unwrap_or_else(MeshLibrary::procedural);
    (palette, availability, catalog, Arc::new(meshes))
}

impl Session {
    /// Open (or create) a session directory, loading any saved state.
    pub fn open(dir: &Path) -> Result<Self> {
        let (palette, availability, catalog, meshes) = load_resources();
        Self::open_with(dir, palette, availability, catalog, meshes)
    }

    pub fn open_with(
        dir: &Path,
        palette: Palette,
        availability: Arc<dyn Availability>,
        catalog: Option<Arc<sf_catalog::CatalogIndex>>,
        meshes: Arc<MeshLibrary>,
    ) -> Result<Self> {
        std::fs::create_dir_all(dir.join("history")).with_context(|| format!("creating {}", dir.display()))?;
        // Absolute, so paths stay valid for child processes run elsewhere.
        let dir = std::fs::canonicalize(dir).with_context(|| format!("resolving {}", dir.display()))?;
        let mut s = Session {
            dir,
            palette,
            availability,
            catalog,
            meshes,
            image: None,
            spec: None,
            model: None,
            report: None,
            budget: None,
            height_mm: DEFAULT_HEIGHT_MM,
            print: true,
            curves: false,
            source_mtime: None,
        };
        s.reload()?;
        Ok(s)
    }

    /// Re-read state files written by another process.
    pub fn reload(&mut self) -> Result<()> {
        let src = self.dir.join("source.png");
        let mtime = std::fs::metadata(&src).and_then(|m| m.modified()).ok();
        if mtime.is_some() && (mtime != self.source_mtime || self.image.is_none()) {
            self.image = Some(image::open(&src)?.to_rgba8());
            self.source_mtime = mtime;
            self.refresh_picture_colours();
        }
        if let Ok(t) = std::fs::read_to_string(self.dir.join("spec.json")) {
            self.spec = serde_json::from_str(&t).ok();
        }
        if let Ok(t) = std::fs::read_to_string(self.dir.join("budget.txt")) {
            self.budget = t.trim().parse().ok();
        }
        self.height_mm = std::fs::read_to_string(self.dir.join("height.txt"))
            .ok()
            .and_then(|t| t.trim().parse().ok())
            .filter(|h| HEIGHT_RANGE_MM.contains(h))
            .unwrap_or(DEFAULT_HEIGHT_MM);
        self.print = std::fs::read_to_string(self.dir.join("print.txt")).map(|t| t.trim() != "0").unwrap_or(true);
        self.curves = std::fs::read_to_string(self.dir.join("curves.txt")).map(|t| t.trim() == "1").unwrap_or(false);
        if let Ok(t) = std::fs::read_to_string(self.dir.join("model.json")) {
            self.model = serde_json::from_str(&t).ok();
        }
        if let Some(m) = &mut self.model {
            // Saved models may use old part ids.
            for p in &mut m.placements {
                p.part = sf_core::parts::canonical(&p.part).to_string();
            }
        }
        self.report = None;
        if let Some(mut m) = self.model.take() {
            self.report = Some(self.analyze(&mut m));
            self.model = Some(m);
        }
        Ok(())
    }

    pub fn set_budget(&mut self, budget: Option<u32>) -> Result<()> {
        self.budget = budget;
        match budget {
            Some(b) => std::fs::write(self.dir.join("budget.txt"), b.to_string())?,
            None => {
                let _ = std::fs::remove_file(self.dir.join("budget.txt"));
            }
        }
        Ok(())
    }

    /// The figure height for Blender designs, mm (clamped to [`HEIGHT_RANGE_MM`]).
    pub fn set_height(&mut self, height_mm: u32) -> Result<()> {
        self.height_mm = height_mm.clamp(*HEIGHT_RANGE_MM.start(), *HEIGHT_RANGE_MM.end());
        std::fs::write(self.dir.join("height.txt"), self.height_mm.to_string())?;
        Ok(())
    }

    /// Build for 3D printing (every brick designed for its place) or with real LEGO parts.
    pub fn set_print(&mut self, print: bool) -> Result<()> {
        self.print = print;
        std::fs::write(self.dir.join("print.txt"), if print { "1" } else { "0" })?;
        Ok(())
    }

    /// Printed bricks follow the true curved surface (trimmed) or stay square blocks.
    pub fn set_curves(&mut self, curves: bool) -> Result<()> {
        self.curves = curves;
        std::fs::write(self.dir.join("curves.txt"), if curves { "1" } else { "0" })?;
        Ok(())
    }

    /// The folder holding this session's detail designs.
    pub fn details_dir(&self) -> PathBuf {
        self.dir.join("details")
    }

    /// Every detail design saved in this session, by name.
    pub fn designs(&self) -> BTreeMap<String, DetailDesign> {
        crate::details::load_all(&self.details_dir())
    }

    /// Design a detail part with SolidCraft (see [`crate::details::make`]), save it under
    /// `name` (replacing an older design of that name) and return it with a PNG picture of
    /// it from four sides in `color` (also saved as `details/<name>.png`).
    pub fn design_detail(&self, request: &serde_json::Value, name: &str, label: &str, color: &str) -> Result<(DetailDesign, Vec<u8>)> {
        let name = crate::details::clean_name(name)?;
        let label = if label.trim().is_empty() { name.replace('_', " ") } else { label.trim().to_string() };
        let design = crate::details::make(request, &name, &label)?;
        let colour = self.palette.resolve(color).unwrap_or(sf_core::color::FILLER);
        let png = crate::details::preview_png(&design, colour, &self.palette, &self.meshes)?;
        let dir = self.details_dir();
        std::fs::create_dir_all(&dir)?;
        write_atomic(&dir.join(format!("{name}.json")), &serde_json::to_string(&design)?)?;
        write_bytes_atomic(&dir.join(format!("{name}.png")), &png)?;
        Ok((design, png))
    }

    /// A picture of a saved design from four sides, as PNG bytes.
    pub fn detail_picture(&self, name: &str, color: &str) -> Result<Vec<u8>> {
        let name = crate::details::clean_name(name)?;
        let designs = self.designs();
        let Some(d) = designs.get(&name) else {
            let have: Vec<&str> = designs.keys().map(String::as_str).collect();
            bail!("no design named `{name}`; designs: {}", if have.is_empty() { "none yet".into() } else { have.join(", ") });
        };
        let colour = self.palette.resolve(color).unwrap_or(sf_core::color::FILLER);
        crate::details::preview_png(d, colour, &self.palette, &self.meshes)
    }

    /// Set the source image (any format `image` reads). Stored as PNG.
    pub fn set_image(&mut self, path: &Path) -> Result<()> {
        let img = image::ImageReader::open(path)
            .and_then(|r| r.with_guessed_format())
            .with_context(|| format!("reading image {}", path.display()))?
            .decode()
            .with_context(|| format!("reading image {}", path.display()))?
            .to_rgba8();
        write_bytes_atomic(&self.dir.join("source.png"), &encode_png(&img)?)?;
        self.image = Some(img);
        self.refresh_picture_colours();
        Ok(())
    }

    /// Set the source image from pixels already in memory (a pasted picture).
    pub fn set_image_rgba(&mut self, img: image::RgbaImage) -> Result<()> {
        write_bytes_atomic(&self.dir.join("source.png"), &encode_png(&img)?)?;
        self.image = Some(img);
        self.refresh_picture_colours();
        Ok(())
    }

    /// Give the palette the picture's own dominant colours (printed parts can be any filament),
    /// replacing those of an earlier picture. LEGO builds never use them
    /// ([`Session::build_palette`]).
    fn refresh_picture_colours(&mut self) {
        self.palette.colors.retain(|c| !crate::picture_colours::is_picture_code(c.code));
        if let Some(img) = &self.image {
            self.palette.colors.extend(crate::picture_colours::extract(img));
        }
    }

    /// The picture's colours as `(name, RRGGBB)`, for the design kit.
    pub fn picture_colours(&self) -> Vec<(String, String)> {
        crate::picture_colours::of_palette(&self.palette)
            .iter()
            .map(|c| (c.name.clone(), format!("{:02X}{:02X}{:02X}", c.rgb[0], c.rgb[1], c.rgb[2])))
            .collect()
    }

    pub fn source_png_path(&self) -> PathBuf {
        self.dir.join("source.png")
    }

    /// The source image as PNG bytes, downscaled so its long side is at most
    /// `max_side` pixels (keeps API requests small).
    pub fn source_png(&self, max_side: u32) -> Result<Vec<u8>> {
        let Some(img) = &self.image else { bail!("no source image set") };
        let (w, h) = img.dimensions();
        let scaled = if w.max(h) > max_side {
            let f = max_side as f32 / w.max(h) as f32;
            image::imageops::resize(
                img,
                ((w as f32 * f) as u32).max(1),
                ((h as f32 * f) as u32).max(1),
                image::imageops::FilterType::Triangle,
            )
        } else {
            img.clone()
        };
        encode_png(&scaled)
    }

    /// Save the continuous design and its render without replacing any brick assembly.
    pub fn preview_spec(&self, spec_json: &str) -> Result<Vec<u8>> {
        let spec = Spec::from_json(spec_json)?;
        let compiled = sf_spec::compile(&spec, &self.build_palette(), &sf_spec::CompileOptions {
            // The preview has no part budget; cap its grid independently of its surface mesh.
            resolution: Some(spec.resolution.unwrap_or(24).min(48)),
            image: self.image.as_ref(),
            fill: None,
        })?;
        let opts = RenderOptions { edges: false, ..Default::default() };
        let mut surface = compiled.surface.clone();
        if let Some(base) = spec.base.as_ref().filter(|_| !surface.is_empty()) {
            let [x, _, z] = compiled.grid.dims;
            let plates = base.plates.clamp(1, sf_spec::MAX_BASE_PLATES);
            let size = [8.0 * f64::from(x), 3.2 * f64::from(plates), 8.0 * f64::from(z)];
            surface.push(sf_spec::SurfaceShape {
                op: sf_core::TrimOp::Add,
                kind: sf_core::TrimKind::Box { size },
                m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                t: size.map(|v| v / 2.0),
                aabb: ([0.0; 3], size),
            });
        }
        let solid = sf_engine::curves::Solid::new(&surface);
        let image = if let Some((mut mesh, normals)) = sf_engine::curves::preview_mesh(&solid) {
            let colors: Vec<_> = mesh.indices.as_chunks::<3>().0.iter().map(|tri| {
                let ids = tri.map(|i| i as usize);
                let p: [f64; 3] = std::array::from_fn(|k| {
                    ids.iter().map(|&i| f64::from(mesh.positions[i][k] - 0.18 * normals[i][k])).sum::<f64>() / 3.0
                });
                let color = compiled.preview_color([p[0], p[2], p[1]]);
                color.unwrap_or(sf_core::color::FILLER)
            }).collect();
            for p in &mut mesh.positions {
                *p = [p[0] * 2.5, -p[2] * 2.5, p[1] * 2.5];
            }
            let normals: Vec<_> = normals.into_iter().map(|n| [n[0], -n[2], n[1]]).collect();
            sf_render::render_surface_sheet(&mesh, &normals, &colors, &self.palette, &SHEET_VIEWS, &opts)
        } else {
            sf_render::render_grid_sheet(&compiled.grid, &self.palette, &RELIEF_VIEWS, &opts)
        };
        // One atomic file keeps the approved image and the spec built from it together.
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, image.width(), image.height());
            encoder.set_color(png::ColorType::Rgba);
            encoder.add_itxt_chunk(PREVIEW_SPEC_KEY.into(), serde_json::to_string(&spec)?)?;
            let mut writer = encoder.write_header()?;
            writer.write_image_data(image.as_raw())?;
            writer.finish()?;
        }
        write_bytes_atomic(&self.preview_png_path(), &png)?;
        Ok(png)
    }

    /// Run a Blender design script (see [`crate::blender`]) and keep its spec as the design
    /// preview, so [`Session::brickify_preview`] packs it. Every script is saved under
    /// `design/`.
    pub fn design_in_blender(&self, script: &str) -> Result<crate::blender::DesignRun> {
        let dir = self.dir.join("design");
        std::fs::create_dir_all(&dir)?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        write_atomic(&dir.join(format!("{stamp}-design.py")), script)?;
        write_atomic(&dir.join("design.py"), script)?;
        let run = crate::blender::run(
            script,
            Some(&self.source_png_path()),
            self.height_mm,
            &if self.print { self.picture_colours() } else { Vec::new() },
            &dir.join("run"),
        )?;
        self.preview_spec(&run.spec_json)?;
        write_atomic(&dir.join("spec.json"), &run.spec_json)?;
        Ok(run)
    }

    pub fn preview_png_path(&self) -> PathBuf {
        self.dir.join("preview.png")
    }

    pub fn saved_preview_spec(&self) -> Result<String> {
        let path = self.preview_png_path();
        let file = std::fs::File::open(&path)
            .with_context(|| format!("opening {} (render a design preview first)", path.display()))?;
        let png = png::Decoder::new(std::io::BufReader::new(file)).read_info()?;
        let chunk = png.info().utf8_text.iter().find(|chunk| chunk.keyword == PREVIEW_SPEC_KEY)
            .context("shape preview is missing its spec; render it again")?;
        Ok(chunk.get_text()?)
    }

    /// Build the saved design at the current budget using curved printable bricks.
    pub fn brickify_preview(&mut self) -> Result<BuildOutput> {
        let spec = self.saved_preview_spec()?;
        let (print, curves) = (self.print, self.curves);
        self.print = true;
        self.curves = true;
        let result = self.build_spec(&spec);
        (self.print, self.curves) = (print, curves);
        result
    }

    /// Build a spec (JSON text), save everything, and return the report and
    /// render sheet.
    /// The palette a build uses: every colour when building for print (parts are printed in
    /// filament), only colours common as bricks when building from LEGO parts.
    pub fn build_palette(&self) -> Palette {
        if self.print { self.palette.clone() } else { lego_palette(self.catalog.as_deref()) }
    }

    pub fn build_spec(&mut self, spec_json: &str) -> Result<BuildOutput> {
        let spec = Spec::from_json(spec_json)?;
        let opts = BuildOptions {
            palette: self.build_palette(),
            availability: self.availability.clone(),
            budget: self.budget,
            print: self.print,
            curves: self.curves,
            details: self.designs(),
            ..Default::default()
        };
        let result = sf_engine::build(&spec, &opts, self.image.as_ref())?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let name = format!("{stamp}-{}-spec.json", std::process::id());
        write_atomic(&self.dir.join("history").join(name), &serde_json::to_string_pretty(&spec)?)?;
        self.spec = Some(spec);
        self.model = Some(result.model);
        self.report = Some(result.report);
        self.save()?;
        let report = self.report.clone().expect("just set");
        let text = report.to_text();
        let sheet = self.render_sheet()?;
        Ok(BuildOutput { report, report_text: text, sheet_png: sheet })
    }

    /// Replace the model after manual edits; recompute steps and report.
    /// Steps and report for a model, with the session's budget filled in.
    fn analyze(&self, model: &mut Model) -> Report {
        let (_, mut r) = sf_engine::reanalyze(model, &self.palette, self.availability.as_ref());
        r.budget = self.budget.or(self.spec.as_ref().and_then(|s| s.budget));
        r
    }

    pub fn set_model(&mut self, mut model: Model) -> Result<Report> {
        let r = self.analyze(&mut model);
        self.model = Some(model);
        self.report = Some(r.clone());
        self.save()?;
        Ok(r)
    }

    /// Adjust the colours of existing printed body bricks against the source front view.
    pub fn refine_brick_colours(&mut self) -> Result<usize> {
        let source = self.image.as_ref().context("the session has no source picture")?;
        let model = self.model.as_mut().context("nothing built yet")?;
        let changed = crate::brick_colours::refine(model, source, &self.palette, &self.meshes);
        if changed != 0 {
            // Part positions and attachments are identical. Preserve the original build report.
            if let Some(report) = &mut self.report {
                let mut counts = BTreeMap::<u16, usize>::new();
                for p in &model.placements {
                    *counts.entry(p.color).or_default() += 1;
                }
                report.colors = counts.into_iter().map(|(code, parts)| sf_engine::ColorUse {
                    color: self.palette.name(code), code, parts
                }).collect();
                report.colors.sort_by_key(|c| std::cmp::Reverse(c.parts));
            }
            self.save()?;
            self.render_sheet()?;
        }
        Ok(changed)
    }

    /// Render the current model's 6-view sheet as PNG bytes and save it.
    pub fn render_sheet(&self) -> Result<Vec<u8>> {
        let Some(model) = &self.model else { bail!("nothing built yet") };
        let relief = model.mode == sf_core::ModelMode::Relief;
        let (views, size): (&[View], u32) = if relief { (&RELIEF_VIEWS, 576) } else { (&SHEET_VIEWS, 384) };
        let opts = RenderOptions { view_size: size, edges: true, background: [236, 238, 241] };
        let img = sf_render::render_sheet(model, &self.palette, &self.meshes, views, &opts);
        let png = encode_png(&img)?;
        write_bytes_atomic(&self.dir.join("render.png"), &png)?;
        if !relief {
            // The front again, unlit, so a scorer can read the colours rather than the lighting.
            let flat = sf_render::render_view_flat(model, &self.palette, &self.meshes, View::Front, size);
            write_bytes_atomic(&self.dir.join("render_flat.png"), &encode_png(&flat)?)?;
        }
        Ok(png)
    }

    fn save(&self) -> Result<()> {
        write_atomic(&self.dir.join("spec.json"), &serde_json::to_string_pretty(&self.spec)?)?;
        if let Some(m) = &self.model {
            write_atomic(&self.dir.join("model.json"), &serde_json::to_string(m)?)?;
        }
        if let Some(r) = &self.report {
            write_atomic(&self.dir.join("report.json"), &serde_json::to_string_pretty(r)?)?;
            write_atomic(&self.dir.join("report.txt"), &r.to_text())?;
        }
        Ok(())
    }

    /// Write the LDraw model, parts CSV, BrickLink wanted list and any
    /// custom printable parts into `out`.
    pub fn export(&self, out: &Path) -> Result<Vec<PathBuf>> {
        self.export_job()?.run(out)
    }

    /// Everything an export needs, detached from the session so it can run
    /// on another thread (custom parts take about a second each).
    pub fn export_job(&self) -> Result<ExportJob> {
        let Some(model) = &self.model else { bail!("nothing built yet") };
        Ok(ExportJob {
            model: model.clone(),
            palette: self.palette.clone(),
            catalog: self.catalog.clone(),
            availability: self.availability.clone(),
            meshes: self.meshes.clone(),
        })
    }

    /// Generate a custom part into the session's `custom` folder.
    pub fn make_custom_part(&self, shape: &serde_json::Value, v2: bool, name: &str) -> Result<crate::custom::MadePart> {
        crate::custom::make_part(shape, v2, &self.dir.join("custom"), name)
    }

    /// Generate a freeform custom part from SolidCraft commands into the
    /// session's `custom` folder.
    pub fn make_custom_from_commands(&self, batch: &serde_json::Value, name: &str) -> Result<crate::custom::MadePart> {
        crate::custom::make_part_from_commands(batch, &self.dir.join("custom"), name)
    }
}

/// A detached export (see [`Session::export_job`]).
#[derive(Clone)]
pub struct ExportJob {
    pub model: Model,
    pub palette: Palette,
    pub catalog: Option<Arc<sf_catalog::CatalogIndex>>,
    pub availability: Arc<dyn Availability>,
    pub meshes: Arc<MeshLibrary>,
}

/// Print advice for the pamphlet's "Before you build" page.
pub const PRINT_SETTINGS: &[&str] = &[
    "Print every part studs up, on its base, exactly as the files are oriented.",
    "0.2 mm layers with a 0.2 mm first layer; every height in these parts is a multiple of 0.2 mm.",
    "0.4 mm nozzle: Arachne (variable line width) on, 0.40-0.42 mm lines, XY compensation 0, no ironing.",
    "PETG holds the fused studs' grip longer than PLA; PLA works for display models.",
    "Bricks have their number engraved underneath (B017 is engraved 017). Details are listed with a picture.",
    "Details marked \"supports\" in print-list.csv need support material under their petals or leaves.",
];

impl ExportJob {
    pub fn run(&self, out: &Path) -> Result<Vec<PathBuf>> {
        self.run_with_progress(out, &|_, _| {})
    }

    /// [`ExportJob::run`], reporting the print files as `(done, total)`.
    pub fn run_with_progress(&self, out: &Path, progress: &(dyn Fn(usize, usize) + Sync)) -> Result<Vec<PathBuf>> {
        let model = &self.model;
        std::fs::create_dir_all(out)?;
        let cat = self.catalog.as_deref();
        let mut written = Vec::new();
        let slug = slug(&model.title);
        let ldr = out.join(format!("{slug}.ldr"));
        std::fs::write(&ldr, sf_export::write_ldr(model, &self.palette))?;
        written.push(ldr);
        let csv = out.join(format!("{slug}-parts.csv"));
        std::fs::write(&csv, sf_export::write_parts_csv(model, &self.palette, cat))?;
        written.push(csv);
        match sf_export::write_bricklink_xml(model, cat, &self.palette) {
            Ok(xml) => {
                let p = out.join(format!("{slug}-bricklink.xml"));
                std::fs::write(&p, xml)?;
                written.push(p);
            }
            Err(e) => eprintln!("BrickLink wanted list skipped: {e}"),
        }
        // Printed parts: one STL/3MF per part design, per colour, plus print-list.csv.
        let printed = model.placements.iter().any(|p| p.custom.is_some());
        // The pamphlet shows what was really printed: a curved brick's SUPPORTS tag comes
        // from the exact part, and a brick that fell back to its plain shape is drawn plain.
        let mut shown = std::borrow::Cow::Borrowed(model);
        if printed && crate::custom::ENABLED {
            let set = crate::custom::export_print_set(model, &self.palette, &out.join("print"), progress)?;
            let supports: std::collections::HashMap<&str, bool> = set.rows.iter().map(|r| (r.id.as_str(), r.supports)).collect();
            let m = shown.to_mut();
            for p in &mut m.placements {
                let Some(def) = p.custom.as_deref_mut() else { continue };
                if def.trim.is_none() {
                    continue;
                }
                if set.notes.iter().any(|n| n.starts_with(&format!("{} printed without its curve", def.id))) {
                    def.trim = None;
                    def.mesh = None;
                } else if let (Some(t), Some(&s)) = (def.trim.as_deref_mut(), supports.get(def.id.as_str())) {
                    t.overhang = s;
                }
            }
            written.extend(set.files);
            if !set.notes.is_empty() {
                let p = out.join("print").join("notes.txt");
                std::fs::write(&p, set.notes.join("\n"))?;
                written.push(p);
            }
        }
        // Instructions pamphlet.
        let opts = sf_pamphlet::PamphletOptions {
            title: Some(model.title.clone()).filter(|t| !t.trim().is_empty()),
            print_settings: if printed { PRINT_SETTINGS.iter().map(|s| s.to_string()).collect() } else { Vec::new() },
            numbers_on_parts: printed,
            filaments: printed.then(crate::filaments::load_prefs),
            ..Default::default()
        };
        let pdf = out.join(format!("{slug}-instructions.pdf"));
        sf_pamphlet::write_pamphlet(&shown, &self.palette, &self.meshes, &opts, &pdf)?;
        written.push(pdf);
        let needs = crate::custom::custom_needs(model, self.availability.as_ref());
        if !needs.is_empty() && crate::custom::ENABLED {
            let (files, notes) = crate::custom::make_needed_parts(&needs, &self.palette, &out.join("custom"))?;
            written.extend(files);
            if !notes.is_empty() {
                let p = out.join("custom").join("notes.txt");
                std::fs::create_dir_all(out.join("custom"))?;
                std::fs::write(&p, notes.join("\n"))?;
                written.push(p);
            }
        }
        Ok(written)
    }
}

pub fn slug(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() { "model".into() } else { s }
}

pub fn encode_png(img: &image::RgbaImage) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img.clone()).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;
    Ok(buf)
}

/// Write via a uniquely named temporary file and rename, so readers in
/// other processes never see a half-written file.
pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    write_bytes_atomic(path, text.as_bytes())
}

pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = path.with_file_name(format!(".{name}.{}.{n}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(())
}
