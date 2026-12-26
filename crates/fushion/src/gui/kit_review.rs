//! Interactive review of the same meshes used by the R05 kit and 3MF plate.
use std::{
    collections::BTreeMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};

use sf_core::{ColorId, CustomKind, Model, color};
use sf_ldraw::MeshLibrary;
use zip::ZipArchive;

use super::{
    ACCENT,
    gpu::{FLAG_SELECTED, LineVertex, Scene},
    viewer,
};
use crate::leaf_sprout::BUILD_PLATE_MM;

const MODELS: &[u8] = include_bytes!("../../assets/leaf-sprout/r05-review-models.zip");

pub(super) struct KitReview {
    assembly: ModelReview,
    plate: ModelReview,
    palette: color::Palette,
    plate_palette: color::Palette,
    meshes: MeshLibrary,
    color_session: Option<PathBuf>,
    colors: BTreeMap<String, ColorId>,
    color_error: Option<String>,
}

impl KitReview {
    pub fn load() -> anyhow::Result<Self> {
        let mut archive = ZipArchive::new(Cursor::new(MODELS))?;
        let assembly = serde_json::from_reader(archive.by_name("assembly.json")?)?;
        let plate = serde_json::from_reader(archive.by_name("plate.json")?)?;
        let colors: Vec<[u8; 3]> = serde_json::from_reader(archive.by_name("colors.json")?)?;
        let mut palette = color::Palette::builtin();
        for (index, rgb) in colors.into_iter().enumerate() {
            palette.colors.push(color::Color {
                code: 2000 + index as u16,
                name: format!("R05 material {}", index + 1),
                rgb,
                bricklink: None,
            });
        }
        Ok(Self {
            assembly: ModelReview::new(assembly, viewer::Preset::Iso, None),
            plate: ModelReview::new(
                plate,
                viewer::Preset::Top,
                Some(f32::from(BUILD_PLATE_MM) / 8.0),
            ),
            plate_palette: palette.clone(),
            palette,
            meshes: MeshLibrary::procedural(),
            color_session: None,
            colors: BTreeMap::new(),
            color_error: None,
        })
    }

    pub fn set_color_session(&mut self, session: &Path) {
        if self.color_session.as_deref() == Some(session) {
            return;
        }
        self.color_session = Some(session.to_owned());
        self.color_error = None;
        self.colors.clear();
        match std::fs::File::open(session.join("r05-colors.json")) {
            Ok(file) => match serde_json::from_reader(file) {
                Ok(colors) => self.colors = colors,
                Err(error) => {
                    self.color_error = Some(format!("Could not read saved colors: {error}"))
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => self.color_error = Some(format!("Could not open saved colors: {error}")),
        }
        self.apply_colors();
    }

    pub fn plate_colors(&self) -> BTreeMap<ColorId, (String, [u8; 3])> {
        self.plate
            .model
            .placements
            .iter()
            .map(|part| {
                (
                    part.color,
                    (self.palette.name(part.color), self.palette.rgb(part.color)),
                )
            })
            .collect()
    }

    pub fn plate_materials(
        &self,
        setup: &super::print_setup::PrintSetup,
    ) -> BTreeMap<String, crate::plate_export::PlateMaterial> {
        self.plate
            .model
            .placements
            .iter()
            .map(|part| {
                (
                    part_name(part).into(),
                    setup.material(part.color, self.palette.rgb(part.color)),
                )
            })
            .collect()
    }

    pub fn apply_filament_preview(&mut self, setup: &super::print_setup::PrintSetup) {
        let palette = self
            .palette
            .colors
            .iter()
            .map(|color| {
                let mut assigned = color.clone();
                assigned.rgb = setup.material(color.code, color.rgb).rgb;
                assigned
            })
            .collect::<Vec<_>>();
        if self.plate_palette.colors != palette {
            self.plate_palette.colors = palette;
            self.plate.scene = None;
        }
    }

    /// The selected piece's colour picker; returns whether anything was drawn (nothing
    /// until a piece is clicked, so the viewer toolbar stays where it is on every tab).
    pub fn edit_colors(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(index) = self.assembly.selected else {
            return false;
        };
        let part = &self.assembly.model.placements[index];
        let name = part_name(part).to_owned();
        let current = self
            .colors
            .get(&name)
            .copied()
            .or_else(|| self.assembly.main_colors.get(&name).copied())
            .unwrap_or(part.color);
        let mut choice = None;
        ui.horizontal(|ui| {
            ui.strong(&name);
            super::report::swatch(ui, self.palette.rgb(current), 18.0, false);
            ui.menu_button("Change color", |ui| {
                ui.set_width(260.0);
                if let Some(color) =
                    super::report::swatch_grid(ui, &color::Palette::builtin(), current)
                {
                    choice = Some(Some(color));
                    ui.close();
                }
            });
            if self.colors.contains_key(&name) && ui.button("Reset color").clicked() {
                choice = Some(None);
            }
        });
        if let Some(choice) = choice {
            if let Some(color) = choice {
                self.colors.insert(name, color);
            } else {
                self.colors.remove(&name);
            }
            self.apply_colors();
            self.color_error = self
                .save_colors()
                .err()
                .map(|error| format!("Could not save colors: {error:#}"));
        }
        if let Some(error) = &self.color_error {
            ui.colored_label(super::ERROR, error);
        }
        true
    }

    fn save_colors(&self) -> anyhow::Result<()> {
        if let Some(session) = &self.color_session {
            let mut file = tempfile::NamedTempFile::new_in(session)?;
            serde_json::to_writer(&mut file, &self.colors)?;
            file.persist(session.join("r05-colors.json"))?;
        }
        Ok(())
    }

    fn apply_colors(&mut self) {
        self.assembly.apply_colors(&self.colors, true);
        self.plate.apply_colors(&self.colors, false);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, plate: bool, scale: f32, generation: &mut u64) {
        if plate {
            self.plate
                .show(ui, scale, &self.plate_palette, &self.meshes, generation);
        } else {
            self.assembly
                .show(ui, scale, &self.palette, &self.meshes, generation);
        }
    }
}

struct ModelReview {
    model: Model,
    camera: viewer::Camera,
    scene: Option<Arc<Scene>>,
    fit_pending: bool,
    aspect: f32,
    scale: f32,
    selected: Option<usize>,
    isolated: bool,
    bed: Option<f32>,
    original_colors: Vec<ColorId>,
    main_colors: BTreeMap<String, ColorId>,
}

impl ModelReview {
    fn new(model: Model, preset: viewer::Preset, bed: Option<f32>) -> Self {
        let mut camera = viewer::Camera::default();
        camera.set_preset(preset);
        let original_colors = model.placements.iter().map(|part| part.color).collect();
        let mut main_colors = BTreeMap::new();
        let mut size_by_part = BTreeMap::new();
        for part in &model.placements {
            let Some(def) = part.custom.as_deref() else {
                continue;
            };
            let CustomKind::Detail { mesh, name } = &def.kind else {
                continue;
            };
            let size = model.meshes.get(mesh).map_or(0, |mesh| mesh.indices.len());
            let largest = size_by_part.entry(name).or_insert(0);
            if size > *largest {
                *largest = size;
                main_colors.insert(name.clone(), part.color);
            }
        }
        Self {
            model,
            camera,
            scene: None,
            fit_pending: true,
            aspect: 0.0,
            scale: 1.0,
            selected: None,
            isolated: false,
            bed,
            original_colors,
            main_colors,
        }
    }

    fn apply_colors(&mut self, colors: &BTreeMap<String, ColorId>, keep_accents: bool) {
        for (part, &original) in self.model.placements.iter_mut().zip(&self.original_colors) {
            let name = part_name(part);
            let main = self.main_colors.get(name).copied() == Some(original);
            part.color = if keep_accents && !main {
                original
            } else {
                colors.get(name).copied().unwrap_or(original)
            };
        }
        self.scene = None;
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        scale: f32,
        palette: &color::Palette,
        meshes: &MeshLibrary,
        generation: &mut u64,
    ) {
        if self.scale != scale {
            self.scale = scale;
            self.scene = None;
            self.fit_pending = true;
        }
        let selected = self
            .selected
            .map(|index| part_name(&self.model.placements[index]));
        let mut preset = None;
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(24, 26, 30))
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for view in [
                        viewer::Preset::Iso,
                        viewer::Preset::Front,
                        viewer::Preset::Right,
                        viewer::Preset::Top,
                    ] {
                        if ui
                            .add(egui::Button::new(view.label()).min_size(egui::vec2(52.0, 32.0)))
                            .clicked()
                        {
                            preset = Some(view);
                        }
                    }
                    if ui
                        .add(egui::Button::new("Fit").min_size(egui::vec2(52.0, 32.0)))
                        .clicked()
                    {
                        self.fit_pending = true;
                    }
                    if let Some(name) = selected {
                        ui.separator();
                        ui.label(name);
                        let label = if self.isolated {
                            "Show all parts"
                        } else {
                            "Isolate part"
                        };
                        if ui.button(label).clicked() {
                            self.isolated = !self.isolated;
                            self.scene = None;
                            self.fit_pending = true;
                        }
                    }
                    ui.separator();
                    ui.label(
                        egui::RichText::new(
                            "Drag to rotate · Scroll to zoom · Click a part to inspect",
                        )
                        .small()
                        .weak(),
                    );
                });
            });
        if let Some(view) = preset {
            self.camera.set_preset(view);
            self.fit_pending = true;
        }

        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        if rect.width() < 10.0 || rect.height() < 10.0 {
            return;
        }
        let aspect = viewer::aspect_of(rect);
        if (aspect - self.aspect).abs() > 0.1 {
            self.aspect = aspect;
            self.fit_pending = true;
        }
        let mut visibility = viewer::visibility(&self.model, None);
        if self.isolated {
            for (visible, part) in visibility.visible.iter_mut().zip(&self.model.placements) {
                *visible = Some(part_name(part)) == selected;
            }
        }
        if self.fit_pending {
            let (mut lo, mut hi) = viewer::model_bounds(Some(&self.model));
            if let Some(side) = self.bed {
                lo = [0.0, 0.0, 0.0];
                hi = [side, hi[1], side];
            }
            if self.isolated
                && let Some(name) = selected
            {
                lo = [f32::INFINITY; 3];
                hi = [f32::NEG_INFINITY; 3];
                for p in self
                    .model
                    .placements
                    .iter()
                    .filter(|p| part_name(p) == name)
                {
                    let (a, b) = viewer::placement_box(p);
                    for axis in 0..3 {
                        lo[axis] = lo[axis].min(a[axis]);
                        hi[axis] = hi[axis].max(b[axis]);
                    }
                }
            }
            self.camera
                .fit(viewer::mul(lo, scale), viewer::mul(hi, scale), aspect);
            self.fit_pending = false;
        }
        if self.scene.is_none() {
            *generation += 1;
            let mut scene = viewer::build_scene(
                *generation,
                &viewer::SceneInput {
                    model: Some(&self.model),
                    palette,
                    meshes,
                    vis: &visibility,
                    selected: self.selected,
                    ghost: None,
                    accent: ACCENT,
                    edges: false,
                },
            );
            if let Some(side) = self.bed {
                // The exact export uses a square bed and bakes millimeter offsets into each mesh.
                scene.lines.clear();
                for i in 0..=10 {
                    let at = i as f32 * side / 10.0;
                    let color = [149, 165, 183, if i == 0 || i == 10 { 180 } else { 60 }];
                    for pos in [
                        [at, 0.0, 0.0],
                        [at, 0.0, side],
                        [0.0, 0.0, at],
                        [side, 0.0, at],
                    ] {
                        scene.lines.push(LineVertex { pos, color });
                    }
                }
            }
            for (_, _, instances) in &mut scene.batches {
                for instance in instances {
                    // Keep the selection outline so it does not mask the new part color.
                    instance.flags &= !FLAG_SELECTED;
                    for column in &mut instance.model {
                        for component in &mut column[..3] {
                            *component *= scale;
                        }
                    }
                }
            }
            for line in scene.lines.iter_mut().chain(&mut scene.overlay_lines) {
                line.pos = viewer::mul(line.pos, scale);
            }
            self.scene = Some(Arc::new(scene));
        }
        let now = ui.input(|i| i.time);
        let result = viewer::show(
            ui,
            rect,
            &mut self.camera,
            self.scene.as_ref().unwrap(),
            ACCENT,
            now,
            None,
        );
        if let Some((origin, direction)) = result.clicked
            && !self.isolated
        {
            let next = self.pick(
                &visibility.visible,
                viewer::mul(origin, 1.0 / scale),
                direction,
            );
            if next != self.selected {
                self.selected = next;
                self.scene = None;
                ui.ctx().request_repaint();
            }
        }
    }

    fn pick(&self, visible: &[bool], origin: viewer::V3, direction: viewer::V3) -> Option<usize> {
        let mut hit = None;
        let mut nearest = f32::INFINITY;
        for (index, placement) in self.model.placements.iter().enumerate() {
            if !visible[index] {
                continue;
            }
            let (lo, hi) = viewer::placement_box(placement);
            if viewer::ray_box(origin, direction, lo, hi).is_none() {
                continue;
            }
            let Some(def) = placement.custom.as_deref() else {
                continue;
            };
            let CustomKind::Detail { mesh, .. } = &def.kind else {
                continue;
            };
            let Some(mesh) = self.model.meshes.get(mesh) else {
                continue;
            };
            // Both review assets bake their rotations into mesh vertices.
            let (offset, _) = placement.ldraw_transform();
            let origin = [
                origin[0] * 20.0 - offset[0],
                -origin[1] * 20.0 - offset[1],
                origin[2] * 20.0 - offset[2],
            ];
            let direction = [direction[0], -direction[1], direction[2]];
            for triangle in mesh.indices.chunks_exact(3) {
                let [a, b, c] =
                    [triangle[0], triangle[1], triangle[2]].map(|i| mesh.positions[i as usize]);
                let edge = viewer::sub(b, a);
                let span = viewer::sub(c, a);
                let cross = viewer::cross(direction, span);
                let det = viewer::dot(edge, cross);
                if det.abs() < 1e-6 {
                    continue;
                }
                let relative = viewer::sub(origin, a);
                let u = viewer::dot(relative, cross) / det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let cross = viewer::cross(relative, edge);
                let v = viewer::dot(direction, cross) / det;
                let t = viewer::dot(span, cross) / det;
                if v >= 0.0 && u + v <= 1.0 && t >= 0.0 && t < nearest {
                    nearest = t;
                    hit = Some(index);
                }
            }
        }
        hit
    }
}

fn part_name(placement: &sf_core::Placement) -> &str {
    match placement.custom.as_deref().map(|def| &def.kind) {
        Some(CustomKind::Detail { name, .. }) => name,
        _ => &placement.part,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn filament_handoff_preserves_the_full_layout_and_embeds_the_spool() {
        let folder = tempfile::tempdir().unwrap();
        let filament = sf_core::filament::library()
            .iter()
            .find(|f| f.family == "PLA")
            .unwrap();
        std::fs::write(
            folder.path().join("r05-print-setup.json"),
            format!(r#"{{"filaments":{{"19":{}}}}}"#, filament.id),
        )
        .unwrap();
        let mut setup = crate::gui::print_setup::PrintSetup::default();
        setup.set_session(folder.path());
        let review = KitReview::load().unwrap();
        let materials = review.plate_materials(&setup);
        assert_eq!(materials.len(), crate::leaf_sprout::BUILD_PART_COUNT);
        assert!(materials.contains_key("3.40 mm connector 14"));
        assert_eq!(materials["B12-B"].rgb, filament.rgb);
        let kit = crate::leaf_sprout::build_print_kit(150).unwrap();
        let source = kit.path(crate::leaf_sprout::BUILD_PLATE_NAME);
        let dest = folder.path().join("plate.3mf");
        crate::plate_export::save(&source, &dest, &materials).unwrap();
        let mut original = ZipArchive::new(std::fs::File::open(source).unwrap()).unwrap();
        let mut exported = ZipArchive::new(std::fs::File::open(dest).unwrap()).unwrap();
        let mut original_model = String::new();
        let mut exported_model = String::new();
        original
            .by_name("3D/3dmodel.model")
            .unwrap()
            .read_to_string(&mut original_model)
            .unwrap();
        exported
            .by_name("3D/3dmodel.model")
            .unwrap()
            .read_to_string(&mut exported_model)
            .unwrap();
        assert_eq!(
            exported_model.matches(" pindex=\"0\"").count(),
            crate::leaf_sprout::BUILD_PART_COUNT
        );
        for (before, after) in original_model
            .split("<mesh>")
            .skip(1)
            .zip(exported_model.split("<mesh>").skip(1))
        {
            assert_eq!(
                before.split_once("</mesh>").unwrap().0,
                after.split_once("</mesh>").unwrap().0
            );
        }
        assert_eq!(
            original_model.rsplit_once("<build ").unwrap().1,
            exported_model.rsplit_once("<build ").unwrap().1
        );
        let manifest: serde_json::Value =
            serde_json::from_reader(exported.by_name("Metadata/fushion-filaments.json").unwrap())
                .unwrap();
        assert_eq!(manifest["B12-B"]["filament"]["brand"], filament.brand);
        assert_eq!(manifest["B12-B"]["filament"]["name"], filament.name);
    }

    #[test]
    fn saved_color_applies_to_both_r05_views_and_preserves_accent_meshes() {
        let session = tempfile::tempdir().unwrap();
        let name = "Leaf-upper-L";
        // Use a small second mesh to exercise the accent rule independently of the kit's geometry.
        let load_with_accent = || {
            let mut review = KitReview::load().unwrap();
            let mut model = review.assembly.model.clone();
            let mut accent = model
                .placements
                .iter()
                .find(|part| part_name(part) == name)
                .unwrap()
                .clone();
            accent.color = 2007;
            let CustomKind::Detail { mesh, .. } = &mut accent.custom.as_mut().unwrap().kind else {
                unreachable!()
            };
            let mut detail = model.meshes[mesh.as_str()].clone();
            detail.indices.truncate(3);
            *mesh = "test-leaf-accent".into();
            model.meshes.insert(mesh.clone(), detail);
            model.placements.push(accent);
            review.assembly = ModelReview::new(model, viewer::Preset::Iso, None);
            review
        };
        let mut review = load_with_accent();
        review.set_color_session(session.path());
        review.colors.insert(name.into(), 4);
        review.save_colors().unwrap();

        let mut reopened = load_with_accent();
        reopened.set_color_session(session.path());
        let leaf_colors = |model: &Model| {
            model
                .placements
                .iter()
                .filter(|p| part_name(p) == name)
                .map(|p| p.color)
                .collect::<Vec<_>>()
        };
        assert_eq!(leaf_colors(&reopened.plate.model), vec![4]);
        let assembly = leaf_colors(&reopened.assembly.model);
        assert!(assembly.contains(&4));
        assert!(assembly.iter().any(|&color| color >= 2000));

        let other = tempfile::tempdir().unwrap();
        reopened.set_color_session(other.path());
        assert_eq!(
            leaf_colors(&reopened.assembly.model),
            leaf_colors(&review.assembly.model)
        );
    }
}
