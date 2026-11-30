//! Filament suggestions for a model's printed colours (see `sf_core::filament`), and the
//! user's preferences for them, kept in `dirs::config_dir()/fushion/filaments.json`.

use anyhow::{Context, Result};
use sf_core::filament::{self, FilamentPrefs, SpoolPlan, Suggestion, WantedColour};
use sf_core::{Model, Palette};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How many filaments to suggest per colour.
pub const PER_COLOUR: usize = 3;

/// Where the preferences live.
pub fn prefs_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("fushion").join("filaments.json")
}

/// The saved preferences (the defaults when there are none, or they can't be read).
pub fn load_prefs() -> FilamentPrefs {
    std::fs::read_to_string(prefs_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Saves the preferences.
pub fn save_prefs(prefs: &FilamentPrefs) -> Result<()> {
    let path = prefs_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(prefs)?).with_context(|| format!("writing {}", path.display()))
}

/// One printed colour: its suggestions and how much of it the model prints.
#[derive(Clone, Debug)]
pub struct ColourFilaments {
    pub suggestion: Suggestion,
    /// Printed parts in this colour.
    pub parts: usize,
    /// Solid-PLA weight of those parts, g (0 when not known).
    pub grams: f64,
}

/// Suggestions for colours given as `(name, parts, grams)`, biggest first.
pub fn for_colours(palette: &Palette, colours: &BTreeMap<String, (usize, f64)>, prefs: &FilamentPrefs) -> Vec<ColourFilaments> {
    let mut out: Vec<ColourFilaments> = colours
        .iter()
        .filter_map(|(name, &(parts, grams))| {
            let rgb = palette.resolve(name).map(|c| palette.rgb(c))?;
            Some(ColourFilaments { suggestion: filament::suggest(name, rgb, prefs, PER_COLOUR), parts, grams })
        })
        .collect();
    out.sort_by(|a, b| b.grams.total_cmp(&a.grams).then(b.parts.cmp(&a.parts)).then(a.suggestion.colour.cmp(&b.suggestion.colour)));
    out
}

/// Suggestions for every colour `model` prints (printed bricks and details), most parts
/// first. Weights are not known from the model alone (0).
pub fn for_model(model: &Model, palette: &Palette, prefs: &FilamentPrefs) -> Vec<ColourFilaments> {
    let mut colours: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for p in model.placements.iter().filter(|p| p.custom.is_some()) {
        colours.entry(palette.name(p.color)).or_default().0 += 1;
    }
    let mut out = for_colours(palette, &colours, prefs);
    out.sort_by(|a, b| b.parts.cmp(&a.parts).then(a.suggestion.colour.cmp(&b.suggestion.colour)));
    out
}

/// The spools to buy for these colours (see `sf_core::filament::plan_spools`), weighed by
/// grams where known, else by parts.
pub fn plan(list: &[ColourFilaments], prefs: &FilamentPrefs) -> SpoolPlan {
    let by_grams = list.iter().all(|c| c.grams > 0.0);
    let wanted: Vec<WantedColour> = list
        .iter()
        .map(|c| WantedColour {
            name: c.suggestion.colour.clone(),
            rgb: c.suggestion.rgb,
            amount: if by_grams { c.grams } else { c.parts as f64 },
        })
        .collect();
    filament::plan_spools(&wanted, prefs)
}

/// `spools.csv`: the spools to buy and the colours each prints.
pub fn spools_csv(plan: &SpoolPlan, by_grams: bool) -> String {
    let field = |s: &str| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = format!("# {}\n", filament::ATTRIBUTION);
    out.push_str(&format!(
        "spool,brand,filament,material,filament_hex,{},prints,link\n",
        if by_grams { "grams_pla" } else { "parts" }
    ));
    for (k, sp) in plan.spools.iter().enumerate() {
        let f = sp.filament;
        let prints: Vec<String> = sp.colours.iter().map(|(n, d)| format!("{n} (dE {d:.1})")).collect();
        out.push_str(&format!(
            "{},{},{},{},{},{:.0},{},{}\n",
            k + 1,
            field(&f.brand),
            field(&f.name),
            field(&f.material),
            f.hex(),
            sp.amount,
            field(&prints.join("; ")),
            field(&f.url)
        ));
    }
    out
}

/// `filaments.csv`: per colour, the pick (if any) and the closest filaments.
pub fn csv(list: &[ColourFilaments]) -> String {
    let field = |s: &str| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = format!("# {}\n", filament::ATTRIBUTION);
    out.push_str("colour,colour_hex,parts,grams_pla,choice,brand,filament,material,filament_hex,delta_e,closeness,link\n");
    for c in list {
        let s = &c.suggestion;
        let hex = format!("#{:02X}{:02X}{:02X}", s.rgb[0], s.rgb[1], s.rgb[2]);
        let mut rows: Vec<(String, &filament::Match)> = Vec::new();
        if let Some(p) = &s.picked {
            rows.push(("picked".into(), p));
        }
        for (k, m) in s.matches.iter().enumerate() {
            rows.push((format!("match {}", k + 1), m));
        }
        if let Some(a) = &s.any_brand {
            rows.push(("any brand".into(), a));
        }
        for (choice, m) in rows {
            let f = m.filament;
            out.push_str(&format!(
                "{},{hex},{},{:.0},{choice},{},{},{},{},{:.1},{},{}\n",
                field(&s.colour),
                c.parts,
                c.grams,
                field(&f.brand),
                field(&f.name),
                field(&f.material),
                f.hex(),
                m.delta_e,
                m.closeness(),
                field(&f.url)
            ));
        }
    }
    out
}
