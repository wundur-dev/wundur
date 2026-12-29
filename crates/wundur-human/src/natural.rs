//! What a photograph of skin that was evened out has lost: blood showing through where skin is thin
//! (nose, cheeks, ears, chin), blotches of every size, pores, and the finest creases. All of it is
//! grown over the body where it is, so it has no seams, and laid on the skin's three pictures.

use std::sync::OnceLock;

/// Half of the picture: its colours, and how each place leans.
type Half = (Vec<[u8; 4]>, Vec<[i8; 2]>);

use wundur_render::glam::Vec3;

use crate::data::Body;
use crate::hairdo::smooth;
use crate::painting::drift;
use crate::sheet::{self, N};

/// For each texel of the skin's picture (both halves).
struct Field {
    /// What is left of red, green and blue, as 160ths; how much rougher, around 128.
    color: Vec<[u8; 4]>,
    /// How it slopes, right and down, as 100ths.
    slope: Vec<[i8; 2]>,
}

/// How near the nearest and the next nearest of points strewn about are, one to a cell.
fn cells(p: Vec3, seed: u32) -> [f32; 2] {
    let c = p.floor();
    let mut near = [9.0f32; 2];
    for i in 0..27 {
        let q = c + Vec3::new((i % 3) as f32, (i / 3 % 3) as f32, (i / 9) as f32) - 1.0;
        let k = q.as_ivec3();
        let mut h = (k.x as u32).wrapping_mul(0x8da6_b343) ^ (k.y as u32).wrapping_mul(0xd816_3841) ^ (k.z as u32).wrapping_mul(0xcb1a_b31f) ^ seed.wrapping_mul(0x9e37_79b1);
        h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
        h ^= h >> 16;
        let at = q + Vec3::new((h & 1023) as f32, (h >> 10 & 1023) as f32, (h >> 20 & 1023) as f32) / 1023.0;
        let d = at.distance_squared(p);
        if d < near[0] { near = [d, near[0]] } else if d < near[1] { near[1] = d }
    }
    near.map(f32::sqrt)
}

/// How near the nearest of them is, and a number of its own (0 to 1).
pub(crate) fn cell(p: Vec3, seed: u32) -> (f32, f32) {
    let c = p.floor();
    let mut near = (9.0f32, 0.0);
    for i in 0..27 {
        let q = c + Vec3::new((i % 3) as f32, (i / 3 % 3) as f32, (i / 9) as f32) - 1.0;
        let k = q.as_ivec3();
        let mut h = (k.x as u32).wrapping_mul(0x8da6_b343) ^ (k.y as u32).wrapping_mul(0xd816_3841) ^ (k.z as u32).wrapping_mul(0xcb1a_b31f) ^ seed.wrapping_mul(0x9e37_79b1);
        h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
        h ^= h >> 16;
        let at = q + Vec3::new((h & 255) as f32, (h >> 8 & 255) as f32, (h >> 16 & 255) as f32) / 255.0;
        let d = at.distance_squared(p);
        if d < near.0 {
            near = (d, (h >> 24) as f32 / 255.0);
        }
    }
    (near.0.sqrt(), near.1)
}

/// Color, roughness and height (millimetres) at a place on the packed body (decimetres).
fn at(p: Vec3, head: bool) -> ([f32; 3], f32, f32) {
    let side = Vec3::new(p.x.abs(), p.y, p.z);
    let spot = |c: [f32; 3], r: [f32; 3]| (-((side - Vec3::from(c)) / Vec3::from(r)).length_squared()).exp();
    let face = if head { smooth(0.35, 0.8, p.z) } else { 0.0 };
    let nose = spot([0.0, 6.92, 1.66], [0.17, 0.2, 0.2]).max(0.9 * spot([0.15, 6.86, 1.48], [0.09, 0.1, 0.12]));
    let cheek = spot([0.42, 6.86, 1.3], [0.22, 0.24, 0.35]);
    let chin = spot([0.0, 6.281, 1.42], [0.16, 0.12, 0.25]);
    let brow = face * smooth(7.45, 7.75, p.y);
    let lips = spot([0.0, 6.6, 1.55], [0.24, 0.1, 0.25]);
    let ear = if head { smooth(0.68, 0.78, side.x) * smooth(0.95, 0.75, p.z) } else { 0.0 };
    let lid = spot([0.32, 7.14, 1.38], [0.2, 0.07, 0.2]);
    let n = |mm: f32, seed: u32| drift(p * (100.0 / mm), seed);
    // The two pigments: blood and melanin.
    let blood = 0.9 * nose + 0.55 * cheek + 0.4 * chin + 0.85 * ear + 0.35 * lid + 0.12 * brow + (0.30 * n(19.0, 3) + 0.24 * n(7.0, 4) + 0.2 * n(2.6, 5)) * (1.0 - 0.7 * lips);
    let brown = 0.22 * brow + 0.25 * lid + (0.3 * n(31.0, 7) + 0.24 * n(9.0, 8) + 0.2 * n(2.0, 9)) * (1.0 - 0.7 * lips);
    let mut left = [1.0 - 0.035 * blood - 0.09 * brown, 1.0 - 0.12 * blood - 0.12 * brown, 1.0 - 0.10 * blood - 0.15 * brown];
    let mut rough = 0.05 * n(12.0, 12) - 0.12 * nose - 0.07 * brow * spot([0.0, 7.8, 1.5], [0.4, 0.4, 0.5]) - 0.05 * chin;
    let mut high = 0.05 * n(3.2, 14) + 0.03 * n(1.4, 15);
    if head {
        let much = (0.3 * face + 0.8 * nose + 0.75 * spot([0.3, 6.88, 1.42], [0.18, 0.2, 0.3]) + 0.5 * brow + 0.4 * chin).min(1.0) * (1.0 - lips);
        // Pores differ in size, and there are fewer than places for them.
        let size = 1.5 - 0.35 * nose;
        let hole = smooth(0.36, 0.08, cells(p * (100.0 / size), 21)[0]) * (0.55 + 0.45 * n(1.7, 22)) * much;
        // Between them the skin is creased into little islands.
        let [a, b] = cells(p * (100.0 / 0.85), 31);
        let crease = smooth(0.16, 0.0, b - a) * (1.0 - 0.6 * lips) * (0.4 + 0.6 * face);
        high -= 0.2 * hole + 0.022 * crease;
        left = std::array::from_fn(|c| left[c] * (1.0 - hole * [0.16, 0.24, 0.27][c]));
        rough += 0.1 * hole;
    }
    (left, rough, high)
}

fn field() -> &'static Field {
    static FIELD: OnceLock<Field> = OnceLock::new();
    FIELD.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0;
        let halves: Vec<Half> = std::thread::scope(|s| {
            let both = [false, true].map(|head| {
                s.spawn(move || {
                    let tris: Vec<u32> = run.iter().filter(|t| sheet::on_head(t[0] as usize) == head).flatten().copied().collect();
                    let uv = if head { sheet::head() } else { &body.uv };
                    let tris = &tris;
                    let [x, y, z] = std::thread::scope(|s| [0, 1, 2].map(|k| s.spawn(move || crate::paint::spread(uv, tris, &body.verts.iter().map(|v| body.base[*v as usize][k]).collect::<Vec<_>>(), N))).map(|t| t.join().unwrap()));
                    let place = |i: usize| Vec3::new(x[i], y[i], z[i]);
                    let rows = N / 8;
                    let mut color = vec![[160, 160, 160, 128]; N * N];
                    let mut high = vec![0f32; N * N];
                    std::thread::scope(|s| {
                        for (part, (color, high)) in color.chunks_mut(rows * N).zip(high.chunks_mut(rows * N)).enumerate() {
                            s.spawn(move || {
                                for (i, (c, h)) in color.iter_mut().zip(high).enumerate() {
                                    let p = place(part * rows * N + i);
                                    if p == Vec3::ZERO {
                                        continue;
                                    }
                                    let (left, rough, up) = at(p, head);
                                    let [r, g, b] = left.map(|l| (l * 160.0).clamp(0.0, 255.0).round() as u8);
                                    *c = [r, g, b, (128.0 + rough * 255.0).clamp(0.0, 255.0) as u8];
                                    *h = up;
                                }
                            });
                        }
                    });
                    let slope = (0..N * N).map(|i| {
                        let along = |a: usize, b: usize| {
                            let far = place(a).distance(place(b)) * 100.0;
                            // Where a piece ends there is no slope to know.
                            if far <= 0.01 || far > 8.0 { 0.0 } else { (high[b] - high[a]) / far }
                        };
                        let (x, y) = (i % N, i / N);
                        if x == 0 || y == 0 || x == N - 1 || y == N - 1 || place(i) == Vec3::ZERO { [0, 0] } else { [along(i - 1, i + 1), along(i - N, i + N)].map(|v| (v * 100.0).clamp(-90.0, 90.0) as i8) }
                    }).collect();
                    (color, slope)
                })
            });
            both.map(|t| t.join().unwrap()).into()
        });
        let row = |y: usize| y * N..(y + 1) * N;
        Field {
            color: (0..N).flat_map(|y| halves.iter().flat_map(move |h| h.0[row(y)].iter().copied())).collect(),
            slope: (0..N).flat_map(|y| halves.iter().flat_map(move |h| h.1[row(y)].iter().copied())).collect(),
        }
    })
}

/// The skin's own depth of colour, which evened out photographs are paler than.
const DEEP: [f32; 3] = [0.92, 0.83, 0.82];

/// Lay the colour of it on the skin's picture, as much as `skin` has it at each texel.
pub fn color(px: &mut [u8], much: f32, skin: impl Fn(usize) -> f32 + Sync) {
    let (field, skin) = (field(), &skin);
    let run = N * 2 * (N / 8);
    std::thread::scope(|s| {
        for (part, px) in px.chunks_mut(run * 4).enumerate() {
            s.spawn(move || {
                for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let i = part * run + i;
                    let k = much * skin(i);
                    if k > 0.0 {
                        (0..3).for_each(|c| p[c] = (p[c] as f32 * (1.0 + (field.color[i][c] as f32 / 160.0 * DEEP[c] - 1.0) * k)).clamp(0.0, 255.0) as u8);
                    }
                }
            });
        }
    });
}

/// And its relief on the normal map.
pub fn relief(px: &mut [u8], much: f32, skin: impl Fn(usize) -> f32) {
    for (i, (p, slope)) in px.as_chunks_mut::<4>().0.iter_mut().zip(&field().slope).enumerate() {
        let k = much * skin(i) / 100.0;
        if k <= 0.0 || *slope == [0, 0] {
            continue;
        }
        let v = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 127.5 - 1.0;
        let v = Vec3::new(v.x / v.z.max(0.1) - slope[0] as f32 * k, v.y / v.z.max(0.1) + slope[1] as f32 * k, 1.0).normalize();
        let b = (v * 0.5 + 0.5) * 255.0;
        (p[0], p[1], p[2]) = (b.x.round() as u8, b.y.round() as u8, b.z.round() as u8);
    }
}

/// And how it shines, on a picture half as high: roughness is its green.
pub fn touch(px: &mut [u8], much: f32, skin: impl Fn(usize) -> f32) {
    let color = &field().color;
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let from = i / N * 2 * N * 2 + i % N * 2;
        p[1] = (p[1] as f32 + (color[from][3] as f32 - 128.0) * much * skin(from)).clamp(20.0, 255.0) as u8;
    }
}
