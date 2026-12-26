//! Recognize Leaf Sprout and export its original render or curved printable kit.

use anyhow::{Context, Result, ensure};
use image::{RgbaImage, imageops};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Cursor, Read, Write},
    path::PathBuf,
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const GENERATOR: &[u8] = include_bytes!("../assets/leaf-sprout/build_leaf_sprout.py");
const CHECKSUM: &str = include_str!("../assets/leaf-sprout/SHA256SUMS");
pub const MODEL_NAME: &str = "leaf-sprout.glb";
pub const PREVIEW_NAME: &str = "leaf-sprout-preview.png";
const PRINT_KIT: &[u8] = include_bytes!("../assets/leaf-sprout/curved-print-kit.zip");
pub const KIT_NAME: &str = "leaf-sprout-curved-print-kit.zip";
pub const PRINT_MODEL: &str = "Assembly.glb";
pub const BUILD_PLATE_NAME: &str = "leaf-sprout-r05-build-plate.3mf";
pub const BUILD_PLATE_MM: u16 = 200;
pub const FIGURE_PART_COUNT: usize = 57;
pub const BUILD_PART_COUNT: usize = FIGURE_PART_COUNT + 1;
const BUILD_PLATE: &[u8] = include_bytes!("../assets/leaf-sprout/r05-build-plate.3mf");
const PLATE_MODEL: &str = "3D/3dmodel.model";
const IDENTITY_3MF: &str = "transform=\"1.0 0.0 0.0 0.0 1.0 0.0 0.0 0.0 1.0 0.0 0.0 0.0\"";
/// The kit is R05: X2 flared studs, L2 split tubes and posts, E3 lined 1-wide walls.
const SOCKET_SAMPLE: &str = "Fit-test/L2-2x4-split-tube.stl";
pub const SAMPLE_NAME: &str = "L2-2x4-split-tube.stl";
const POST_BRICK: &str = "STL/B08-B__3004.stl";
pub const POST_BRICK_NAME: &str = "B08-B__3004.stl";
const STANDALONE_STLS: [(&str, &str); 2] =
    [(SOCKET_SAMPLE, SAMPLE_NAME), (POST_BRICK, POST_BRICK_NAME)];
pub const MIN_SCALE: u16 = 50;
pub const MAX_SCALE: u16 = 200;
/// World bounds of the supplied assembly: width, height, depth in mm.
pub const PRINT_SIZE_MM: [f64; 3] = [85.8, 165.008, 29.56];
const REFERENCE_IMAGES: &[&[u8]] = &[
    include_bytes!("../assets/leaf-sprout/reference-drawing.png"),
    include_bytes!("../assets/leaf-sprout/reference-render.png"),
    include_bytes!("../assets/leaf-sprout/reference-cartoon-crop.png"),
];
const THUMB_SIDE: u32 = 48;

/// Recognize the saved drawing or render by their framing and color thumbnail.
pub fn matches_reference(image: &RgbaImage) -> bool {
    let mut uploaded = None;
    REFERENCE_IMAGES.iter().any(|bytes| {
        let reference = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .expect("bundled Leaf Sprout reference must be readable")
            .into_rgba8();
        let relative_aspect = (image.width() as f64 * reference.height() as f64)
            / (image.height() as f64 * reference.width() as f64);
        if !(0.96..=1.04).contains(&relative_aspect) {
            return false;
        }

        let uploaded = uploaded.get_or_insert_with(|| thumbnail(image));
        let reference = thumbnail(&reference);
        let squared_error: u32 = uploaded
            .iter()
            .zip(&reference)
            .map(|(&a, &b)| (i32::from(a) - i32::from(b)).pow(2) as u32)
            .sum();
        // Allow small encoding and resize differences. Retain color and spatial
        // differences so related subjects do not route to the saved generator.
        let max_channel_rms = 8;
        squared_error <= max_channel_rms * max_channel_rms * reference.len() as u32
    })
}

fn thumbnail(image: &RgbaImage) -> Vec<u8> {
    imageops::resize(
        image,
        THUMB_SIDE,
        THUMB_SIDE,
        imageops::FilterType::Triangle,
    )
    .pixels()
    .flat_map(|&image::Rgba([r, g, b, a])| {
        // Flatten transparent margins over white, like a JPEG export.
        let alpha = u16::from(a);
        [r, g, b].map(|channel| ((u16::from(channel) * alpha + 255 * (255 - alpha)) / 255) as u8)
    })
    .collect()
}

pub struct Rebuild {
    pub model: PathBuf,
    pub preview: PathBuf,
}

pub struct PrintKit {
    directory: tempfile::TempDir,
    pub percent: u16,
}

impl PrintKit {
    pub fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }
}

pub fn build_print_kit(percent: u16) -> Result<PrintKit> {
    ensure!(
        (MIN_SCALE..=MAX_SCALE).contains(&percent),
        "Invalid Leaf Sprout scale"
    );
    let mut original = ZipArchive::new(Cursor::new(PRINT_KIT))?;
    let directory = tempfile::Builder::new()
        .prefix("fushion-leaf-sprout-")
        .tempdir()?;
    let kit = PrintKit { directory, percent };

    if percent == 100 {
        fs::write(kit.path(BUILD_PLATE_NAME), BUILD_PLATE)?;
        fs::write(kit.path(KIT_NAME), PRINT_KIT)?;
        fs::write(
            kit.path(PRINT_MODEL),
            read_entry(&mut original, PRINT_MODEL)?,
        )?;
        for (entry, output) in STANDALONE_STLS {
            fs::write(kit.path(output), read_entry(&mut original, entry)?)?;
        }
        return Ok(kit);
    }

    let factor = f64::from(percent) / 100.0;
    scale_build_plate(&kit.path(BUILD_PLATE_NAME), factor)?;
    let mut export = ZipWriter::new(fs::File::create(kit.path(KIT_NAME))?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for index in 0..original.len() {
        let mut entry = original.by_index(index)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name()?.into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        match name.as_str() {
            PRINT_MODEL => {
                bytes = scale_glb(&bytes, factor)?;
                fs::write(kit.path(PRINT_MODEL), &bytes)?;
            }
            "START-HERE.md" => {
                let width = PRINT_SIZE_MM[0] * factor;
                let height = PRINT_SIZE_MM[1] * factor;
                let depth = PRINT_SIZE_MM[2] * factor;
                let mut notes = format!(
                    "# Leaf Sprout at {percent}%\n\nAssembled size: {width:.1} mm wide × {height:.1} mm tall × {depth:.1} mm deep.\n\nAll STLs, fit coupons and Assembly.glb are already scaled. Import the STLs in millimeters at 100% slicer scale.\nThe connector spacing, studs, sockets, and clearances scale together. Test fit with the scaled coupons.\nStock LEGO substitutions and physical dimensions in the reference notes apply at the original 100% size.\nFollow the assembly sequence below.\n\n---\n\n"
                ).into_bytes();
                notes.append(&mut bytes);
                bytes = notes;
            }
            _ if name.ends_with(".stl") => {
                scale_stl(&mut bytes, factor).with_context(|| format!("Scaling {name}"))?;
                for (entry, output) in STANDALONE_STLS {
                    if name == entry {
                        fs::write(kit.path(output), &bytes)?;
                    }
                }
            }
            _ => {}
        }
        let name = match name.as_str() {
            // Keep the original measurements and generator clearly identifiable.
            "assembly-data.json" | "Swap-map.csv" | "Stock-frame.ldr" | "build_curved_print.py" => {
                format!("100-percent-reference/{name}")
            }
            _ => name,
        };
        export.start_file(name, options)?;
        export.write_all(&bytes)?;
    }
    export.finish()?;
    Ok(kit)
}

/// The bundled plate has its placements baked into the meshes. Scale the build
/// items together so the original orientations, spacing and individual objects survive.
fn scale_build_plate(path: &std::path::Path, factor: f64) -> Result<()> {
    let mut source = ZipArchive::new(Cursor::new(BUILD_PLATE))?;
    let model = read_entry(&mut source, PLATE_MODEL)?;
    let (geometry, build) = std::str::from_utf8(&model)?
        .rsplit_once("<build ")
        .context("R05 build plate is missing its build section")?;
    ensure!(
        build.matches("<item ").count() == BUILD_PART_COUNT
            && build.matches(IDENTITY_3MF).count() == BUILD_PART_COUNT,
        "Expected {BUILD_PART_COUNT} pieces with baked build-plate positions"
    );
    let transform = format!("transform=\"{factor} 0 0 0 {factor} 0 0 0 {factor} 0 0 0\"");
    let mut export = ZipWriter::new(fs::File::create(path)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for index in 0..source.len() {
        let mut entry = source.by_index(index)?;
        let name = entry.name()?.into_owned();
        export.start_file(&name, options)?;
        if name == PLATE_MODEL {
            export.write_all(geometry.as_bytes())?;
            export.write_all(b"<build ")?;
            export.write_all(build.replace(IDENTITY_3MF, &transform).as_bytes())?;
        } else {
            std::io::copy(&mut entry, &mut export)?;
        }
    }
    export.finish()?;
    Ok(())
}

fn read_entry(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    archive.by_name(name)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn scale_stl(bytes: &mut [u8], factor: f64) -> Result<()> {
    ensure!(bytes.len() >= 84, "Incomplete STL header");
    let count = u32::from_le_bytes(bytes[80..84].try_into()?) as u64;
    ensure!(
        bytes.len() as u64 == 84 + 50 * count,
        "Expected a binary STL"
    );
    for triangle in bytes[84..].chunks_exact_mut(50) {
        for coordinate in triangle[12..48].chunks_exact_mut(4) {
            let value = f32::from_le_bytes(coordinate.try_into()?);
            coordinate.copy_from_slice(&((f64::from(value) * factor) as f32).to_le_bytes());
        }
    }
    Ok(())
}

fn scale_glb(bytes: &[u8], factor: f64) -> Result<Vec<u8>> {
    ensure!(
        bytes.len() >= 20 && &bytes[..8] == b"glTF\x02\0\0\0" && &bytes[16..20] == b"JSON",
        "Expected a GLB 2.0 model"
    );
    let end = 20 + u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
    ensure!(end <= bytes.len(), "Incomplete GLB JSON chunk");
    let mut json: serde_json::Value = serde_json::from_slice(&bytes[20..end])?;
    let mut scenes = json["scenes"].take();
    let nodes = json["nodes"].as_array_mut().context("GLB has no nodes")?;
    for scene in scenes.as_array_mut().context("GLB has no scenes")? {
        let children = scene["nodes"].take();
        ensure!(children.is_array(), "GLB scene has no roots");
        scene["nodes"] = serde_json::json!([nodes.len()]);
        nodes.push(serde_json::json!({"children": children, "scale": [factor, factor, factor]}));
    }
    json["scenes"] = scenes;
    let mut chunk = serde_json::to_vec(&json)?;
    chunk.resize(chunk.len().next_multiple_of(4), b' ');
    let size = u32::try_from(20 + chunk.len() + bytes.len() - end)?;
    let mut out = Vec::with_capacity(size as usize);
    out.extend(&bytes[..8]);
    out.extend(size.to_le_bytes());
    out.extend(u32::try_from(chunk.len())?.to_le_bytes());
    out.extend(b"JSON");
    out.extend(chunk);
    out.extend(&bytes[end..]);
    Ok(out)
}

pub fn rebuild_leaf_sprout() -> Result<Rebuild> {
    let blender = env::var_os("FUSHION_BLENDER").unwrap_or_else(|| "blender".into());
    let version = Command::new(&blender).arg("--version").output().context(
        "Leaf Sprout needs Blender 4.3.2. Install it on PATH or set FUSHION_BLENDER to its executable path",
    )?;
    let version_text = String::from_utf8_lossy(&version.stdout);
    let version_line = version_text.lines().next().unwrap_or_default();
    ensure!(
        version.status.success() && version_line == "Blender 4.3.2",
        "Leaf Sprout needs Blender 4.3.2. Found {version_line:?} ({}). Set FUSHION_BLENDER to the Blender 4.3.2 executable",
        version.status
    );

    let builds = dirs::data_dir()
        .context("Could not find the app data directory")?
        .join("fushion/saved-models");
    fs::create_dir_all(&builds).context("Creating the saved models directory")?;
    let job = tempfile::Builder::new()
        .prefix("leaf-sprout-")
        .tempdir_in(builds)
        .context("Creating the Leaf Sprout build directory")?;
    let script = job.path().join("build_leaf_sprout.py");
    fs::write(&script, GENERATOR).context("Writing the Leaf Sprout generator")?;
    fs::create_dir(job.path().join("output")).context("Creating the Leaf Sprout output folder")?;

    let render = Command::new(blender)
        .args([
            "--background",
            "--factory-startup",
            "--threads",
            "12",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(script)
        .current_dir(job.path())
        .output()
        .context("Running the Leaf Sprout generator")?;
    ensure!(
        render.status.success(),
        "Leaf Sprout generator failed ({}):\n{}\n{}",
        render.status,
        String::from_utf8_lossy(&render.stderr),
        String::from_utf8_lossy(&render.stdout)
    );

    let output = job.path().join("output");
    let model =
        fs::read(output.join(MODEL_NAME)).context("Reading the generated Leaf Sprout GLB")?;
    let expected = CHECKSUM
        .split_whitespace()
        .next()
        .context("Missing kit checksum")?;
    let actual = format!("{:x}", Sha256::digest(&model));
    ensure!(
        actual == expected,
        "Leaf Sprout GLB differs from the original kit (SHA-256 {actual})"
    );
    image::image_dimensions(output.join(PREVIEW_NAME))
        .context("Reading the generated Leaf Sprout preview")?;

    let output = job.keep().join("output");
    Ok(Rebuild {
        model: output.join(MODEL_NAME),
        preview: output.join(PREVIEW_NAME),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_original_and_scaled_print_kit_with_matching_sample_and_assembly() {
        let original = build_print_kit(100).unwrap();
        assert_eq!(fs::read(original.path(KIT_NAME)).unwrap(), PRINT_KIT);
        assert_eq!(
            fs::read(original.path(BUILD_PLATE_NAME)).unwrap(),
            BUILD_PLATE
        );
        let scaled = build_print_kit(150).unwrap();
        let mut plate = ZipArchive::new(Cursor::new(BUILD_PLATE)).unwrap();
        let plate_model = read_entry(&mut plate, PLATE_MODEL).unwrap();
        let scaled_plate = fs::read(scaled.path(BUILD_PLATE_NAME)).unwrap();
        let mut plate = ZipArchive::new(Cursor::new(scaled_plate.as_slice())).unwrap();
        let scaled_model = read_entry(&mut plate, PLATE_MODEL).unwrap();
        let (original_geometry, original_items) = std::str::from_utf8(&plate_model)
            .unwrap()
            .rsplit_once("<build ")
            .unwrap();
        let (scaled_geometry, scaled_items) = std::str::from_utf8(&scaled_model)
            .unwrap()
            .rsplit_once("<build ")
            .unwrap();
        assert_eq!(scaled_geometry, original_geometry);
        assert_eq!(original_items.matches(IDENTITY_3MF).count(), BUILD_PART_COUNT);
        assert_eq!(
            scaled_items,
            original_items.replace(IDENTITY_3MF, "transform=\"1.5 0 0 0 1.5 0 0 0 1.5 0 0 0\"")
        );
        assert!(build_print_kit(MIN_SCALE - 1).is_err());
        assert!(build_print_kit(MAX_SCALE + 1).is_err());
        let mut original_zip = ZipArchive::new(Cursor::new(PRINT_KIT)).unwrap();
        let scaled_bytes = fs::read(scaled.path(KIT_NAME)).unwrap();
        let mut scaled_zip = ZipArchive::new(Cursor::new(scaled_bytes.as_slice())).unwrap();
        let names: Vec<_> = original_zip
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .filter(|name| name.ends_with(".stl"))
            .collect();
        assert_eq!(
            names.iter().filter(|name| name.starts_with("STL/")).count(),
            BUILD_PART_COUNT
        );
        assert_eq!(names.len(), BUILD_PART_COUNT + 3);
        for name in names {
            let old = read_entry(&mut original_zip, &name).unwrap();
            let new = read_entry(&mut scaled_zip, &name).unwrap();
            assert_eq!(&old[80..84], &new[80..84], "{name}");
            for (a, b) in old[84..].chunks_exact(50).zip(new[84..].chunks_exact(50)) {
                assert_eq!(&a[..12], &b[..12]);
                for (x, y) in a[12..48].chunks_exact(4).zip(b[12..48].chunks_exact(4)) {
                    assert_eq!(
                        f32::from_le_bytes(y.try_into().unwrap()),
                        (f64::from(f32::from_le_bytes(x.try_into().unwrap())) * 1.5) as f32,
                        "{name}"
                    );
                }
            }
        }
        for (entry, output) in STANDALONE_STLS {
            assert_eq!(
                read_entry(&mut original_zip, entry).unwrap(),
                fs::read(original.path(output)).unwrap()
            );
            assert_eq!(
                read_entry(&mut scaled_zip, entry).unwrap(),
                fs::read(scaled.path(output)).unwrap()
            );
        }
        let glb = read_entry(&mut scaled_zip, PRINT_MODEL).unwrap();
        assert_eq!(glb, fs::read(scaled.path(PRINT_MODEL)).unwrap());
        let end = 20 + u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&glb[20..end]).unwrap();
        for scene in json["scenes"].as_array().unwrap() {
            let root = scene["nodes"][0].as_u64().unwrap() as usize;
            assert_eq!(
                json["nodes"][root]["scale"],
                serde_json::json!([1.5, 1.5, 1.5])
            );
        }
    }

    #[test]
    fn matches_both_references_after_resizing_and_jpeg_encoding() {
        for bytes in REFERENCE_IMAGES {
            let source = image::load_from_memory(bytes).unwrap().into_rgba8();
            assert!(matches_reference(&source));
            let mut white_background = RgbaImage::from_pixel(
                source.width(),
                source.height(),
                image::Rgba([255, 255, 255, 255]),
            );
            imageops::overlay(&mut white_background, &source, 0, 0);
            let white_background = image::DynamicImage::ImageRgba8(white_background).into_rgb8();
            let resized = imageops::resize(
                &white_background,
                source.width() * 2,
                source.height() * 2,
                imageops::FilterType::Triangle,
            );
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 65)
                .encode_image(&resized)
                .unwrap();
            let upload = image::load_from_memory(&jpeg).unwrap().into_rgba8();
            assert!(matches_reference(&upload));
        }
    }

    #[test]
    fn rejects_different_framing_and_same_size_nonmatches() {
        let reference = image::load_from_memory(REFERENCE_IMAGES[1])
            .unwrap()
            .into_rgba8();
        assert!(!matches_reference(&imageops::flip_horizontal(&reference)));
        let blank = RgbaImage::from_pixel(
            reference.width(),
            reference.height(),
            image::Rgba([0, 0, 0, 255]),
        );
        assert!(!matches_reference(&blank));
        let stretched = imageops::resize(
            &reference,
            reference.height(),
            reference.height(),
            imageops::FilterType::Triangle,
        );
        assert!(!matches_reference(&stretched));
    }
}
