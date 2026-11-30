//! Colours taken from the picture, for printed builds.
//!
//! Printed parts come in any filament colour, so a build need not snap a muted olive or a
//! greyish tan to the nearest of the 41 LEGO colours (which have no such colour). The picture's
//! few dominant colours are found (k-means in CIELAB over the subject's pixels) and offered to
//! the designer next to the built-in list; fuSHion's filament suggestions then match them to real
//! spools. A colour the built-in list already holds well is left out.

use image::RgbaImage;
use sf_core::color::{Color, Palette, ciede2000, srgb_to_lab};

/// The first code given to a picture colour (LDraw's own codes stay below this).
pub const BASE_CODE: u16 = 1000;
/// At most this many picture colours (a print build's spools are the cost).
pub const MAX_COLOURS: usize = 6;
/// Pixels below this lightness are ink (outlines, closed eyes), not a colour of a part.
const INK_L: f64 = 30.0;
/// A cluster smaller than this share of the subject is a detail, not a colour.
const MIN_SHARE: f64 = 0.04;
/// A cluster this near (CIEDE2000) a built-in colour is already served by it.
const SERVED_DE: f64 = 5.0;
/// Pixels looked at (the picture is sampled evenly down to about this many).
const SAMPLE: usize = 24_000;

/// Is this code one of the picture's?
pub fn is_picture_code(code: u16) -> bool {
    code >= BASE_CODE
}

/// The name a picture colour goes by: numbered, with its hex, so spec text and filament lists
/// can tell them apart (`Picture 2 (6B7F3A)`).
pub fn name_of(n: usize, rgb: [u8; 3]) -> String {
    format!("Picture {n} ({:02X}{:02X}{:02X})", rgb[0], rgb[1], rgb[2])
}

/// The picture's own colours worth adding to the built-in list, biggest first.
pub fn extract(img: &RgbaImage) -> Vec<Color> {
    let (w, h) = img.dimensions();
    if w < 4 || h < 4 {
        return Vec::new();
    }
    // The background is the border's median colour (as the scorer reads it).
    let mut border: Vec<[u8; 3]> = Vec::new();
    for x in 0..w {
        for y in [0, h - 1] {
            let p = img.get_pixel(x, y).0;
            border.push([p[0], p[1], p[2]]);
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            let p = img.get_pixel(x, y).0;
            border.push([p[0], p[1], p[2]]);
        }
    }
    let median = |k: usize| {
        let mut v: Vec<u8> = border.iter().map(|p| p[k]).collect();
        v.sort_unstable();
        v[v.len() / 2]
    };
    let bg = [median(0), median(1), median(2)];
    let step = (((w as usize * h as usize) / SAMPLE) as f64).sqrt().ceil().max(1.0) as u32;
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut rgbs: Vec<[u8; 3]> = Vec::new();
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let p = img.get_pixel(x, y).0;
            let differs = (0..3).any(|k| (i32::from(p[k]) - i32::from(bg[k])).abs() > 38);
            if p[3] > 127 && differs {
                let rgb = [p[0], p[1], p[2]];
                let lab = srgb_to_lab(rgb);
                if lab[0] > INK_L {
                    pts.push(lab);
                    rgbs.push(rgb);
                }
            }
            x += step;
        }
        y += step;
    }
    if pts.len() < 50 {
        return Vec::new();
    }
    // k-means in Lab, seeded evenly through the lightness order (deterministic).
    let k = 8.min(pts.len());
    let mut order: Vec<usize> = (0..pts.len()).collect();
    order.sort_by(|&a, &b| pts[a][0].total_cmp(&pts[b][0]));
    let mut cen: Vec<[f64; 3]> = (0..k).map(|i| pts[order[(2 * i + 1) * pts.len() / (2 * k)]]).collect();
    let mut assign = vec![0usize; pts.len()];
    for _ in 0..30 {
        for (i, p) in pts.iter().enumerate() {
            assign[i] = (0..k)
                .min_by(|&a, &b| dist2(p, &cen[a]).total_cmp(&dist2(p, &cen[b])))
                .unwrap_or(0);
        }
        let mut sum = vec![[0.0f64; 3]; k];
        let mut n = vec![0usize; k];
        for (i, p) in pts.iter().enumerate() {
            for c in 0..3 {
                sum[assign[i]][c] += p[c];
            }
            n[assign[i]] += 1;
        }
        for j in 0..k {
            if n[j] > 0 {
                cen[j] = [sum[j][0] / n[j] as f64, sum[j][1] / n[j] as f64, sum[j][2] / n[j] as f64];
            }
        }
    }
    // Each cluster's colour is the mean sRGB of its pixels; keep the big ones the built-ins miss.
    let builtin: Vec<[f64; 3]> = Palette::builtin().colors.iter().map(|c| srgb_to_lab(c.rgb)).collect();
    let mut clusters: Vec<(usize, [u8; 3])> = Vec::new();
    for j in 0..k {
        let members: Vec<usize> = (0..pts.len()).filter(|&i| assign[i] == j).collect();
        if (members.len() as f64) < MIN_SHARE * pts.len() as f64 {
            continue;
        }
        let mut s = [0.0f64; 3];
        for &i in &members {
            for c in 0..3 {
                s[c] += f64::from(rgbs[i][c]);
            }
        }
        let n = members.len() as f64;
        let rgb = [(s[0] / n).round() as u8, (s[1] / n).round() as u8, (s[2] / n).round() as u8];
        let lab = srgb_to_lab(rgb);
        let nearest = builtin.iter().map(|b| ciede2000(lab, *b)).fold(f64::MAX, f64::min);
        if nearest >= SERVED_DE {
            clusters.push((members.len(), rgb));
        }
    }
    clusters.sort_by_key(|c| std::cmp::Reverse(c.0));
    clusters.truncate(MAX_COLOURS);
    clusters
        .into_iter()
        .enumerate()
        .map(|(i, (_, rgb))| Color { code: BASE_CODE + i as u16, name: name_of(i + 1, rgb), rgb, bricklink: None })
        .collect()
}

fn dist2(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

/// The colours a palette holds that came from a picture.
pub fn of_palette(p: &Palette) -> Vec<&Color> {
    p.colors.iter().filter(|c| is_picture_code(c.code)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// A muted olive blob on white: the olive is nowhere near a LEGO colour, so it's offered.
    #[test]
    fn a_muted_olive_is_offered_and_a_lego_green_is_not() {
        let mut img = RgbaImage::from_pixel(80, 80, Rgba([255, 255, 255, 255]));
        for y in 10..70 {
            for x in 10..70 {
                img.put_pixel(x, y, Rgba([96, 112, 56, 255]));
            }
        }
        let got = extract(&img);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].name.starts_with("Picture 1 ("));
        assert!(is_picture_code(got[0].code));

        let mut lego = RgbaImage::from_pixel(80, 80, Rgba([255, 255, 255, 255]));
        for y in 10..70 {
            for x in 10..70 {
                lego.put_pixel(x, y, Rgba([0x23, 0x78, 0x41, 255]));
            }
        }
        assert!(extract(&lego).is_empty(), "Green is already a built-in colour");
    }

    #[test]
    fn ink_and_a_blank_picture_give_nothing() {
        let mut img = RgbaImage::from_pixel(60, 60, Rgba([255, 255, 255, 255]));
        for y in 10..50 {
            for x in 10..50 {
                img.put_pixel(x, y, Rgba([20, 20, 20, 255]));
            }
        }
        assert!(extract(&img).is_empty());
        assert!(extract(&RgbaImage::from_pixel(60, 60, Rgba([255, 255, 255, 255]))).is_empty());
    }
}
