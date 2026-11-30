//! A spool plan for colours given as `name=#RRGGBB:grams`:
//! `cargo run -p sf-core --example spools -- "Dark Tan=#AB905F:60" ... [--max 3] [--brand "Bambu Lab"]`
use sf_core::filament::{FilamentPrefs, WantedColour, plan_spools};

fn main() {
    let mut prefs = FilamentPrefs::default();
    let mut colours = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--max" => prefs.max_spools = args.next().and_then(|s| s.parse().ok()),
            "--brand" => {
                prefs.brands.insert(args.next().expect("a brand"));
            }
            _ => {
                let (name, rest) = a.split_once('=').expect("name=#hex:grams");
                let (hex, amount) = rest.split_once(':').unwrap_or((rest, "1"));
                colours.push(WantedColour { name: name.into(), rgb: sf_core::color::parse_hex(hex).expect("hex"), amount: amount.parse().unwrap_or(1.0) });
            }
        }
    }
    let plan = plan_spools(&colours, &prefs);
    println!("{} spools{} (worst dE {:.1}, mean {:.2})", plan.spools.len(), if plan.auto { ", auto" } else { "" }, plan.worst, plan.mean);
    for s in &plan.spools {
        let cs: Vec<String> = s.colours.iter().map(|(n, d)| format!("{n} {d:.1}")).collect();
        println!("  {} {} {:.0} g: {}", s.filament.hex(), s.filament.label(), s.amount, cs.join(", "));
    }
}
