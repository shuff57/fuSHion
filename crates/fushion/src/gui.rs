//! The desktop app: eframe + wgpu.
//!
//! Layout: Design (left), 3D viewer with build steps (centre), Report and
//! export (right), status line (bottom). Claude turns run on worker threads;
//! the session folder is polled so builds written by another process (the MCP
//! server driven by Claude Code) show up live.

mod assembly_checklist;
mod clip;
mod design;
mod edit;
mod filaments;
mod intake;
mod plain;
mod gpu;
mod kit_review;
mod leaf_sprout;
mod print_setup;
mod report;
mod viewer;
mod worker;

use anyhow::{Result, anyhow};
use egui::{Color32, RichText};
use sf_agent::Session;
use sf_core::{ColorId, Model, Placement, Rot};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use viewer::{Camera, Preset};
use worker::{Backend, Resources, Worker};

/// The one accent colour.
pub const ACCENT: Color32 = Color32::from_rgb(232, 163, 61);
const ERROR: Color32 = Color32::from_rgb(235, 110, 100);
const OK: Color32 = Color32::from_rgb(120, 200, 140);

/// The desktop rail's outer width and its inset, shared by the Design panel and
/// the kit workspace, so the divider sits at the same x on all four tabs.
pub(super) const RAIL_WIDTH: f32 = 320.0;
pub(super) const RAIL_MARGIN: i8 = 12;

/// Options for `fushion gui`.
#[derive(Default)]
pub struct GuiOptions {
    pub session: Option<PathBuf>,
    /// Render a few frames, save a screenshot here, and exit.
    pub screenshot: Option<PathBuf>,
}

pub fn run_with(opts: GuiOptions) -> Result<()> {
    let res = Resources::load();
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("fuSHion")
            .with_app_id("fushion")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            .with_drag_and_drop(true),
        renderer: eframe::Renderer::Wgpu,
        multisampling: gpu::MSAA as u16,
        depth_buffer: 32,
        ..Default::default()
    };
    eframe::run_native(
        "fushion",
        native,
        Box::new(move |cc| {
            let Some(rs) = cc.wgpu_render_state.as_ref() else {
                return Err("the wgpu renderer is not available".into());
            };
            gpu::install(rs);
            let srgb = rs.target_format.is_srgb();
            cc.egui_ctx
                .data_mut(|d| d.insert_temp(egui::Id::unique("fushion_srgb_target"), srgb));
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(App::new(&cc.egui_ctx, res, opts)))
        }),
    )
    .map_err(|e| anyhow!("{e}"))
}

fn apply_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(27, 29, 33);
    v.window_fill = Color32::from_rgb(32, 34, 39);
    v.extreme_bg_color = Color32::from_rgb(19, 20, 23);
    v.faint_bg_color = Color32::from_rgb(33, 35, 40);
    // Selected toggles and chips are a neutral fill with amber text, so solid
    // amber stays the mark of the one main button.
    v.selection.bg_fill = Color32::from_rgb(64, 69, 80);
    v.selection.stroke.color = ACCENT;
    // Links in a plain link blue: amber is only the main button.
    v.hyperlink_color = Color32::from_gray(205);
    v.widgets.noninteractive.bg_stroke.color = Color32::from_rgb(44, 47, 53);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(42, 45, 51);
    v.widgets.inactive.bg_fill = Color32::from_rgb(42, 45, 51);
    // Controls show their edge (checkboxes, radios, fields, buttons): 3:1 or
    // better against the panels.
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_gray(112));
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(54, 58, 66);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(62, 66, 75);
    v.slider_trailing_fill = true;
    // Secondary text at 5:1 or better on the panels.
    v.weak_text_color = Some(Color32::from_gray(156));
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        // Desktop-size click targets everywhere (buttons, toggles, disclosures).
        s.spacing.interact_size.y = 32.0;
        // Scrollbars always drawn where a list scrolls, so a cut-off list reads as scrollable.
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        // Readable text: help lines at least 12 px, body and buttons 14 px.
        use egui::{FontFamily, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
    });
}

#[derive(Clone, Debug, PartialEq)]
enum ChatKind {
    User,
    Claude,
    Progress,
    Error,
}

#[derive(Clone, Debug)]
struct ChatLine {
    kind: ChatKind,
    text: String,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Tool {
    Select,
    Add,
}

struct Shot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<Mutex<Option<Result<(), String>>>>,
}

pub struct App {
    res: Resources,
    session: Option<Session>,
    status: Option<(String, bool)>,
    worker: Worker,
    leaf_sprout: leaf_sprout::LeafSprout,
    filaments: filaments::Filaments,

    // Viewer.
    cam: Camera,
    fit_pending: bool,
    scene: Arc<gpu::Scene>,
    scene_dirty: bool,
    generation: u64,
    edges: bool,
    vis: viewer::Visibility,
    viewer_aspect: f32,

    // Steps.
    step_mode: bool,
    step: usize,
    playing: bool,
    last_tick: f64,

    // Editing.
    selected: Option<usize>,
    undo: Vec<Model>,
    tool: Tool,
    add_part: &'static str,
    add_color: ColorId,
    add_rot: Rot,
    ghost: Option<Placement>,

    // Design.
    source_tex: Option<egui::TextureHandle>,
    leaf_sprout_source: bool,
    preview_tex: Option<egui::TextureHandle>,
    preview_mtime: Option<SystemTime>,
    show_preview: bool,
    preview_only: bool,
    brickifying: bool,
    budget: u32,
    /// Figure height for designs drawn in Blender, mm. Kept per session in `height.txt`.
    height_mm: u32,
    /// Build for 3D printing (merged printed bricks and designed details) rather than from
    /// real LEGO parts. Kept per session in `print.txt`.
    print_mode: bool,
    /// Printed bricks follow the true curved surface. Kept per session in `curves.txt`.
    curves: bool,
    backend: Backend,
    api_status: Result<(), String>,
    cc_status: Option<bool>,
    /// Whether the `codex` CLI is on PATH (None while checking).
    codex_status: Option<bool>,
    effort: String,
    chat: Vec<ChatLine>,
    input: String,
    busy: Option<(Backend, f64)>,
    key_input: String,
    key_saved: bool,
    /// Why the pasted key was not saved (it stays in the field, masked).
    key_error: Option<String>,
    key_show: bool,
    /// Why the last dropped or pasted picture could not be used, shown under the
    /// drop area; `picture_link` offers to open a pasted web link.
    picture_error: Option<String>,
    picture_link: Option<String>,
    picture_words: Option<String>,
    /// How the last designer job ended, in plain words (shown under the build button).
    job_end: Option<plain::Plain>,
    /// The export: progress (done, total) of the print files, when it started, where to.
    export_progress: Arc<(std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize)>,
    export_started: f64,
    export_dir: Option<PathBuf>,
    /// How the last export ended: the folder and file count, or a plain error.
    export_end: Option<Result<(PathBuf, usize), plain::Plain>>,
    /// A session to open on the next frame (the report's "Last build" link).
    pending_open: Option<PathBuf>,
    /// Opened the last session at startup (no session named on the command line).
    resumed: bool,
    /// A picture being downloaded from a pasted link.
    download: Option<std::sync::mpsc::Receiver<Result<Vec<u8>, String>>>,

    /// Pictures of the model's printed parts, by (part id, colour), for the report panel.
    thumbs: std::collections::HashMap<(String, sf_core::ColorId), egui::TextureHandle>,
    /// The model file the pictures were made from.
    thumbs_for: Option<SystemTime>,

    // Sync.
    model_mtime: Option<SystemTime>,
    source_mtime: Option<SystemTime>,
    last_poll: f64,

    exported: Vec<PathBuf>,
    export_review: Option<egui::TextureHandle>,
    /// The report column scrolls past its bottom edge (last frame), and a requested scroll.
    report_more: bool,
    report_scroll_to: Option<f32>,
    /// Last frame's report scroll position and visible height.
    report_offset: f32,
    report_view_h: f32,
    /// A running export (custom parts make it take a few seconds).
    export_task: Option<ExportSlot>,
    shot: Option<Shot>,
    /// Screenshot mode: simulate a click at this point (logical px).
    debug_click: Option<egui::Pos2>,
    /// Capture hooks: a file to treat as dropped on the first frame, and the drop cue.
    debug_drop: Option<PathBuf>,
    debug_hover: bool,
    /// Screenshot mode: open the settings window.
    settings_open: bool,
    /// "Set up a designer…": the focused designer dialog.
    designer_open: bool,
    /// The user picked a designer themselves (shown selected even before it is ready).
    backend_chosen: bool,
}

/// Where a background export leaves its result.
type ExportSlot = Arc<Mutex<Option<Result<Vec<PathBuf>, String>>>>;

/// Session file holding the build mode: `1` for 3D printing, `0` for real LEGO parts.
const PRINT_FILE: &str = "print.txt";

/// The session's build mode (printing when the file is missing).
fn read_print_mode(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join(PRINT_FILE)).map_or(true, |t| t.trim() != "0")
}

/// Whether printed bricks follow curves in this session (off when the file is missing).
fn read_curves(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("curves.txt")).is_ok_and(|t| t.trim() == "1")
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Session folders, most recently modified first.
fn recent_sessions() -> Vec<(PathBuf, SystemTime)> {
    let Ok(rd) = std::fs::read_dir(sf_agent::session::default_sessions_dir()) else {
        return Vec::new();
    };
    let mut v: Vec<(PathBuf, SystemTime)> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let p = e.path();
            let t = ["model.json", "source.png", "spec.json"]
                .iter()
                .filter_map(|f| mtime(&p.join(f)))
                .max()
                .or_else(|| mtime(&p))
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (p, t)
        })
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.1));
    v
}

/// Where the model was last exported (written when an export finishes).
const EXPORTED_FILE: &str = "exported.txt";

/// The picture's file name, kept in the session to name unbuilt work.
const PICTURE_NAME_FILE: &str = "picture-name.txt";

/// The folder a "choose a folder" dialog returns. `FUSHION_SHOT_SAVE_DIR` stands in
/// for the system dialog in captures.
pub(crate) fn pick_folder_dialog() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("FUSHION_SHOT_SAVE_DIR") {
        return Some(PathBuf::from(d));
    }
    rfd::FileDialog::new().pick_folder()
}

/// The file a save dialog returns (`name` is the suggested file name).
/// `FUSHION_SHOT_SAVE_DIR` stands in for the system dialog in captures.
pub(crate) fn save_file_dialog(dialog: rfd::FileDialog, name: &str) -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("FUSHION_SHOT_SAVE_DIR") {
        return Some(PathBuf::from(d).join(name));
    }
    dialog.set_file_name(name).save_file()
}

/// A label with a drawn check mark before it (the font has no check glyph).
pub(crate) fn done_label(ui: &mut egui::Ui, text: RichText) -> egui::Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        let s = egui::Stroke::new(2.0, OK);
        let p = |x: f32, y: f32| rect.min + egui::vec2(x, y);
        ui.painter().line_segment([p(3.0, 8.5), p(6.5, 12.0)], s);
        ui.painter().line_segment([p(6.5, 12.0), p(13.0, 4.0)], s);
        ui.add(egui::Label::new(text).wrap())
    })
    .inner
}

/// A small down chevron at the right of a menu button: it opens a list.
fn menu_chevron(ui: &egui::Ui, rect: egui::Rect) {
    let c = egui::pos2(rect.right() - 14.0, rect.center().y + 1.0);
    let s = egui::Stroke::new(1.5, Color32::from_gray(190));
    ui.painter().line_segment([c + egui::vec2(-4.0, -2.5), c + egui::vec2(0.0, 1.5)], s);
    ui.painter().line_segment([c + egui::vec2(0.0, 1.5), c + egui::vec2(4.0, -2.5)], s);
}

fn new_session_dir() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let base = sf_agent::session::default_sessions_dir();
    let mut dir = base.join(format!("s{stamp}"));
    let mut n = 1;
    while dir.exists() {
        dir = base.join(format!("s{stamp}-{n}"));
        n += 1;
    }
    dir
}

/// A folder as people say it: `~/Documents/Owl` rather than the full home path.
pub(crate) fn short_path(p: &Path) -> String {
    match std::env::var_os("HOME").map(PathBuf::from).and_then(|h| p.strip_prefix(&h).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => p.display().to_string(),
    }
}

/// How many parts the model saved in `dir` has.
fn model_parts(dir: &Path) -> Option<usize> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("model.json")).ok()?).ok()?;
    v["placements"].as_array().map(Vec::len)
}

/// The most recent other session with a built model: its folder, title and age.
fn last_built(except: Option<&Path>) -> Option<(PathBuf, String, String)> {
    recent_sessions().into_iter().find_map(|(p, t)| {
        if Some(p.as_path()) == except {
            return None;
        }
        let title = std::fs::read_to_string(p.join("model.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["title"].as_str().map(String::from))
            .filter(|t| !t.is_empty())?;
        Some((p, title, ago(t)))
    })
}

fn ago(t: SystemTime) -> String {
    let s = SystemTime::now()
        .duration_since(t)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    match s {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", s / 60),
        3600..86400 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86400),
    }
}

impl App {
    fn new(ctx: &egui::Context, res: Resources, opts: GuiOptions) -> Self {
        let worker = Worker::new();
        worker.probe_claude_code(ctx.clone());
        let mut app = Self {
            res,
            session: None,
            status: None,
            worker,
            leaf_sprout: leaf_sprout::LeafSprout::default(),
            filaments: filaments::Filaments::default(),
            cam: Camera::default(),
            fit_pending: true,
            scene: Arc::new(gpu::Scene {
                generation: 0,
                palette: sf_core::Palette::builtin(),
                batches: Vec::new(),
                lines: Vec::new(),
                overlay_lines: Vec::new(),
                edges: true,
            }),
            scene_dirty: true,
            generation: 1,
            edges: true,
            vis: viewer::Visibility {
                visible: Vec::new(),
                flags: Vec::new(),
            },
            viewer_aspect: 1.5,
            step_mode: false,
            step: 0,
            playing: false,
            last_tick: 0.0,
            selected: None,
            undo: Vec::new(),
            tool: Tool::Select,
            add_part: "3001",
            add_color: 4,
            add_rot: Rot(0),
            ghost: None,
            source_tex: None,
            leaf_sprout_source: false,
            preview_tex: None,
            preview_mtime: None,
            show_preview: false,
            preview_only: false,
            brickifying: false,
            budget: sf_engine::DEFAULT_BUDGET,
            height_mm: sf_agent::session::DEFAULT_HEIGHT_MM,
            print_mode: true,
            curves: false,
            backend: Backend::Api,
            api_status: Ok(()),
            cc_status: None,
            codex_status: None,
            effort: "high".into(),
            chat: Vec::new(),
            input: String::new(),
            busy: None,
            key_input: String::new(),
            key_saved: false,
            key_error: None,
            key_show: false,
            picture_error: None,
            picture_link: None,
            picture_words: None,
            download: None,
            job_end: None,
            export_progress: Arc::new((std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0))),
            export_started: 0.0,
            export_dir: None,
            export_end: None,
            resumed: false,
            pending_open: None,
            thumbs: Default::default(),
            thumbs_for: None,
            model_mtime: None,
            source_mtime: None,
            last_poll: 0.0,
            exported: Vec::new(),
            export_review: None,
            report_more: false,
            report_scroll_to: None,
            report_offset: 0.0,
            report_view_h: 0.0,
            export_task: None,
            debug_click: None,
            debug_drop: None,
            debug_hover: false,
            settings_open: false,
            designer_open: false,
            backend_chosen: false,
            shot: opts.screenshot.map(|path| Shot {
                path,
                frames: 0,
                requested: false,
                done: Arc::new(Mutex::new(None)),
            }),
        };
        app.refresh_api_status();
        if app.api_status.is_err() {
            app.backend = Backend::ClaudeCode;
        }
        // No session named: pick up the last one where it was left.
        app.resumed = opts.session.is_none();
        let dir = opts
            .session
            .or_else(|| recent_sessions().into_iter().next().map(|(p, _)| p))
            .unwrap_or_else(new_session_dir);
        app.open_session(ctx, &dir);
        if std::mem::take(&mut app.resumed) && let Some(s) = &app.session {
            let msg = match (&s.model, &s.image) {
                (Some(m), _) => format!("Picked up where you left off: {}", m.title),
                (None, Some(_)) => "Picked up where you left off: your picture isn't built yet".to_string(),
                (None, None) => "Opened a new session".to_string(),
            };
            app.set_status(msg, false);
        }
        app.apply_debug_env();
        app
    }

    /// Hidden knobs for screenshots: `FUSHION_SHOT_STEP` (1-based),
    /// `FUSHION_SHOT_SELECT` (placement index), `FUSHION_SHOT_VIEW`.
    fn apply_debug_env(&mut self) {
        if let Some(k) = std::env::var("FUSHION_SHOT_STEP")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
        {
            self.step_mode = true;
            self.step = k.saturating_sub(1);
        }
        if let Some(i) = std::env::var("FUSHION_SHOT_SELECT")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
        {
            self.selected = Some(i);
        }
        if let Ok(v) = std::env::var("FUSHION_SHOT_VIEW")
            && let Some(p) = Preset::ALL
                .iter()
                .find(|p| p.label().eq_ignore_ascii_case(&v))
        {
            self.cam.set_preset(*p);
        }
        if let Ok(v) = std::env::var("FUSHION_SHOT_CLICK")
            && let Some((x, y)) = v.split_once(',')
            && let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>())
        {
            self.debug_click = Some(egui::pos2(x, y));
        }
        if std::env::var("FUSHION_SHOT_ADD").is_ok() {
            self.tool = Tool::Add;
        }
        if std::env::var("FUSHION_SHOT_FILAMENTS").is_ok() {
            self.filaments.picker_open = true;
        }
        if std::env::var("FUSHION_SHOT_SETTINGS").is_ok() {
            self.settings_open = true;
        }
        // `FUSHION_SHOT_DROP` (a path): delivered like a file dropped on the window.
        // `FUSHION_SHOT_HOVER`: the cue shown while a file is dragged over the window.
        self.debug_drop = std::env::var_os("FUSHION_SHOT_DROP").map(PathBuf::from);
        self.debug_hover = std::env::var_os("FUSHION_SHOT_HOVER").is_some();
        self.clamp_state();
    }

    fn set_status(&mut self, msg: impl Into<String>, error: bool) {
        self.status = Some((msg.into(), error));
    }

    fn refresh_api_status(&mut self) {
        self.api_status = sf_agent::claude_api::ClaudeConfig::from_env()
            .map(|_| ())
            .map_err(|_| "No Anthropic API key yet.".to_string());
    }

    fn model(&self) -> Option<&Model> {
        self.session.as_ref().and_then(|s| s.model.as_ref())
    }

    fn open_session(&mut self, ctx: &egui::Context, dir: &Path) {
        if self.busy.is_some() {
            self.set_status("Wait for Claude to finish before switching sessions", true);
            return;
        }
        match self.res.open(dir) {
            Ok(s) => {
                self.budget = s.budget.unwrap_or(sf_engine::DEFAULT_BUDGET);
                self.height_mm = s.height_mm;
                self.print_mode = read_print_mode(&s.dir);
                self.curves = read_curves(&s.dir);
                self.chat = worker::transcript_from_conversation(&s)
                    .into_iter()
                    .map(|(u, t)| ChatLine {
                        kind: if u { ChatKind::User } else { ChatKind::Claude },
                        text: t,
                    })
                    .collect();
                self.model_mtime = mtime(&s.dir.join("model.json"));
                self.source_mtime = mtime(&s.source_png_path());
                self.session = Some(s);
                self.preview_mtime = None;
                self.preview_tex = None;
                self.show_preview = false;
                self.load_preview_texture(ctx);
                self.selected = None;
                self.undo.clear();
                self.exported.clear();
                self.export_review = None;
                self.export_end = None;
                self.job_end = None;
                self.step_mode = false;
                self.step = 0;
                self.playing = false;
                self.fit_pending = true;
                self.scene_dirty = true;
                let name = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let _ = name;
                let title = self
                    .session
                    .as_ref()
                    .and_then(|s| s.model.as_ref())
                    .map(|m| m.title.clone())
                    .filter(|t| !t.is_empty());
                let text = match title {
                    Some(t) => format!("Opened {t}"),
                    None => "Opened a new session".to_string(),
                };
                self.source_uploaded(ctx, text);
            }
            Err(e) => self.set_status(format!("Could not open {}: {e:#}", dir.display()), true),
        }
    }

    fn load_preview_texture(&mut self, ctx: &egui::Context) {
        let Some(session) = &self.session else { return };
        let path = session.preview_png_path();
        let modified = mtime(&path);
        if modified == self.preview_mtime {
            return;
        }
        self.preview_mtime = modified;
        if self.preview_only && self.busy.is_some() && modified.is_some() {
            self.show_preview = true;
        }
        self.preview_tex = image::open(path).ok().map(|img| {
            let img = img.into_rgba8();
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize], img.as_raw(),
            );
            ctx.load_texture("design preview", color, egui::TextureOptions::LINEAR)
        });
    }

    fn preview_window(&mut self, ctx: &egui::Context) {
        let Some(texture) = &self.preview_tex else { return };
        let mut build = false;
        let mut open = self.show_preview;
        egui::Window::new("Shape preview")
            .open(&mut open)
            .default_width(650.0)
            .show(ctx, |ui| {
                let fit = (ui.available_width() / texture.size_vec2().x).min(1.0);
                ui.image((texture.id(), texture.size_vec2() * fit));
                if self.brickifying {
                    ui.spinner();
                }
                build = ui.add_enabled(
                    !self.brickifying && self.busy.is_none(),
                    egui::Button::new("Build printable bricks"),
                ).clicked();
                ui.label("Printed details and attachments appear in the assembly.");
            });
        self.show_preview = open && !build;
        if build && let Err(error) = self.session_budget_sync() {
            self.set_status(error, true);
            return;
        }
        if build && let Some(s) = &self.session {
            self.worker.brickify(s.dir.clone(), self.res.clone(), ctx.clone());
            self.brickifying = true;
            self.set_status("Building printable bricks…", false);
        }
    }

    fn load_source_texture(&mut self, ctx: &egui::Context) {
        self.export_review = None;
        let source = self.session.as_ref().and_then(|s| s.image.as_ref());
        // `FUSHION_NO_REFERENCE_MATCH` designs the saved pictures from scratch like any other
        // (to compare a fresh build with the saved one).
        self.leaf_sprout_source = std::env::var_os("FUSHION_NO_REFERENCE_MATCH").is_none()
            && source.is_some_and(crate::leaf_sprout::matches_reference);
        self.source_tex = source.map(|img| {
            let (w, h) = img.dimensions();
            let f = (512.0 / w.max(h) as f32).min(1.0);
            let small = if f < 1.0 {
                image::imageops::resize(
                    img,
                    ((w as f32 * f) as u32).max(1),
                    ((h as f32 * f) as u32).max(1),
                    image::imageops::FilterType::Triangle,
                )
            } else {
                img.clone()
            };
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [small.width() as usize, small.height() as usize],
                small.as_raw(),
            );
            ctx.load_texture("source", ci, egui::TextureOptions::LINEAR)
        });
    }

    fn set_image(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(s) = &mut self.session else { return };
        match intake::load_picture(path)
            .and_then(|img| s.set_image_rgba(img).map_err(|e| format!("{e:#}")))
        {
            Ok(()) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                // The picture names the work until the designer gives it a title.
                if let Some(s) = &self.session
                    && let Some(stem) = path.file_stem().map(|n| n.to_string_lossy().into_owned())
                {
                    let mut name = stem.replace(['_', '-'], " ");
                    if let Some(c) = name.get(0..1) {
                        name = c.to_uppercase() + &name[1..];
                    }
                    let _ = std::fs::write(s.dir.join(PICTURE_NAME_FILE), name);
                }
                let pdf = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
                let msg = match intake::pdf_pages(path).filter(|_| pdf) {
                    Some(n) if n > 1 => format!("Opened page 1 of {name} ({n} pages)"),
                    Some(_) => format!("Opened {name} (its page as a picture)"),
                    None => format!("Opened {name}"),
                };
                self.source_uploaded(ctx, msg);
            }
            Err(msg) => self.picture_failed(msg.into()),
        }
    }

    /// Fetch the picture behind a pasted link in the background.
    fn download_picture(&mut self, ctx: &egui::Context, url: String) {
        let url = if url.starts_with("www.") { format!("https://{url}") } else { url };
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let got = reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .and_then(|c| c.get(&url).send())
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.bytes())
                .map(|b| b.to_vec())
                .map_err(|e| match e.status() {
                    Some(s) => format!(
                        "The link answered “{s}”, so there is no picture to download. Save the \
                         picture from the browser and drop it here."
                    ),
                    None => "Couldn't reach that link. Check the address, or save the picture \
                             from the browser and drop it here."
                        .to_string(),
                });
            let _ = tx.send(got);
            ctx.request_repaint();
        });
        self.download = Some(rx);
        self.picture_error = None;
        self.set_status("Downloading the picture…", false);
    }

    fn poll_download(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.download else { return };
        let Ok(got) = rx.try_recv() else { return };
        self.download = None;
        let link = self.picture_link.clone();
        let Some(s) = &mut self.session else { return };
        match got
            .and_then(|b| intake::decode_picture_bytes(&b))
            .and_then(|img| s.set_image_rgba(img).map_err(|e| format!("{e:#}")))
        {
            Ok(()) => self.source_uploaded(ctx, "Picture downloaded from the link"),
            Err(msg) => {
                self.set_status("", false);
                self.picture_failed(clip::NotPicture { message: msg, link, words: None });
            }
        }
    }

    /// A dropped or pasted picture could not be used: say why under the drop area
    /// (and in the status bar on the kit screens, which have no drop area).
    fn picture_failed(&mut self, e: clip::NotPicture) {
        if self.leaf_sprout.open {
            self.set_status(e.message.clone(), true);
        }
        self.picture_error = Some(e.message);
        self.picture_link = e.link;
        self.picture_words = e.words;
    }

    /// Open the file chooser for a picture (the Open picture… button and Ctrl+O).
    fn choose_picture(&mut self, ctx: &egui::Context) {
        let exts: Vec<&str> = intake::PICTURE_EXTS.iter().chain(intake::CONVERTED_EXTS).copied().collect();
        if let Some(p) = rfd::FileDialog::new()
            .add_filter(format!("Pictures ({})", intake::PICTURE_KINDS), &exts)
            .pick_file()
        {
            self.set_image(ctx, &p);
        }
    }

    /// Is a file being dragged over the window (or the capture hook says so)?
    fn drop_hover(&self, ctx: &egui::Context) -> bool {
        self.debug_hover || ctx.input(|i| !i.raw.hovered_files.is_empty())
    }

    /// Is a dialog open over the window? Esc then closes the dialog, not a tool.
    fn dialog_open(&self) -> bool {
        self.settings_open || self.designer_open || self.export_review.is_some() || self.filaments.picker_open
    }

    /// Ctrl+N: the current work is already saved in its session folder; start a new one.
    fn new_session(&mut self, ctx: &egui::Context) {
        let title = self.model().map(|m| m.title.clone()).filter(|t| !t.is_empty());
        self.open_session(ctx, &new_session_dir());
        if let Some(t) = title {
            self.set_status(format!("New session. {t} is saved: File › Recent."), false);
        }
    }

    /// Use the picture on the clipboard as the source image.
    fn paste_image(&mut self, ctx: &egui::Context) {
        let Some(s) = &mut self.session else { return };
        match clip::read_image().and_then(|img| {
            s.set_image_rgba(img).map_err(|e| clip::NotPicture::from(format!("{e:#}")))
        }) {
            Ok(()) => {
                if let Some(s) = &self.session {
                    let _ = std::fs::remove_file(s.dir.join(PICTURE_NAME_FILE));
                }
                self.source_uploaded(ctx, "Picture pasted from the clipboard");
            }
            // A link straight to a picture file is fetched at once.
            Err(e) if e.link.as_deref().is_some_and(intake::is_picture_link) => {
                let url = e.link.clone().unwrap_or_default();
                self.picture_link = e.link;
                self.picture_words = None;
                self.download_picture(ctx, url);
            }
            Err(e) => self.picture_failed(e),
        }
    }

    fn source_uploaded(&mut self, ctx: &egui::Context, status: impl Into<String>) {
        self.picture_error = None;
        self.picture_link = None;
        self.picture_words = None;
        self.source_mtime = self.session.as_ref().and_then(|s| mtime(&s.source_png_path()));
        self.load_source_texture(ctx);
        if self.leaf_sprout_source {
            self.show_preview = false;
            self.leaf_sprout.open_reference(ctx, &self.worker);
            self.set_status("Matched the Leaf Sprout print kit", false);
        } else {
            self.leaf_sprout.open = false;
            self.set_status(status, false);
        }
    }

    /// Keep step and selection in range after the model changed.
    fn clamp_state(&mut self) {
        self.export_review = None;
        let (n, steps) = self
            .model()
            .map(|m| (m.placements.len(), m.steps.len()))
            .unwrap_or((0, 0));
        if self.selected.is_some_and(|i| i >= n) {
            self.selected = None;
        }
        if steps == 0 {
            self.step_mode = false;
            self.step = 0;
        } else {
            self.step = self.step.min(steps - 1);
        }
        self.scene_dirty = true;
    }

    /// Check the session folder for changes written by another process.
    fn poll_files(&mut self, ctx: &egui::Context, now: f64, force: bool) {
        if !force && now - self.last_poll < 0.5 {
            return;
        }
        self.last_poll = now;
        self.load_preview_texture(ctx);
        let Some(s) = &mut self.session else { return };
        let m = mtime(&s.dir.join("model.json"));
        let src = mtime(&s.source_png_path());
        if m == self.model_mtime && src == self.source_mtime {
            return;
        }
        let before = s.model.as_ref().map(|m| m.placements.len());
        if let Err(e) = s.reload() {
            self.status = Some((format!("Reload failed: {e:#}"), true));
            return;
        }
        let model_changed = m != self.model_mtime;
        let src_changed = src != self.source_mtime;
        self.model_mtime = m;
        self.source_mtime = src;
        if src_changed {
            self.load_source_texture(ctx);
        }
        if model_changed {
            let after = self.model().map(|m| m.placements.len());
            self.undo.clear();
            self.fit_pending = before.is_none() || self.busy.is_some();
            self.clamp_state();
            if let Some(n) = after {
                if self.busy.is_some() {
                    self.chat.push(ChatLine {
                        kind: ChatKind::Progress,
                        text: format!("Model updated · {n} parts"),
                    });
                }
                self.set_status(format!("Loaded new build: {n} parts"), false);
            }
        }
    }

    fn handle_worker(&mut self, ctx: &egui::Context, now: f64) {
        while let Ok(msg) = self.worker.rx.try_recv() {
            match msg {
                worker::Msg::CodexAvailable(ok) => {
                    self.codex_status = Some(ok);
                    self.pick_working_designer();
                }
                worker::Msg::ClaudeCodeAvailable(ok) => {
                    self.cc_status = Some(ok);
                    self.pick_working_designer();
                }
                worker::Msg::Event(e) => {
                    use sf_agent::claude_api::Event;
                    match e {
                        Event::Text(t) => self.chat.push(ChatLine {
                            kind: ChatKind::Claude,
                            text: t,
                        }),
                        Event::Building(t) => self.chat.push(ChatLine {
                            kind: ChatKind::Progress,
                            text: format!("Building “{t}”…"),
                        }),
                        Event::Built(r) => {
                            let first = r.lines().next().unwrap_or_default().to_string();
                            self.chat.push(ChatLine {
                                kind: ChatKind::Progress,
                                text: format!("Built: {first}"),
                            });
                            self.poll_files(ctx, now, true);
                        }
                        Event::BuildFailed(e) => self.chat.push(ChatLine {
                            kind: ChatKind::Error,
                            text: format!("Build failed: {e}"),
                        }),
                        Event::Done => {}
                    }
                }
                worker::Msg::Brickified(dir, result) => {
                    self.brickifying = false;
                    if self.session.as_ref().is_some_and(|s| s.dir == dir) {
                        self.poll_files(ctx, now, true);
                        match result {
                            Ok(()) => self.set_status("Printable brick assembly ready to export", false),
                            Err(error) => self.set_status(error, true),
                        }
                    }
                }
                worker::Msg::LeafSproutKitBuilt(result) => self.leaf_sprout.finish(result, now),
                worker::Msg::Finished(r) => {
                    let backend = self.busy.map(|b| b.0);
                    let took = self.busy.map(|b| (now - b.1).max(0.0) as u64);
                    self.load_preview_texture(ctx);
                    self.busy = None;
                    match r {
                        Ok(text) => {
                            // The API backend already streamed its text.
                            if matches!(backend, Some(Backend::ClaudeCode | Backend::Codex)) && !text.trim().is_empty() {
                                self.chat.push(ChatLine {
                                    kind: ChatKind::Claude,
                                    text,
                                });
                            }
                            // The finish, said plainly (with how long it took).
                            self.poll_files(ctx, now, true);
                            let built = self.model().map(|m| (m.title.clone(), m.placements.len()));
                            let t = took.map(|s| format!(" in {}:{:02}", s / 60, s % 60)).unwrap_or_default();
                            let msg = match built {
                                Some((title, n)) => format!("{} is built: {n} parts{t}. Next: export it.", if title.is_empty() { "The model".into() } else { title }),
                                None => format!("The designer finished{t}."),
                            };
                            self.chat.push(ChatLine { kind: ChatKind::Progress, text: msg.clone() });
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            let who = match backend {
                                Some(Backend::Api) => "The Claude API",
                                Some(Backend::Codex) => "Codex",
                                _ => "Claude Code",
                            };
                            let p = plain::designer_error(&e, who);
                            // The full sentence shows once, under the build button; the
                            // conversation and status bar get the short form.
                            self.chat.push(ChatLine {
                                kind: if p.calm || p.blocked { ChatKind::Progress } else { ChatKind::Error },
                                text: p.short.clone(),
                            });
                            self.set_status(p.short.clone(), !(p.calm || p.blocked));
                            self.job_end = Some(p);
                        }
                    }
                    self.poll_files(ctx, now, true);
                }
            }
        }
    }

    fn start_turn(&mut self, ctx: &egui::Context, prompt: String, fresh: bool, now: f64) {
        if self.brickifying {
            return;
        }
        if let Err(e) = self.session_budget_sync() {
            self.set_status(e, true);
            return;
        }
        let Some(s) = &self.session else { return };
        let shown = if prompt.trim().is_empty() {
            "Design from the picture".to_string()
        } else {
            prompt.clone()
        };
        self.chat.push(ChatLine {
            kind: ChatKind::User,
            text: shown,
        });
        let req = worker::TurnRequest {
            backend: self.backend,
            dir: s.dir.clone(),
            prompt: if self.preview_only {
                format!("{prompt}\nUse preview_model to save the design. Stop after the preview and any needed detail designs; wait for the user to build the bricks.")
            } else {
                prompt
            },
            fresh,
            preview_only: self.preview_only,
            effort: self.effort.clone(),
            resources: self.res.clone(),
        };
        self.busy = Some((self.backend, now));
        self.job_end = None;
        sf_agent::jobs::begin();
        self.selected = None;
        self.tool = Tool::Select;
        self.worker.start_turn(req, ctx.clone());
        self.set_status(format!("Working with {}…", self.backend.label()), false);
    }

    /// Save the print-mode choice into the session (`print.txt`, read into every build).
    fn session_print_sync(&mut self) -> Result<(), String> {
        let print = self.print_mode;
        let Some(s) = &mut self.session else {
            return Ok(());
        };
        s.set_print(print).map_err(|e| format!("Saving build mode: {e:#}"))
    }

    /// Save the smooth-curves choice into the session (`curves.txt`, read into every build).
    fn session_curves_sync(&mut self) -> Result<(), String> {
        let curves = self.curves;
        let Some(s) = &mut self.session else {
            return Ok(());
        };
        s.set_curves(curves).map_err(|e| format!("Saving smooth curves: {e:#}"))
    }

    /// Saves the part budget and the figure height to the session.
    fn session_budget_sync(&mut self) -> Result<(), String> {
        let (b, h) = (self.budget, self.height_mm);
        let Some(s) = &mut self.session else {
            return Ok(());
        };
        if s.height_mm != h {
            s.set_height(h).map_err(|e| format!("Saving height: {e:#}"))?;
        }
        if s.budget != Some(b) {
            s.set_budget(Some(b))
                .map_err(|e| format!("Saving budget: {e:#}"))?;
        }
        Ok(())
    }

    fn rebuild_scene(&mut self) {
        let vis = match self.model() {
            Some(m) => viewer::visibility(m, self.step_mode.then_some(self.step)),
            None => viewer::Visibility {
                visible: Vec::new(),
                flags: Vec::new(),
            },
        };
        self.vis = vis;
        self.generation += 1;
        let Some(s) = &self.session else { return };
        let ghost = if self.tool == Tool::Add {
            self.ghost.as_ref()
        } else {
            None
        };
        let inp = viewer::SceneInput {
            model: s.model.as_ref(),
            palette: &s.palette,
            meshes: &s.meshes,
            vis: &self.vis,
            selected: self.selected,
            ghost,
            accent: ACCENT,
            edges: self.edges,
        };
        self.scene = Arc::new(viewer::build_scene(self.generation, &inp));
        self.scene_dirty = false;
    }

    fn fit(&mut self) {
        let (lo, hi) = viewer::model_bounds(self.model());
        self.cam.fit(lo, hi, self.viewer_aspect);
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        shot.frames += 1;
        ctx.request_repaint();
        if !shot.requested && shot.frames >= 12 {
            shot.requested = true;
            let path = shot.path.clone();
            let done = shot.done.clone();
            let ctx2 = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |img| {
                    let [w, h] = img.size;
                    let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                    let r = image::RgbaImage::from_raw(w as u32, h as u32, bytes)
                        .ok_or_else(|| "bad screenshot buffer".to_string())
                        .and_then(|im| im.save(&path).map_err(|e| e.to_string()));
                    if let Ok(mut d) = done.lock() {
                        *d = Some(r);
                    }
                    ctx2.request_repaint();
                }),
            ));
        }
        let finished = shot.done.lock().ok().and_then(|d| d.clone());
        if let Some(r) = finished {
            match r {
                Ok(()) => eprintln!("screenshot saved: {}", shot.path.display()),
                Err(e) => eprintln!("screenshot failed: {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        egui::Panel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(22, 24, 27))
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Desktop-size targets for the app's own navigation.
                    ui.spacing_mut().interact_size.y = 32.0;
                    ui.label(RichText::new("fuSHion").strong().size(15.0).color(ACCENT));
                    ui.separator();
                    let mut open: Option<PathBuf> = None;
                    let mut choose = false;
                    let session_menu = ui.menu_button("File     ", |ui| {
                        if ui.add(egui::Button::new("New session").shortcut_text("Ctrl+N")).clicked() {
                            open = Some(new_session_dir());
                        }
                        if ui.add(egui::Button::new("Open picture…").shortcut_text("Ctrl+O")).clicked() {
                            choose = true;
                        }
                        if ui.button("Open folder…").clicked()
                            && let Some(d) = rfd::FileDialog::new()
                                .set_directory(sf_agent::session::default_sessions_dir())
                                .pick_folder()
                        {
                            open = Some(d);
                        }
                        let recent = recent_sessions();
                        if !recent.is_empty() {
                            ui.separator();
                            ui.label(RichText::new("Recent").small().weak());
                        }
                        let current = self.session.as_ref().map(|s| s.dir.clone());
                        for (p, t) in recent.into_iter().take(12) {
                            let name = p
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            let title = std::fs::read_to_string(p.join("model.json"))
                                .ok()
                                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                                .and_then(|v| v["title"].as_str().map(String::from))
                                .filter(|t| !t.is_empty());
                            let label = match title {
                                Some(title) => format!("{title}  ·  {name}  ·  {}", ago(t)),
                                None => format!("{name}  ·  {}", ago(t)),
                            };
                            let is_current = current.as_ref() == Some(&p);
                            if ui.selectable_label(is_current, label).clicked() {
                                open = Some(p);
                            }
                        }
                    });
                    menu_chevron(ui, session_menu.response.rect);
                    if let Some(d) = open {
                        self.open_session(&ctx, &d);
                    }
                    if choose {
                        self.choose_picture(&ctx);
                    }
                    let saved_menu = ui.menu_button("Saved models     ", |ui| {
                        if ui.button("Leaf Sprout").clicked() {
                            self.leaf_sprout.open_reference(&ctx, &self.worker);
                            ui.close();
                        }
                    });
                    menu_chevron(ui, saved_menu.response.rect);
                    if let Some(s) = &self.session {
                        let name = s
                            .dir
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let _ = name;
                        if !self.leaf_sprout.open {
                            let title = self.work_title();
                            ui.separator();
                            ui.label(RichText::new(title).strong().size(15.0));
                            // Unfinished work says so.
                            if s.model.is_none() && s.image.is_some() && self.busy.is_none() {
                                ui.label(RichText::new("· picture not built yet").weak());
                            }
                        }
                    }
                    // A kit's title, tabs and progress share this one bar, so every
                    // screen has the same frame.
                    if self.leaf_sprout.open {
                        ui.separator();
                        ui.label(RichText::new("Leaf Sprout").strong().size(15.0))
                            .on_hover_text("Print kit revision R05");
                        ui.add_space(4.0);
                        self.leaf_sprout.tabs(ui);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            self.job_chip(ui, now);
                            self.leaf_sprout.task_chip(ui);
                            self.leaf_sprout.progress_chip(ui);
                        });
                    } else {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            self.job_chip(ui, now);
                        });
                    }
                });
            });
    }

    /// A running design or export, seen from every screen: its state and time, and a
    /// click goes back to it. A design that ended badly while elsewhere "needs a look".
    fn job_chip(&mut self, ui: &mut egui::Ui, now: f64) {
        let text = if let Some((_, t0)) = self.busy {
            let secs = (now - t0).max(0.0);
            let s = secs as u64;
            Some(format!("{} · designing, step {} of 3 · {}:{:02}", self.work_title(), self.design_step(secs), s / 60, s % 60))
        } else if self.export_task.is_some() {
            let (d, t) = self.export_counts();
            Some(if t > 0 { format!("{} · exporting, {d} of {t} parts", self.work_title()) } else { format!("{} · exporting…", self.work_title()) })
        } else if self.leaf_sprout.open && self.job_end.as_ref().is_some_and(|e| !e.calm) {
            Some(format!("{} · needs a look", self.work_title()))
        } else {
            None
        };
        let Some(text) = text else { return };
        let running = self.busy.is_some() || self.export_task.is_some();
        let lead = if running { "      " } else { "" };
        let r = ui
            .add(egui::Button::new(RichText::new(format!("{lead}{text}      ")).color(Color32::from_gray(235))).min_size(egui::vec2(0.0, 32.0)))
            .on_hover_text("Go back to it");
        if running {
            let at = egui::Rect::from_center_size(egui::pos2(r.rect.left() + 16.0, r.rect.center().y), egui::vec2(14.0, 14.0));
            ui.put(at, egui::Spinner::new().size(14.0));
        }
        // A right chevron: the chip is a way back to the job.
        let c = egui::pos2(r.rect.right() - 14.0, r.rect.center().y);
        let st = egui::Stroke::new(1.5, Color32::from_gray(200));
        ui.painter().line_segment([c + egui::vec2(-2.5, -4.0), c + egui::vec2(1.5, 0.0)], st);
        ui.painter().line_segment([c + egui::vec2(1.5, 0.0), c + egui::vec2(-2.5, 4.0)], st);
        // Kept apart from the kit's own status beside it.
        if self.leaf_sprout.open {
            ui.separator();
        }
        if r.clicked() {
            self.leaf_sprout.open = false;
        }
    }

    /// The name to show for the open work: the model's title, else the picture's file
    /// name, else "Untitled".
    fn work_title(&self) -> String {
        let Some(s) = &self.session else { return "Untitled".into() };
        if let Some(t) = s.model.as_ref().map(|m| m.title.clone()).filter(|t| !t.is_empty()) {
            return t;
        }
        std::fs::read_to_string(s.dir.join(PICTURE_NAME_FILE))
            .ok()
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Untitled".into())
    }

    /// Which design step (1 to 3) a job `secs` old has reached, from what it wrote.
    fn design_step(&self, secs: f64) -> usize {
        let started = SystemTime::now() - std::time::Duration::from_secs_f64(secs);
        let newer = |f: &str| {
            self.session
                .as_ref()
                .and_then(|s| std::fs::metadata(s.dir.join(f)).and_then(|m| m.modified()).ok())
                .is_some_and(|t| t > started)
        };
        if newer("model.json") { 3 } else if newer("preview.png") { 2 } else { 1 }
    }

    /// Print files done and in all, for the running export.
    fn export_counts(&self) -> (usize, usize) {
        use std::sync::atomic::Ordering;
        (self.export_progress.0.load(Ordering::Relaxed), self.export_progress.1.load(Ordering::Relaxed))
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(22, 24, 27))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    match &self.status {
                        Some((t, true)) => {
                            ui.label(RichText::new(t).color(ERROR));
                        }
                        Some((t, false)) => {
                            ui.label(RichText::new(t).weak());
                        }
                        None => {
                            ui.label(RichText::new("Ready").weak());
                        }
                    }
                });
            });
    }
}

impl eframe::App for App {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.handle_worker(&ctx, now);
        self.poll_download(&ctx);
        if let Some(d) = self.pending_open.take() {
            self.open_session(&ctx, &d);
        }
        self.poll_files(&ctx, now, false);
        // Keep polling the session folder even when idle.
        ctx.request_repaint_after(std::time::Duration::from_millis(500));

        if std::env::var_os("FUSHION_DEBUG_INPUT").is_some() {
            ctx.input(|i| {
                for e in &i.raw.events {
                    if !matches!(e, egui::Event::PointerMoved(_)) {
                        eprintln!("input: {e:?} focused={}", i.raw.focused);
                    }
                }
            });
        }
        // Image dropped onto the window.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        let dropped = match self.debug_drop.take() {
            Some(p) if now > 1.0 => vec![p],
            keep => {
                self.debug_drop = keep;
                dropped
            }
        };
        if let Some(p) = dropped.first() {
            self.set_image(&ctx, p);
        }

        // Ctrl+V pastes a picture (unless a text box has the keyboard, where it pastes
        // text). egui turns Ctrl+V into a paste event, so look for that too.
        if !ctx.egui_wants_keyboard_input() && !self.dialog_open() {
            let pasted = ctx.input_mut(|i| {
                let ev = i.events.iter().any(|e| {
                    matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_))
                });
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::V) || ev
            });
            if pasted {
                self.paste_image(&ctx);
            }
        }
        // Standard keys: Ctrl+O opens a picture, Ctrl+N starts a new session,
        // Ctrl+, opens Settings, Esc closes the open dialog.
        if !self.dialog_open() {
            let (open, new, settings) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma),
                )
            });
            if open {
                self.choose_picture(&ctx);
            }
            if new && self.busy.is_none() {
                self.new_session(&ctx);
            }
            if settings {
                self.settings_open = true;
            }
        }
        // Esc stops a running design (its card says so) when no dialog is open.
        if !self.dialog_open()
            && self.busy.is_some()
            && !ctx.egui_wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            sf_agent::jobs::stop();
        }
        if self.dialog_open() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.settings_open = false;
            self.designer_open = false;
            self.export_review = None;
            self.filaments.picker_open = false;
        }

        self.handle_keys(&ctx);

        self.top_bar(ui);
        if self.leaf_sprout.open {
            if let Some(session) = &self.session {
                self.leaf_sprout.set_color_session(&session.dir);
            }
        }
        if self.leaf_sprout.open && !self.leaf_sprout.design_selected() {
            if ui.available_width() >= 580.0 {
                // The kit workspace uses the same rail width and inset as the
                // Design panel, so switching tabs does not move the divider.
                let mut rebuild = false;
                egui::Panel::left("workspace_rail")
                    .resizable(false)
                    .exact_size(RAIL_WIDTH)
                    .frame(
                        egui::Frame::new()
                            .fill(ui.visuals().panel_fill)
                            .inner_margin(egui::Margin::same(RAIL_MARGIN)),
                    )
                    .show(ui, |ui| rebuild = self.leaf_sprout.rail(ui));
                egui::CentralPanel::default()
                    .show(ui, |ui| self.leaf_sprout.preview_area(ui, &mut self.generation));
                if rebuild {
                    self.leaf_sprout.restart(&ctx, &self.worker);
                }
            } else {
                egui::CentralPanel::default().show(ui, |ui| {
                    self.leaf_sprout.show(ui, &self.worker, &mut self.generation);
                });
            }
        } else {
            self.status_bar(ui);
            egui::Panel::left("design")
                .resizable(true)
                .default_size(RAIL_WIDTH)
                .size_range(260.0..=480.0)
                .frame(
                    egui::Frame::new()
                        .fill(ui.visuals().panel_fill)
                        .inner_margin(egui::Margin::same(RAIL_MARGIN)),
                )
                .show(ui, |ui| self.design_panel(ui, now));
            let show_kit_preview = self.leaf_sprout.open && self.model().is_none();
            if !show_kit_preview {
                egui::Panel::right("report")
                    .resizable(true)
                    .default_size(300.0)
                    .size_range(250.0..=460.0)
                    .frame(
                        egui::Frame::new()
                            .fill(ui.visuals().panel_fill)
                            .inner_margin(egui::Margin::same(12)),
                    )
                    .show(ui, |ui| self.report_panel(ui));
            }
            if show_kit_preview {
                egui::CentralPanel::default().show(ui, |ui| {
                    self.leaf_sprout.design_preview(ui, &mut self.generation);
                });
            } else {
                egui::CentralPanel::no_frame().show(ui, |ui| self.centre(ui, now));
            }
            if self.show_preview {
                self.preview_window(&ctx);
            }
        }
        if self.filaments.picker_open {
            self.filaments.picker(&ctx);
        }

        // Drop hint.
        let hovering = self.drop_hover(&ctx);
        if hovering {
            let screen = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop"),
            ));
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(160));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Drop to open this picture",
                egui::FontId::proportional(22.0),
                Color32::WHITE,
            );
            painter.text(
                screen.center() + egui::vec2(0.0, 28.0),
                egui::Align2::CENTER_CENTER,
                intake::PICTURE_KINDS,
                egui::FontId::proportional(14.0),
                Color32::from_gray(200),
            );
        }

        self.handle_screenshot(&ctx);
    }
}
