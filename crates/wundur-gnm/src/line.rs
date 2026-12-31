//! The line comics draw along the edge of a jaw, from under one ear round the chin to under the other. A border goes
//! round a head only where nothing is behind it: in front of the neck there is this instead. It is one stroke of a brush
//! and painted into the skin's picture: ink, thin at the ears and heavy at the chin, a brown shade over it, and a little
//! of the jaw's shadow under it. Where the skin turns away from who looks, as it does at the sides of a jaw seen from the
//! front, that is too thin to see: in the middle of the ink a thin edge of the same stands out of the skin.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3, Vec4};

use crate::body::{Hold, together};
use crate::data::Gnm;
use crate::light::ease;

/// How many places it has from end to end, and how many corners the edge has round each.
const PLACES: usize = 121;
const ROUND: usize = 8;

/// Where it is on GNM's usual person: from the middle of the chin to the lobe of their left ear (millimetres).
const USUAL: [[f32; 3]; 11] = [[0.0, 1489.0, 134.5], [16.9, 1490.9, 129.0], [28.7, 1496.2, 120.5], [41.0, 1502.0, 106.0], [52.3, 1509.2, 91.8], [59.8, 1518.6, 79.6], [63.2, 1525.0, 71.9], [65.1, 1530.0, 65.5], [66.1, 1535.1, 58.7], [67.1, 1540.1, 54.9], [68.8, 1544.9, 51.3]];

/// How often it is evened out to be one sweep on everybody ([`even`]).
const EVEN: usize = 8;

/// How hard the brush is pressed so far of the way to an ear.
const PRESSED: [[f32; 2]; 6] = [[0.0, 1.0], [0.25, 0.95], [0.5, 0.85], [0.7, 0.68], [0.9, 0.42], [1.0, 0.12]];

/// How thick its ink is where it is pressed most, of the border's thickness; how much of that is over its middle; and
/// how thick the edge is, which is smaller than the ink, and how far of itself that is out of the skin.
const THICK: f32 = 0.85;
const OVER: f32 = 0.75;
const EDGE: f32 = 0.325;
const OUT: f32 = 0.15;

/// The ink, a warm black. What the brown shade over it takes of the skin's colour, and how wide that is (metres); and
/// the same of the shadow under it.
const INK: Vec3 = Vec3::new(38.0, 14.0, 10.0);
const BROWN: Vec3 = Vec3::new(0.36, 0.45, 0.5);
const BAND: f32 = 0.0018;
const SHADOW: Vec3 = Vec3::new(0.1, 0.15, 0.17);
const NECK: f32 = 0.003;

/// For a thinner border than this (metres) both are weaker too.
const FULL: f32 = 0.002;

/// From how far round it is looked at where it goes to an ear (degrees): from there it is as thick as it should be.
const SEEN: f32 = 50.0;

/// How far from it nothing is drawn any more (metres).
const FAR: f32 = 0.014;

/// How near the hairs of a beard or a mask are where they are over it, and how far they go on past it (metres): the ends
/// of a moustache don't. Over how many of its places it thins out before that; and of how many what is over it is only
/// a lock, and what is left of it only a scratch.
const UNDER: f32 = 0.009;
const PAST: f32 = 0.002;
const THINS: usize = 8;
const LOCK: usize = 12;
const SCRATCH: usize = 36;

/// One place of it: the triangle of the skin it lies on, by its points, how much of each, and how far off that it is.
struct Place {
    on: [usize; 3],
    much: Vec3,
    off: Vec3,
}

pub struct Line {
    places: Vec<Place>,
    /// How much of it is seen at each of them: nothing under a beard.
    seen: Vec<f32>,
}

/// How far round it a place is: -1 under their right ear, 0 at the chin, 1 under their left ear.
fn side(i: usize) -> f32 {
    i as f32 / (PLACES - 1) as f32 * 2.0 - 1.0
}

/// How hard the brush is pressed there.
fn pressed(side: f32) -> f32 {
    let i = PRESSED.partition_point(|p| p[0] < side.abs()).clamp(1, PRESSED.len() - 1);
    let ([a, from], [b, to]) = (PRESSED[i - 1], PRESSED[i]);
    from + (to - from) * ((side.abs() - a) / (b - a)).clamp(0.0, 1.0)
}

/// The skin round a jaw, in triangles, by its corners.
fn skin() -> &'static [[u32; 3]] {
    static SKIN: OnceLock<Vec<[u32; 3]>> = OnceLock::new();
    SKIN.get_or_init(|| {
        let gnm = Gnm::get();
        let there = |c: &u32| { let v = gnm.corners[*c as usize] as usize; let p = gnm.points[v]; gnm.from_inside[v] > 2 && p.y > 1.44 && p.y < 1.6 && p.z > 0.0 && p.x.abs() < 0.12 };
        gnm.triangles.as_chunks::<3>().0.iter().filter(|t| t.iter().all(there)).copied().collect()
    })
}

fn points_of(t: [u32; 3]) -> [usize; 3] {
    t.map(|c| Gnm::get().corners[c as usize] as usize)
}

/// How much of each corner of a triangle its place nearest to `p` is.
pub(crate) fn nearest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let n = (b - a).cross(c - a);
    let k = Vec3::new((c - b).cross(p - b).dot(n), (a - c).cross(p - c).dot(n), (b - a).cross(p - a).dot(n)) / n.length_squared().max(1e-18);
    if k.min_element() >= 0.0 {
        return k;
    }
    // On one of its sides.
    let along = |a: Vec3, b: Vec3| ((p - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
    let (x, y, z) = (along(a, b), along(b, c), along(c, a));
    let far = |k: &Vec3| (a * k.x + b * k.y + c * k.z).distance_squared(p);
    [Vec3::new(1.0 - x, x, 0.0), Vec3::new(0.0, 1.0 - y, y), Vec3::new(z, 0.0, 1.0 - z)].into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
}

fn of(all: &[Vec3], on: [usize; 3], much: Vec3) -> Vec3 {
    all[on[0]] * much.x + all[on[1]] * much.y + all[on[2]] * much.z
}

impl Place {
    /// The place of the skin nearest to `p`, which is on it or close by.
    fn at(p: Vec3, points: &[Vec3]) -> Place {
        let near = |t: &[usize; 3]| points[t[0]].distance_squared(p) < 0.015 * 0.015;
        let found = skin().iter().map(|t| points_of(*t)).filter(near).map(|t| { let k = nearest(p, t.map(|v| points[v])); (t, k, of(points, t, k)) }).min_by(|a, b| a.2.distance_squared(p).total_cmp(&b.2.distance_squared(p)));
        let (on, much, at) = found.unwrap_or_else(|| { let t = points_of(skin()[0]); (t, Vec3::X, p) });
        Place { on, much, off: p - at }
    }
}

/// Each place but the ends half way to between those beside it, so many times.
fn even(line: &mut [Vec3], times: usize) {
    for _ in 0..times {
        let was = line.to_vec();
        (1..line.len() - 1).for_each(|i| line[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
    }
}

/// Which way it goes on at each of its places.
fn ways(at: &[Vec3]) -> Vec<Vec3> {
    (0..at.len()).map(|i| (at[(i + 1).min(at.len() - 1)] - at[i.saturating_sub(1)]).normalize_or(Vec3::X)).collect()
}

/// Where it is on the skin of the usual person.
fn usual() -> &'static [Place] {
    static USUALLY: OnceLock<Vec<Place>> = OnceLock::new();
    USUALLY.get_or_init(|| {
        let half = USUAL.map(|p| Vec3::from(p) / 1000.0);
        let through: Vec<Vec3> = half[1..].iter().rev().map(|p| p.with_x(-p.x)).chain(half).collect();
        // A smooth curve through all of them, and places on it as far from each other.
        let at = |i: usize| through[i.clamp(1, through.len()) - 1];
        let mut fine: Vec<Vec3> = (1..through.len()).flat_map(|i| (0..20).map(move |k| (i, k as f32 / 20.0))).map(|(i, t)| {
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t) * 0.5
        }).collect();
        fine.extend(through.last());
        let mut long = vec![0.0];
        fine.windows(2).for_each(|w| long.push(long[long.len() - 1] + w[0].distance(w[1])));
        (0..PLACES).map(|i| {
            let far = long[long.len() - 1] * i as f32 / (PLACES - 1) as f32;
            let j = long.partition_point(|l| *l < far).clamp(1, fine.len() - 1);
            Place { off: Vec3::ZERO, ..Place::at(fine[j - 1].lerp(fine[j], (far - long[j - 1]) / (long[j] - long[j - 1])), &Gnm::get().points) }
        }).collect()
    })
}

/// Where the border comes to it, which seen from the front is at the sides of the jaw: how much each of the skin's points
/// is where it goes on in front of a neck or a collar, so that the edge of a face is one line with this one; how much
/// less thick it is there, where this one takes over; and beside which of its places that is.
fn joins() -> &'static [([f32; 2], usize)] {
    static JOINS: OnceLock<Vec<([f32; 2], usize)>> = OnceLock::new();
    JOINS.get_or_init(|| {
        let gnm = Gnm::get();
        let out = crate::body::normals(&gnm.points);
        let at: Vec<Vec3> = usual().iter().map(|p| of(&gnm.points, p.on, p.much)).collect();
        let ways = ways(&at);
        let mouth = &gnm.points[gnm.skin..gnm.points.len() - 2];
        let mouth = mouth.iter().map(|p| p.y).sum::<f32>() / mouth.len() as f32;
        (0..gnm.skin).map(|v| {
            let p = gnm.points[v];
            if gnm.from_inside[v] <= 2 || p.z < 0.0 { return ([0.0; 2], 0) }
            let (i, far) = at.iter().map(|q| q.distance(p)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            let (over, side) = ((p - at[i]).dot(out[v].cross(ways[i])), side(i).abs());
            // The corners of a mouth are close to the edge of a short jaw.
            let mouth = Vec3::new((p.x.abs() - 0.02).max(0.0), p.y - mouth, 0.0).length();
            let near = ease(far, 0.045, 0.03) * ease(mouth, 0.018, 0.028);
            // Over it, but for the lobes that hang beside its ends. At the corners of a jaw not so close over it: there
            // the skin turns down to the neck already. Under it only where they meet, beside the chin; under that and
            // under the corners it would be a second line beside this one.
            let from = 0.002 + 0.002 * ease(side, 0.5, 0.7);
            let above = ease(over, from, from + 0.004) * ease(side, 0.92, 0.78);
            let under = ease(over, -0.008, -0.003) * ease(side, 0.12, 0.3) * ease(side, 0.6, 0.45);
            ([above.max(under) * near, ease(over, 0.014, 0.002) * ease(side, 0.7, 0.4) * near], i)
        }).collect()
    })
}

impl Line {
    /// Find it on somebody at rest: it goes where it does on the usual person, on their own skin and in one sweep. Where
    /// something is right `over` it, it isn't seen.
    pub fn on(points: &[Vec3], normals: &[Vec3], over: &[Vec3]) -> Line {
        let mut at: Vec<Vec3> = usual().iter().map(|p| of(points, p.on, p.much)).collect();
        even(&mut at, EVEN);
        for _ in 0..3 {
            at.iter_mut().for_each(|p| *p -= Place::at(*p, points).off);
            even(&mut at, 1);
        }
        let places: Vec<Place> = at.iter().map(|p| Place::at(*p, points)).collect();
        let mut under: Vec<bool> = places.iter().zip(&at).zip(ways(&at)).map(|((on, p), way)| {
            let up = of(normals, on.on, on.much).cross(way).normalize_or(Vec3::Y);
            over.iter().any(|o| o.distance_squared(*p) < UNDER * UNDER && (*o - *p).dot(up) < -PAST)
        }).collect();
        for (covered, least) in [(true, LOCK), (false, SCRATCH)] {
            let mut from = 0;
            for part in under.clone().chunk_by(|a, b| a == b) {
                if part[0] == covered && part.len() < least {
                    under[from..from + part.len()].fill(!covered);
                }
                from += part.len();
            }
        }
        let off = |i: usize| (0..PLACES).filter(|j| under[*j]).map(|j| i.abs_diff(j)).min();
        let seen = (0..PLACES).map(|i| off(i).map_or(1.0, |n| ease(n as f32, 0.0, THINS as f32))).collect();
        Line { places, seen }
    }

    /// How the border comes to it at one of the skin's points ([`joins`]).
    pub fn joins(&self, point: usize) -> [f32; 2] {
        let (much, place) = joins()[point];
        much.map(|k| k * self.seen[place])
    }

    /// How hard the brush is pressed at one of its places, or so far on to the next.
    fn pressed(&self, i: usize, on: f32) -> f32 {
        let next = (i + 1).min(PLACES - 1);
        pressed(side(i) + (side(next) - side(i)) * on) * self.seen(i, on)
    }

    fn seen(&self, i: usize, on: f32) -> f32 {
        self.seen[i] + (self.seen[(i + 1).min(PLACES - 1)] - self.seen[i]) * on
    }

    /// Where it is now that the skin's points are there.
    fn places(&self, points: &[Vec3]) -> Vec<Vec3> {
        self.places.iter().map(|p| of(points, p.on, p.much) + p.off).collect()
    }

    /// Paint it on the skin's picture, so `wide`, of somebody at rest with a border so `thick` (metres): which of its
    /// pixels are others now, and what they were.
    pub fn paint(&self, points: &[Vec3], thick: f32, wide: usize, px: &mut [u8]) -> Vec<(usize, [u8; 4])> {
        let gnm = Gnm::get();
        let size = Vec2::new(wide as f32, (px.len() / 4 / wide) as f32);
        let at = self.places(points);
        let ways = ways(&at);
        let up: Vec<Vec3> = ways.iter().enumerate().map(|(i, way)| {
            let from = (SEEN * ease(side(i).abs(), 0.05, 0.4) * side(i).signum()).to_radians();
            Vec3::new(from.sin(), 0.0, from.cos()).cross(*way).normalize_or(Vec3::Y)
        }).collect();
        let much = (thick / FULL).min(1.0);
        let mut was = HashMap::new();
        for t in skin() {
            let p = points_of(*t).map(|v| points[v]);
            let middle = (p[0] + p[1] + p[2]) / 3.0;
            let (near, far) = at.iter().map(|q| q.distance(middle)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            let uv = t.map(|c| gnm.uv[c as usize] * size);
            let (out, all) = ((p[1] - p[0]).cross(p[2] - p[0]), (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]));
            if far > FAR || all.abs() < 1e-6 {
                continue;
            }
            // So much of the skin is half a pixel and a little.
            let soft = (out.length() / all.abs()).sqrt() * 0.6;
            let out = out.normalize_or(Vec3::Y);
            let (from, to) = (uv[0].min(uv[1]).min(uv[2]).floor(), uv[0].max(uv[1]).max(uv[2]).ceil().min(size - 1.0));
            for (x, y) in (from.y as usize..=to.y as usize).flat_map(|y| (from.x as usize..=to.x as usize).map(move |x| (x, y))) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - uv[0];
                let (b, c) = (q.perp_dot(uv[2] - uv[0]) / all, (uv[1] - uv[0]).perp_dot(q) / all);
                if b.min(c).min(1.0 - b - c) < -0.02 {
                    continue;
                }
                let q = p[0] * (1.0 - b - c) + p[1] * b + p[2] * c;
                let (i, k, on) = (near.saturating_sub(8)..(near + 8).min(PLACES - 1)).map(|i| {
                    let along = at[i + 1] - at[i];
                    let k = ((q - at[i]).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
                    (i, k, at[i] + along * k)
                }).min_by(|a, b| a.2.distance_squared(q).total_cmp(&b.2.distance_squared(q))).unwrap();
                let (side, off) = (side(i) + (side(i + 1) - side(i)) * k, q - on);
                // How far over it, as it is seen; and under it, as the skin goes.
                let far = if off.dot(out.cross(ways[i])) >= 0.0 { off.dot(up[i].lerp(up[i + 1], k)).max(off.length() / 3.0) } else { -off.length() };
                let to = (y * wide + x) * 4;
                let clean = *was.get(&to).unwrap_or(&<[u8; 4]>::try_from(&px[to..to + 4]).unwrap());
                let c = stroke(Vec3::new(clean[0] as f32, clean[1] as f32, clean[2] as f32), side, far, thick * THICK * self.pressed(i, k), much * self.seen(i, k), soft).round().to_array().map(|c| c as u8);
                if c != clean[..3] {
                    was.insert(to, clean);
                    px[to..to + 3].copy_from_slice(&c);
                }
            }
        }
        was.into_iter().collect()
    }

    /// How each corner of its edge is held: as the skin under it is.
    pub fn held(&self, skin: &[Hold]) -> (Vec<[u16; 4]>, Vec<Vec4>) {
        self.places.iter().flat_map(|p| [together(p.on.iter().zip(p.much.to_array()).map(|(v, k)| (skin[*v], k))); ROUND]).unzip()
    }

    /// The colours of its edge, which say how far before itself it is drawn: at the sides `more` times as far as at the
    /// chin, for a cheek bulges more.
    pub fn before(more: f32) -> Vec<Vec4> {
        (0..PLACES).flat_map(|i| [Vec3::ONE.extend(1.0 + (more - 1.0) * ease(side(i).abs(), 0.4, 0.55)); ROUND]).collect()
    }

    /// The triangles of its edge.
    pub fn triangles() -> Vec<u32> {
        let round = ROUND as u32;
        (0..PLACES as u32 - 1).flat_map(|i| (0..round).map(move |j| (i * round + j, i * round + (j + 1) % round))).flat_map(|(a, b)| [a, b, a + round, b, b + round, a + round]).collect()
    }

    /// The corners of its edge, and which way each faces, where the skin's points are now and face `out`, for a border
    /// so `thick` (metres).
    pub fn edge(&self, points: &[Vec3], out: &[Vec3], thick: f32) -> (Vec<Vec3>, Vec<Vec3>) {
        let at = self.places(points);
        let ways = ways(&at);
        (0..PLACES).flat_map(|i| {
            let (side, on) = (side(i), &self.places[i]);
            // At the ears it goes into the skin before the ink ends.
            let wide = thick * EDGE * self.pressed(i, 0.0) * ease(side.abs(), 1.0, 0.6);
            let up = of(out, on.on, on.much).reject_from(ways[i]).normalize_or(Vec3::Y);
            let (across, middle) = (ways[i].cross(up), at[i] + up * (wide * OUT));
            (0..ROUND).map(move |j| {
                let (s, c) = (j as f32 * TAU / ROUND as f32).sin_cos();
                let way = up * c + across * s;
                (middle + way * wide, way)
            })
        }).unzip()
    }
}

/// What the brush makes of the skin's colour so `far` over its middle (metres) and so far to a `side`, if its ink is so
/// `thick` there: `much` of the shades, and edges as `soft` as a pixel is large.
fn stroke(skin: Vec3, side: f32, far: f32, thick: f32, much: f32, soft: f32) -> Vec3 {
    let (top, low) = (thick * OVER, thick * (OVER - 1.0));
    // What is thinner than a pixel is fainter instead.
    let ink = ease(far, low - soft, low + soft) * ease(far, top + soft, top - soft) * (thick / (1.5 * soft)).min(1.0);
    // Wide at the chin, and gone before the ears.
    let band = ease(side.abs(), 0.72, 0.3);
    let wide = BAND * much * band;
    let brown = if wide > 0.0 { ease(far, top + wide * 1.35, top + wide * 0.75) * ease(far, -thick * 0.3, 0.0) * ease(band, 0.0, 0.5) } else { 0.0 };
    let shadow = if far < 0.0 { much * (1.0 + far / NECK).max(0.0).powi(2) * ease(side.abs(), 0.95, 0.6) } else { 0.0 };
    (skin * (Vec3::ONE - BROWN * brown) * (Vec3::ONE - SHADOW * shadow)).lerp(INK, ink)
}
