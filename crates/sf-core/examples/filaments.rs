//! Closest filaments for colours given as `#RRGGBB` or palette names:
//! `cargo run -p sf-core --example filaments -- "#AB905F" "Dark Tan" [--brand "Bambu Lab"]...`
use sf_core::{Palette, filament::{FilamentPrefs, suggest}};

fn main() {
    let palette = Palette::builtin();
    let mut prefs = FilamentPrefs::default();
    let mut args = std::env::args().skip(1).peekable();
    let mut colours = Vec::new();
    while let Some(a) = args.next() {
        if a == "--brand" {
            prefs.brands.insert(args.next().expect("a brand"));
        } else {
            colours.push(a);
        }
    }
    for c in colours {
        let rgb = sf_core::color::parse_hex(&c).or_else(|| palette.resolve(&c).map(|id| palette.rgb(id))).expect("a colour");
        let s = suggest(&c, rgb, &prefs, 3);
        println!("{c} #{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
        for m in &s.matches {
            println!("   {:5.1} {:10} {} {}", m.delta_e, m.closeness(), m.filament.hex(), m.filament.label());
        }
        if let Some(a) = s.any_brand {
            println!("   any brand: {:5.1} {} {}", a.delta_e, a.filament.hex(), a.filament.label());
        }
    }
}
