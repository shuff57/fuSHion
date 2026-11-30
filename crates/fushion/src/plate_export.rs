//! Attach material colors and the selected spool list to a verified R05 plate.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{BufWriter, Read, Write},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const MODEL: &str = "3D/3dmodel.model";
const FILAMENTS: &str = "Metadata/fushion-filaments.json";

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PlateMaterial {
    pub rgb: [u8; 3],
    pub filament: Option<Spool>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Spool {
    pub id: u32,
    pub brand: String,
    pub name: String,
    pub material: String,
}

pub(crate) fn save(
    source: &Path,
    dest: &Path,
    parts: &BTreeMap<String, PlateMaterial>,
) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(source)?)?;
    let mut model = String::new();
    archive.by_name(MODEL)?.read_to_string(&mut model)?;

    // Orca reads one color per group and uses each object's pid for its filament slot.
    // IDs 1–44 belong to the printable parts. Leave their triangles and build transforms intact.
    let colors: BTreeSet<_> = parts.values().map(|material| material.rgb).collect();
    let ids: BTreeMap<_, _> = colors
        .into_iter()
        .enumerate()
        .map(|(index, rgb)| (rgb, 100 + index))
        .collect();
    let folder = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    {
        let mut output = ZipWriter::new(BufWriter::new(temp.as_file_mut()));
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name()?.into_owned();
            output.start_file(&name, options)?;
            if name == MODEL {
                let (head, resources) = model
                    .split_once("<resources>")
                    .context("Missing 3MF resources")?;
                write!(output, "{head}<resources>")?;
                for ([r, g, b], id) in &ids {
                    write!(
                        output,
                        "<m:colorgroup id=\"{id}\"><m:color color=\"#{r:02X}{g:02X}{b:02X}\"/></m:colorgroup>"
                    )?;
                }
                let mut objects = resources.split("<object ");
                output.write_all(objects.next().unwrap_or_default().as_bytes())?;
                let mut found = BTreeSet::new();
                for object in objects {
                    let (tag, rest) = object.split_once('>').context("Incomplete 3MF object")?;
                    let (_, name) = tag.split_once(" name=\"").context("Unnamed print part")?;
                    let (name, _) = name.split_once('"').context("Incomplete 3MF part name")?;
                    let material = parts
                        .get(name)
                        .with_context(|| format!("Missing filament assignment for {name}"))?;
                    let id = ids[&material.rgb];
                    ensure!(found.insert(name), "Duplicate print object {name}");
                    write!(output, "<object {tag} pid=\"{id}\" pindex=\"0\">{rest}")?;
                }
                ensure!(
                    found.len() == parts.len(),
                    "3MF object count differs from the print setup"
                );
            } else if name == "[Content_Types].xml" {
                let mut types = String::new();
                entry.read_to_string(&mut types)?;
                let (head, tail) = types
                    .split_once("</Types>")
                    .context("Invalid 3MF content types")?;
                write!(
                    output,
                    "{head}<Default Extension=\"json\" ContentType=\"application/json\"/></Types>{tail}"
                )?;
            } else {
                std::io::copy(&mut entry, &mut output)?;
            }
        }
        output.start_file(FILAMENTS, options)?;
        serde_json::to_writer_pretty(&mut output, parts)?;
        output.finish()?.flush()?;
    }
    temp.persist(dest)?;
    Ok(())
}
