//! Read a picture off the system clipboard: an image (a screenshot, "Copy image" in a
//! browser) or a copied image file (the path or `file://` link a file manager puts there).

use image::RgbaImage;

/// The picture on the clipboard, or why there isn't one.
/// Why the clipboard could not be used as a picture: a plain message with the fix,
/// and the web link when one was pasted (so it can be opened).
pub struct NotPicture {
    pub message: String,
    pub link: Option<String>,
    /// Words that were pasted, so they can go to the designer as a note.
    pub words: Option<String>,
}

impl From<String> for NotPicture {
    fn from(message: String) -> Self {
        Self { message, link: None, words: None }
    }
}

pub fn read_image() -> Result<RgbaImage, NotPicture> {
    #[cfg(target_os = "linux")]
    {
        // arboard speaks X11 only here, which on a Wayland session sees only XWayland
        // programs' clipboard, so ask the compositor's own tools first.
        let tried = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            from_tool("wl-paste", &["--list-types"], |t| {
                vec!["--type".into(), t.into()]
            })
        } else {
            None
        };
        if let Some(r) = tried {
            return r;
        }
        if let Some(r) = from_tool(
            "xclip",
            &["-selection", "clipboard", "-t", "TARGETS", "-o"],
            |t| {
                ["-selection", "clipboard", "-t", t, "-o"]
                    .map(String::from)
                    .to_vec()
            },
        ) {
            return r;
        }
    }
    from_arboard()
}

fn from_arboard() -> Result<RgbaImage, NotPicture> {
    let mut cb = arboard::Clipboard::new()
        .map_err(|e| NotPicture::from(format!("Could not reach the clipboard ({e}). Drop the picture here instead.")))?;
    match cb.get_image() {
        Ok(img) => RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
            .ok_or_else(|| NotPicture::from("The copied picture could not be read. Save it as PNG and drop it here.".to_string())),
        Err(_) => {
            // A copied file path, a link or words.
            let text = cb.get_text().unwrap_or_default();
            from_path_text(&text)
        }
    }
}

/// Runs `tool list_args` to see what the clipboard holds, then reads the best match:
/// an image type, else a `text/uri-list` or plain-text path. `None` when the tool isn't
/// installed or fails, so the caller can try another route.
#[cfg(target_os = "linux")]
fn from_tool(
    tool: &str,
    list_args: &[&str],
    read_args: impl Fn(&str) -> Vec<String>,
) -> Option<Result<RgbaImage, NotPicture>> {
    use std::process::Command;
    let out = Command::new(tool).args(list_args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let types = String::from_utf8_lossy(&out.stdout).into_owned();
    let has = |t: &str| types.lines().any(|l| l.trim() == t);
    let read = |t: &str| -> Option<Vec<u8>> {
        let o = Command::new(tool).args(read_args(t)).output().ok()?;
        (o.status.success() && !o.stdout.is_empty()).then_some(o.stdout)
    };
    for t in ["image/png", "image/jpeg", "image/webp"] {
        if has(t) {
            let bytes = read(t)?;
            return Some(
                image::load_from_memory(&bytes)
                    .map(|i| i.to_rgba8())
                    .map_err(|_| NotPicture::from("The copied picture could not be read. Save it as PNG and drop it here.".to_string())),
            );
        }
    }
    for t in [
        "text/uri-list",
        "text/plain;charset=utf-8",
        "text/plain",
        "UTF8_STRING",
    ] {
        if has(t) {
            let bytes = read(t)?;
            return Some(from_path_text(&String::from_utf8_lossy(&bytes)));
        }
    }
    Some(from_path_text(""))
}

/// Pasted text, read the way it was meant: a picture file's path (quoted, `file://`,
/// `~/`) opens; a link, words or a missing file each get their own way forward.
fn from_path_text(text: &str) -> Result<RgbaImage, NotPicture> {
    use super::intake::{PastedText, pasted_text_message, read_pasted_text, unreadable_file_message};
    match read_pasted_text(text) {
        PastedText::Path(p) if p.is_file() => super::intake::load_picture(&p).map_err(NotPicture::from),
        PastedText::Path(p) if p.is_dir() => Err(unreadable_file_message(&p, &[]).into()),
        PastedText::Link(url) => {
            Err(NotPicture { message: pasted_text_message(&PastedText::Link(url.clone())), link: Some(url), words: None })
        }
        PastedText::Words(w) => Err(NotPicture {
            message: pasted_text_message(&PastedText::Words(w)),
            link: None,
            words: Some(text.trim().to_string()),
        }),
        other => Err(pasted_text_message(&other).into()),
    }
}
