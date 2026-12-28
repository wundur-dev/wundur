//! What makes hair look like many hairs, over the few broad strips: single ones that go their own
//! way along its outline, its parting and its ends.

use std::collections::HashMap;

use wundur_render::glam::{Vec2, Vec3};

use super::*;

/// One hair by itself is this wide on the picture, with room round it, and so tall. They are in the
/// corners round the cap, where it shows nothing.
pub(super) const ONE: usize = 16;
pub(super) const LONG: usize = 128;
pub(super) const EACH: usize = LONG / ONE;
/// A curl is bent in so many places.
const CURLY: usize = 72;
/// Half as wide as a strip of a single hair is, of which the hair takes about a third.
pub(super) const THIN: f32 = 0.0085;

/// Where it is on the picture: `k` below [`EACH`] times 4.
pub(super) fn at_one(k: usize, over: f32, t: f32) -> Vec2 {
    let (x, y) = corner(k);
    Vec2::new(x as f32 + 0.5 + over * (ONE as f32 - 1.0), (TALL + y) as f32 + 1.0 + t * (LONG as f32 - 2.0)) / N as f32
}

pub(super) fn corner(k: usize) -> (usize, usize) {
    let (far, c) = (CAP - LONG, k / EACH);
    ((c % 2) * far + k % EACH * ONE, (c / 2) * far)
}

/// Which single hair a pixel of the picture is of.
pub(super) fn single(i: usize) -> Option<usize> {
    let far = CAP - LONG;
    let (x, y) = (i % N, (i / N).checked_sub(TALL)?);
    let (c, r) = (usize::from(x >= far), usize::from(y >= far));
    let (x, y) = (x - c * far, y - r * far);
    (x < LONG && y < LONG).then(|| (r * 2 + c) * EACH + x / ONE)
}

/// Wisps on the picture: so many to one of its broad strips' places, of which they take the last few.
const TO_ONE: usize = 3;
pub(super) const WISP: usize = WIDE / TO_ONE;
pub(super) const WISPS: usize = (DENSE - FINE_FROM) * TO_ONE;
/// Of those, so many are close; the rest are few hairs with room between them.
pub(super) const CLOSE: usize = 5;

pub(super) fn at_wisp(k: usize, over: f32, t: f32) -> Vec2 {
    let x = FINE_FROM * WIDE + k / TO_ONE * WIDE + k % TO_ONE * WISP;
    Vec2::new(x as f32 + 1.0 + over * (WISP as f32 - 2.0), 2.0 + t * (TALL as f32 - 4.0)) / N as f32
}

/// A single hair of the outside of it.
struct Stray {
    at: Vec<Vec3>,
    k: u32,
    half: f32,
}

impl Cut {
    /// Whether its picture has single hairs on it.
    pub(super) fn has_ones(&self) -> bool {
        (self.strays > 0.0 || self.fine > 0.0) && !self.puffs
    }

    /// Those on their picture (`cap`: the cap's part of it).
    pub(super) fn draw_ones(&self, cap: &mut [[f32; 4]]) {
        for k in 0..EACH * 4 {
            let of = |s: u32| hash(k as u32, 870 + s);
            let mut on = Sheet::new(ONE, LONG);
            let lean = (of(0) - 0.5) * 3.0;
            let line: Vec<Vec2> = (0..12).map(|i| { let t = i as f32 / 11.0; Vec2::new(ONE as f32 * 0.5 + lean * (t * 3.0 + of(1) * 6.0).sin(), t * (LONG as f32 + 4.0) - 2.0) }).collect();
            on.stroke(&line, 2.1 + 0.7 * of(2), 0.9 + 0.3 * of(3), 0.9, 0.55, self.warm(k as u32 + 7000, 0.0));
            let px = on.done();
            let (x, y) = corner(k);
            (0..LONG).for_each(|r| cap[(y + r) * CAP + x..][..ONE].copy_from_slice(&px[r * ONE..][..ONE]));
        }
    }

    /// About how many triangles it may take.
    pub(super) fn budget(&self) -> usize {
        // (What is bent all along takes more of them.)
        ((3000.0 + 1000.0 * self.fine + 26_000.0 * self.fine * self.fine) * (1.0 + 0.5 * smooth(0.1, 0.4, self.curl))) as usize
    }

    /// How many broad strips are on the picture.
    pub(super) fn dense(&self) -> usize {
        if self.fine > 0.0 { FINE_FROM } else { DENSE }
    }

    /// Three wisps beside each other, where a broad strip was: each a few hairs that go together, ending
    /// where they like.
    pub(super) fn draw_wisps(&self, cell: usize) -> Vec<[f32; 4]> {
        let mut all = vec![[0.75, 0.0, 0.0, 0.0]; WIDE * TALL];
        for w in 0..TO_ONE {
            let k = (cell - FINE_FROM) * TO_ONE + w;
            let close = k < CLOSE;
            let mut on = Sheet::new(WISP, TALL);
            on.fine = true;
            let (n, mid) = (if close { 56 } else { 16 + 6 * (k % 4) }, WISP as f32 * 0.5);
            for j in 0..n as u32 {
                let of = |s: u32| hash(j + 1000 * k as u32, 880 + s);
                let x = ((j as f32 + of(0)) / n as f32 * 2.0 - 1.0) * if close { 0.92 } else { 0.86 };
                // The outer ones end first.
                let end = 1.0 - (0.06 + 0.2 * x * x) * of(1) - 0.35 * of(2).powi(5);
                let begin = 0.1 * of(3) * x.abs();
                let (turn, sway) = (6.3 * of(4), (0.03 + 0.1 * of(5)) * if close { 0.7 } else { 1.3 });
                let line: Vec<Vec2> = (0..28).map(|i| {
                    let t = begin + (end - begin) * i as f32 / 27.0;
                    let x = x * (1.0 - 0.45 * smooth(0.35, 1.0, t)) + sway * ((t * (4.0 + 5.0 * of(6)) + turn).sin() - 0.5 * turn.sin());
                    Vec2::new(mid + x.clamp(-0.94, 0.94) * mid, t * TALL as f32)
                }).collect();
                on.stroke(&line, (0.5 + 0.45 * of(7)) * self.width(), 0.42 + 0.68 * of(8) + 0.4 * f32::from(of(10) > 0.9) + self.bleached(j + 1000 * k as u32), of(9), 0.75, self.warm(j + 1000 * k as u32, 0.0));
            }
            let px = on.done();
            (0..TALL).for_each(|y| all[y * WIDE + w * WISP..][..WISP].copy_from_slice(&px[y * WISP..][..WISP]));
        }
        all
    }

    /// Over the broad strips, narrower ones along hairs that are there, and over those narrower ones
    /// still, until it has as many triangles as `fine` asks for: 10,000 at a half, 30,000 at 1.
    pub(super) fn layer(&self, hairs: &[Hair], crowd: &Crowd, high: &dyn Fn(f32, f32) -> f32, lit: &dyn Fn(Vec3) -> f32, s: &mut Strips) {
        let most = self.budget();
        let tufts = if self.level.is_none() { self.tufts } else { 0.0 };
        let has = s.made.indices.len() / 3;
        let known: Vec<usize> = (0..hairs.len()).filter(|i| {
            let h = &hairs[*i];
            let long = h.at.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            // Under all the rest it is not seen.
            long > 0.3 - 0.14 * tufts && self.done(h.at[0]).spiky <= SPIKY && crowd.over(h.at[h.at.len() * 2 / 3], grown::out(h.at[h.at.len() * 2 / 3])) < 9.0
        }).collect();
        if known.is_empty() {
            return;
        }
        // Painted, none that crosses the way most of the outer hair goes where it is: that is a tangle.
        let known = if self.toned > 0.0 {
            let cell = |p: Vec3| (p * 4.0).round().as_ivec3();
            let steps = |i: usize| hairs[i].at.windows(2).map(|w| ((w[0] + w[1]) * 0.5, w[1] - w[0])).filter(|x| x.0.y > MIDDLE.y - 1.2 && round(x.0).1 < 40.0).collect::<Vec<_>>();
            let mut flow: HashMap<wundur_render::glam::IVec3, Vec3> = HashMap::new();
            known.iter().flat_map(|i| steps(*i)).for_each(|(p, d)| *flow.entry(cell(p)).or_default() += d * lit(p).powi(2));
            let with: Vec<usize> = known.iter().copied().filter(|i| steps(*i).iter().all(|(p, d)| d.normalize_or_zero().dot(flow[&cell(*p)].normalize_or_zero()) > 0.75)).collect();
            if with.len() > 200 { with } else { known }
        } else {
            known
        };
        // Those that hang by each other go together to one point: the middle of them.
        const LEAD: usize = 24;
        let mut leads: HashMap<u32, (Vec<Vec3>, f32)> = HashMap::new();
        let mid = |h: &Hair| self.gathered(h.at[h.at.len() * 3 / 5]);
        // (Curls the more, the tighter they are.)
        let together = (0.55 * self.toned).max(0.8 * smooth(0.1, 0.5, self.curl));
        if together > 0.0 {
            for i in &known {
                let lead = leads.entry(mid(&hairs[*i]).to_bits()).or_insert_with(|| (vec![Vec3::ZERO; LEAD], 0.0));
                lead.0.iter_mut().zip(evenly(&hairs[*i].at, LEAD)).for_each(|(a, b)| *a += b);
                lead.1 += 1.0;
            }
            leads.values_mut().for_each(|l| l.0.iter_mut().for_each(|p| *p /= l.1));
        }
        let mut picked: Vec<[Vec3; 4]> = vec![];
        let mut lot = 0u32;
        for (upper, until) in [(false, has + most.saturating_sub(has) * 2 / 5), (true, most)] {
            while s.made.indices.len() / 3 < until && lot < 200_000 {
                // Of a few drawn by lot, the one that is furthest from those that are there.
                let mut best = (-1.0f32, 0, [Vec3::ZERO; 4]);
                for _ in 0..7 {
                    lot += 1;
                    let i = known[(hash(lot, 890) * known.len() as f32) as usize % known.len()];
                    let at = &hairs[i].at;
                    let four = [0, 1, 2, 3].map(|n| at[(at.len() - 1) * n / 3]);
                    let near = picked.iter().map(|p| p.iter().zip(&four).map(|(a, b)| a.distance_squared(*b)).sum::<f32>()).fold(9.0, f32::min);
                    let much = near.sqrt() * if upper { lit(four[2]).powi(2) } else { 1.0 };
                    if much > best.0 {
                        best = (much, i, four);
                    }
                }
                picked.push(best.2);
                let h = &hairs[best.1];
                let own = mid(h);
                match leads.get(&own.to_bits()) {
                    Some((lead, _)) => {
                        let at = evenly(&h.at, LEAD).iter().zip(lead).enumerate().map(|(i, (p, l))| {
                            let much = together * smooth(if self.toned > 0.0 { 0.25 } else { 0.0 }, if self.toned > 0.0 { 1.0 } else { 0.5 }, i as f32 / (LEAD - 1) as f32);
                            *p + (*l - *p).clamp_length_max(0.35) * much
                        }).collect();
                        self.wisp(&Hair { at, k: h.k }, upper, own, high, lit, s);
                        s.runs.last_mut().unwrap().lock = Some(own);
                    }
                    None => self.wisp(h, upper, own, high, lit, s),
                }
            }
        }
    }

    /// One of those, along that hair (`lock`: of the one it goes with).
    fn wisp(&self, h: &Hair, upper: bool, lock: f32, high: &dyn Fn(f32, f32) -> f32, lit: &dyn Fn(Vec3) -> f32, s: &mut Strips) {
        const SO: usize = 24;
        let of = |s: u32| hash(h.k, 860 + s);
        let mut p = evenly(&h.at, SO);
        for q in &mut p {
            let (az, el) = round(*q);
            let most = high(az, el) * if self.level.is_none() && self.curl > 0.4 { 1.2 } else if upper { 2.6 } else { 1.8 } + 0.05 + 0.6 * smooth(10.0, -35.0, el);
            let off = Skull::get().off(*q);
            if off > most {
                *q -= grown::out(*q) * (off - most) * 0.8;
            }
        }
        for _ in 0..if self.wave > 0.05 { 1 } else { 3 } {
            let was = p.clone();
            (1..SO - 1).for_each(|i| p[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0);
        }
        // None ends where the next does.
        let end = 1.0 - (0.05 + 0.2 * self.uneven) * of(0) - 0.25 * of(1).powi(4);
        let mut p = evenly(&p[..((SO as f32 * end).round() as usize).clamp(4, SO)], SO);
        if self.curl > 0.1 {
            // Round and round the way it goes, with those of its lock.
            let tuft = Vec3::new(hash(lock.to_bits(), 165), hash(lock.to_bits(), 166), 0.0);
            let line = evenly(&p, CURLY);
            let part = line[0].distance(line[1]);
            p = (0..CURLY).map(|i| {
                let along = (line[(i + 1).min(CURLY - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let out = flat(grown::out(line[i]), along).normalize_or(Vec3::Z);
                let (side, ahead, much) = self.curls(tuft, h.k, part * i as f32);
                line[i] + (along.cross(out) * side + out * (ahead + 0.6)) * much * 0.8
            }).collect();
        }
        let tufts = if self.level.is_none() { self.tufts } else { 0.0 };
        let rows = p.len();
        let wide = self.wide * (1.0 - 0.3 * self.fine) * if upper { 0.05 + 0.035 * of(2) } else { 0.085 + 0.05 * of(2) };
        let wide = wide * (1.0 - 0.35 * tufts);
        let sides = across(&p, (of(3) - 0.5) * if self.toned > 0.0 { 0.2 } else if upper { 0.9 } else { 0.5 });
        let close = !upper || of(4) < 0.35 - 0.2 * tufts;
        let cell = if close { (of(5) * CLOSE as f32) as usize % CLOSE } else { CLOSE + (of(5) * (WISPS - CLOSE) as f32) as usize % (WISPS - CLOSE) };
        // A few hairs with room between them are not to look like a comb.
        let wide = if close { wide } else { wide * (1.0 - 0.35 * tufts) };
        let kept = fewest(&p, if self.curl > 0.1 { 0.016 } else if upper { 0.011 } else { 0.018 });
        let first = s.made.at.len() as u32;
        let comes = round(*p.iter().rev().find(|q| q.y > MIDDLE.y - 2.0).unwrap_or(&p[0])).0;
        let (own, turned) = (0.86 + 0.24 * of(6), of(7) > 0.5);
        for &n in &kept {
            let t = n as f32 / (rows - 1) as f32;
            let light = lit(p[n]).max(0.95 * smooth(-25.0, 15.0, round(p[n]).1)).max(0.72);
            for x in [-1.0f32, 1.0] {
                let q = p[n] + sides[n] * x * wide * (0.35 - 0.27 * tufts + (0.65 + 0.27 * tufts) * smooth(0.0, 0.25 + 0.15 * tufts, t)) * (1.0 + self.toned * (0.3 - 0.65 * smooth(0.6, 1.0, t))) * (1.0 - 0.7 * tufts * smooth(0.35, 1.0, t));
                // None of it in the head.
                let off = Skull::get().off(q);
                let q = if off < 0.012 && round(q).1 > -30.0 { q + grown::out(q) * (0.012 - off) } else { q };
                s.made.verts.push(s.made.at.len());
                s.made.at.push(q);
                s.made.uv.push(at_wisp(cell, if turned { 0.5 - x * 0.5 } else { 0.5 + x * 0.5 }, t));
                s.comes.push(comes);
                s.open.push(light * own * (1.0 - 0.3 * self.done(p[n]).gel));
            }
        }
        if self.level.is_some() {
            s.locks.push(crate::settle::Lock { first: first as usize, rows: kept.len(), round: 2, sheet: false });
        }
        s.ladder(first, kept.len());
    }

    /// Fine short hairs all along where it begins, some of them before the rest: without them it is as
    /// if cut out and laid on.
    pub(super) fn hairline(&self, hairs: &[Hair], s: &mut Strips) {
        const SO: usize = 10;
        let mut along: Vec<(f32, &Hair)> = hairs.iter().filter(|h| {
            let (az, el) = round(h.at[0]);
            let hidden = if self.level.is_some() { 100.0 } else if self.taper > 0.0 || self.high > 0.0 { 62.0 } else { 180.0 };
            el - self.starts(az) < 3.5 && az.abs() < hidden && self.done(h.at[0]).spiky <= SPIKY
        }).map(|h| (hash(h.k, 900), h)).collect();
        along.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, h) in along.into_iter().take((300.0 + 900.0 * self.fine) as usize) {
            let of = |s: u32| hash(h.k, 901 + s);
            let whole = h.at.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            let long = (0.14 + 0.32 * of(0)).min(whole);
            let own = evenly(&h.at, 40);
            let own = evenly(&own[..((40.0 * long / whole) as usize).clamp(3, 40)], SO);
            // Most a little before the line, a few further.
            let (az, el) = round(own[0]);
            let by = grown::on_skull(az, el - 1.2 * of(1) - 3.2 * of(2).powi(3)) - own[0];
            let p: Vec<Vec3> = own.iter().enumerate().map(|(i, p)| {
                let t = i as f32 / (SO - 1) as f32;
                let q = *p + by * (1.0 - 0.6 * t);
                let off = Skull::get().off(q);
                q + grown::out(q) * (0.004 + (off.clamp(0.0, 0.1) + 0.025 * of(3)) * smooth(0.0, 1.0, t) - off)
            }).collect();
            let sides = across(&p, (of(4) - 0.5) * 0.5);
            let kept = fewest(&p, 0.012);
            // Single ones, and among them a few that go together.
            let one = of(7) < 0.7;
            let cell = if one { (of(5) * (EACH * 4) as f32) as usize } else { CLOSE + (of(5) * (WISPS - CLOSE) as f32) as usize % (WISPS - CLOSE) };
            let (first, half) = (s.made.at.len() as u32, if one { THIN * (0.55 + 0.4 * of(6)) * self.width() } else { 0.022 + 0.02 * of(6) });
            for &n in &kept {
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    let t = n as f32 / (SO - 1) as f32;
                    s.made.at.push(p[n] + sides[n] * x * half * if one { 1.0 } else { 0.25 + 0.75 * smooth(0.0, 0.4, t) });
                    s.made.uv.push(if one { at_one(cell, 0.5 + x * 0.5, t) } else { at_wisp(cell, 0.5 + x * 0.5, 0.7 + 0.3 * t) });
                    s.comes.push(az);
                    s.open.push(0.95);
                }
            }
            if self.level.is_some() {
                s.locks.push(crate::settle::Lock { first: first as usize, rows: kept.len(), round: 2, sheet: false });
            }
            s.ladder(first, kept.len());
            s.runs.last_mut().unwrap().single = one;
        }
    }

    /// How much of the head round each of the cap's places strips lie over, 0 to 1.
    fn covered(&self, s: &Strips) -> Vec<f32> {
        const SIDE: usize = 51;
        let cell = |p: Vec3| {
            let (az, el) = round(p);
            (on_cap(az, el) - Vec2::new(0.0, TALL as f32)) / CAP as f32 * SIDE as f32
        };
        // How large one of them is on the head.
        let one = (CAP as f32 / SIDE as f32 / CURL_PX).powi(2);
        let mut on = vec![0.0f32; SIDE * SIDE];
        for r in &s.runs {
            for i in 1..r.rows {
                let at = |i: usize, x: usize| s.made.at[r.first + i * 2 + x];
                let (a, b) = ((at(i - 1, 0) + at(i - 1, 1)) * 0.5, (at(i, 0) + at(i, 1)) * 0.5);
                let much = (at(i, 0) - at(i, 1)).length() * a.distance(b) / one;
                for t in [0.17, 0.5, 0.83] {
                    let q = cell(a.lerp(b, t));
                    if q.cmpge(Vec2::ZERO).all() && q.cmplt(Vec2::splat(SIDE as f32)).all() {
                        on[q.y as usize * SIDE + q.x as usize] += much / 3.0;
                    }
                }
            }
        }
        for _ in 0..3 {
            let was = on.clone();
            for (i, o) in on.iter_mut().enumerate() {
                let (x, y) = (i % SIDE, i / SIDE);
                let at = |x: usize, y: usize| was[y.min(SIDE - 1) * SIDE + x.min(SIDE - 1)];
                *o = (at(x, y) * 2.0 + at(x + 1, y) + at(x.saturating_sub(1), y) + at(x, y + 1) + at(x, y.saturating_sub(1))) / 6.0;
            }
        }
        s.made.at[..CAPPED.min(s.made.at.len())].iter().map(|p| {
            let q = cell(*p).clamp(Vec2::ZERO, Vec2::splat(SIDE as f32 - 1.0));
            smooth(0.15, 1.6, on[q.y as usize * SIDE + q.x as usize])
        }).collect()
    }

    /// How much light gets to each of its places through the hair over it: hardly any to the roots, to
    /// what is under all the rest, and by the neck. (`under`: so many are of the cap and the broad
    /// strips, over which the others are; `line`: those of the hairline, which are before the rest.)
    pub(super) fn deepen(&self, crowd: &Crowd, under: usize, line: std::ops::Range<usize>, s: &mut Strips) {
        // (Curls let light in between them.)
        let springy = smooth(0.2, 0.6, self.curl);
        let beneath = 1.0 - 0.62 * smooth(0.1, 0.6, self.fine) * (1.0 - 0.5 * springy);
        s.deep = s.made.at.iter().enumerate().map(|(i, p)| {
            let over = crowd.over(*p, grown::out(*p));
            let below = smooth(-15.0, -45.0, round(*p).1) * smooth(0.95, 0.5, Vec2::new(p.x, p.z - MIDDLE.z).length());
            // Coils stand on the cap, out in the light.
            let (own, over) = if s.coils.contains(&i) { (1.0, over * 0.4) } else if i < under { (beneath, over) } else { (1.0, over) };
            Vec2::new(own * (-0.3 * (1.0 - 0.3 * springy) * over).exp() * (1.0 - 0.6 * below) * (0.5 + 0.5 * smooth(0.0, 0.12, Skull::get().off(*p))), 0.5)
        }).collect();
        s.deep[line].iter_mut().for_each(|d| d.x = d.x.max(0.8));
        // The cap is only under the rest where there is a rest: elsewhere it is all the hair there is.
        if self.toned == 0.0 {
            let covered = self.covered(s);
            for ((d, much), p) in s.deep.iter_mut().zip(covered).zip(&s.made.at) {
                let below = smooth(-15.0, -45.0, round(*p).1) * smooth(0.95, 0.5, Vec2::new(p.x, p.z - MIDDLE.z).length());
                d.x += (0.85 * (1.0 - 0.6 * below) - d.x).max(0.0) * (1.0 - much);
            }
            // Light finds its way in from below and behind, too: it is dark in there, not black.
            s.deep.iter_mut().for_each(|d| d.x = 0.2 + 0.8 * d.x);
        }
        // Every strip its own number.
        if self.toned > 0.0 {
            // Painted, those of one lock have one.
            for r in s.runs.clone() {
                let own = self.lock(s, &r);
                s.deep[r.first..r.first + r.rows * 2].iter_mut().for_each(|d| d.y = own);
            }
            return;
        }
        for l in 0..s.locks.len() {
            let l = &s.locks[l];
            let own = hash(l.first as u32, 895);
            s.deep[l.first..l.first + l.rows * l.round].iter_mut().for_each(|d| d.y = own);
        }
    }

    /// Hairs that lie loose over the rest, `strays` of all there may be.
    pub(super) fn stray(&self, hairs: &[Hair], crowd: &Crowd, high: &dyn Fn(f32, f32) -> f32, s: &mut Strips) {
        let over = |p: Vec3| crowd.over(p, grown::out(p));
        let front = MIDDLE + Vec3::new(self.part.unwrap_or(0.0), 0.72, 0.78);
        let whorl = self.whorl();
        // By where they are of use: how far along each has least over it.
        let mut kinds: [Vec<(f32, usize)>; 4] = Default::default();
        for (i, h) in hairs.iter().enumerate().filter(|h| self.is_drawn(h.1.k) && h.1.at.len() > 3) {
            let (root, end) = (h.at[0], h.at[h.at.len() - 1]);
            let of = |s: u32| hash(h.k, 820 + s);
            let done = self.done(root);
            if done.spiky > SPIKY || of(0) < 0.85 * done.gel {
                continue;
            }
            let long = h.at.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            let mid = [h.at[h.at.len() / 2], h.at[h.at.len() * 3 / 4], end].map(over);
            let (az, el) = round(root);
            // Whatever has the least over it is on the outline from one side or another.
            if long > 0.5 && mid[0] + mid[1] < 2.2 {
                kinds[0].push((of(1), i));
            }
            let by = if self.part.is_some() { on_line(front, whorl, root).distance(root) } else { root.distance(whorl) * 0.4 };
            if by < 0.2 && long > 0.3 {
                kinds[1].push((of(2), i));
            }
            if long > 0.3 && mid[2] < 2.5 && (self.level.is_none() || end.y < MIDDLE.y) {
                kinds[2].push((of(3), i));
            }
            if el - self.starts(az) < 5.0 && self.taper == 0.0 {
                kinds[3].push((of(4), i));
            }
        }
        // Among curls a straight one is out of place.
        let much = self.strays * (1.0 - 0.85 * smooth(0.15, 0.5, self.curl));
        let mut all: Vec<Stray> = vec![];
        for (kind, n) in [170.0, 50.0, 90.0, 60.0].into_iter().enumerate() {
            let of = &mut kinds[kind];
            of.sort_by(|a, b| a.0.total_cmp(&b.0));
            all.extend(of.iter().take((n * much) as usize).map(|(_, i)| self.loose(&hairs[*i], kind, much, high)));
        }
        for one in all {
            let of = |s: u32| hash(one.k, 850 + s);
            // Turned every way: flat on the head, none would be seen where it ends.
            let sides = across(&one.at, (of(0) - 0.5) * 2.8);
            let first = s.made.at.len() as u32;
            let kept = fewest(&one.at, 0.011);
            let cell = (of(1) * (EACH * 4) as f32) as usize % (EACH * 4);
            let comes = round(*one.at.iter().rev().find(|q| q.y > MIDDLE.y - 2.0).unwrap_or(&one.at[0])).0;
            for &n in &kept {
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(one.at[n] + sides[n] * x * one.half);
                    s.made.uv.push(at_one(cell, x * 0.5 + 0.5, n as f32 / (one.at.len() - 1) as f32));
                    s.comes.push(comes);
                    s.open.push(0.9 + 0.1 * of(2));
                }
            }
            if self.level.is_some() {
                s.locks.push(crate::settle::Lock { first: first as usize, rows: kept.len(), round: 2, sheet: false });
            }
            s.ladder(first, kept.len());
        }
    }

    /// One of them, out of where it lay: along the outline (0), out of the parting (1), past the
    /// ends (2) or short, at the hairline (3).
    fn loose(&self, h: &Hair, kind: usize, much: f32, high: &dyn Fn(f32, f32) -> f32) -> Stray {
        const SO: usize = 18;
        let of = |s: u32| hash(h.k, 830 + s);
        let long = h.at.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        let mut whole = evenly(&h.at, 40);
        // Down to where the rest is drawn, which is lower than the outermost of them.
        for p in &mut whole {
            let (az, el) = round(*p);
            let most = high(az, el) * (1.0 + 1.5 * smooth(0.0, 0.5, self.fine)) + 0.05 + 0.4 * smooth(10.0, -35.0, el);
            let off = Skull::get().off(*p);
            if off > most {
                *p -= grown::out(*p) * (off - most) * 0.85;
            }
        }
        for _ in 0..4 {
            let was = whole.clone();
            (1..39).for_each(|i| whole[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0);
        }
        let part = |from: f32, to: f32| evenly(&whole[(from * 39.0) as usize..=((to * 39.0) as usize).clamp((from * 39.0) as usize + 2, 39)], SO);
        // Few of them stand well away.
        let far = (0.01 + 0.03 * of(0) + 0.1 * of(1).powi(8)) * (0.6 + 0.4 * much) * (1.0 + 0.7 * self.wild);
        let (mut at, off): (Vec<Vec3>, f32) = match kind {
            0 => { let from = 0.45 * of(2); (part(from, (from + 0.45 + 0.4 * of(3)).min(1.0)), far) }
            1 => (part(0.0, ((0.3 + 0.5 * of(2)) / long).min(1.0)), 0.02 + 0.06 * of(3)),
            2 => (part(0.62 + 0.2 * of(2), 1.0), far * 0.7),
            _ => (part(0.0, ((0.14 + 0.3 * of(2)) / long).min(1.0)), 0.02 + 0.03 * of(3)),
        };
        if kind == 2 {
            // Longer than the rest, and turned away from them.
            let last = at[SO - 1] - at[SO - 3];
            let to = (last.normalize_or(Vec3::NEG_Y) + grown::out(at[SO - 1]).with_y(0.0) * (0.9 * of(4) - 0.2) + Vec3::new(of(5) - 0.5, 0.0, of(6) - 0.5) * 0.7).normalize_or(Vec3::NEG_Y);
            let more = 0.05 + 0.16 * of(7);
            (0..SO).for_each(|i| { let t = i as f32 / (SO - 1) as f32; at[i] += to * more * t * t; });
        }
        let line = at.clone();
        for (i, p) in at.iter_mut().enumerate() {
            let t = i as f32 / (SO - 1) as f32;
            let o = grown::out(*p);
            let along = (line[(i + 1).min(SO - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
            let side = along.cross(o).normalize_or(Vec3::X);
            // One that starts in the middle of the rest comes out of it, and most go back in.
            let bow = if kind == 0 && of(8) < 0.6 { (t * std::f32::consts::PI).sin() } else { smooth(0.0, 0.7, t) };
            let sway = ((t * (2.5 + 3.0 * of(9)) + 6.3 * of(10)).sin() - (6.3 * of(10)).sin()) * (0.03 + 0.06 * of(11)) * if kind == 3 { 0.4 } else { 1.0 };
            *p += o * off * bow + side * sway * (1.0 + self.wild);
        }
        Stray { at, k: h.k, half: THIN * (0.75 + 0.5 * of(12)) * self.width() }
    }
}
