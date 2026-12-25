use crate::leaf_sprout::{
    BUILD_PLATE_MM, BUILD_PLATE_NAME, FIGURE_PART_COUNT, KIT_NAME, MAX_SCALE, MIN_SCALE,
    POST_BRICK_NAME, PRINT_MODEL, PRINT_SIZE_MM, PrintKit, SAMPLE_NAME,
};
use egui::RichText;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

use super::{
    ACCENT, ERROR, OK, Worker,
    assembly_checklist::{AssemblyChecklist, STEP_COUNT},
    design::section,
    kit_review::KitReview,
    print_setup::{Chooser, PrintSetup},
};

pub(super) struct LeafSprout {
    pub open: bool,
    percent: u16,
    state: State,
    status: Option<Status>,
    view: KitView,
    review: Option<KitReview>,
    print_setup: PrintSetup,
    checklist: AssemblyChecklist,
    /// When the kit worker started, from the frame clock, so the bar can show a
    /// real elapsed time instead of a made-up percentage.
    started_at: Option<f64>,
    /// How long the last finished build actually took, once it is known.
    last_build_secs: Option<f64>,
    /// A rebuild at a new scale: `Some(percent)` while it runs, then said once done.
    rescaled: Option<u16>,
    rescale_done: bool,
    /// The Build plate's save actions are pinned to the rail's bottom (only when
    /// the setup is too tall for the window), and how tall they were last frame.
    actions_pinned: bool,
    actions_h: f32,
    /// Step 3's part codes shown in its card.
    codes_open: bool,
}

impl Default for LeafSprout {
    fn default() -> Self {
        Self {
            open: false,
            percent: 100,
            state: State::Ready,
            status: None,
            view: KitView::Assembly,
            review: None,
            print_setup: PrintSetup::default(),
            checklist: AssemblyChecklist::default(),
            started_at: None,
            last_build_secs: None,
            rescaled: None,
            rescale_done: false,
            actions_pinned: false,
            actions_h: 0.0,
            codes_open: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KitView {
    Design,
    Assembly,
    BuildPlate,
    Instructions,
}

enum State {
    Ready,
    Building,
    Built { kit: PrintKit },
    Failed(String),
}

/// The result of the most recent export or slicer action. Saving and launching
/// are reported separately; both survive tab switches until the scale changes.
enum Status {
    Saved(PathBuf),
    Opened {
        path: PathBuf,
        slicer: String,
    },
    /// The plate was written, but the slicer could not be started. The file is
    /// still saved, so the card has to say so.
    LaunchFailed {
        path: PathBuf,
        slicer: String,
        error: String,
    },
    Info(String),
    Error(String),
}

impl Status {
    fn from_chooser(choice: Chooser) -> Self {
        match choice {
            Chooser::Chosen {
                label,
                remember_error: None,
            } => Self::Info(format!("Slicer set to {label}. New sessions will use it.")),
            Chooser::Chosen {
                label,
                remember_error: Some(error),
            } => Self::Error(format!(
                "Slicer set to {label} for this session, but it could not be remembered: {error}"
            )),
            Chooser::Cancelled => Self::Info(
                "No slicer chosen. Pick one with “Choose slicer…” to add a one-step save and open."
                    .into(),
            ),
            Chooser::Invalid(error) => Self::Error(error),
        }
    }
}

const STAGES: [(&str, &str, &str); STEP_COUNT as usize] = [
    (
        "Test the fit",
        "Print the two fit tests from the kit before committing to the full \
         plate. They check that holes and studs come out the right size on \
         your printer.",
        "Files: split-tube test (L2 2×4) and 1×2 grip test (E3).",
    ),
    (
        "Print the plate",
        "Keep supports clear of the stud and socket openings — a stud is the \
         bump on top of a brick. The upper leaves may need support under \
         their overhangs.",
        "See the Build plate tab for the bed size at your chosen scale.",
    ),
    (
        "Stand it up",
        "Set the two feet on the display base, three studs apart. Build \
         the body from the bottom row up to the top; its part codes \
         (shown in this step) say where each piece goes.",
        "Kit codes: rows B01 to B12, feet first.",
    ),
    (
        "Add the arms and crown",
        "Insert the narrow ends of two connectors into each arm brick. Press the arms \
         onto the exposed studs, then place the three crown pieces on the top row.",
        "Kit codes: arms B04-A and B04-C; crown on B12.",
    ),
    (
        "Finish the face",
        "Insert two connectors into each nose and leaf brick. Press on the nose first, \
         then the two lower leaves, then the two upper leaves.",
        "Kit codes: nose B10-B; lower leaves B08-A and B08-C; upper leaves \
         B11-A and B11-C.",
    ),
];

impl LeafSprout {
    pub fn open_reference(&mut self, ctx: &egui::Context, worker: &Worker) {
        self.open = true;
        self.view = KitView::Assembly;
        if !matches!(&self.state, State::Built { kit, .. } if kit.percent == self.percent) {
            self.start(ctx, worker);
        }
    }

    fn start(&mut self, ctx: &egui::Context, worker: &Worker) {
        if matches!(self.state, State::Building) {
            return;
        }
        self.state = State::Building;
        self.status = None;
        self.started_at = Some(ctx.input(|i| i.time));
        self.last_build_secs = None;
        worker.build_leaf_sprout_kit(self.percent, ctx.clone());
    }

    pub fn finish(&mut self, result: Result<PrintKit, String>, now: f64) {
        if let Some(started) = self.started_at.take() {
            self.last_build_secs = Some((now - started).max(0.0));
        }
        self.state = match result.and_then(|kit| {
            if self.review.is_none() {
                self.review = Some(
                    KitReview::load()
                        .map_err(|error| format!("Loading R05 review meshes: {error:#}"))?,
                );
            }
            Ok(kit)
        }) {
            Ok(kit) => State::Built { kit },
            Err(error) => State::Failed(error),
        };
        self.rescale_done = self.rescaled.is_some() && matches!(self.state, State::Built { .. });
    }

    pub fn design_selected(&self) -> bool {
        self.view == KitView::Design
    }

    pub fn design_preview(&mut self, ui: &mut egui::Ui, generation: &mut u64) {
        if let Some(review) = &mut self.review
            && review.edit_colors(ui)
        {
            ui.separator();
        }
        self.model_preview(ui, false, generation);
    }

    pub fn set_color_session(&mut self, session: &Path) {
        if self.print_setup.set_session(session) {
            // A different session makes any previous export confirmation stale.
            self.status = None;
        }
        self.checklist.set_session(session);
        if let Some(review) = &mut self.review {
            review.set_color_session(session);
        }
    }

    /// A short task state for the workspace bar, so the job is visible while the
    /// user is on another tab. The chip reflects the real builder state: elapsed
    /// time while it runs, the measured duration when it is done, and never a
    /// percentage of work the worker does not report.
    pub fn task_chip(&self, ui: &mut egui::Ui) {
        match &self.state {
            State::Building => {
                ui.spinner();
                ui.label(
                    RichText::new(format!(
                        "Preparing print files… {}",
                        clock(self.elapsed(ui.ctx()))
                    ))
                    .small()
                    .weak(),
                )
                .on_hover_text(
                    "Building the build plate, model file and fit tests on this computer.",
                );
            }
            State::Built { kit } => {
                let saved = matches!(self.status, Some(Status::Saved(_) | Status::Opened { .. }));
                let text = if self.rescale_done && !saved {
                    format!("Print files ready at {}% · save again", kit.percent)
                } else {
                    "Print files ready".to_string()
                };
                ui.label(
                    RichText::new(text)
                        .small()
                        .color(OK.gamma_multiply(0.85)),
                )
                .on_hover_text(match self.last_build_secs {
                    Some(secs) => format!(
                        "Built at {}% in {}. Every file is on this computer.",
                        kit.percent,
                        duration(secs)
                    ),
                    None => format!("Built at {}%. Every file is on this computer.", kit.percent),
                });
            }
            State::Failed(_) => {
                ui.label(
                    RichText::new("Print files need a look")
                        .small()
                        .color(ERROR),
                );
            }
            State::Ready => {}
        }
    }

    /// Assembly progress, shown beside the task chip on every tab so a kit that
    /// is half built reads as half built wherever the user is. It is grey until
    /// the last stage is ticked, then green: orange stays reserved for the one
    /// action a tab actually offers. Clicking it opens Instructions.
    pub fn progress_chip(&mut self, ui: &mut egui::Ui) {
        let done = self.checklist.done_count();
        let total = usize::from(STEP_COUNT);
        let all_done = self.checklist.all_done();
        let label = if all_done {
            "Checklist done".to_owned()
        } else {
            format!("Checklist {done}/{total}")
        };
        let font = egui::FontId::proportional(11.0);
        let galley = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), egui::Color32::PLACEHOLDER);
        let size = egui::vec2(galley.size().x + 16.0 + 5.0 * 8.0 + 6.0, 24.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                ui.is_enabled(),
                all_done,
                format!("Assembly progress, {done} of {total} done"),
            )
        });
        if !ui.is_rect_visible(rect) {
            return;
        }
        let hovered = response.hovered();
        let painter = ui.painter();
        painter.rect(
            rect,
            6.0,
            if hovered {
                ui.visuals().widgets.hovered.weak_bg_fill
            } else {
                ui.visuals().faint_bg_color
            },
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
        // Five ticks: the shape of the job, filled as stages are finished.
        for index in 0..total {
            let segment = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 8.0 + index as f32 * 8.0, rect.center().y - 3.0),
                egui::vec2(5.0, 6.0),
            );
            let fill = if index < done {
                OK.gamma_multiply(0.9)
            } else {
                egui::Color32::from_gray(85)
            };
            painter.rect_filled(segment, 1.5, fill);
        }
        painter.text(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            label,
            font,
            if all_done {
                OK.gamma_multiply(0.9)
            } else {
                egui::Color32::from_gray(185)
            },
        );
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let clicked = response
            .on_hover_text(format!(
                "{done} of {total} build stages ticked — click to open Instructions"
            ))
            .clicked();
        if clicked {
            self.view = KitView::Instructions;
        }
    }

    /// Seconds since the current build started, from the frame clock.
    fn elapsed(&self, ctx: &egui::Context) -> f64 {
        self.started_at
            .map(|started| (ctx.input(|i| i.time) - started).max(0.0))
            .unwrap_or(0.0)
    }

    /// The workspace's four tasks, in the order a kit is worked through.
    pub fn tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (view, label) in [
                (KitView::Design, "Design"),
                (KitView::Assembly, "Assembly"),
                (KitView::BuildPlate, "Build plate"),
                (KitView::Instructions, "Instructions"),
            ] {
                if tab(ui, label, self.view == view).clicked() {
                    self.view = view;
                    // The bar was drawn before the click: redraw so the underline follows it.
                    ui.ctx().request_repaint();
                }
            }
        });
    }

    /// The setup rail. The caller draws it as a left panel of the shared
    /// [`super::RAIL_WIDTH`], so the divider matches the Design tab; it scrolls
    /// when a tab has more setup than fits.
    pub fn rail(&mut self, ui: &mut egui::Ui) -> bool {
        let mut rebuild = false;
        let room = ui.available_height();
        if self.actions_pinned {
            egui::Panel::bottom("plate_actions")
                .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 8, bottom: 0 }))
                .show(ui, |ui| {
                    let r = ui.scope(|ui| self.plate_actions(ui)).response;
                    self.actions_h = r.rect.height() + 8.0;
                });
        }
        let pinned = self.actions_pinned;
        let out = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                rebuild = self.controls(ui);
                if !pinned {
                    ui.add_space(4.0);
                    let r = ui.scope(|ui| self.plate_actions(ui)).response;
                    self.actions_h = r.rect.height() + 8.0;
                }
            });
        let total = out.content_size.y + if pinned { self.actions_h } else { 0.0 };
        let want = total > room + 1.0;
        if want != self.actions_pinned {
            self.actions_pinned = want;
            ui.ctx().request_repaint();
        }
        rebuild
    }

    /// The model or instructions beside the rail.
    pub fn preview_area(&mut self, ui: &mut egui::Ui, generation: &mut u64) {
        let height = ui.available_height().max(120.0);
        self.preview(ui, height, generation);
    }

    /// Called by the caller after the rail reports a rebuild, so the worker
    /// starts once the frame has finished laying out.
    pub fn restart(&mut self, ctx: &egui::Context, worker: &Worker) {
        self.rescaled = Some(self.percent);
        self.rescale_done = false;
        self.start(ctx, worker);
    }

    /// Stacked fallback for a window too narrow for two columns.
    pub fn show(&mut self, ui: &mut egui::Ui, worker: &Worker, generation: &mut u64) {
        let rebuild = self.controls(ui);
        self.plate_actions(ui);
        ui.add_space(8.0);
        self.preview(ui, ui.available_height().max(120.0), generation);
        if rebuild {
            self.start(ui.ctx(), worker);
        }
    }

    /// The Build plate's handoff: slicer, then the one save action. Follows the setup,
    /// or is pinned to the bottom of the rail when the setup is too tall to fit.
    fn plate_actions(&mut self, ui: &mut egui::Ui) {
        if self.view != KitView::BuildPlate || matches!(self.state, State::Building) {
            return;
        }
        let State::Built { kit, .. } = &self.state else { return };
        if kit.percent != self.percent {
            return;
        }
        let Some(review) = &self.review else { return };
        // Once saved, the next step (testing the fit) is the one main button and Save
        // stays in reach as "Save again…".
        let saved = matches!(self.status, Some(Status::Saved(_) | Status::Opened { .. }));
        if saved {
            if ui
                .add(wide(ui, primary_button("Next: test the fit (Instructions, step 1)")))
                .clicked()
            {
                self.view = KitView::Instructions;
                ui.ctx().request_repaint();
            }
            ui.add_space(6.0);
        } else {
            // Save first (the main action), with the one thing to do before it; the
            // optional slicer comes after, as a smaller line.
            ui.label(
                RichText::new("Print the two fit tests first: Instructions, step 1.")
                    .small()
                    .weak(),
            );
            ui.add_space(4.0);
        }
        let slicer = self.print_setup.slicer();
        let (send, export) = if saved {
            let export = ui.add(wide(ui, egui::Button::new("Save again…"))).clicked();
            (false, export)
        } else {
            match &slicer {
            Some(chosen) => {
                let label = format!("Save & open in {}", chosen.label());
                let send = ui.add(wide(ui, primary_button(&label))).clicked();
                ui.add_space(6.0);
                let export = ui
                    .add(wide(ui, egui::Button::new("Save 3MF only…")))
                    .clicked();
                (send, export)
            }
            None => {
                let export =
                    ui.add(wide(ui, primary_button("Save 3MF…"))).clicked();
                (false, export)
            }
        }
        };
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let text = match &slicer {
                Some(chosen) => format!("Opens in {}", chosen.label()),
                None => "Open it in a slicer next time:".to_owned(),
            };
            ui.label(RichText::new(text).small().weak());
            let label = if slicer.is_some() { "Change…" } else { "Choose slicer…" };
            if ui
                .add(egui::Button::new(label).min_size(egui::vec2(0.0, 32.0)))
                .on_hover_text("Saving then opens the plate in that slicer in one step")
                .clicked()
            {
                self.status = Some(Status::from_chooser(self.print_setup.choose_slicer()));
            }
        });

        if export || (send && slicer.is_some()) {
            let destination = super::save_file_dialog(
                rfd::FileDialog::new().add_filter("3MF", &["3mf"]),
                &format!("leaf-sprout-socket-bricks-{}pct.3mf", kit.percent),
            );
            match destination {
                Some(path) => {
                    let materials = review.plate_materials(&self.print_setup);
                    let saved = crate::plate_export::save(
                        &kit.path(BUILD_PLATE_NAME),
                        &path,
                        &materials,
                    )
                    .map_err(|error| {
                        format!("Could not save the plate: {error:#}")
                    });
                    self.status = Some(match saved {
                        Err(error) => Status::Error(error),
                        Ok(()) => match (&slicer, send) {
                            (Some(chosen), true) => {
                                match PrintSetup::open_in_slicer(chosen, &path) {
                                    Ok(()) => Status::Opened {
                                        path,
                                        slicer: chosen.label(),
                                    },
                                    Err(error) => Status::LaunchFailed {
                                        path,
                                        slicer: chosen.label(),
                                        error: error.to_string(),
                                    },
                                }
                            }
                            _ => Status::Saved(path),
                        },
                    });
                }
                None => {
                    self.status = Some(Status::Info("No file was saved.".into()))
                }
            }
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let building = matches!(self.state, State::Building);
        let mut rebuild = false;
        match self.view {
            KitView::Design => return false,
            KitView::Assembly => {
                ui.label(RichText::new("Assembly").size(18.0).strong());
                ui.label(RichText::new(format!("{FIGURE_PART_COUNT} figure pieces assembled.")).weak());
            }
            KitView::BuildPlate => {
                ui.label(RichText::new("Build plate").size(18.0).strong());
                ui.label(RichText::new("Size, colors, and the file you print.").weak());
            }
            KitView::Instructions => {
                ui.label(RichText::new("Instructions").size(18.0).strong());
                ui.label(
                    RichText::new("Save what you print, then follow the five build stages.")
                        .weak(),
                );
                if let Some(error) = self.checklist.error() {
                    ui.colored_label(ERROR, error);
                }
            }
        }
        // A finished export is the end of this tab's job, so it reads at the
        // top of the rail where it cannot fall below the fold.
        if let Some(status) = &self.status {
            status_card(ui, status);
            ui.add_space(8.0);
        }
        ui.add_space(10.0);
        if self.view != KitView::Instructions {
            section(ui, "Scale");
            ui.horizontal(|ui| {
                // A stepper: − value +, so the scale reads as something you adjust.
                let before = self.percent;
                ui.add_enabled_ui(!building, |ui| {
                    if ui.add(egui::Button::new("−").min_size(egui::vec2(32.0, 32.0))).on_hover_text("5% smaller").clicked() {
                        self.percent = self.percent.saturating_sub(5).max(MIN_SCALE);
                    }
                    ui.add_sized(
                        egui::vec2(72.0, 32.0),
                        egui::DragValue::new(&mut self.percent)
                            .range(MIN_SCALE..=MAX_SCALE)
                            .speed(1)
                            .suffix("%"),
                    )
                    .on_hover_text("Drag or type a scale");
                    if ui.add(egui::Button::new("+").min_size(egui::vec2(32.0, 32.0))).on_hover_text("5% larger").clicked() {
                        self.percent = (self.percent + 5).min(MAX_SCALE);
                    }
                });
                if self.percent != before {
                    self.status = None;
                    self.rescale_done = false;
                }
            });
            ui.weak(format!(
                "{:.1} mm tall at {}%",
                PRINT_SIZE_MM[1] * f64::from(self.percent) / 100.0,
                self.percent
            ));
            // The new scale, confirmed once its files are rewritten.
            if self.rescale_done
                && matches!(&self.state, State::Built { kit, .. } if kit.percent == self.percent)
                && !matches!(self.status, Some(Status::Saved(_) | Status::Opened { .. }))
            {
                super::done_label(
                    ui,
                    RichText::new(format!("Scaled to {}%: files rewritten. Save the 3MF again to use it.", self.percent))
                        .small()
                        .color(OK),
                );
            }
            if self.view == KitView::BuildPlate {
                let scale = match &self.state {
                    State::Built { kit, .. } => kit.percent,
                    _ => self.percent,
                };
                let bed = u32::from(BUILD_PLATE_MM) * u32::from(scale) / 100;
                // Says what the number above means for the file, in words that
                // cannot be read as "do not change the scale in this app".
                if building {
                    ui.weak(format!("Writing the print files at {}%…", self.percent));
                } else {
                    ui.weak("The 3MF you save is this size.");
                }
                ui.weak(format!("Bed: {bed} × {bed} mm or larger."));
            }
            if self.percent != 100 {
                ui.weak("Use 100% to fit standard LEGO bricks.");
            }
            ui.add_space(12.0);
        }

        let current =
            matches!(&self.state, State::Built { kit, .. } if kit.percent == self.percent);
        if building {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!(
                    "Preparing print files… {}",
                    clock(self.elapsed(ui.ctx()))
                ));
            });
            ui.label(
                RichText::new(format!(
                    "Writing the build plate, model file and fit tests at {}% on this computer; \
                     usually under a minute. Scale is paused until it finishes; the other tabs \
                     stay usable.",
                    self.percent
                ))
                .small()
                .weak(),
            );
        } else if !current {
            let label = if matches!(self.state, State::Failed(_)) {
                "Try again"
            } else {
                "Apply scale"
            };
            rebuild = ui.add(wide(ui, primary_button(label))).clicked();
        } else if let State::Built { kit, .. } = &self.state {
            match self.view {
                KitView::Design => return false,
                KitView::Assembly => {
                    if ui
                        .add(wide(ui, primary_button("Open build plate")))
                        .clicked()
                    {
                        self.view = KitView::BuildPlate;
                    }
                    ui.add_space(6.0);
                    export_button(
                        ui,
                        kit,
                        &mut self.status,
                        false,
                        "Save 3D model…",
                        (PRINT_MODEL, "glb", "leaf-sprout-assembly"),
                    );
                }
                KitView::BuildPlate => {
                    if let Some(review) = &self.review {
                        // Setup first, then the handoff: colours, then slicer,
                        // then the one available save action.
                        let colors = review.plate_colors();
                        section(ui, "Filament colors");
                        ui.label(
                            RichText::new(
                                "Optional — leave these to print in the model's colors.",
                            )
                            .small()
                            .weak(),
                        );
                        ui.add_space(4.0);
                        self.print_setup.show(ui, &colors);
                        ui.add_space(12.0);

                    }
                }
                KitView::Instructions => {
                    export_button(
                        ui,
                        kit,
                        &mut self.status,
                        true,
                        "Save print kit…",
                        (KIT_NAME, "zip", "leaf-sprout-print-kit"),
                    );
                }
            }
        }
        if let State::Failed(error) = &self.state {
            ui.colored_label(ERROR, error);
        }
        rebuild
    }

    fn preview(&mut self, ui: &mut egui::Ui, height: f32, generation: &mut u64) {
        if self.view == KitView::Instructions {
            egui::ScrollArea::vertical()
                .max_height(height)
                .show(ui, |ui| {
                    // A readable line length, centred: the checklist is a column, not the window.
                    let w = ui.available_width();
                    let col = w.min(860.0);
                    ui.add_space(0.0);
                    ui.set_max_width(w);
                    let pad = ((w - col) / 2.0).max(0.0);
                    ui.horizontal_top(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                    ui.set_width(col);
                    ui.label(RichText::new("Build and print").size(18.0).strong());
                    ui.label(
                        RichText::new(
                            "Five stages, in order. Click anywhere on a row to tick that stage.",
                        )
                        .small()
                        .weak(),
                    );
                    ui.add_space(10.0);
                    let done = self.checklist.done_count();
                    let all_done = self.checklist.all_done();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Assembly checklist").strong());
                        {
                            // Quiet until every stage is done: the one orange
                            // thing on this page is the save action.
                            ui.label(
                                RichText::new(format!("{done} of {STEP_COUNT} done"))
                                    .strong()
                                    .color(if all_done {
                                        OK
                                    } else {
                                        egui::Color32::from_gray(200)
                                    }),
                            );
                        }
                    });
                    ui.visuals_mut().extreme_bg_color = egui::Color32::from_gray(58);
                    ui.add(
                        egui::ProgressBar::new(done as f32 / f32::from(STEP_COUNT))
                            .desired_height(6.0)
                            .fill(if done == 0 {
                                egui::Color32::TRANSPARENT
                            } else if all_done {
                                OK
                            } else {
                                egui::Color32::from_gray(150)
                            }),
                    );
                    ui.horizontal(|ui| {
                        if let Some(step) = (1..=STEP_COUNT).find(|step| !self.checklist.is_done(*step))
                        {
                            let title = STAGES[usize::from(step - 1)].0;
                            ui.label(
                                RichText::new(format!("Next: {step}. {title}")).strong(),
                            );
                        } else {
                            ui.label(RichText::new("Every stage is ticked.").strong().color(OK));
                        }
                        if done > 0 {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Reset").clicked() {
                                        self.checklist.reset();
                                    }
                                },
                            );
                        }
                    });
                    ui.label(
                        RichText::new(
                            "Ticks are saved in this project folder, so they are still here \
                             when you reopen the session.",
                        )
                        .small()
                        .weak(),
                    );
                    ui.add_space(8.0);
                    let next = (1..=STEP_COUNT).find(|step| !self.checklist.is_done(*step));
                    for (index, (title, plain, _)) in STAGES.iter().enumerate() {
                        let step = index as u8 + 1;
                        // Step 1 prints the two fit tests: their files sit inside its card.
                        let done_now = self.checklist.is_done(step);
                        let kit = match &self.state {
                            State::Built { kit, .. } if step == 1 => Some(kit),
                            _ => None,
                        };
                        let status = &mut self.status;
                        let mut fit_tests = |ui: &mut egui::Ui| -> bool {
                            let Some(kit) = kit else { return false };
                            ui.horizontal(|ui| {
                                let a = fit_test_button(ui, kit, status, "Save split-tube test…", (SAMPLE_NAME, "stl", "leaf-sprout-l2-2x4"));
                                let b = fit_test_button(ui, kit, status, "Save 1×2 grip test…", (POST_BRICK_NAME, "stl", "leaf-sprout-e3-1x2"));
                                a || b
                            })
                            .inner
                        };
                        // Step 3 needs the kit's part codes: shown in the step, on request.
                        let codes_open = &mut self.codes_open;
                        let codes = STAGES[usize::from(step - 1)].2;
                        let mut part_codes = |ui: &mut egui::Ui| -> bool {
                            let label = if *codes_open { "Hide part codes" } else { "Show part codes" };
                            let r = ui.add(egui::Button::new(label).min_size(egui::vec2(0.0, 32.0)));
                            if r.clicked() {
                                *codes_open = !*codes_open;
                            }
                            if *codes_open {
                                ui.label(RichText::new(codes).small().color(egui::Color32::from_gray(190)));
                            }
                            r.hovered()
                        };
                        let extra: Option<&mut dyn FnMut(&mut egui::Ui) -> bool> = if kit.is_some() {
                            Some(&mut fit_tests)
                        } else if step == 3 {
                            Some(&mut part_codes)
                        } else {
                            None
                        };
                        if checklist_step(ui, step, done_now, next == Some(step), title, plain, extra) {
                            self.checklist.toggle(step);
                        }
                        ui.add_space(6.0);
                    }
                    if all_done {
                        all_done_card(ui);
                    }
                    // The kit's own codes still exist, but they are reference
                    // material, not the instructions: closed by default so the
                    // five plain steps stay short.
                    egui::CollapsingHeader::new(
                        RichText::new("Part codes for the kit's parts sheet").strong(),
                    )
                    .show_background(true)
                    .id_salt("assembly_part_codes")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(
                                "The parts sheet in the kit uses these codes. You do not need \
                             them to follow the steps above.",
                            )
                            .small()
                            .weak(),
                        );
                        for (index, (title, _, codes)) in STAGES.iter().enumerate() {
                            ui.horizontal_top(|ui| {
                                ui.label(
                                    RichText::new(format!("{}", index + 1)).monospace().weak(),
                                );
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(*title).small().strong());
                                    ui.label(
                                        RichText::new(*codes)
                                            .small()
                                            .color(egui::Color32::from_gray(140)),
                                    );
                                });
                            });
                            ui.add_space(4.0);
                        }
                    });
                    if let Some(error) = self.checklist.error() {
                        ui.colored_label(ERROR, error);
                    }
                    });
                    });
                });
        } else {
            self.model_preview(ui, self.view == KitView::BuildPlate, generation);
        }
    }

    fn model_preview(&mut self, ui: &mut egui::Ui, plate: bool, generation: &mut u64) {
        if let Some(review) = &mut self.review {
            if plate {
                review.apply_filament_preview(&self.print_setup);
            }
            let scale = match &self.state {
                State::Built { kit } => kit.percent,
                _ => self.percent,
            };
            review.show(ui, plate, f32::from(scale) / 100.0, generation);
        } else {
            ui.centered_and_justified(|ui| match &self.state {
                State::Failed(error) => ui.colored_label(ERROR, error),
                _ => ui.label("Preparing Leaf Sprout…"),
            });
        }
    }
}

/// m:ss for a job that is still running, from the frame clock.
fn clock(secs: f64) -> String {
    let secs = secs.max(0.0) as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// How long a finished job took. Under a minute it reads in seconds, and under
/// ten seconds keeps one decimal so a quick build is not rounded away.
fn duration(secs: f64) -> String {
    if secs < 9.95 {
        format!("{:.1} s", secs.max(0.0))
    } else if secs < 60.0 {
        format!("{secs:.0} s")
    } else {
        clock(secs)
    }
}

fn primary_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(label)
            .strong()
            .color(egui::Color32::from_rgb(25, 20, 12)),
    )
    .fill(ACCENT)
    .min_size(egui::vec2(0.0, 32.0))
}

/// A control in the sidebar takes the column's width, so every button in a
/// group shares one right edge and each is a full-height target.
/// A full-width button with its label centred, so it reads as a button and not as
/// a text field.
fn wide<'a>(ui: &egui::Ui, button: egui::Button<'a>) -> egui::Button<'a> {
    button.left_text("").right_text("").min_size(egui::vec2(ui.available_width(), 32.0))
}

/// One workspace task. Selected: accent tint, accent text and a bottom bar.
/// Otherwise a quiet card that lifts on hover.
fn tab(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let font = egui::FontId::proportional(14.0);
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), font.clone(), egui::Color32::PLACEHOLDER);
    let size = egui::vec2((galley.size().x + 28.0).max(84.0), 34.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hovered = response.hovered();
    let (fill, text, stroke) = if selected {
        (
            egui::Color32::from_rgb(52, 56, 65),
            egui::Color32::from_gray(240),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(84, 90, 102)),
        )
    } else if hovered {
        (
            ui.visuals().widgets.hovered.weak_bg_fill,
            egui::Color32::from_gray(225),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(70, 75, 84)),
        )
    } else {
        (
            ui.visuals().faint_bg_color,
            egui::Color32::from_gray(180),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(50, 54, 61)),
        )
    };
    let painter = ui.painter();
    painter.rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        text,
    );
    if selected {
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 10.0, rect.bottom() - 4.0),
            egui::pos2(rect.right() - 10.0, rect.bottom() - 2.0),
        );
        painter.rect_filled(bar, 1.0, ACCENT);
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// A natural-width save button for one file of the kit; returns whether the pointer is on it.
fn fit_test_button(
    ui: &mut egui::Ui,
    kit: &PrintKit,
    status: &mut Option<Status>,
    label: &str,
    (entry, ext, filename): (&str, &str, &str),
) -> bool {
    let response = ui.add(egui::Button::new(label).min_size(egui::vec2(0.0, 32.0)));
    if response.clicked() {
        match super::save_file_dialog(
            rfd::FileDialog::new().add_filter(ext, &[ext]),
            &format!("{filename}-{}pct.{ext}", kit.percent),
        )
        {
            Some(destination) => {
                *status = Some(match save_file(&kit.path(entry), &destination) {
                    Ok(()) => Status::Saved(destination),
                    Err(error) => Status::Error(format!("Could not save {ext}: {error:#}")),
                });
            }
            None => *status = Some(Status::Info("No file was saved.".into())),
        }
    }
    response.hovered()
}

fn export_button(
    ui: &mut egui::Ui,
    kit: &PrintKit,
    status: &mut Option<Status>,
    primary: bool,
    label: &str,
    (entry, ext, filename): (&str, &str, &str),
) {
    let button = if primary {
        primary_button(label)
    } else {
        egui::Button::new(label)
    };
    if !ui.add(wide(ui, button)).clicked() {
        return;
    }
    match super::save_file_dialog(
        rfd::FileDialog::new().add_filter(ext, &[ext]),
        &format!("{filename}-{}pct.{ext}", kit.percent),
    )
    {
        Some(destination) => {
            *status = Some(match save_file(&kit.path(entry), &destination) {
                Ok(()) => Status::Saved(destination),
                Err(error) => Status::Error(format!("Could not save {ext}: {error:#}")),
            });
        }
        None => *status = Some(Status::Info("No file was saved.".into())),
    }
}

/// One interactive stage row: a square checkbox plus the stage's plain words.
/// The whole row is one click target, so a stage is easy to tick, and the row
/// reports itself to accessibility tools as a checkbox with its real state.
fn checklist_step(
    ui: &mut egui::Ui,
    step: u8,
    done: bool,
    next: bool,
    title: &str,
    plain: &str,
    mut extra: Option<&mut dyn FnMut(&mut egui::Ui) -> bool>,
) -> bool {
    // Pointer over a control inside the card (its own buttons): that click is theirs.
    let mut extra_hovered = false;
    let mut badge: Option<egui::Rect> = None;
    // A card, not a bare line: the border and fill say the whole row is one
    // control, and the trailing word names the action.
    let frame = egui::Frame::new()
        .fill(if done {
            OK.gamma_multiply(0.07)
        } else {
            ui.visuals().faint_bg_color
        })
        .stroke(if done {
            egui::Stroke::new(1.0, OK.gamma_multiply(0.30))
        } else if next {
            // The stage to do now: a brighter, thicker edge and a "Next" tag.
            egui::Stroke::new(2.0, egui::Color32::from_gray(190))
        } else {
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color)
        })
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                badge = Some(rect);
                ui.vertical(|ui| {
                    // Not selectable: the row is the control, so a click on the
                    // words must tick the stage instead of starting a text selection.
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(format!("{step}. {title}")).strong())
                                .selectable(false),
                        );
                        if next {
                            ui.label(RichText::new("Next").small().strong().color(egui::Color32::from_gray(225)));
                        }
                    });
                    ui.add(egui::Label::new(plain).selectable(false));
                    if let Some(extra) = extra.as_mut() {
                        ui.add_space(4.0);
                        extra_hovered = extra(ui);
                    }
                });
            });
        });
    let response = frame
        .response
        .interact(egui::Sense::click())
        .on_hover_text(format!("Tick stage {step} when it is finished"));
    let hovered = response.hovered() && !extra_hovered;
    if let Some(rect) = badge {
        paint_checkbox(ui, rect, done, hovered);
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_stroke(
            response.rect,
            8.0,
            egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.65)),
            egui::StrokeKind::Inside,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::CheckBox,
            ui.is_enabled(),
            done,
            format!("{step}. {title}"),
        )
    });
    response.clicked() && !extra_hovered
}

/// A square checkbox, the control people already know from every checklist.
/// Drawn inside a larger click area so the target stays desktop-sized while the
/// mark itself stays quiet.
fn paint_checkbox(ui: &egui::Ui, area: egui::Rect, done: bool, hovered: bool) {
    let rect = egui::Rect::from_center_size(area.center(), egui::vec2(22.0, 22.0));
    let (fill, stroke) = if done {
        (OK.gamma_multiply(0.85), egui::Stroke::new(1.0, OK))
    } else if hovered {
        (
            ui.visuals().widgets.hovered.weak_bg_fill,
            egui::Stroke::new(1.5, ACCENT),
        )
    } else {
        (
            ui.visuals().extreme_bg_color,
            egui::Stroke::new(1.0, egui::Color32::from_gray(120)),
        )
    };
    ui.painter()
        .rect(rect, 3.0, fill, stroke, egui::StrokeKind::Inside);
    if done {
        paint_check(ui.painter(), rect.center(), 13.0);
    }
}

/// A vector check mark, drawn rather than typed: the proportional font in the
/// build has no check glyph, and a missing-glyph box is not a done state.
fn paint_check(painter: &egui::Painter, center: egui::Pos2, size: f32) {
    let stroke = egui::Stroke::new((size * 0.20).max(2.0), egui::Color32::from_rgb(25, 20, 12));
    painter.add(egui::Shape::line(
        vec![
            center + egui::vec2(-size * 0.38, 0.0),
            center + egui::vec2(-size * 0.10, size * 0.28),
            center + egui::vec2(size * 0.40, -size * 0.30),
        ],
        stroke,
    ));
}

fn all_done_card(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    egui::Frame::new()
        .fill(OK.gamma_multiply(0.12))
        .stroke(egui::Stroke::new(1.0, OK.gamma_multiply(0.50)))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                paint_checkbox(ui, rect, true, false);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("All {STEP_COUNT} stages done"))
                            .strong()
                            .color(OK),
                    );
                    ui.label(
                        RichText::new(
                            "The kit is assembled. Save the print kit to keep the parts list \
                             and print notes with it.",
                        )
                        .small()
                        .weak(),
                    );
                });
            });
        });
    ui.add_space(8.0);
}

/// A finished export reads as a result, not a log line: the file name, the
/// folder it went to, and a way to reach it. Handoff only; no progress is faked.
fn status_card(ui: &mut egui::Ui, status: &Status) {
    match status {
        Status::Saved(path) => saved_card(ui, path, None, None),
        Status::Opened { path, slicer } => saved_card(ui, path, Some(slicer), None),
        Status::LaunchFailed {
            path,
            slicer,
            error,
        } => saved_card(ui, path, None, Some((slicer, error))),
        Status::Info(text) => {
            ui.label(text);
        }
        Status::Error(error) => {
            ui.colored_label(ERROR, error);
        }
    }
}

fn saved_card(
    ui: &mut egui::Ui,
    path: &Path,
    opened_in: Option<&str>,
    launch_error: Option<(&str, &str)>,
) {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    egui::Frame::new()
        .fill(OK.gamma_multiply(0.09))
        .stroke(egui::Stroke::new(1.0, OK.gamma_multiply(0.35)))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Where it went, by name; the full path on hover and in Copy path.
            let place = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| folder.display().to_string());
            super::done_label(ui, RichText::new(format!("Saved {name}")).strong().color(OK));
            ui.label(RichText::new(format!("in {place}, on this computer")).small())
                .on_hover_text(path.display().to_string());

            if let Some(slicer) = opened_in {
                ui.label(
                    RichText::new(format!("Opened in {slicer}"))
                        .small()
                        .color(OK.gamma_multiply(0.85)),
                );
            }
            if let Some((slicer, error)) = launch_error {
                ui.label(
                    RichText::new(format!("Saved, but {slicer} did not open: {error}"))
                        .small()
                        .color(ERROR),
                );
                ui.label(
                    RichText::new("The file is on disk — open it from this folder.")
                        .small()
                        .weak(),
                );
            }
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Show in folder").min_size(egui::vec2(0.0, 32.0))).clicked()
                    && let Err(error) = reveal_in_folder(path)
                {
                    ui.colored_label(ERROR, format!("Could not open the folder: {error}"));
                }
                if ui.add(egui::Button::new("Copy path").min_size(egui::vec2(0.0, 32.0))).clicked() {
                    ui.ctx().copy_text(path.display().to_string());
                }
            });
        });
}

fn reveal_in_folder(path: &Path) -> std::io::Result<()> {
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg("-R").arg(path);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("explorer");
        command.arg(format!("/select,{}", path.display()));
        command
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(folder);
        command
    };
    let mut child = command.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn save_file(source: &Path, path: &Path) -> anyhow::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    std::io::copy(&mut std::fs::File::open(source)?, &mut file)?;
    file.persist(path)?;
    Ok(())
}
