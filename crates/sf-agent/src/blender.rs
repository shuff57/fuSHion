//! Designs written as Blender scripts.
//!
//! The designer (any model) writes a short Python script against the bundled design kit
//! (`blender/fushion_design.py`): outlines traced from the picture and extruded into a
//! shallow body, face plates with engraved lines, colour bands by course. Blender runs it
//! headless and renders the design over the picture; the kit also writes the same design as
//! a fuSHion shape spec, which the engine packs into split-fit printable bricks (curved where
//! the outline is) and face plates on side studs.
//!
//! The script is model-written code, so it runs in a sandbox: `bwrap` with no network, the
//! home folder hidden, the file system read-only except a scratch output folder, and a time
//! limit. Without `bwrap` (not Linux) it is refused unless
//! `FUSHION_ALLOW_UNSANDBOXED_BLENDER=1`.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The design kit the script imports.
pub const KIT: &str = include_str!("../blender/fushion_design.py");
/// Runs the script in Blender and reports errors back to the designer.
pub const RUNNER: &str = include_str!("../blender/run_design.py");
/// Longest a design script may run, s.
pub const TIMEOUT_S: u32 = 120;
/// Longest script accepted, bytes.
pub const MAX_SCRIPT: usize = 200_000;

/// What one run made.
#[derive(Debug)]
pub struct DesignRun {
    /// The fuSHion shape spec (JSON).
    pub spec_json: String,
    /// The kit's summary: size, plates, bands, which renders.
    pub summary: serde_json::Value,
    /// Picture | design front | design over the picture (or the front alone).
    pub front_png: Vec<u8>,
    /// Three-quarter and side views.
    pub views_png: Vec<u8>,
}

/// The Blender executable: `FUSHION_BLENDER`, else `blender` on `PATH`.
pub fn blender_exe() -> Result<PathBuf> {
    let exe = std::env::var_os("FUSHION_BLENDER").map(PathBuf::from).or_else(|| which("blender"));
    let exe = exe.context("Blender is not installed: install Blender 4.x on PATH or set FUSHION_BLENDER")?;
    Ok(std::fs::canonicalize(&exe).unwrap_or(exe))
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(name)).find(|f| f.is_file()))
}

/// Is Blender available?
pub fn available() -> bool {
    blender_exe().is_ok()
}

/// Run `script` with the kit. `source` is the picture for the overlay; `height_mm` the figure
/// height the user chose (the kit uses it whatever the script asks); `work` a scratch folder
/// (emptied first). A design error (the script's own fault) comes back as the error text.
pub fn run(script: &str, source: Option<&Path>, height_mm: u32, extra_colours: &[(String, String)], work: &Path) -> Result<DesignRun> {
    if script.len() > MAX_SCRIPT {
        bail!("the design script is {} bytes; keep it under {MAX_SCRIPT}", script.len());
    }
    let blender = blender_exe()?;
    if work.exists() {
        std::fs::remove_dir_all(work).with_context(|| format!("clearing {}", work.display()))?;
    }
    let kit = work.join("kit");
    let out = work.join("out");
    std::fs::create_dir_all(&kit)?;
    std::fs::create_dir_all(&out)?;
    std::fs::write(kit.join("fushion_design.py"), KIT)?;
    std::fs::write(kit.join("run_design.py"), RUNNER)?;
    // The picture's own colours, offered to the script beside the built-in list.
    let extra: serde_json::Map<String, serde_json::Value> =
        extra_colours.iter().map(|(n, h)| (n.clone(), serde_json::Value::String(h.clone()))).collect();
    std::fs::write(kit.join("palette_extra.json"), serde_json::to_string(&extra)?)?;
    std::fs::write(work.join("design.py"), script)?;
    let work = std::fs::canonicalize(work)?;
    let (kit, out) = (work.join("kit"), work.join("out"));
    let source = source.filter(|s| s.exists()).map(std::fs::canonicalize).transpose()?;

    let blender_args = [
        "--background".to_string(),
        "--factory-startup".into(),
        "--threads".into(),
        "4".into(),
        "--python-exit-code".into(),
        "1".into(),
        "--python".into(),
        kit.join("run_design.py").display().to_string(),
    ];
    let bwrap = which("bwrap");
    let mut cmd = match &bwrap {
        Some(bw) => {
            let mut c = Command::new(bw);
            // Blender's own folder (it may live under the hidden home).
            let install = blender.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/"));
            c.args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"]);
            if Path::new("/dev/dri").exists() {
                c.args(["--dev-bind", "/dev/dri", "/dev/dri"]);
            }
            if let Some(home) = dirs::home_dir() {
                c.arg("--tmpfs").arg(&home);
            }
            c.arg("--ro-bind").arg(&install).arg(&install);
            c.arg("--ro-bind").arg(&kit).arg(&kit);
            c.arg("--ro-bind").arg(work.join("design.py")).arg(work.join("design.py"));
            if let Some(s) = &source {
                c.arg("--ro-bind").arg(s).arg(s);
            }
            c.arg("--bind").arg(&out).arg(&out);
            c.args(["--unshare-all", "--die-with-parent", "--new-session", "--chdir"]).arg(&out);
            c.args(["timeout", &TIMEOUT_S.to_string()]).arg(&blender).args(&blender_args);
            c
        }
        None if std::env::var_os("FUSHION_ALLOW_UNSANDBOXED_BLENDER").is_some() => {
            let mut c = Command::new(&blender);
            c.args(&blender_args).current_dir(&out);
            c
        }
        None => bail!(
            "design scripts run sandboxed with bubblewrap (`bwrap`), which isn't installed; install it, or set FUSHION_ALLOW_UNSANDBOXED_BLENDER=1 to run them unsandboxed"
        ),
    };
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")))
        .env("FUSHION_DESIGN", work.join("design.py"))
        .env("FUSHION_OUT", &out)
        .env("FUSHION_HEIGHT_MM", height_mm.to_string());
    if let Some(s) = &source {
        cmd.env("FUSHION_SOURCE", s);
    }
    let run = cmd.output().context("running Blender")?;
    if let Ok(err) = std::fs::read_to_string(out.join("error.txt")) {
        bail!("{}", err.trim());
    }
    if !run.status.success() {
        let log = String::from_utf8_lossy(&run.stderr);
        let tail: Vec<&str> = log.lines().rev().take(12).collect();
        if run.status.code() == Some(124) {
            bail!("the design script ran longer than {TIMEOUT_S} s and was stopped");
        }
        bail!("Blender failed ({}):\n{}", run.status, tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
    let spec_json = std::fs::read_to_string(out.join("spec.json")).context("the design script wrote no spec")?;
    let summary = serde_json::from_str(&std::fs::read_to_string(out.join("summary.json")).unwrap_or_default()).unwrap_or_default();
    Ok(DesignRun {
        spec_json,
        summary,
        front_png: std::fs::read(out.join("front.png")).context("no front render")?,
        views_png: std::fs::read(out.join("views.png")).context("no side renders")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs only where Blender is installed.
    #[test]
    fn a_small_design_runs_sandboxed_and_writes_a_spec() {
        if !available() || which("bwrap").is_none() {
            eprintln!("skipped: no blender or bwrap");
            return;
        }
        let dir = std::env::temp_dir().join(format!("fushion-blender-test-{}", std::process::id()));
        let script = r#"
from fushion_design import *
setup("Block", height_mm=48)
b = body("torso", [(-16, 0), (16, 0), (12, 48), (-12, 48)], front=-8, back=8)
bands("torso", ["Tan", "Dark Tan"])
p = plate("face", circle((0, 30), 9), "White")
groove(p, [(-5, 31), (-2, 29)], width=1.2)
"#;
        let r = run(script, None, 48, &[], &dir).unwrap();
        let spec: serde_json::Value = serde_json::from_str(&r.spec_json).unwrap();
        assert_eq!(spec["resolution"], 6);
        assert_eq!(spec["faces"][0]["name"], "face");
        assert!(spec["shapes"].as_array().unwrap().iter().any(|s| s["op"] == "paint"));
        assert!(!r.front_png.is_empty() && !r.views_png.is_empty());
        // A design error comes back as the designer's message.
        let e = run("from fushion_design import *\nsetup('x', height_mm=50)\nplate('a', [(0,0),(1,1)], 'Tan')\n", None, 50, &[], &dir)
            .unwrap_err()
            .to_string();
        assert!(e.contains("at least 3 points") && e.contains("design.py line 3"), "{e}");
        // The sandbox has no home folder and no network.
        let e = run("import os\nprint(os.listdir(os.path.expanduser('~/.config')))\n", None, 50, &[], &dir).unwrap_err().to_string();
        assert!(e.contains("FileNotFoundError"), "{e}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
