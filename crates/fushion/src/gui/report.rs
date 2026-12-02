//! Right panel: selection inspector, report, export.

use super::design::section;
use super::{ACCENT, App, ERROR, OK, Tool};
use egui::{Color32, RichText};
use sf_core::{CATALOG, ColorId, Palette};

pub(super) fn swatch(ui: &mut egui::Ui, rgb: [u8; 3], size: f32, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 3.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    let stroke = if selected {
        egui::Stroke::new(2.0, ACCENT)
    } else if resp.hovered() {
        egui::Stroke::new(1.0, Color32::from_gray(200))
    } else {
        // Light enough to outline a black swatch on the dark panel.
        egui::Stroke::new(1.0, Color32::from_gray(120))
    };
    p.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Outside);
    resp
}

/// A grid of palette swatches; returns the clicked colour.
pub(super) fn swatch_grid(
    ui: &mut egui::Ui,
    palette: &Palette,
    current: ColorId,
) -> Option<ColorId> {
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for c in &palette.colors {
            if swatch(ui, c.rgb, 18.0, c.code == current)
                .on_hover_text(&c.name)
                .clicked()
            {
                out = Some(c.code);
            }
        }
    });
    out
}

/// A report row: the label in a fixed column, its value right after it.
fn kv(ui: &mut egui::Ui, k: &str, v: impl Into<egui::WidgetText>) -> egui::Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(72.0, 18.0), egui::Sense::hover());
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            k,
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().weak_text_color(),
        );
        ui.label(v)
    })
    .inner
}

impl App {
    pub(super) fn report_panel(&mut self, ui: &mut egui::Ui) {
        // Export is the last step after a build: pinned to the bottom so a long
        // filament list can never push it out of sight.
        egui::Panel::bottom("report_export")
            .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 10, bottom: 4 }))
            .show(ui, |ui| self.export_section(ui));
        // Where the report continues below its edge: a strip of its own above Export
        // (never over a row), and the whole strip scrolls the report on.
        if self.report_more {
            egui::Panel::bottom("report_more")
                .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 4, bottom: 0 }))
                .show(ui, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
                    let hovered = resp.hovered();
                    let p = ui.painter();
                    p.rect_filled(rect, 4.0, if hovered { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().faint_bg_color });
                    let ink = Color32::from_gray(if hovered { 235 } else { 200 });
                    let font = egui::FontId::proportional(13.0);
                    let label = p.layout_no_wrap("More below".to_owned(), font, ink);
                    let w = label.size().x + 18.0;
                    let x0 = rect.center().x - w / 2.0;
                    p.galley(egui::pos2(x0, rect.center().y - label.size().y / 2.0), label, ink);
                    // A drawn chevron: the UI font has no arrow glyph.
                    let c = egui::pos2(x0 + w - 6.0, rect.center().y);
                    p.line_segment([c + egui::vec2(-5.0, -2.5), c + egui::vec2(0.0, 2.5)], egui::Stroke::new(1.6, ink));
                    p.line_segment([c + egui::vec2(0.0, 2.5), c + egui::vec2(5.0, -2.5)], egui::Stroke::new(1.6, ink));
                    if hovered {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        // On by most of a screen, keeping a little of what was showing.
                        self.report_scroll_to = Some(self.report_offset + self.report_view_h * 0.8);
                        ui.ctx().request_repaint();
                    }
                });
        }
        let mut area = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded);
        if let Some(y) = self.report_scroll_to.take() {
            area = area.vertical_scroll_offset(y);
        }
        let out = area.show(ui, |ui| {
            self.report_section(ui);
            self.edit_section(ui);
            self.filaments_section(ui);
            self.printed_gallery(ui);
        });
        self.report_offset = out.state.clamped_offset().y;
        self.report_view_h = out.inner_rect.height();
        let more = out.state.clamped_offset().y + out.inner_rect.height() < out.content_size.y - 4.0;
        if more != self.report_more {
            self.report_more = more;
            ui.ctx().request_repaint();
        }
    }

    fn edit_section(&mut self, ui: &mut egui::Ui) {
        let Some(s) = &self.session else { return };
        // Nothing to edit before a build: the section appears with the model.
        if s.model.is_none() {
            return;
        }
        let palette = s.palette.clone();
        let busy = self.busy.is_some();
        ui.label(RichText::new("Edit").size(16.0).strong());
        ui.add_space(4.0);
        ui.add_enabled_ui(!busy && s.model.is_some(), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 32.0;
                for (tool, label) in [(Tool::Select, "Select"), (Tool::Add, "Add part")] {
                    if ui
                        .add(egui::Button::selectable(self.tool == tool, label).frame_when_inactive(true))
                        .clicked()
                    {
                        self.tool = tool;
                    }
                }
                if ui
                    .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                    .on_hover_text("Ctrl+Z")
                    .clicked()
                {
                    self.undo_edit();
                }
            });
        });
        if busy {
            ui.label(
                RichText::new("Editing is paused while Claude works.")
                    .small()
                    .weak(),
            );
        }
        let prev_tool = self.tool;
        match self.tool {
            Tool::Select => {
                let sel = self
                    .selected
                    .and_then(|i| self.model().and_then(|m| m.placements.get(i)).cloned());
                match sel {
                    Some(p) => {
                        let name = p.name();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            swatch(ui, palette.rgb(p.color), 14.0, false);
                            ui.label(RichText::new(name).strong());
                        });
                        ui.label(
                            RichText::new(format!(
                                "{} · at x {}, z {}, {} plates up",
                                palette.name(p.color),
                                p.origin.x,
                                p.origin.z,
                                p.origin.y
                            ))
                            .small()
                            .weak(),
                        );
                        ui.add_enabled_ui(!busy, |ui| {
                            ui.horizontal(|ui| {
                                if ui.button("Rotate").on_hover_text("R").clicked() {
                                    self.rotate_selected();
                                }
                                if ui
                                    .button("Delete")
                                    .on_hover_text("Delete / Backspace")
                                    .clicked()
                                {
                                    self.delete_selected();
                                }
                            });
                            ui.label(
                                RichText::new("Arrows move one stud, PageUp/PageDown one plate.")
                                    .small()
                                    .weak(),
                            );
                            ui.add_space(2.0);
                            if let Some(c) = swatch_grid(ui, &palette, p.color) {
                                self.recolor_selected(c);
                            }
                        });
                    }
                    None => {
                        ui.label(
                            RichText::new("Click a part in the viewer to select it.")
                                .small()
                                .weak(),
                        );
                    }
                }
            }
            Tool::Add => {
                ui.add_space(4.0);
                let cur = sf_core::parts::part(self.add_part)
                    .map(|d| d.name)
                    .unwrap_or(self.add_part);
                egui::ComboBox::from_id_salt("add_part")
                    .selected_text(cur)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for d in CATALOG {
                            ui.selectable_value(&mut self.add_part, d.id, d.name);
                        }
                    });
                ui.label(
                    RichText::new(
                        "Click the top of a part (or the ground) to place it. R turns it.",
                    )
                    .small()
                    .weak(),
                );
                if let Some(c) = swatch_grid(ui, &palette, self.add_color) {
                    self.add_color = c;
                }
            }
        }
        if prev_tool != self.tool {
            self.scene_dirty = true;
        }
        ui.add_space(8.0);
        ui.separator();
    }

    /// Pictures of every different printed part (bricks and details) with its number,
    /// colour and count. Rendered a few per frame and kept until the model changes.
    fn printed_gallery(&mut self, ui: &mut egui::Ui) {
        let Some(s) = &self.session else { return };
        let Some(m) = &s.model else { return };
        // One entry per (id, colour), in model order, with a placement to draw and a count.
        let mut kinds: Vec<((String, ColorId), usize, usize)> = Vec::new();
        for (i, p) in m.placements.iter().enumerate() {
            let Some(d) = &p.custom else { continue };
            let key = (d.id.clone(), p.color);
            match kinds.iter_mut().find(|k| k.0 == key) {
                Some(k) => k.1 += 1,
                None => kinds.push((key, 1, i)),
            }
        }
        if kinds.is_empty() {
            return;
        }
        if self.thumbs_for != self.model_mtime {
            self.thumbs.clear();
            self.thumbs_for = self.model_mtime;
        }
        // Render up to six missing pictures this frame.
        let opts = sf_render::RenderOptions { view_size: 112, edges: true, background: [43, 45, 50] };
        let mut made = 0;
        for (key, _, i) in &kinds {
            if made >= 6 {
                break;
            }
            if self.thumbs.contains_key(key) {
                continue;
            }
            let img = sf_render::render_part_in(m, &m.placements[*i], &s.palette, &s.meshes, sf_render::View::Iso, &opts);
            let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            let tex = ui.ctx().load_texture(format!("part-{}-{}", key.0, key.1), ci, egui::TextureOptions::LINEAR);
            self.thumbs.insert(key.clone(), tex);
            made += 1;
        }
        if made > 0 {
            ui.ctx().request_repaint();
        }
        let palette = &s.palette;
        egui::CollapsingHeader::new(RichText::new(format!("Printed parts ({} different)", kinds.len())).strong()).show_background(true)
            .default_open(true)
            .show(ui, |ui| {
                let w = 112.0;
                let cols = ((ui.available_width() / (w + 8.0)).floor() as usize).max(1);
                egui::Grid::new("printed-gallery").spacing([8.0, 8.0]).show(ui, |ui| {
                    for (n, (key, count, i)) in kinds.iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.set_width(w);
                            match self.thumbs.get(key) {
                                Some(t) => {
                                    ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(w, w)))
                                        .on_hover_text(m.placements[*i].name());
                                }
                                None => {
                                    ui.add_sized([w, w], egui::Spinner::new());
                                }
                            }
                            ui.horizontal(|ui| {
                                swatch(ui, palette.rgb(key.1), 10.0, false);
                                ui.label(RichText::new(&key.0).strong());
                                ui.label(RichText::new(format!("×{count}")).weak());
                            });
                        });
                        if (n + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
        ui.add_space(6.0);
    }

    fn report_section(&mut self, ui: &mut egui::Ui) {
        let Some(s) = &self.session else { return };
        ui.label(RichText::new("Report").size(16.0).strong());
        let Some(r) = &s.report else {
            let paused = self.job_end.as_ref().filter(|e| e.blocked).map(|_| "Designer paused: see the note on the left.".to_string());
            let text = if self.busy.is_some() {
                "Designing… the report appears here when the designer finishes."
            } else if let Some(p) = paused.as_deref() {
                p
            } else if s.image.is_some() {
                "This picture isn't built yet. Press Build printable bricks."
            } else {
                "Nothing built yet. Open a picture and build it."
            };
            ui.label(RichText::new(text).weak());
            // Earlier work stays one click away: a card for the last built model.
            if self.busy.is_none()
                && let Some((dir, title, age)) = super::last_built(Some(&s.dir))
            {
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .stroke(egui::Stroke::new(1.0, Color32::from_gray(70)))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Your last build (a different model)").small().weak());
                        let parts = super::model_parts(&dir).map(|n| format!(" · {n} parts")).unwrap_or_default();
                        ui.label(RichText::new(format!("{title}{parts} · built {age}")).strong());
                        // What is left on it, as a visible tag.
                        let exported = dir.join(super::EXPORTED_FILE).exists();
                        egui::Frame::new()
                            .fill(Color32::from_gray(48))
                            .stroke(egui::Stroke::new(1.0, Color32::from_gray(110)))
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(if exported { "Exported" } else { "Not exported yet" }).color(Color32::from_gray(225)));
                            });
                        if ui
                            .add(egui::Button::new(format!("Open the built {title}")).min_size(egui::vec2(ui.available_width(), 32.0)))
                            .clicked()
                        {
                            self.pending_open = Some(dir);
                        }
                    });
            }
            return;
        };
        // The finish, said plainly: built, and what comes next.
        if self.busy.is_none() && let Some(m) = &s.model {
            let title = if m.title.is_empty() { "The model".to_string() } else { m.title.clone() };
            super::done_label(ui, RichText::new(format!("{title} is built: {} parts", m.placements.len())).strong().color(OK));
            // The line follows the export: running, failed, done, or still to do.
            let short = |p: &std::path::Path| super::short_path(p);
            let next = if self.export_task.is_some() {
                format!("Exporting to {}: progress at the bottom of this column.", self.export_dir.as_deref().map(short).unwrap_or_default())
            } else if matches!(self.export_end, Some(Err(_))) {
                "The export didn't finish: choose another folder at the bottom of this column.".to_string()
            } else if let Ok(dir) = std::fs::read_to_string(s.dir.join(super::EXPORTED_FILE)) {
                format!("Exported to {}.", short(std::path::Path::new(dir.trim())))
            } else {
                "Next: Export to folder… at the bottom of this column.".to_string()
            };
            ui.label(RichText::new(next).small().weak());
            ui.add_space(4.0);
        }
        // Report rows are read, not clicked: keep them compact.
        ui.spacing_mut().interact_size.y = 20.0;
        let palette = &s.palette;
        ui.add_space(4.0);
        if let Some(m) = &s.model {
            let printed: Vec<&str> = m
                .placements
                .iter()
                .filter_map(|p| p.custom.as_ref().map(|d| d.id.as_str()))
                .collect();
            let mode = if m.printable || !printed.is_empty() {
                "3D printing"
            } else {
                "Real LEGO parts"
            };
            kv(ui, "Build", mode);
            if !printed.is_empty() {
                let unique: std::collections::BTreeSet<&str> = printed.iter().copied().collect();
                let _ = unique;
            }
        }
        let budget = r.budget.or(s.budget).unwrap_or(self.budget);
        let frac = r.parts as f32 / budget.max(1) as f32;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{}", r.parts)).size(22.0).strong());
            ui.label(RichText::new(format!("parts (up to {budget})")).weak());
        });
        // Neutral unless over budget: amber is only the main button.
        let bar_col = if frac > 1.0 { ERROR } else { Color32::from_gray(150) };
        ui.add(
            egui::ProgressBar::new(frac.min(1.0))
                .desired_height(6.0)
                .fill(bar_col),
        );
        ui.add_space(4.0);
        kv(
            ui,
            "Size",
            format!("{:.0} × {:.0} × {:.0} mm", r.size_mm[0], r.size_mm[1], r.size_mm[2]),
        )
        .on_hover_text(format!(
            "{} × {} studs, {:.1} bricks tall",
            r.size_studs[0],
            r.size_studs[1],
            r.size_studs[2] as f32 / 3.0
        ));
        kv(ui, "Steps", format!("{}", r.steps));
        // Slopes only mean something for real LEGO builds.
        if !s.model.as_ref().is_some_and(|m| m.printable || m.placements.iter().any(|p| p.custom.is_some())) {
            kv(ui, "Slopes", format!("{}", r.slopes));
        }

        section(ui, "Colours");
        // Each colour with the spool that prints it, so the two lists never have
        // to be matched up by memory.
        let plan = self.filaments.cache.as_ref().map(|c| &c.2);
        for c in &r.colors {
            ui.horizontal(|ui| {
                swatch(ui, palette.rgb(c.code), 14.0, false);
                ui.label(&c.color);
                ui.label(RichText::new(format!("× {}", c.parts)).weak());
            });
            if let Some(sp) = plan.and_then(|p| p.spools.iter().find(|sp| sp.colours.iter().any(|(n, _)| n == &c.color))) {
                let d = sp.colours.iter().find(|(n, _)| n == &c.color).map_or(0.0, |x| x.1);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(22.0);
                    ui.label(RichText::new(format!("{} {} · {}", sp.filament.brand, sp.filament.name, super::filaments::match_words(d))).small().weak())
                        .on_hover_text(format!("{} · colour difference {d:.1}", sp.filament.material));
                    if !sp.filament.url.is_empty() {
                        ui.hyperlink_to(RichText::new("shop").small().underline(), &sp.filament.url);
                    }
                });
            }
        }

        section(ui, "Structure");
        if r.issues.is_empty() {
            ui.label(RichText::new("One connected piece, balanced, no weak joints").color(OK));
        }
        for i in &r.issues {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&i.kind).color(ERROR).strong());
                ui.label(RichText::new(&i.detail).small());
            });
            ui.label(RichText::new(&i.where_).small().weak());
        }

        if !r.custom_candidates.is_empty() {
            section(ui, "Custom part candidates");
            for c in &r.custom_candidates {
                let what = if c.color.is_empty() {
                    c.part.clone()
                } else {
                    format!("{} {}", c.part, c.color)
                };
                ui.label(RichText::new(format!("{what} × {}", c.count)).small());
                ui.label(RichText::new(&c.reason).small().weak());
            }
        }
        if !r.warnings.is_empty() {
            section(ui, "Warnings");
            for w in &r.warnings {
                ui.label(RichText::new(w).small().weak());
            }
        }
        ui.add_space(8.0);
        ui.separator();
    }

    fn export_section(&mut self, ui: &mut egui::Ui) {
        // Collect a finished export.
        if let Some(task) = &self.export_task {
            let done = task.lock().ok().and_then(|mut g| g.take());
            if let Some(result) = done {
                self.export_task = None;
                let dir = self.export_dir.clone().unwrap_or_default();
                match result {
                    Ok(paths) => {
                        let n = paths.len();
                        self.exported = paths;
                        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.set_status(format!("Exported to {name}"), false);
                        if let Some(s) = &self.session {
                            let _ = std::fs::write(s.dir.join(super::EXPORTED_FILE), dir.display().to_string());
                        }
                        self.export_end = Some(Ok((dir, n)));
                    }
                    Err(e) => {
                        let p = super::plain::export_error(&e, &dir);
                        self.set_status(p.message.clone(), !p.calm);
                        self.export_end = Some(Err(p));
                    }
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        let Some(s) = &self.session else { return };
        let has_model = s.model.is_some();
        ui.label(RichText::new("Export").size(16.0).strong());
        let what = if sf_agent::custom::ENABLED {
            "Print files, a parts list and the 3D model, saved to a folder."
        } else {
            "The 3D model and a parts list to order, saved to a folder."
        };
        ui.label(RichText::new(what).small().weak());
        ui.add_space(2.0);
        let busy = self.export_task.is_some();
        let can_export = has_model && !busy && !self.brickifying && self.busy.is_none();
        if !has_model {
            // Nothing to export yet: say so instead of showing a dead button.
            ui.label(RichText::new("Build a model to export it.").small().weak());
            return;
        }
        let now = ui.input(|i| i.time);
        // A running export: what it is doing, counted, with the time so far and Stop.
        if busy {
            let (d, t) = self.export_counts();
            let secs = (now - self.export_started).max(0.0) as u64;
            let name = self.export_dir.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.add(egui::Label::new(RichText::new(format!("Exporting to {name} · {}:{:02}", secs / 60, secs % 60)).strong()).wrap())
                    .on_hover_text(self.export_dir.as_deref().map(super::short_path).unwrap_or_default());
            });
            // The three outputs, each with its own state.
            if t > 0 {
                super::done_label(ui, RichText::new("3D model and parts list").color(OK));
                ui.label(format!("Print files: {d} of {t} parts"));
                ui.add(egui::ProgressBar::new(d as f32 / t as f32).desired_height(8.0));
                ui.label(RichText::new("Assembly guide: next").weak());
            } else {
                ui.label("3D model and parts list: writing…");
                ui.label(RichText::new("Print files: waiting · Assembly guide: waiting").weak());
            }
            // A time-left range from this export's own pace, once a few parts are done.
            let left = if d >= 3 && t > d {
                let rest = (t - d) as f64 * secs as f64 / d as f64;
                let lo = ((rest * 0.8) / 60.0).ceil().max(1.0) as u64;
                let hi = ((rest * 1.3) / 60.0).ceil().max(lo as f64 + 1.0) as u64;
                format!("About {lo} to {hi} minutes left. You can keep using the app.")
            } else {
                "Usually 5 to 20 minutes for a printed model. You can keep using the app.".to_string()
            };
            ui.label(RichText::new(left).small().weak());
            if ui.add(egui::Button::new("Stop").min_size(egui::vec2(72.0, 32.0))).clicked() {
                sf_agent::jobs::stop_export();
            }
            return;
        }
        // How the last export ended: done (where, by name) with one next step, or a
        // plain error with its fix.
        let mut pick_again = false;
        let mut finished = false;
        match self.export_end.clone() {
            Some(Ok((dir, n))) => {
                finished = true;
                let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                super::done_label(ui, RichText::new(format!("Exported to {}", super::short_path(&dir))).strong().color(OK))
                    .on_hover_text(dir.display().to_string());
                let _ = &name;
                ui.label(RichText::new(format!("{n} files: the print files, the parts list and the 3D model.")).small().weak());
                if ui
                    .add(
                        egui::Button::new(RichText::new("Open the folder").strong().color(Color32::from_rgb(25, 20, 12)))
                            .fill(ACCENT)
                            .left_text("")
                            .right_text("")
                            .min_size(egui::vec2(ui.available_width(), 34.0)),
                    )
                    .clicked()
                {
                    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                }
            }
            Some(Err(p)) => {
                ui.label(RichText::new(&p.message).color(if p.calm { Color32::from_gray(205) } else { ERROR }));
                if p.fixes.contains(&super::plain::Fix::ChooseFolder) {
                    pick_again = ui
                        .add(
                            egui::Button::new(RichText::new("Choose another folder…").strong().color(Color32::from_rgb(25, 20, 12)))
                                .fill(ACCENT)
                                .left_text("")
                                .right_text("")
                                .min_size(egui::vec2(ui.available_width(), 34.0)),
                        )
                        .clicked();
                    finished = true;
                }
                if let Some(raw) = &p.details {
                    egui::CollapsingHeader::new(RichText::new("Details").small()).id_salt("export-details").show(ui, |ui| {
                        ui.label(RichText::new(raw).small().monospace().weak());
                    });
                }
            }
            None => {}
        }
        // After a failed export, "Choose another folder…" is the one way on: no second
        // button that would retry the same folder.
        if matches!(self.export_end, Some(Err(_))) && finished {
            if pick_again && let Some(dir) = super::pick_folder_dialog() {
                self.start_export(ui, dir, now);
            }
            return;
        }
        let label = if finished { "Export again…" } else { "Export to folder…" };
        // Once a model exists, exporting it is the next step: the one amber button
        // (after an export, the finish's own next step is).
        let button = if can_export && !finished {
            egui::Button::new(RichText::new(label).strong().color(Color32::from_rgb(25, 20, 12))).fill(ACCENT)
        } else {
            egui::Button::new(label)
        };
        let pressed = ui
            .add_enabled(can_export, button.left_text("").right_text("").min_size(egui::vec2(ui.available_width(), 34.0)))
            .on_hover_text(if self.source_tex.is_some() {
                "Shows the build beside your picture first, then saves the files."
            } else {
                "Choose a folder for the model, parts list and print files."
            })
            .clicked();
        if pressed && self.source_tex.is_some() && let Some(model) = &s.model {
            let view = if model.mode == sf_core::ModelMode::Relief {
                sf_render::View::Top
            } else {
                sf_render::View::Front
            };
            let pixels = sf_render::render_view(
                model, &s.palette, &s.meshes, view, &sf_render::RenderOptions::default(),
            );
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [pixels.width() as usize, pixels.height() as usize], pixels.as_raw(),
            );
            self.export_review = Some(ui.ctx().load_texture(
                "Final assembly export review", image, egui::TextureOptions::LINEAR,
            ));
        }
        let mut confirmed = pressed && self.source_tex.is_none();
        if let (Some(source), Some(build)) = (&self.source_tex, &self.export_review) {
            // A centred dialog over a dimmed window: check the build against the
            // picture, then export (the one amber button) or go back.
            let mut open = true;
            let modal = egui::Modal::new(egui::Id::unique("compare-before-export"))
                .backdrop_color(Color32::from_black_alpha(200))
                .show(ui.ctx(), |ui| {
                ui.set_width(640.0);
                ui.label(RichText::new("Check before you export").size(16.0).strong());
                ui.label(RichText::new("Your picture beside the packed build. Export saves the model, parts list and print files to a folder.").weak());
                ui.add_space(6.0);
                let side = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(1.0);
                // Two equal frames, each image fitted and centred in its own.
                ui.horizontal_top(|ui| {
                    for (label, texture) in [("Your picture", source), ("Packed build", build)] {
                        ui.vertical(|ui| {
                            ui.set_width(side);
                            ui.label(RichText::new(label).strong());
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 4.0, Color32::from_gray(238));
                            let size = texture.size_vec2();
                            let f = (side / size.x).min(side / size.y);
                            let r = egui::Rect::from_center_size(rect.center(), size * f);
                            ui.painter().image(texture.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        });
                    }
                });
                if let Some(report) = &s.report {
                    for warning in report.warnings.iter().filter(|w| w.starts_with("Misplaced detail")) {
                        ui.label(RichText::new(warning).color(ERROR));
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Back").min_size(egui::vec2(96.0, 34.0))).clicked() {
                        open = false;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        confirmed = ui
                            .add_enabled(
                                can_export,
                                egui::Button::new(RichText::new("Export to folder…").strong().color(Color32::from_rgb(25, 20, 12)))
                                    .fill(ACCENT)
                                    .min_size(egui::vec2(180.0, 34.0)),
                            )
                            .clicked();
                    });
                });
            });
            if modal.should_close() {
                open = false;
            }
            if !open || confirmed {
                self.export_review = None;
            }
        }
        if (confirmed || pick_again) && let Some(dir) = super::pick_folder_dialog() {
            self.start_export(ui, dir, now);
        }
    }

    /// Run the export into `dir` on another thread, counting its print files.
    fn start_export(&mut self, ui: &egui::Ui, dir: std::path::PathBuf, now: f64) {
        let Some(s) = &self.session else { return };
        {
            match s.export_job() {
                Ok(job) => {
                    use std::sync::atomic::Ordering;
                    let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
                    let out = slot.clone();
                    let ctx = ui.ctx().clone();
                    let progress = self.export_progress.clone();
                    progress.0.store(0, Ordering::Relaxed);
                    progress.1.store(0, Ordering::Relaxed);
                    sf_agent::jobs::begin_export();
                    self.export_dir = Some(dir.clone());
                    self.export_started = now;
                    self.export_end = None;
                    std::thread::spawn(move || {
                        let ctx2 = ctx.clone();
                        let r = job
                            .run_with_progress(&dir, &|d, t| {
                                progress.0.store(d, Ordering::Relaxed);
                                progress.1.store(t, Ordering::Relaxed);
                                ctx2.request_repaint();
                            })
                            .map_err(|e| format!("{e:#}"));
                        if let Ok(mut g) = out.lock() {
                            *g = Some(r);
                        }
                        ctx.request_repaint();
                    });
                    self.export_task = Some(slot);
                }
                Err(e) => self.set_status(format!("Export failed: {e:#}"), true),
            }
        }
    }
}
