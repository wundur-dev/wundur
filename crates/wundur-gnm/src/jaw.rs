//! The edge of somebody's jaw, from under one ear round the chin to under the other: where it is, how
//! crisp it is, and how far from it each point of the skin lies.

use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::data::{BONES, Gnm};

/// How many degrees round to either side it is looked for, and every how many.
const ROUND: i32 = 92;
const STEP: i32 = 4;

/// The edge at one place: degrees round from the chin, how far out from the middle of the head and how high
/// (metres), and which way is out of the skin there, going across it.
#[derive(Clone, Copy)]
struct Edge {
    out: f32,
    high: f32,
    way: Vec2,
}

/// What is said of what isn't near it (metres).
const FAR: f32 = 0.1;

pub struct Jaw {
    /// What it goes round: the head's middle, as far forward as this.
    middle: Vec3,
    edges: Vec<Edge>,
}

impl Jaw {
    /// Find it on somebody at rest: where, going down from a cheek to the neck, the skin turns in the most.
    pub fn find(points: &[Vec3]) -> Jaw {
        let gnm = Gnm::get();
        let n = points.len();
        let mouth = &points[gnm.skin..n - 2];
        let teeth = mouth.iter().sum::<Vec3>() / mouth.len() as f32;
        let middle = Vec3::new(0.0, teeth.y, mouth.iter().map(|p| p.z).fold(f32::MIN, f32::max) - 0.0674);
        let near = |p: Vec3| p.y > teeth.y - 0.1 && p.y < teeth.y + 0.035 && p.distance(middle) < 0.16;
        let skin: Vec<[Vec3; 3]> = gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)).filter(|t| t.iter().all(|v| gnm.from_inside[*v] > 2 && near(points[*v]))).map(|t| t.map(|v| points[v] - middle)).collect();
        let at = |degrees: i32| -> Option<Edge> {
            let (s, c) = (degrees as f32).to_radians().sin_cos();
            // The head cut through there: how far out, and how high.
            let mut cut: Vec<Vec2> = vec![];
            for t in &skin {
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let (a, b) = (t[a], t[b]);
                    let (x, y) = (a.x * c - a.z * s, b.x * c - b.z * s);
                    if x * y < 0.0 {
                        let p = a + (b - a) * (x / (x - y));
                        let out = p.x * s + p.z * c;
                        if out > 0.0 { cut.push(Vec2::new(out, p.y)) }
                    }
                }
            }
            let most = |of: &mut dyn Iterator<Item = Vec2>, way: f32| of.max_by(|a, b| (a.x * way).total_cmp(&(b.x * way)));
            let cheek = most(&mut cut.iter().copied().filter(|p| (p.y - 0.02).abs() < 0.004), 1.0)?;
            let neck = most(&mut cut.iter().copied().filter(|p| p.y < -0.045 && p.y > -0.09), -1.0)?;
            let along = (neck - cheek).normalize_or_zero();
            let mut way = Vec2::new(-along.y, along.x);
            if way.x < 0.0 { way = -way }
            let edge = cut.iter().copied().filter(|p| p.y < 0.018 && p.y > neck.y).max_by(|a, b| (*a - cheek).dot(way).total_cmp(&(*b - cheek).dot(way)))?;
            Some(Edge { out: edge.x, high: edge.y, way })
        };
        let found: Vec<Option<Edge>> = (-ROUND / STEP..=ROUND / STEP).map(|i| at(i * STEP)).collect();
        // The same on both sides, nearly, and no kinks: a jaw is one sweep.
        let n = found.len();
        let known = |i: usize| -> Option<Edge> { found[i].or(found[n - 1 - i]) };
        let mut edges: Vec<Edge> = (0..n).map(|i| {
            let i = i.clamp(3, n - 4);
            let mut j = i;
            while known(j).is_none() && j != n / 2 { if j < n / 2 { j += 1 } else { j -= 1 } }
            known(j).unwrap_or(Edge { out: 0.06, high: -0.03, way: Vec2::new(0.7, -0.7) })
        }).collect();
        for _ in 0..14 {
            let was = edges.clone();
            for i in 0..n {
                let (a, b, c) = (was[i.saturating_sub(1)], was[i], was[(i + 1).min(n - 1)]);
                let even = |f: &dyn Fn(&Edge) -> f32| (f(&a) + f(&b) * 2.0 + f(&c)) / 4.0;
                edges[i] = Edge { out: even(&|e| e.out), high: even(&|e| e.high), way: ((a.way + b.way * 2.0 + c.way) / 4.0).normalize_or_zero() };
            }
        }
        // Past where it ends in the neck it goes on up to the lobe of the ear.
        for i in 0..n {
            let far = ((i as i32 - n as i32 / 2) * STEP).abs() as f32;
            if far > 72.0 { edges[i].high = edges[i].high.max(edges[if i < n / 2 { n / 2 - 18 } else { n / 2 + 18 }].high + (far - 72.0) * 0.00075) }
        }
        Jaw { middle, edges }
    }

    /// Where round it a place is (degrees, to their left), and how it is there.
    fn round(&self, p: Vec3) -> (f32, Edge) {
        let q = p - self.middle;
        let degrees = q.x.atan2(q.z).to_degrees();
        let at = ((degrees + ROUND as f32) / STEP as f32).clamp(0.0, self.edges.len() as f32 - 1.001);
        let (a, b, k) = (self.edges[at as usize], self.edges[at as usize + 1], at.fract());
        (degrees, Edge { out: a.out + (b.out - a.out) * k, high: a.high + (b.high - a.high) * k, way: a.way.lerp(b.way, k) })
    }

    /// Where it is at some place round it.
    fn point(&self, degrees: f32) -> Vec3 {
        let (s, c) = degrees.to_radians().sin_cos();
        let e = self.round(self.middle + Vec3::new(s, 0.0, c)).1;
        self.middle + Vec3::new(s * e.out, e.high, c * e.out)
    }

    /// How far from the edge each point of the skin is (metres; less than nothing: under it). What is far away
    /// says so much.
    pub fn measure(&self, points: &[Vec3]) -> Vec<f32> {
        let line: Vec<Vec3> = (-ROUND..=ROUND).map(|d| self.point(d as f32)).collect();
        let gnm = Gnm::get();
        points[..gnm.skin].iter().enumerate().map(|(i, p)| {
            let q = *p - self.middle;
            if q.y.abs() > 0.09 || q.z < -0.035 || gnm.from_inside[i] < 3 {
                return if q.y < -0.03 && gnm.from_inside[i] >= 3 { -FAR } else { FAR };
            }
            let best = line.windows(2).map(|s| {
                let e = s[1] - s[0];
                p.distance(s[0] + e * ((*p - s[0]).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0))
            }).fold(f32::MAX, f32::min);
            // Under it is what is lower than it, or further in.
            let e = self.round(*p).1;
            let across = Vec2::new(Vec2::new(q.x, q.z).length() - e.out, q.y - e.high);
            let under = across.y < 0.0 && across.dot(Vec2::new(-e.way.y, e.way.x)) < 0.0 || across.y < -0.002;
            if under { -best } else { best }
        }).collect()
    }

    /// Make it crisper by so much (1: as somebody slim and young has it): the skin right under it goes in and
    /// up, as if there were nothing but bone, and the edge itself stands out a little.
    pub fn define(&self, points: &mut [Vec3], much: f32) {
        let ease = |a: f32, b: f32, x: f32| { let k = ((x - a) / (b - a)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
        let far = self.measure(points);
        let mut by = vec![Vec3::ZERO; points.len()];
        for (i, m) in far.iter().enumerate().filter(|x| x.1.abs() < FAR) {
            let (degrees, e) = self.round(points[i]);
            let (s, c) = degrees.to_radians().sin_cos();
            let (under, side) = (-m, degrees.abs());
            // As deep as this at the sides, less at the chin, where it is only taken up, and none at the ears. (With
            // less, a head that turns with its mouth open has a gap in the border that goes along it.)
            let deep = 0.013 * ease(18.0, 42.0, side) * (1.0 - ease(62.0, 90.0, side)) + 0.0045 * (1.0 - ease(18.0, 42.0, side));
            let hollow = ease(0.0, 0.011, under) * (1.0 - ease(0.014, 0.055, under));
            let ridge = (-(m / 0.006).powi(2)).exp() * 0.0012 * ease(12.0, 34.0, side) * (1.0 - ease(66.0, 90.0, side));
            // Under a chin it is up; at the sides it is across.
            let way = e.way.lerp(Vec2::new(0.25, -1.0), 1.0 - ease(12.0, 36.0, side)).normalize_or_zero();
            let out = way * ((ridge - deep * hollow) * much);
            by[i] = Vec3::new(s * out.x, out.y, c * out.x);
        }
        // From nothing to all of it is two or three of the skin's points: evened out, or the edge has steps.
        let gnm = Gnm::get();
        for _ in 0..2 {
            by = (0..gnm.skin).map(|i| (by[i] * 2.0 + gnm.beside[i].iter().map(|b| by[*b as usize]).sum::<Vec3>()) / (2.0 + gnm.beside[i].len() as f32)).collect();
        }
        points.iter_mut().zip(&by).for_each(|(p, d)| *p += *d);
    }
}

/// How those of GNM's people differ from the rest whose jaws stand out most from their necks, while their eyes,
/// nose, mouth and ears are where they were: how far each point goes, for as distinct a jaw as one in six has.
pub fn distinct() -> &'static [(u16, Vec3)] {
    static MADE: OnceLock<Vec<(u16, Vec3)>> = OnceLock::new();
    MADE.get_or_init(|| {
        let gnm = Gnm::get();
        let jaw = Jaw::find(&gnm.points);
        let far = jaw.measure(&gnm.points);
        let n = gnm.points.len();
        let teeth = gnm.points[gnm.skin..n - 2].iter().sum::<Vec3>() / (n - 2 - gnm.skin) as f32;
        // What counts: how much further out the edge is than what is under it and what is over it.
        let bump = |x: f32, at: f32, wide: f32| (-((x - at) / wide).powi(2)).exp();
        let parts = [(1.0, 0.0, 0.004), (-0.7, -0.021, 0.008), (-0.3, 0.022, 0.008)];
        let mut pull = vec![Vec3::ZERO; n];
        for (much, at, wide) in parts {
            let on: Vec<(usize, f32, Vec3)> = gnm.points[..gnm.skin].iter().enumerate().filter(|(i, _)| far[*i].abs() < 0.05 && gnm.from_inside[*i] > 3).filter_map(|(i, p)| {
                let (degrees, e) = jaw.round(*p);
                let side = degrees.abs();
                let k = bump(far[i], at, wide) * ((side - 12.0) / 12.0).clamp(0.0, 1.0) * ((84.0 - side) / 12.0).clamp(0.0, 1.0);
                let (s, c) = degrees.to_radians().sin_cos();
                (k > 0.01).then(|| (i, k, Vec3::new(s * e.way.x, e.way.y, c * e.way.x)))
            }).collect();
            let all = on.iter().map(|x| x.1).sum::<f32>().max(1e-9);
            on.iter().for_each(|(i, k, way)| pull[*i] += *way * (much * k / all));
        }
        // What stays: the face above the chin, and the ears.
        let front = gnm.points[gnm.skin..n - 2].iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let stays: Vec<bool> = gnm.points[..gnm.skin].iter().map(|p| p.y > teeth.y - 0.012 && p.y < teeth.y + 0.13 && p.z > front - 0.055 && p.x.abs() < 0.05).collect();
        let mut place = vec![usize::MAX; n];
        let mut count = 0;
        for i in (0..gnm.skin).filter(|i| stays[*i]).step_by(5) { place[i] = count; count += 1 }
        // Of a body only what it does to a neck, and less and less of that further down.
        let numbers: Vec<usize> = (BONES..gnm.numbers()).filter(|i| gnm.is_face(*i) || !gnm.order[*i - BONES].starts_with("hand")).collect();
        let low = teeth.y - 0.115;
        let kept = |i: usize, p: u16| if gnm.is_face(i) { 1.0 } else { let k = ((gnm.points[p as usize].y - low) / 0.06).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) * f32::from(gnm.points[p as usize].x.abs() < 0.12) };
        let ways: Vec<Vec<f32>> = numbers.iter().map(|i| {
            let mut v = vec![0.0f32; count * 3];
            for (p, d) in gnm.number(*i).iter().filter(|r| place[r.0 as usize] != usize::MAX) {
                (0..3).for_each(|c| v[place[*p as usize] * 3 + c] = d[c] * 1000.0 * kept(*i, *p));
            }
            v
        }).collect();
        let stiff = 3.0 / count as f64;
        let m = numbers.len();
        let mut a = vec![0.0f64; m * m];
        for i in 0..m {
            for j in 0..=i {
                let d = ways[i].iter().zip(&ways[j]).map(|(x, y)| (x * y) as f64).sum::<f64>() * stiff + f64::from(i == j);
                (a[i * m + j], a[j * m + i]) = (d, d);
            }
        }
        let b: Vec<f64> = numbers.iter().map(|i| gnm.number(*i).iter().map(|(p, d)| pull[*p as usize].dot(*d) * kept(*i, *p)).sum::<f32>() as f64 * 1000.0).collect();
        let w = crate::near::solved(a, b);
        let long = w.iter().map(|x| x * x).sum::<f64>().sqrt();
        let mut by = vec![Vec3::ZERO; n];
        for (i, k) in numbers.iter().zip(&w) {
            gnm.number(*i).iter().for_each(|(p, d)| by[*p as usize] += *d * (*k / long) as f32 * kept(*i, *p));
        }
        by.iter().enumerate().filter(|(_, d)| d.length() > 1e-6).map(|(i, d)| (i as u16, *d)).collect()
    })
}
