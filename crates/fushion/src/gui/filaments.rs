//! Right panel: filament suggestions for each printed colour, and the brand preferences.

use super::report::swatch;
use super::{ACCENT, App};
use egui::RichText;
use sf_agent::filaments::{self, ColourFilaments};
use sf_core::filament::{self as fil, FilamentPrefs, Match, SpoolPlan};
use std::time::SystemTime;

/// Filament state kept by the app: the preferences (saved on every change), the brand
/// picker, and the suggestions worked out for the current model.
pub(super) struct Filaments {
    pub prefs: FilamentPrefs,
    pub picker_open: bool,
    search: String,
    cache: Option<((Option<SystemTime>, FilamentPrefs), Vec<ColourFilaments>, SpoolPlan)>,
    error: Option<String>,
}

impl Default for Filaments {
    fn default() -> Self {
        Self { prefs: filaments::load_prefs(), picker_open: false, search: String::new(), cache: None, error: None }
    }
}

impl Filaments {
    fn save(&mut self) {
        self.error = filaments::save_prefs(&self.prefs).err().map(|e| format!("{e:#}"));
    }

    /// The brand and material picker, as its own window.
    pub(super) fn picker(&mut self, ctx: &egui::Context) {
        let mut open = self.picker_open;
        let mut changed = false;
        egui::Window::new("Filament preferences")
            .open(&mut open)
            .default_width(320.0)
            .default_height(460.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("Suggest filaments from these brands. With none ticked, any brand.").weak());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Materials");
                    for (family, _) in fil::families() {
                        let mut on = self.prefs.families.contains(&family);
                        if ui.checkbox(&mut on, &family).changed() {
                            if on {
                                self.prefs.families.insert(family);
                            } else {
                                self.prefs.families.remove(&family);
                            }
                            changed = true;
                        }
                    }
                });
                changed |= ui
                    .checkbox(&mut self.prefs.plain_only, "Plain finishes only (no silk, glitter, glow, translucent…)")
                    .changed();
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search brands").desired_width(180.0));
                    let n = self.prefs.brands.len();
                    if ui.add_enabled(n > 0, egui::Button::new(format!("Clear ({n})"))).clicked() {
                        self.prefs.brands.clear();
                        changed = true;
                    }
                });
                let q = self.search.to_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (brand, count) in fil::brands(&self.prefs) {
                        if !q.is_empty() && !brand.to_lowercase().contains(&q) {
                            continue;
                        }
                        let mut on = self.prefs.brands.contains(&brand);
                        if ui.checkbox(&mut on, format!("{brand}  ({count})")).changed() {
                            if on {
                                self.prefs.brands.insert(brand);
                            } else {
                                self.prefs.brands.remove(&brand);
                            }
                            changed = true;
                        }
                    }
                });
            });
        self.picker_open = open;
        if changed {
            self.save();
        }
    }
}

/// One suggested filament: its swatch, name and closeness, and a button to pick it.
fn match_row(ui: &mut egui::Ui, m: &Match, picked: bool) -> bool {
    let f = m.filament;
    let mut pick = false;
    ui.horizontal(|ui| {
        ui.add_space(22.0);
        swatch(ui, f.rgb, 14.0, picked).on_hover_text(f.hex());
        // The name column stops short of the button, so long names never run into it.
        let name_w = (ui.available_width() - 64.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_max_width(name_w);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(egui::Label::new(RichText::new(format!("{} {}", f.brand, f.name)).strong()).wrap())
                .on_hover_text(format!("{} {}", f.brand, f.name));
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} · dE {:.1} {}", f.material, m.delta_e, m.closeness())).small().weak());
                if !f.url.is_empty() {
                    ui.hyperlink_to(RichText::new("shop").small().underline(), &f.url).on_hover_text(&f.url);
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if picked {
                ui.label(RichText::new("✓ picked").color(ACCENT).small());
            } else if ui
                .add(egui::Button::new("Use").min_size(egui::vec2(48.0, 28.0)))
                .on_hover_text("Print this colour in this filament")
                .clicked()
            {
                pick = true;
            }
        });
    });
    pick
}

impl App {
    /// "Filaments": the spools to buy (as few as print every colour well, similar colours
    /// sharing one; the count is automatic or capped), then for each printed colour the
    /// closest real filaments, with a pick per colour that the plan, print list and pamphlet
    /// follow.
    pub(super) fn filaments_section(&mut self, ui: &mut egui::Ui) {
        let Some(s) = &self.session else { return };
        let Some(m) = &s.model else { return };
        if !m.placements.iter().any(|p| p.custom.is_some()) {
            return;
        }
        let key = (self.model_mtime, self.filaments.prefs.clone());
        if self.filaments.cache.as_ref().is_none_or(|c| c.0 != key) {
            let list = filaments::for_model(m, &s.palette, &self.filaments.prefs);
            let plan = filaments::plan(&list, &self.filaments.prefs);
            self.filaments.cache = Some((key, list, plan));
        }
        let (list, plan) = self.filaments.cache.as_ref().map(|c| (c.1.clone(), c.2.clone())).unwrap_or_default();
        let mut pick: Option<(String, Option<u32>)> = None;
        let mut max_spools = self.filaments.prefs.max_spools;
        let mut open_picker = false;
        let title = format!(
            "Filaments ({} spool{} for {} colours)",
            plan.spools.len(),
            if plan.spools.len() == 1 { "" } else { "s" },
            list.len()
        );
        egui::CollapsingHeader::new(RichText::new(title).strong()).show_background(true).id_salt("filaments").default_open(true).show(ui, |ui| {
            let f = &self.filaments;
            ui.horizontal(|ui| {
                let brands = if f.prefs.brands.is_empty() {
                    "Any brand".to_string()
                } else {
                    f.prefs.brands.iter().cloned().collect::<Vec<_>>().join(", ")
                };
                ui.label(RichText::new(brands).weak()).on_hover_text("Brands the suggestions come from");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new("Brands…").min_size(egui::vec2(0.0, 32.0))).clicked() {
                        open_picker = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Spools");
                let shown = match max_spools {
                    None => format!("Auto ({})", plan.spools.len()),
                    Some(k) => format!("At most {k}"),
                };
                egui::ComboBox::from_id_salt("max-spools").height(240.0).selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut max_spools, None, "Auto: fewest that look right")
                        .on_hover_text("Similar shades share a spool; different colours keep their own");
                    for k in 1..=list.len() {
                        ui.selectable_value(&mut max_spools, Some(k), format!("At most {k}"));
                    }
                });
            });
            if let Some(e) = &f.error {
                ui.label(RichText::new(e).color(super::ERROR).small());
            }
            // The spools to buy.
            for sp in &plan.spools {
                let fl = sp.filament;
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    swatch(ui, fl.rgb, 18.0, false).on_hover_text(fl.hex());
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(RichText::new(format!("{} {}", fl.brand, fl.name)).strong()).wrap())
                            .on_hover_text(format!("{} {}", fl.brand, fl.name));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&fl.material).small().weak());
                            if !fl.url.is_empty() {
                                ui.hyperlink_to(RichText::new("shop").small().underline(), &fl.url).on_hover_text(&fl.url);
                            }
                        });
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(22.0);
                    for (name, d) in &sp.colours {
                        let rgb = list.iter().find(|c| &c.suggestion.colour == name).map_or([128, 128, 128], |c| c.suggestion.rgb);
                        swatch(ui, rgb, 10.0, false);
                        ui.label(RichText::new(format!("{name} · dE {d:.1}")).small())
                            .on_hover_text(fil::closeness(*d));
                    }
                });
            }
            if plan.worst > fil::MERGE_TOLERANCE {
                ui.label(
                    RichText::new(format!("Some colours are {:.0} dE off: allow more spools to keep them apart.", plan.worst))
                        .small()
                        .color(super::ERROR),
                );
            }
            ui.add_space(4.0);
            egui::CollapsingHeader::new("Closest filaments for each colour").show_background(true).id_salt("filament-colours").default_open(false).show(ui, |ui| {
                for c in &list {
                    let sg = &c.suggestion;
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        swatch(ui, sg.rgb, 18.0, false);
                        ui.label(RichText::new(&sg.colour).strong());
                        ui.label(RichText::new(format!("×{}", c.parts)).weak());
                        if sg.picked.is_some()
                            && ui.small_button("Clear pick").on_hover_text("Let the spool plan choose again").clicked()
                        {
                            pick = Some((sg.colour.clone(), None));
                        }
                    });
                    let picked_id = sg.picked.map(|p| p.filament.id);
                    if let Some(p) = &sg.picked {
                        match_row(ui, p, true);
                    }
                    for mt in sg.matches.iter().filter(|mt| Some(mt.filament.id) != picked_id) {
                        if match_row(ui, mt, false) {
                            pick = Some((sg.colour.clone(), Some(mt.filament.id)));
                        }
                    }
                    if let Some(a) = &sg.any_brand {
                        ui.horizontal(|ui| {
                            ui.add_space(22.0);
                            ui.label(RichText::new("Closer from another brand:").small().weak());
                        });
                        if match_row(ui, a, picked_id == Some(a.filament.id)) {
                            pick = Some((sg.colour.clone(), Some(a.filament.id)));
                        }
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new(fil::ATTRIBUTION).small().weak());
        });
        if open_picker {
            self.filaments.picker_open = true;
        }
        if max_spools != self.filaments.prefs.max_spools {
            self.filaments.prefs.max_spools = max_spools;
            self.filaments.save();
        }
        match pick {
            Some((colour, Some(id))) => {
                self.filaments.prefs.picks.insert(colour, id);
                self.filaments.save();
            }
            Some((colour, None)) => {
                self.filaments.prefs.picks.remove(&colour);
                self.filaments.save();
            }
            None => {}
        }
        ui.add_space(6.0);
    }
}
