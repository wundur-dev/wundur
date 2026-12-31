//! GNM's skin under clothes that were cut for ours. It lies on ours, but bulges between other places,
//! and cloth is only a few millimetres over it: what of it comes through goes back in.

use std::collections::HashMap;

use wundur_render::glam::{IVec2, IVec3, Vec2, Vec3};

use crate::data::Gnm;

/// How far under cloth skin is kept, and how far out through it some may have come (metres).
const GAP: f32 = 0.0015;
const OUT: f32 = 0.012;

/// Triangles, by the cubes of space they are in.
struct Cubes<'a> {
    of: &'a [[Vec3; 3]],
    at: HashMap<IVec3, Vec<u32>>,
}

impl<'a> Cubes<'a> {
    const WIDE: f32 = 0.02;

    fn new(of: &'a [[Vec3; 3]]) -> Cubes<'a> {
        let mut at: HashMap<IVec3, Vec<u32>> = HashMap::new();
        for (i, [a, b, c]) in of.iter().enumerate() {
            let [low, high] = [a.min(*b).min(*c), a.max(*b).max(*c)].map(|p| (p / Self::WIDE).floor().as_ivec3());
            for (x, y, z) in (low.x..=high.x).flat_map(|x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| (x, y, z)))) {
                at.entry(IVec3::new(x, y, z)).or_default().push(i as u32);
            }
        }
        Cubes { of, at }
    }

    /// What is crossed on the way out from `from` along `way`, facing that way too: which, and how far off.
    fn crossed(&self, from: Vec3, way: Vec3, far: f32) -> Vec<(usize, f32)> {
        let [low, high] = [from.min(from + way * far), from.max(from + way * far)].map(|p| (p / Self::WIDE).floor().as_ivec3());
        let mut found: Vec<(usize, f32)> = vec![];
        for (x, y, z) in (low.x..=high.x).flat_map(|x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| (x, y, z)))) {
            for i in self.at.get(&IVec3::new(x, y, z)).into_iter().flatten() {
                let [a, b, c] = self.of[*i as usize];
                let (u, v) = (b - a, c - a);
                let n = u.cross(v);
                let along = n.dot(way);
                if along < 0.2 * n.length() || along < 1e-12 || found.iter().any(|f| f.0 == *i as usize) {
                    continue;
                }
                let d = n.dot(a - from) / along;
                let p = from + way * d - a;
                let all = n.length_squared();
                let (s, t) = (n.dot(p.cross(v)) / all, n.dot(u.cross(p)) / all);
                if (0.0..=far).contains(&d) && s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
                    found.push((*i as usize, d));
                }
            }
        }
        found
    }
}

/// How far each of the skin's points is to go in, for no `cloth` to have any of it over it. Only those that
/// are `shown` are looked at.
fn through(points: &[Vec3], out: &[Vec3], cloth: &[[Vec3; 3]], shown: &[bool]) -> Vec<f32> {
    let gnm = Gnm::get();
    let tris: Vec<[usize; 3]> = gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)).filter(|t| t.iter().any(|v| shown[*v])).collect();
    let skin: Vec<[Vec3; 3]> = tris.iter().map(|t| t.map(|v| points[v])).collect();
    let (over, under) = (Cubes::new(cloth), Cubes::new(&skin));
    let mut by = vec![0.0f32; gnm.skin];
    // Where the skin's points are over the cloth.
    let mut looked = vec![false; gnm.skin];
    for v in tris.iter().flatten() {
        if !std::mem::replace(&mut looked[*v], true) {
            for (_, d) in over.crossed(points[*v] - out[*v] * OUT, out[*v], OUT + GAP) {
                by[*v] = by[*v].max(OUT + GAP - d);
            }
        }
    }
    // Where the cloth's points, and the middles between them, are under the skin.
    let mut told = std::collections::HashSet::new();
    for t in cloth {
        let way = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        for p in [t[0], t[1], t[2], (t[0] + t[1]) * 0.5, (t[1] + t[2]) * 0.5, (t[2] + t[0]) * 0.5] {
            if way == Vec3::ZERO || !told.insert((p * 10_000.0).round().as_ivec3()) {
                continue;
            }
            for (i, d) in under.crossed(p - way * GAP, way, OUT + GAP) {
                tris[i].iter().for_each(|v| by[*v] = by[*v].max(d));
            }
        }
    }
    by
}

/// Put what of the skin comes out through `cloth` under it, with a little of what is round it.
pub fn tuck_in(points: &mut [Vec3], cloth: &[[Vec3; 3]], shown: &[bool]) {
    if cloth.is_empty() {
        return;
    }
    let gnm = Gnm::get();
    // The same way each time: out of skin that is pressed in already it goes to all sides, and would crease it. And no
    // further in all than it may have come out: where cloth lies in layers it would go in under one after the other.
    let out = crate::body::normals(points);
    let mut all = vec![0.0f32; points.len()];
    for _ in 0..3 {
        let mut by = through(points, &out, cloth, shown);
        if by.iter().all(|b| *b < 1e-5) {
            break;
        }
        for _ in 0..3 {
            let was = by.clone();
            for (b, near) in by.iter_mut().zip(&gnm.beside) {
                *b = near.iter().map(|n| was[*n as usize] * 0.6).fold(*b, f32::max);
            }
        }
        for (((p, n), all), by) in points.iter_mut().zip(&out).zip(&mut all).zip(&by) {
            let by = by.min(OUT + GAP - *all);
            *p -= *n * by;
            *all += by;
        }
    }
}

/// The skin near something small on it, to keep that out of it.
pub struct Ground {
    near: Vec<usize>,
    skin: Vec<[usize; 3]>,
}

/// How deep in the skin something is still looked for (metres).
const DEEP: f32 = 0.008;

impl Ground {
    /// What there is of it round these places.
    pub fn round(at: &[Vec3], points: &[Vec3]) -> Ground {
        let gnm = Gnm::get();
        let (low, high) = at.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let close = |i: usize| points[i].cmpge(low - 0.012).all() && points[i].cmple(high + 0.012).all() && !gnm.is_inside(i);
        let skin: Vec<[usize; 3]> = gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)).filter(|t| t.iter().all(|i| close(*i))).collect();
        Ground { near: (0..gnm.skin).filter(|i| close(*i)).collect(), skin }
    }

    /// Which of the skin's points there are.
    pub fn near(&self) -> &[usize] {
        &self.near
    }

    /// How far over a place the skin is, up some way (metres; none: there is none near).
    fn over<'a>(&self, skin: &'a Cubes<'a>) -> impl Fn(Vec3, Vec3) -> Option<f32> + 'a {
        |p, way| skin.crossed(p - way * DEEP, way, 2.0 * DEEP).iter().map(|c| c.1 - DEEP).max_by(f32::total_cmp)
    }

    fn now(&self, points: &[Vec3]) -> Vec<[Vec3; 3]> {
        self.skin.iter().map(|t| t.map(|i| points[i])).collect()
    }

    /// How much further out to the front the skin is than each of these places, seen from there (metres; 0 where there is
    /// none).
    pub fn before(&self, at: &[Vec3], points: &[Vec3]) -> Vec<f32> {
        const WIDE: f32 = 0.004;
        let cell = |p: Vec2| (p / WIDE).floor().as_ivec2();
        let mut there: HashMap<IVec2, Vec<[Vec3; 3]>> = HashMap::new();
        for t in self.now(points) {
            let flat = t.map(|p| p.truncate());
            let (low, high) = (cell(flat[0].min(flat[1]).min(flat[2])), cell(flat[0].max(flat[1]).max(flat[2])));
            for (x, y) in (low.x..=high.x).flat_map(|x| (low.y..=high.y).map(move |y| (x, y))) {
                there.entry(IVec2::new(x, y)).or_default().push(t);
            }
        }
        at.iter().map(|p| {
            let on = there.get(&cell(p.truncate())).into_iter().flatten().filter_map(|[a, b, c]| {
                let (u, v, w) = ((*b - *a).truncate(), (*c - *a).truncate(), (*p - *a).truncate());
                let all = u.perp_dot(v);
                let (s, t) = (w.perp_dot(v) / all, u.perp_dot(w) / all);
                (all > 1e-12 && s >= 0.0 && t >= 0.0 && s + t <= 1.0).then_some(a.z + (b.z - a.z) * s + (c.z - a.z) * t - p.z)
            });
            on.reduce(f32::max).unwrap_or(0.0)
        }).collect()
    }

    /// Put each of these that is lower than so far `over` the skin up the way that is said with it, by that much of
    /// what is missing.
    pub fn lift<'a>(&self, at: impl Iterator<Item = (&'a mut Vec3, Vec3, f32)>, points: &[Vec3], over: f32) {
        let skin = self.now(points);
        let skin = Cubes::new(&skin);
        let deep = self.over(&skin);
        for (p, way, much) in at {
            if let Some(d) = deep(*p, way).filter(|d| *d > -over) {
                *p += way * ((d + over) * much);
            }
        }
    }

    /// Put a sheet (in triangles of `indices`), such as brows are, so far `over` the skin wherever it is lower.
    /// `out`: its own ways out of that. Those of the skin itself point anywhere, where a lid folds in under a brow.
    pub fn lay_on(&self, sheet: &mut [Vec3], out: &[Vec3], indices: &[u32], points: &[Vec3], over: f32) {
        let skin = self.now(points);
        let skin = Cubes::new(&skin);
        let deep = self.over(&skin);
        let missing = |p: Vec3, way: Vec3| deep(p, way).map_or(0.0, |d| d + over).max(0.0);
        sheet.iter_mut().zip(out).for_each(|(p, way)| *p += *way * missing(*p, *way));
        // Its corners are over the skin, and now all that is between them.
        let mut by = vec![0.0f32; sheet.len()];
        for t in indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)) {
            let way = t.iter().map(|i| out[*i]).sum::<Vec3>().normalize_or_zero();
            let [a, b, c] = t.map(|i| sheet[i]);
            let more = [(a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0, (a + b + c) / 3.0].map(|p| missing(p, way)).into_iter().fold(0.0, f32::max);
            t.iter().for_each(|i| by[*i] = by[*i].max(more));
        }
        sheet.iter_mut().zip(out).zip(&by).for_each(|((p, way), by)| *p += *way * *by);
    }
}

/// How far skin comes out through `cloth`, at the most (metres).
pub fn out_by(points: &[Vec3], cloth: &[[Vec3; 3]], shown: &[bool]) -> f32 {
    through(points, &crate::body::normals(points), cloth, shown).into_iter().fold(0.0, f32::max) - GAP
}
