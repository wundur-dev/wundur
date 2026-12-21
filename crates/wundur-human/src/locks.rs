//! The undercut drawn again as separate locks: each is a middle line from the edge of the
//! shaved side over the top to the left, a rounded blade laid along it that ends in a point,
//! and its own strip of the picture. They are laid out on the packed body's head, in its
//! lengths (decimetres), as [`crate::hairdo`] is.

use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::hairdo::{MIDDLE, Made, Shape, smooth};

/// Places along a lock, and round it.
const ALONG: usize = 34;
const ROUND: usize = 14;

/// A place a lock's middle line goes through.
#[derive(Clone, Copy)]
enum At {
    /// On the skull: round it and up (degrees), and how far off the skin.
    Skull(f32, f32, f32),
    /// Hanging: round the head, how high, and how far out from the line through its middle.
    Hangs(f32, f32, f32),
}
use At::{Hangs, Skull};

struct Lock {
    line: &'static [At],
    /// Half as wide and half as thick as it is at its fullest.
    wide: f32,
    thick: f32,
    /// How far it waves to each side, and where in the wave it starts.
    wave: f32,
    turn: f32,
    /// How its end turns by itself: in (-1) or out (1).
    ends: f32,
    /// How much it goes with the hairline and the front lock's sliders.
    front: f32,
}

const fn lock(line: &'static [At], (wide, thick): (f32, f32), (wave, turn): (f32, f32), ends: f32, front: f32) -> Lock {
    Lock { line, wide, thick, wave, turn, ends, front }
}

/// From the front to the back: those that hang longest, the shorter ones over them, and a few
/// close to the skin that fill in behind.
const LOCKS: [Lock; 22] = [
    // The front lock: across the forehead in one sweep, past the brow, and down by the cheek.
    lock(&[Skull(-64.0, 37.0, 0.0), Skull(-42.0, 39.0, 0.19), Skull(-14.0, 37.0, 0.257), Skull(10.0, 31.0, 0.266), Skull(29.0, 20.0, 0.237), Hangs(45.0, 7.35, 0.98), Hangs(54.0, 6.85, 0.97), Hangs(57.0, 6.2, 0.9)], (0.28, 0.166), (0.05, 0.1), 0.0, 1.0),
    lock(&[Skull(-78.0, 40.0, 0.0), Skull(-52.0, 49.0, 0.234), Skull(-10.0, 52.0, 0.312), Skull(26.0, 42.0, 0.312), Skull(48.0, 24.0, 0.257), Hangs(60.0, 7.3, 1.16), Hangs(67.0, 6.8, 1.18), Hangs(68.0, 6.32, 1.02)], (0.3, 0.175), (0.1, 0.3), 0.2, 0.6),
    lock(&[Skull(-91.0, 42.0, 0.0), Skull(-66.0, 60.0, 0.265), Skull(10.0, 66.0, 0.335), Skull(54.0, 42.0, 0.312), Skull(68.0, 22.0, 0.265), Hangs(78.0, 7.25, 1.24), Hangs(84.0, 6.85, 1.27), Hangs(82.0, 6.4, 1.12)], (0.3, 0.184), (0.13, 0.0), -0.3, 0.2),
    lock(&[Skull(-102.0, 44.0, 0.0), Skull(-88.0, 68.0, 0.273), Skull(50.0, 72.0, 0.343), Skull(80.0, 40.0, 0.312), Skull(86.0, 20.0, 0.265), Hangs(95.0, 7.2, 1.24), Hangs(100.0, 6.85, 1.27), Hangs(100.0, 6.5, 1.28)], (0.3, 0.184), (0.13, 0.45), 0.6, 0.0),
    lock(&[Skull(-113.0, 45.0, 0.0), Skull(-118.0, 68.0, 0.273), Skull(98.0, 70.0, 0.335), Skull(103.0, 40.0, 0.296), Skull(106.0, 18.0, 0.257), Hangs(112.0, 7.2, 1.23), Hangs(117.0, 6.8, 1.2), Hangs(115.0, 6.4, 1.04)], (0.3, 0.184), (0.13, 0.1), -0.2, 0.0),
    lock(&[Skull(-122.0, 45.0, 0.0), Skull(-142.0, 63.0, 0.257), Skull(132.0, 62.0, 0.312), Skull(125.0, 36.0, 0.273), Skull(124.0, 14.0, 0.242), Hangs(129.0, 7.15, 1.2), Hangs(134.0, 6.8, 1.15), Hangs(132.0, 6.45, 1.08)], (0.3, 0.184), (0.13, 0.5), 0.5, 0.0),
    lock(&[Skull(-130.0, 43.0, 0.0), Skull(-157.0, 54.0, 0.234), Skull(158.0, 52.0, 0.273), Skull(145.0, 28.0, 0.234), Skull(142.0, 8.0, 0.211), Hangs(145.0, 7.1, 1.14), Hangs(147.0, 6.75, 1.02), Hangs(143.0, 6.33, 0.9)], (0.3, 0.175), (0.12, 0.1), 0.0, 0.0),
    lock(&[Skull(-138.0, 38.0, 0.0), Skull(-166.0, 42.0, 0.179), Skull(172.0, 33.0, 0.211), Skull(160.0, 12.0, 0.187), Skull(158.0, -6.0, 0.172), Hangs(160.0, 7.05, 1.04), Hangs(159.0, 6.72, 0.92), Hangs(151.0, 6.33, 0.8)], (0.29, 0.166), (0.11, 0.55), 0.2, 0.0),
    // Over them, shorter.
    lock(&[Skull(-71.0, 41.0, 0.02), Skull(-44.0, 51.0, 0.4), Skull(-4.0, 55.0, 0.5), Skull(32.0, 42.0, 0.5), Skull(48.0, 24.0, 0.43), Hangs(58.0, 7.5, 1.24), Hangs(64.0, 7.15, 1.24)], (0.27, 0.18), (0.06, 0.2), 0.3, 0.7),
    lock(&[Skull(-85.0, 44.0, 0.02), Skull(-58.0, 63.0, 0.44), Skull(26.0, 68.0, 0.54), Skull(60.0, 42.0, 0.5), Skull(68.0, 22.0, 0.43), Hangs(76.0, 7.45, 1.31), Hangs(80.0, 7.05, 1.32)], (0.28, 0.19), (0.08, 0.5), -0.2, 0.2),
    lock(&[Skull(-97.0, 46.0, 0.02), Skull(-80.0, 73.0, 0.45), Skull(72.0, 73.0, 0.55), Skull(84.0, 42.0, 0.5), Skull(88.0, 20.0, 0.44), Hangs(94.0, 7.4, 1.34), Hangs(97.0, 6.98, 1.38)], (0.28, 0.19), (0.1, 0.1), 0.7, 0.0),
    lock(&[Skull(-107.0, 47.0, 0.02), Skull(-112.0, 74.0, 0.45), Skull(106.0, 71.0, 0.52), Skull(104.0, 40.0, 0.47), Skull(105.0, 18.0, 0.42), Hangs(110.0, 7.45, 1.32), Hangs(113.0, 7.1, 1.32)], (0.28, 0.19), (0.09, 0.4), -0.1, 0.0),
    lock(&[Skull(-117.0, 47.0, 0.02), Skull(-138.0, 68.0, 0.42), Skull(136.0, 65.0, 0.48), Skull(126.0, 36.0, 0.43), Skull(124.0, 14.0, 0.38), Hangs(128.0, 7.35, 1.29), Hangs(130.0, 6.93, 1.3)], (0.28, 0.19), (0.1, 0.05), 0.6, 0.0),
    lock(&[Skull(-126.0, 45.0, 0.02), Skull(-154.0, 58.0, 0.37), Skull(156.0, 54.0, 0.43), Skull(145.0, 30.0, 0.38), Skull(143.0, 8.0, 0.33), Hangs(146.0, 7.25, 1.21), Hangs(148.0, 6.9, 1.18)], (0.27, 0.18), (0.1, 0.5), 0.2, 0.0),
    // Thin ones, loose between.
    lock(&[Skull(-100.0, 46.0, 0.0), Skull(-106.0, 70.0, 0.4), Skull(92.0, 70.0, 0.44), Skull(96.0, 36.0, 0.38), Skull(97.0, 14.0, 0.36), Hangs(101.0, 7.05, 1.3), Hangs(103.0, 6.62, 1.36)], (0.11, 0.09), (0.08, 0.2), 0.9, 0.0),
    lock(&[Skull(-134.0, 41.0, 0.0), Skull(-160.0, 48.0, 0.32), Skull(163.0, 42.0, 0.38), Skull(152.0, 18.0, 0.34), Skull(152.0, 0.0, 0.3), Hangs(155.0, 6.95, 1.12), Hangs(157.0, 6.55, 1.08)], (0.11, 0.09), (0.12, 0.7), 0.8, 0.0),
    // Behind, close to the skin.
    lock(&[Skull(36.0, 50.0, 0.1), Skull(52.0, 30.0, 0.14), Hangs(62.0, 7.3, 1.0), Hangs(66.0, 6.6, 0.92)], (0.28, 0.1), (0.03, 0.0), -0.2, 0.0),
    lock(&[Skull(62.0, 55.0, 0.12), Skull(76.0, 30.0, 0.16), Hangs(84.0, 7.3, 1.04), Hangs(87.0, 6.6, 1.0)], (0.3, 0.1), (0.03, 0.3), -0.2, 0.0),
    lock(&[Skull(88.0, 55.0, 0.12), Skull(98.0, 30.0, 0.16), Hangs(104.0, 7.3, 1.04), Hangs(106.0, 6.6, 0.96)], (0.3, 0.1), (0.03, 0.6), -0.2, 0.0),
    lock(&[Skull(112.0, 55.0, 0.12), Skull(118.0, 30.0, 0.16), Hangs(122.0, 7.3, 1.06), Hangs(123.0, 6.6, 0.94)], (0.3, 0.1), (0.03, 0.1), -0.2, 0.0),
    lock(&[Skull(138.0, 50.0, 0.12), Skull(138.0, 25.0, 0.16), Hangs(140.0, 7.25, 1.06), Hangs(140.0, 6.6, 0.88)], (0.3, 0.1), (0.03, 0.4), -0.2, 0.0),
    lock(&[Skull(162.0, 40.0, 0.1), Skull(154.0, 15.0, 0.14), Hangs(152.0, 7.2, 1.04), Hangs(148.0, 6.65, 0.84)], (0.24, 0.1), (0.03, 0.8), -0.2, 0.0),
];

/// Which way that is from the skull's middle (degrees).
fn way(az: f32, el: f32) -> Vec3 {
    let (a, e) = (az.to_radians(), el.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos())
}

/// How far the packed head's skin is from the skull's middle, that way: its outside, evened
/// out over the ears.
fn skull(az: f32, el: f32) -> f32 {
    const STEP: f32 = 6.0;
    const W: usize = 60;
    const H: usize = 26;
    static FAR: OnceLock<Vec<f32>> = OnceLock::new();
    let far = FAR.get_or_init(|| {
        let tris = crate::hairdo::skin_tris();
        let hit = |d: Vec3| tris.iter().filter_map(|[a, b, c]| {
            let (e1, e2, s) = (*b - *a, *c - *a, MIDDLE - *a);
            let p = d.cross(e2);
            let det = e1.dot(p);
            let q = s.cross(e1);
            let (u, v) = (s.dot(p) / det, d.dot(q) / det);
            (det.abs() > 1e-9 && u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| e2.dot(q) / det)
        }).fold(0.7, f32::max);
        let raw: Vec<f32> = (0..W * H).map(|i| hit(way((i % W) as f32 * STEP, (i / W) as f32 * STEP - 60.0)).min(1.4)).collect();
        (0..W * H).map(|i| {
            let (x, y) = (i % W, i / W);
            let near = [(0, 0, 4.0), (1, 0, 2.0), (W - 1, 0, 2.0), (0, 1, 2.0), (0, usize::MAX, 2.0)];
            near.iter().map(|(dx, dy, k)| raw[y.wrapping_add(*dy).min(H - 1) * W + (x + dx) % W] * k).sum::<f32>() / 12.0
        }).collect()
    });
    let (x, y) = (az.rem_euclid(360.0) / STEP, ((el + 60.0) / STEP).clamp(0.0, H as f32 - 1.001));
    let (i, j, u, v) = (x as usize % W, y as usize, x.fract(), y.fract());
    let at = |i: usize, j: usize| far[j * W + i % W];
    (at(i, j) * (1.0 - u) + at(i + 1, j) * u) * (1.0 - v) + (at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u) * v
}

/// The way out of the head at a place beside it.
fn out(p: Vec3) -> Vec3 {
    (p - Vec3::new(0.0, p.y.min(MIDDLE.y), MIDDLE.z)).normalize_or(Vec3::Y)
}

/// A smooth line through `at`, `n` places evenly along it.
fn through(at: &[Vec3], n: usize) -> Vec<Vec3> {
    let last = at.len() - 1;
    let get = |i: isize| match i {
        -1 => at[0] * 2.0 - at[1],
        i if i as usize > last => at[last] * 2.0 - at[last - 1],
        i => at[i as usize],
    };
    let mut fine = vec![];
    for i in 0..last as isize {
        let [a, b, c, d] = [get(i - 1), get(i), get(i + 1), get(i + 2)];
        // By how far apart they are (centripetal), so that it never loops.
        let t = |p: Vec3, q: Vec3| p.distance(q).sqrt().max(1e-3);
        let (t1, t2, t3) = (t(a, b), t(a, b) + t(b, c), t(a, b) + t(b, c) + t(c, d));
        for k in 0..16 {
            let x = t1 + (t2 - t1) * k as f32 / 16.0;
            let mix = |p: Vec3, q: Vec3, s: f32, e: f32| p + (q - p) * ((x - s) / (e - s));
            let (ab, bc, cd) = (mix(a, b, 0.0, t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
            fine.push(mix(mix(ab, bc, 0.0, t2), mix(bc, cd, t1, t3), t1, t2));
        }
    }
    fine.push(at[last]);
    evenly(&fine, n)
}

fn evenly(line: &[Vec3], n: usize) -> Vec<Vec3> {
    let mut far = vec![0.0];
    line.windows(2).for_each(|p| far.push(far[far.len() - 1] + p[0].distance(p[1])));
    let all = far[far.len() - 1];
    (0..n).map(|i| {
        let d = all * i as f32 / (n - 1) as f32;
        let k = far.partition_point(|f| *f < d).clamp(1, line.len() - 1);
        line[k - 1].lerp(line[k], ((d - far[k - 1]) / (far[k] - far[k - 1]).max(1e-6)).clamp(0.0, 1.0))
    }).collect()
}

/// How wide a lock is along it, from its root (0) to its point (1), of its fullest.
fn full(t: f32) -> f32 {
    let grows = 0.35 + 0.65 * smooth(0.0, 0.15, t);
    let ends = ((t - 0.55) / 0.45).max(0.0);
    grows * (1.0 - ends.powf(1.6)).max(if t < 1.0 { 0.07 } else { 0.0 })
}

/// Where a lock's middle line goes as `shape` says.
fn line(l: &Lock, shape: &Shape) -> Vec<Vec3> {
    let count = l.line.len();
    let at: Vec<Vec3> = l.line.iter().enumerate().map(|(i, at)| match *at {
        Skull(az, el, off) => {
            // The hairline is moved at the front only, and the front lock lies lower.
            let over = smooth(75.0, 40.0, az.abs()) * l.front;
            let el = el + over * (shape.hairline * 11.0 + (1.0 - shape.sweep) * 9.0 * smooth(-20.0, 25.0, az));
            // The crown rises over the edge the hair grows from, which stays.
            let high = 1.0 + if shape.crown > 0.0 { shape.crown * 0.75 } else { shape.crown * 0.6 } * smooth(35.0, 62.0, el);
            MIDDLE + way(az, el) * (skull(az, el) + if i == 0 { off - 0.02 } else { off * high })
        }
        Hangs(az, y, far) => {
            let a = az.to_radians();
            let low = (i + 2).saturating_sub(count) as f32 * 0.5;
            // Not swept across, the front lock hangs further out and back.
            let a = a + l.front * (1.0 - shape.sweep) * 0.22;
            Vec3::new(a.sin() * far, y - shape.tip * 0.45 * low * l.front, MIDDLE.z + a.cos() * far)
        }
    }).collect();
    let mut p = through(&at, ALONG);
    for _ in 0..2 {
        let was = p.clone();
        (1..ALONG - 1).for_each(|i| p[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
    }
    let long: f32 = p.windows(2).map(|p| p[0].distance(p[1])).sum();
    let was = p.clone();
    for i in 0..ALONG {
        let t = i as f32 / (ALONG - 1) as f32;
        let (a, b) = (was[i.saturating_sub(1)], was[(i + 1).min(ALONG - 1)]);
        let (o, along) = (out(was[i]), (b - a).normalize_or(Vec3::NEG_Y));
        let side = along.cross(o).normalize_or_zero();
        // It waves more the further it hangs.
        let much = l.wave * smooth(0.25, 0.7, t) * (1.0 + 0.3 * shape.apart);
        let turn = (t * long / 1.2 + l.turn) * std::f32::consts::TAU;
        p[i] += side * turn.sin() * much + o * (turn + 1.2).sin() * much * 0.35;
        // Further apart, their ends spread and come to different heights.
        let odd = ((l.turn * 7.3).fract() - 0.5) * shape.apart * smooth(0.5, 1.0, t);
        p[i] += side * odd * 0.3 + Vec3::Y * odd * 0.35;
        // Its end, in or out, and up a little as it goes out.
        let end = smooth(0.62, 1.0, t).powf(1.4);
        let flick = (l.ends * (0.35 + 0.3 * shape.apart) + shape.flick * 1.1).clamp(-0.85, 1.7);
        let flat = Vec3::new(o.x, 0.0, o.z).normalize_or_zero();
        p[i] += (flat * 0.42 * flick + Vec3::Y * 0.14 * flick.abs()) * end;
    }
    // Fuller to one side.
    for (i, p) in p.iter_mut().enumerate() {
        // Its root stays, and drawn in, the front lock doesn't go into the face.
        let k = if p.x > 0.0 { shape.sits.left } else { shape.sits.right } * smooth(0.02, 0.22, i as f32 / (ALONG - 1) as f32);
        let k = if k < 0.0 { k * (0.9 - 0.6 * l.front) } else { k };
        p.x *= 1.0 + 0.3 * k * smooth(0.95, 1.25, (*p - MIDDLE).length().max(p.x.hypot(p.z - MIDDLE.z)));
    }
    p
}

/// The locks as `shape` has them. What it is made of is the same however they lie.
pub(crate) fn made(shape: &Shape) -> Made {
    let mut m = Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] };
    let skin = crate::hairdo::skin();
    // Closed up they overlap; further apart they are narrower and skin and air show between.
    let wide = 1.32 - 0.74 * shape.apart;
    for (k, l) in LOCKS.iter().enumerate() {
        let p = line(l, shape);
        let first = m.at.len();
        for i in 0..ALONG {
            let t = i as f32 / (ALONG - 1) as f32;
            let along = (p[(i + 1).min(ALONG - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
            let o = out(p[i]);
            let side = along.cross(o).normalize_or(Vec3::X);
            let up = side.cross(along);
            let (w, h) = (l.wide * wide * full(t), l.thick * full(t).powf(0.8) * (1.0 + 0.1 * shape.apart));
            for j in 0..ROUND {
                let a = j as f32 / ROUND as f32 * std::f32::consts::TAU;
                // Rounder outside than in.
                let (c, s) = (a.cos(), a.sin());
                // Its back edge stands out and its front one goes in, under the lock before it, so
                // that they lie like shingles and never run into each other.
                let mut q = p[i] + side * c * w + up * (s * h * if s > 0.0 { 1.0 } else { 0.55 } - c * w * 0.34);
                if let Some(d) = skin.push_close(q * 0.1, 0.002, 0.03).filter(|_| i > 1) {
                    q += d * 10.0;
                }
                m.at.push(q);
                if i == ALONG - 1 {
                    // It ends in one point.
                    break;
                }
            }
        }
        for i in 0..ALONG {
            for j in 0..=ROUND {
                m.verts.push(first + i * ROUND + if i == ALONG - 1 { 0 } else { j % ROUND });
                m.uv.push(on_picture(k, i as f32 / (ALONG - 1) as f32, j as f32 / ROUND as f32));
            }
        }
        let first = (k * ALONG * (ROUND + 1)) as u32;
        for i in 0..ALONG as u32 - 1 {
            for j in 0..ROUND as u32 {
                let at = |i: u32, j: u32| first + i * (ROUND as u32 + 1) + j;
                let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                m.indices.extend([a, b, d]);
                if i < ALONG as u32 - 2 {
                    m.indices.extend([b, c, d]);
                }
            }
        }
    }
    m
}

/// How many pixels the picture is wide and high, and those about the edge of each lock's part of
/// it that the next one's don't show through when it is seen small.
const N: usize = 1024;
const GAP: f32 = 3.0;
/// How many locks lie end to end across it, and how many rows of them there are: about as many
/// pixels to a length round a lock as along it.
const ACROSS: usize = 3;
const DOWN: usize = LOCKS.len().div_ceil(ACROSS);
const PART: [f32; 2] = [N as f32 / ACROSS as f32, N as f32 / DOWN as f32];

/// Where on the picture a place on lock `k` is: along it, then round it.
fn on_picture(k: usize, t: f32, round: f32) -> Vec2 {
    let at = |i: usize, part: f32, t: f32| (i as f32 * part + GAP + t * (part - 2.0 * GAP)) / N as f32;
    Vec2::new(at(k % ACROSS, PART[0], t), at(k / ACROSS, PART[1], round))
}

/// Which lock a pixel is on, how far along it and round it.
fn lock_at(x: usize, y: usize) -> (usize, f32, f32) {
    let of = |x: usize, part: f32| {
        let i = ((x as f32 + 0.5) / part) as usize;
        (i, ((x as f32 + 0.5 - i as f32 * part - GAP) / (part - 2.0 * GAP)).clamp(0.0, 1.0))
    };
    let ((i, t), (j, round)) = (of(x, PART[0]), of(y, PART[1]));
    ((j * ACROSS + i).min(LOCKS.len() - 1), t, round)
}

/// How open to the light each drawn corner is, 0 to 1: less where other locks lie over it or
/// close beside it. Worked out once, for them as they usually lie: it hardly changes with
/// the sliders, and their picture needn't be drawn again for each.
fn open() -> Vec<f32> {
    let m = made(&Shape { apart: 0.5, sweep: 0.5, ..Shape::default() });
    const NEAR: f32 = 0.3;
    let mut lock = vec![0; m.at.len()];
    let mut n = vec![Vec3::ZERO; m.at.len()];
    m.verts.iter().enumerate().for_each(|(i, v)| lock[*v] = i / (ALONG * (ROUND + 1)));
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| m.verts[i as usize]);
        let x = (m.at[b] - m.at[a]).cross(m.at[c] - m.at[a]);
        [a, b, c].iter().for_each(|v| n[*v] += x);
    }
    let each = |i: usize| {
        let (p, n) = (m.at[i], n[i].normalize_or_zero());
        let over: f32 = m.at.iter().zip(&lock).filter(|q| *q.1 != lock[i]).map(|(q, _)| {
            let d = *q - p;
            let far = d.length();
            if far >= NEAR || far < 1e-4 { 0.0 } else { (d.dot(n) / far + 0.15).max(0.0) * (1.0 - far / NEAR) }
        }).sum();
        1.0 / (1.0 + over * 0.16)
    };
    let all: Vec<usize> = (0..m.at.len()).collect();
    let open: Vec<f32> = std::thread::scope(|s| {
        let parts: Vec<_> = all.chunks(all.len().div_ceil(8)).map(|c| s.spawn(|| c.iter().map(|i| each(*i)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let of: Vec<f32> = m.verts.iter().map(|v| open[*v]).collect();
    crate::paint::spread(&m.uv, &m.indices, &of, N)
}

/// Their picture, how light: darker at the roots, along the edges, and where a lock faces the
/// head, so that each reads against the next.
pub(crate) fn picture() -> image::RgbaImage {
    static OPEN: OnceLock<Vec<f32>> = OnceLock::new();
    let open = OPEN.get_or_init(open);
    let lightest = 255.0 / crate::wear::LIGHTEST;
    image::RgbaImage::from_fn(N as u32, N as u32, |x, y| {
        let (k, t, round) = lock_at(x as usize, y as usize);
        let up = (round * std::f32::consts::TAU).sin();
        let mut l = 0.42 + 0.66 * smooth(-0.15, 0.8, up);
        l *= 0.62 + 0.38 * smooth(0.0, 0.16, t);
        l *= 0.86 + 0.14 * smooth(1.0, 0.8, t);
        if k >= 16 {
            l *= 0.6;
        }
        l *= 0.12 + 1.0 * open[(y as usize) * N + x as usize].clamp(0.0, 1.0);
        let l = (l * lightest).min(255.0) as u8;
        image::Rgba([l, l, l, 255])
    })
}

/// For each pixel of that picture, where it is across the strands and along them.
pub(crate) fn strands() -> Vec<(f32, f32)> {
    (0..N * N).map(|i| {
        let (k, t, round) = lock_at(i % N, i / N);
        // Drawn together to the point, as the lock is.
        ((round - 0.25) * 9.0 + k as f32 * 37.3, t * 3.0 + k as f32 * 1.7)
    }).collect()
}
