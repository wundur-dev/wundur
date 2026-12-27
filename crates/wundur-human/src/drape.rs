//! Loose cloth falls. A garment is cut smooth and round, as if it were blown up; here a finer
//! mesh of the same cloth is let go: it can't stretch, it bends as its fabric does, it is held
//! where it is sewn tight (the neck, the waistband, ribs), and it lies on what is under it. What
//! folds come of that are the garment's shape where they are broad, and in its relief where they
//! are fine.

use wundur_render::glam::Vec3;

use crate::wear::Under;

/// How many parts each side of a garment's triangle is in.
pub(crate) const PARTS: usize = 4;
/// How many places that makes of a triangle.
pub(crate) const LATTICE: usize = (PARTS + 1) * (PARTS + 2) / 2;

/// Where in a triangle's lattice a place is: `i` parts to its second corner and `j` to its third.
pub(crate) fn lattice(i: usize, j: usize) -> usize {
    j * (2 * PARTS + 3 - j) / 2 + i
}

/// A garment's cloth, finer.
#[derive(Clone, Default)]
pub(crate) struct Fine {
    pub at: Vec<Vec3>,
    pub out: Vec<Vec3>,
    /// How deep in a fold (below 0) or up on one each place is, about -1 to 1.
    pub high: Vec<f32>,
    /// Each of the garment's triangles, as places of this.
    pub tris: Vec<[u32; LATTICE]>,
}

/// How a cloth falls.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fall {
    /// How much more cloth there is than its shape needs, as a share: it gathers.
    pub slack: f32,
    /// How stiff its folds are: 0 silk to 1 leather.
    pub stiff: f32,
    /// How hard it is pulled down, in m/s2.
    pub pull: f32,
    /// How far any of it may go from where it was cut, in metres: it was cut to fit.
    pub reach: f32,
}

struct Edge {
    a: u32,
    b: u32,
    long: f32,
}

fn hash(i: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9e37_79b1);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

impl Fine {
    /// The cloth of `tris` over the places `at`, not yet fallen.
    pub(crate) fn of(at: &[Vec3], tris: &[[usize; 3]]) -> (Fine, Vec<[(usize, f32); 3]>) {
        let mut on: Vec<[(usize, f32); 3]> = (0..at.len()).map(|i| [(i, 1.0), (i, 0.0), (i, 0.0)]).collect();
        let mut sides = std::collections::HashMap::<(usize, usize), u32>::new();
        let mut all = vec![];
        for t in tris {
            let mut ids = [0u32; LATTICE];
            // Along a side both of its triangles have the same places.
            let mut side = |a: usize, b: usize, k: usize| -> u32 {
                let (lo, hi, k) = if a < b { (a, b, k) } else { (b, a, PARTS - k) };
                let first = *sides.entry((lo, hi)).or_insert_with(|| {
                    let first = on.len() as u32;
                    on.extend((1..PARTS).map(|k| { let s = k as f32 / PARTS as f32; [(lo, 1.0 - s), (hi, s), (lo, 0.0)] }));
                    first
                });
                first + k as u32 - 1
            };
            for k in 1..PARTS {
                ids[lattice(k, 0)] = side(t[0], t[1], k);
                ids[lattice(0, k)] = side(t[0], t[2], k);
                ids[lattice(PARTS - k, k)] = side(t[1], t[2], k);
            }
            ids[lattice(0, 0)] = t[0] as u32;
            ids[lattice(PARTS, 0)] = t[1] as u32;
            ids[lattice(0, PARTS)] = t[2] as u32;
            for j in 1..PARTS {
                for i in 1..PARTS - j {
                    ids[lattice(i, j)] = on.len() as u32;
                    let (u, v) = (i as f32 / PARTS as f32, j as f32 / PARTS as f32);
                    on.push([(t[0], 1.0 - u - v), (t[1], u), (t[2], v)]);
                }
            }
            all.push(ids);
        }
        let of = on.iter().map(|o| o.iter().map(|(v, k)| at[*v] * *k).sum()).collect();
        (Fine { at: of, out: vec![], high: vec![], tris: all }, on)
    }

    /// Which way out it is, and how high, `u` and `v` of the way to a triangle's second and third
    /// corner.
    pub(crate) fn near(&self, t: &[u32; LATTICE], u: f32, v: f32) -> (Vec3, f32) {
        let n = PARTS as f32;
        let (u, v) = (u * n, v * n);
        let j = (v as usize).min(PARTS - 1);
        let i = (u as usize).min(PARTS - 1 - j);
        let (a, b) = ((u - i as f32).clamp(0.0, 1.0), (v - j as f32).clamp(0.0, 1.0));
        let of = if a + b <= 1.0 || i + j + 2 > PARTS {
            [((i, j), 1.0 - a - b), ((i + 1, j), a), ((i, j + 1), b)]
        } else {
            [((i + 1, j + 1), a + b - 1.0), ((i, j + 1), 1.0 - a), ((i + 1, j), 1.0 - b)]
        };
        let mut to = (Vec3::ZERO, 0.0);
        for ((i, j), k) in of {
            let p = t[lattice(i, j)] as usize;
            to.0 += self.out[p] * k;
            to.1 += self.high[p] * k;
        }
        (to.0.normalize_or(Vec3::Y), to.1)
    }

    /// Every small triangle.
    fn small(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.every(1)
    }

    /// Those of a cloth this many times as coarse.
    fn every(&self, step: usize) -> impl Iterator<Item = [u32; 3]> + '_ {
        let n = PARTS / step;
        self.tris.iter().flat_map(move |t| (0..n).flat_map(move |j| (0..n - j).flat_map(move |i| {
            let at = |i: usize, j: usize| t[lattice(i * step, j * step)];
            let down = (i + j + 1 < n).then(|| [at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
            std::iter::once([at(i, j), at(i + 1, j), at(i, j + 1)]).chain(down)
        })))
    }

    /// Put the places halfway along the sides of the coarser cloth where those have moved to.
    fn refine(&mut self, start: &[Vec3]) {
        let mut moved: Vec<(usize, Vec3)> = vec![];
        for t in &self.tris {
            for j in 0..=PARTS {
                for i in 0..=PARTS - j {
                    let (a, b) = match (i % 2, j % 2) {
                        (0, 0) => continue,
                        (1, 0) => ((i - 1, j), (i + 1, j)),
                        (0, _) => ((i, j - 1), (i, j + 1)),
                        _ => ((i - 1, j + 1), (i + 1, j - 1)),
                    };
                    let far = |(i, j): (usize, usize)| { let p = t[lattice(i, j)] as usize; self.at[p] - start[p] };
                    let p = t[lattice(i, j)] as usize;
                    moved.push((p, start[p] + (far(a) + far(b)) * 0.5));
                }
            }
        }
        moved.into_iter().for_each(|(p, to)| self.at[p] = to);
    }

    /// Let it fall. `held`: how far each place is held where it was, 0 to 1; `off`: how far off
    /// what is under it each stays; `loose`: how much room each has to
    /// move, and `gathers` how much of the slack, in its width and in its height.
    pub(crate) fn fall(&mut self, held: &[f32], off: &[f32], loose: &[f32], gathers: &[[f32; 2]], under: &Under, how: Fall) {
        let start = self.at.clone();
        let out = self.normals();
        // Nothing is quite even: that is what a fold starts from.
        for (i, p) in self.at.iter_mut().enumerate() {
            *p += out[i] * (hash(i as u32) - 0.5) * 0.004 * loose[i] * (1.0 - held[i]);
        }
        // Where the folds go is found on a coarser cloth, which is quick; then they are made finer.
        self.settle(&start, (2, 60), held, off, loose, gathers, under, how);
        self.refine(&start);
        let sides = self.settle(&start, (1, 14), held, off, loose, gathers, under, how);
        self.out = self.normals();
        self.deepen(&sides);
    }

    /// Some steps of falling, of a cloth `every` times as coarse. Its sides.
    #[allow(clippy::too_many_arguments)]
    fn settle(&mut self, start: &[Vec3], (every, steps): (usize, usize), held: &[f32], off: &[f32], loose: &[f32], gathers: &[[f32; 2]], under: &Under, how: Fall) -> Vec<Edge> {
        let small: Vec<[u32; 3]> = self.every(every).collect();
        let mut on = vec![false; start.len()];
        small.iter().flatten().for_each(|v| on[*v as usize] = true);
        let on: Vec<usize> = (0..start.len()).filter(|i| on[*i]).collect();
        // The sides of the small triangles, and across each the two corners that bend about it.
        let mut across = std::collections::BTreeMap::<(u32, u32), [u32; 2]>::new();
        for t in &small {
            for k in 0..3 {
                let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                let e = across.entry((a.min(b), a.max(b))).or_insert([u32::MAX; 2]);
                if e[0] == u32::MAX { e[0] = c } else { e[1] = c }
            }
        }
        let more = |a: u32, b: u32| {
            let (a, b) = (a as usize, b as usize);
            let up = (start[b] - start[a]).normalize_or_zero().y.powi(2);
            let of = |i: usize| loose[i] * (gathers[i][0] * (1.0 - up) + gathers[i][1] * up);
            1.0 + how.slack * (of(a) + of(b)) * 0.5
        };
        let far = |a: u32, b: u32| start[a as usize].distance(start[b as usize]) * more(a, b);
        let sides: Vec<Edge> = across.keys().map(|(a, b)| Edge { a: *a, b: *b, long: far(*a, *b) }).collect();
        // A cloth would lie flat: across a side its corners are as far apart as if it did.
        let bends: Vec<Edge> = across.iter().filter(|e| e.1[1] != u32::MAX).map(|((a, b), [c, d])| {
            let p = |v: u32| start[v as usize];
            let way = (p(*b) - p(*a)).normalize_or_zero();
            let tall = |v: u32| { let q = p(v) - p(*a); (q.dot(way), (q - way * q.dot(way)).length()) };
            let ((s, h), (t, k)) = (tall(*c), tall(*d));
            Edge { a: *c, b: *d, long: ((s - t).powi(2) + (h + k).powi(2)).sqrt() * more(*c, *d) }
        }).collect();

        // Those held at both ends pull nothing, and so does what is as long as it may be.
        let pulls = |e: &&Edge| (1.0 - held[e.a as usize]) + (1.0 - held[e.b as usize]) >= 1e-4;
        let (bent, pulled): (Vec<&Edge>, Vec<&Edge>) = (bends.iter().filter(pulls).collect(), sides.iter().filter(pulls).collect());
        let mut was = self.at.clone();
        const TIMES: usize = 5;
        // Gently: what matters is where it ends, and the cloth must keep its length on the way.
        let dt2 = how.pull * (1.0f32 / 60.0).powi(2);
        let bend = 0.02 + 0.9 * how.stiff * how.stiff;
        let mut floor: Vec<Option<(Vec3, f32)>> = vec![];
        for step in 0..steps {
            if step % 6 == 0 {
                // What each is over now: a plane.
                let at = &self.at;
                let each = on.len().div_ceil(8);
                floor = std::thread::scope(|s| {
                    let all: Vec<_> = on.chunks(each).map(|on| s.spawn(move || {
                        on.iter().map(|&i| under.nearest(at[i]).filter(|n| n.0 < 0.03).map(|(_, n, out)| (n, at[i].dot(n) - out + off[i]))).collect::<Vec<_>>()
                    })).collect();
                    all.into_iter().flat_map(|t| t.join().unwrap()).collect()
                });
            }
            let drag = 0.985 - 0.12 * (step as f32 / steps as f32);
            for &i in &on {
                let p = self.at[i];
                let free = 1.0 - held[i];
                let v = (p - was[i]) * drag;
                let v = v.clamp_length_max(0.004);
                was[i] = p;
                self.at[i] = p + (v - Vec3::Y * dt2) * free;
            }
            for _ in 0..TIMES {
                let at = &mut self.at;
                let mut pull = |e: &Edge, stretched: f32, pressed: f32| {
                    let (a, b) = (e.a as usize, e.b as usize);
                    let d = at[b] - at[a];
                    let far = d.length_squared();
                    if stretched == 0.0 && far > e.long * e.long * 1.0001 {
                        return;
                    }
                    let l = far.sqrt();
                    let (wa, wb) = (1.0 - held[a], 1.0 - held[b]);
                    if l < 1e-7 {
                        return;
                    }
                    let k = if l > e.long { stretched } else { pressed };
                    let d = d * ((l - e.long) / l * k / (wa + wb));
                    at[a] += d * wa;
                    at[b] -= d * wb;
                };
                bent.iter().for_each(|e| pull(e, 0.0, bend));
                pulled.iter().for_each(|e| pull(e, 1.0, 0.6));
                for (&i, f) in on.iter().zip(&floor) {
                    let far = self.at[i] - start[i];
                    // Least where there is none to spare, or all of it would slide down into one fold.
                    let most = how.reach * loose[i] * (0.15 + 0.85 * gathers[i][0]);
                    if far.length_squared() > most * most {
                        self.at[i] = start[i] + far * (most / far.length());
                    }
                    if let Some((n, d)) = f {
                        let deep = d - self.at[i].dot(*n);
                        if deep > 0.0 {
                            self.at[i] += *n * deep;
                            // It doesn't slide where it lies.
                            let moved = self.at[i] - was[i];
                            let along = moved - *n * moved.dot(*n);
                            self.at[i] -= along * 0.35;
                        }
                    }
                }
            }
        }
        sides
    }

    /// Put it back where it was before it fell, by `back` (0 to 1 for each place): a cloth that
    /// rests on somebody's chest and waistband sags in every hollow, and creases straight across,
    /// in the same places on everybody. Then raise each place by `add` (metres).
    pub(crate) fn press(&mut self, start: &[Vec3], back: &[f32], add: &[f32]) {
        self.at.iter_mut().zip(start).zip(back).for_each(|((p, q), k)| *p = p.lerp(*q, *k));
        let out = self.normals();
        self.at.iter_mut().zip(&out).zip(add).for_each(|((p, n), k)| *p += n * k);
        self.out = self.normals();
        let sides: Vec<Edge> = self.small().flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]).map(|[a, b]| Edge { a, b, long: 0.0 }).collect();
        self.deepen(&sides);
    }

    /// How high each place is.
    fn deepen(&mut self, sides: &[Edge]) {
        // Deep in it is where what is round it is higher.
        let mut sum = vec![(Vec3::ZERO, 0.0f32); self.at.len()];
        for e in sides {
            let (a, b) = (e.a as usize, e.b as usize);
            sum[a].0 += self.at[b]; sum[a].1 += 1.0;
            sum[b].0 += self.at[a]; sum[b].1 += 1.0;
        }
        self.high = (0..self.at.len()).map(|i| ((self.at[i] - sum[i].0 / sum[i].1.max(1.0)).dot(self.out[i]) / 0.0012).clamp(-1.0, 1.0)).collect();
        for _ in 0..2 {
            let mut to = vec![(0.0f32, 0.0f32); self.high.len()];
            for e in sides {
                let (a, b) = (e.a as usize, e.b as usize);
                to[a].0 += self.high[b]; to[a].1 += 1.0;
                to[b].0 += self.high[a]; to[b].1 += 1.0;
            }
            self.high.iter_mut().zip(&to).for_each(|(h, t)| *h = *h * 0.5 + t.0 / t.1.max(1.0) * 0.5);
        }
    }

    /// The broad shape: each of the garment's own places, evened out with what is within its reach.
    pub(crate) fn broad(&self, many: usize) -> Vec<Vec3> {
        let mut at = self.at.clone();
        let small: Vec<[u32; 3]> = self.small().collect();
        let mut rim = std::collections::HashMap::<(u32, u32), u32>::new();
        small.iter().for_each(|t| (0..3).for_each(|k| { let (a, b) = (t[k], t[(k + 1) % 3]); *rim.entry((a.min(b), a.max(b))).or_default() += 1; }));
        let mut edge = vec![false; at.len()];
        rim.iter().filter(|e| *e.1 == 1).for_each(|((a, b), _)| (edge[*a as usize], edge[*b as usize]) = (true, true));
        let mut sides: Vec<(u32, u32, bool)> = rim.iter().map(|((a, b), n)| (*a, *b, *n == 1)).collect();
        sides.sort_unstable();
        for _ in 0..7 {
            let mut sum = vec![(Vec3::ZERO, 0.0f32); at.len()];
            for (a, b, rim) in &sides {
                let (a, b) = (*a as usize, *b as usize);
                // An edge is evened out along itself.
                if !edge[a] || *rim { sum[a].0 += at[b]; sum[a].1 += 1.0; }
                if !edge[b] || *rim { sum[b].0 += at[a]; sum[b].1 += 1.0; }
            }
            at.iter_mut().zip(&sum).for_each(|(p, s)| if s.1 > 0.0 { *p = p.lerp(s.0 / s.1, 0.5) });
        }
        at.truncate(many);
        at
    }

    fn normals(&self) -> Vec<Vec3> {
        let mut n = vec![Vec3::ZERO; self.at.len()];
        for t in self.small() {
            let t = t.map(|v| v as usize);
            let x = (self.at[t[1]] - self.at[t[0]]).cross(self.at[t[2]] - self.at[t[0]]);
            t.iter().for_each(|v| n[*v] += x);
        }
        n.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
        n
    }
}
