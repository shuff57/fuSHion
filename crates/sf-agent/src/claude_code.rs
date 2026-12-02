//! The Claude Code backend: runs the user's own `claude` CLI (their
//! subscription) headless, with fushion's MCP server attached to the same
//! session directory. The MCP server writes every build into the session
//! directory, which the app picks up.

use crate::session::Session;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Is the `claude` CLI on PATH?
pub fn available() -> bool {
    Command::new("claude").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

fn write_mcp_config(session: &Session, fushion_exe: &Path) -> Result<PathBuf> {
    let cfg = json!({
        "mcpServers": {
            "fushion": {
                "command": fushion_exe,
                "args": ["mcp", "--session", session.dir],
            }
        }
    });
    let path = session.dir.join("mcp.json");
    std::fs::write(&path, serde_json::to_string_pretty(&cfg)?)?;
    Ok(path)
}

/// What the first prompt says about detail parts.
const DETAIL_HINT: &str = "Bricks alone can't make a petal, a flower, a leaf, an eye or a beak. For every feature like that, design a printed detail part with design_detail (a template such as rose, daisy, aster, gerbera, poppy, cornflower, spike, umbel, fern, leaf, petal, stem, dome, cone or round_plate, or your own SolidCraft commands), look at the picture it returns, adjust it until it reads as the feature, then place it with the spec's `details`. For flowers, follow LEGO's Botanical bouquets (10280 Flower Bouquet, 10313 Wildflower Bouquet): each head is a hub with petals around it, often two staggered layers and a separate centre; spike flowers (snapdragon, lupin, lavender, larkspur) stack rings of florets up a stem; foliage is separate leaves and fronds. Match the picture's species, petal count, colours and size; replicate the picture as closely as you can. A cut flower or a bouquet goes on printed stems with the spec's `bouquet` (see the guide's \"Bouquets\" section): build the vase from body shapes with a flat studded top, give every flower its own stem (each design suggests its own stem style, like LEGO's: a forked daisy sprig, brown lavender sprigs, a snapdragon stalk with buds, a grass fan), lean the stems out in a fan, size heads to the bouquet (about 6-8 studs across in a bouquet 30 studs wide), and never build stems or flowers on brick columns. Call list_details for the templates and their parameters. Faces, masks, leaf faces and emblems on a figure's front are not painted into bricks: draw each as a face plate in the spec's `faces` (an outline on the front plane, closed eyes, veins and mouths as its `lines`, layer 1 for plates that overlap others), which the engine hangs on side studs. Character figures from flat art should be shallow, about 3-4 studs deep, with a flat front for the plates (see the guide's \"Face plates\" section).";

/// What the first prompt says about designing in Blender (when it is installed).
const BLENDER_HINT: &str = "For a character, figure or mascot, design it in Blender first: write a fushion_design script with design_in_blender (see the guide's \"Designing in Blender\"), tracing the picture in pixels with Bezier outlines. The user chose a height of {height} mm (setup's height_mm is replaced by it). Each run reports a silhouette match and the bands where your outline leaves the picture's: fix the worst bands first and run again until the match is at least 0.85 and the face plates and their layering, the eyes and mouth, and the colours match the picture (up to 8 runs), then pack it with brickify_preview and fix anything its report leaves off. For other subjects use preview_model to check the smooth shape from several sides.";

/// The first turn's prompt, shared by the CLI backends (Claude Code, Codex): where the
/// picture is, the budget and height, and how to work.
pub fn first_prompt(session: &Session, user_text: &str) -> String {
    let budget = session.budget.unwrap_or(sf_engine::DEFAULT_BUDGET);
    format!(
        "Use the fushion tools to build the picture at {} as a brick model (part budget {budget}). \
         First call get_guide and view_source_image. {} {} For a complete assembly, build with build_model (or brickify_preview after a Blender design) and iterate on the \
         renders, at most 5 builds. Finish with two or three plain sentences for the user. {}",
        session.source_png_path().display(),
        DETAIL_HINT,
        if crate::blender::available() {
            BLENDER_HINT.replace("{height}", &session.height_mm.to_string())
        } else {
            "Use preview_model first to check the smooth shape from several sides.".to_string()
        },
        user_text
    )
}

/// A later turn's prompt.
pub fn follow_up(session: &Session, user_text: &str) -> String {
    let budget = session.budget.unwrap_or(sf_engine::DEFAULT_BUDGET);
    format!("{user_text}\n(Part budget: {budget}. Revise the previous design (design_in_blender or preview_model) before building; at most 5 builds.)")
}

/// fuSHion's MCP tools a designer may call (`build_model` and `brickify_preview` left out
/// when it should stop at the shape preview).
pub fn design_tools(preview_only: bool) -> Vec<&'static str> {
    let mut t = vec![
        "get_guide", "view_source_image", "design_in_blender", "preview_model", "brickify_preview", "build_model",
        "get_state", "design_detail", "list_details", "view_detail",
    ];
    if preview_only {
        t.retain(|n| !matches!(*n, "build_model" | "brickify_preview"));
    }
    t
}

/// Run one turn through Claude Code. Returns Claude's final text.
pub fn run_turn(session: &Session, fushion_exe: &Path, user_text: &str, preview_only: bool) -> Result<String> {
    let id_path = session.dir.join("claude_code_session.txt");
    let resume = std::fs::read_to_string(&id_path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let prompt = if resume.is_none() { first_prompt(session, user_text) } else { follow_up(session, user_text) };
    let mcp = write_mcp_config(session, fushion_exe)?;
    let denied = if preview_only {
        "Bash Edit Write NotebookEdit WebFetch WebSearch mcp__fushion__build_model mcp__fushion__brickify_preview"
    } else {
        "Bash Edit Write NotebookEdit WebFetch WebSearch"
    };
    let mut cmd = Command::new("claude");
    cmd.arg("-p")
        .arg("--output-format")
        .arg("json")
        .arg("--mcp-config")
        .arg(&mcp)
        .arg("--strict-mcp-config")
        .arg("--allowedTools")
        .arg("mcp__fushion__get_guide mcp__fushion__view_source_image mcp__fushion__design_in_blender mcp__fushion__preview_model mcp__fushion__brickify_preview mcp__fushion__build_model mcp__fushion__get_state mcp__fushion__design_detail mcp__fushion__list_details mcp__fushion__view_detail")
        // fushion only needs its own tools; keep Claude out of the shell and files.
        .arg("--disallowedTools")
        .arg(denied)
        .current_dir(&session.dir);
    if let Some(id) = &resume {
        cmd.arg("--resume").arg(id);
    }
    // `--` ends the options, so a prompt starting with `-` stays a prompt.
    cmd.arg("--").arg(&prompt);
    let out = crate::jobs::run_stoppable(&mut cmd).context("running `claude` (is Claude Code installed and logged in?)")?;
    crate::jobs::check()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Result<Value> = serde_json::from_str(stdout.trim()).with_context(|| {
        format!("Claude Code returned unexpected output: {}{}", stdout.chars().take(400).collect::<String>(), String::from_utf8_lossy(&out.stderr))
    });
    let v = match parsed {
        Ok(v) => v,
        Err(e) => {
            // A stale or broken resume id would fail every later turn the same way.
            if resume.is_some() {
                let _ = std::fs::remove_file(&id_path);
            }
            return Err(e);
        }
    };
    if let Some(id) = v["session_id"].as_str() {
        std::fs::write(&id_path, id)?;
    }
    if v["is_error"].as_bool() == Some(true) {
        bail!("Claude Code reported an error: {}", v["result"].as_str().unwrap_or("unknown"));
    }
    Ok(v["result"].as_str().unwrap_or_default().to_string())
}

/// Forget the Claude Code conversation (start fresh next turn).
pub fn reset(session: &Session) {
    let _ = std::fs::remove_file(session.dir.join("claude_code_session.txt"));
}
