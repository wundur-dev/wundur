//! Lids that meet, and the lashes on them, which turn over with them: up on an open eye, down on a shut one.

use std::collections::HashMap;

use wundur_render::glam::{Quat, Vec3};

use crate::data::Gnm;
use crate::under::Ground;

/// How GNM shuts each eye.
pub const SHUT: [&str; 2] = ["eyes_closed_l", "eyes_closed_r"];

/// How far down lashes point on a shut eye (radians), all along its lid.
const DOWN: f32 = 0.6;
/// How far they turn beside how far the middle of their lid goes round the eye, where it doesn't shut: as far
/// as it goes up, they would be in the brow.
const RAISED: f32 = 0.5;
/// How much of a lid's edge each goes along with (metres, to either side).
const WIDE: f32 = 0.0018;
/// As far to either side as the skin in front of an edge goes by what that does (metres).
const EVEN: f32 = 0.004;
/// How far an upper lid comes down over the lower one (metres).
const OVER: f32 = 0.0005;
/// How far to either side of a lash skin presses on it (metres).
const BESIDE: f32 = 0.003;
/// How far over the skin lashes on a shut eye are, at least (metres).
const LAID: f32 = 0.0004;

/// The points of a lid's edge: which eye's, and how far each goes as it shuts.
struct Lid {
    eye: usize,
    edge: Vec<(usize, Vec3)>,
}

/// The four lids of somebody with these points: the upper and the lower of one eye, then of the other. Their edges
/// are `ring` steps from inside the head: they meet at the first, and are seen to at the second.
fn lids(points: &[Vec3], ring: u8) -> Vec<Lid> {
    let gnm = Gnm::get();
    let eyes = eyes(points);
    let mut lids = vec![];
    for (eye, shut) in SHUT.iter().enumerate() {
        // Most of a lower one stays where it is.
        let goes: HashMap<usize, Vec3> = gnm.expression(shut).into_iter().flatten().map(|(v, d)| (*v as usize, *d)).collect();
        let edge: Vec<(usize, Vec3)> = (0..gnm.skin).filter(|v| gnm.from_inside[*v] == ring && points[*v].distance(eyes[eye]) < 0.024).map(|v| (v, goes.get(&v).copied().unwrap_or_default())).collect();
        for upper in [true, false] {
            lids.push(Lid { eye, edge: edge.iter().copied().filter(|(_, d)| (d.y < -0.0006) == upper).collect() });
        }
    }
    lids
}

fn eyes(points: &[Vec3]) -> [Vec3; 2] {
    [points[points.len() - 2], points[points.len() - 1]]
}

/// How both eyes shut on somebody with these points: as GNM does it, but so far that the lids meet on a face that
/// isn't one of its own, and in one even line.
pub fn shut(points: &[Vec3]) -> [Vec<(usize, Vec3)>; 2] {
    let gnm = Gnm::get();
    let (lids, eyes) = (lids(points, 1), eyes(points));
    [0, 1].map(|eye| {
        let mut goes: Vec<(usize, Vec3)> = gnm.expression(SHUT[eye]).into_iter().flatten().map(|(v, d)| (*v as usize, *d)).collect();
        // Both edges as they are then, from one corner to the other.
        let mut edges = [&lids[eye * 2], &lids[eye * 2 + 1]].map(|l| l.edge.iter().map(|(v, d)| (points[*v] + *d, -d.y)).collect::<Vec<_>>());
        if edges.iter().any(|e| e.len() < 2) {
            return goes;
        }
        edges.iter_mut().for_each(|e| e.sort_by(|a, b| a.0.x.total_cmp(&b.0.x)));
        let [upper, lower] = edges;
        let evenly = |x: f32| {
            let (sum, all) = lower.iter().fold((Vec3::ZERO, 1e-12), |(sum, all), (p, _)| { let k = (-((p.x - x) / WIDE).powi(2)).exp(); (sum + *p * k, all + k) });
            sum / all
        };
        // How much further each of the upper's points is to go.
        let more: Vec<Vec3> = upper.iter().map(|(p, _)| { let on = evenly(p.x); Vec3::new(0.0, (on.y - OVER - p.y).clamp(-0.003, 0.003), (on.z + OVER - p.z).clamp(0.0, 0.002)) }).collect();
        // The skin in front of the edge goes as far as the edge does round there: one point of that may have to
        // go far further than those beside it.
        let about = |x: f32| {
            let (sum, all) = upper.iter().zip(&more).fold((Vec3::ZERO, 1e-12), |(sum, all), ((p, _), m)| { let k = (-((p.x - x) / EVEN).powi(2)).exp(); (sum + *m * k, all + k) });
            sum / all
        };
        for (v, d) in goes.iter_mut().filter(|g| g.1.y < 0.0) {
            let x = (points[*v] + *d).x;
            let i = upper.partition_point(|p| p.0.x < x).clamp(1, upper.len() - 1);
            let k = ((x - upper[i - 1].0.x) / (upper[i].0.x - upper[i - 1].0.x).max(1e-6)).clamp(0.0, 1.0);
            let came = upper[i - 1].1 + (upper[i].1 - upper[i - 1].1) * k;
            let corner = (((x - eyes[eye].x).abs() - 0.009) / 0.005).clamp(0.0, 1.0);
            let more = if gnm.from_inside[*v] < 2 { more[i - 1].lerp(more[i], k) } else { about(x) };
            *d += more * ((-d.y / came.max(0.002)).min(1.0) * (1.0 - corner));
        }
        goes
    })
}

/// The lashes of one part of the model.
pub struct Lashes {
    pub prim: usize,
    /// The skin round them.
    on: Ground,
    lids: Vec<Turns>,
    of: Vec<Lash>,
}

/// The points in the middle of a lid's edge, by which it is seen how far it goes round, and how far that is
/// when the eye is shut (radians; none: it isn't the lid that shuts it).
struct Turns {
    eye: usize,
    middle: Vec<usize>,
    shut: Option<f32>,
}

impl Turns {
    /// How far round the eye it goes, down.
    fn round(&self, eyes: &[Vec3; 2], was: impl Fn(usize) -> Vec3, now: impl Fn(usize) -> Vec3) -> f32 {
        let way = |at: &dyn Fn(usize) -> Vec3| (self.middle.iter().map(|v| at(*v)).sum::<Vec3>() / self.middle.len().max(1) as f32 - eyes[self.eye]).with_x(0.0).normalize_or(Vec3::Z);
        let (from, to) = (way(&was), way(&now));
        (from.y * to.z - from.z * to.y).clamp(-1.0, 1.0).asin()
    }
}

/// A lash. It moves in one piece: bent, a strip of them would crumple.
struct Lash {
    lid: usize,
    /// Its corners, and those of where it lies on the lid, which nothing is to be seen of on a shut eye.
    of: Vec<usize>,
    under: Vec<usize>,
    /// The points of the lid's edge it goes along with, and where it begins there.
    root: Vec<(usize, f32)>,
    begins: Vec3,
    /// From there to the very edge, where it is to begin on a shut eye.
    off: Vec3,
    /// Which way it points, how far up that is (radians), and how long it is.
    way: Vec3,
    up: f32,
    long: f32,
    /// The skin over it, and how far up that lets it point on a face at rest.
    over: Vec<usize>,
    free: f32,
}

impl Lash {
    /// How far up it can point, beginning at `from`, for no skin to be in front of it.
    fn room(&self, from: Vec3, points: &[Vec3]) -> f32 {
        let ahead = self.way.with_y(0.0).normalize_or(Vec3::Z);
        self.over.iter().map(|v| points[*v] - from).filter(|v| v.length() < self.long && v.dot(ahead) > 0.001).map(|v| v.y.atan2(v.dot(ahead))).fold(self.up, f32::min)
    }
}

/// The nearest place to `p` on a line.
fn nearest(line: &[Vec3], p: Vec3) -> Vec3 {
    let on = |s: &[Vec3]| { let e = s[1] - s[0]; s[0] + e * ((p - s[0]).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0) };
    line.windows(2).map(on).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or(p)
}

/// The lashes of strips and cards made of squares, each cut into two triangles: from where they grow, `eyes` being
/// the middle of the eye they are at, out to their tips. What isn't made so is a lash by itself.
fn grid(at: &[Vec3], indices: &[u32], same: &[usize], eye: impl Fn(usize) -> Vec3) -> Vec<Vec<usize>> {
    let tris = indices.as_chunks::<3>().0;
    let mut squares: Vec<[usize; 4]> = vec![];
    for pair in tris.chunks(2) {
        let Some((a, b)) = pair.first().zip(pair.get(1)).map(|(a, b)| (a.map(|i| same[i as usize]), b.map(|i| same[i as usize]))) else { break };
        // Round it: the first, then what only the second has between the two they share.
        let Some(k) = (0..3).find(|k| !b.contains(&a[*k])) else { continue };
        let Some(other) = b.iter().find(|v| !a.contains(v)) else { continue };
        squares.push([a[k], a[(k + 1) % 3], *other, a[(k + 2) % 3]]);
    }
    // Their sides go along the lashes or across them, and two that meet in a square don't go the same way: so all of a
    // strip's fall into two kinds. Each side has two numbers, of its own kind and of the other.
    let mut of: HashMap<(usize, usize), usize> = HashMap::new();
    let mut kinds: Vec<usize> = vec![];
    fn top(kinds: &[usize], mut i: usize) -> usize {
        while kinds[i] != i {
            i = kinds[i];
        }
        i
    }
    let side = |a: usize, b: usize| (a.min(b), a.max(b));
    for q in &squares {
        let e = [0, 1, 2, 3].map(|k| *of.entry(side(q[k], q[(k + 1) % 4])).or_insert_with(|| { let n = kinds.len(); kinds.extend([n, n + 1]); n }));
        for (a, b) in [(e[0], e[1]), (e[1], e[2]), (e[2], e[3]), (e[3], e[0])] {
            for (a, b) in [(a, b + 1), (a + 1, b)] {
                let (a, b) = (top(&kinds, a), top(&kinds, b));
                kinds[b] = a;
            }
        }
    }
    // Along: more out from the eye than what crosses it.
    let mut out: HashMap<usize, (f32, f32)> = HashMap::new();
    for (e, k) in &of {
        let (a, b) = (at[e.0], at[e.1]);
        let way = ((a + b) * 0.5 - eye(e.0)).with_x(0.0).normalize_or_zero();
        let o = out.entry(top(&kinds, *k)).or_default();
        *o = (o.0 + (b - a).x.abs(), o.1 + (b - a).dot(way).abs().max((b - a).y.abs()));
    }
    let mut next: Vec<Vec<usize>> = vec![vec![]; at.len()];
    for q in &squares {
        let w = [side(q[0], q[1]), side(q[1], q[2])].map(|e| out[&top(&kinds, of[&e])]);
        let steep = |w: (f32, f32)| w.1 / (w.0 + w.1).max(1e-9);
        let along = if steep(w[0]) > steep(w[1]) { [(q[0], q[1]), (q[3], q[2])] } else { [(q[1], q[2]), (q[0], q[3])] };
        for (a, b) in along {
            if !next[a].contains(&b) {
                next[a].push(b);
                next[b].push(a);
            }
        }
    }
    let mut seen = vec![false; at.len()];
    let mut all = vec![];
    for i in (0..at.len()).filter(|i| same[*i] == *i) {
        if seen[i] || next[i].len() > 1 {
            continue;
        }
        let mut lash = vec![i];
        seen[i] = true;
        while let Some(n) = next[lash[lash.len() - 1]].iter().copied().find(|n| !seen[*n]) {
            seen[n] = true;
            lash.push(n);
        }
        let far = |i: usize| at[i].distance(eye(i));
        if far(lash[0]) > far(lash[lash.len() - 1]) {
            lash.reverse();
        }
        all.push(lash);
    }
    all.extend((0..at.len()).filter(|i| same[*i] == *i && !seen[*i]).map(|i| vec![i]));
    all
}

impl Lashes {
    /// `at` (in triangles of `indices`): where they are on somebody with these points.
    pub fn grown(prim: usize, at: &[Vec3], indices: &[u32], points: &[Vec3]) -> Lashes {
        let eyes = eyes(points);
        let lids = lids(points, 2);
        // Which are the same place, and which are next to which.
        let mut first = HashMap::new();
        let same: Vec<usize> = at.iter().enumerate().map(|(i, p)| *first.entry((*p * 1e5).round().as_ivec3()).or_insert(i)).collect();
        let mut beside: Vec<Vec<usize>> = vec![vec![]; at.len()];
        for t in indices.as_chunks::<3>().0 {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (same[t[a] as usize], same[t[b] as usize]);
                if a != b {
                    beside[a].push(b);
                    beside[b].push(a);
                }
            }
        }
        // What hangs together is on one lid.
        let mut lid = vec![usize::MAX; at.len()];
        for i in 0..at.len() {
            if same[i] != i || lid[i] != usize::MAX {
                continue;
            }
            let (mut piece, mut next) = (vec![i], 0);
            lid[i] = 0;
            while next < piece.len() {
                for b in &beside[piece[next]] {
                    if lid[*b] == usize::MAX {
                        lid[*b] = 0;
                        piece.push(*b);
                    }
                }
                next += 1;
            }
            let mean = piece.iter().map(|i| at[*i]).sum::<Vec3>() / piece.len() as f32;
            let eye = usize::from(mean.x < 0.0);
            let on = eye * 2 + usize::from(mean.y < eyes[eye].y);
            piece.iter().for_each(|i| lid[*i] = on);
        }
        let mut there: Vec<Vec<usize>> = vec![vec![]; at.len()];
        same.iter().enumerate().for_each(|(i, s)| there[*s].push(i));
        let mut of: Vec<Lash> = grid(at, indices, &same, |i| eyes[lid[same[i]] / 2]).into_iter().filter_map(|places| {
            // The first square of each lies on its lid: the lash itself begins after that.
            let (first, lid, tip) = (1.min(places.len() - 1), lid[places[0]], at[places[places.len() - 1]]);
            let begins = at[places[first]];
            let mut edge: Vec<(usize, Vec3)> = lids[lid].edge.iter().map(|(v, _)| (*v, points[*v])).collect();
            edge.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            let x = begins.x.clamp(edge.first()?.1.x, edge.last()?.1.x);
            let near: Vec<(usize, f32)> = edge.iter().map(|(v, p)| (*v, (-((p.x - x) / WIDE).powi(2)).exp())).filter(|n| n.1 > 1e-4).collect();
            let all = near.iter().map(|n| n.1).sum::<f32>();
            let corners = |places: &[usize]| places.iter().flat_map(|i| there[*i].iter().copied()).collect();
            let off = nearest(&edge.iter().map(|e| e.1).collect::<Vec<_>>(), begins) - begins;
            Some(Lash { lid, of: corners(&places[first..]), under: corners(&places[..first]), root: near.iter().map(|(v, k)| (*v, k / all)).collect(), begins, off, way: tip - begins, up: 0.0, long: 0.0, over: vec![], free: 0.0 })
        }).collect();
        // One's way is that of those round it.
        let ways: Vec<Vec3> = of.iter().map(|l| of.iter().filter(|o| o.lid == l.lid).map(|o| o.way * (-((o.begins.x - l.begins.x) / WIDE).powi(2)).exp()).sum::<Vec3>().normalize_or(Vec3::Z)).collect();
        let on = Ground::round(at, points);
        for (l, way) in of.iter_mut().zip(ways) {
            (l.long, l.way, l.up) = (l.way.length(), way, way.y.clamp(-1.0, 1.0).asin());
            if l.lid % 2 == 0 {
                l.over = on.near().iter().copied().filter(|v| (points[*v].x - l.begins.x).abs() < BESIDE && points[*v].y > l.begins.y).collect();
            }
            l.free = l.room(l.begins, points);
        }
        let goes = shut(points).map(|g| g.into_iter().collect::<HashMap<usize, Vec3>>());
        let lids = lids.iter().enumerate().map(|(i, l)| {
            let mut t = Turns { eye: l.eye, middle: l.edge.iter().map(|e| e.0).filter(|v| (points[*v].x - eyes[l.eye].x).abs() < 0.005).collect(), shut: None };
            t.shut = Some(t.round(&eyes, |v| points[v], |v| points[v] + goes[l.eye].get(&v).copied().unwrap_or_default())).filter(|k| i % 2 == 0 && *k > 0.1);
            t
        }).collect();
        Lashes { prim, on, lids, of }
    }

    /// Put them where they are as the skin goes from `was` to `now`. `at` is where they were.
    pub fn go(&self, was: &[Vec3], now: &[Vec3], at: &mut [Vec3]) {
        let eyes = eyes(was);
        // How far each lid goes round the eye, and how much of that is shut.
        let goes: Vec<(f32, f32)> = self.lids.iter().map(|l| {
            let round = l.round(&eyes, |v| was[v], |v| now[v]);
            (round, l.shut.map_or(0.0, |all| (round / all).clamp(0.0, 1.0)))
        }).collect();
        // As an upper one comes down on the lower they come to lie on that, and not in it; its own go in under them.
        let laid: Vec<f32> = goes.iter().map(|g| { let k = ((g.1 - 0.3) / 0.6).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }).collect();
        let mut much = vec![(Vec3::Z, 0.0); at.len()];
        // Where each begins now, and how far down the skin that came lower over it presses it.
        let begin: Vec<(Vec3, f32)> = self.of.iter().map(|l| {
            let from = l.begins + l.off * goes[l.lid].1 + l.root.iter().map(|(v, k)| (now[*v] - was[*v]) * *k).sum::<Vec3>();
            (from, l.free - l.room(from, now))
        }).collect();
        for (l, (from, _)) in self.of.iter().zip(&begin) {
            let (round, shut) = goes[l.lid];
            let pressed = self.of.iter().zip(&begin).filter(|o| o.0.lid == l.lid).map(|(o, (_, by))| by * (-((o.begins.x - l.begins.x) / BESIDE).powi(2)).exp()).fold(0.0, f32::max);
            let down = if shut > 0.0 { (shut * (l.up + DOWN)).max(pressed) } else { round * RAISED + pressed };
            let turn = Quat::from_axis_angle(Vec3::Y.cross(l.way).normalize_or(Vec3::X), down);
            let left = if l.lid % 2 == 1 { 1.0 - laid[l.lid - 1] } else { 1.0 };
            l.of.iter().for_each(|i| at[*i] = *from + turn * (at[*i] - l.begins) * left);
            l.under.iter().for_each(|i| at[*i] = *from + turn * (at[*i] - l.begins) * left * (1.0 - shut));
            if laid[l.lid] > 0.0 {
                let out = |p: Vec3| (p - eyes[self.lids[l.lid].eye]).normalize_or(Vec3::Z);
                l.of.iter().for_each(|i| much[*i] = (out(at[*i]), laid[l.lid]));
                l.under.iter().for_each(|i| much[*i] = (out(at[*i]), laid[l.lid].powi(4)));
            }
        }
        if laid.iter().any(|k| *k > 0.0) {
            self.on.lift(at.iter_mut().zip(much).filter(|x| x.1.1 > 0.0).map(|(p, (way, k))| (p, way, k)), now, LAID);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All there are to wear are strips of the same squares: thirteen lashes over an eye, and twelve under it.
    #[test]
    fn lashes_hang_from_the_edge_of_a_shut_eye_and_the_lower_ones_are_gone() {
        for id in ["eyelashes01", "eyelashes02", "eyelashes03", "eyelashes04"] {
            let mut doc = crate::newcomer();
            doc.settings.set("gnm_smile", 0.0);
            doc.wear.put("lashes", Some(id));
            let mut s = crate::Somebody::new(doc.settings);
            s.set(doc.settings, &doc.wear, &[], std::path::Path::new(""));
            let prim = s.human.parts().iter().position(|p| *p == "lashes").unwrap();
            let (p, was) = (&s.human.model.meshes[0].prims[prim], s.at_rest());
            let lashes = Lashes::grown(prim, &p.positions, &p.indices, was);
            assert_eq!([0, 1, 2, 3].map(|lid| lashes.of.iter().filter(|l| l.lid == lid).count()), [13, 12, 13, 12], "{id}");
            let mut now = was.to_vec();
            shut(was).iter().flatten().for_each(|(v, d)| now[*v] += *d);
            let mut at = p.positions.clone();
            lashes.go(was, &now, &mut at);
            for l in &lashes.of {
                let (x, from, tip) = (l.begins.x * 1000.0, at[l.of[0]], at[l.of[l.of.len() - 1]]);
                if l.lid % 2 == 1 {
                    assert!(from.distance(tip) < 1e-4, "{id}: one under the eye at {x:.0} mm is still there");
                    continue;
                }
                let mut places: Vec<Vec3> = l.of.iter().map(|i| p.positions[*i]).collect();
                places.dedup_by(|a, b| a.distance(*b) < 1e-5);
                assert_eq!(places.len(), 4, "{id}, at {x:.0} mm");
                // The shortest, beside the nose, only don't point up.
                assert!(from.y - tip.y > if l.long > 0.003 { 0.12 * l.long } else { 0.0 }, "{id}: at {x:.0} mm one of {:.1} mm hangs only {:.1}", l.long * 1000.0, (from.y - tip.y) * 1000.0);
                // It begins at the lid's edge.
                let edge = lashes.lids[l.lid].middle.iter().map(|v| now[*v].y).sum::<f32>() / lashes.lids[l.lid].middle.len() as f32;
                assert!((from.y - edge).abs() < 0.004, "{id}: at {x:.0} mm it begins {:.1} mm from the edge", (from.y - edge) * 1000.0);
            }
        }
    }
}
