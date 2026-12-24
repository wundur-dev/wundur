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
    /// The beard and the hair on the body, which grow the same way.
    pub beard: Option<crate::beard::Beard>,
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
    /// From which of its places on it grows on the face and the body, not the scalp.
    pub skin: usize,
    /// For those, the three of the body's positions each is by, and how much of each.
    pub on: Vec<([usize; 3], Vec3)>,
    /// What the strips show ([`N`] a side): how light, how much covered, how near the front.
    drawn: Vec<[f32; 3]>,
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
            if self.level.is_some() {
                // Beside the face, not down it.
                let (az, el) = round(p);
                let way = if self.part.is_some() { if self.side(root) { 1.0 } else { -1.0 } } else { az.signum() };
                to += Vec3::new(way, 0.0, -0.5) * 1.8 * smooth(64.0, 44.0, az.abs()) * smooth(48.0, 22.0, el);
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
        let mut s = Strips { made: Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] }, comes: vec![], open: vec![], skin: 0, on: vec![], drawn: vec![] };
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

    /// The beard's and the body's hairs: short, stiff and curved, out of the skin they are on.
    fn on_skin(&self, s: &mut Strips) {
        s.skin = s.made.at.len();
        let Some(beard) = self.beard else { return };
        let body = crate::data::Body::get();
        let part = &body.parts[0];
        let normals = normals();
        let mut k = 0u32;
        for t in body.indices[part.start..part.start + part.len].as_chunks::<3>().0 {
            let v = t.map(|i| body.verts[i as usize] as usize);
            let p = v.map(|v| body.base[v]);
            let area = (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5;
            let most = p.iter().map(|p| beard.hairs(*p).0).fold(0.0, f32::max).max(beard.hairs((p[0] + p[1] + p[2]) / 3.0).0);
            if most <= 0.0 {
                continue;
            }
            let face = p[0].y > 5.3;
            // So many to a square centimetre: fewer and thicker than there are, in tufts when they are strips.
            let many = if self.every > 0 { if face { 9000.0 } else { 700.0 } } else if face { 4200.0 } else { 420.0 };
            let n = area * many;
            let n = n as usize + usize::from(hash(k, 201) < n.fract());
            for _ in 0..n {
                k += 1;
                let of = |s: u32| hash(k, 210 + s);
                let (mut a, mut b) = (of(0), of(1));
                if a + b > 1.0 {
                    (a, b) = (1.0 - a, 1.0 - b);
                }
                let root = p[0] + (p[1] - p[0]) * a + (p[2] - p[0]) * b;
                let (grows, long, to) = beard.hairs(root);
                if of(2) > grows {
                    continue;
                }
                let o = (normals[v[0]] * (1.0 - a - b) + normals[v[1]] * a + normals[v[2]] * b).normalize_or(Vec3::Y);
                let to = (flat(to, o).normalize_or(Vec3::NEG_Y) + Vec3::new(of(3), of(4), of(5)) * 0.7 - 0.35).normalize_or(Vec3::NEG_Y);
                let to = flat(to, o).normalize_or(Vec3::NEG_Y);
                let long = long * (0.45 + 0.75 * of(6)) * (0.5 + 0.5 * grows);
                let lift = (18.0 + 26.0 * of(7)).to_radians();
                let steps = if self.every > 0 { 4 } else { 2 };
                let (first, side) = (s.made.at.len() as u32, to.cross(o).normalize_or(Vec3::X));
                let mut q = root - o * 0.004;
                let curl = (of(8) - 0.5) * 1.1;
                for i in 0..steps {
                    let t = i as f32 / (steps - 1) as f32;
                    let up = if steps == 2 { lift * 0.7 } else { lift * (1.0 - 0.8 * t) };
                    if i > 0 {
                        q += (to * up.cos() + o * up.sin() + side * curl * t) * long / (steps - 1) as f32;
                    }
                    let w = if self.every > 0 { 0.0021 * (0.8 + 0.5 * of(10)) * (1.0 - 0.75 * t) } else { 0.0032 * (0.8 + 0.5 * of(10)) * (1.0 - 0.8 * t) };
                    for x in [-1.0f32, 1.0] {
                        s.made.verts.push(s.made.at.len());
                        s.made.at.push(q + side * x * w);
                        s.on.push((v, Vec3::new(1.0 - a - b, a, b)));
                        // A tuft is the end of a strip.
                        s.made.uv.push(if self.every > 0 { Vec2::new(0.5 + x * 0.2, 0.35 + 0.65 * t) } else { Vec2::new(1.0 - (4.0 - x) / N as f32, 0.5 + 0.4 * t) });
                        s.comes.push(0.0);
                        s.open.push((0.55 + 0.45 * t) * (0.75 + 0.5 * of(11)) * beard.lighter());
                    }
                }
                for i in 0..steps as u32 - 1 {
                    let [a, b, c, d] = [first + i * 2, first + i * 2 + 1, first + i * 2 + 3, first + i * 2 + 2];
                    s.made.indices.extend([a, b, c, a, c, d]);
                }
            }
        }
    }

    fn lay(&self) -> Strips {
        let mut s = if self.every > 0 { self.each() } else { self.laid() };
        self.on_skin(&mut s);
        s
    }

    /// Photograph all the hairs near some of the strips on them, as if each were laid flat.
    fn drawn(&self, from: &[(Vec<Vec3>, Vec<Vec3>, Vec<f32>)]) -> Vec<[f32; 3]> {
        let hairs = self.every(36_000);
        let cells = over(&from.iter().enumerate().collect::<Vec<_>>(), |(cell, (line, sides, half))| {
            let mut px = vec![[0.0f32; 3]; WIDE * TALL];
            let n = line.len();
            // As many as leave gaps between them; some strips are of a few alone.
            let near: Vec<&Hair> = hairs.iter().filter(|h| {
                let d = h.at[0] - line[0];
                d.length() < half[0] * 2.5 && (d.dot(sides[0]) / half[0]).powi(2) < 0.9 * hash(h.k, 310)
            }).collect();
            let want = if cell % 6 == 5 { 9.0 } else { 34.0 + 14.0 * hash(*cell as u32, 311) };
            let keep = want / near.len().max(1) as f32;
            for h in near.into_iter().filter(|h| hash(h.k, 312) < keep) {
                let root = h.at[0];
                // Laid beside each other from the root on, however they stand.
                let away = flat(root - line[0], sides[0]);
                let fine = evenly(&h.at, 40);
                let of = |s: u32| hash(h.k, 300 + s);
                let (light, thick) = (0.66 + 0.5 * of(1), 0.75 + 0.5 * of(2));
                let ends = 1.0 - 0.42 * of(4).powf(1.5);
                let mut last: Option<(f32, f32, f32)> = None;
                let mut i = 0;
                for (j, p) in fine.iter().map(|p| *p - away).enumerate() {
                    if j as f32 / 39.0 > ends { break; }
                    let p = &p;
                    // The nearest place along the strip, never back up it.
                    while i + 2 < n && (*p - line[i + 1]).dot(line[i + 2] - line[i]) > 0.0 {
                        i += 1;
                    }
                    let d = line[i + 1] - line[i];
                    let t = (*p - line[i]).dot(d) / d.length_squared();
                    let c = line[i] + d * t;
                    let side = sides[i].lerp(sides[i + 1], t.clamp(0.0, 1.0));
                    let x = (*p - c).dot(side) / half[i];
                    let deep = (*p - c).dot(d.cross(side).normalize_or_zero()).abs();
                    let y = (i as f32 + t) / (n - 1) as f32;
                    // It is on this strip from its root, or it isn't.
                    if j == 0 && x.abs() > 0.92 || deep > 0.3 || x.abs() > 1.25 {
                        break;
                    }
                    let now = ((x * 0.5 + 0.5) * WIDE as f32, y * TALL as f32, j as f32 / 39.0);
                    if let Some(was) = last && now.1 > was.1 {
                        let (a, b) = (was.1.max(0.0) as usize, (now.1.ceil().max(0.0) as usize).min(TALL));
                        for row in a..b {
                            let k = ((row as f32 + 0.5 - was.1) / (now.1 - was.1)).clamp(0.0, 1.0);
                            let (at, t) = (was.0 + (now.0 - was.0) * k, was.2 + (now.2 - was.2) * k);
                            let half = thick * (1.0 - 0.7 * smooth(ends - 0.35, ends, t));
                            for col in (at - 3.0).floor() as i32..=(at + 3.0) as i32 {
                                if col < 1 || col >= WIDE as i32 - 1 {
                                    continue;
                                }
                                let d = col as f32 + 0.5 - at;
                                let a = smooth(half + 0.8, half - 0.5, d.abs());
                                let front = of(3);
                                let l = light * (1.0 - 0.25 * (d / (half + 0.5)).powi(2)) * (0.7 + 0.3 * front);
                                let p = &mut px[row * WIDE + col as usize];
                                if a <= 0.0 {
                                    continue;
                                }
                                if front >= p[2] {
                                    p[0] = if p[1] > 0.0 { p[0] + (l - p[0]) * a } else { l };
                                    p[2] += (front - p[2]) * a;
                                } else if a > p[1] {
                                    p[0] = l;
                                }
                                p[1] = p[1].max(a);
                            }
                        }
                    }
                    last = Some(now);
                }
            }
            for row in px.chunks_mut(WIDE) {
                let (sum, n) = row.iter().filter(|p| p[1] > 0.3).fold((0.0, 0.0), |(s, n), p| (s + p[0], n + 1.0));
                let mean = if n > 0.0 { sum / n } else { 0.75 };
                row.iter_mut().filter(|p| p[1] < 0.3).for_each(|p| p[0] = mean + (p[0] - mean) * p[1] / 0.3);
            }
            px
        });
        (0..N * N).map(|i| {
            let (x, y) = (i % N, i / N);
            let (c, r) = (x / WIDE, y / TALL);
            if c >= COLS || cells.is_empty() { return [0.78, 1.0, 0.5] }
            cells[(r * COLS + c) % cells.len()][y % TALL * WIDE + x % WIDE]
        }).collect()
    }

    fn laid(&self) -> Strips {
        let hairs = self.hairs(self.strips, 1);
        let mut s = Strips { made: Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] }, comes: vec![], open: vec![], skin: 0, on: vec![], drawn: vec![] };
        let crowd = Crowd::of(&hairs.iter().map(|h| h.at.clone()).collect::<Vec<_>>());
        // Some of them, all over the head, are photographed for all.
        let shot: Vec<usize> = (0..CELLS.min(hairs.len())).map(|c| c * hairs.len() / CELLS.min(hairs.len())).collect();
        let mut lines = vec![];
        for (j, h) in hairs.iter().enumerate() {
            let long: f32 = h.at.windows(2).map(|w| w[0].distance(w[1])).sum();
            let n = ((self.along as f32 * (long / 2.6).sqrt()).round() as usize).clamp(4, self.along);
            let p = evenly(&h.at, n);
            let wide = self.wide * (0.7 + 0.6 * hash(h.k, 63)) * smooth(0.0, 0.5, long).max(0.45);
            let roll = (hash(h.k, 64) - 0.5) * 0.6;
            // The picture of one that grows near it.
            let cell = (0..CELLS.min(shot.len())).map(|_| ()).enumerate().map(|(c, ())| (hairs[shot[c]].at[0].distance(h.at[0]) + 0.5 * hash(h.k, 400 + c as u32), c)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |x| x.1);
            let turned = hash(h.k, 66) > 0.5;
            let mut sides = vec![];
            let mut halves = vec![];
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
                sides.push(side);
                halves.push(w);
                let lit = 1.0 / (1.0 + crowd.over(p[i], o) * 0.14);
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    let mut q = p[i] + side * x * w;
                    // Its edges aren't in the head either.
                    let off = Skull::get().off(q);
                    if off < 0.012 && round(q).1 > -30.0 {
                        q += o * (0.012 - off);
                    }
                    s.made.at.push(q);
                    s.made.uv.push(at_cell(cell, if turned { 0.5 - x * 0.5 } else { x * 0.5 + 0.5 }, t));
                    s.comes.push(low);
                    s.open.push(lit * (0.82 + 0.3 * hash(h.k, 65)));
                }
            }
            for i in 0..n as u32 - 1 {
                let [a, b, c, d] = [first + i * 2, first + i * 2 + 1, first + i * 2 + 3, first + i * 2 + 2];
                s.made.indices.extend([a, b, c, a, c, d]);
            }
            if shot.contains(&j) {
                lines.push((p, sides, halves));
            }
        }
        s.drawn = self.drawn(&lines);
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

/// The picture has the strips that were photographed on it, side by side, each from its root down.
pub(crate) const N: usize = 2048;
const COLS: usize = 24;
const CELLS: usize = COLS * 2;
const WIDE: usize = N / COLS;
const TALL: usize = N / 2;

fn at_cell(k: usize, over: f32, t: f32) -> Vec2 {
    let (c, r) = (k % COLS, k / COLS);
    Vec2::new((c * WIDE) as f32 + 1.0 + over * (WIDE as f32 - 2.0), (r * TALL) as f32 + 2.0 + t * (TALL as f32 - 4.0)) / N as f32
}

/// The skin's ways out at each of the body's positions.
fn normals() -> &'static [Vec3] {
    static OUT: OnceLock<Vec<Vec3>> = OnceLock::new();
    OUT.get_or_init(|| {
        let b = crate::data::Body::get();
        let skin = &b.parts[0];
        let mut n = vec![Vec3::ZERO; b.base.len()];
        for t in b.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| b.verts[i as usize] as usize);
            let x = (b.base[t[1]] - b.base[t[0]]).cross(b.base[t[2]] - b.base[t[0]]);
            t.iter().for_each(|v| n[*v] += x);
        }
        n.into_iter().map(Vec3::normalize_or_zero).collect()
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
    let px = cut.strips().drawn.iter().enumerate().flat_map(|(i, p)| {
        let t = (i / N % TALL) as f32 / TALL as f32;
        let l = (p[0] * (0.66 + 0.34 * smooth(0.0, 0.3, t)) * (1.0 + 0.08 * t) * lightest).clamp(0.0, 255.0) as u8;
        [l, l, l, (p[1] * 255.0) as u8]
    }).collect();
    image::RgbaImage::from_raw(N as u32, N as u32, px).unwrap()
}

/// How high the strands stand on it.
pub(crate) fn height(cut: &Cut) -> Vec<f32> {
    cut.strips().drawn.iter().map(|p| (0.3 + 0.7 * p[2]) * p[1]).collect()
}

/// Across the strands and along them.
pub(crate) fn strands() -> Vec<(f32, f32)> {
    (0..N * N).map(|i| {
        let (x, y) = (i % N, i / N);
        (x as f32 / WIDE as f32 * 12.0 + (y / TALL) as f32 * 700.0, (y % TALL) as f32 / TALL as f32 * 3.0)
    }).collect()
}
