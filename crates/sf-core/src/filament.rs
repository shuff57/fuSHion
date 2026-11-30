//! Filament suggestions: for each colour a model prints in, the closest real filaments.
//!
//! The library is a bundled snapshot of [FilamentColors.xyz](https://filamentcolors.xyz),
//! which photographs printed swatches of thousands of filaments and measures their colour
//! (CC BY 4.0; refresh it with `scripts/refresh_filaments.py`). Colours are compared in
//! CIELAB by CIEDE2000, the same difference [`crate::color::Palette::nearest`] uses: under
//! about 2 the two look the same, under 5 close, past 10 clearly different.
//!
//! [`FilamentPrefs`] narrows the suggestions: preferred brands (none: any brand), material
//! families (PLA by default) and plain finishes only (no silk, glitter, glow, wood, marble,
//! translucent…). A colour can also have a filament picked for it, which then comes first.

use crate::color::{ciede2000, parse_hex, srgb_to_lab};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// The bundled snapshot (CSV with a `#` credit line first).
const DATA: &str = include_str!("../data/filaments.csv");

/// The credit the snapshot's licence (CC BY 4.0) asks for.
pub const ATTRIBUTION: &str =
    "Filament colours measured by FilamentColors.xyz (filamentcolors.xyz), CC BY 4.0.";

/// Words in a filament's name or material that mark a special finish.
const SPECIAL: &[&str] = &[
    "silk", "glow", "glitter", "glitzer", "sparkl", "twinkl", "shimmer", "pearl", "galaxy",
    "marble", "wood", "rainbow", "dual", "tri-color", "tricolor", "translucent", "transparent",
    "clear", "metal", "chameleon", "shift", "neon", "fluorescent", "starry", "carbon", "stone",
    "crystal", "luminous", "phosphor", "uv color", "color change", "colour change",
];
/// Transmission distance (HueForge TD, mm) past which a filament counts as translucent:
/// opaque colours measure about 0.4–3, glow-in-the-dark 11, clear 100.
pub const TRANSLUCENT_TD: f64 = 6.0;

/// One filament of the library.
#[derive(Clone, Debug, PartialEq)]
pub struct Filament {
    /// FilamentColors.xyz swatch id.
    pub id: u32,
    pub brand: String,
    /// The maker's colour name.
    pub name: String,
    /// Material as sold ("PLA", "PLA Matte", "PETG"…).
    pub material: String,
    /// Material family ("PLA", "PETG", "ABS / ASA", "TPU / TPE", "Exotics").
    pub family: String,
    /// The swatch's colour.
    pub rgb: [u8; 3],
    /// Measured CIELAB (from `rgb` when the library has no measurement).
    pub lab: [f64; 3],
    /// The maker's page, or the swatch's page on FilamentColors.xyz.
    pub url: String,
    /// Measured transmission distance (HueForge TD), mm, if known: how far light gets in.
    pub td: Option<f64>,
}

impl Filament {
    /// `#RRGGBB`.
    pub fn hex(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.rgb[0], self.rgb[1], self.rgb[2])
    }

    /// "Brand Name (Material)".
    pub fn label(&self) -> String {
        format!("{} {} ({})", self.brand, self.name, self.material)
    }

    /// A special finish (silk, glitter, translucent…), by its name or material, or
    /// translucent by its measured transmission distance.
    pub fn special(&self) -> bool {
        let s = format!("{} {}", self.name, self.material).to_lowercase();
        SPECIAL.iter().any(|w| s.contains(w)) || self.td.is_some_and(|td| td > TRANSLUCENT_TD)
    }
}

/// Every filament in the bundled snapshot.
pub fn library() -> &'static [Filament] {
    static LIB: OnceLock<Vec<Filament>> = OnceLock::new();
    LIB.get_or_init(|| parse(DATA))
}

/// A filament by its swatch id.
pub fn by_id(id: u32) -> Option<&'static Filament> {
    library().iter().find(|f| f.id == id)
}

/// Splits one CSV line (quotes allowed).
fn fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn parse(data: &str) -> Vec<Filament> {
    let mut lines = data.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    let Some(head) = lines.next() else { return Vec::new() };
    let head = fields(head);
    let col = |name: &str| head.iter().position(|h| h == name);
    let (Some(id), Some(brand), Some(name), Some(material), Some(family), Some(hex)) =
        (col("id"), col("brand"), col("name"), col("material"), col("family"), col("hex"))
    else {
        return Vec::new();
    };
    let (l, a, b, url, td) = (col("lab_l"), col("lab_a"), col("lab_b"), col("url"), col("td"));
    lines
        .filter_map(|line| {
            let f = fields(line);
            let get = |k: usize| f.get(k).map(String::as_str).unwrap_or("");
            let rgb = parse_hex(get(hex))?;
            let num = |k: Option<usize>| k.and_then(|k| get(k).parse::<f64>().ok());
            let lab = match (num(l), num(a), num(b)) {
                (Some(l), Some(a), Some(b)) => [l, a, b],
                _ => srgb_to_lab(rgb),
            };
            Some(Filament {
                id: get(id).parse().ok()?,
                brand: get(brand).to_string(),
                name: get(name).to_string(),
                material: get(material).to_string(),
                family: get(family).to_string(),
                rgb,
                lab,
                url: url.map(|k| get(k).to_string()).unwrap_or_default(),
                td: num(td),
            })
        })
        .collect()
}

fn pla() -> BTreeSet<String> {
    ["PLA".to_string()].into_iter().collect()
}

fn yes() -> bool {
    true
}

/// Which filaments to suggest, and the ones picked by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilamentPrefs {
    /// Preferred brands; none means any brand.
    #[serde(default)]
    pub brands: BTreeSet<String>,
    /// Material families to suggest (default: PLA). None means any.
    #[serde(default = "pla")]
    pub families: BTreeSet<String>,
    /// Plain finishes only: no silk, glitter, glow, wood, marble, translucent…
    #[serde(default = "yes")]
    pub plain_only: bool,
    /// A filament (swatch id) picked by hand for a colour (by the colour's name).
    #[serde(default)]
    pub picks: BTreeMap<String, u32>,
    /// Most spools to buy (see [`plan_spools`]); `None`: as few as keep every colour within
    /// [`MERGE_TOLERANCE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_spools: Option<usize>,
}

impl Default for FilamentPrefs {
    fn default() -> Self {
        Self { brands: BTreeSet::new(), families: pla(), plain_only: true, picks: BTreeMap::new(), max_spools: None }
    }
}

impl FilamentPrefs {
    /// Passes the material and finish filters (brands aside).
    pub fn allows_kind(&self, f: &Filament) -> bool {
        (self.families.is_empty() || self.families.contains(&f.family)) && !(self.plain_only && f.special())
    }

    /// Passes every filter, brands included.
    pub fn allows(&self, f: &Filament) -> bool {
        self.allows_kind(f) && (self.brands.is_empty() || self.brands.contains(&f.brand))
    }
}

/// A filament and how far its colour is from the one wanted (CIEDE2000).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    pub filament: &'static Filament,
    pub delta_e: f64,
}

impl Match {
    /// How close, in words.
    pub fn closeness(&self) -> &'static str {
        closeness(self.delta_e)
    }
}

/// How close a colour difference looks: "same", "very close", "close", "similar", "far".
pub fn closeness(delta_e: f64) -> &'static str {
    match delta_e {
        d if d < 2.0 => "same",
        d if d < 3.5 => "very close",
        d if d < 6.0 => "close",
        d if d < 10.0 => "similar",
        _ => "far",
    }
}

/// The suggestions for one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    /// The colour's own name (as in the palette) and RGB.
    pub colour: String,
    pub rgb: [u8; 3],
    /// The hand-picked filament, if any.
    pub picked: Option<Match>,
    /// The closest filaments from the preferred brands (any brand when none are), best first.
    pub matches: Vec<Match>,
    /// The closest filament of any brand, when the preferred brands have nothing within
    /// 2 ΔE of it.
    pub any_brand: Option<Match>,
}

impl Suggestion {
    /// What to print this colour in: the pick, else the closest match.
    pub fn best(&self) -> Option<&Match> {
        self.picked.as_ref().or(self.matches.first())
    }
}

/// The `n` filaments `prefs` allows closest to `rgb`, best first.
pub fn closest(rgb: [u8; 3], prefs: &FilamentPrefs, n: usize) -> Vec<Match> {
    closest_where(rgb, n, |f| prefs.allows(f))
}

fn closest_where(rgb: [u8; 3], n: usize, keep: impl Fn(&Filament) -> bool) -> Vec<Match> {
    let lab = srgb_to_lab(rgb);
    let mut all: Vec<Match> = library()
        .iter()
        .filter(|f| keep(f))
        .map(|f| Match { filament: f, delta_e: ciede2000(lab, f.lab) })
        .collect();
    all.sort_by(|a, b| a.delta_e.total_cmp(&b.delta_e).then(a.filament.id.cmp(&b.filament.id)));
    // One per brand and name (a maker often lists the same colour in two lines).
    let mut seen = BTreeSet::new();
    all.retain(|m| seen.insert((m.filament.brand.clone(), m.filament.name.to_lowercase())));
    all.truncate(n);
    all
}

/// Suggestions for the colour `name` (`rgb`): its pick, the `n` closest allowed filaments,
/// and the closest of any brand when that is clearly closer.
pub fn suggest(name: &str, rgb: [u8; 3], prefs: &FilamentPrefs, n: usize) -> Suggestion {
    let lab = srgb_to_lab(rgb);
    let picked = prefs
        .picks
        .get(name)
        .and_then(|&id| by_id(id))
        .map(|f| Match { filament: f, delta_e: ciede2000(lab, f.lab) });
    let matches = closest(rgb, prefs, n);
    let any_brand = if prefs.brands.is_empty() {
        None
    } else {
        closest_where(rgb, 1, |f| prefs.allows_kind(f)).into_iter().next().filter(|a| {
            matches.first().is_none_or(|m| m.delta_e - a.delta_e > 2.0)
        })
    };
    Suggestion { colour: name.to_string(), rgb, picked, matches, any_brand }
}

/// Every brand in the library with how many filaments `prefs`' material and finish filters
/// leave it, most first.
pub fn brands(prefs: &FilamentPrefs) -> Vec<(String, usize)> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for f in library().iter().filter(|f| prefs.allows_kind(f)) {
        *count.entry(f.brand.as_str()).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = count.into_iter().map(|(b, n)| (b.to_string(), n)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    v
}

/// The material families in the library, with counts.
pub fn families() -> Vec<(String, usize)> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for f in library() {
        *count.entry(f.family.as_str()).or_default() += 1;
    }
    count.into_iter().map(|(b, n)| (b.to_string(), n)).collect()
}

// ---------------------------------------------------------------- spool plan

/// The largest colour difference the automatic spool plan accepts when it lets one spool
/// print several of the model's colours. Up to about 15 two colours are shades of one
/// colour (a lighter and a darker tan, a leaf and a moss green); past it they are different
/// colours (orange and red), which keep their own spools.
pub const MERGE_TOLERANCE: f64 = 15.0;
/// Closest filaments per colour kept as candidates for the plan.
const CANDIDATES: usize = 30;

/// One colour the model prints: its name, colour and how much of it (grams, or parts).
#[derive(Clone, Debug, PartialEq)]
pub struct WantedColour {
    pub name: String,
    pub rgb: [u8; 3],
    pub amount: f64,
}

/// One spool to buy and the model colours it prints.
#[derive(Clone, Debug, PartialEq)]
pub struct Spool {
    pub filament: &'static Filament,
    /// The colours it prints, each with its difference from the filament (CIEDE2000).
    pub colours: Vec<(String, f64)>,
    /// How much it prints (the colours' amounts added up).
    pub amount: f64,
}

/// The spools to buy for a model: as few as do the job, every colour printed in one of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpoolPlan {
    /// Biggest amount first.
    pub spools: Vec<Spool>,
    /// Chosen automatically (no `max_spools`).
    pub auto: bool,
    /// The largest colour difference in the plan.
    pub worst: f64,
    /// The colour difference averaged over the colours, weighted as the plan weighs them.
    pub mean: f64,
}

impl SpoolPlan {
    /// The spool that prints colour `name`, and how far off it is.
    pub fn spool_for(&self, name: &str) -> Option<(&Spool, f64)> {
        self.spools.iter().find_map(|s| s.colours.iter().find(|c| c.0 == name).map(|c| (s, c.1)))
    }
}

/// Chooses the spools to buy for `colours`: each colour is printed in the closest of the
/// chosen filaments, and the set is picked to keep the colour differences small, weighted
/// by how much of each colour is printed (every colour counts at least as much as an
/// average one, so a small detail is not ignored). A colour with a hand-picked filament
/// always gets that filament.
///
/// With `prefs.max_spools` the plan uses at most that many spools (never fewer than the
/// picks need). Without, it uses the fewest that keep every colour within
/// [`MERGE_TOLERANCE`], or, when the preferred brands can't get that close, within half a
/// unit of the best the library can do for each colour.
pub fn plan_spools(colours: &[WantedColour], prefs: &FilamentPrefs) -> SpoolPlan {
    let n = colours.len();
    if n == 0 {
        return SpoolPlan { spools: Vec::new(), auto: prefs.max_spools.is_none(), worst: 0.0, mean: 0.0 };
    }
    // Candidates: each colour's closest allowed filaments, and the picks.
    let mut cand: Vec<&'static Filament> = Vec::new();
    let add = |f: &'static Filament, cand: &mut Vec<&'static Filament>| {
        if !cand.iter().any(|c| c.id == f.id) {
            cand.push(f);
        }
    };
    let picked: Vec<Option<&'static Filament>> =
        colours.iter().map(|c| prefs.picks.get(&c.name).and_then(|&id| by_id(id))).collect();
    for (c, p) in colours.iter().zip(&picked) {
        if let Some(f) = p {
            add(f, &mut cand);
        }
        for m in closest(c.rgb, prefs, CANDIDATES) {
            add(m.filament, &mut cand);
        }
    }
    if cand.is_empty() {
        return SpoolPlan { spools: Vec::new(), auto: prefs.max_spools.is_none(), worst: 0.0, mean: 0.0 };
    }
    let labs: Vec<[f64; 3]> = colours.iter().map(|c| srgb_to_lab(c.rgb)).collect();
    let d: Vec<Vec<f64>> = labs.iter().map(|l| cand.iter().map(|f| ciede2000(*l, f.lab)).collect()).collect();
    let total: f64 = colours.iter().map(|c| c.amount.max(0.0)).sum();
    let w: Vec<f64> = colours
        .iter()
        .map(|c| if total > 0.0 { c.amount.max(0.0) / total + 1.0 / n as f64 } else { 1.0 })
        .collect();
    let pick_idx: Vec<Option<usize>> =
        picked.iter().map(|p| p.and_then(|f| cand.iter().position(|c| c.id == f.id))).collect();
    let mut forced: Vec<usize> = pick_idx.iter().flatten().copied().collect();
    forced.sort_unstable();
    forced.dedup();
    // Each colour's spool among `chosen`, and the plan's cost and worst difference.
    let assign = |chosen: &[usize]| -> (Vec<usize>, f64, f64) {
        let mut a = Vec::with_capacity(n);
        let (mut cost, mut worst) = (0.0, 0.0f64);
        for i in 0..n {
            let k = pick_idx[i].unwrap_or_else(|| {
                *chosen.iter().min_by(|&&x, &&y| d[i][x].total_cmp(&d[i][y])).expect("at least one spool")
            });
            cost += w[i] * d[i][k];
            worst = worst.max(d[i][k]);
            a.push(k);
        }
        (a, cost, worst)
    };
    // The best `k` spools: greedy, then swaps until none helps.
    let solve = |k: usize| -> Vec<usize> {
        let k = k.max(forced.len()).max(1).min(cand.len());
        let mut chosen = forced.clone();
        while chosen.len() < k {
            let best = (0..cand.len())
                .filter(|c| !chosen.contains(c))
                .min_by(|&x, &y| {
                    let mut a = chosen.clone();
                    a.push(x);
                    let mut b = chosen.clone();
                    b.push(y);
                    assign(&a).1.total_cmp(&assign(&b).1)
                })
                .expect("enough candidates");
            chosen.push(best);
        }
        for _ in 0..20 {
            let mut improved = false;
            for slot in forced.len()..chosen.len() {
                let now = assign(&chosen).1;
                let mut best: Option<(usize, f64)> = None;
                for c in (0..cand.len()).filter(|c| !chosen.contains(c)) {
                    let mut t = chosen.clone();
                    t[slot] = c;
                    let cost = assign(&t).1;
                    if cost < now - 1e-9 && best.is_none_or(|b| cost < b.1) {
                        best = Some((c, cost));
                    }
                }
                if let Some((c, _)) = best {
                    chosen[slot] = c;
                    improved = true;
                }
            }
            if !improved {
                break;
            }
        }
        chosen
    };
    let chosen = match prefs.max_spools {
        Some(k) => solve(k.min(n)),
        None => {
            // The best each colour can get on its own.
            let floor = (0..n).map(|i| d[i].iter().copied().fold(f64::MAX, f64::min)).fold(0.0, f64::max);
            let limit = MERGE_TOLERANCE.max(floor + 0.5);
            let mut out = solve(n);
            for k in forced.len().max(1)..=n {
                let c = solve(k);
                if assign(&c).2 <= limit {
                    out = c;
                    break;
                }
            }
            out
        }
    };
    let (a, cost, worst) = assign(&chosen);
    let mean = cost / w.iter().sum::<f64>();
    let mut spools: Vec<Spool> = Vec::new();
    for (i, &k) in a.iter().enumerate() {
        let f = cand[k];
        let pos = match spools.iter().position(|s| s.filament.id == f.id) {
            Some(p) => p,
            None => {
                spools.push(Spool { filament: f, colours: Vec::new(), amount: 0.0 });
                spools.len() - 1
            }
        };
        spools[pos].colours.push((colours[i].name.clone(), d[i][k]));
        spools[pos].amount += colours[i].amount.max(0.0);
    }
    spools.sort_by(|x, y| y.amount.total_cmp(&x.amount).then(x.filament.id.cmp(&y.filament.id)));
    SpoolPlan { spools, auto: prefs.max_spools.is_none(), worst, mean }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_loads() {
        let lib = library();
        assert!(lib.len() > 1500, "{}", lib.len());
        assert!(lib.iter().all(|f| !f.brand.is_empty() && !f.name.is_empty()));
        assert!(brands(&FilamentPrefs::default()).len() > 50);
        assert!(families().iter().any(|(f, _)| f == "PLA"));
    }

    #[test]
    fn suggestions_follow_preferences() {
        let mut prefs = FilamentPrefs::default();
        // A filament's own colour finds itself (or one that looks the same).
        let f = library().iter().find(|f| prefs.allows(f)).unwrap();
        let s = suggest("test", f.rgb, &prefs, 3);
        assert_eq!(s.matches.len(), 3);
        assert!(s.matches[0].delta_e < 2.0 + ciede2000(f.lab, srgb_to_lab(f.rgb)));
        assert!(s.matches.windows(2).all(|w| w[0].delta_e <= w[1].delta_e));
        assert!(s.matches.iter().all(|m| m.filament.family == "PLA" && !m.filament.special()));
        // One brand only.
        let brand = brands(&prefs)[0].0.clone();
        prefs.brands.insert(brand.clone());
        let s = suggest("test", [200, 40, 40], &prefs, 3);
        assert!(s.matches.iter().all(|m| m.filament.brand == brand));
        if let Some(a) = s.any_brand {
            assert!(a.delta_e + 2.0 < s.matches[0].delta_e);
        }
        // A pick comes first.
        prefs.picks.insert("test".into(), f.id);
        assert_eq!(suggest("test", [200, 40, 40], &prefs, 3).best().unwrap().filament.id, f.id);
    }

    fn wanted(name: &str, hex: &str, amount: f64) -> WantedColour {
        WantedColour { name: name.into(), rgb: parse_hex(hex).unwrap(), amount }
    }

    #[test]
    fn similar_colours_share_a_spool() {
        // Leaf Sprout: three tans, two greens, a black eye and a gold ring.
        let colours = [
            wanted("Dark Tan", "#AB905F", 60.0),
            wanted("Warm Tan", "#BD9D64", 40.0),
            wanted("Sand", "#C9AE78", 30.0),
            wanted("Leaf Green", "#4F8A3A", 20.0),
            wanted("Moss Green", "#2E5E2A", 8.0),
            wanted("Eye", "#1B1B1B", 0.5),
            wanted("Gold", "#C9A227", 0.3),
        ];
        let prefs = FilamentPrefs::default();
        let auto = plan_spools(&colours, &prefs);
        assert!(auto.spools.len() < colours.len(), "{} spools", auto.spools.len());
        assert!(auto.worst <= MERGE_TOLERANCE + 1e-9, "{}", auto.worst);
        // Every colour printed exactly once.
        let mut names: Vec<&str> = auto.spools.iter().flat_map(|s| s.colours.iter().map(|c| c.0.as_str())).collect();
        names.sort_unstable();
        assert_eq!(names.len(), colours.len());
        // A cap is kept, and fewer spools never match better.
        let three = plan_spools(&colours, &FilamentPrefs { max_spools: Some(3), ..prefs.clone() });
        assert!(three.spools.len() <= 3);
        assert!(three.worst >= auto.worst - 1e-9 || auto.spools.len() <= 3);
        let one = plan_spools(&colours, &FilamentPrefs { max_spools: Some(1), ..prefs.clone() });
        assert_eq!(one.spools.len(), 1);
        // A pick is always its colour's spool.
        let f = closest(parse_hex("#4F8A3A").unwrap(), &prefs, 5)[4].filament;
        let mut picked = prefs.clone();
        picked.picks.insert("Leaf Green".into(), f.id);
        let p = plan_spools(&colours, &picked);
        assert_eq!(p.spool_for("Leaf Green").unwrap().0.filament.id, f.id);
    }

    #[test]
    fn prefs_round_trip_with_defaults() {
        let p: FilamentPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(p, FilamentPrefs::default());
        let s = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<FilamentPrefs>(&s).unwrap(), p);
    }
}
