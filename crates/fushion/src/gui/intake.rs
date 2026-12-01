//! Forgiving input: make sense of what people paste or drop, and when it can't be
//! used, say what it is and what to do instead.

use std::path::{Path, PathBuf};

/// Picture files the app reads (kept in step with the `image` crate features).
pub const PICTURE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];
pub const PICTURE_KINDS: &str = "PNG, JPEG, WebP, GIF, BMP, TIFF or SVG";
/// Also opened, through a converter on this computer: PDF (page 1) and HEIC.
pub const CONVERTED_EXTS: &[&str] = &["pdf", "heic", "heif", "svg"];

/// An API key as pasted: drops a `NAME=` or `export NAME=` label, quotes, spaces,
/// line breaks and trailing punctuation. Picks the `sk-…` token when there is one.
pub fn clean_key(raw: &str) -> String {
    let token = |s: &str| -> String {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '.' | ',' | ';' | '<' | '>'))
            .to_string()
    };
    let joined: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(i) = joined.find("sk-") {
        let rest = &joined[i..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(rest.len());
        return rest[..end].to_string();
    }
    let s = raw.trim();
    let s = s.strip_prefix("export ").unwrap_or(s);
    let s = match s.split_once('=') {
        Some((name, v)) if !name.trim().is_empty() && !name.contains(char::is_whitespace) => v,
        _ => s,
    };
    token(s)
}

/// Is this (cleaned) value shaped like an Anthropic API key? `Err` says what it
/// looks like instead and where to get the right one.
pub fn check_key(key: &str) -> Result<(), String> {
    const GET: &str = "Get one at console.anthropic.com, under API keys.";
    if key.is_empty() {
        return Err("Paste your key first.".into());
    }
    if key.starts_with("sk-ant-") {
        return if key.len() < 40 {
            Err("That key looks cut off. Copy the whole key and paste it again.".into())
        } else {
            Ok(())
        };
    }
    if key.starts_with("sk-") {
        return Err(format!(
            "That's an OpenAI key (it starts sk-{}). The Claude API needs an Anthropic key, \
             which starts sk-ant-. {GET} To use your ChatGPT subscription instead, install Codex below.",
            if key.starts_with("sk-proj-") { "proj-" } else { "" }
        ));
    }
    if key.starts_with("AIza") {
        return Err(format!(
            "That's a Google key. The Claude API needs an Anthropic key, which starts sk-ant-. {GET}"
        ));
    }
    Err(format!("Anthropic keys start with sk-ant-. Check you copied the key itself. {GET}"))
}

/// What a pasted line of text turned out to be.
#[derive(Debug, PartialEq)]
pub enum PastedText {
    /// A file path (quotes, `file://` and `~/` already resolved).
    Path(PathBuf),
    /// A web address.
    Link(String),
    /// Words, not a picture or a path.
    Words(String),
    Empty,
}

/// Does this link point straight at a picture file (by its path's extension)?
pub fn is_picture_link(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.rsplit_once('.')
        .is_some_and(|(_, e)| PICTURE_EXTS.contains(&e.to_ascii_lowercase().as_str()) || e.eq_ignore_ascii_case("svg"))
}

/// Read pasted text the way a person meant it: a path (quoted, `file://`, `~/`),
/// a web link, or plain words.
pub fn read_pasted_text(text: &str) -> PastedText {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("```"));
    let Some(line) = line else { return PastedText::Empty };
    let line = line.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '<' | '>'));
    let lower = line.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return PastedText::Link(line.to_string());
    }
    if let Some(p) = line.strip_prefix("file://") {
        return PastedText::Path(PathBuf::from(percent_decode(p)));
    }
    if let Some(p) = line.strip_prefix("~/") {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        return PastedText::Path(home.join(p));
    }
    if line.starts_with('/') {
        return PastedText::Path(PathBuf::from(line));
    }
    PastedText::Words(line.to_string())
}

/// Why a pasted text can't be used as a picture, with what to do instead.
pub fn pasted_text_message(t: &PastedText) -> String {
    match t {
        PastedText::Empty => "The clipboard is empty. Copy a picture first, then paste.".into(),
        PastedText::Link(_) => "The clipboard holds a web link, not a picture. Download the \
             picture from it, or in the browser right-click the picture, choose Copy Image and \
             paste here."
            .into(),
        PastedText::Words(w) => format!(
            "The clipboard holds text (“{}”), not a picture. Copy the picture itself, or its \
             file, then paste. The words can go to the designer as a note.",
            short(w, 40)
        ),
        PastedText::Path(p) => format!("No file at {}. Check the path, or drop the file here.", p.display()),
    }
}

/// Why a file can't be opened as a picture, with the fix, from its first bytes and name.
pub fn unreadable_file_message(path: &Path, head: &[u8]) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let ftyp = head.get(4..8) == Some(b"ftyp");
    let brand = head.get(8..12).unwrap_or_default();
    if path.is_dir() {
        return format!("{name} is a folder. Drop a picture file from inside it.");
    }
    if ftyp && matches!(brand, b"heic" | b"heix" | b"mif1" | b"msf1" | b"hevc")
        || matches!(ext.as_str(), "heic" | "heif")
    {
        return format!(
            "{name} is an iPhone photo (HEIC), and this computer has no HEIC decoder. Install \
             libheif-tools (sudo dnf install libheif-tools, or apt install libheif-examples) and \
             drop it again, or open it in GIMP and export it as PNG."
        );
    }
    if ftyp && brand == b"avif" || ext == "avif" {
        return format!("{name} is an AVIF picture, which fuSHion can't read yet. Save it as PNG or JPEG, then drop that.");
    }
    if head.starts_with(b"%PDF") || ext == "pdf" {
        return format!(
            "{name} is a PDF, and this computer has no PDF reader for fuSHion to use. Install \
             poppler-utils and drop it again, or take a screenshot of the drawing and paste it."
        );
    }
    let text_head = String::from_utf8_lossy(&head[..head.len().min(512)]).to_ascii_lowercase();
    if ext == "svg" || text_head.contains("<svg") {
        return format!(
            "{name} is an SVG drawing. Export it as PNG (any drawing app or browser can), \
             then drop that."
        );
    }
    if head.starts_with(b"8BPS") || ext == "psd" {
        return format!("{name} is a Photoshop file. Export it as PNG, then drop that.");
    }
    if matches!(ext.as_str(), "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf") {
        return format!("{name} is a camera RAW photo. Export it as JPEG, then drop that.");
    }
    if matches!(ext.as_str(), "doc" | "docx" | "odt" | "ppt" | "pptx" | "xls" | "xlsx" | "ods") {
        return format!(
            "{name} is a document. Copy the picture out of it (right-click, Copy) and paste \
             it here, or save the picture as PNG."
        );
    }
    format!("fuSHion can't read {name}. It opens {PICTURE_KINDS} pictures.")
}

/// Open a picture file by its content (a misnamed file still opens); SVG drawings are
/// drawn at up to 1024 px. `Err` is the plain message for a file that isn't a picture.
pub fn load_picture(path: &Path) -> Result<image::RgbaImage, String> {
    let head = file_head(path);
    let decoded = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .ok()
        .and_then(|r| r.decode().ok());
    if let Some(img) = decoded {
        return Ok(img.to_rgba8());
    }
    let is_svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"))
        || String::from_utf8_lossy(&head).to_ascii_lowercase().contains("<svg");
    if is_svg && let Some(img) = std::fs::read(path).ok().and_then(|d| render_svg(&d)) {
        return Ok(img);
    }
    // PDF page 1 and iPhone HEIC photos go through a converter, when the computer has one.
    if let Some(img) = convert_with_tools(path, &head) {
        return Ok(img);
    }
    Err(unreadable_file_message(path, &head))
}

fn is_heic(path: &Path, head: &[u8]) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    head.get(4..8) == Some(b"ftyp")
        && matches!(head.get(8..12).unwrap_or_default(), b"heic" | b"heix" | b"mif1" | b"msf1" | b"hevc")
        || matches!(ext.as_str(), "heic" | "heif")
}

fn is_pdf(path: &Path, head: &[u8]) -> bool {
    head.starts_with(b"%PDF") || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Pages in a PDF (`pdfinfo`), when it can tell.
pub fn pdf_pages(path: &Path) -> Option<u32> {
    let out = std::process::Command::new("pdfinfo").arg(path).output().ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("Pages:").and_then(|n| n.trim().parse().ok()))
}

/// Turn page 1 of a PDF or a HEIC photo into a picture with a tool this computer has
/// (`pdftoppm`, `heif-convert`, `magick`, `ffmpeg`); `None` when none of them can.
fn convert_with_tools(path: &Path, head: &[u8]) -> Option<image::RgbaImage> {
    use std::process::{Command, Stdio};
    let (pdf, heic) = (is_pdf(path, head), is_heic(path, head));
    if !pdf && !heic {
        return None;
    }
    let dir = tempfile::tempdir().ok()?;
    let out = dir.path().join("page.png");
    let src = path.as_os_str();
    let mut tries: Vec<Command> = Vec::new();
    if pdf {
        let mut c = Command::new("pdftoppm");
        c.args(["-png", "-r", "150", "-f", "1", "-l", "1", "-singlefile"]).arg(src).arg(dir.path().join("page"));
        tries.push(c);
        let mut c = Command::new("magick");
        c.args(["-density", "150"]).arg(format!("{}[0]", path.display())).arg(&out);
        tries.push(c);
    } else {
        let mut c = Command::new("heif-convert");
        c.arg(src).arg(&out);
        tries.push(c);
        let mut c = Command::new("magick");
        c.arg(src).arg(&out);
        tries.push(c);
        let mut c = Command::new("ffmpeg");
        c.args(["-loglevel", "error", "-y", "-i"]).arg(src).args(["-frames:v", "1"]).arg(&out);
        tries.push(c);
    }
    for mut c in tries {
        let ok = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if ok && let Ok(img) = image::open(&out) {
            return Some(img.to_rgba8());
        }
    }
    None
}

/// Picture bytes downloaded from a link, by content. `Err` says what came back instead.
pub fn decode_picture_bytes(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    if let Ok(img) = image::load_from_memory(bytes) {
        return Ok(img.to_rgba8());
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    if head.contains("<svg") && let Some(img) = render_svg(bytes) {
        return Ok(img);
    }
    Err(if head.contains("<html") || head.contains("<!doctype") {
        "That link opens a web page, not a picture. Open it in the browser, right-click the \
         picture and choose Copy Image, then paste here."
            .into()
    } else {
        format!("That link isn't a picture fuSHion can read. It opens {PICTURE_KINDS}.")
    })
}

fn render_svg(data: &[u8]) -> Option<image::RgbaImage> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_data(data, &opt).ok()?;
    let size = tree.size();
    let scale = (1024.0 / size.width().max(size.height())).min(4.0);
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // tiny-skia keeps premultiplied alpha; the picture wants straight alpha.
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for p in pixmap.pixels() {
        let c = p.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    image::RgbaImage::from_raw(w.max(1), h.max(1), rgba)
}

/// The first bytes of a file, for [`unreadable_file_message`].
pub fn file_head(path: &Path) -> Vec<u8> {
    use std::io::Read;
    let mut buf = vec![0u8; 512];
    match std::fs::File::open(path).and_then(|mut f| f.read(&mut buf)) {
        Ok(n) => {
            buf.truncate(n);
            buf
        }
        Err(_) => Vec::new(),
    }
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: &str = "sk-ant-api03-Q7vX2mN8kL4pR9tY6wZ3aB5cD1eF0gHjK8lM2nP4qR6sT";

    #[test]
    fn key_cleaning_accepts_labels_quotes_and_breaks() {
        for raw in [
            K.to_string(),
            format!("  {K}\n"),
            format!("ANTHROPIC_API_KEY=\"{K}\"\n"),
            format!("export ANTHROPIC_API_KEY='{K}'"),
            format!("API key: {K}."),
            format!("`{K}`"),
            format!("sk-ant-api03-Q7vX2mN8kL4p\nR9tY6wZ3aB5cD1eF0gHjK8lM2nP4qR6sT"),
        ] {
            assert_eq!(clean_key(&raw), K, "{raw:?}");
        }
        assert_eq!(clean_key("  abc123 "), "abc123");
        assert_eq!(clean_key("TOKEN=abc"), "abc");
    }

    #[test]
    fn key_check_names_the_wrong_service() {
        assert!(check_key(K).is_ok());
        assert!(check_key("sk-proj-Q7vX2mN8kL4pR9tY6wZ3aB5cD1eF0gH").unwrap_err().contains("OpenAI"));
        assert!(check_key("sk-Q7vX2mN8kL4pR9tY6wZ3aB5cD1eF0gH").unwrap_err().contains("OpenAI"));
        assert!(check_key("AIzaSyQ7vX2mN8kL4pR9tY6").unwrap_err().contains("Google"));
        assert!(check_key("sk-ant-api03-short").unwrap_err().contains("cut off"));
        assert!(check_key("").is_err());
        assert!(check_key("hello").unwrap_err().contains("sk-ant-"));
    }

    #[test]
    fn pasted_text_reads_paths_links_and_words() {
        assert_eq!(read_pasted_text("'/home/a/owl.png'"), PastedText::Path("/home/a/owl.png".into()));
        assert_eq!(read_pasted_text("\"/home/a/my owl.png\"\n"), PastedText::Path("/home/a/my owl.png".into()));
        assert_eq!(read_pasted_text("file:///home/a/my%20owl.png"), PastedText::Path("/home/a/my owl.png".into()));
        assert_eq!(read_pasted_text("# comment\nfile:///x.png"), PastedText::Path("/x.png".into()));
        assert!(matches!(read_pasted_text("https://example.com/owl.png"), PastedText::Link(_)));
        assert!(matches!(read_pasted_text("www.example.com/owl.png"), PastedText::Link(_)));
        assert!(matches!(read_pasted_text("a cartoon owl"), PastedText::Words(_)));
        // Prices and maths stay words, not paths or links.
        assert!(matches!(read_pasted_text("$4.99 / 2"), PastedText::Words(_)));
        assert!(matches!(read_pasted_text("1/2 of the owl"), PastedText::Words(_)));
        assert_eq!(read_pasted_text("  \n "), PastedText::Empty);
        assert!(is_picture_link("https://example.com/images/owl.PNG?size=2"));
        assert!(!is_picture_link("https://example.com/gallery/owl"));
        assert_eq!(read_pasted_text("```\n/x.png\n```"), PastedText::Path("/x.png".into()));
    }

    #[test]
    fn svg_drawings_open() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("logo.svg");
        assert!(PICTURE_KINDS.contains("SVG"));
        std::fs::write(&p, r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect width="200" height="100" fill="#f00"/></svg>"##).unwrap();
        let img = load_picture(&p).unwrap();
        assert_eq!((img.width(), img.height()), (800, 400)); // at most 4x
        assert_eq!(img.get_pixel(10, 10).0, [255, 0, 0, 255]);
        // A PNG named .jpg still opens by its content.
        let q = dir.path().join("misnamed.jpg");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 255, 255])).save_with_format(&q, image::ImageFormat::Png).unwrap();
        assert!(load_picture(&q).is_ok());
        assert!(load_picture(&dir.path().join("none.png")).is_err());
        assert!(decode_picture_bytes(b"<!DOCTYPE html><html>").unwrap_err().contains("web page"));
    }

    #[test]
    fn unreadable_files_get_their_own_fix() {
        let heic = [&[0, 0, 0, 24][..], b"ftypheic", &[0; 8]].concat();
        assert!(unreadable_file_message(Path::new("/t/IMG_1.HEIC"), &heic).contains("iPhone"));
        assert!(unreadable_file_message(Path::new("/t/photo.jpg"), &heic).contains("iPhone"));
        assert!(unreadable_file_message(Path::new("/t/a.pdf"), b"%PDF-1.4").contains("PDF"));
        assert!(unreadable_file_message(Path::new("/t/a.svg"), b"<svg xmlns").contains("SVG"));
        assert!(unreadable_file_message(Path::new("/t/a.xlsx"), b"PK").contains("document"));
        assert!(unreadable_file_message(Path::new("/t/a.xyz"), b"??").contains(PICTURE_KINDS));
    }
}
