//! The one running designer job, so the user can stop it.
//!
//! The CLI designers (Claude Code, Codex) run as child processes: [`run_stoppable`]
//! remembers the child and [`stop`] ends it. The API designer checks [`stopped`]
//! between its steps. A stopped job's result is dropped by the caller.

use std::process::{Command, Output, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static CHILD: Mutex<Option<u32>> = Mutex::new(None);
static STOPPED: AtomicBool = AtomicBool::new(false);

/// The message a stopped job ends with (callers match on it to stay calm).
pub const STOPPED_MESSAGE: &str = "stopped by the user";

/// Clear the stop flag; call when a new job starts.
pub fn begin() {
    STOPPED.store(false, Ordering::SeqCst);
}

/// Ask the running job to stop: end its child process, if any.
pub fn stop() {
    STOPPED.store(true, Ordering::SeqCst);
    if let Ok(g) = CHILD.lock()
        && let Some(pid) = *g
    {
        let _ = Command::new("kill").arg("-TERM").arg(pid.to_string()).status();
    }
}

/// Has the user asked the current job to stop?
pub fn stopped() -> bool {
    STOPPED.load(Ordering::SeqCst)
}

/// `Command::output`, but stoppable with [`stop`].
pub fn run_stoppable(cmd: &mut Command) -> std::io::Result<Output> {
    let child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    if let Ok(mut g) = CHILD.lock() {
        *g = Some(child.id());
    }
    let out = child.wait_with_output();
    if let Ok(mut g) = CHILD.lock() {
        *g = None;
    }
    out
}

static EXPORT_STOPPED: AtomicBool = AtomicBool::new(false);

/// Exports: clear the stop flag when one starts, set it to stop one; the print-file
/// workers check it between parts.
pub fn begin_export() {
    EXPORT_STOPPED.store(false, Ordering::SeqCst);
}
pub fn stop_export() {
    EXPORT_STOPPED.store(true, Ordering::SeqCst);
}
pub fn export_stopped() -> bool {
    EXPORT_STOPPED.load(Ordering::SeqCst)
}

/// `Err` with [`STOPPED_MESSAGE`] when the job was stopped.
pub fn check() -> anyhow::Result<()> {
    if stopped() {
        anyhow::bail!(STOPPED_MESSAGE);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_ends_a_running_child() {
        begin();
        let t = std::thread::spawn(|| run_stoppable(Command::new("sleep").arg("30")));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let started = std::time::Instant::now();
        stop();
        let out = t.join().unwrap().unwrap();
        assert!(!out.status.success());
        assert!(started.elapsed().as_secs() < 5);
        assert!(stopped());
        assert!(check().is_err());
        begin();
        assert!(check().is_ok());
    }
}
