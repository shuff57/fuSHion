//! The Codex backend: runs the user's own `codex` CLI (their ChatGPT subscription) headless,
//! GPT Sol by default, with fuSHion's MCP server attached to the session directory, as the
//! Claude Code backend does.
//!
//! The designer gets fuSHion's design tools and nothing else: no shell, no file edits (a
//! read-only sandbox), no web search, apps, plugins, browser, image generation or hooks, no
//! memories, sub-agents or goals, and none of the user's own Codex config. fuSHion's own
//! tools are approved up front (a headless run can't ask). So it works only from the picture and
//! the guide, exactly as Claude does, and can't read anything else on the machine.

use crate::claude_code::{design_tools, first_prompt, follow_up};
use crate::session::Session;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

/// The model, unless `FUSHION_CODEX_MODEL` names another.
pub const DEFAULT_MODEL: &str = "gpt-6.2-sol";
/// Reasoning effort, unless `FUSHION_CODEX_EFFORT` sets another (low … max).
pub const DEFAULT_EFFORT: &str = "high";
/// Codex features turned off for a design turn: everything but fuSHion's tools.
const DISABLED: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "apps",
    "plugins",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "in_app_browser",
    "image_generation",
    "hooks",
    "memories",
    "multi_agent",
    "goals",
];

/// Is the `codex` CLI on PATH?
pub fn available() -> bool {
    Command::new("codex").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn model() -> String {
    std::env::var("FUSHION_CODEX_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.into())
}

pub fn effort() -> String {
    std::env::var("FUSHION_CODEX_EFFORT").unwrap_or_else(|_| DEFAULT_EFFORT.into())
}

/// A TOML string.
fn toml_str(s: &str) -> String {
    serde_json::to_string(s).expect("a string")
}

/// The `codex exec` arguments for a turn (before the prompt).
fn args(session: &Session, fushion_exe: &Path, preview_only: bool, last: &Path) -> Vec<String> {
    let dir = session.dir.display().to_string();
    let tools: Vec<String> = design_tools(preview_only).iter().map(|t| toml_str(t)).collect();
    let mut a: Vec<String> = vec![
        "--json".into(),
        "--skip-git-repo-check".into(),
        "--ignore-user-config".into(),
        "--ignore-rules".into(),
        "-m".into(),
        model(),
        "-c".into(),
        format!("model_reasoning_effort={}", toml_str(&effort())),
        "-c".into(),
        "approval_policy=\"never\"".into(),
        "-c".into(),
        "web_search=\"disabled\"".into(),
        "-s".into(),
        "read-only".into(),
        "-C".into(),
        dir.clone(),
        "-o".into(),
        last.display().to_string(),
        "-c".into(),
        format!("mcp_servers.fushion.command={}", toml_str(&fushion_exe.display().to_string())),
        "-c".into(),
        format!("mcp_servers.fushion.args=[\"mcp\", \"--session\", {}]", toml_str(&dir)),
        "-c".into(),
        "mcp_servers.fushion.default_tools_approval_mode=\"approve\"".into(),
        "-c".into(),
        "mcp_servers.fushion.tool_timeout_sec=900".into(),
        "-c".into(),
        "mcp_servers.fushion.startup_timeout_sec=60".into(),
        "-c".into(),
        format!("mcp_servers.fushion.enabled_tools=[{}]", tools.join(", ")),
    ];
    for f in DISABLED {
        a.push("--disable".into());
        a.push((*f).into());
    }
    a
}

/// Run one turn through Codex. Returns the model's final text.
pub fn run_turn(session: &Session, fushion_exe: &Path, user_text: &str, preview_only: bool) -> Result<String> {
    let id_path = session.dir.join("codex_session.txt");
    let resume = std::fs::read_to_string(&id_path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let prompt = if resume.is_none() { first_prompt(session, user_text) } else { follow_up(session, user_text) };
    let last = session.dir.join("codex_last_message.txt");
    let _ = std::fs::remove_file(&last);
    let mut cmd = Command::new("codex");
    cmd.arg("exec");
    cmd.args(args(session, fushion_exe, preview_only, &last));
    if let Some(id) = &resume {
        cmd.arg("resume").arg(id);
    } else {
        cmd.arg("-i").arg(session.source_png_path());
    }
    cmd.arg("--").arg(&prompt).current_dir(&session.dir).stdin(std::process::Stdio::null());
    let out = crate::jobs::run_stoppable(&mut cmd).context("running `codex` (is the Codex CLI installed and logged in?)")?;
    crate::jobs::check()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    // The thread id, to continue the conversation next turn.
    for line in stdout.lines() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(line)
            && v["type"] == "thread.started"
            && let Some(id) = v["thread_id"].as_str()
        {
            std::fs::write(&id_path, id)?;
        }
    }
    std::fs::write(session.dir.join("codex_events.jsonl"), stdout.as_bytes())?;
    if !out.status.success() {
        if resume.is_some() {
            let _ = std::fs::remove_file(&id_path);
        }
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = err.lines().rev().take(15).collect();
        bail!("Codex failed ({}): {}", out.status, tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
    Ok(std::fs::read_to_string(&last).unwrap_or_default().trim().to_string())
}

/// Forget the Codex conversation (start fresh next turn).
pub fn reset(session: &Session) {
    let _ = std::fs::remove_file(session.dir.join("codex_session.txt"));
}
