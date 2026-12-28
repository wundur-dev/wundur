//! Hair as a barber leaves it, whichever it is: the other way round, shorter with its ends as fine
//! as they were, its front closer to the face, grey all over or in a streak, and with finer
//! strands. It all goes by the locks a hair is made of: where each grows from and how it runs.

use std::sync::OnceLock;

use wundur_render::glam::{Quat, Vec2, Vec3};

use crate::data::Body;
use crate::hairdo::{MIDDLE, Skull, smooth};

/// How it is cut. Nothing: as it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Trim {
    /// The other way round, left to right.
    pub mirror: bool,
    /// Shorter: 0 as it was made, down to -1, which ends at the ears.
    pub length: f32,
    /// What hangs in front, closer to the face (-1) or further from it (1).
    pub front: f32,
}

/// How grey it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Grey {
    /// All of it, 0 to 1.
    pub all: f32,
    /// The sides, 0 to 1, with the top as it was.
    pub temples: f32,
    /// A streak, 0 to 1: beside the face from their right ear (-1) to their left (1), and its width.
    pub streak: f32,
    pub side: f32,
    pub width: f32,
    /// How far what is grey at the sides keeps to the temples, 0 to 1.
    pub narrow: f32,
    /// How far some strands are grey and others not at all, 0 to 1.
    pub salt: f32,
}

impl Grey {
    pub fn is_any(&self) -> bool {
        self.all > 0.0 || self.is_part()
    }

    /// Only some of it is, or some more than the rest.
    pub fn is_part(&self) -> bool {
        self.temples > 0.0 || self.streak > 0.0
    }

    /// Where it is greyer than the rest, for telling whether that moved: how much doesn't count.
    pub fn place(&self) -> [Option<(f32, f32)>; 2] {
        [(self.temples > 0.0).then_some((self.narrow, self.few())), (self.streak > 0.0).then_some((self.side, self.width))]
    }

    /// How many whole wisps are as grey as the temples elsewhere, of all, where it goes by strand.
    pub fn few(&self) -> f32 {
        0.45 * self.all * self.salt
    }

    /// How much of the sides hair at `p` is in: from over the temples down, to behind the ears.
    pub fn beside(&self, p: Vec3) -> f32 {
        let (az, el) = crate::hairdo::round(p);
        let to = |a: f32, b: f32| a + (b - a) * self.narrow;
        smooth(to(62.0, 36.0), to(4.0, 8.0), el) * smooth(30.0, to(66.0, 52.0), az.abs()) * smooth(to(160.0, 125.0), to(95.0, 62.0), az.abs())
    }

    /// How much of the streak hair is in that is this far round the head from its front, in
    /// degrees.
    fn streaked(&self, round: f32) -> f32 {
        let half = self.half();
        smooth(half + 5.0, half - 3.0, (round - self.side * 78.0).abs())
    }

    fn half(&self) -> f32 {
        3.0 + 26.0 * self.width
    }

    /// The same as [`Locks::greying`] for hair that is grown, which knows where each of its places'
    /// strands come down.
    pub fn on_grown(&self, style: &crate::grown::Style, at: &[Vec3], comes: &[f32]) -> Vec<Vec2> {
        let to = Grey { side: crate::grown::streak(style, self.side * 78.0, self.half()) / 78.0, ..*self };
        at.iter().zip(comes).map(|(p, az)| Vec2::new(if self.temples > 0.0 { self.beside(*p) } else { 0.0 }, if self.streak > 0.0 { to.streaked(*az) } else { 0.0 })).collect()
    }
}

impl Trim {
    pub fn of(s: &crate::Settings) -> Trim {
        Trim { mirror: s.of("hair_mirror") >= 0.5, length: s.of("hair_length"), front: s.of("hair_front") }
    }
}

/// Each of the body's positions' own on the other side.
pub(crate) fn twins() -> &'static [usize] {
    static TWINS: OnceLock<Vec<usize>> = OnceLock::new();
    TWINS.get_or_init(|| {
        let base = &Body::get().base;
        let cell = |p: Vec3| (p * 20.0).round().to_array().map(|c| c as i32);
        let mut by = std::collections::HashMap::<[i32; 3], Vec<usize>>::new();
        base.iter().enumerate().for_each(|(i, p)| by.entry(cell(*p)).or_default().push(i));
        base.iter().map(|p| {
            let q = p.with_x(-p.x);
            let c = cell(q);
            let near = (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| [c[0] + x, c[1] + y, c[2] + z]))).filter_map(|c| by.get(&c)).flatten().copied();
            let nearest = |of: &mut dyn Iterator<Item = usize>| of.min_by(|a, b| base[*a].distance_squared(q).total_cmp(&base[*b].distance_squared(q)).then(a.cmp(b)));
            nearest(&mut near.into_iter()).or_else(|| nearest(&mut (0..base.len()))).expect("a body")
        }).collect()
    })
}

/// What a hair is made of.
pub(crate) struct Locks {
    /// How far each place is from where its lock grows (0) to its tip (1).
    down: Vec<f32>,
    /// How far across its lock each is, in tenths of a metre.
    across: Vec<f32>,
    locks: Vec<Lock>,
}

struct Lock {
    places: Vec<u32>,
    tris: Vec<[usize; 3]>,
    /// Which way its strands run on its picture: down it, or from side to side.
    upright: bool,
    /// How much hair a whole picture is across them, in tenths of a metre.
    size: f32,
    long: f32,
}

/// Which way the strands of a hair's picture run, if it shows: it changes most across them.
pub(crate) fn runs(px: &[u8], n: usize) -> Option<bool> {
    let at = |x: usize, y: usize| { let p = &px[(y * n + x) * 4..]; (p[3] > 200).then_some(p[0] as i32) };
    let (mut x, mut y) = (1u64, 1u64);
    for (i, j) in (0..n - 3).step_by(2).flat_map(|j| (0..n - 3).step_by(2).map(move |i| (i, j))) {
        if let (Some(a), Some(b), Some(c)) = (at(i, j), at(i + 3, j), at(i, j + 3)) {
            (x, y) = (x + a.abs_diff(b) as u64, y + a.abs_diff(c) as u64);
        }
    }
    let k = x as f32 / y as f32;
    if x + y < 1000 { None } else if k > 1.4 { Some(true) } else if k < 0.7 { Some(false) } else { None }
}

/// Spans of a lock's middle line.
const SPANS: usize = 20;

/// A lock's middle line.
struct Line {
    at: [Vec3; SPANS + 1],
    long: f32,
    /// It is as wide as it is long: a sheet, or a cap over the head, which has no one line.
    wide: bool,
}

impl Line {
    fn of(lock: &[u32], down: &[f32], at: &[Vec3]) -> Line {
        let mut sum = [(Vec3::ZERO, 0.0f32); SPANS + 1];
        for p in lock {
            let x = down[*p as usize] * SPANS as f32;
            let i = (x as usize).min(SPANS - 1);
            let f = x - i as f32;
            for (k, w) in [(i, 1.0 - f), (i + 1, f)] {
                sum[k].0 += at[*p as usize] * w;
                sum[k].1 += w;
            }
        }
        // Where there is nothing, between what there is.
        let have: Vec<(usize, Vec3)> = sum.iter().enumerate().filter(|s| s.1.1 > 1e-3).map(|(i, s)| (i, s.0 / s.1)).collect();
        let mut line = std::array::from_fn(|i| {
            let k = have.partition_point(|h| h.0 < i);
            match (k.checked_sub(1).map(|k| have[k]), have.get(k)) {
                (Some(a), Some(b)) => a.1.lerp(b.1, (i - a.0) as f32 / (b.0 - a.0) as f32),
                (Some(a), None) => a.1,
                (None, Some(b)) => b.1,
                _ => Vec3::ZERO,
            }
        });
        for _ in 0..2 {
            let was = line;
            (1..SPANS).for_each(|i| line[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
        }
        let long = line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>().max(1e-3);
        let mut to = Line { at: line, long, wide: false };
        let off = lock.iter().map(|p| at[*p as usize].distance(to.on(down[*p as usize]))).sum::<f32>() / lock.len() as f32;
        to.wide = off > 0.3 * long;
        to
    }

    /// The line at a share of its length.
    fn on(&self, s: f32) -> Vec3 {
        let x = s.clamp(0.0, 1.0) * SPANS as f32;
        let i = (x as usize).min(SPANS - 1);
        self.at[i].lerp(self.at[i + 1], x - i as f32)
    }

    /// Which way it runs there.
    fn way(&self, s: f32) -> Vec3 {
        (self.on(s + 0.07) - self.on(s - 0.07)).normalize_or(Vec3::NEG_Y)
    }
}

impl Locks {
    /// Those of a mesh: its places, the places at its triangles' corners, where each is on its
    /// picture, and which way that runs if known.
    pub fn of(at: &[Vec3], tris: &[[usize; 3]], uv: &[Vec2], upright: Option<bool>) -> Locks {
        let mut up: Vec<u32> = (0..at.len() as u32).collect();
        for t in tris {
            for k in 1..3 {
                let (a, b) = (top(&mut up, t[0] as u32), top(&mut up, t[k] as u32));
                up[a.max(b) as usize] = a.min(b);
            }
        }
        let mut of = std::collections::BTreeMap::<u32, (Vec<u32>, Vec<[usize; 3]>)>::new();
        (0..at.len() as u32).for_each(|i| of.entry(top(&mut up, i)).or_default().0.push(i));
        tris.iter().for_each(|t| of.get_mut(&top(&mut up, t[0] as u32)).unwrap().1.push(*t));
        let all: Vec<_> = of.into_values().filter(|l| !l.1.is_empty()).collect();
        // Where the picture doesn't say, most locks are longer than wide.
        let tall = |l: &[u32]| { let (lo, hi) = l.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(uv[*p as usize]), b.max(uv[*p as usize]))); (hi - lo).y > (hi - lo).x };
        let upright = upright.or_else(|| {
            let share = all.iter().filter(|l| tall(&l.0)).count() as f32 / all.len().max(1) as f32;
            if share > 0.7 { Some(true) } else if share < 0.3 { Some(false) } else { None }
        });
        let (mut down, mut across) = (vec![0.0f32; at.len()], vec![0.0f32; at.len()]);
        let locks = all.into_iter().map(|(places, tris)| {
            let upright = upright.unwrap_or_else(|| tall(&places));
            let on = |p: u32| { let q = uv[p as usize]; if upright { (q.y, q.x) } else { (q.x, q.y) } };
            let (lo, hi) = places.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(on(*p).0), b.max(on(*p).0)));
            let share = |p: u32| (on(p).0 - lo) / (hi - lo).max(1e-6);
            // It grows from its higher end.
            let high = |end: f32| { let of: Vec<f32> = places.iter().filter(|p| (share(**p) - end).abs() < 0.12).map(|p| at[*p as usize].y).collect(); of.iter().sum::<f32>() / of.len().max(1) as f32 };
            let turned = high(1.0) > high(0.0);
            places.iter().for_each(|p| down[*p as usize] = if turned { 1.0 - share(*p) } else { share(*p) });
            let (mut far, mut wide) = (0.0, 1e-6);
            for (a, b) in tris.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]) {
                let ((l, s), (m, t)) = (on(a as u32), on(b as u32));
                if (s - t).abs() > (l - m).abs() {
                    (far, wide) = (far + at[a].distance(at[b]), wide + (s - t).abs());
                }
            }
            let long = Line::of(&places, &down, at).long;
            places.iter().for_each(|p| across[*p as usize] = on(*p).1 * far / wide);
            Lock { places, tris, upright, size: far / wide, long }
        }).collect();
        Locks { down, across, locks }
    }

    /// Where hair laid at `at` goes, and for each place the one whose place it takes: it moves
    /// with the body as that did. Last, what is cut off.
    pub fn trim(&self, at: &[Vec3], how: Trim) -> (Vec<Vec3>, Vec<u32>, Vec<bool>) {
        let mut to = at.to_vec();
        let mut like: Vec<u32> = (0..at.len() as u32).collect();
        let mut gone = vec![false; at.len()];
        if how.length < 0.0 {
            // By how far it is from the head, whichever way it goes: hair may be made as if blown.
            // What lies on the head over the ears is never cut.
            let far = |p: Vec3| if p.y > MIDDLE.y + 0.15 { 0.0 } else { p.distance(MIDDLE) };
            let most = at.iter().map(|p| far(*p)).fold(0.0, f32::max);
            // To the ears. What ends about there already has nothing that hangs to cut.
            let most_left = if most < EARS + 0.1 { f32::MAX } else { most + (EARS - most) * -how.length };
            let cut: Vec<Vec<(usize, Vec3, u32, bool)>> = std::thread::scope(|s| {
                let far = &far;
                // The large ones first go round.
                let all: Vec<_> = (0..8).map(|k| s.spawn(move || self.locks.iter().enumerate().skip(k).step_by(8).map(|(n, l)| {
                    // No two end at quite the same place.
                    self.shorter(l, at, |p| far(p) - (most_left + ((n * 37 % 16) as f32 / 15.0 - 0.6) * 0.22 * (-how.length * 4.0).min(1.0)))
                }).collect::<Vec<_>>())).collect();
                all.into_iter().flat_map(|t| t.join().unwrap()).collect()
            });
            for (p, at, by, off) in cut.into_iter().flatten() {
                (to[p], like[p], gone[p]) = (at, by, off);
            }
        }
        if how.front != 0.0 {
            let skull = Skull::get();
            for p in &mut to {
                let d = *p - MIDDLE;
                let (az, el) = crate::hairdo::round(*p);
                // Beside the face and before it, not what lies on the crown.
                let on = smooth(100.0, 62.0, az.abs()) * smooth(66.0, 34.0, el) * smooth(0.0, 0.3, d.z);
                if on == 0.0 {
                    continue;
                }
                // Under the chin it hangs as it does by the cheek.
                let off = skull.off(p.with_y(p.y.max(CHEEK)));
                const LEAST: f32 = 0.05;
                if off > LEAST {
                    // Out by a share of what it is, but thick hair never by more than 5 cm.
                    let out = 0.7 * how.front * on * (off - LEAST);
                    let far = if how.front < 0.0 { LEAST + (off - LEAST) * (1.0 + 0.88 * how.front * on) } else { off + out / (1.0 + out / 0.5) };
                    *p += (*p - Skull::from(*p)).normalize_or_zero() * (far - off);
                }
            }
        }
        (to, like, gone)
    }

    /// A lock that ends where `past` first is more than 0: where each of its places goes that
    /// moves, the place that was there, and whether it is cut off. All of it stays on the lock's
    /// own surface, and what is over its ends is as it was.
    fn shorter(&self, lock: &Lock, at: &[Vec3], past: impl Fn(Vec3) -> f32) -> Vec<(usize, Vec3, u32, bool)> {
        let line = Line::of(&lock.places, &self.down, at);
        // One that only begins below the cut, over others that are longer, goes with what it lay on.
        if line.at.iter().all(|p| past(*p) > 0.0) {
            return lock.places.iter().map(|p| (*p as usize, at[*p as usize], *p, true)).collect();
        }
        // A cap or a sheet is cut a column at a time, a lock all across.
        let (lo, hi) = lock.places.iter().map(|p| self.across[*p as usize]).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        let columns = if hi - lo > 0.4 * line.long { 12 } else { 1 };
        let column = |x: f32| if columns == 1 { 0.0 } else { (x - lo) / (hi - lo) * (columns - 1) as f32 };
        let left: Vec<f32> = (0..columns).map(|c| {
            let own;
            let line = if columns == 1 { &line } else {
                let of: Vec<u32> = lock.places.iter().copied().filter(|p| (column(self.across[*p as usize]) - c as f32).abs() < 1.0).collect();
                if of.len() < 4 {
                    return 1.0;
                }
                own = Line::of(&of, &self.down, at);
                &own
            };
            let Some(i) = (1..=SPANS).rev().take_while(|i| past(line.at[*i]) > 0.0).last() else { return 1.0 };
            let (a, b) = (past(line.at[i - 1]), past(line.at[i]));
            ((i as f32 - 1.0 + (-a / (b - a).max(1e-4)).clamp(0.0, 1.0)) / SPANS as f32).max(0.35)
        }).collect();
        if left.iter().all(|l| *l >= 1.0) {
            return vec![];
        }
        // It ends in points, each of a strand's hair.
        let wide = hi - lo;
        let points = (wide / 0.26).round().clamp(1.0, 40.0);
        let flat = |p: usize| Vec2::new(self.across[p], self.down[p] * line.long);
        lock.places.iter().filter_map(|p| {
            let p = *p as usize;
            let (s, x) = (self.down[p], self.across[p]);
            let c = column(x);
            let left = { let i = (c as usize).min(columns - 1); let j = (i + 1).min(columns - 1); left[i] + (left[j] - left[i]) * (c - i as f32) };
            if left >= 1.0 || at[p].y > MIDDLE.y + 0.15 {
                return None;
            }
            let n = ((x - lo) / wide.max(1e-6) * points).floor().min(points - 1.0);
            // Some a little shorter than others, and every one finer to its end.
            let ends = left - (crate::hairdo::hash(n as u32 + 7, (line.long * 1e4) as u32) * 0.3 / line.long).min(left * 0.12);
            let fine = (0.75 / line.long).min(ends * 0.5);
            if s <= ends - fine {
                return None;
            }
            let k = s.min(ends);
            let mid = lo + (n + 0.5) / points * wide;
            let to = Vec2::new(mid + (x - mid) * (1.0 - 0.97 * smooth(ends - fine, ends, k)), k * line.long);
            // The nearest of its surface there. It has two sides, one over the other: the same one.
            let about = line.on(k) + Quat::from_rotation_arc(line.way(s), line.way(k)) * (at[p] - line.on(s));
            let mut best = (f32::MAX, at[p], p as u32);
            for t in &lock.tris {
                let [a, b, c] = t.map(flat);
                let (low, high) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
                if to.y < low - 0.12 || to.y > high + 0.12 {
                    continue;
                }
                let (w, off) = nearest(to, [a, b, c]);
                let q = at[t[0]] * w.x + at[t[1]] * w.y + at[t[2]] * w.z;
                let far = off * 6.0 + q.distance(about) * 0.25;
                if far < best.0 {
                    let near = if w.x >= w.y && w.x >= w.z { 0 } else if w.y >= w.z { 1 } else { 2 };
                    best = (far, q, t[near] as u32);
                }
            }
            Some((p, best.1, best.2, s > ends))
        }).collect()
    }

    /// How far round the head from its front the strands at each place are where they come down
    /// off the top of it, in degrees to their left: the same all along a strand, wherever it is
    /// parted.
    fn passes(&self, at: &[Vec3]) -> Vec<f32> {
        let mut to = vec![0.0; at.len()];
        for lock in &self.locks {
            let all = Line::of(&lock.places, &self.down, at);
            let (lo, hi) = lock.places.iter().map(|p| at[*p as usize] - MIDDLE).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            if all.wide || lo.x.max(lo.z) < -0.6 && hi.x.min(hi.z) > 0.6 {
                // A cap over the head, whose strands run back over it.
                lock.places.iter().for_each(|p| {
                    let d = at[*p as usize] - MIDDLE;
                    let over = d.x.atan2(d.y.max(0.05)).to_degrees();
                    let over = over + (180.0 * over.signum() - over) * smooth(0.6, 0.25, d.z);
                    // Where it hangs, down it.
                    let (az, el) = crate::hairdo::round(at[*p as usize]);
                    to[*p as usize] = over + (az - over) * smooth(TOP + 12.0, TOP - 14.0, el);
                });
                continue;
            }
            let round = |line: &Line| {
                // It may grow low, and go up over the top first.
                let i = (0..=SPANS).rev().find(|i| crate::hairdo::round(line.at[*i]).1 >= TOP).map_or(0, |i| (i + 1).min(SPANS));
                crate::hairdo::round(line.at[i]).0
            };
            let middle = round(&all);
            let (lo, hi) = lock.places.iter().map(|p| self.across[*p as usize]).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
            // Strand by strand across a wide one.
            let columns = ((hi - lo) / 0.12).round().clamp(1.0, 12.0) as usize;
            let column = |p: u32| (self.across[p as usize] - lo) / (hi - lo).max(1e-6) * columns as f32;
            let of: Vec<f32> = (0..=columns).map(|c| {
                let near: Vec<u32> = lock.places.iter().copied().filter(|p| (column(*p) - c as f32).abs() <= 1.0).collect();
                if columns == 1 || near.len() < 4 { return middle }
                // The short way round from the lock's middle.
                middle + (round(&Line::of(&near, &self.down, at)) - middle + 540.0).rem_euclid(360.0) - 180.0
            }).collect();
            for p in &lock.places {
                let c = column(*p);
                let i = (c as usize).min(columns - 1);
                to[*p as usize] = of[i] + (of[i + 1] - of[i]) * (c - i as f32);
            }
        }
        to
    }

    /// How much of the grey sides and of the streak each place is in.
    pub fn greying(&self, at: &[Vec3], grey: &Grey) -> Vec<Vec2> {
        let beside = at.iter().map(|p| if grey.temples > 0.0 { grey.beside(*p) } else { 0.0 });
        let streak = if grey.streak > 0.0 { self.passes(at).into_iter().map(|r| grey.streaked(r)).collect() } else { vec![0.0; at.len()] };
        beside.zip(streak).map(Vec2::from).collect()
    }

    /// For each vertex, how far it is across its lock's strands (one is about 1 wide) and along
    /// them.
    pub fn flow(&self, at: &[Vec3], verts: &[usize], uv: &[Vec2]) -> Vec<(f32, f32)> {
        let mut of = vec![usize::MAX; at.len()];
        self.locks.iter().enumerate().for_each(|(n, l)| l.places.iter().for_each(|p| of[*p as usize] = n));
        verts.iter().zip(uv).map(|(v, uv)| {
            let Some(l) = self.locks.get(of[*v]) else { return (0.0, 0.0) };
            (if l.upright { uv.x } else { uv.y } * l.size / STRAND, self.down[*v] * l.long / 0.6)
        }).collect()
    }
}

/// The nearest of a flat triangle to `p`: how much of each corner it is, and how far.
fn nearest(p: Vec2, [a, b, c]: [Vec2; 3]) -> (Vec3, f32) {
    let all = (b - a).perp_dot(c - a);
    if all.abs() > 1e-9 {
        let (u, v) = ((p - a).perp_dot(c - a) / all, (b - a).perp_dot(p - a) / all);
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
            return (Vec3::new(1.0 - u - v, u, v), 0.0);
        }
    }
    let on = |a: Vec2, b: Vec2| ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
    let (x, y, z) = (on(a, b), on(b, c), on(c, a));
    [(Vec3::new(1.0 - x, x, 0.0), a.lerp(b, x)), (Vec3::new(0.0, 1.0 - y, y), b.lerp(c, y)), (Vec3::new(z, 0.0, 1.0 - z), c.lerp(a, z))]
        .map(|(w, q)| (w, q.distance(p))).into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

/// How wide a strand is, in tenths of a metre.
const STRAND: f32 = 0.034;
/// How far from the middle of the skull hair ends that is cut to the ears, and how high the
/// cheeks are, on the packed body.
const EARS: f32 = 1.3;
const CHEEK: f32 = 6.85;
/// How far up from the middle of the skull the top of the head begins, in degrees.
const TOP: f32 = 40.0;

/// The colour of a grey hair.
pub(crate) const GREY: Vec3 = Vec3::new(142.0, 140.0, 137.0);
/// A hair's picture with room beside it for what is greyer in some places than others: locks
/// share a picture, and one that is partly grey has a piece of its own.
#[derive(Default)]
pub(crate) struct Sheet {
    /// How wide it is: the picture itself, first, or twice that.
    wide: usize,
    /// How much of the grey sides and of the streak each vertex is in.
    pub much: Vec<Vec2>,
    /// Where each vertex is on it.
    pub uv: Vec<Vec2>,
    pieces: Vec<Copied>,
    /// How large those are to what they are of.
    scale: f32,
}

/// A part of the picture laid out again: its corner there and here, in pixels, and its size here.
struct Copied {
    from: Vec2,
    to: [usize; 2],
    size: [usize; 2],
}

/// Pixels round what is copied, for it not to run into its neighbours far off.
const ROOM: f32 = 3.0;

/// What hangs together, by its triangles.
fn joined(n: usize, indices: &[u32]) -> impl Iterator<Item = Vec<usize>> {
    let mut up: Vec<u32> = (0..n as u32).collect();
    for t in indices.as_chunks::<3>().0 {
        for k in 1..3 {
            let (a, b) = (top(&mut up, t[0]), top(&mut up, t[k]));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    let mut of = std::collections::BTreeMap::<u32, Vec<usize>>::new();
    (0..n).for_each(|i| of.entry(top(&mut up, i as u32)).or_default().push(i));
    of.into_values()
}

impl Sheet {
    /// Of hair whose strands are drawn one by one.
    pub fn stranded(cut: &crate::groom::Cut, uv: &[Vec2], indices: &[u32], much: Vec<Vec2>, n: usize, few: f32) -> Sheet {
        let (uv, much) = crate::groom::greyer::apart(cut, uv, joined(uv.len(), indices), much, few);
        Sheet { wide: n, much, uv, pieces: vec![], scale: 1.0 }
    }

    /// `own`: every lock has its own place on the picture already.
    pub fn new(uv: &[Vec2], indices: &[u32], much: Vec<Vec2>, n: usize, own: bool) -> Sheet {
        if own {
            return Sheet { wide: n, much, uv: uv.to_vec(), pieces: vec![], scale: 1.0 };
        }
        let on = |i: usize| uv[i].clamp(Vec2::splat(0.001), Vec2::splat(0.999)) * n as f32;
        let mut parts: Vec<(Vec<usize>, Vec2, Vec2)> = joined(uv.len(), indices).filter(|l| l.iter().any(|i| much[*i].max_element() > 0.004)).map(|l| {
            let (lo, hi) = l.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), i| (a.min(on(*i)), b.max(on(*i))));
            (l, lo, hi - lo)
        }).collect();
        // The tallest first, in rows: the first half of the sheet is beside the picture, the rest
        // under it.
        parts.sort_by(|a, b| b.2.y.total_cmp(&a.2.y).then(a.0[0].cmp(&b.0[0])));
        let laid = |scale: f32| {
            let (mut x, mut y, mut high) = (n, 0, 0);
            parts.iter().map(|(_, _, size)| {
                let [w, h] = (*size * scale + 2.0 * ROOM).ceil().to_array().map(|v| v as usize);
                if x + w > 2 * n {
                    (y, high) = (y + high, 0);
                    x = if y < n { n } else { 0 };
                }
                if y < n && y + h > n && x >= n {
                    // It would hang over into the rows under the picture.
                    (x, y, high) = (0, n, 0);
                }
                let at = [x, y];
                (x, high) = (x + w, high.max(h));
                (at[0] + w <= 2 * n && y + h <= 2 * n).then_some((at, [w, h]))
            }).collect::<Option<Vec<_>>>()
        };
        let (scale, laid) = (0..60).map(|k| 0.94f32.powi(k)).find_map(|s| laid(s).map(|l| (s, l))).unwrap_or((0.0, vec![]));
        let wide = 2 * n;
        let mut to: Vec<Vec2> = (0..uv.len()).map(|i| on(i) / wide as f32).collect();
        let mut much = much;
        if laid.is_empty() {
            much.fill(Vec2::ZERO);
        }
        let pieces = parts.iter().zip(&laid).map(|((l, lo, size), (at, room))| {
            // As large as fits its room, a piece may be a little less than a pixel off.
            debug_assert!((*size * scale).cmple(Vec2::new(room[0] as f32, room[1] as f32)).all());
            let corner = Vec2::new(at[0] as f32, at[1] as f32) + ROOM;
            l.iter().for_each(|i| to[*i] = (corner + (on(*i) - *lo) * scale) / wide as f32);
            Copied { from: *lo - ROOM / scale, to: *at, size: *room }
        }).collect();
        Sheet { wide, much, uv: to, pieces, scale }
    }
}

fn top(up: &mut [u32], mut i: u32) -> u32 {
    while up[i as usize] != i {
        up[i as usize] = up[up[i as usize] as usize];
        i = up[i as usize];
    }
    i
}

/// Hair's picture gone grey, in the colour it is to be drawn in: strand by strand, the first ones
/// first. `flow`: across and along its strands at each texel. `room`: how much darker the picture
/// is than it is drawn. `part`: its sheet and triangles, for hair that is greyer in some places.
pub(crate) fn greyed(px: &[u8], n: usize, color: Vec3, room: f32, grey: Grey, flow: &[(f32, f32)], part: Option<(&Sheet, &[u32])>) -> (Vec<u8>, usize) {
    // A strand's own hairs among its neighbours'.
    let turned: Vec<f32> = flow.iter().map(|(a, _)| if a.is_finite() { crate::hairdo::thread(*a * 1.4) * 0.55 + crate::hairdo::thread(*a * 3.7 + 90.0) * 0.45 } else { 0.5 }).collect();
    let sharp = 0.4 - 0.25 * grey.salt;
    let much = |of: f32, when: f32| smooth(when * (1.0 - sharp), when * (1.0 - sharp) + sharp, of);
    // Some hairs before others, but all of it a little: a few white ones alone look like scratches.
    let some = |of: f32, when: f32| of * 0.5 * (1.0 - grey.salt) + much(of, when) * (0.5 + 0.5 * grey.salt);
    let to = (GREY * crate::wear::LIGHTEST * room).max(color);
    let ink = |i: usize, more: Vec2| {
        let t = turned[i];
        let k = 1.0 - (1.0 - some(grey.all, t)) * (1.0 - some(grey.temples * more.x, t)) * (1.0 - grey.streak * much(more.y, t));
        color.lerp(to, k) / 255.0
    };
    let Some((sheet, indices)) = part else {
        let mut out = px.to_vec();
        out.as_chunks_mut::<4>().0.iter_mut().enumerate().for_each(|(i, p)| {
            let c = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) * ink(i, Vec2::ZERO);
            *p = [c.x.min(255.0) as u8, c.y.min(255.0) as u8, c.z.min(255.0) as u8, p[3]];
        });
        return (out, n);
    };
    let wide = sheet.wide;
    // What has a piece of its own is only drawn there.
    let of = |k: usize| crate::paint::spread(&sheet.uv, indices, &sheet.much.iter().map(|m| m[k]).collect::<Vec<_>>(), wide);
    let (beside, streak) = std::thread::scope(|s| { let one = s.spawn(|| of(0)); let two = of(1); (one.join().unwrap(), two) });
    let mut out = [color.x.min(255.0) as u8 / 2, color.y.min(255.0) as u8 / 2, color.z.min(255.0) as u8 / 2, 0].repeat(wide * wide);
    let whole = Copied { from: Vec2::ZERO, to: [0, 0], size: [n, n] };
    let rows = wide.div_ceil(8);
    let (beside, streak, ink) = (&beside, &streak, &ink);
    std::thread::scope(|s| {
        for (part, out) in out.chunks_mut(rows * wide * 4).enumerate() {
            let whole = &whole;
            s.spawn(move || {
                let (first, last) = (part * rows, (part + 1) * rows);
                for (k, piece) in std::iter::once(whole).chain(&sheet.pieces).enumerate() {
                    let each = if k == 0 { 1.0 } else { 1.0 / sheet.scale };
                    for y in piece.to[1].max(first)..(piece.to[1] + piece.size[1]).min(last) {
                        for x in piece.to[0]..piece.to[0] + piece.size[0] {
                            let q = piece.from + (Vec2::new((x - piece.to[0]) as f32, (y - piece.to[1]) as f32) + 0.5) * each - 0.5;
                            let q = q.clamp(Vec2::ZERO, Vec2::splat(n as f32 - 1.0));
                            let (i, j) = (q.x as usize, q.y as usize);
                            let f = q.fract();
                            let more = Vec2::new(beside[y * wide + x], streak[y * wide + x]);
                            // Between the four it is among.
                            let mut sum = [0.0f32; 4];
                            for (dx, dy, w) in [(0, 0, (1.0 - f.x) * (1.0 - f.y)), (1, 0, f.x * (1.0 - f.y)), (0, 1, (1.0 - f.x) * f.y), (1, 1, f.x * f.y)] {
                                if w > 1e-4 {
                                    let at = (j + dy).min(n - 1) * n + (i + dx).min(n - 1);
                                    let c = ink(at, more);
                                    (0..3).for_each(|k| sum[k] += px[at * 4 + k] as f32 * c[k] * w);
                                    sum[3] += px[at * 4 + 3] as f32 * w;
                                }
                            }
                            out[((y - first) * wide + x) * 4..][..4].copy_from_slice(&sum.map(|v| (v + 0.01).min(255.0) as u8));
                        }
                    }
                }
            });
        }
    });
    (out, wide)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings, Wear};

    /// The hair of someone who wears it so: where it is, what is drawn of it, and its picture.
    fn worn(id: &str, with: &[(&str, f32)]) -> (Vec<Vec3>, Vec<u32>, usize) {
        let mut h = Human::new(with.iter().fold(Settings::default(), |s, (id, v)| s.with(id, *v)));
        h.dress(&Wear::default().with("hair", id));
        h.paint();
        let i = 1 + h.slots().position(|s| s == "hair").unwrap();
        let p = &h.model.meshes[0].prims[i];
        assert!(p.positions.iter().chain(p.normals.as_ref().unwrap()).all(|p| p.is_finite()));
        assert!(p.uv0.as_ref().unwrap().len() == p.positions.len() && p.joints.as_ref().unwrap().len() == p.positions.len());
        assert!(p.weights.as_ref().unwrap().iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
        let picture = h.model.materials[i].base_tex.as_ref().unwrap().image.unwrap();
        (p.positions.clone(), p.indices.clone(), h.model.images[picture].as_ref().unwrap().levels[0].0 as usize)
    }

    fn seen(p: &(Vec<Vec3>, Vec<u32>, usize)) -> impl Iterator<Item = Vec3> + '_ {
        p.1.iter().map(|i| p.0[*i as usize])
    }

    const SOME: [&str; 10] = ["culturalibre_hair_17", "long01", "toigo_blunt_bob", "short02", "o4saken_long01", "base_undercut", "base_crop", "base_side_part", "base_bob", "base_waves"];

    #[test]
    fn hair_goes_the_other_way_round() {
        for id in SOME {
            let (one, two) = (worn(id, &[]), worn(id, &[("hair_mirror", 1.0)]));
            assert_eq!((one.0.len(), one.1.len()), (two.0.len(), two.1.len()), "{id}");
            // Lifted off the skin a little, which is not quite as it is on the other side.
            let off = one.0.iter().zip(&two.0).filter(|(a, b)| a.with_x(-a.x).distance(**b) > 0.008).count();
            // The undercut has a few places inside, out of sight, that have no one way out.
            assert!(off * 100 < one.0.len(), "{id}: {off} of {}", one.0.len());
        }
    }

    #[test]
    fn hair_is_cut_shorter_and_shorter() {
        for id in SOME {
            let far = |p: &(Vec<Vec3>, Vec<u32>, usize)| { let c = seen(p).map(|p| p.y).fold(0.0, f32::max) - 0.12; seen(p).map(|p| p.distance(Vec3::new(0.0, c, 0.0))).fold(0.0, f32::max) };
            // The undercut only as separate locks: whole, its picture is in pieces that run no one way.
            let [all, some, short] = [0.0, -0.5, -1.0].map(|l| worn(id, &[("hair_length", l), ("lock_separation", 0.5)]));
            // Hair that ends there and is grown is shorter on top: there is less of it.
            let much = |p: &(Vec<Vec3>, Vec<u32>, usize)| p.1.as_chunks::<3>().0.iter().map(|t| { let [a, b, c] = t.map(|i| p.0[i as usize]); (b - a).cross(c - a).length() }).sum::<f32>();
            let grown = matches!(id, "base_crop" | "base_side_part");
            let [x, y, z] = [&all, &some, &short].map(|p| if grown { much(p) } else { far(p) });
            assert!(z < y + 1e-3 && y < x + 1e-3, "{id}: {x} {y} {z}");
            // What ends at the ears already stays as it is.
            assert!(if grown { much(&short) < much(&all) * 0.95 } else if id == "short02" { short.0.iter().zip(&all.0).all(|(a, b)| a.distance(*b) < 1e-4) } else { far(&short) < far(&all) - 0.01 }, "{id}");
            // There is still hair on the head.
            assert!(short.1.len() > all.1.len() / 6, "{id}: {} of {}", short.1.len(), all.1.len());
        }
        // Nothing is left hanging in the air: this one has a lock that begins at the shoulders.
        let short = worn(SOME[0], &[("hair_length", -0.7)]);
        let low = |p: &(Vec<Vec3>, Vec<u32>, usize)| { let top = seen(p).map(|p| p.y).fold(0.0, f32::max); top - seen(p).map(|p| p.y).fold(f32::MAX, f32::min) };
        assert!(low(&short) < 0.3, "{}", low(&short));
        // And back it is as it was.
        let mut h = Human::new(Settings::default().with("hair_length", -0.7));
        h.dress(&Wear::default().with("hair", SOME[0]));
        h.set(Settings::default());
        let i = 1 + h.slots().position(|s| s == "hair").unwrap();
        let (was, now) = (worn(SOME[0], &[]), &h.model.meshes[0].prims[i]);
        assert_eq!(was.1, now.indices);
        assert!(was.0.iter().zip(&now.positions).all(|(a, b)| a.distance(*b) < 1e-4));
    }

    #[test]
    fn the_front_comes_to_the_face() {
        let front = |v: f32| seen(&worn(SOME[0], &[("hair_front", v)])).map(|p| p.z).fold(0.0, f32::max);
        assert!(front(-1.0) < front(0.0) - 0.02 && front(1.0) > front(0.0) + 0.01, "{} {} {}", front(-1.0), front(0.0), front(1.0));
    }

    /// Grey is in the picture, and a streak has copies of it; only some of the hair is on those.
    #[test]
    fn hair_goes_grey() {
        for id in SOME {
            let plain = worn(id, &[]);
            assert_eq!(worn(id, &[("hair_grey", 0.5)]).2, plain.2);
            for part in ["grey_streak", "grey_temples"] {
                let some = worn(id, &[(part, 1.0)]);
                let twice = if id.starts_with("base_") { 1 } else { 2 };
                assert_eq!((some.2, some.1.len()), (plain.2 * twice, plain.1.len()), "{id}");
            }
        }
        let px = [128u8, 128, 128, 255].repeat(64);
        let flow = vec![(0.3, 0.0); 64];
        let of = |all: f32| greyed(&px, 8, Vec3::new(80.0, 50.0, 30.0), 1.0, Grey { all, ..Default::default() }, &flow, None);
        let (none, grey) = (of(0.0), of(1.0));
        assert_eq!(none.0[..4], [40, 25, 15, 255]);
        assert!(grey.0[0] > 80 && grey.0[0].abs_diff(grey.0[2]) < 8);
    }

    /// Where the grey is on someone's head: how much lighter each place is than without it, and
    /// where that is.
    fn grey(id: &str, with: &[(&str, f32)], part: (&str, f32)) -> Vec<(Vec3, f32)> {
        let of = |s: Settings| {
            let mut h = Human::new(s);
            h.dress(&Wear::default().with("hair", id));
            h.paint();
            let i = 1 + h.slots().position(|s| s == "hair").unwrap();
            let p = &h.model.meshes[0].prims[i];
            let m = &h.model.materials[i];
            let (n, _, px) = h.model.images[m.base_tex.as_ref().unwrap().image.unwrap()].as_ref().unwrap().levels[0].clone();
            let uv = p.uv0.as_ref().unwrap();
            p.indices.as_chunks::<3>().0.iter().map(|t| {
                let q = t.iter().map(|i| uv[*i as usize]).sum::<Vec2>() / 3.0 * n as f32;
                let at = (q.y as usize).min(n as usize - 1) * n as usize + (q.x as usize).min(n as usize - 1);
                (t.iter().map(|i| p.positions[*i as usize]).sum::<Vec3>() / 3.0, (px[at * 4 + 2] as f32 / 255.0).powf(2.2))
            }).collect::<Vec<_>>()
        };
        let s = with.iter().fold(Settings::default(), |s, (id, v)| s.with(id, *v));
        // Both with a little grey, which is then drawn the same way.
        let (was, now) = (of(s.with("hair_grey", 0.001)), of(s.with("hair_grey", 0.001).with(part.0, part.1)));
        was.into_iter().zip(now).map(|(a, b)| (a.0, (b.1 - a.1).max(0.0))).collect()
    }

    /// A streak is on the side it is asked for, whichever way round the hair is.
    #[test]
    fn a_streak_is_on_its_side() {
        for id in SOME {
            for mirror in [0.0, 1.0] {
                for side in [-0.6, 0.6] {
                    let of = grey(id, &[("hair_mirror", mirror), ("grey_streak_side", side), ("lock_separation", 0.5)], ("grey_streak", 1.0));
                    let all = of.iter().map(|p| p.1).sum::<f32>();
                    let there = of.iter().filter(|p| p.0.x * side > 0.0).map(|p| p.1).sum::<f32>();
                    // An undercut's hair is nearly all on one side.
                    // Hair that is grown has it from the root, which may be across the parting.
                    let least = if id == "base_undercut" { 0.2 } else if crate::grown::is_grown(id) { 0.65 } else { 0.8 };
                    assert!(all > 0.0 && there > least * all, "{id} mirrored {mirror}, at {side}: {there} there of {all}");
                }
            }
        }
    }

    /// Grey temples leave the top as it was.
    #[test]
    fn temples_are_grey_at_the_sides() {
        // Of strands too, which share their places on the picture.
        for (id, real) in [("short02", 0.0), ("culturalibre_hair_17", 0.0), ("base_crop", 0.0), ("base_bob", 0.0), ("base_waves", 0.0), ("base_crop", 1.0), ("base_bob", 1.0)] {
            let of = grey(id, &[("cut_real", real), ("cut_detail", 0.5)], ("grey_temples", 1.0));
            let top = of.iter().map(|p| p.0.y).fold(0.0, f32::max);
            let mean = |on: &dyn Fn(Vec3) -> bool| { let l: Vec<f32> = of.iter().filter(|p| on(p.0)).map(|p| p.1).collect(); l.iter().sum::<f32>() / l.len().max(1) as f32 };
            let (sides, up) = (mean(&|p| p.y < top - 0.09 && p.y > top - 0.16 && p.x.abs() > 0.06 && p.z > -0.02), mean(&|p| p.y > top - 0.03));
            // (A strand is as grey at its root, up by the parting, as further down.)
            assert!(sides > 0.02 && sides > if real > 0.0 { 3.0 } else { 5.0 } * up, "{id} ({real}): {sides} at the sides, {up} on top");
        }
    }

    /// Clothes are not cut again for another face, and are what they would be if they were.
    #[test]
    fn a_new_face_leaves_the_clothes_as_new() {
        let wear: Wear = serde_json::from_str(r#"{"hair":{"id":"long01"},"top":{"id":"base_top","folds":0},"bottom":{"id":"base_bottom","folds":0},"outer":{"id":"base_hoodie","folds":0},"shoes":{"id":"base_boots"}}"#).unwrap();
        let to = Settings::default().with("eye_size", 1.0).with("nose_length", 1.0).with("hair_up", 0.4).with("skull_width", 1.0);
        let (mut one, mut two) = (Human::new(Settings::default()), Human::new(to));
        one.dress(&wear);
        one.set(to);
        two.dress(&wear);
        for (a, b) in one.model.meshes[0].prims.iter().zip(&two.model.meshes[0].prims) {
            assert_eq!(a.indices.len(), b.indices.len());
            assert!(a.positions.iter().zip(&b.positions).all(|(a, b)| a.distance(*b) < 1e-4));
        }
    }
}
