//! Match the source on an existing print build without repacking its bricks.

use image::RgbaImage;
use sf_core::{Color, CustomKind, Model, Palette, color::srgb_to_lab};
use sf_ldraw::MeshLibrary;
use sf_render::{View, render_view_flat};

const GRID: u32 = 24;
const RESOLUTION: u32 = 384;
const MARKER_BASE: u16 = 20_000;
const BACKGROUND: [u8; 3] = [236, 238, 241];

fn border_colour(image: &RgbaImage) -> [u8; 3] {
    let (w, h) = image.dimensions();
    std::array::from_fn(|channel| {
        let mut v = Vec::new();
        for x in 0..w {
            v.push(image[(x, 0)][channel]);
            v.push(image[(x, h - 1)][channel]);
        }
        for y in 0..h {
            v.push(image[(0, y)][channel]);
            v.push(image[(w - 1, y)][channel]);
        }
        v.sort_unstable();
        if v.len() % 2 == 0 {
            ((u16::from(v[v.len() / 2 - 1]) + u16::from(v[v.len() / 2])) / 2) as u8
        } else {
            v[v.len() / 2]
        }
    })
}

fn visible(p: &[u8; 4], background: [u8; 3], source: bool) -> bool {
    let diffs = std::array::from_fn::<_, 3, _>(|i| u16::from(p[i].abs_diff(background[i])));
    p[3] > 127
        && if source {
            diffs.into_iter().max().unwrap_or(0) > 38
        } else {
            diffs.into_iter().sum::<u16>() > 24
        }
}

fn bounds(image: &RgbaImage, background: [u8; 3], source: bool) -> Option<[u32; 4]> {
    let (mut l, mut t, mut r, mut b) = (image.width(), image.height(), 0, 0);
    for (x, y, p) in image.enumerate_pixels() {
        if visible(&p.0, background, source) {
            l = l.min(x);
            t = t.min(y);
            r = r.max(x + 1);
            b = b.max(y + 1);
        }
    }
    (l < r && t < b).then_some([l, t, r, b])
}

fn cell(rect: [u32; 4], col: u32, row: u32) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
    let [l, t, r, b] = rect;
    let x = |i| l + (r - l) * i / GRID;
    let y = |i| t + (b - t) * i / GRID;
    (x(col)..x(col + 1), y(row)..y(row + 1))
}

fn average(
    image: &RgbaImage,
    background: [u8; 3],
    source: bool,
    x: std::ops::Range<u32>,
    y: std::ops::Range<u32>,
) -> Option<([f64; 3], u32)> {
    let area = (x.end - x.start) * (y.end - y.start);
    let mut rgb = [0.0; 3];
    let mut count = 0;
    for j in y {
        for i in x.clone() {
            let p = image[(i, j)].0;
            if visible(&p, background, source) {
                count += 1;
                for k in 0..3 {
                    rgb[k] += f64::from(p[k]);
                }
            }
        }
    }
    (count > area / 2).then(|| (rgb.map(|v| v / f64::from(count)), count))
}

fn lab(rgb: [f64; 3]) -> [f64; 3] {
    srgb_to_lab(rgb.map(|v| v.round().clamp(0.0, 255.0) as u8))
}

fn error(rgb: [f64; 3], target: [f64; 3]) -> f64 {
    let c = lab(rgb);
    (0..3)
        .map(|i| (c[i] - target[i]).powi(2))
        .sum::<f64>()
        .sqrt()
}

struct Block {
    current: [f64; 3],
    target: [f64; 3],
}

pub(crate) fn refine(
    model: &mut Model,
    source: &RgbaImage,
    palette: &Palette,
    meshes: &MeshLibrary,
) -> usize {
    if source.width() < 2 || source.height() < 2 || model.placements.len() > 2000 {
        return 0;
    }
    let editable = |p: &sf_core::Placement| {
        p.custom
            .as_ref()
            .is_some_and(|c| matches!(c.kind, CustomKind::Brick))
    };
    let options: Vec<_> = palette
        .colors
        .iter()
        .filter(|c| {
            crate::picture_colours::is_picture_code(c.code) && c.name.starts_with("Picture ")
        })
        .collect();
    if options.is_empty() || !model.placements.iter().any(editable) {
        return 0;
    }

    let source_bg = border_colour(source);
    let Some(source_rect) = bounds(source, source_bg, true) else {
        return 0;
    };
    let flat = render_view_flat(model, palette, meshes, View::Front, RESOLUTION);
    let Some(build_rect) = bounds(&flat, BACKGROUND, false) else {
        return 0;
    };
    let mut marked = model.clone();
    let mut markers = palette.clone();
    for (i, p) in marked.placements.iter_mut().enumerate() {
        if !editable(p) {
            continue;
        }
        p.color = MARKER_BASE + i as u16;
        markers.colors.push(Color {
            code: p.color,
            name: String::new(),
            rgb: [2, i as u8, (i >> 8) as u8],
            bricklink: None,
        });
    }
    let ownership = render_view_flat(&marked, &markers, meshes, View::Front, RESOLUTION);
    let mut blocks = Vec::new();
    let mut weights = vec![Vec::<(usize, f64)>::new(); model.placements.len()];
    for row in 0..GRID {
        for col in 0..GRID {
            let (sx, sy) = cell(source_rect, col, row);
            let Some((target, _)) = average(source, source_bg, true, sx, sy) else {
                continue;
            };
            let (x, y) = cell(build_rect, col, row);
            let Some((current, total)) = average(&flat, BACKGROUND, false, x.clone(), y.clone())
            else {
                continue;
            };
            let mut counts = std::collections::BTreeMap::<usize, u32>::new();
            for j in y {
                for i in x.clone() {
                    let [tag, lo, hi, _] = ownership[(i, j)].0;
                    if tag == 2 && visible(&flat[(i, j)].0, BACKGROUND, false) {
                        let index = usize::from(u16::from_le_bytes([lo, hi]));
                        if model.placements.get(index).is_some_and(editable) {
                            *counts.entry(index).or_default() += 1;
                        }
                    }
                }
            }
            if counts.is_empty() {
                continue;
            }
            for (index, count) in counts {
                weights[index].push((blocks.len(), f64::from(count) / f64::from(total)));
            }
            blocks.push(Block {
                current,
                target: lab(target),
            });
        }
    }

    let initial: Vec<_> = model.placements.iter().map(|p| p.color).collect();
    for pass in 0..8 {
        let mut changed = false;
        for i in 0..model.placements.len() {
            let i = if pass % 2 == 0 {
                i
            } else {
                model.placements.len() - 1 - i
            };
            let w = &weights[i];
            if w.is_empty() {
                continue;
            }
            let placement = &mut model.placements[i];
            let old = palette.rgb(placement.color);
            let loss = |rgb: [u8; 3]| -> f64 {
                w.iter()
                    .map(|&(b, f)| {
                        let block = &blocks[b];
                        error(
                            std::array::from_fn(|k| {
                                block.current[k] + f * (f64::from(rgb[k]) - f64::from(old[k]))
                            }),
                            block.target,
                        )
                    })
                    .sum()
            };
            let Some((best, best_loss)) = options
                .iter()
                .map(|c| (*c, loss(c.rgb)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
            else {
                continue;
            };
            if best.code == placement.color || best_loss >= loss(old) - 1e-4 {
                continue;
            }
            for &(b, f) in w {
                for (k, ch) in blocks[b].current.iter_mut().enumerate() {
                    *ch += f * (f64::from(best.rgb[k]) - f64::from(old[k]));
                }
            }
            placement.color = best.code;
            changed = true;
        }
        if !changed {
            break;
        }
    }
    model
        .placements
        .iter()
        .zip(initial)
        .filter(|(p, c)| p.color != *c)
        .count()
}
