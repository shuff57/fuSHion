use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

use egui::RichText;
use serde::{Deserialize, Serialize};
use sf_core::{
    ColorId,
    filament::{self, Filament, FilamentPrefs},
};

use crate::plate_export::{PlateMaterial, Spool};

/// Per-session choices. `slicer` is still read and written so that sessions
/// saved by earlier builds keep working, but new choices live in [`Shared`].
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Choices {
    #[serde(alias = "brand", deserialize_with = "deserialize_brands")]
    brands: BTreeSet<String>,
    family: String,
    filaments: BTreeMap<ColorId, u32>,
    slicer: Option<PathBuf>,
}

fn deserialize_brands<'de, D>(deserializer: D) -> Result<BTreeSet<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum SavedBrands {
        Multiple(BTreeSet<String>),
        Single(String),
    }

    Ok(match SavedBrands::deserialize(deserializer)? {
        SavedBrands::Multiple(brands) => brands,
        SavedBrands::Single(brand) if brand.is_empty() => BTreeSet::new(),
        SavedBrands::Single(brand) => BTreeSet::from([brand]),
    })
}

/// Application-wide choices, kept in `dirs::config_dir()/fushion/slicer.json`.
/// Only the slicer application belongs here; filaments stay per session.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Shared {
    slicer: Option<PathBuf>,
}

pub(super) struct PrintSetup {
    session: Option<PathBuf>,
    choices: Choices,
    brand_search: String,
    spool_search: BTreeMap<ColorId, SpoolSearch>,
    shared: Shared,
    /// `None` until the first lookup; `Some(None)` means no slicer was found.
    slicer_cache: Option<Option<Slicer>>,
    save_error: Option<String>,
}

impl Default for PrintSetup {
    fn default() -> Self {
        Self {
            session: None,
            choices: Choices::default(),
            brand_search: String::new(),
            spool_search: BTreeMap::new(),
            shared: load_shared(&shared_path()),
            slicer_cache: None,
            save_error: None,
        }
    }
}

#[derive(Clone)]
pub(super) enum Slicer {
    Application(PathBuf),
    #[cfg(target_os = "linux")]
    OrcaFlatpak,
}

impl Slicer {
    pub fn label(&self) -> String {
        match self {
            Slicer::Application(path) => application_label(path),
            #[cfg(target_os = "linux")]
            Slicer::OrcaFlatpak => "OrcaSlicer (Flatpak)".to_owned(),
        }
    }
}

/// What came out of the slicer file dialog, so the caller can say something useful.
pub(super) enum Chooser {
    Chosen {
        label: String,
        remember_error: Option<String>,
    },
    Cancelled,
    Invalid(String),
}

impl PrintSetup {
    /// Returns whether the session actually changed.
    pub fn set_session(&mut self, session: &Path) -> bool {
        if self.session.as_deref() == Some(session) {
            return false;
        }
        self.session = Some(session.to_owned());
        self.choices = Choices::default();
        self.brand_search.clear();
        self.spool_search.clear();
        self.save_error = None;
        self.slicer_cache = None;
        match std::fs::File::open(session.join("r05-print-setup.json")) {
            Ok(file) => match serde_json::from_reader(file) {
                Ok(prefs) => self.choices = prefs,
                Err(error) => {
                    self.save_error = Some(format!("Could not read print setup: {error}"))
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => self.save_error = Some(format!("Could not open print setup: {error}")),
        }
        // Backwards compatibility: older sessions stored the chosen slicer here.
        // Adopt a still-valid choice when the app has not remembered one yet.
        if self.shared.slicer.is_none()
            && let Some(path) = self.choices.slicer.clone()
            && validate_slicer(&path).is_ok()
        {
            self.shared.slicer = Some(path);
            let _ = save_shared(&shared_path(), &self.shared);
        }
        true
    }

    pub fn show(&mut self, ui: &mut egui::Ui, colors: &BTreeMap<ColorId, (String, [u8; 3])>) {
        let mut changed = false;
        if let Some(error) = &self.save_error {
            ui.colored_label(super::ERROR, error);
        }
        let families = filament::families();
        // The three colour assignments are one group: filters narrow the list,
        // and every row is the same height as the sidebar's action buttons.
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .stroke(egui::Stroke::new(
                1.0,
                ui.visuals().widgets.noninteractive.bg_stroke.color,
            ))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size.y = 32.0;
                    ui.spacing_mut().item_spacing.y = 6.0;
                    // The material and brand filters are a narrower, advanced
                    // step: they stay one click away, and the closed header
                    // keeps saying what they are set to.
                    let brand_summary = match self.choices.brands.len() {
                        0 => "Any brand".to_owned(),
                        1 => self
                            .choices
                            .brands
                            .iter()
                            .next()
                            .cloned()
                            .unwrap_or_default(),
                        count => format!("{count} brands"),
                    };
                    let summary = format!(
                        "Filter filaments: {} · {}",
                        if self.choices.family.is_empty() {
                            "any material"
                        } else {
                            &self.choices.family
                        },
                        brand_summary
                    );
                    egui::CollapsingHeader::new(RichText::new(summary).strong())
                        .show_background(true)
                        .id_salt("r05-filament-filter")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let width = ((ui.available_width() - 8.0) / 2.0).max(90.0);
                                egui::ComboBox::from_id_salt("r05-material")
                                    .width(width)
                                    .selected_text(if self.choices.family.is_empty() {
                                        "Any material"
                                    } else {
                                        &self.choices.family
                                    })
                                    .show_ui(ui, |ui| {
                                        changed |= ui
                                            .selectable_value(
                                                &mut self.choices.family,
                                                String::new(),
                                                "Any material",
                                            )
                                            .changed();
                                        for (family, _) in &families {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut self.choices.family,
                                                    family.clone(),
                                                    family,
                                                )
                                                .changed();
                                        }
                                    });
                                let brands: BTreeSet<_> = filament::library()
                                    .iter()
                                    .filter(|f| {
                                        self.choices.family.is_empty()
                                            || f.family == self.choices.family
                                            || self.choices.brands.contains(&f.brand)
                                    })
                                    .map(|f| f.brand.as_str())
                                    .collect();
                                egui::ComboBox::from_id_salt("r05-brand")
                                    .width(width)
                                    .height(260.0)
                                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                                    .selected_text(brand_summary)
                                    .show_ui(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.brand_search)
                                                .hint_text("Search brands")
                                                .desired_width(width),
                                        );
                                        if ui
                                            .add_enabled(
                                                !self.choices.brands.is_empty(),
                                                egui::Button::new("Use any brand"),
                                            )
                                            .clicked()
                                        {
                                            self.choices.brands.clear();
                                            changed = true;
                                        }
                                        ui.separator();
                                        let query = self.brand_search.trim().to_lowercase();
                                        let mut matching = brands
                                            .into_iter()
                                            .filter(|brand| {
                                                query.is_empty()
                                                    || brand.to_lowercase().contains(&query)
                                            })
                                            .peekable();
                                        if matching.peek().is_none() {
                                            ui.weak("No matching brands.");
                                        }
                                        egui::ScrollArea::vertical()
                                            .id_salt("brand-results")
                                            .max_height(168.0)
                                            .show(ui, |ui| {
                                                for brand in matching {
                                                    let mut selected =
                                                        self.choices.brands.contains(brand);
                                                    if ui.checkbox(&mut selected, brand).changed() {
                                                        if selected {
                                                            self.choices
                                                                .brands
                                                                .insert(brand.to_owned());
                                                        } else {
                                                            self.choices.brands.remove(brand);
                                                        }
                                                        changed = true;
                                                    }
                                                }
                                            });
                                    });
                            });
                        });
                    ui.add_space(2.0);
                    let prefs = FilamentPrefs {
                        brands: self.choices.brands.clone(),
                        families: [self.choices.family.clone()]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect(),
                        plain_only: false,
                        ..FilamentPrefs::default()
                    };
                    // No scroll area of its own: the rail scrolls, so there is only
                    // ever one scrollbar.
                    ui.vertical(|ui| {
                        for (&code, (name, rgb)) in colors {
                            ui.horizontal(|ui| {
                                changed |= self.spool_row(ui, code, name, *rgb, &prefs);
                            });
                            ui.add_space(6.0);
                        }
                    });
                });
            });
        if changed {
            self.save();
        }
    }

    fn spool_row(
        &mut self,
        ui: &mut egui::Ui,
        code: ColorId,
        name: &str,
        rgb: [u8; 3],
        prefs: &FilamentPrefs,
    ) -> bool {
        let picked = self.spool(code);
        super::report::swatch(ui, picked.map_or(rgb, |f| f.rgb), 18.0, false);
        // Preserve unknown saved IDs until the user explicitly picks or resets.
        let original = self.choices.filaments.get(&code).copied();
        let mut selection = original;
        let combo = egui::ComboBox::from_id_salt(("r05-spool", &self.session, code))
            .width(ui.available_width())
            .height(320.0)
            .truncate()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(picked.map_or_else(|| format!("{name} (model color)"), spool_label))
            .show_ui(ui, |ui| {
                let opening = !self.spool_search.contains_key(&code);
                let search = self.spool_search.entry(code).or_default();
                search.show(ui, opening, rgb, prefs, &mut selection);
            });
        if !egui::ComboBox::is_open(ui.ctx(), combo.response.id) {
            self.spool_search.remove(&code);
        }
        if let Some(f) = picked {
            combo.response.on_hover_text(spool_details(f));
        }
        if selection == original {
            return false;
        }
        if let Some(id) = selection {
            self.choices.filaments.insert(code, id);
        } else {
            self.choices.filaments.remove(&code);
        }
        true
    }

    pub fn material(&self, code: ColorId, rgb: [u8; 3]) -> PlateMaterial {
        match self.spool(code) {
            Some(f) => PlateMaterial {
                rgb: f.rgb,
                filament: Some(Spool {
                    id: f.id,
                    brand: f.brand.clone(),
                    name: f.name.clone(),
                    material: f.material.clone(),
                }),
            },
            None => PlateMaterial {
                rgb,
                filament: None,
            },
        }
    }

    /// The slicer to use, resolved once per session. Never prompts: choosing an
    /// application is a separate, explicit action.
    pub fn slicer(&mut self) -> Option<Slicer> {
        if let Some(cached) = &self.slicer_cache {
            return cached.clone();
        }
        let resolved = self.detect_slicer();
        self.slicer_cache = Some(resolved.clone());
        resolved
    }

    fn detect_slicer(&self) -> Option<Slicer> {
        if let Some(path) = &self.shared.slicer
            && validate_slicer(path).is_ok()
        {
            return Some(Slicer::Application(path.clone()));
        }
        #[cfg(target_os = "linux")]
        if orca_flatpak_installed() {
            return Some(Slicer::OrcaFlatpak);
        }
        None
    }

    /// Opens an explicit application picker. A pick is validated and remembered
    /// in the app config; filaments remain per session.
    pub fn choose_slicer(&mut self) -> Chooser {
        let dialog = rfd::FileDialog::new().set_title("Choose your slicer application");
        #[cfg(target_os = "macos")]
        let picked = dialog.set_directory("/Applications").pick_folder();
        #[cfg(not(target_os = "macos"))]
        let picked = dialog.pick_file();
        let Some(path) = picked else {
            return Chooser::Cancelled;
        };
        if let Err(error) = validate_slicer(&path) {
            return Chooser::Invalid(error);
        }
        let label = application_label(&path);
        self.shared.slicer = Some(path.clone());
        self.slicer_cache = Some(Some(Slicer::Application(path)));
        let remember_error = save_shared(&shared_path(), &self.shared)
            .err()
            .map(|error| format!("{error:#}"));
        // Mirror the choice into the session file so builds that predate the
        // app-wide preference still find it.
        self.save();
        Chooser::Chosen {
            label,
            remember_error,
        }
    }

    pub fn open_in_slicer(slicer: &Slicer, plate: &Path) -> std::io::Result<()> {
        #[cfg(target_os = "linux")]
        if matches!(slicer, Slicer::OrcaFlatpak) {
            let child = Command::new("flatpak")
                .args([
                    "run",
                    "--file-forwarding",
                    "com.orcaslicer.OrcaSlicer",
                    "@@",
                ])
                .arg(plate)
                .arg("@@")
                .spawn()?;
            return watch_launch(child);
        }
        let slicer = match slicer {
            Slicer::Application(path) => path,
            #[cfg(target_os = "linux")]
            Slicer::OrcaFlatpak => unreachable!(),
        };
        #[cfg(target_os = "macos")]
        let mut command = {
            let mut command = Command::new("open");
            command.arg("-a").arg(slicer);
            command
        };
        #[cfg(not(target_os = "macos"))]
        let mut command = Command::new(slicer);
        watch_launch(command.arg(plate).spawn()?)
    }

    fn spool(&self, color: ColorId) -> Option<&'static filament::Filament> {
        self.choices
            .filaments
            .get(&color)
            .and_then(|&id| filament::by_id(id))
    }

    fn save(&mut self) {
        let Some(session) = &self.session else { return };
        // Keep the session file readable by earlier builds, which looked for the
        // slicer here. New sessions take it from the app config instead.
        self.choices.slicer = self.shared.slicer.clone();
        let result = (|| -> anyhow::Result<()> {
            let mut output = tempfile::NamedTempFile::new_in(session)?;
            serde_json::to_writer(&mut output, &self.choices)?;
            output.persist(session.join("r05-print-setup.json"))?;
            Ok(())
        })();
        self.save_error = result
            .err()
            .map(|error| format!("Could not save print setup: {error:#}"));
    }
}

/// Only the open popup keeps its query and results. Neither is a saved choice.
#[derive(Default)]
struct SpoolSearch {
    query: String,
    results: Vec<&'static Filament>,
}

impl SpoolSearch {
    fn show(
        &mut self,
        ui: &mut egui::Ui,
        opening: bool,
        rgb: [u8; 3],
        prefs: &FilamentPrefs,
        selection: &mut Option<u32>,
    ) {
        // ComboBox reuses its last height. Keep room for the list even when a
        // query has no matches, so clearing it doesn't leave the results clipped.
        let row_height = ui.spacing().interact_size.y;
        ui.set_width(380.0);
        ui.set_height(8.0 * row_height + 7.0 * ui.spacing().item_spacing.y);
        let refresh = ui
            .horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        // Keep Esc away from the editor's shortcuts until the popup closes.
                        .event_filter(egui::EventFilter {
                            escape: true,
                            horizontal_arrows: true,
                            ..Default::default()
                        })
                        .hint_text("Search by name, brand, material, ID or hex")
                        .desired_width(ui.available_width() - 64.0),
                );
                let clear = ui
                    .add_enabled(!self.query.is_empty(), egui::Button::new("Clear"))
                    .clicked();
                if clear {
                    self.query.clear();
                }
                if opening || clear {
                    edit.request_focus();
                }
                opening || clear || edit.changed()
            })
            .inner;
        if refresh {
            self.results = spool_results(rgb, prefs, &self.query);
        }
        let showing_nearest = self.query.trim().is_empty();
        if showing_nearest
            && ui
                .selectable_value(selection, None, "Use the model's own color")
                .clicked()
        {
            ui.close();
        }
        if self.results.is_empty() {
            ui.weak(if showing_nearest {
                "No matches for these filters."
            } else {
                "No matching filaments. Try another search or filter."
            });
            return;
        }
        // Keep the search field in reach and lay out only the visible results.
        let mut scroll = egui::ScrollArea::vertical();
        if refresh {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show_rows(ui, row_height, self.results.len(), |ui, rows| {
            for f in &self.results[rows] {
                let button =
                    egui::Button::selectable(*selection == Some(f.id), spool_label(f)).truncate();
                if ui.add(button).on_hover_text(spool_details(f)).clicked() {
                    *selection = Some(f.id);
                    ui.close();
                }
            }
        });
    }
}

/// Only ambiguous labels need an ID. Keep it visible even if the name is truncated.
fn spool_label(f: &Filament) -> String {
    static DUPLICATES: OnceLock<BTreeSet<String>> = OnceLock::new();
    let duplicates = DUPLICATES.get_or_init(|| {
        let mut seen = BTreeSet::new();
        filament::library()
            .iter()
            .map(Filament::label)
            .filter(|label| !seen.insert(label.clone()))
            .collect()
    });
    let label = f.label();
    if duplicates.contains(&label) {
        format!("#{} · {label}", f.id)
    } else {
        label
    }
}

fn spool_details(f: &Filament) -> String {
    format!("{} · ID {} · {}", f.label(), f.id, f.hex())
}

fn spool_results(rgb: [u8; 3], prefs: &FilamentPrefs, query: &str) -> Vec<&'static Filament> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return filament::closest(rgb, prefs, 12)
            .into_iter()
            .map(|m| m.filament)
            .collect();
    }

    // Search the library directly: nearest suggestions also merge same-name spools.
    filament::library()
        .iter()
        .filter(|f| prefs.allows(f))
        .filter(|f| {
            let text = format!("{} {}", f.label(), f.family).to_lowercase();
            query.split_whitespace().all(|term| {
                let code = term.strip_prefix('#').unwrap_or(term);
                text.contains(term)
                    || code.parse::<u32>() == Ok(f.id)
                    || (code.len() == 6 && f.hex()[1..].eq_ignore_ascii_case(code))
            })
        })
        .collect()
}

fn shared_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("fushion")
        .join("slicer.json")
}

fn load_shared(path: &Path) -> Shared {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_shared(path: &Path, shared: &Shared) -> anyhow::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let mut output = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut output, shared)?;
    output.persist(path)?;
    Ok(())
}

/// Hands the plate to a launcher and checks it survives the first half second.
/// A slicer that starts normally is left running on its own thread; one that
/// exits immediately is reported, so the saved card never claims "opened" for
/// a launch that died at once.
fn watch_launch(mut child: std::process::Child) -> std::io::Result<()> {
    std::thread::sleep(std::time::Duration::from_millis(500));
    if let Some(status) = child.try_wait()? {
        if status.success() {
            return Ok(());
        }
        return Err(std::io::Error::other(format!(
            "the application exited at once ({status})"
        )));
    }
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// The display name for a picked application: the file name, or the bundle
/// name without `.app` on macOS.
fn application_label(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    #[cfg(target_os = "macos")]
    if let Some(stem) = name.strip_suffix(".app") {
        return stem.to_owned();
    }
    name
}

/// Rejects anything the OS could not launch. An `.app` bundle is a directory on
/// macOS; elsewhere the pick must be an executable file.
fn validate_slicer(path: &Path) -> Result<(), String> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        format!(
            "Could not use {} as a slicer application: {error}",
            path.display()
        )
    })?;
    #[cfg(target_os = "macos")]
    if metadata.is_dir() {
        if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
        {
            return Ok(());
        }
        return Err(format!(
            "{} is a folder, not a slicer application.",
            path.display()
        ));
    }
    if !metadata.is_file() {
        return Err(format!(
            "{} is not a slicer application file.",
            path.display()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(format!(
                "{} is not executable. Choose the slicer’s program file.",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Whether the OrcaSlicer Flatpak is installed. The answer is cached for the
/// process, so the GUI never spawns `flatpak` while drawing a frame.
#[cfg(target_os = "linux")]
fn orca_flatpak_installed() -> bool {
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    *INSTALLED.get_or_init(|| {
        Command::new("flatpak")
            .args(["info", "com.orcaslicer.OrcaSlicer"])
            .output()
            .is_ok_and(|output| output.status.success())
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn brand_filters_load_old_settings_and_round_trip_multiple_brands() {
        let mut choices: Choices = serde_json::from_str(r#"{"brand":"Prusament"}"#).unwrap();
        assert_eq!(choices.brands, BTreeSet::from(["Prusament".to_owned()]));

        choices.brands.insert("Polymaker".to_owned());
        let json = serde_json::to_string(&choices).unwrap();
        let restored: Choices = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.brands, choices.brands);

        for saved in [r#"{"brand":""}"#, "{}"] {
            let choices: Choices = serde_json::from_str(saved).unwrap();
            assert!(choices.brands.is_empty());
        }
    }

    use super::*;

    #[test]
    fn identical_catalog_labels_are_distinguishable_without_hovering() {
        let a = filament::by_id(2820).unwrap();
        let b = filament::by_id(4368).unwrap();
        assert_eq!(a.label(), b.label());
        assert_ne!(a.rgb, b.rgb);
        assert!(spool_label(a).starts_with("#2820 "));
        assert!(spool_label(b).starts_with("#4368 "));
    }

    #[test]
    fn search_covers_the_filtered_catalog_including_same_name_swatches() {
        let rgb = [255; 3];
        let mut prefs = FilamentPrefs {
            families: BTreeSet::new(),
            plain_only: false,
            ..Default::default()
        };
        let nearest = filament::closest(rgb, &prefs, 12);
        assert_eq!(
            spool_results(rgb, &prefs, "  "),
            nearest.iter().map(|m| m.filament).collect::<Vec<_>>()
        );

        assert!(spool_results(rgb, &prefs, "Prusament").len() > 12);
        let black = spool_results(rgb, &prefs, "  jET  Prusament BLACK ");
        assert!(black.len() > 1);
        assert!(
            black
                .iter()
                .all(|f| f.brand == "Prusament" && f.name.contains("Jet Black"))
        );
        let spool = black.iter().find(|f| f.material == "PETG").unwrap();
        for query in [
            "Prusament jet petg".to_owned(),
            spool.id.to_string(),
            format!("#{}", spool.id),
            spool.hex().to_lowercase(),
            spool.hex()[1..].to_owned(),
        ] {
            assert!(
                spool_results(rgb, &prefs, &query).contains(spool),
                "{query}"
            );
        }

        prefs.families.insert("PETG".into());
        prefs.brands.insert("Prusament".into());
        let matches = spool_results(rgb, &prefs, "black");
        assert!(matches.contains(spool));
        assert!(matches.iter().all(|f| prefs.allows(f)));
        prefs.brands = BTreeSet::from(["Polymaker".into()]);
        assert!(spool_results(rgb, &prefs, "Prusament").is_empty());
        prefs.brands.clear();
        prefs.families = BTreeSet::from(["PLA".into()]);
        assert!(spool_results(rgb, &prefs, &format!("#{}", spool.id)).is_empty());
    }

    #[test]
    fn spool_popup_selects_a_hidden_spool_and_discards_only_the_search() {
        use egui::{Event, Key, Modifiers, PointerButton, RawInput, Shape};
        let ctx = egui::Context::default();
        crate::gui::apply_theme(&ctx);
        let colors = BTreeMap::from([
            (1, ("Snow".to_owned(), [255; 3])),
            (2, ("Ink".to_owned(), [0; 3])),
        ]);
        // Drive the real popup by its painted labels, independent of widget positions.
        let frame = |setup: &mut PrintSetup, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(crate::gui::RAIL_WIDTH);
                    setup.show(ui, &colors);
                },
            );
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    Shape::Text(t) if s.clip_rect.contains(t.visual_bounding_rect().center()) => {
                        Some((
                            t.galley.text().to_owned(),
                            t.visual_bounding_rect().center(),
                        ))
                    }
                    _ => None,
                })
                .collect::<BTreeMap<_, _>>()
        };
        let click = |setup: &mut PrintSetup, label: &str| {
            let labels = frame(setup, vec![]);
            let pos = *labels
                .get(label)
                .unwrap_or_else(|| panic!("Missing {label} in {labels:?}"));
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(
                setup,
                vec![Event::PointerMoved(pos), button(true), button(false)],
            );
            frame(setup, vec![]);
        };

        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        // The second row has a saved swatch missing from this catalog.
        let path = first.path().join("r05-print-setup.json");
        std::fs::write(&path, r#"{"filaments":{"2":4294967295}}"#).unwrap();
        let mut setup = PrintSetup::default();
        setup.set_session(first.path());
        let spool = filament::library()
            .iter()
            .find(|f| f.brand == "Prusament" && f.name == "Jet Black" && f.material == "PETG")
            .unwrap();
        click(&mut setup, "Snow (model color)");
        assert!(!setup.spool_search[&1].results.contains(&spool));
        frame(&mut setup, vec![Event::Text(format!("#{}", spool.id))]);
        click(&mut setup, &spool.label());
        assert!(setup.spool_search.is_empty());
        assert_eq!(setup.spool(1), Some(spool));
        assert_eq!(setup.spool(2), None);

        // A filter can hide the assigned PETG without changing the assignment.
        setup.choices.family = "PLA".into();
        click(&mut setup, &spool.label());
        let labels = frame(&mut setup, vec![Event::Paste(format!("#{}", spool.id))]);
        assert!(
            labels
                .keys()
                .any(|s| s.starts_with("No matching filaments"))
        );
        click(&mut setup, "Clear");
        assert!(setup.spool_search[&1].query.is_empty());
        let nearest = spool_label(setup.spool_search[&1].results[0]);
        assert!(frame(&mut setup, vec![]).contains_key(&nearest));
        assert_eq!(setup.spool(1), Some(spool));
        frame(&mut setup, vec![Event::Text("blue".into())]);
        frame(
            &mut setup,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(setup.spool_search.is_empty());
        assert_eq!(setup.spool(1), Some(spool));

        click(&mut setup, "Ink (model color)");
        assert!(setup.spool_search[&2].query.is_empty());
        frame(&mut setup, vec![Event::Text("red".into())]);
        assert!(!setup.set_session(first.path()));
        assert_eq!(setup.spool_search[&2].query, "red");
        setup.set_session(second.path());
        frame(&mut setup, vec![]);
        assert!(setup.spool_search.is_empty());
        assert_eq!(setup.spool(1), None);
        setup.set_session(first.path());
        assert_eq!(setup.spool(1), Some(spool));
        assert_eq!(setup.choices.filaments[&2], u32::MAX);

        click(&mut setup, "Ink (model color)");
        click(&mut setup, "Use the model's own color");
        let saved: Choices = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.filaments, BTreeMap::from([(1, spool.id)]));

        click(&mut setup, &spool.label());
        click(&mut setup, "Use the model's own color");
        assert_eq!(setup.spool(1), None);
        assert!(setup.spool_search.is_empty());
    }

    #[test]
    fn shared_slicer_round_trips_through_app_config() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("slicer.json");
        let shared = Shared {
            slicer: Some(PathBuf::from("/opt/orca-slicer")),
        };
        save_shared(&path, &shared).unwrap();
        assert_eq!(load_shared(&path).slicer, shared.slicer);
    }

    #[test]
    fn missing_and_non_executable_picks_are_rejected() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("nothing-here");
        assert!(validate_slicer(&missing).is_err());

        let plain = folder.path().join("notes.txt");
        std::fs::write(&plain, b"not a program").unwrap();
        #[cfg(unix)]
        assert!(validate_slicer(&plain).is_err());
    }

    #[test]
    fn an_executable_pick_is_accepted() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("orca-slicer");
        std::fs::write(&program, b"#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert!(validate_slicer(&program).is_ok());
        assert_eq!(application_label(&program), "orca-slicer");
    }
}
