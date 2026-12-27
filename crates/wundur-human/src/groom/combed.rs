//! Locks laid by hand as loose hair: every strip of a lock goes from the scalp to its end along it,
//! beside the others and not through them, and they gather into a few points at their ends.

use wundur_render::glam::{Vec2, Vec3};

use super::*;
use crate::locks::{Laid, ROUND as RING};

/// How many places along a strip there are to choose from.
const SO: usize = 48;

/// A lock, evened out: its middle and how thick it is at each place along it.
struct Core {
    rings: Vec<[Vec3; RING]>,
    mid: Vec<Vec3>,
    half: Vec<f32>,
}

fn mix4(a: [Vec3; 4], f: f32) -> Vec3 {
    let [p, q, r, s] = a;
    (q * 2.0 + (r - p) * f + (p * 2.0 - q * 5.0 + r * 4.0 - s) * f * f + (q * 3.0 - p - r * 3.0 + s) * f * f * f) * 0.5
}

impl Core {
    fn new(l: &Laid) -> Core {
        let mut rings = l.rings.clone();
        let last = rings.len() - 1;
        // As it was laid but for its lumps.
        for _ in 0..3 {
            let was = rings.clone();
            (1..last).for_each(|n| rings[n] = std::array::from_fn(|k| (was[n - 1][k] + was[n][k] * 2.0 + was[n + 1][k]) * 0.25));
        }
        let mid: Vec<Vec3> = rings.iter().map(|r| r.iter().sum::<Vec3>() / RING as f32).collect();
        let half = rings.iter().zip(&mid).map(|(r, c)| r.iter().map(|p| p.distance(*c)).sum::<f32>() / RING as f32).collect();
        Core { rings, mid, half }
    }

    fn last(&self) -> usize {
        self.mid.len() - 1
    }

    /// The middle and the thickness `u` places along it.
    fn on(&self, u: f32) -> (Vec3, f32) {
        let last = self.last();
        let i = (u.max(0.0) as usize).min(last - 1);
        let f = u - i as f32;
        let at = |k: isize| self.mid[(i as isize + k).clamp(0, last as isize) as usize];
        (mix4([at(-1), at(0), at(1), at(2)], f), self.half[i] + (self.half[i + 1] - self.half[i]) * f)
    }

    /// The outside of it there, that far round it.
    fn skin(&self, u: f32, turn: f32) -> Vec3 {
        let last = self.last();
        let i = (u.max(0.0) as usize).min(last - 1);
        let f = u - i as f32;
        let x = turn.rem_euclid(1.0) * RING as f32;
        let (k, g) = (x as usize, x.fract());
        let round = |n: isize| {
            let r = &self.rings[(i as isize + n).clamp(0, last as isize) as usize];
            mix4([r[(k + RING - 1) % RING], r[k % RING], r[(k + 1) % RING], r[(k + 2) % RING]], g)
        };
        mix4([round(-1), round(0), round(1), round(2)], f)
    }

    fn nearest(&self, p: Vec3) -> (Vec3, f32, f32) {
        let (n, d) = self.mid.iter().enumerate().map(|(n, c)| (n, c.distance_squared(p))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        (self.mid[n], self.half[n], d.sqrt())
    }
}

/// Which of a line's places it needs so that it turns no more than that (radians) at any of them.
/// (To its side, `sides`, a turn shows more. `from`: how far to the next one it is at the start, so
/// that strips beside each other don't all turn at the same places.)
fn by_turn(p: &[Vec3], sides: &[Vec3], most: f32, from: f32) -> Vec<usize> {
    let last = p.len() - 1;
    let turn = |i: usize| {
        let (a, b) = ((p[i] - p[i - 1]).normalize_or_zero(), (p[i + 1] - p[i]).normalize_or_zero());
        a.angle_between(b) + 0.8 * (b - a).dot(sides[i]).abs()
    };
    let all: f32 = (1..last).map(turn).filter(|a| a.is_finite()).sum();
    // The same share at each, and never too far between.
    let (each, far) = (all / (all / most).ceil().max(1.0), last / 5);
    let (mut kept, mut had) = (vec![0], each * from);
    for i in 1..last {
        let a = turn(i);
        had += if a.is_finite() { a } else { 0.0 };
        if had >= each || i - kept[kept.len() - 1] >= far {
            kept.push(i);
            had = 0.0;
        }
    }
    kept.push(last);
    kept
}

/// One of the points a lock's ends gather into.
#[derive(Clone, Copy)]
struct Point {
    turn: f32,
    long: f32,
    aside: f32,
    off: f32,
    lot: f32,
}

/// Of the strips' places on the picture, so many are close hair; the rest are fewer hairs with room
/// between them.
const CLOSE: usize = 3;

/// Where tress `k` is on the picture: each has a broad strip's whole place.
fn at_tress(k: usize, over: f32, t: f32) -> Vec2 {
    Vec2::new((k * WIDE) as f32 + 2.0 + over * (WIDE as f32 - 4.0), 2.0 + t * (TALL as f32 - 4.0)) / N as f32
}

impl Cut {
    /// Whether its locks, laid by hand, are of loose strands.
    pub(super) fn is_combed(&self) -> bool {
        self.fine > 0.0 && self.toned < 0.6 && self.laid.as_ref().is_some_and(|l| !l.1.smooth)
    }

    /// Hairs that go together, for one strip: none begins or ends where the next does.
    pub(super) fn draw_tress(&self, k: usize) -> Vec<[f32; 4]> {
        let mut on = Sheet::new(WIDE, TALL);
        on.fine = true;
        let (close, mid) = (k < CLOSE, WIDE as f32 * 0.5);
        let n = if close { 96 } else { 30 + 8 * (k % 3) };
        for j in 0..n as u32 {
            let of = |s: u32| hash(j + 1000 * k as u32, 930 + s);
            let x = ((j as f32 + of(0)) / n as f32 * 2.0 - 1.0) * 0.93;
            let end = 1.0 - (0.04 + 0.2 * x * x) * of(1) - 0.3 * of(2).powi(4);
            let begin = 0.07 * of(3) + 0.03 * x * x * of(12);
            let (turn, sway) = (6.3 * of(4), 0.015 + 0.05 * of(5) * of(5));
            let line: Vec<Vec2> = (0..36).map(|i| {
                let t = begin + (end - begin) * i as f32 / 35.0;
                let x = x * (1.0 - 0.4 * smooth(0.4, 1.0, t)) + sway * ((t * (3.0 + 4.0 * of(6)) + turn).sin() - 0.5 * turn.sin());
                Vec2::new(mid + x.clamp(-0.96, 0.96) * mid, t * TALL as f32)
            }).collect();
            // A few of them catch more light than the rest.
            let light = 0.46 + 0.56 * of(8) + 0.34 * f32::from(of(10) > 0.92) + self.bleached(j + 1000 * k as u32);
            on.stroke(&line, (0.8 + 0.75 * of(7)) * self.width(), light, of(9), 0.8, self.warm(j + 1000 * k as u32, 0.0));
        }
        on.done()
    }

    pub(super) fn combed(&self, shape: &crate::hairdo::Shape, all: &[Laid], s: &mut Strips) {
        let cores: Vec<Core> = all.iter().map(Core::new).collect();
        let skin = crate::hairdo::skin();
        // The scalp is painted dark under them. A cap lies over it only where hair always grows: by
        // what is shaved its edge would show.
        let there = crate::hairdo::Shape { strands: true, mirror: false, ..*shape };
        let grows: Vec<bool> = s.made.at.iter().map(|p| matches!(crate::hairdo::scalp(*p, f32::MAX, there), crate::hairdo::Scalp::Covered(_, deep) if deep > 0.9)).collect();
        s.made.indices = s.made.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| grows[s.made.verts[*i as usize]])).flatten().copied().collect();
        let from = s.made.at.len();
        let mut told: Vec<Vec3> = vec![];
        // Which begin among others rather than at the edge of the hair: those come up from under them.
        let among: Vec<bool> = cores.iter().enumerate().map(|(i, c)| {
            let p = c.mid[0] - (c.mid[4] - c.mid[0]).normalize_or(Vec3::NEG_Y) * 0.5;
            cores.iter().enumerate().any(|(j, o)| { let (_, h, d) = o.nearest(p); j != i && d <= h.max(0.15) })
        }).collect();
        let low = |i: usize| round(*cores[i].mid.iter().rev().find(|q| q.y > MIDDLE.y - 2.0).unwrap_or(&cores[i].mid[0])).0;
        let lows: Vec<f32> = (0..all.len()).map(low).collect();
        // How much of the light the locks over a place and beside it leave.
        let shade = |i: usize, p: Vec3| {
            let o = grown::out(p);
            cores.iter().enumerate().filter(|c| c.0 != i).map(|(_, c)| {
                let (m, half, d) = c.nearest(p);
                let over = ((m - p).dot(o) / half.max(0.05)).clamp(-0.6, 1.0) * 0.5 + 0.5;
                1.0 - (0.15 + 0.45 * over) * smooth(1.6, 0.7, d / half.max(0.04))
            }).product::<f32>().max(0.12)
        };
        // Where two locks meet, the one that is further out there goes over the other, which gives way.
        let apart = |i: usize, c: Vec3, half: f32, q: Vec3| {
            let o = grown::out(c);
            let mut by = 0.0f32;
            for (_, other) in cores.iter().enumerate().filter(|x| x.0 != i) {
                let (m, h, d) = other.nearest(q);
                let room = h * 0.96;
                if d < room {
                    let above = ((c - m).dot(o) / (0.35 * (half + h)).max(0.02)).clamp(-1.0, 1.0);
                    // Straight out from where it is to the outside of the other.
                    let along = (q - m).dot(o);
                    let rest = (room * room - (d * d - along * along).max(0.0)).max(0.0).sqrt();
                    by += if above > 0.0 { (rest - along) * above } else { (rest + along) * above * 0.5 };
                }
            }
            o * by.clamp(-0.22, 0.3)
        };
        // Dark inside each, so that nothing shows through it: well under its strips from end to end.
        for (i, l) in all.iter().enumerate() {
            let core = &cores[i];
            let first = s.made.at.len();
            let cell = TUFTS + i % (CELLS - TUFTS);
            let begins = if among[i] { 6.0 } else { 2.5 };
            let rows = fewest(&core.mid, 0.02);
            let round_it = [0usize, 2, 4, 6, 8, 11, RING];
            for &n in &rows {
                let t = n as f32 / core.last() as f32;
                // From a little way up it, out of sight, to short of its ends.
                let u = begins + n as f32 * (0.86 - begins / core.last() as f32);
                let (c, half) = core.on(u);
                let small = 0.66 * smooth(-0.02, 0.2, t) * (1.0 - 0.8 * smooth(0.7, 1.0, t));
                for &k in &round_it {
                    let p = core.skin(u, k as f32 / RING as f32);
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(c.lerp(p, small) - grown::out(c) * half * 0.2);
                    s.made.uv.push(at_cell(cell, 0.5 - 0.42 * (k as f32 / RING as f32 * std::f32::consts::TAU).cos(), 0.03 + 0.74 * t));
                    s.comes.push(lows[i]);
                    told.push(Vec3::new(t, if l.under { 0.05 } else { 0.09 }, 0.4));
                    s.open.push(0.3);
                }
            }
            let wide = round_it.len();
            for r in 0..rows.len() - 1 {
                for c in 0..wide - 1 {
                    let [a, b, d, e] = [(r, c), (r, c + 1), (r + 1, c), (r + 1, c + 1)].map(|(r, c)| (first + r * wide + c) as u32);
                    s.made.indices.extend([a, d, b, d, e, b]);
                }
            }
        }
        s.bodies = from..s.made.at.len();
        // The points each lock ends in.
        let points: Vec<Vec<Point>> = cores.iter().enumerate().map(|(i, c)| {
            let thick = c.half.iter().copied().fold(0.0, f32::max);
            let n = (2.0 + thick * 9.0).round().clamp(2.0, 5.0) as usize;
            (0..n).map(|j| {
                let of = |s: u32| hash((i * 8 + j) as u32 + 50_000, s);
                let x = (j as f32 + 0.5 + 0.5 * (of(1) - 0.5)) / n as f32;
                Point { turn: x * 0.5, long: 1.0 - (0.06 + 0.14 * self.uneven) * of(2), aside: (x * 2.0 - 1.0) * (0.05 + 0.07 * of(3)) + 0.05 * (of(4) - 0.5), off: 0.07 * (of(5) - 0.3), lot: of(6) }
            }).collect()
        }).collect();
        let mut lay = |i: usize, k: u32, turn: f32, layer: usize, wide: f32, s: &mut Strips| {
            let (core, l) = (&cores[i], &all[i]);
            let last = core.last() as f32;
            let of = |s: u32| hash(k + 90_000, s);
            let single = layer == 3;
            let near = points[i].iter().min_by(|a, b| (a.turn - turn).abs().total_cmp(&(b.turn - turn).abs())).unwrap();
            let end = near.long * (1.0 - (if layer == 0 { 0.03 } else { 0.10 }) * of(1) - 0.16 * of(2).powi(4)) + if single { 0.04 } else { 0.0 };
            let (lies, bulge) = [(0.004 + 0.012 * of(3), 0.0), (0.016 + 0.02 * of(3), 0.012), (0.03 + 0.025 * of(3), 0.03), (0.03 + 0.03 * of(3), 0.02 + 0.10 * of(4).powi(4))][layer];
            // They wave together, each hardly its own way.
            let (turned, own) = (6.3 * hash(i as u32, 51_000), 6.3 * of(5));
            let much = [0.35, 0.6, 1.0, 1.5][layer];
            let before = 0.02 + 0.17 * of(6) * of(7);
            let comes_up = 3.0 + 3.5 * of(8);
            // A single one starts among the rest, and what comes up from under them does so here and there.
            let start = if single { 0.1 } else if among[i] { (if layer == 0 { 0.10 } else { 0.18 }) * of(14) } else { 0.0 };
            let under = |u: f32| f32::from(among[i]) * (1.0 - smooth(0.0, 5.0 + 6.0 * of(13), u - start * last));
            let way = (core.mid[3] - core.mid[0]).normalize_or(Vec3::NEG_Y);
            let mut line = Vec::with_capacity(SO);
            let mut sides = Vec::with_capacity(SO);
            for n in 0..SO {
                let t = start + n as f32 / (SO - 1) as f32 * (end - start);
                let u = t * last;
                let (c, half) = core.on(u);
                let gathers = 0.7 * smooth(0.45, 1.0, t);
                let a = turn + (near.turn - turn) * gathers;
                let p = core.skin(u, a);
                let o = (p - c).normalize_or(grown::out(c));
                let o = (o + grown::out(c) * 0.35).normalize_or(o);
                let along = (core.on((u + 0.6).min(last)).0 - core.on((u - 0.6).max(0.0)).0).normalize_or(Vec3::NEG_Y);
                let side = along.cross(o).normalize_or(Vec3::X);
                let loose = smooth(0.5, 1.0, t);
                let sways = smooth(0.05, 0.5, t) * ((t * 7.0 + turned + turn * 2.0).sin() * 0.022 + (t * 11.0 + own).sin() * 0.011 * much);
                let mut q = p + o * (lies + bulge * (t * std::f32::consts::PI).sin()) + side * (sways + near.aside * loose + (of(9) - 0.5) * 0.05 * much * loose) + grown::out(c) * near.off * loose;
                q += apart(i, c, half, q) * smooth(0.5, 5.0, u);
                // Out of the scalp, a little before where the lock itself does, and up onto it.
                if !among[i] && u < comes_up + 2.0 {
                    let back = q - way * before * (1.0 - smooth(0.0, 3.0, u));
                    let low = skin.nearest(back * 0.1).map_or(back, |(_, n, off)| back + n * (0.012 - off * 10.0).min(0.6));
                    q = low.lerp(back, smooth(0.3, comes_up, u));
                }
                line.push(q);
                sides.push(side);
            }
            // From among others it comes up slowly, straight back under them the way it goes further on.
            if among[i] {
                let m = ((5.0 + 5.0 * of(13)) / (last * (end - start)) * (SO - 1) as f32).round().clamp(3.0, SO as f32 / 2.0) as usize;
                let out = grown::out(line[m]);
                let way = flat((core.on(11.0).0 - core.on(7.0).0).normalize_or(Vec3::NEG_Y), out).normalize_or(Vec3::NEG_Y);
                let (far, deep) = (0.25 + 0.3 * of(6), (Skull::get().off(line[m]) - 0.03).clamp(0.05, 0.5));
                for n in 0..m {
                    let x = 1.0 - n as f32 / m as f32;
                    let q = line[m] - way * far * x - out * deep * x * x;
                    line[n] = skin.nearest(q * 0.1).map_or(q, |(_, n, off)| q + n * (0.02 - off * 10.0).max(0.0));
                    sides[n] = sides[m];
                }
            }
            for _ in 0..if among[i] { 8 } else { 4 } {
                let was = line.clone();
                (1..SO - 1).for_each(|n| line[n] = (was[n - 1] + was[n] * 2.0 + was[n + 1]) * 0.25);
            }
            let kept = by_turn(&line, &sides, [0.17, 0.14, 0.13, 0.17][layer], of(15));
            let first = s.made.at.len() as u32;
            let (cell, flip) = ((of(10) * 64.0) as usize, of(11) < 0.5);
            let lot = 0.34 + 0.24 * hash(i as u32, 897) + 0.24 * near.lot + 0.18 * of(12);
            for &n in &kept {
                let x = n as f32 / (SO - 1) as f32;
                let t = start + x * (end - start);
                let (c, half) = core.on(t * last);
                let along = (line[(n + 1).min(SO - 1)] - line[n.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let o = (line[n] - c).normalize_or(grown::out(c));
                let side = (sides[n] - along * sides[n].dot(along)).normalize_or(Vec3::X);
                let w = if single { fine::THIN } else { wide * (0.55 + 0.45 * smooth(0.0, 0.25, t)) * (0.45 + 0.55 * (half / core.half.iter().copied().fold(0.01, f32::max))).min(1.0) * (1.0 - 0.6 * smooth(0.6, 1.0, x)) * (1.0 - 0.96 * under(t * last)) };
                let a = (turn + (near.turn - turn) * 0.7 * smooth(0.45, 1.0, t)) * std::f32::consts::TAU;
                // Light on its middle, less down its sides and in under it, and by the roots.
                let ridge = 0.3 + 0.7 * smooth(-0.1, 0.8, a.sin());
                let between = 1.0 - 0.25 * smooth(0.2, 1.0, (turn - near.turn).abs() * points[i].len() as f32 * 2.0) * smooth(0.2, 0.7, t);
                let light = shade(i, line[n]) * ridge * between * [0.78, 1.0, 1.12, 0.65][layer] * (0.55 + 0.45 * smooth(0.0, 0.14, t)) * (1.0 - 0.75 * under(t * last)) * if l.under { 0.45 } else { 1.0 };
                for e in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(line[n] + side * e * w - o * (w * w / (2.0 * half.max(0.08))).min(w * 0.3));
                    let over = if flip { 0.5 - e * 0.5 } else { 0.5 + e * 0.5 };
                    s.made.uv.push(if single { fine::at_one(cell % 32, over, x) } else { at_tress(if layer < 2 { cell % CLOSE } else { CLOSE + cell % (DENSE - CLOSE) }, over, x) });
                    s.comes.push(lows[i]);
                    told.push(Vec3::new(t, light, lot));
                    s.open.push((light * (0.9 + 0.5 * (-((t - l.light) / 0.16).powi(2)).exp())).clamp(0.2, 1.2));
                }
            }
            s.ladder(first, kept.len());
            s.runs.last_mut().unwrap().single = single;
        };
        // First enough to cover each, side by side; then by turns more over them, finer.
        let most = self.budget() * 2;
        let mut k = 0u32;
        let round_of = |i: usize| cores[i].half.iter().copied().fold(0.0, f32::max) * std::f32::consts::PI;
        for (i, l) in all.iter().enumerate() {
            let n = ((round_of(i) / 0.085).ceil().clamp(5.0, 15.0) * if l.under { 0.5 } else { 1.0 }).ceil() as usize;
            for j in 0..n {
                k += 1;
                let turn = -0.03 + 0.56 * (j as f32 + 0.5 + 0.4 * (hash(k, 52_000) - 0.5)) / n as f32;
                lay(i, k, turn, 0, (round_of(i) / n as f32 * 1.1).max(0.04), s);
            }
        }
        // The thicker and longer a lock, the more of them are on it.
        let seen: Vec<usize> = (0..all.len()).filter(|i| !all[*i].under).collect();
        let share: Vec<f32> = seen.iter().map(|i| round_of(*i).powf(0.8)).collect();
        let total: f32 = share.iter().sum();
        let mut had = vec![0.0f32; seen.len()];
        let mut laid = 0u32;
        while !seen.is_empty() && s.made.indices.len() / 3 < most {
            // The one that is furthest behind its share.
            let j = (0..seen.len()).min_by(|a, b| (had[*a] / share[*a]).total_cmp(&(had[*b] / share[*b]))).unwrap();
            had[j] += total;
            laid += 1;
            k += 1;
            let i = seen[j];
            let single = self.has_ones() && hash(k, 52_001) < 0.3 * self.strays;
            // Evenly over it whatever number there will be.
            let turn = ((had[j] / total) * 0.618_034 + hash(i as u32, 52_002)).fract() * 0.5;
            let layer = if single { 3 } else if laid.is_multiple_of(5) { 2 } else { 1 };
            let wide = 0.045 + 0.03 * hash(k, 52_003);
            lay(i, k, turn, layer, if layer == 2 { wide * 0.9 } else { wide }, s);
        }
        s.laid = (from, told);
    }
}
