//! Errors in plain words: what happened and what to do next. The raw text stays
//! available behind a Details fold, never as the message itself.

/// What the user can do about an error, offered as a button next to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fix {
    /// Try the same job again.
    TryAgain,
    /// Open Settings to choose another designer.
    Settings,
    /// Choose another folder to save to.
    ChooseFolder,
}

/// A plain message for a job that ended with `raw`.
#[derive(Debug, Clone, PartialEq)]
pub struct Plain {
    pub message: String,
    pub fixes: Vec<Fix>,
    /// The user stopped it: say so calmly, not as an error.
    pub calm: bool,
    /// The original text, for a Details fold (None when it adds nothing).
    pub details: Option<String>,
    /// The designer can't run again until later (a usage limit): building waits, and
    /// choosing another designer is the next step. Not the user's fault: shown calmly.
    pub blocked: bool,
    /// A short form for the conversation and the status bar.
    pub short: String,
}

fn plain(message: impl Into<String>, fixes: &[Fix], raw: &str) -> Plain {
    let message = message.into();
    Plain { short: message.clone(), message, fixes: fixes.to_vec(), calm: false, details: Some(raw.trim().to_string()), blocked: false }
}

/// A designer job that ended with an error (`who` is "Claude Code", "Codex", "the Claude API").
pub fn designer_error(raw: &str, who: &str) -> Plain {
    let l = raw.to_ascii_lowercase();
    if raw.contains(sf_agent::jobs::STOPPED_MESSAGE) {
        return Plain {
            message: "Stopped. Your picture is kept; press Build printable bricks when you're ready.".into(),
            fixes: vec![],
            calm: true,
            details: None,
            blocked: false,
            short: "Stopped.".into(),
        };
    }
    if l.contains("usage limit") {
        let until = raw
            .rsplit_once('|')
            .and_then(|(_, t)| t.trim().parse::<i64>().ok())
            .and_then(local_time)
            .map(|t| format!(" until {t}"))
            .unwrap_or_default();
        let mut p = plain(
            format!("{who} has reached its usage limit{until}. Try again then, or choose another designer."),
            &[Fix::Settings],
            raw,
        );
        p.blocked = true;
        p.short = format!("{who}: usage limit reached{until}.");
        return p;
    }
    if l.contains("rate_limit") || l.contains("rate limit") || l.contains(" 429") {
        return plain(
            format!("{who} is getting too many requests right now. Wait a minute, then try again."),
            &[Fix::TryAgain, Fix::Settings],
            raw,
        );
    }
    if l.contains("overloaded") || l.contains(" 529") || l.contains(" 503") {
        return plain(
            format!("{who} is overloaded right now. Try again in a few minutes."),
            &[Fix::TryAgain, Fix::Settings],
            raw,
        );
    }
    if l.contains("not logged in") || l.contains("authentication") || l.contains("invalid x-api-key") || l.contains(" 401") || l.contains("/login") {
        return plain(
            format!("{who} isn't signed in. Sign in (or check the API key in Settings), then try again."),
            &[Fix::Settings],
            raw,
        );
    }
    if l.contains("dns error") || l.contains("connection") || l.contains("timed out") || l.contains("network") {
        return plain(
            format!("Couldn't reach {who}. Check the internet connection, then try again."),
            &[Fix::TryAgain],
            raw,
        );
    }
    plain(
        format!("{who} stopped with an error before the model was finished. Try again; the details below may help if it happens again."),
        &[Fix::TryAgain, Fix::Settings],
        raw,
    )
}

/// An export that ended with an error, saving into `folder`.
pub fn export_error(raw: &str, folder: &std::path::Path) -> Plain {
    let l = raw.to_ascii_lowercase();
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| folder.display().to_string());
    if raw.contains(sf_agent::jobs::STOPPED_MESSAGE) {
        return Plain {
            message: format!("Export stopped. Nothing was finished in {name}; export again when you're ready."),
            fixes: vec![],
            calm: true,
            details: None,
            blocked: false,
            short: "Stopped.".into(),
        };
    }
    if l.contains("permission denied") || l.contains("read-only") || l.contains("os error 13") || l.contains("os error 30") {
        return plain(format!("Couldn't save to {name}: that folder can't be written to (it may be read-only). Choose another folder."), &[Fix::ChooseFolder], raw);
    }
    if l.contains("no space") || l.contains("os error 28") {
        return plain(format!("{name} is full. Free some space or choose another folder."), &[Fix::ChooseFolder], raw);
    }
    plain(format!("The export to {name} stopped with an error. Try again, or choose another folder."), &[Fix::ChooseFolder], raw)
}

/// "4:00 PM" (today) or "Tue 4:00 PM" for a Unix time, in local time.
fn local_time(t: i64) -> Option<String> {
    let fmt = |f: &str| -> Option<String> {
        let out = std::process::Command::new("date").arg("-d").arg(format!("@{t}")).arg(f).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let day = fmt("+%F")?;
    let today = std::process::Command::new("date")
        .arg("+%F")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())?;
    if day == today { fmt("+%-I:%M %p") } else { fmt("+%a %-I:%M %p") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn designer_errors_read_plainly() {
        let p = designer_error("Claude Code reported an error: Claude AI usage limit reached|1764633600", "Claude Code");
        assert!(p.message.starts_with("Claude Code has reached its usage limit until "), "{}", p.message);
        assert!(!p.message.contains('|'));
        assert_eq!(p.fixes, vec![Fix::Settings]);
        assert!(p.details.unwrap().contains("1764633600"));
        let s = designer_error(&format!("x: {}", sf_agent::jobs::STOPPED_MESSAGE), "Claude Code");
        assert!(s.calm && s.message.starts_with("Stopped."));
        assert!(designer_error("API error 429: rate_limit_error", "the Claude API").message.contains("too many requests"));
        assert!(designer_error("weird", "Codex").message.contains("Codex stopped with an error"));
    }

    #[test]
    fn export_errors_read_plainly() {
        let p = export_error("Permission denied (os error 13)", std::path::Path::new("/media/u/USB"));
        assert!(p.message.starts_with("Couldn't save to USB"), "{}", p.message);
        assert_eq!(p.fixes, vec![Fix::ChooseFolder]);
        assert!(export_error("No space left on device (os error 28)", std::path::Path::new("/x/Owl")).message.contains("Owl is full"));
    }
}
