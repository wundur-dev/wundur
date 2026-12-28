//! What Wundur's own clothes are made of: a weave from a CC0 scan (`data/fabric-*.jpg`, made by
//! `examples/pack_fabric.rs` from Poly Haven's) under the colour chosen, a pattern, and wear.
//!
//! All of it is drawn into the garment's own pictures, which are laid out in metres, so a weave
//! is as large on every body and any engine's plain material shows it.

use std::sync::OnceLock;

use image::RgbaImage;
use wundur_render::glam::{Vec2, Vec3};
use wundur_render::gltf::Texture;

use crate::data::Body;
use crate::doc::{Color, Fabric, Finish, Front, Pattern};
use crate::stitch::{self, Made};
use crate::tailor::{SLEEVES, APART, BUTTONS, Garment, HOOD, PICTURE, RIBS, SOLES, STRIPS, TRIMS, TURNED};

/// How wide a garment's pictures are.
const N: usize = 2048;
/// A scan covers a quarter of a garment's picture: half a metre, about twice its real size, or
/// its threads would be finer than the picture's.
const TILES: usize = 4;
const TILE: usize = N / TILES;
/// A texel in metres.
const TEXEL: f32 = PICTURE / N as f32;

/// A weave as fine as it was scanned, for what has a picture of its own to show it on: a hat.
pub(crate) struct Weave {
    of: Option<&'static [[f32; 4]]>,
    pub rough: f32,
    pub deep: f32,
    pub shows: f32,
    pub fades: f32,
}

impl Weave {
    /// The scan's width, and how much cloth that is.
    const WIDE: usize = 1024;
    const LONG: f32 = 0.25;

    pub fn of(f: Fabric) -> Weave {
        static READ: [OnceLock<Vec<[f32; 4]>>; 8] = [const { OnceLock::new() }; 8];
        let k = kind(f);
        // A cap is of finer cloth than a coat.
        let of = READ[f as usize].get_or_init(|| scan(f, Self::WIDE));
        Weave { of: Some(of), rough: k.rough, deep: k.deep * 0.8, shows: k.shows, fades: k.fades }
    }

    /// What it is at a place on the cloth (metres), where the cloth is turned by so much on the picture.
    pub fn at(&self, p: Vec2, turned: Option<f32>) -> [f32; 4] {
        let Some(px) = self.of else { return [0.0; 4] };
        let n = Self::WIDE as i32;
        let q = Vec2::new(p.x, -p.y) / Self::LONG * n as f32;
        let (f, k) = (q.floor(), q - q.floor());
        let get = |x: i32, y: i32| px[((f.y as i32 + y).rem_euclid(n) * n + (f.x as i32 + x).rem_euclid(n)) as usize];
        let (a, b, c, d) = (get(0, 0), get(1, 0), get(0, 1), get(1, 1));
        let mut t: [f32; 4] = std::array::from_fn(|i| (a[i] * (1.0 - k.x) + b[i] * k.x) * (1.0 - k.y) + (c[i] * (1.0 - k.x) + d[i] * k.x) * k.y);
        if let Some(a) = turned {
            let v = Vec2::from_angle(-a).rotate(Vec2::new(t[1], t[2]));
            (t[1], t[2]) = (v.x, v.y);
        }
        t
    }
}

/// What stains it unless a colour is chosen: mud.
pub const STAIN: Color = Color([78, 57, 38]);

struct Kind {
    packed: &'static [u8],
    rough: f32,
    /// How deep its weave is, beside the scan's, and how much of its light and dark shows.
    deep: f32,
    shows: f32,
    /// How far its light threads go to white: they were never dyed.
    undyed: f32,
    /// How pale it gets with wear.
    fades: f32,
    top: [u8; 3],
    bottom: [u8; 3],
}

fn kind(f: Fabric) -> &'static Kind {
    macro_rules! kinds {
        ($($name:literal $rough:literal $deep:literal $shows:literal $undyed:literal $fades:literal $top:expr, $bottom:expr;)*) => {
            [$(Kind { packed: packed($name), rough: $rough, deep: $deep, shows: $shows, undyed: $undyed, fades: $fades, top: $top, bottom: $bottom }),*]
        };
    }
    const fn packed(name: &str) -> &'static [u8] {
        match name.as_bytes()[0] {
            b'c' if name.as_bytes()[1] == b'o' => include_bytes!("../data/fabric-cotton.jpg"),
            b'c' => include_bytes!("../data/fabric-canvas.jpg"),
            b'd' => include_bytes!("../data/fabric-denim.jpg"),
            b'k' => include_bytes!("../data/fabric-knit.jpg"),
            b'l' => include_bytes!("../data/fabric-leather.jpg"),
            b's' if name.as_bytes()[1] == b'h' => include_bytes!("../data/fabric-shell.jpg"),
            // Those that are drawn.
            _ => &[],
        }
    }
    // In `Fabric::ALL`'s order: rough, deep, shows, undyed, fades, then its usual colour above and below.
    static KINDS: [Kind; 8] = kinds! {
        "cotton" 0.94 2.2 2.0 0.0 0.7 [214, 212, 206], [62, 66, 72];
        "denim" 0.88 1.6 1.0 0.55 1.0 [74, 96, 130], [50, 68, 98];
        "knit" 0.96 1.8 1.1 0.0 0.5 [176, 164, 146], [92, 90, 92];
        "leather" 0.5 1.3 1.0 0.0 0.45 [70, 44, 32], [44, 36, 34];
        "canvas" 0.92 1.7 1.8 0.0 0.8 [158, 144, 112], [112, 102, 78];
        "shell" 0.56 1.0 1.0 0.0 0.3 [62, 84, 92], [44, 50, 56];
        "felt" 0.97 1.0 1.0 0.0 0.5 [112, 98, 86], [74, 72, 74];
        "straw" 0.74 1.5 1.0 0.0 0.6 [204, 176, 122], [176, 148, 100];
    };
    &KINDS[f as usize]
}

/// The colour of what is made of it, unless another is chosen.
pub fn usual_color(f: Fabric, slot: &str) -> Color {
    // Over a shirt, plain cloth is darker than one.
    Color(match slot {
        "bottom" => kind(f).bottom,
        "outer" if f == Fabric::Cotton => [104, 108, 112],
        _ => kind(f).top,
    })
}

/// What a pattern's other colour is, unless one is chosen: one that stands out.
pub fn second(finish: &Finish, first: Color) -> Color {
    let [r, g, b] = first.0.map(|c| c as f32);
    finish.second.unwrap_or(if 0.3 * r + 0.59 * g + 0.11 * b > 120.0 { Color([40, 48, 70]) } else { Color([222, 216, 202]) })
}

/// The scan, at the size it has on a garment: lighter or darker, its normal across and up, and
/// rougher or smoother, each from -1 to 1.
fn tile(f: Fabric) -> &'static [[f32; 4]] {
    static READ: [OnceLock<Vec<[f32; 4]>>; 8] = [const { OnceLock::new() }; 8];
    READ[f as usize].get_or_init(|| {
        let mut px = scan(f, TILE);
        if f == Fabric::Shell {
            px.iter_mut().enumerate().for_each(|(i, p)| p.iter_mut().enumerate().for_each(|(map, v)| *v += ripstop(i % TILE, i / TILE, map)));
        }
        px
    })
}

/// A scan made so wide.
fn scan(f: Fabric, wide: usize) -> Vec<[f32; 4]> {
    if kind(f).packed.is_empty() {
        return drawn(f, wide);
    }
    let img = image::load_from_memory(kind(f).packed).expect("a packed weave").into_luma8();
    let n = img.width() as usize;
    let k = n / wide;
    let px = img.as_raw();
    (0..wide * wide)
        .map(|i| {
            std::array::from_fn(|map| {
                let sum: u32 = (0..k * k).map(|j| px[(map * n + i / wide * k + j / k) * n + i % wide * k + j % k] as u32).sum();
                (sum as f32 / (k * k) as f32 - 128.0) / 127.0
            })
        })
        .collect()
}

/// Felt and straw, which nobody wove: matted hair every way, and flat blades over and under
/// each other.
fn drawn(f: Fabric, wide: usize) -> Vec<[f32; 4]> {
    // Soft noise that comes round after `every`.
    let soft = |x: f32, y: f32, every: i32, z: i32| {
        let (i, j) = (x.floor(), y.floor());
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let (u, v) = (ease(x - i), ease(y - j));
        let at = |a: i32, b: i32| hash((i as i32 + a).rem_euclid(every), (j as i32 + b).rem_euclid(every), z);
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
    };
    // How high each place is, how light, and how rough.
    let of: Vec<[f32; 3]> = (0..wide * wide).map(|i| {
        let (x, y) = ((i % wide) as f32 / wide as f32, (i / wide) as f32 / wide as f32);
        if f == Fabric::Felt {
            let (a, b, c) = (soft(x * 24.0, y * 24.0, 24, 1), soft(x * 90.0, y * 90.0, 90, 2), soft(x * 220.0, y * 220.0, 220, 3));
            return [0.35 * b + 0.65 * c, (a - 0.5) * 0.12 + (b - 0.5) * 0.1 + (c - 0.5) * 0.1, 0.0];
        }
        const BLADES: f32 = 56.0;
        let (u, v) = (x * BLADES, y * BLADES);
        let (i, j) = (u.floor(), v.floor());
        let (a, b) = (u - i - 0.5, v - j - 0.5);
        let over = (i as i32 + j as i32) % 2 == 0;
        // Along the one on top, and across it.
        let (along, across, blade, run) = if over { (a, b, j, x) } else { (b, a, i, y) };
        let shade = hash(blade as i32, if over { 7 } else { 8 }, 5) - 0.5;
        let fibre = soft(if over { run * 30.0 } else { x * BLADES * 7.0 }, if over { y * BLADES * 7.0 } else { run * 30.0 }, if over { 30 } else { (BLADES * 7.0) as i32 }.max(30), 4) - 0.5;
        let round = (1.0 - (2.0 * across).powi(4)) * (0.55 + 0.45 * (along * std::f32::consts::PI).cos());
        [round * 4.0, 0.22 * shade + 0.16 * fibre + 0.34 * (round - 0.62), 0.0]
    }).collect();
    let mean = of.iter().map(|p| p[1]).sum::<f32>() / of.len() as f32;
    let at = |x: usize, y: usize| of[y % wide * wide + x % wide][0];
    let steep = wide as f32 / 1024.0 * if f == Fabric::Felt { 0.22 } else { 0.3 };
    (0..wide * wide).map(|i| {
        let (x, y) = (i % wide, i / wide);
        [of[i][1] - mean, (at(x + wide - 1, y) - at(x + 1, y)) * steep, (at(x, y + 1) - at(x, y + wide - 1)) * steep, 0.0]
    }).collect()
}

/// The thicker threads that cross a shell's cloth every 8 mm, so that a tear stops there.
fn ripstop(x: usize, y: usize, map: usize) -> f32 {
    // The side that faces left or down, then the one that faces right or up.
    let side = |at: usize| [-0.3, 0.3].get(at % 8).copied().unwrap_or(0.0);
    match map {
        0 => if x % 8 < 2 || y % 8 < 2 { 0.07 } else { 0.0 },
        1 => side(x),
        2 => -side(y),
        _ => 0.0,
    }
}

/// Its normal map: its weave, what folds it fell into, and what is sewn on it.
fn relief(f: &Finish, folds: Option<&Folds>, sewn: Option<&[Made]>) -> Texture {
    let (tile, deep) = (tile(f.material), kind(f.material).deep * (1.0 + if f.material == Fabric::Shell { 0.15 } else { 1.3 } * f.texture));
    let mut px = vec![0u8; N * N * 4];
    let rows = N.div_ceil(16);
    std::thread::scope(|s| {
        for (part, px) in px.chunks_mut(rows * N * 4).enumerate() {
            s.spawn(move || {
                for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let i = part * rows * N + i;
                    let t = tile[i / N % TILE * TILE + i % N % TILE];
                    let mut v = Vec3::new(t[1] * deep, t[2] * deep, 1.0);
                    if let Some(folds) = folds {
                        let d = folds.0[i];
                        v += Vec3::new(d[0], d[1], 0.0);
                    }
                    if let Some(m) = sewn {
                        let high = |i: usize| m[i.min(N * N - 1)].high;
                        let (x, y) = (high(i + 1) - high(i.saturating_sub(1)), high(i + N) - high(i.saturating_sub(N)));
                        v += Vec3::new(-x, y, 0.0) / (2.0 * TEXEL);
                    }
                    let v = v.normalize();
                    let byte = |c: f32| ((c * 0.5 + 0.5) * 255.0).round() as u8;
                    *p = [byte(v.x), byte(v.y), byte(v.z), 255];
                }
            });
        }
    });
    Texture::new(RgbaImage::from_raw(N as u32, N as u32, px).unwrap())
}

/// How stiff a fabric's folds are, 0 to 1: many small ones, or few broad ones.
pub(crate) fn stiff(f: Fabric) -> f32 {
    match f { Fabric::Cotton => 0.4, Fabric::Denim => 0.7, Fabric::Knit => 0.5, Fabric::Leather => 0.95, Fabric::Canvas => 0.75, Fabric::Shell => 0.5, Fabric::Felt => 0.8, Fabric::Straw => 0.95 }
}

/// A garment's folds on its picture: at each texel which way they face (across and up), and how
/// high up or deep in one it is.
pub(crate) struct Folds(Vec<[f32; 3]>);

/// Those of a garment that fell into them.
fn folds(g: &Garment) -> Option<std::sync::Arc<Folds>> {
    let fine = g.fine.as_ref()?;
    Some(g.relief.get_or_init(|| {
        let n = g.normals();
        let uv: Vec<Vec2> = g.verts.iter().map(|v| Vec2::new(v.1.x, PICTURE - v.1.y) / PICTURE * N as f32).collect();
        // Which way is across the picture, on the garment.
        let mut side = vec![Vec3::ZERO; uv.len()];
        let mut turned = vec![0.0f32; uv.len()];
        for t in &g.tris[..fine.tris.len()] {
            let t = t.map(|v| v as usize);
            let (e, f) = (uv[t[1]] - uv[t[0]], uv[t[2]] - uv[t[0]]);
            let area = e.perp_dot(f);
            let (p, q) = (g.at[g.verts[t[1]].0] - g.at[g.verts[t[0]].0], g.at[g.verts[t[2]].0] - g.at[g.verts[t[0]].0]);
            let way = (p * f.y - q * e.y) * area.signum();
            // Up the picture is against its rows.
            let up = (q * e.x - p * f.x) * -area.signum();
            t.iter().for_each(|v| { side[*v] += way; turned[*v] += n[g.verts[*v].0].cross(way).dot(up); });
        }
        let mut px = vec![[0.0f32; 3]; N * N];
        let rows = N.div_ceil(16);
        std::thread::scope(|s| {
            for (part, px) in px.chunks_mut(rows * N).enumerate() {
                let (n, uv, side, turned) = (&n, &uv, &side, &turned);
                s.spawn(move || {
                    let (from, many) = (part * rows, px.len() / N);
                    let mut on = vec![false; px.len()];
                    for (t, lat) in g.tris.iter().zip(&fine.tris) {
                        let t = t.map(|v| v as usize);
                        let p = t.map(|v| uv[v]);
                        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
                        const OVER: f32 = 3.0;
                        let (lo, hi) = (p[0].min(p[1]).min(p[2]) - OVER, p[0].max(p[1]).max(p[2]) + OVER);
                        if area.abs() < 1e-4 || hi.y < from as f32 || lo.y >= (from + many) as f32 {
                            continue;
                        }
                        let past = [0, 1, 2].map(|k| OVER * p[(k + 1) % 3].distance(p[(k + 2) % 3]) / area.abs());
                        for y in (lo.y.max(from as f32) as usize)..=(hi.y.max(0.0) as usize).min(from + many - 1) {
                            for x in (lo.x.max(0.0) as usize)..=(hi.x.max(0.0) as usize).min(N - 1) {
                                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                                let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
                                let here = k.iter().all(|v| *v >= -0.001);
                                let i = (y - from) * N + x;
                                if on[i] && !here || !k.iter().zip(past).all(|(v, past)| *v >= -past) {
                                    continue;
                                }
                                on[i] |= here;
                                let k = k.map(|v| v.clamp(0.0, 1.0));
                                let all: f32 = k.iter().sum();
                                let k = k.map(|v| v / all);
                                let (out, high) = fine.near(lat, k[1], k[2]);
                                let up = (0..3).map(|c| n[g.verts[t[c]].0] * k[c]).sum::<Vec3>().normalize_or(Vec3::Y);
                                let way = (0..3).map(|c| side[t[c]].normalize_or_zero() * k[c]).sum::<Vec3>();
                                let way = (way - up * way.dot(up)).normalize_or_zero();
                                let tall = up.cross(way) * if turned[t[0]] < 0.0 { -1.0 } else { 1.0 };
                                let z = out.dot(up).max(0.25);
                                px[i] = [(out.dot(way) / z).clamp(-1.6, 1.6), (out.dot(tall) / z).clamp(-1.6, 1.6), high];
                            }
                        }
                    }
                });
            }
        });
        std::sync::Arc::new(Folds(px))
    }).clone())
}

/// What is known of a place on a garment: where it is, how far from an edge, how much it fades
/// and gets grimy with wear, how far it is from the side of the leg, and from a seam, how high up
/// the garment it is (0 to 1), how far from a hem or a sleeve's end (1: from none), whether a
/// hole may be there, and how much of it is an arm's.
type At = [f32; 12];

/// A garment laid out on its picture.
pub(crate) struct Sheet<'a> {
    pub uv: &'a [Vec2],
    pub indices: &'a [u32],
    pub at: Vec<At>,
}

/// Whether a finish depends on more than where it is on the picture.
pub(crate) fn placed(f: &Finish, slot: &str) -> bool {
    f.worn > 0.0 || f.texture > 0.0 || f.stain > 0.0 || is_torn(f, slot) || f.pattern == Pattern::Camo || f.pattern == Pattern::TwoTone && slot == "bottom"
}

/// Each of a garment's corners.
pub(crate) fn places(g: &Garment, slot: &str) -> Vec<At> {
    let joints = &Body::get().joints;
    let held = |i: usize, name: &str| (0..4).filter(|k| joints[g.bones[i][*k] as usize].name.ends_with(name)).map(|k| g.weights[i][k]).sum::<f32>();
    let n = g.normals();
    let (lo, hi) = g.at.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    // Where the legs meet: the lowest there is of trousers in the middle.
    let fork = if g.is_skirt() { g.round } else { g.at.iter().filter(|p| p.x.abs() < 0.02).map(|p| p.y).fold(f32::MAX, f32::min) };
    let places: Vec<At> = (0..g.at.len())
        .map(|i| {
            let (p, n, edge) = (g.at[i], n[i], g.edge[i]);
            // Where both of a joint's bones hold it, it bends and rubs.
            let bend = |side: &str, a: &str, b: &str| 4.0 * held(i, &format!("{side}{a}")) * held(i, &format!("{side}{b}"));
            let rim = (-edge / 0.007).exp();
            let (fade, grime) = if slot == "bottom" {
                let knee = (bend("Left", "UpLeg", "Leg") + bend("Right", "UpLeg", "Leg")) * n.z.max(0.0);
                let up = (p.y - lo) / (hi - lo).max(0.01);
                // The front of the thighs, and the seat.
                let thigh = n.z.max(0.0) * (1.0 - ((up - 0.66) / 0.22).abs()).max(0.0);
                let seat = (-n.z).max(0.0) * (1.0 - ((up - 0.84) / 0.12).abs()).max(0.0);
                (0.22 + 0.8 * knee + 0.75 * thigh + 0.5 * seat + 0.9 * rim, if up < 0.5 { (-edge / 0.09).exp() } else { 0.0 } + 0.45 * knee)
            } else {
                let elbow = bend("Left", "Arm", "ForeArm") + bend("Right", "Arm", "ForeArm");
                (0.3 + 0.5 * n.y.max(0.0) + 0.5 * elbow + 0.9 * rim, 0.85 * (-edge / 0.05).exp() + 0.3 * elbow)
            };
            let up = (p.y - lo) / (hi - lo).max(0.01);
            // Not the neck, a waist or what an open front ends in.
            let hem = if slot == "bottom" {
                if up < 0.6 { edge } else { 1.0 }
            } else if held(i, "Arm") > 0.3 {
                edge
            } else if p.y > g.pit - 0.02 && slot != "shoes" {
                1.0
            } else if p.z > 0.0 && p.x.abs() < 0.15 {
                edge.max(p.y - lo)
            } else {
                edge
            };
            // Where the legs meet stays whole, and so does what a neck or a waist hangs by.
            let whole = hem >= 1.0 && edge < 0.03 || matches!(slot, "bottom" | "whole") && (p.y - fork - 0.04).abs() < 0.13 && p.x.abs() < 0.11;
            // What is drawn on it is where it was before it fell.
            let p = g.rest.get(i).copied().unwrap_or(p);
            [p.x, p.y, p.z, edge, fade, grime, 1.0, g.seam.get(i).copied().unwrap_or(1.0), up, hem, if whole { 0.0 } else { 1.0 }, if slot == "bottom" { 0.0 } else { held(i, "Arm").min(1.0) }]
        })
        .collect();
    g.verts.iter().zip(&g.across).map(|(v, across)| { let mut at = places[v.0]; at[6] = *across; at }).collect()
}

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ (z as u32).wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Soft noise from 0 to 1, a unit across.
pub(crate) fn noise(p: Vec3) -> f32 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * (Vec3::splat(3.0) - 2.0 * t);
    let c = f.as_ivec3();
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let along = |y: i32, z: i32| mix(hash(c.x, c.y + y, c.z + z), hash(c.x + 1, c.y + y, c.z + z), t.x);
    mix(mix(along(0, 0), along(1, 0), t.y), mix(along(0, 1), along(1, 1), t.y), t.z)
}

pub(crate) fn cloudy(p: Vec3) -> f32 {
    noise(p) * 0.55 + noise(p * 2.1 + 7.0) * 0.28 + noise(p * 4.3 + 19.0) * 0.17
}

/// Whether it has holes or ragged hems. Boots don't.
pub(crate) fn is_torn(f: &Finish, slot: &str) -> bool {
    slot != "shoes" && (f.holes > 0.0 || f.ragged > 0.0)
}

/// How much of something there is at a height (0 to 1), when it is to be low (-1) or high (1).
pub(crate) fn there(place: f32, up: f32) -> f32 {
    let far = if place < 0.0 { up } else { 1.0 - up };
    let t = ((far - 0.15) / 0.6).clamp(0.0, 1.0);
    1.0 - place.abs() * t * t * (3.0 - 2.0 * t)
}

/// Where stains and tears are drawn from: elsewhere for each `scatter`.
fn scattered(f: &Finish, a: &At) -> Vec3 {
    Vec3::new(a[0], a[1], a[2]) + Vec3::new(3.1, 5.3, 4.7) * f.scatter
}

/// How far into what is gone a place is, in metres or so: above 0 there is no cloth.
fn gone(f: &Finish, a: &At) -> f32 {
    let p = scattered(f, a);
    let mut into = -1.0f32;
    if f.ragged > 0.0 && a[9] < 0.2 {
        // Tongues of cloth between tears that run up from it: along them it hardly changes, or
        // pieces would be left hanging in the air.
        let along = Vec3::new(0.75 * a[0].signum(), -0.66, 0.0) * a[11] + Vec3::Y * (1.0 - a[11]);
        let p = p - along * Vec3::new(a[0], a[1], a[2]).dot(along) * 0.93;
        let deep = f.ragged * (0.012 + 0.2 * (cloudy(p * 24.0) - 0.3).max(0.0) + 0.018 * noise(p * 130.0));
        into = into.max(deep - a[9]);
    }
    if f.holes > 0.0 && a[10] > 0.0 {
        let size = 0.085 * 2f32.powf(f.hole_size * 1.3);
        let much = f.holes * there(f.hole_place, a[8]);
        // Wider than high, as cloth gives way across.
        let q = p * Vec3::new(1.0, 1.6, 1.0) / size;
        let high = noise(q) * 0.6 + noise(q * 2.1 + 7.0) * 0.28 + noise(q * 7.0 + 19.0) * 0.12;
        into = into.max((high - 0.9 + 0.36 * much) * size * 0.55 - (1.0 - a[10]) - if much > 0.0 { 0.0 } else { 1.0 });
    }
    into
}

/// The places of a garment that are at or near what is torn away: what is under them is seen.
pub(crate) fn gaps(f: &Finish, slot: &str, g: &Garment) -> Vec<Vec3> {
    if !is_torn(f, slot) {
        return vec![];
    }
    let mut at: Vec<Vec3> = places(g, slot).iter().zip(&g.verts).filter(|(a, _)| gone(f, a) > -0.02).map(|(_, v)| g.at[v.0]).collect();
    at.dedup();
    at
}

fn mix(a: Vec3, b: Vec3, k: f32) -> Vec3 {
    a.lerp(b, k.clamp(0.0, 1.0))
}

/// One within `half` of the middle of each `every`, with an edge a texel wide.
fn bar(x: f32, every: f32, half: f32) -> f32 {
    let off = (x - (x / every).round() * every).abs();
    ((half - off) / TEXEL + 0.5).clamp(0.0, 1.0)
}

/// How dark and light the cloth's threads make a colour.
fn woven(c: Vec3, light: f32, undyed: f32) -> Vec3 {
    if light > 0.0 && undyed > 0.0 { mix(c * (1.0 + light * (1.0 - undyed)), Vec3::new(206.0, 210.0, 214.0), light * undyed) } else { c * (1.0 + light) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Trims {
    pub front: Front,
    pub open: bool,
    pub ribbed: bool,
    pub cuff: bool,
    pub tucked: bool,
    pub pockets: bool,
    pub cargo: bool,
    pub laces: bool,
    /// How large its panels are drawn, if not as large as they are (0).
    pub zoom: f32,
}

/// What is sewn on each texel of a garment's picture.
fn sewn(f: &Finish, slot: &str, id: &str, sheet: &Sheet, g: &Garment, trims: Trims) -> Vec<Made> {
    let kind = stitch::Kind { id, fabric: f.material, pockets: trims.pockets, cargo: trims.cargo, open: trims.open, ribbed: trims.ribbed, cuff: trims.cuff, tucked: trims.tucked, seams: f.seams };
    let mut to = vec![Made::default(); N * N];
    let rows = N.div_ceil(16);
    std::thread::scope(|s| {
        for (part, to) in to.chunks_mut(rows * N).enumerate() {
            s.spawn(move || {
                let from = part * rows;
                for (i, (o, to)) in lay(sheet, from, to.len() / N).iter().zip(to).enumerate().filter(|x| x.1.0.0 > 0) {
                    let (u, v) = ((i % N) as f32 * TEXEL, PICTURE - ((from + i / N) as f32 + 0.5) * TEXEL);
                    if slot == "shoes" {
                        let (a, right) = (&o.1, u > 1.0);
                        *to = stitch::shoe(&g.marks.feet[right as usize], Vec3::new(a[0], a[1], a[2]), if right { -1.0 } else { 1.0 }, v > SOLES - 0.01);
                        continue;
                    }
                    // The body of a top and its sleeves, or legs: not what is sewn on it already.
                    let (body, sleeve) = if slot == "bottom" { (v < TURNED - 0.03, false) } else { (v < STRIPS + 0.02, (SLEEVES - 0.03..HOOD - 0.015).contains(&v) && !(0.86..1.14).contains(&u)) };
                    if !body && !sleeve {
                        continue;
                    }
                    let a = &o.1;
                    let spot = stitch::Spot { at: Vec2::new(a[0], a[1]), front: u < 1.0, sleeve, edge: a[3], seam: a[7], across: a[6] };
                    *to = stitch::made(&kind, &g.marks, &spot);
                }
            });
        }
    });
    to
}

/// Its picture, how rough it is (in green, as glTF has it), for a look this painted, and if
/// asked for its relief.
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish(f: &Finish, color: Color, (slot, id): (&str, &str), sheet: Option<&Sheet>, painted: f32, trims: Trims, g: Option<&Garment>, relieved: bool) -> ([Texture; 2], Option<Texture>) {
    let folds = g.and_then(folds);
    let folds = folds.as_deref();
    let made = sheet.zip(g).filter(|_| if slot == "shoes" { trims.laces } else { is_sewn(f, trims) }).map(|(s, g)| sewn(f, slot, id, s, g, trims));
    let made = made.as_deref();
    let (kind, tile) = (kind(f.material), tile(f.material));
    let vec = |c: Color| Vec3::from(c.0.map(|c| c as f32));
    let (first, other) = (vec(color), vec(second(f, color)));
    // A brush leaves most of the weave out.
    let shows = kind.shows * (1.0 + 0.8 * f.texture) * (1.0 - 0.85 * painted);
    let grey = first_grey(color);
    // Jeans are sewn with yellow thread; else it is a shade off the cloth.
    let thread = if f.material == Fabric::Denim { Vec3::new(198.0, 146.0, 78.0) } else if grey > 90.0 { Vec3::from(color.0.map(|c| c as f32)) * 0.72 } else { mix(Vec3::from(color.0.map(|c| c as f32)), Vec3::splat(215.0), 0.3) };
    let size = 2f32.powf(f.scale * 1.4);
    // The middles of the panels.
    let apart = if slot == "bottom" && id != "base_skirt" { 0.5 } else { 1.0 };
    let print = |x: usize, y: usize, at: Option<&At>| -> Vec3 {
        let (u, v) = ((x as f32 + 0.5) * TEXEL, PICTURE - (y as f32 + 0.5) * TEXEL);
        let along = u;
        // A boot's sole is rubber: the pattern's colour if one is given, else nearly black.
        if slot == "shoes" && v > SOLES - 0.01 {
            return f.second.map_or(Vec3::new(31.0, 29.0, 27.0), vec);
        }
        let u = (u / apart).fract() * apart - apart / 2.0;
        // The band round the neck is cut from plain cloth, and with stripes so are a collar and cuffs.
        let trim = v > if slot == "bottom" { TRIMS - 0.03 } else { HOOD - 0.015 };
        let front = slot != "bottom" && v > STRIPS - 0.01 && v < HOOD - 0.015 && (0.88..1.12).contains(&along);
        if front && along < 0.93 {
            // Buttons: paler than dark cloth, darker than pale.
            return if first.dot(Vec3::new(0.3, 0.59, 0.11)) > 90.0 { first * 0.42 } else { mix(first, Vec3::splat(225.0), 0.55) };
        }
        if front && trims.front == Front::Zip {
            // Teeth where the two sides meet, each on its tape.
            let teeth = if !trims.open { (along - 1.0).abs() < 0.0032 } else if along < 1.0 { along < 1.0 - APART - 0.0035 } else { along > 1.0 + APART + 0.0035 };
            return if teeth { Vec3::splat(if (v / 0.004).fract() < 0.5 { 196.0 } else { 92.0 }) } else { first * 0.62 };
        }
        // Ribs at the hem and the cuffs of a jacket.
        if trims.ribbed && (v < 0.02 + RIBS || v > TRIMS - 0.01 && along > 1.15) {
            let rib = (((along / 0.0075).fract() - 0.5).abs() * 2.0 - 0.5).clamp(-0.25, 0.25);
            return if f.pattern == Pattern::TwoTone { other } else { first } * (0.86 + rib * 0.5);
        }
        let band = slot != "bottom" && ((0.93..0.985).contains(&v) || front || trim && f.pattern == Pattern::Stripes);
        // What is turned up shows the cloth's other side, where denim is hardly dyed.
        let first = if slot == "bottom" && f.material == Fabric::Denim && !trim && v > TURNED - 0.03 { mix(first, Vec3::new(206.0, 210.0, 214.0), 0.5) } else { first };
        // What is drawn smaller there has a smaller pattern, to be as large on the cloth.
        let size = if trims.zoom > 0.0 && v < if slot == "bottom" { TURNED } else { STRIPS } - 0.03 { size * trims.zoom } else { size };
        match f.pattern {
            Pattern::Solid => first,
            Pattern::Stripes | Pattern::Pinstripes | Pattern::Plaid if band => first,
            Pattern::Stripes => mix(first, other, bar(v, 0.05 * size, 0.0105 * size)),
            Pattern::Pinstripes => mix(first, other, bar(u, 0.028 * size, 0.0011 * size.max(0.7)) * 0.85),
            Pattern::Plaid => {
                let every = 0.11 * size;
                let band = |x: f32| bar(x, every, every * 0.2);
                let line = |x: f32| bar(x + every / 2.0, every, every * 0.022).max(bar(x, every, every * 0.016));
                let c = mix(first, other, (band(u) + band(v)) * 0.42);
                mix(c, mix(other, Vec3::splat(255.0), 0.25), (line(u) + line(v)) * 0.4)
            }
            Pattern::Camo => {
                let Some(a) = at else { return first };
                let p = Vec3::new(a[0], a[1] * 1.5, a[2]) / (0.085 * size);
                let bent = p + Vec3::new(noise(p * 1.7 + 3.0), noise(p * 1.7 + 31.0), 0.0) * 0.9;
                let patch = |by: f32, more: f32| ((cloudy(bent + by) - more) * 0.085 * size / TEXEL * 0.6 + 0.5).clamp(0.0, 1.0);
                let c = mix(first, first * 0.62, patch(0.0, 0.53));
                let c = mix(c, other, patch(50.0, 0.57));
                mix(c, first.min(other) * 0.34, patch(90.0, 0.63))
            }
            // Sleeves and the band are laid out over the front and back.
            Pattern::TwoTone if slot != "bottom" => if v > 0.93 { other } else { first },
            Pattern::TwoTone => mix(first, other, at.map_or(0.0, |a| ((0.026 * size - a[6]) / TEXEL + 0.5).clamp(0.0, 1.0))),
        }
    };
    let torn = is_torn(f, slot);
    // Leather and a coated shell tear clean; the rest frays.
    let (frays, frays_pale) = match f.material { Fabric::Leather => (0.0, 0.35), Fabric::Shell => (0.25, 0.3), Fabric::Felt => (0.2, 0.3), Fabric::Denim => (1.0, 0.95), _ => (0.8, 0.5) };
    let dyed = |x: usize, y: usize, at: Option<&At>| -> ([u8; 4], [u8; 4]) {
        let t = tile[y % TILE * TILE + x % TILE];
        let mut c = print(x, y, at);
        let mut rough = (kind.rough + t[3] * 0.3 - 0.4 * f.shine).max(if f.shine > 0.0 { 0.12 } else { 0.0 });
        let (u, v) = ((x as f32 + 0.5) * TEXEL, PICTURE - (y as f32 + 0.5) * TEXEL);
        if slot != "bottom" && (BUTTONS - 0.02..HOOD - 0.015).contains(&v) && (0.88..0.93).contains(&u) {
            rough = 0.35;
        }
        if slot == "shoes" && v > SOLES - 0.01 {
            rough = 0.82;
        }
        let mut undyed = kind.undyed;
        if let Some(a) = at.filter(|_| f.worn > 0.0) {
            let p = Vec3::new(a[0], a[1], a[2]);
            let (broad, fine) = (cloudy(p * 22.0), noise(p * 420.0));
            let fade = (f.worn * a[4] * (0.35 + 1.1 * broad) * (0.8 + 0.4 * fine) * kind.fades).min(0.85);
            let grey = Vec3::splat(c.dot(Vec3::new(0.3, 0.59, 0.11)));
            c = mix(c, mix(mix(c, grey, 0.3), Vec3::new(214.0, 212.0, 206.0), 0.6), fade);
            undyed *= 1.0 - fade * 0.5;
            let grime = f.worn * a[5] * ((broad - 0.28) * 2.4).clamp(0.0, 1.0) * 0.8;
            c *= mix(Vec3::ONE, Vec3::new(0.52, 0.43, 0.34), grime);
            rough += (0.75 - rough).max(0.0) * (fade + grime).min(1.0);
        }
        let mut c = woven(c, t[0] * shows, undyed);
        if let Some(folds) = folds {
            // Less light gets in a fold, and what stands up is rubbed.
            let high = folds.0[y * N + x][2];
            c *= 1.0 + if high < 0.0 { 0.28 * high } else { 0.07 * high };
        }
        if let Some(a) = at.filter(|_| f.texture > 0.0) {
            // No dye takes quite evenly.
            let p = Vec3::new(a[0], a[1], a[2]);
            c *= 1.0 + f.texture * (0.34 * (cloudy(p * 13.0) - 0.5) + 0.16 * (noise(p * 95.0) - 0.5));
        }
        if let Some(m) = made.map(|m| m[y * N + x]) {
            c *= 1.0 - m.dark;
            c = mix(c, thread, m.thread * 0.85);
            if m.metal > 0.0 {
                c = mix(c, Vec3::splat(if f.material == Fabric::Denim { 150.0 } else { 118.0 }), m.metal);
                rough += (0.35 - rough) * m.metal;
            }
        }
        if let Some(a) = at.filter(|_| f.stain > 0.0) {
            let p = scattered(f, a) + 11.0;
            let size = 0.11 * 2f32.powf(f.stain_size * 1.6);
            let much = f.stain * there(f.stain_place, a[8]);
            let high = cloudy(p / size) + 0.05 * (noise(p * 160.0) - 0.5);
            let least = 0.8 - 0.62 * much;
            let soak = |by: f32| ((high - least + by) / 0.07).clamp(0.0, 1.0);
            let pool = soak(0.0);
            // Drops round it, the fewer the further off.
            let drops = ((noise(p * 105.0) * 0.65 + noise(p * 47.0 + 5.0) * 0.35 - 0.7) / 0.04).clamp(0.0, 1.0) * soak(0.09);
            let on = if much > 0.0 { pool.max(drops) } else { 0.0 };
            if on > 0.0 {
                let wet = f.stain_wet;
                // Darkest at its rim where it dried, and thinner in the middle.
                let rim = pool * (1.0 - soak(-0.07)) * (1.0 - wet);
                let thin = 0.93 + 0.05 * wet + 0.07 * rim - 0.2 * (1.0 - wet) * noise(p * 31.0);
                let of = vec(f.stain_color.unwrap_or(STAIN)) * (1.0 + t[0] * shows * 0.8) * (1.0 - 0.22 * rim) * (1.0 - 0.2 * wet);
                c = mix(c, of * (0.6 + 0.4 * first_grey_of(c) / 255.0), on * thin);
                rough += (0.97 - 0.72 * wet - rough) * on;
            }
        }
        let mut whole = 255;
        if let Some(a) = at.filter(|_| torn) {
            let (u, v) = ((x as f32 + 0.5) * TEXEL, PICTURE - (y as f32 + 0.5) * TEXEL);
            // What closes it, its waistband and its collar hold.
            let held = if slot == "bottom" { v > TRIMS - 0.03 } else { v > HOOD - 0.015 || v > STRIPS - 0.01 && (0.88..1.12).contains(&u) };
            let into = if held { gone(&Finish { holes: 0.0, ..*f }, a) } else { gone(f, a) };
            // Loose threads reach in from the edge, a few of them right across.
            let p = Vec3::new(a[0], a[1], a[2]);
            let row = (a[1] / 0.0046).round();
            let long = hash(row as i32, (a[0] * 14.0).floor() as i32, 3);
            let threads = bar(a[1] + 0.0012 * (noise(p * 70.0) - 0.5), 0.0046, 0.0005) * if long > 0.86 { 0.03 } else { 0.007 * long };
            if into > frays * threads {
                whole = 0;
            }
            // Worn thin and pale up to it.
            let pale = ((into + 0.0028) / 0.0028).clamp(0.0, 1.0) * frays_pale;
            c = mix(c, mix(c, Vec3::new(214.0, 210.0, 200.0), 0.75), pale * (0.4 + 0.6 * noise(p * 600.0)));
        }
        // Less shine when painted, but leather is still leather.
        let dull = painted * 0.45;
        let rough = rough * (1.0 - dull) + 0.95 * dull;
        let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        ([byte(c.x), byte(c.y), byte(c.z), whole], [255, byte(rough * 255.0), 0, 255])
    };

    let (mut px, mut touch) = (vec![0u8; N * N * 4], vec![0u8; N * N * 4]);
    let rows = N.div_ceil(16);
    std::thread::scope(|s| {
        for (part, (px, touch)) in px.chunks_mut(rows * N * 4).zip(touch.chunks_mut(rows * N * 4)).enumerate() {
            let dyed = &dyed;
            s.spawn(move || {
                let from = part * rows;
                let on = sheet.map(|s| lay(s, from, px.len() / N / 4));
                for (i, (c, r)) in px.as_chunks_mut::<4>().0.iter_mut().zip(touch.as_chunks_mut::<4>().0).enumerate() {
                    let at = on.as_ref().map(|o| &o[i]).filter(|o| o.0 > 0).map(|o| &o.1);
                    (*c, *r) = dyed(i % N, from + i / N, at);
                }
            });
        }
    });
    ([px, touch].map(|px| Texture::new(RgbaImage::from_raw(N as u32, N as u32, px).unwrap())), relieved.then(|| relief(f, folds, made)))
}

/// Creases drawn in ink: on a collar from where it folds over, and off the edges of the neck and
/// the front, down and outward, as cloth pulls there.
pub(crate) fn crease(px: &mut [u8], sheet: &Sheet, trims: Trims, much: f32) {
    // One stroke to so much (`every`) along an edge: `x` along it, `d` in from it, both in metres.
    let strokes = |x: f32, d: f32, every: f32, long: f32, seed: i32| -> f32 {
        let at = x / every;
        (at.floor() as i32 - 1..=at.floor() as i32 + 1).map(|i| {
            let rand = |n: i32| hash(i, n, seed);
            if rand(0) > 0.75 {
                return 0.0;
            }
            let long = long * (0.35 + 0.65 * rand(1));
            let t = d / long;
            if !(0.0..1.0).contains(&t) {
                return 0.0;
            }
            // A little bent, and thin at its end.
            let mid = (i as f32 + 0.5 + 0.5 * (rand(2) - 0.5)) * every + (rand(3) - 0.2) * 0.7 * long * t * t;
            let half = (0.0014 + 0.0008 * rand(4)) * (1.0 - t).powf(0.8) + 0.002 * (1.0 - t * 7.0).max(0.0);
            ((half - (x - mid).abs()) / TEXEL + 0.5).clamp(0.0, 1.0) * (half / 0.0004).min(1.0)
        }).fold(0.0, f32::max)
    };
    let rows = N.div_ceil(16);
    std::thread::scope(|s| {
        for (part, px) in px.chunks_mut(rows * N * 4).enumerate() {
            let strokes = &strokes;
            s.spawn(move || {
                let from = part * rows;
                let on = lay(sheet, from, px.len() / N / 4);
                for (i, (p, o)) in px.as_chunks_mut::<4>().0.iter_mut().zip(&on).enumerate().filter(|x| x.1.1.0 > 0) {
                    let (u, v) = (((i % N) as f32 + 0.5) * TEXEL, PICTURE - ((from + i / N) as f32 + 0.5) * TEXEL);
                    let [x, _, z, edge, ..] = o.1;
                    let ink = if v > TRIMS - 0.012 && u < 0.9 {
                        // The collar, up from its edge and to the back.
                        let over = v - TRIMS;
                        strokes((u - 0.5).abs() + over * 0.8, over.max(0.0), 0.034, 0.042, if u < 0.5 { 5 } else { 6 })
                    } else if v < STRIPS && u < 1.0 && z > 0.0 && trims.open && x.abs() < 0.14 {
                        // Down an open front.
                        strokes(v + edge * 0.8, edge, 0.075, 0.085, 9)
                    } else {
                        0.0
                    };
                    if ink > 0.0 {
                        (0..3).for_each(|c| p[c] = (p[c] as f32 * (1.0 - 0.8 * much * ink)) as u8);
                    }
                }
            });
        }
    });
}

fn first_grey_of(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.3, 0.59, 0.11)).min(255.0)
}

fn first_grey(c: Color) -> f32 {
    let [r, g, b] = c.0.map(|c| c as f32);
    0.3 * r + 0.59 * g + 0.11 * b
}

/// Whether anything sewn is drawn on it.
pub(crate) fn is_sewn(f: &Finish, t: Trims) -> bool {
    f.seams > 0.0 || t.pockets || t.cargo || t.laces
}

/// What is known of each texel of `many` rows: 2 on the cloth, 1 just past its edge, so that
/// nothing else shows there from afar, 0 where there is nothing.
fn lay(s: &Sheet, from: usize, many: usize) -> Vec<(u8, At)> {
    const OVER: f32 = 4.0;
    let mut out = vec![(0, [0.0; 12]); N * many];
    for t in s.indices.as_chunks::<3>().0 {
        let t = t.map(|i| i as usize);
        let p = t.map(|i| s.uv[i] * N as f32);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        let (lo, hi) = (p[0].min(p[1]).min(p[2]) - OVER, p[0].max(p[1]).max(p[2]) + OVER);
        if area.abs() < 1e-4 || hi.y < from as f32 || lo.y >= (from + many) as f32 {
            continue;
        }
        // How far past each side a texel may be, as a share.
        let past = [0, 1, 2].map(|k| OVER * p[(k + 1) % 3].distance(p[(k + 2) % 3]) / area.abs());
        for y in (lo.y.max(from as f32) as usize)..=(hi.y.max(0.0) as usize).min(from + many - 1) {
            for x in (lo.x.max(0.0) as usize)..=(hi.x.max(0.0) as usize).min(N - 1) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
                let here = if k.iter().all(|v| *v >= -0.001) { 2 } else { 1 };
                let o = &mut out[(y - from) * N + x];
                if here > o.0 && k.iter().zip(past).all(|(v, past)| *v >= -past) {
                    // Past the edge it is as at the edge.
                    let k = k.map(|v| v.clamp(0.0, 1.0));
                    let all: f32 = k.iter().sum();
                    *o = (here, std::array::from_fn(|c| (0..3).map(|i| s.at[t[i]][c] * k[i]).sum::<f32>() / all));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings, Wear};

    /// What a top and a bottom made of this are drawn with: each its colour, relief and touch.
    fn made(f: Finish, settings: Settings) -> [[Vec<u8>; 3]; 2] {
        let mut wear = Wear::default().with("top", "base_top").with("bottom", "base_bottom");
        ["top", "bottom"].iter().for_each(|s| wear.refinish(s, f));
        let mut h = Human::new(settings);
        h.dress(&wear);
        h.paint();
        let m = &h.model.materials;
        std::array::from_fn(|i| {
            // The mouth comes last.
            let m = &m[m.len() - 3 + i];
            [&m.base_tex, &m.normal_tex, &m.mr_tex].map(|t| h.model.images[t.as_ref().unwrap().image.unwrap()].as_ref().unwrap().levels[3].2.clone())
        })
    }

    #[test]
    fn each_fabric_and_pattern_is_its_own_and_each_weave_tiles() {
        let of = |material, pattern| made(Finish { material, pattern, ..Default::default() }, Settings::default());
        let all: Vec<_> = Fabric::ALL.iter().map(|f| of(f.2, Pattern::Solid)).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| (0..2).all(|g| (0..3).all(|map| a[g][map] != b[g][map]))), "{:?}", Fabric::ALL[i].2);
        }
        let all: Vec<_> = Pattern::ALL.iter().map(|p| of(Fabric::Cotton, p.2)).collect();
        for (i, a) in all.iter().enumerate() {
            // Printed on: the cloth's relief is the same.
            assert!(all[..i].iter().all(|b| (0..2).all(|g| a[g][0] != b[g][0] && a[g][1] == b[g][1])), "{:?}", Pattern::ALL[i].2);
        }
        for (_, name, f) in Fabric::ALL {
            let t = tile(f);
            let step = |a: usize, b: usize| (0..TILE).map(|y| (t[y * TILE + a][1] - t[y * TILE + b][1]).abs()).sum::<f32>() / TILE as f32;
            let inside = (0..TILE - 1).map(|x| step(x, x + 1)).fold(0.0, f32::max);
            assert!(step(TILE - 1, 0) <= inside * 1.3, "{name}: {} beside {inside}", step(TILE - 1, 0));
            let mean = t.iter().map(|t| t[0]).sum::<f32>() / t.len() as f32;
            assert!(mean.abs() < 0.03, "{name} would change the colour chosen: {mean}");
        }
    }

    #[test]
    fn stains_and_tears_grow_and_what_is_under_a_hole_is_drawn() {
        let of = |f: Finish| {
            let mut wear = Wear::default().with("top", "base_top").with("bottom", "base_bottom");
            ["top", "bottom"].iter().for_each(|s| wear.refinish(s, f));
            let mut h = Human::new(Settings::default());
            h.dress(&wear);
            h.paint();
            let m = &h.model.materials[h.model.materials.len() - 3];
            let px = h.model.images[m.base_tex.as_ref().unwrap().image.unwrap()].as_ref().unwrap().levels[2].2.clone();
            (px, m.alpha, h.model.meshes[0].prims[0].indices.len(), h.under())
        };
        let gone = |px: &[u8]| px.as_chunks::<4>().0.iter().filter(|p| p[3] < 128).count();
        let sum = |px: &[u8]| px.as_chunks::<4>().0.iter().map(|p| p[0] as u64).sum::<u64>();
        let whole = of(Finish::default());
        let [some, much] = [0.3, 0.9].map(|stain| of(Finish { stain, ..Default::default() }));
        assert!(sum(&whole.0) > sum(&some.0) && sum(&some.0) > sum(&much.0));
        assert!(gone(&much.0) == 0 && much.1 == wundur_render::gltf::Alpha::Opaque && much.2 == whole.2);
        let [some, much] = [0.3, 0.9].map(|holes| of(Finish { holes, ..Default::default() }));
        assert!(gone(&some.0) > 0 && gone(&much.0) > gone(&some.0) * 2);
        assert!(much.1 == wundur_render::gltf::Alpha::Mask(0.5) && much.2 > whole.2);
        // Nobody is undressed by a hole.
        assert!(much.3.iter().all(Option::is_some));
        let [some, much] = [0.3, 0.9].map(|ragged| of(Finish { ragged, ..Default::default() }));
        assert!(gone(&some.0) > 0 && gone(&much.0) > gone(&some.0) * 2);
        let other = of(Finish { holes: 0.9, scatter: 0.5, ..Default::default() });
        assert!(other.0 != of(Finish { holes: 0.9, ..Default::default() }).0);
    }

    #[test]
    fn wear_fades_it_and_a_drawn_look_takes_the_weave_out() {
        let denim = Finish { material: Fabric::Denim, ..Default::default() };
        let light = |m: &[[Vec<u8>; 3]; 2]| m[1][0].iter().map(|c| *c as f64).sum::<f64>();
        let [new, half, old] = [0.0, 0.5, 1.0].map(|worn| light(&made(Finish { worn, ..denim }, Settings::default())));
        assert!(new < half && half < old, "{new} {half} {old}");
        // What a corner shows where there is no cloth is the weave alone.
        let rough = |s: Settings| { let m = made(denim, s); let px = &m[1][0][..4 * 4000]; let of = px.iter().step_by(4).map(|c| *c as f32).collect::<Vec<_>>(); let mean = of.iter().sum::<f32>() / of.len() as f32; of.iter().map(|c| (c - mean).abs()).sum::<f32>() };
        assert!(rough(Settings::default().with("painted_clothes", 1.0)) < rough(Settings::default()) * 0.4);
    }

    /// Whatever Wundur cuts can be painted with everything there is.
    #[test]
    fn all_of_it_can_be_worn_and_sewn() {
        for (slot, id) in [("shoes", "base_boots"), ("bottom", "base_bottom"), ("outer", "base_overshirt"), ("top", "base_top")] {
            let mut wear = Wear::default().with(slot, id);
            ["seams", "texture", "worn"].iter().for_each(|n| { wear.sit(slot, n, 1.0); });
            let mut h = Human::new(Settings::default());
            h.dress(&wear);
            h.paint();
        }
    }

    /// The same body and clothes again are the same pictures; another hem moves what depends on it.
    #[test]
    fn it_is_painted_again_only_when_something_changed() {
        // One that has not fallen, nor is anything sewn on it to be seen: its relief is its weave's.
        let mut wear: Wear = serde_json::from_str(r#"{"bottom":{"id":"base_bottom"}}"#).unwrap();
        wear.refinish("bottom", Finish { worn: 1.0, ..Default::default() });
        let mut h = Human::new(Settings::default());
        let ids = |h: &mut Human, w: &Wear| {
            h.dress(w);
            h.paint();
            h.model.images[h.model.images.len() - 6..].iter().take(3).map(|t| t.as_ref().unwrap().id()).collect::<Vec<_>>()
        };
        let first = ids(&mut h, &wear);
        assert_eq!(ids(&mut h, &wear), first);
        wear.sit("bottom", "length", -1.0);
        let short = ids(&mut h, &wear);
        assert!(short[0] != first[0] && short[1] == first[1]);
        wear.paint("bottom", Some(Color([120, 20, 20])));
        assert!(ids(&mut h, &wear)[0] != short[0]);
    }
}
