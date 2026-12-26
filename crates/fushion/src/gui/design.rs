//! Left panel: the picture, one action and the conversation. Provider and
//! model plumbing lives behind Settings so the first screen stays about the
//! picture.

use super::worker::Backend;
use super::{ACCENT, App, ChatKind, ERROR, OK};
use egui::{Color32, RichText};


pub(super) fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(title.to_uppercase())
            .small()
            .strong()
            .color(Color32::from_gray(140)),
    );
    ui.add_space(2.0);
}

/// A dialog's title row with a standard × in the corner (Esc closes it too).
/// Returns true when the × was pressed.
fn dialog_title(ui: &mut egui::Ui, title: &str) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(16.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(egui::Button::new(RichText::new("×").size(18.0)).frame(false).min_size(egui::vec2(32.0, 32.0)))
                .on_hover_text("Close (Esc)")
                .clicked()
        })
        .inner
    })
    .inner
}

/// Save the API key with mode 600. Never logs the key.
fn save_api_key(key: &str) -> std::io::Result<()> {
    use std::io::Write;
    let path = sf_agent::claude_api::api_key_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    f.write_all(key.trim().as_bytes())?;
    Ok(())
}

impl App {
    pub(super) fn design_panel(&mut self, ui: &mut egui::Ui, now: f64) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Design").size(16.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.settings_button(ui)
            });
        });
        ui.add_space(4.0);

        // Picture. The frame itself is a drop target, so the commonest way in
        // has an affordance even after a picture is already set.
        section(ui, "Picture");
        let w = ui.available_width();
        let h = 150.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(
                "Click to choose a picture (Ctrl+O), paste one (Ctrl+V), or drop one \
                 anywhere in this window. PNG, JPEG, WebP, GIF, BMP and TIFF work.",
            );
        let dragging = self.drop_hover(&ctx);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, ui.visuals().extreme_bg_color);
        match &self.source_tex {
            Some(tex) => {
                let s = tex.size_vec2();
                let f = (rect.width() / s.x).min(rect.height() / s.y);
                let r = egui::Rect::from_center_size(rect.center(), s * f);
                painter.image(
                    tex.id(),
                    r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                painter.text(
                    rect.center() - egui::vec2(0.0, 9.0),
                    egui::Align2::CENTER_CENTER,
                    if dragging { "Drop to open this picture" } else { "Drop or paste a picture here" },
                    egui::FontId::proportional(14.0),
                    Color32::from_gray(150),
                );
                painter.text(
                    rect.center() + egui::vec2(0.0, 10.0),
                    egui::Align2::CENTER_CENTER,
                    "or click to choose a file",
                    egui::FontId::proportional(12.0),
                    Color32::from_gray(112),
                );
            }
        }
        let border = if dragging {
            egui::Stroke::new(2.0, Color32::from_gray(225))
        } else if resp.hovered() {
            egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.7))
        } else {
            egui::Stroke::new(1.0, Color32::from_gray(62))
        };
        dashed_rect(&painter, rect, border);
        if self.source_tex.is_some() {
            ui.label(
                RichText::new("Drop or paste a picture to replace it.")
                    .small()
                    .weak(),
            );
        }
        let open_clicked = resp.clicked();
        ui.add_space(4.0);
        // With no picture yet, opening one is the screen's one main action.
        let no_picture = self.source_tex.is_none();
        let (open_btn, paste_btn) = ui
            .horizontal(|ui| {
                let open = if no_picture {
                    egui::Button::new(
                        RichText::new("Open picture…")
                            .strong()
                            .color(Color32::from_rgb(25, 20, 12)),
                    )
                    .fill(ACCENT)
                } else {
                    egui::Button::new("Open picture…")
                };
                let o = ui.add(open.min_size(egui::vec2(0.0, 32.0))).clicked();
                let p = ui
                    .add(egui::Button::new("Paste picture").min_size(egui::vec2(0.0, 32.0)))
                    .on_hover_text("Use the picture on the clipboard (Ctrl+V)")
                    .clicked();
                (o, p)
            })
            .inner;
        if paste_btn {
            self.paste_image(&ctx);
        }
        if open_clicked || open_btn {
            self.choose_picture(&ctx);
        }
        // Why the last dropped or pasted thing was not a picture, and what to do.
        if let Some(msg) = self.picture_error.clone() {
            ui.add_space(4.0);
            ui.label(RichText::new(msg).color(ERROR));
            if let Some(url) = self.picture_link.clone() {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.download.is_none(),
                            egui::Button::new("Download the picture").min_size(egui::vec2(0.0, 32.0)),
                        )
                        .on_hover_text(&url)
                        .clicked()
                    {
                        self.download_picture(&ctx, url.clone());
                    }
                    if ui.add(egui::Button::new("Open the link").min_size(egui::vec2(0.0, 32.0))).clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                    }
                });
            }
            if let Some(words) = self.picture_words.clone()
                && ui
                    .add(egui::Button::new("Use as a note to the designer").min_size(egui::vec2(0.0, 32.0)))
                    .on_hover_text("Puts the words in the Ask for a change box below")
                    .clicked()
            {
                self.input = words;
                self.picture_error = None;
                self.picture_words = None;
            }
        }

        // One primary action: review the matched kit, or build from the picture.
        ui.add_space(8.0);
        if self.leaf_sprout_source {
            ui.label(
                RichText::new(format!(
                    "Matched the Leaf Sprout print kit with {} pieces and a display base.",
                    crate::leaf_sprout::FIGURE_PART_COUNT
                ))
                    .small()
                    .weak(),
            );
            ui.add_space(4.0);
            let review = ui.add(
                egui::Button::new(
                    RichText::new("Review the kit")
                        .strong()
                        .color(Color32::from_rgb(25, 20, 12)),
                )
                .fill(ACCENT)
                .left_text("").right_text("").min_size(egui::vec2(ui.available_width(), 34.0)),
            );
            if review.clicked() {
                self.leaf_sprout.open_reference(&ctx, &self.worker);
            }
            ui.label(
                RichText::new("Assembly shows every piece; Build plate and Instructions follow it.")
                    .small()
                    .weak(),
            );
        } else {
            let busy = self.busy.is_some() || self.brickifying;
            let has_image = self.source_tex.is_some();
            let backend_ok = self.backend_ready();
            let action = if self.preview_only {
                "Preview shape"
            } else if self.print_mode {
                "Build printable bricks"
            } else {
                "Build with catalog bricks"
            };
            // What the build will use, right above the button that uses it.
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Up to {} parts · {} mm tall · {}",
                        self.budget,
                        self.height_mm,
                        if self.print_mode { "printed bricks" } else { "LEGO parts" }
                    ))
                    .small()
                    .weak(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new("Change…").min_size(egui::vec2(0.0, 32.0)))
                        .on_hover_text("Part budget, height, printing and the designer")
                        .clicked()
                    {
                        self.settings_open = true;
                    }
                });
            });
            let ready = !busy && backend_ok && has_image;
            if has_image && !backend_ok && !busy {
                // The picture is in, but nothing can design it yet: setting up a
                // designer is the next step, so it is the main button.
                let setup = ui.add(
                    egui::Button::new(
                        RichText::new("Set up a designer…")
                            .strong()
                            .color(Color32::from_rgb(25, 20, 12)),
                    )
                    .fill(ACCENT)
                    .left_text("").right_text("").min_size(egui::vec2(ui.available_width(), 34.0)),
                );
                if setup.clicked() {
                    self.designer_open = true;
                }
                ui.add_space(4.0);
            }
            let built = self.model().is_some();
            // Amber only when it is the next step: pressable and nothing built yet.
            // After a build, exporting is next, so this becomes a plain Rebuild.
            let action = if built && ready { "Rebuild from the picture" } else { action };
            let button = if ready && !built {
                egui::Button::new(
                    RichText::new(action)
                        .strong()
                        .color(Color32::from_rgb(25, 20, 12)),
                )
                .fill(ACCENT)
            } else {
                egui::Button::new(action)
            };
            // Without a picture or a designer there is nothing to build: no dead
            // button, just the reason and the next step.
            let blocked = !busy && self.job_end.as_ref().is_some_and(|e| e.blocked);
            if blocked {
                // The designer can't run until later: choosing another one is the next step.
                if ui
                    .add(
                        egui::Button::new(RichText::new("Choose another designer…").strong().color(Color32::from_rgb(25, 20, 12)))
                            .fill(ACCENT)
                            .left_text("")
                            .right_text("")
                            .min_size(egui::vec2(ui.available_width(), 34.0)),
                    )
                    .clicked()
                {
                    self.settings_open = true;
                }
            }
            let who = match self.backend {
                Backend::Api => "the Claude API",
                Backend::ClaudeCode => "Claude Code",
                Backend::Codex => "Codex",
            };
            let _ = who;
            let design = if blocked {
                // No retry while the limit holds: the reason is said once, below.
                ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
            } else if busy && has_image {
                // The job's card (with Stop) takes the button's place while it runs.
                ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
            } else if has_image && !backend_ok && !busy {
                ui.label(RichText::new("Building needs a designer: set one up above.").small().weak())
            } else if has_image {
                ui.add_enabled(ready, button.left_text("").right_text("").min_size(egui::vec2(ui.available_width(), 34.0)))
            } else {
                ui.label(RichText::new("Open a picture, then build it into printable bricks.").small().weak())
            };
            let design = if !has_image {
                design.on_disabled_hover_text("Open a picture first")
            } else if !backend_ok {
                design.on_disabled_hover_text(
                    "No designer is set up yet. Open Settings to connect one.",
                )
            } else {
                design
            };
            if design.clicked() {
                self.start_turn(&ctx, String::new(), true, now);
            }
        }

        // Progress: the design job's card (stages, time so far, a time range and Stop),
        // or how the last one ended.
        if let Some((b, t0)) = self.busy {
            ui.add_space(4.0);
            self.job_card(ui, b, (now - t0).max(0.0));
        } else if let Some(end) = self.job_end.clone() {
            ui.add_space(4.0);
            self.job_end_card(ui, &end, now);
        }

        // Chat.
        ui.add_space(8.0);
        section(ui, "Conversation");
        let input_h = 64.0;
        let avail = ui.available_height() - input_h - 12.0;
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_min_height(avail.max(60.0) - 16.0);
                egui::ScrollArea::vertical()
                    .max_height(avail.max(60.0) - 16.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.chat.is_empty() {
                            ui.label(
                                RichText::new("The designer's notes and your edits appear here.")
                                    .weak()
                                    .small(),
                            );
                        }
                        for line in &self.chat {
                            match line.kind {
                                ChatKind::User => {
                                    ui.label(RichText::new("You").small().strong().color(ACCENT));
                                    ui.label(&line.text);
                                }
                                ChatKind::Claude => {
                                    ui.label(
                                        RichText::new("Claude")
                                            .small()
                                            .strong()
                                            .color(Color32::from_gray(170)),
                                    );
                                    ui.label(&line.text);
                                }
                                ChatKind::Progress => {
                                    ui.label(RichText::new(&line.text).small().weak());
                                }
                                ChatKind::Error => {
                                    ui.label(RichText::new(&line.text).small().color(ERROR));
                                }
                            }
                            ui.add_space(4.0);
                        }
                    });
            });
        ui.add_space(6.0);
        let can_send = self.busy.is_none() && !self.brickifying && self.backend_ready();
        ui.horizontal(|ui| {
            let te = egui::TextEdit::multiline(&mut self.input)
                .hint_text("Ask for a change, e.g. “make the ears bigger”. Enter sends.")
                .desired_rows(2)
                .desired_width(ui.available_width() - 60.0);
            let r = ui.add_enabled(can_send, te);
            // Enter or Ctrl+Enter sends; Shift+Enter starts a new line.
            let enter = r.has_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
            let send = ui
                .add_enabled(
                    can_send && !self.input.trim().is_empty(),
                    egui::Button::new("Send").min_size(egui::vec2(52.0, 44.0)),
                )
                .on_hover_text("Enter or Ctrl+Enter sends · Shift+Enter starts a new line");
            if (send.clicked() || enter) && !self.input.trim().is_empty() && can_send {
                let text = self.input.trim().to_string();
                self.input.clear();
                self.start_turn(&ctx, text, false, now);
            }
        });

        self.settings_window(&ctx);
        self.designer_window(&ctx);
    }

    /// The running design job: what it is doing (step N of 3, the done ones ticked),
    /// the time so far, the usual time range, and Stop (also Esc).
    fn job_card(&mut self, ui: &mut egui::Ui, b: Backend, secs: f64) {
        let who = match b {
            Backend::Api => "Claude",
            Backend::ClaudeCode => "Claude Code",
            Backend::Codex => "Codex",
        };
        let step = self.design_step(secs);
        let steps = ["Draw the shape", "Fit the printable bricks", "Check the build"];
        let s = secs as u64;
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .stroke(egui::Stroke::new(1.0, Color32::from_gray(70)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.add(egui::Label::new(RichText::new(format!("{who} is designing · {}:{:02}", s / 60, s % 60)).strong()).wrap());
                });
                // A time range that shrinks as the job runs, and says so when it runs long.
                let m = s / 60;
                let left = if m < 9 {
                    format!("Step {step} of 3 · about {} to {} minutes left", 3u64.saturating_sub(m).max(1), 10 - m)
                } else {
                    format!("Step {step} of 3 · taking longer than usual; keep waiting or stop and try again")
                };
                ui.label(RichText::new(left).small().weak());
                ui.add_space(2.0);
                // Done steps checked, the current one spinning with a "Now" tag, the rest
                // hollow circles.
                for (i, name) in steps.iter().enumerate() {
                    let n = i + 1;
                    let text = format!("{n}. {name}");
                    if n < step {
                        super::done_label(ui, RichText::new(text).color(OK));
                    } else if n == step {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(14.0));
                            ui.label(RichText::new(text).color(Color32::from_gray(240)).strong());
                            ui.label(RichText::new("Now").small().color(Color32::from_gray(200)));
                        });
                    } else {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            ui.painter().circle_stroke(rect.center(), 5.0, egui::Stroke::new(1.5, Color32::from_gray(140)));
                            ui.label(RichText::new(text).color(Color32::from_gray(150)));
                        });
                    }
                }
                ui.add_space(4.0);
                if ui
                    .add(egui::Button::new("Stop").min_size(egui::vec2(72.0, 32.0)))
                    .on_hover_text("Stop the design (Esc). Your picture is kept.")
                    .clicked()
                {
                    sf_agent::jobs::stop();
                }
                ui.add(egui::Label::new(RichText::new("You can keep using the app meanwhile.").small().weak()).wrap());
            });
    }

    /// How the last design job ended: calm for a stop; otherwise the plain sentence,
    /// its fixes, and the raw text in a Details fold.
    fn job_end_card(&mut self, ui: &mut egui::Ui, end: &super::plain::Plain, now: f64) {
        use super::plain::Fix;
        ui.label(RichText::new(&end.message).color(if end.calm || end.blocked { Color32::from_gray(215) } else { ERROR }));
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            for fix in &end.fixes {
                match fix {
                    Fix::TryAgain => {
                        if ui.add(egui::Button::new("Try again").min_size(egui::vec2(0.0, 32.0))).clicked() {
                            self.start_turn(&ctx, String::new(), true, now);
                        }
                    }
                    Fix::Settings if end.blocked => {}
                    Fix::Settings => {
                        if ui.add(egui::Button::new("Choose another designer…").min_size(egui::vec2(0.0, 32.0))).clicked() {
                            self.settings_open = true;
                        }
                    }
                    Fix::ChooseFolder => {}
                }
            }
        });
        if let Some(raw) = &end.details {
            egui::CollapsingHeader::new(RichText::new("Details").small())
                .id_salt("job-end-details")
                .show(ui, |ui| {
                    ui.label(RichText::new(raw).small().monospace().weak());
                });
        }
    }

    /// Is the chosen designer ready to run on this machine?
    /// Keep the chosen designer if it works; otherwise take the first that does
    /// (API, Claude Code, Codex). With none installed, the API one, whose key can be
    /// entered right in the dialog. Never leaves an uninstalled one selected.
    pub(super) fn pick_working_designer(&mut self) {
        if self.backend_ready() || self.busy.is_some() {
            return;
        }
        let ready = [
            (Backend::Api, self.api_status.is_ok()),
            (Backend::ClaudeCode, self.cc_status == Some(true)),
            (Backend::Codex, self.codex_status == Some(true)),
        ];
        if let Some((b, _)) = ready.iter().find(|(_, ok)| *ok) {
            self.backend = *b;
        } else if self.cc_status.is_some() && self.codex_status.is_some() {
            self.backend = Backend::Api;
        }
    }

    pub(super) fn backend_ready(&self) -> bool {
        match self.backend {
            Backend::Api => self.api_status.is_ok(),
            Backend::ClaudeCode => self.cc_status == Some(true),
            Backend::Codex => self.codex_status == Some(true),
        }
    }

    fn settings_button(&mut self, ui: &mut egui::Ui) {
        // A drawn gear plus the word, because egui's bundled fonts carry no
        // gear glyph and a bare text pill does not read as settings. The hit
        // target is a desktop 32 px tall like every other control in the column.
        let font = egui::FontId::proportional(13.0);
        let galley = ui.painter().layout_no_wrap(
            "Settings".to_owned(),
            font.clone(),
            egui::Color32::PLACEHOLDER,
        );
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(galley.size().x + 36.0, 32.0),
            egui::Sense::click(),
        );
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Settings: model options, designer and API key");
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Settings")
        });
        let painter = ui.painter();
        let fill = if resp.hovered() {
            ui.visuals().widgets.hovered.weak_bg_fill
        } else {
            ui.visuals().widgets.inactive.weak_bg_fill
        };
        painter.rect(
            rect,
            4.0,
            fill,
            ui.visuals().widgets.inactive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let center = egui::pos2(rect.left() + 13.0, rect.center().y);
        let ink = if resp.hovered() {
            Color32::from_gray(215)
        } else {
            Color32::from_gray(180)
        };
        gear(&painter, center, 7.0, egui::Stroke::new(1.3, ink));
        painter.text(
            egui::pos2(center.x + 11.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Settings",
            font,
            ink,
        );
        if resp.clicked() {
            self.settings_open = !self.settings_open;
        }
    }

    /// The Settings window: everything the Design column leaves out.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        // A modal: the window behind is dimmed and the dialog is centred, so it
        // never sits half over the rail it was opened from.
        let mut close = false;
        let room = (ctx.content_rect().height() - 64.0).max(320.0);
        let modal = egui::Modal::new(egui::Id::unique("settings"))
            .backdrop_color(Color32::from_black_alpha(200))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                if dialog_title(ui, "Settings") {
                    close = true;
                }
                ui.separator();
                // The options scroll; Done stays in a footer under them, so it is
                // where the pointer ends up and always on screen.
                egui::ScrollArea::vertical()
                    .max_height(room - 110.0)
                    .min_scrolled_height((room - 110.0).min(640.0))
                    .show(ui, |ui| self.settings_body(ui));
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Done").strong().color(Color32::from_rgb(25, 20, 12)),
                            )
                            .fill(ACCENT)
                            .min_size(egui::vec2(96.0, 34.0)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            self.settings_open = false;
        }
    }

    /// Everything that is not the picture, the main action or the
    /// conversation: model size, the designer, and its sign-in.
    /// The API designer's own options, folded under its choice.
    fn api_options(&mut self, ui: &mut egui::Ui) {
        ui.indent("api-options", |ui| {
        ui.label(
            RichText::new("API key: stored in your config folder, readable only by you.")
                .small()
                .weak(),
        );
        let save = ui
            .horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.key_input)
                        .password(!self.key_show)
                        .hint_text("sk-ant-…")
                        .desired_width(170.0),
                );
                // A pasted key loses its label, quotes, spaces and line breaks at once.
                if r.changed() {
                    let clean = super::intake::clean_key(&self.key_input);
                    if !clean.is_empty() && clean != self.key_input {
                        self.key_input = clean;
                    }
                    self.key_error = None;
                    self.key_saved = false;
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui
                    .add(egui::Button::selectable(self.key_show, if self.key_show { "Hide" } else { "Show" }).frame_when_inactive(true))
                    .clicked()
                {
                    self.key_show = !self.key_show;
                }
                let click = ui
                    .add_enabled(!self.key_input.trim().is_empty(), egui::Button::new("Save key"))
                    .clicked();
                (click || enter) && !self.key_input.trim().is_empty()
            })
            .inner;
        if save {
            let key = super::intake::clean_key(&self.key_input);
            match super::intake::check_key(&key) {
                // A key of the wrong shape stays in the field (masked) to fix or replace.
                Err(why) => {
                    self.key_input = key;
                    self.key_error = Some(why);
                }
                Ok(()) => match save_api_key(&key) {
                    Ok(()) => {
                        self.key_saved = true;
                        self.key_error = None;
                        self.key_show = false;
                        self.refresh_api_status();
                        if self.api_status.is_ok() && self.busy.is_none() {
                            self.backend = Backend::Api;
                        }
                        // Never keep the key in memory longer than needed.
                        self.key_input.clear();
                    }
                    Err(e) => self.key_error = Some(format!("Could not save the key: {e}")),
                },
            }
        }
        if let Some(why) = &self.key_error {
            ui.label(RichText::new(why).color(ERROR));
            ui.hyperlink_to(
                RichText::new("Get an Anthropic key").underline(),
                "https://console.anthropic.com/settings/keys",
            );
        } else if self.key_saved {
            ui.label(RichText::new("Key saved. The Claude API is ready to design.").color(OK));
        }

        // How hard it thinks, in plain words, once there is a key to use it with.
        if self.api_status.is_ok() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Effort").small().weak());
                for (label, e) in [("Faster", "low"), ("Balanced", "medium"), ("Best", "high")] {
                    if ui
                        .add(egui::Button::selectable(self.effort == e, label).frame_when_inactive(true))
                        .on_hover_text("Best thinks longest.")
                        .clicked()
                    {
                        self.effort = e.to_string();
                    }
                }
            });
        }
        });
    }

    /// Who designs: the three choices, each with what it still needs and the fix in place.
    fn designer_section(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy.is_some() || self.brickifying;
        section(ui, "Designer");
        ui.label(
            RichText::new(
                "Who turns the picture into a model. fuSHion picks one that works on \
                 this computer.",
            )
            .small()
            .weak(),
        );
        let api_ok = self.api_status.is_ok();
        // Selected only when it works or the user picked it: never an uninstalled default.
        let shown = (self.backend_ready() || self.backend_chosen).then_some(self.backend);
        if shown.is_none() && self.cc_status.is_some() && self.codex_status.is_some() {
            ui.label(RichText::new("None is ready on this computer yet. Pick one to connect it.").strong());
        }
        let _cc_ok = self.cc_status == Some(true);
        let _codex_ok = self.codex_status == Some(true);
        ui.add_enabled_ui(!busy, |ui| {
            if ui
                .add(
                    egui::RadioButton::new(
                        shown == Some(Backend::Api),
                        "Best quality — Claude API (your key)",
                    ),
                )
                .clicked()
            {
                self.backend = Backend::Api;
                self.backend_chosen = true;
            }
            if !api_ok {
                help_line(
                    ui,
                    if shown == Some(Backend::Api) {
                        "Paste your Anthropic API key below (Ctrl+V), then Save key or press Enter."
                    } else {
                        "Not connected yet. Choose it to add your API key."
                    },
                );
            }
            // The API designer's key and effort show once it is the chosen one,
            // so the three choices fit a laptop screen.
            if shown == Some(Backend::Api) {
                self.api_options(ui);
            }
            ui.add_space(10.0);
            if ui
                .add(
                    egui::RadioButton::new(
                        shown == Some(Backend::ClaudeCode),
                        "Included with your Claude subscription — Claude Code",
                    ),
                )
                .clicked()
            {
                self.backend = Backend::ClaudeCode;
                self.backend_chosen = true;
            }
            match self.cc_status {
                None => {
                    help_line(ui, "Checking whether Claude Code is installed…");
                }
                Some(false) => {
                    help_line(ui, "Claude Code isn't installed on this computer yet.")
                        .on_hover_text("The `claude` command was not found.");
                    self.install_row(ui, "https://claude.com/claude-code");
                }
                Some(true) => {}
            }
            ui.add_space(10.0);
            if ui
                .add(
                    egui::RadioButton::new(
                        shown == Some(Backend::Codex),
                        "Included with your ChatGPT subscription — Codex",
                    ),
                )
                .clicked()
            {
                self.backend = Backend::Codex;
                self.backend_chosen = true;
            }
            match self.codex_status {
                None => {
                    help_line(ui, "Checking whether Codex is installed…");
                }
                Some(false) => {
                    help_line(ui, "Codex isn't installed on this computer yet.")
                        .on_hover_text("The `codex` command was not found.");
                    self.install_row(ui, "https://github.com/openai/codex");
                }
                Some(true) => {}
            }
        });

    }

    /// How to install a designer, and a re-check that finds it without restarting.
    fn install_row(&mut self, ui: &mut egui::Ui, url: &str) {
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            ui.hyperlink_to(RichText::new("How to install").small().underline(), url);
            if ui
                .add(egui::Button::new(RichText::new("Check again").small()).min_size(egui::vec2(0.0, 28.0)))
                .on_hover_text("Look for it again now; no restart needed")
                .clicked()
            {
                self.cc_status = None;
                self.codex_status = None;
                self.worker.probe_claude_code(ui.ctx().clone());
            }
        });
    }

    /// "Set up a designer…": just the designer choices, centred over a dimmed window.
    pub(super) fn designer_window(&mut self, ctx: &egui::Context) {
        if !self.designer_open {
            return;
        }
        let mut close = false;
        let mut start_build = false;
        let modal = egui::Modal::new(egui::Id::unique("designer-setup"))
            .backdrop_color(Color32::from_black_alpha(200))
            .show(ctx, |ui| {
                ui.set_width(400.0);
                if dialog_title(ui, "Set up a designer") {
                    close = true;
                }
                ui.label(RichText::new("Pick who turns your picture into a model. Building starts once one is ready.").small().weak());
                ui.separator();
                ui.spacing_mut().interact_size.y = 32.0;
                self.designer_section(ui);
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ready = self.backend_ready();
                    // Ready with a picture in: go straight on to the build it was opened for.
                    let build_now = ready && self.source_tex.is_some() && self.busy.is_none() && self.model().is_none();
                    let label = if build_now { "Build printable bricks" } else if ready { "Done" } else { "Close" };
                    let button = if ready {
                        egui::Button::new(RichText::new(label).strong().color(Color32::from_rgb(25, 20, 12))).fill(ACCENT)
                    } else {
                        egui::Button::new(label)
                    };
                    if ui.add(button.min_size(egui::vec2(96.0, 34.0))).clicked() {
                        close = true;
                        if build_now {
                            start_build = true;
                        }
                    }
                });
            });
        if close || modal.should_close() {
            self.designer_open = false;
        }
        if start_build {
            let now = ctx.input(|i| i.time);
            self.start_turn(ctx, String::new(), true, now);
        }
    }

    fn settings_body(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy.is_some() || self.brickifying;
        // Until a designer works, choosing one is the first thing to do here.
        let designer_first = !self.backend_ready();
        if designer_first {
            self.designer_section(ui);
            ui.add_space(10.0);
        }
        // Desktop-size targets and slider rails that show against the dialog.
        ui.spacing_mut().interact_size.y = 32.0;
        ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_gray(78);

        section(ui, "Parts");
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(80.0);
            let r = ui.add_enabled(
                !busy,
                egui::Slider::new(&mut self.budget, 50..=2000)
                    .logarithmic(true)
                    .suffix(" parts"),
            );
            if (r.drag_stopped() || (r.changed() && !r.dragged()))
                && let Err(e) = self.session_budget_sync()
            {
                self.set_status(e, true);
            }
        });
        section(ui, "Figure height");
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(80.0);
            let range = sf_agent::session::HEIGHT_RANGE_MM;
            let r = ui
                .add_enabled(!busy, egui::Slider::new(&mut self.height_mm, range).suffix(" mm"))
                .on_hover_text("How tall a figure Claude designs in Blender comes out, feet to top.");
            if (r.drag_stopped() || (r.changed() && !r.dragged()))
                && let Err(e) = self.session_budget_sync()
            {
                self.set_status(e, true);
            }
        });
        let r = ui
            .add_enabled(
                !busy,
                egui::Checkbox::new(&mut self.print_mode, "Build for 3D printing"),
            )
            .on_hover_text(
                "On: every brick is designed for its spot and printed, and Claude designs \
                 shaped details (petals, eyes, beaks) in SolidCraft.\n\
                 Off: real LEGO parts only, with a BrickLink parts list.",
            );
        if r.changed()
            && let Err(e) = self.session_print_sync()
        {
            self.set_status(e, true);
        }
        // Expert build options: closed by default, so Parts, Height and printing
        // are all a first-time user has to read.
        egui::CollapsingHeader::new(RichText::new("Advanced").strong())
            .id_salt("settings-advanced")
            .show_background(true)
            .default_open(false)
            .show(ui, |ui| {
            let r = ui
                .add_enabled(
                    !busy && self.print_mode,
                    egui::Checkbox::new(&mut self.curves, "Cut bricks to curves"),
                )
                .on_hover_text(
                    "Off (normal): the body is built from straight bricks that step around \
                     curves, like real LEGO. Only details (petals, leaves, eyes, beaks) get \
                     custom shapes.\n\
                     On: body bricks are also cut to the true curved surface (slower export).",
                );
            if r.changed()
                && let Err(e) = self.session_curves_sync()
            {
                self.set_status(e, true);
            }
            ui.add_enabled(
                !busy,
                egui::Checkbox::new(&mut self.preview_only, "Stop at shape preview"),
            );
            if ui
                .add_enabled(
                    self.preview_tex.is_some(),
                    egui::Button::new("View shape preview"),
                )
                .clicked()
            {
                self.show_preview = true;
            }
            });
        if !designer_first {
            ui.add_space(10.0);
            self.designer_section(ui);
        }
    }
}

/// A help line under a radio option, indented to line up with the option's label.
fn help_line(ui: &mut egui::Ui, text: &str) -> egui::Response {
    // Pulled up against its option, so it reads as that option's note.
    ui.add_space(-6.0);
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap())
    })
    .inner
}

/// A small gear: a hub, eight teeth and a hole. Drawn because the bundled
/// fonts have no gear glyph.
fn gear(painter: &egui::Painter, center: egui::Pos2, radius: f32, stroke: egui::Stroke) {
    painter.circle_stroke(center, radius * 0.52, stroke);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let d = egui::vec2(a.cos(), a.sin());
        painter.line_segment(
            [center + d * radius * 0.52, center + d * radius],
            stroke,
        );
    }
    painter.circle_filled(center, radius * 0.16, stroke.color);
}

/// A dashed frame, the familiar "you can drop a file here" cue.
fn dashed_rect(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let (dash, gap) = (6.0, 4.0);
    let r = rect.shrink(1.0);
    let edge = |a: egui::Pos2, b: egui::Pos2| {
        let len = (b - a).length();
        if len <= 0.0 {
            return;
        }
        let dir = (b - a) / len;
        let mut t = 0.0;
        while t < len {
            let end = (t + dash).min(len);
            painter.line_segment([a + dir * t, a + dir * end], stroke);
            t = end + gap;
        }
    };
    edge(r.left_top(), r.right_top());
    edge(r.right_top(), r.right_bottom());
    edge(r.right_bottom(), r.left_bottom());
    edge(r.left_bottom(), r.left_top());
}
