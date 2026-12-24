//! Hair that grows: guide hairs from roots all over the scalp, each the way it grows there (away
//! from the parting, and round the whorl at the crown), then left to fall. They weigh something,
//! are stiff, keep off the head, the neck and the shoulders, and take up room, so they push each
//! other out. They are waved and cut last, and strips of strands are laid along them: what a game
//! can draw.

use std::sync::{Arc, Mutex, OnceLock};

use wundur_render::glam::{Vec2, Vec3};

use crate::grown;
use crate::hairdo::{MIDDLE, Made, Skull, hash, round, smooth};

/// How a head of hair is grown, combed and cut. Lengths are in the packed body's (tenths of a metre).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
    /// Where it is parted (to their left), if it is; else it goes round from the crown.
    pub part: Option<f32>,
    /// Combed on top: to the side it falls to, and to the front (or back, below 0).
    pub across: f32,
    pub forward: f32,
    /// How far it turns round the whorl.
    pub swirl: f32,
    /// How long it is on top, over the forehead, at the sides and at the nape.
    pub top: f32,
    pub front: f32,
    pub sides: f32,
    pub nape: f32,
    /// Hanging hair is cut level this far below the skull's middle, longer behind by `vee`; what
    /// grows on top ends higher by `layers`.
    pub level: Option<f32>,
    pub vee: f32,
    pub layers: f32,
    /// How far it stands up from the skin, in degrees, on top and at the sides, and how much body
    /// it has.
    pub lift: f32,
    pub flat: f32,
    pub body: f32,
    /// How well it holds the way it was combed as it falls, 0 to 1.
    pub hold: f32,
    pub wave: f32,
    pub length: f32,
    pub uneven: f32,
    pub frizz: f32,
    /// How far up the sides and back are cut close.
    pub high: f32,
    /// The hairline's softness, in degrees.
    pub edge: f32,
    /// How many strips, and how wide each is.
    pub strips: usize,
    pub wide: f32,
    pub along: usize,
    /// Every hair drawn as itself, so many of them, instead of strips (0: strips).
    pub every: usize,
}

/// One hair, from its root.
#[derive(Clone, Debug)]
pub(crate) struct Hair {
    pub at: Vec<Vec3>,
    /// Which it is, for what is drawn by lot.
    pub k: u32,
}

/// All a head of hair is, as strips: its mesh, how far round the head each place comes down, and
/// how much light gets to it.
pub(crate) struct Strips {
    pub made: Made,
    pub comes: Vec<f32>,
    pub open: Vec<f32>,
}

/// So many points a hair has as it falls.
const POINTS: usize = 22;

fn on_line(a: Vec3, b: Vec3, p: Vec3) -> Vec3 {
    let d = b - a;
    a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
}

fn flat(v: Vec3, n: Vec3) -> Vec3 {
    v - n * v.dot(n)
}

impl Cut {
    /// Where the whorl is: at the parting's end, or a little to one side of the middle.
    fn whorl(&self) -> Vec3 {
        let x = self.part.unwrap_or(0.14).clamp(-0.45, 0.45) * 0.55;
        grown::on_skull(180.0 - (x * 60.0), 62.0)
    }

    /// The way hair with its root at `root` lies when it has got to `p`, along the head.
    fn flows(&self, root: Vec3, p: Vec3) -> Vec3 {
        let n = grown::out(p);
        let whorl = self.whorl();
        // Away from the parting, which runs from the hairline to the whorl.
        let (mut to, mut over) = (p - whorl, 1.0);
        if let Some(x) = self.part {
            let front = MIDDLE + Vec3::new(x, 0.72, 0.78);
            let q = on_line(front, whorl, root);
            let side = if (root - q).x == 0.0 { 1.0 } else { (root - q).x.signum() };
            let beside = smooth(-0.22, 0.02, root.z - whorl.z);
            to = (root - whorl).normalize_or(Vec3::X).lerp(Vec3::new(side, 0.0, 0.0), beside);
            over = side;
        }
        let near = (-(p.distance_squared(whorl) / 0.42)).exp();
        let turn = n.cross(flat(p - whorl, n).normalize_or(Vec3::X));
        let up = smooth(8.0, 50.0, round(p).1);
        let front = smooth(-0.6, 0.2, p.z - MIDDLE.z);
        let to = flat(to, n).normalize_or(Vec3::NEG_Y)
            + turn * self.swirl * near
            + flat(Vec3::new(over * self.across, 0.0, self.forward), n) * up * front
            // Down at the sides and behind.
            + flat(Vec3::new(0.0, -1.0, -0.25 * smooth(130.0, 70.0, round(p).0.abs())), n) * (1.4 * (1.0 - up) + 0.1);
        flat(to, n).normalize_or(Vec3::NEG_Y)
    }

    /// How long a hair with its root there is.
    fn long(&self, root: Vec3, k: u32) -> f32 {
        let (az, el) = round(root);
        let a = az.abs();
        let up = smooth(6.0 + 24.0 * self.high, 58.0, el - 10.0 * smooth(60.0, 120.0, a));
        let top = self.top + (self.front - self.top) * smooth(60.0, 25.0, a) * smooth(75.0, 45.0, el);
        let side = self.sides + (self.nape - self.sides) * smooth(-5.0, -35.0, el) * smooth(100.0, 130.0, a);
        let side = side * (1.0 - 0.8 * self.high * smooth(20.0, -20.0, el));
        // Finer and shorter where it begins.
        let first = smooth(0.0, 9.0, el - self.starts(az));
        (side + (top - side) * up) * (0.55 + 0.45 * first) * (1.0 - self.uneven * hash(k, 5))
    }

    fn starts(&self, az: f32) -> f32 {
        grown::first(az)
    }

    /// Roots all over where hair grows, about `n` of them, thinning out at its edge.
    fn roots(&self, n: usize, seed: u32) -> Vec<(Vec3, u32)> {
        // Over the whole ball, of which hair has about half.
        let all = n * 2;
        (0..all).filter_map(|i| {
            let k = i as u32 + seed * 100_003;
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / all as f32;
            let az = (i as f32 * 137.507_77 + 40.0 * hash(k, 1) / (all as f32).sqrt()).rem_euclid(360.0) - 180.0;
            let el = y.asin().to_degrees() + 90.0 * (hash(k, 2) - 0.5) / (all as f32).sqrt();
            let line = self.starts(az) + 2.5 * (crate::hairdo::thread(az * 0.16) - 0.5);
            let there = (el - line) / self.edge;
            (there > 0.0 && hash(k, 3) < 0.25 + there).then(|| (grown::on_skull(az, el), k))
        }).collect()
    }

    /// Grown and left to fall, about `n` of them.
    pub fn hairs(&self, n: usize, seed: u32) -> Vec<Hair> {
        let roots = self.roots(n, seed);
        let skull = Skull::get();
        let mut all: Vec<Vec<Vec3>> = over(&roots, |(root, k)| self.grow(*root, *k));
        let rest = all.clone();
        let mut was = all.clone();
        const STEPS: usize = 36;
        for step in 0..STEPS {
            let crowd = Crowd::of(&all);
            let next: Vec<(Vec<Vec3>, Vec<Vec3>)> = over(&(0..all.len()).collect::<Vec<_>>(), |h| {
                let (p, before, own) = (&all[*h], &was[*h], &rest[*h]);
                let (root, k) = roots[*h];
                let part = p[1].distance(p[0]);
                let whole = part * (POINTS - 1) as f32;
                // Short hair stands by itself.
                let heavy = smooth(0.5, 1.6, whole);
                let mut q = p.clone();
                for i in 2..POINTS {
                    let t = i as f32 / (POINTS - 1) as f32;
                    let slow = 0.6;
                    q[i] += (p[i] - before[i]) * slow + Vec3::NEG_Y * 0.0028 * heavy;
                    // As combed, the less the further out.
                    let keep = (0.05 + 0.3 * (1.0 - heavy)) + 0.4 * self.hold * (1.0 - t).powi(2);
                    q[i] += (own[i] - p[i]) * keep.min(0.9);
                    // Out of where it is crowded.
                    let o = grown::out(p[i]);
                    let push = crowd.push(p[i]);
                    let out = push.dot(o).max(0.0);
                    q[i] += (o * out + flat(push, o) * 0.35) * 0.004 * self.body * (1.0 - 0.75 * smooth(0.8, 2.0, whole));
                }
                for i in 1..POINTS {
                    // Not into the head, over what has its roots there already.
                    let (_, el) = round(q[i]);
                    let gone = root.distance(q[i]);
                    let least = 0.015 + 0.05 * smooth(0.0, 0.5, gone) * hash(k, 9);
                    let off = skull.off(q[i]);
                    if off < least {
                        let o = grown::out(q[i]);
                        q[i] += o * (least - off) * if el > -20.0 { 1.0 } else { 0.8 };
                    }
                    if q[i].y < MIDDLE.y - 0.3 && let Some(d) = grown::body().push_close(q[i] * 0.1, 0.004 + 0.006 * hash(k, 9), 0.03) {
                        q[i] += d * 10.0;
                    }
                    // As long as it is.
                    let d = (q[i] - q[i - 1]).normalize_or(Vec3::NEG_Y);
                    q[i] = q[i - 1] + d * part;
                    if i > 1 {
                        // And stiff.
                        // It bends as it grew.
                        let ahead = (q[i - 1] - q[i - 2]).normalize_or(d);
                        let bend = ((own[i] - own[i - 1]) - (own[i - 1] - own[i - 2])) / part;
                        let d = (d + (ahead + bend) * (0.3 + 0.7 * (1.0 - heavy))).normalize_or(d);
                        q[i] = q[i - 1] + d * part;
                    }
                }
                let last = if step + 1 == STEPS { q.clone() } else { p.clone() };
                (q, last)
            });
            (all, was) = next.into_iter().unzip();
        }
        let cut = over(&(0..all.len()).collect::<Vec<_>>(), |h| Hair { at: self.finish(&all[*h], roots[*h].1), k: roots[*h].1 });
        cut.into_iter().filter(|h| h.at.len() > 2).collect()
    }

    /// One hair as it is combed, before it falls.
    fn grow(&self, root: Vec3, k: u32) -> Vec<Vec3> {
        let skull = Skull::get();
        let long = if self.level.is_some() { 4.2 + 0.9 * (self.level.unwrap_or(1.0) - 1.0).max(0.0) + 1.0 } else { self.long(root, k) };
        let part = long / (POINTS - 1) as f32;
        let n = grown::out(root);
        let lift = (self.flat + (self.lift - self.flat) * smooth(15.0, 55.0, round(root).1)) * (0.75 + 0.5 * hash(k, 11));
        let (s, c) = lift.to_radians().sin_cos();
        let mut dir = (n * s + self.flows(root, root) * c).normalize();
        let mut p = root + n * 0.004;
        let mut at = vec![p];
        for i in 1..POINTS {
            let gone = i as f32 * part;
            let o = grown::out(p);
            let el = round(p).1;
            // Along the head on top, and straight down once that turns in under it.
            let hangs = smooth(42.0, 6.0, el) * smooth(0.25, 0.9, long);
            let mut to = self.flows(root, p) * (1.0 - hangs) + Vec3::NEG_Y * hangs;
            if self.level.is_some_and(|l| l > 1.8) {
                // Before the shoulders, or behind them.
                let way = if round(root).0.abs() < 88.0 + 20.0 * hash(k, 12) { 1.0 } else { -1.0 };
                to += Vec3::Z * way * 0.8 * smooth(MIDDLE.y - 0.4, MIDDLE.y - 1.3, p.y) * smooth(1.5, 0.7, (p.z - MIDDLE.z).abs());
            }
            let turn = smooth(0.0, 0.55, gone) * 0.5 + 0.12;
            dir = (dir * (1.0 - turn) + to * turn).normalize_or(to);
            p += dir * part;
            // What has come further lies over what grows there.
            let over = 0.012 + self.body * 0.24 * (1.0 - (-gone / 0.7).exp()) * (0.55 + 0.45 * hash(k, 13)) * smooth(-30.0, 25.0, el).max(0.45);
            let off = skull.off(p);
            let least = if long < 0.7 { 0.012 } else { over };
            if off < least {
                p += o * (least - off);
            } else if off > least && gone > 0.25 {
                // Combed down on what is under it, which a little of it doesn't stay.
                p -= o * (off - least) * 0.5 * smooth(-60.0, -10.0, el) * (0.7 + 0.3 * hash(k, 14)) * smooth(0.25, 0.7, gone);
            }
            if p.y < MIDDLE.y - 0.3 && let Some(d) = grown::body().push_close(p * 0.1, 0.004 + 0.006 * hash(k, 9), 0.03) {
                p += d * 10.0;
            }
            at.push(p);
        }
        evenly(&self.cut(at, k), POINTS)
    }

    /// Cut level, if it hangs.
    fn cut(&self, mut at: Vec<Vec3>, k: u32) -> Vec<Vec3> {
        let Some(level) = self.level else { return at };
        let (az, el) = round(at[0]);
        let behind = smooth(70.0, 180.0, az.abs());
        let y = MIDDLE.y - level - self.vee * behind + self.layers * smooth(20.0, 75.0, el) * hash(k, 23) + self.uneven * (hash(k, 24) - 0.5);
        let Some(i) = (1..at.len()).find(|i| at[*i].y < y) else { return at };
        let t = ((at[i - 1].y - y) / (at[i - 1].y - at[i].y).max(1e-6)).clamp(0.05, 1.0);
        let end = at[i - 1].lerp(at[i], t);
        at.truncate(i.max(1));
        at.push(end);
        at
    }

    /// Waved, and cut.
    fn finish(&self, p: &[Vec3], k: u32) -> Vec<Vec3> {
        let part = p[1].distance(p[0]);
        let mut at = p.to_vec();
        if self.wave > 0.0 {
            // Hair that grows side by side waves together.
            let (az, el) = round(p[0]);
            let clump = (crate::hairdo::thread(az * 0.09 + 5.0) + crate::hairdo::thread(el * 0.11 + 40.0)) * 3.4 + 0.7 * hash(k, 21);
            for i in 1..at.len() {
                let gone = i as f32 * part;
                let along = (p[(i + 1).min(p.len() - 1)] - p[i - 1]).normalize_or(Vec3::NEG_Y);
                let o = flat(grown::out(p[i]), along).normalize_or(Vec3::Z);
                let side = along.cross(o);
                let turn = gone / self.length * std::f32::consts::TAU + clump;
                let much = self.wave * smooth(0.35, 1.8, gone);
                at[i] += side * turn.sin() * much + o * (turn.cos() + 0.6) * much * 0.6;
            }
        }
        if self.frizz > 0.0 {
            for i in 1..at.len() {
                let t = i as f32 / (at.len() - 1) as f32;
                let of = |s: u32| hash(k, 31 + s) - 0.5 + 0.5 * (t * (5.0 + 6.0 * hash(k, 41 + s)) + 6.3 * hash(k, 51 + s)).sin();
                at[i] += Vec3::new(of(0), of(1) * 0.4, of(2)) * self.frizz * 0.1 * t;
            }
        }
        at
    }

    /// Strips of strands along what grew.
    pub fn strips(&self) -> Arc<Strips> {
        static LAST: Mutex<Vec<(Cut, Arc<Strips>)>> = Mutex::new(vec![]);
        if let Some(s) = LAST.lock().unwrap().iter().find(|x| x.0 == *self) {
            return s.1.clone();
        }
        let new = Arc::new(self.lay());
        let mut last = LAST.lock().unwrap();
        last.truncate(3);
        last.insert(0, (*self, new.clone()));
        new
    }

    /// The way hair grows on the side of the parting `root` is on.
    fn side(&self, root: Vec3) -> bool {
        let x = self.part.unwrap_or(0.0);
        self.part.is_none() || root.z < self.whorl().z + 0.15 || on_line(MIDDLE + Vec3::new(x, 0.72, 0.78), self.whorl(), root).x < root.x
    }

    /// All of them, about `n`: between the few that were left to fall, each a little its own way.
    pub fn every(&self, n: usize) -> Vec<Hair> {
        let guides = self.hairs(1600, 1);
        let guides: Vec<(Vec<Vec3>, bool)> = guides.into_iter().map(|h| (evenly(&h.at, POINTS), self.side(h.at[0]))).collect();
        over(&self.roots(n, 7), |(root, k)| {
            let side = self.side(*root);
            let mut near = [(f32::MAX, 0usize); 3];
            for (i, g) in guides.iter().enumerate().filter(|g| g.1.1 == side || self.part.is_none()) {
                let d = g.0[0].distance_squared(*root);
                if d < near[2].0 {
                    near[2] = (d, i);
                    near.sort_by(|a, b| a.0.total_cmp(&b.0));
                }
            }
            // Not between two that part.
            let go = |i: usize| (guides[i].0[POINTS / 3] - guides[i].0[0]).normalize_or_zero();
            let first = go(near[0].1);
            let end = |i: usize| guides[i].0[POINTS - 1];
            let w = near.map(|x| if go(x.1).dot(first) < 0.8 || end(x.1).distance(end(near[0].1)) > 0.45 { 0.0 } else { 1.0 / (x.0 + 0.0015) });
            let sum: f32 = w.iter().sum();
            let own = |s: u32| hash(*k, 100 + s) - 0.5;
            // Drawn together with those by it towards the end, some more than others.
            let clump = 0.55 * hash(near[0].1 as u32, 131);
            let much = self.uneven * 0.5;
            let long = guides[near[0].1].0.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            let short = smooth(0.1, 1.6, long);
            let whole = 1.0 - much * hash(*k, 140).powi(2);
            let all: Vec<Vec3> = (0..POINTS).map(|i| {
                let t = i as f32 / (POINTS - 1) as f32;
                let to: Vec3 = near.iter().zip(w).map(|(x, w)| (guides[x.1].0[i] - guides[x.1].0[0]) * (w / sum)).sum();
                let g = &guides[near[0].1].0;
                let mut p = *root + to;
                p = p.lerp(g[i] + Vec3::new(own(1), own(2), own(3)) * 0.05 * short, clump * smooth(0.1, 1.0, t));
                let wild = if hash(*k, 141) > 0.96 { 2.5 } else { 1.0 };
                p += Vec3::new(own(4) + (t * 9.0 + 6.0 * own(5)).sin() * 0.4, own(6), own(7) + (t * 7.0 + 6.0 * own(8)).sin() * 0.4) * (0.05 + 0.12 * self.frizz) * (0.35 + 0.65 * short) * t * wild;
                let off = Skull::get().off(p);
                if i > 0 && off < 0.012 { p + grown::out(p) * (0.012 - off) } else { p }
            }).collect();
            let far = all.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            // Cut where it ends.
            let n = ((POINTS as f32 * whole) as usize).clamp(3, POINTS);
            Hair { at: evenly(&all[..n], ((3.0 + far * 5.5) as usize).clamp(4, 16)), k: *k }
        })
    }

    fn each(&self) -> Strips {
        let hairs = self.every(self.every);
        let mut s = Strips { made: Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] }, comes: vec![], open: vec![] };
        let crowd = Crowd::of(&hairs.iter().map(|h| h.at.clone()).collect::<Vec<_>>());
        for h in &hairs {
            let (p, n) = (&h.at, h.at.len());
            let first = s.made.at.len() as u32;
            let (low, _) = round(*p.iter().rev().find(|q| q.y > MIDDLE.y - 2.0).unwrap_or(&p[0]));
            let thick = 0.0034 * (0.7 + 0.6 * hash(h.k, 63));
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let along = (p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let o = grown::out(p[i]);
                let side = along.cross((o + Vec3::new(hash(h.k, 64) - 0.5, hash(h.k, 65) - 0.5, hash(h.k, 66) - 0.5) * 1.4).normalize()).normalize_or(Vec3::X);
                let lit = 1.0 / (1.0 + crowd.over(p[i], o) * 0.3);
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(p[i] + side * x * thick * (1.0 - 0.75 * t * t));
                    s.made.uv.push(Vec2::new(0.5 + x * 0.2, t));
                    s.comes.push(low);
                    s.open.push(lit * (0.75 + 0.45 * hash(h.k, 68)));
                }
            }
            for i in 0..n as u32 - 1 {
                let [a, b, c, d] = [first + i * 2, first + i * 2 + 1, first + i * 2 + 3, first + i * 2 + 2];
                s.made.indices.extend([a, b, c, a, c, d]);
            }
        }
        s
    }

    fn lay(&self) -> Strips {
        if self.every > 0 {
            return self.each();
        }
        let hairs = self.hairs(self.strips, 1);
        let mut s = Strips { made: Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] }, comes: vec![], open: vec![] };
        let crowd = Crowd::of(&hairs.iter().map(|h| h.at.clone()).collect::<Vec<_>>());
        for h in &hairs {
            let long: f32 = h.at.windows(2).map(|w| w[0].distance(w[1])).sum();
            let n = ((self.along as f32 * (long / 2.6).sqrt()).round() as usize).clamp(4, self.along);
            let p = evenly(&h.at, n);
            let lot = hash(h.k, 61);
            let few = lot > 0.86;
            let strip = if few { DENSE + (hash(h.k, 62) * (STRIPS - DENSE) as f32) as usize } else { (hash(h.k, 62) * DENSE as f32) as usize };
            let wide = self.wide * (0.7 + 0.6 * hash(h.k, 63)) * smooth(0.0, 0.5, long).max(0.45);
            let roll = (hash(h.k, 64) - 0.5) * 0.9;
            let first = s.made.at.len() as u32;
            let (low, _) = round(*p.iter().rev().find(|q| q.y > MIDDLE.y - 2.0).unwrap_or(&p[0]));
            let mut side = Vec3::ZERO;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let along = (p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let o = grown::out(p[i]);
                let flat = along.cross(o).normalize_or(if side == Vec3::ZERO { Vec3::X } else { side });
                let up = flat.cross(along);
                let to = flat * roll.cos() + up * roll.sin();
                side = if side == Vec3::ZERO { to } else { (side * 0.4 + to * 0.6).normalize_or(to) };
                // Narrow at the root, where many are side by side.
                let w = wide * 0.5 * (0.6 + 0.4 * smooth(0.0, 0.25, t));
                let lit = 1.0 / (1.0 + crowd.over(p[i], o) * 0.3);
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    let mut q = p[i] + side * x * w;
                    // Its edges aren't in the head either.
                    let off = Skull::get().off(q);
                    if off < 0.012 && round(q).1 > -30.0 {
                        q += o * (0.012 - off);
                    }
                    s.made.at.push(q);
                    s.made.uv.push(at_strip(strip, x * 0.5 + 0.5, t));
                    s.comes.push(low);
                    s.open.push(lit * (0.82 + 0.3 * hash(h.k, 65)));
                }
            }
            for i in 0..n as u32 - 1 {
                let [a, b, c, d] = [first + i * 2, first + i * 2 + 1, first + i * 2 + 3, first + i * 2 + 2];
                s.made.indices.extend([a, b, c, a, c, d]);
            }
        }
        s
    }
}

/// `n` places evenly along a line.
fn evenly(p: &[Vec3], n: usize) -> Vec<Vec3> {
    let mut far = vec![0.0f32];
    p.windows(2).for_each(|w| far.push(far.last().unwrap() + w[0].distance(w[1])));
    let all = *far.last().unwrap();
    let mut i = 0;
    (0..n).map(|k| {
        let to = all * k as f32 / (n - 1) as f32;
        while i + 2 < p.len() && far[i + 1] < to {
            i += 1;
        }
        p[i].lerp(p[i + 1], ((to - far[i]) / (far[i + 1] - far[i]).max(1e-6)).clamp(0.0, 1.0))
    }).collect()
}

/// `f` of each, side by side.
fn over<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let many = std::thread::available_parallelism().map_or(8, |n| n.get());
    std::thread::scope(|s| {
        let all: Vec<_> = items.chunks(items.len().div_ceil(many).max(1)).map(|c| s.spawn(|| c.iter().map(&f).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

/// How much hair is where.
struct Crowd {
    much: Vec<f32>,
}

impl Crowd {
    const CELL: f32 = 0.11;
    const SIDE: usize = 44;
    const TALL: usize = 60;

    fn from() -> Vec3 {
        Vec3::new(-0.5 * Self::SIDE as f32 * Self::CELL, 8.95 - Self::TALL as f32 * Self::CELL, MIDDLE.z - 0.5 * Self::SIDE as f32 * Self::CELL)
    }

    fn of(all: &[Vec<Vec3>]) -> Crowd {
        let mut c = Crowd { much: vec![0.0; Self::SIDE * Self::SIDE * Self::TALL] };
        // The same however many hairs stand for all of it.
        let each = 900.0 / all.len().max(1) as f32;
        for h in all {
            let part = h[1].distance(h[0]) / Self::CELL;
            for p in &h[1..] {
                c.on(*p, |i, w| c_add(&mut i.0[i.1], w * each * part), true);
            }
        }
        c
    }

    fn at(&self, p: Vec3) -> f32 {
        let (c, f) = Self::cell(p);
        let mut sum = 0.0;
        corners(c, f, |i, w| sum += self.much[i] * w);
        sum
    }

    fn cell(p: Vec3) -> (Vec3, Vec3) {
        let q = (p - Self::from()) / Self::CELL - 0.5;
        (q.floor(), q - q.floor())
    }

    #[allow(clippy::type_complexity)]
    fn on(&mut self, p: Vec3, mut f: impl FnMut((&mut Vec<f32>, usize), f32), _: bool) {
        let (c, r) = Self::cell(p);
        let much = &mut self.much;
        corners(c, r, |i, w| f((much, i), w));
    }

    /// The way out of it, the longer the more it is crowded.
    fn push(&self, p: Vec3) -> Vec3 {
        let h = Self::CELL * 0.8;
        let g = [Vec3::X, Vec3::Y, Vec3::Z].map(|d| self.at(p - d * h) - self.at(p + d * h));
        Vec3::from(g).clamp_length_max(2.0) * smooth(0.5, 3.0, self.at(p))
    }

    /// How much of it is over a place, outwards.
    fn over(&self, p: Vec3, o: Vec3) -> f32 {
        (1..6).map(|i| self.at(p + o * i as f32 * Self::CELL * 0.8)).sum()
    }
}

fn c_add(to: &mut f32, much: f32) {
    *to += much;
}

fn corners(c: Vec3, f: Vec3, mut each: impl FnMut(usize, f32)) {
    for d in 0..8 {
        let o = Vec3::new((d & 1) as f32, (d >> 1 & 1) as f32, (d >> 2) as f32);
        let q = c + o;
        if q.cmplt(Vec3::ZERO).any() || q.x >= Crowd::SIDE as f32 || q.z >= Crowd::SIDE as f32 || q.y >= Crowd::TALL as f32 {
            continue;
        }
        let w = (0..3).map(|k| if o[k] > 0.5 { f[k] } else { 1.0 - f[k] }).product();
        each((q.y as usize * Crowd::SIDE + q.z as usize) * Crowd::SIDE + q.x as usize, w);
    }
}

/// The strips on the picture, side by side, each from its root down: those with many strands, and
/// after them those of a few.
pub(crate) const N: usize = 2048;
const STRIPS: usize = 16;
const DENSE: usize = 12;

fn at_strip(k: usize, over: f32, t: f32) -> Vec2 {
    Vec2::new((k as f32 + 0.03 + 0.94 * over) / STRIPS as f32, 0.004 + 0.992 * t)
}

/// Which strip a pixel is on, where across it, and how far down.
fn on_strip(i: usize) -> (usize, f32, f32) {
    let x = ((i % N) as f32 + 0.5) / N as f32 * STRIPS as f32;
    (x as usize, (x.fract() - 0.03) / 0.94, ((i / N) as f32 + 0.5) / N as f32)
}

/// The strands of all strips: how light each pixel is, how much hair covers it, and how near the
/// front that is.
fn drawn() -> &'static [[f32; 3]] {
    static DRAWN: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
    DRAWN.get_or_init(|| {
        let wide = N / STRIPS;
        let strips = over(&(0..STRIPS).collect::<Vec<_>>(), |k| {
            let mut px = vec![[0.0f32; 3]; wide * N];
            let few = *k >= DENSE;
            let many = if few { 7 + (*k - DENSE) * 3 } else { 46 + (*k % 4) * 8 };
            for j in 0..many {
                let of = |n: u32| hash((j * 53 + *k * 1301) as u32 + n * 7919, 71);
                // Hairs come together in a few points towards the end.
                let from = 0.1 + 0.8 * ((j as f32 + of(1)) / many as f32);
                let points = if few { 2.0 } else { 3.0 + (*k % 3) as f32 };
                let to = 0.14 + 0.72 * ((from * points).floor() + 0.5) / points;
                let draw = 0.45 + 0.4 * of(2);
                let (begin, end) = (if of(3) < 0.75 { 0.0 } else { 0.35 * of(4) }, 1.0 - 0.6 * of(5).powf(1.3));
                let (depth, light) = (of(6), 0.7 + 0.42 * of(7) + 0.12 * (of(8) - 0.5));
                let thick = 0.85 + 0.75 * of(9);
                let (f1, f2, a1, a2) = (1.0 + 2.0 * of(10), 3.0 + 4.0 * of(11), 0.03 * of(12), 0.012 * of(13));
                for y in 0..N {
                    let t = (y as f32 + 0.5) / N as f32;
                    if t < begin || t > end {
                        continue;
                    }
                    let x = from + (to - from) * draw * smooth(0.25, 1.05, t) + a1 * ((t * f1 * 6.3 + of(14) * 6.3).sin() - (of(14) * 6.3).sin()) + a2 * (t * f2 * 6.3 + of(15) * 6.3).sin();
                    let at = x * wide as f32;
                    let half = thick * (0.35 + 0.65 * smooth(end, end - 0.25, t)) * (0.6 + 0.4 * smooth(begin, begin + 0.06, t));
                    let fade = smooth(end, end - 0.03, t) * if begin > 0.0 { smooth(begin, begin + 0.05, t) } else { 1.0 };
                    for x in (at - 3.0).floor() as i32..=(at + 3.0).ceil() as i32 {
                        if x < 1 || x >= wide as i32 - 1 {
                            continue;
                        }
                        let d = x as f32 + 0.5 - at;
                        let a = smooth(half + 0.75, half - 0.45, d.abs()) * fade;
                        if a <= 0.0 {
                            continue;
                        }
                        let p = &mut px[y * wide + x as usize];
                        // Round: lighter in its middle than at its edges.
                        let l = light * (1.0 - 0.28 * (d / (half + 0.5)).powi(2)) * (0.72 + 0.28 * depth);
                        if depth >= p[2] {
                            p[0] = if p[1] > 0.0 { p[0] + (l - p[0]) * a } else { l };
                            p[2] += (depth - p[2]) * a;
                        } else if a > p[1] {
                            p[0] = l;
                        }
                        p[1] = p[1].max(a);
                    }
                }
            }
            // Colour under what is seen through, so that no edge is dark.
            for y in 0..N {
                let row = &mut px[y * wide..(y + 1) * wide];
                let (sum, n) = row.iter().filter(|p| p[1] > 0.3).fold((0.0, 0.0), |(s, n), p| (s + p[0], n + 1.0));
                let mean = if n > 0.0 { sum / n } else { 0.8 };
                row.iter_mut().filter(|p| p[1] < 0.3).for_each(|p| p[0] = mean + (p[0] - mean) * p[1] / 0.3);
            }
            px
        });
        (0..N * N).map(|i| strips[i % N / wide][i / N * wide + i % N % wide]).collect()
    })
}

pub(crate) fn picture(cut: &Cut) -> image::RgbaImage {
    let lightest = 255.0 / crate::wear::LIGHTEST;
    if cut.every > 0 {
        // Each hair has its own shade; only its root is darker.
        return image::RgbaImage::from_fn(64, 64, |_, y| {
            let l = ((0.72 + 0.28 * smooth(0.0, 0.3, y as f32 / 63.0)) * lightest) as u8;
            image::Rgba([l, l, l, 255])
        });
    }
    let px = drawn().iter().enumerate().flat_map(|(i, p)| {
        let t = (i / N) as f32 / N as f32;
        let l = (p[0] * (0.66 + 0.34 * smooth(0.0, 0.3, t)) * (1.0 + 0.08 * t) * lightest).clamp(0.0, 255.0) as u8;
        [l, l, l, (p[1] * 255.0) as u8]
    }).collect();
    image::RgbaImage::from_raw(N as u32, N as u32, px).unwrap()
}

/// How high the strands stand on it.
pub(crate) fn height() -> Vec<f32> {
    drawn().iter().map(|p| (0.3 + 0.7 * p[2]) * p[1]).collect()
}

/// Across the strands and along them.
pub(crate) fn strands() -> Vec<(f32, f32)> {
    (0..N * N).map(|i| {
        let (k, over, t) = on_strip(i);
        (over * 12.0 + k as f32 * 37.3, t * 3.0)
    }).collect()
}
