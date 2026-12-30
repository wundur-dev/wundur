//! Shut eyes, as another shape of the skin and the lashes: 0 is the face at rest, 1 is shut.
//!
//! It is worked out from the face as it is, whatever its sliders say. In each column across an
//! eye the lids' edges are found by looking out from the middle of the eyeball; then the lids
//! turn about the eyeball until they meet. The upper does most of it, as in life, and the line
//! where they meet rises half way up at both corners. The brows, the nose and the cheeks stay.

use wundur_render::glam::{DMat4, DVec4, Vec2, Vec3};
use wundur_render::gltf::{Prim, Shape};

use crate::hairdo::smooth;

/// What the shape is called in a file.
pub const NAME: &str = "Blink";

/// Where the lids meet before the pupil, from the lower lid at rest (0) to the upper (1).
const MEET: f32 = 0.18;
/// How far from its edge each lid's skin still moves (radians): up, and down.
const UP: f32 = 0.66;
const DOWN: f32 = 0.45;
/// The upper lid comes out from under its crease: its edge goes all the way (as thick as it is, radians),
/// the crease little of it. The skin is still where it is this far off the ball (in its radii).
const EDGE: f32 = 0.045;
const CREASE: i32 = 3;
const BROW: f32 = 1.55;
/// How far its lashes turn over, beside how far it goes itself.
const LASHES: f32 = 2.3;
/// How much of its edge goes behind the lower lid's (radians).
const SEEN: f32 = 0.08;
/// Columns across an eye, and how far to each side they go (in eyeballs' radii).
const COLUMNS: usize = 97;
const WIDE: f32 = 1.5;
/// Columns the edges are evened over, and how many the movement fades out over past a corner.
const EVEN: usize = 5;
const FADE: f32 = 9.0;
/// How far each lid goes past where they meet, so that no line of light is left (radians).
const OVER: f32 = 0.03;
/// How far off the eyeball the skin stays (metres).
const CLEAR: f32 = 0.0005;

type Tri = [Vec3; 3];

/// One eye: its ball, and by column how the lids are and go.
struct Eye {
    c: Vec3,
    r: f32,
    /// How high the lower and the upper lid's edge are (angles up from straight ahead), and how
    /// far up the lower goes and the upper (down is negative). Then how far above its edge the upper
    /// lid's skin still moves.
    lids: Vec<[f32; 5]>,
    ball: Vec<Tri>,
}

/// The ball that fits `points` best: its middle and radius.
fn ball(points: &[Vec3]) -> Option<(Vec3, f32)> {
    let mid = points.iter().sum::<Vec3>() / points.len().max(1) as f32;
    let (mut m, mut v) = (DMat4::ZERO, DVec4::ZERO);
    // In centimetres, for even numbers.
    for p in points.iter().map(|p| ((*p - mid) * 100.0).as_dvec3()) {
        let row = (p * 2.0).extend(1.0);
        m += DMat4::from_cols(row * row.x, row * row.y, row * row.z, row * row.w);
        v += row * p.length_squared();
    }
    if points.len() < 4 || m.determinant().abs() < 1e-9 {
        return None;
    }
    let s = m.inverse() * v;
    let c = s.truncate();
    Some((mid + c.as_vec3() / 100.0, (s.w + c.length_squared()).max(0.0).sqrt() as f32 / 100.0))
}

/// How high a place is seen from the eye's middle, by how far forward and up it is.
fn angle(forward: f32, up: f32) -> f32 {
    up.atan2(forward)
}

/// The angles no skin is at in the column at `x`: the widest run of them, wider than `least`.
pub(crate) fn gap(skin: &[Tri], c: Vec3, x: f32, least: f32) -> Option<(f32, f32)> {
    const SEEN: f32 = 60.0f32.to_radians();
    let mut covered: Vec<(f32, f32)> = skin
        .iter()
        .filter_map(|t| {
            // Where the column's plane cuts it.
            let mut ends: Vec<Vec2> = vec![];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if (a.x < x) != (b.x < x) {
                    let p = a.lerp(b, (x - a.x) / (b.x - a.x));
                    ends.push(Vec2::new(p.z - c.z, p.y - c.y));
                }
            }
            let [mut a, mut b] = <[Vec2; 2]>::try_from(ends).ok()?;
            if a.x <= 0.0 && b.x <= 0.0 {
                return None;
            }
            // Only what is in front.
            if a.x < 0.0 {
                a = a.lerp(b, a.x / (a.x - b.x));
            } else if b.x < 0.0 {
                b = b.lerp(a, b.x / (b.x - a.x));
            }
            let (a, b) = (angle(a.x, a.y), angle(b.x, b.y));
            Some((a.min(b), a.max(b)))
        })
        .collect();
    covered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut to, mut best) = (-SEEN, None::<(f32, f32)>);
    for (lo, hi) in covered.into_iter().chain([(SEEN, SEEN)]) {
        let lo = lo.min(SEEN);
        if lo - to > least && best.is_none_or(|b| lo - to > b.1 - b.0) {
            best = Some((to, lo));
        }
        to = to.max(hi);
    }
    best
}

/// How far above the upper lid's edge (`hi`) the skin in the column at `x` is off the ball: from there on
/// it is the brow's.
fn brow(skin: &[Tri], c: Vec3, r: f32, x: f32, hi: f32) -> f32 {
    let cut = |t: &Tri| -> Vec<Vec2> { (0..3).filter_map(|k| { let (a, b) = (t[k], t[(k + 1) % 3]); ((a.x < x) != (b.x < x)).then(|| { let p = a.lerp(b, (x - a.x) / (b.x - a.x)); Vec2::new(p.z - c.z, p.y - c.y) }) }).collect() };
    skin.iter().filter_map(|t| <[Vec2; 2]>::try_from(cut(t)).ok()).flat_map(|[a, b]| [a, (a + b) * 0.5, b]).filter(|p| p.x > 0.0 && p.length() > BROW * r).map(|p| angle(p.x, p.y) - hi).filter(|a| *a > 0.0).fold(UP, f32::min).max(0.2)
}

/// `v` evened over the columns beside each.
fn evened(v: &[f32]) -> Vec<f32> {
    let half = (EVEN / 2) as isize;
    let share = |k: isize| 0.5 + 0.5 * (std::f32::consts::PI * k as f32 / (half + 1) as f32).cos();
    let all: f32 = (-half..=half).map(share).sum();
    (0..v.len() as isize).map(|i| (-half..=half).map(|k| v[(i + k).clamp(0, v.len() as isize - 1) as usize] * share(k)).sum::<f32>() / all).collect()
}

/// How far along `way` (from its middle) the eyeball's surface is.
pub(crate) fn surface(ball: &[Tri], c: Vec3, way: Vec3) -> f32 {
    ball.iter()
        .filter_map(|[a, b, d]| {
            let (e1, e2, o) = (*b - *a, *d - *a, c - *a);
            let h = way.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-14 {
                return None;
            }
            let q = o.cross(e1);
            let (u, v, t) = (o.dot(h) / det, way.dot(q) / det, e2.dot(q) / det);
            (u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 && t > 0.0).then_some(t)
        })
        .fold(0.0, f32::max)
}

impl Eye {
    /// The eye on their left (`side` 1) or right (-1); none when no opening is found.
    fn new(skin: &[Tri], eyes: &[Tri], side: f32) -> Option<Eye> {
        let ball_: Vec<Tri> = eyes.iter().filter(|t| t[0].x * side > 0.0).copied().collect();
        let (c, r) = ball(&ball_.iter().flatten().copied().collect::<Vec<_>>())?;
        let near: Vec<Tri> = skin.iter().filter(|t| t.iter().any(|p| (*p - c).abs().max_element() < 3.0 * r)).copied().collect();
        let found: Vec<Option<(f32, f32)>> = (0..COLUMNS).map(|i| gap(&near, c, Self::x(c, r, i), 0.009)).collect();
        // The one before the pupil, and as far to each side as it goes on: not a gap by the nose.
        let mid = (0..COLUMNS).filter(|i| found[*i].is_some()).min_by_key(|i| i.abs_diff(COLUMNS / 2))?;
        let on = |i: usize, j: usize| matches!((found[i], found[j]), (Some(a), Some(b)) if a.1.min(b.1) > a.0.max(b.0));
        let (mut a, mut b) = (mid, mid);
        while a > 0 && on(a - 1, a) {
            a -= 1;
        }
        while b + 1 < COLUMNS && on(b + 1, b) {
            b += 1;
        }
        let mut of: [Vec<f32>; 5] = Default::default();
        for i in 0..COLUMNS {
            let (lo, hi) = found[i.clamp(a, b)].expect("an opening from corner to corner");
            let t = ((i as f32 - a as f32) / (b - a).max(1) as f32).clamp(0.0, 1.0);
            let meet = lo + (MEET + (0.5 - MEET) * (2.0 * t - 1.0).abs().powi(3)) * (hi - lo);
            // Past the corners it fades out over a few millimetres.
            let past = (a as f32 - i as f32).max(i as f32 - b as f32).max(0.0);
            let k = 1.0 - smooth(0.0, FADE, past);
            for (v, x) in of.iter_mut().zip([lo, hi, (meet - lo + OVER) * k, (meet - hi - OVER) * k, brow(&near, c, r, Self::x(c, r, i), hi)]) {
                v.push(x);
            }
        }
        let mut of = of.map(|v| evened(&v));
        for _ in 0..4 {
            of[4] = evened(&of[4]);
        }
        Some(Eye { c, r, lids: (0..COLUMNS).map(|i| [0, 1, 2, 3, 4].map(|k| of[k][i])).collect(), ball: ball_ })
    }

    fn x(c: Vec3, r: f32, column: usize) -> f32 {
        c.x + WIDE * r * (column as f32 / (COLUMNS - 1) as f32 * 2.0 - 1.0)
    }

    /// The lids at `x`: see [`Eye::lids`].
    fn at(&self, x: f32) -> [f32; 5] {
        let t = (((x - self.c.x) / (WIDE * self.r) + 1.0) * 0.5 * (COLUMNS - 1) as f32).clamp(0.0, (COLUMNS - 1) as f32);
        let (i, k) = ((t as usize).min(COLUMNS - 2), t.fract());
        let k = if t as usize > i { 1.0 } else { k };
        [0, 1, 2, 3, 4].map(|n| self.lids[i][n] + (self.lids[i + 1][n] - self.lids[i][n]) * k)
    }

    /// How far a place turns up about the ball when the eye shuts. `whole`: it is on the upper
    /// (or lower) lid's lashes, which go as its edge does.
    fn turn(&self, p: Vec3, whole: Option<bool>) -> f32 {
        let d = p - self.c;
        let far = Vec2::new(d.y, d.z).length();
        if d.z <= 0.0 || d.x.abs() >= WIDE * self.r || far >= 2.2 * self.r {
            return 0.0;
        }
        let (a, [lo, hi, up, down, top]) = (angle(d.z, d.y), self.at(p.x));
        if let Some(upper) = whole {
            return if upper { down } else { up };
        }
        let above = a > (lo + hi) * 0.5;
        let off = if above { a - hi } else { lo - a };
        // The lids lie close on the ball; the nose and the brow don't.
        let close = 1.0 - smooth(1.35, 1.7, far / self.r) * smooth(0.0, 0.12, off);
        close * if above { down * (1.0 - smooth(EDGE, top, off)).powi(CREASE) } else { up * (1.0 - smooth(0.0, DOWN, off)) }
    }

    /// Whether a place is on the upper lid, not the lower.
    fn upper(&self, p: Vec3) -> bool {
        let [lo, hi, ..] = self.at(p.x);
        angle(p.z - self.c.z, p.y - self.c.y) > (lo + hi) * 0.5
    }

    /// Where the skin still isn't shut when it is like `skin`, the upper lid goes further: the
    /// mesh is straight between its corners, and its edges aren't where the columns say. Whether
    /// anything was open.
    fn close(&mut self, skin: &[Tri]) -> bool {
        let near: Vec<Tri> = skin.iter().filter(|t| t.iter().any(|p| (*p - self.c).abs().max_element() < 3.0 * self.r)).copied().collect();
        let left: Vec<f32> = (0..COLUMNS).map(|i| gap(&near, self.c, Self::x(self.c, self.r, i), 1e-4).map_or(0.0, |(lo, hi)| {
            // By the nose there is another gap, which is none of the lids'.
            let [l, h, ..] = self.lids[i];
            if hi < l - 0.1 || lo > h + 0.1 { 0.0 } else { (hi - lo).min(0.2) }
        })).collect();
        // What is beside it goes along, as it is on the same triangles.
        for i in 0..COLUMNS {
            let more = (0..COLUMNS).map(|j| left[j] * (1.0 - smooth(3.0, 9.0, i.abs_diff(j) as f32))).fold(0.0, f32::max);
            if more > 0.0 {
                self.lids[i][3] -= more * 1.1 + 0.003;
            }
        }
        left.iter().any(|l| *l > 0.0)
    }

    /// `p` turned up about the ball.
    fn turned(&self, p: Vec3, by: f32) -> Vec3 {
        let (d, (s, k)) = (p - self.c, by.sin_cos());
        self.c + Vec3::new(d.x, d.y * k + d.z * s, d.z * k - d.y * s)
    }

    /// Where a place is when the eye is shut. A shape is gone to in a straight line, which
    /// cuts across the ball: it ends far enough out that nowhere on the way is in it.
    fn shut(&self, p: Vec3, by: f32) -> Vec3 {
        let (d, to) = (p - self.c, self.turned(p, by) - self.c);
        let off = |q: Vec3| q.length() - surface(&self.ball, self.c, q.normalize_or(Vec3::Z));
        // What is behind the ball's front already stays there.
        let was = off(d);
        if was < 0.0 {
            return self.c + to;
        }
        let keep = was.min(CLEAR);
        let more = [0.25, 0.5, 0.75, 1.0].map(|t| (keep - off(d.lerp(to, t))) / t).into_iter().fold(0.0, f32::max);
        self.c + to + to.normalize_or(Vec3::Z) * more
    }

    fn moved(&self, p: Vec3) -> Option<Vec3> {
        let by = self.turn(p, None);
        (by.abs() > 1e-4).then(|| self.shut(p, by))
    }
}

/// The place on a triangle nearest to `p`, as shares of its corners, and how far that is.
fn nearest(p: Vec3, [a, b, c]: Tri) -> (Vec3, f32) {
    let n = (b - a).cross(c - a);
    let area = n.length_squared().max(1e-18);
    let k = Vec3::new((b - p).cross(c - p).dot(n), (c - p).cross(a - p).dot(n), (a - p).cross(b - p).dot(n)) / area;
    if k.min_element() >= 0.0 {
        return (k, p.distance(a * k.x + b * k.y + c * k.z));
    }
    // Else on one of its sides.
    let side = |a: Vec3, b: Vec3| ((p - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
    let (x, y, z) = (side(a, b), side(b, c), side(c, a));
    [Vec3::new(1.0 - x, x, 0.0), Vec3::new(0.0, 1.0 - y, y), Vec3::new(z, 0.0, 1.0 - z)].map(|k| (k, p.distance(a * k.x + b * k.y + c * k.z))).into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

/// Which way each place faces, by the triangles round it.
pub(crate) fn normals(at: &[Vec3], tris: &[[usize; 3]]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; at.len()];
    for t in tris {
        let x = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]);
        t.iter().for_each(|v| n[*v] += x);
    }
    n.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}

/// A face's lids, to shut them, and to tell what goes with them. `at`: where each place of the skin is.
pub(crate) struct Lids<'a> {
    at: &'a [Vec3],
    /// The head's triangles, by place.
    head: Vec<[usize; 3]>,
    /// Where each place is when they are shut.
    to: Vec<Vec3>,
    both: Vec<Eye>,
    /// The skin near each lid's edge, for what grows there: their left eye's lower and upper lid, then
    /// their right's.
    rims: [Vec<[usize; 3]>; 4],
}

impl<'a> Lids<'a> {
    /// None when no eyes are found. `tris`: the skin's triangles, also those not drawn.
    pub fn new(at: &'a [Vec3], tris: &[[usize; 3]], eyes: &[Tri]) -> Option<Lids<'a>> {
        // Only the head matters.
        let low = eyes.iter().flatten().map(|p| p.y).fold(f32::MAX, f32::min) - 0.06;
        let head: Vec<[usize; 3]> = tris.iter().filter(|t| t.iter().any(|v| at[*v].y > low)).copied().collect();
        let solid: Vec<Tri> = head.iter().map(|t| t.map(|v| at[v])).collect();
        let mut both: Vec<Eye> = [1.0, -1.0].into_iter().map(|side| Eye::new(&solid, eyes, side)).collect::<Option<_>>()?;
        let shut = |both: &[Eye]| -> Vec<Vec3> { at.iter().map(|p| if p.y > low { both[usize::from(p.x < 0.0)].moved(*p).unwrap_or(*p) } else { *p }).collect() };
        let mut to = shut(&both);
        for _ in 0..6 {
            let now: Vec<Tri> = head.iter().map(|t| t.map(|v| to[v])).collect();
            if !both.iter_mut().map(|e| e.close(&now)).fold(false, |a, b| a | b) {
                break;
            }
            to = shut(&both);
        }
        let eye = |p: Vec3| &both[usize::from(p.x < 0.0)];
        let mut rims: [Vec<[usize; 3]>; 4] = Default::default();
        for t in &head {
            let e = eye(at[t[0]]);
            let up = e.upper(at[t[0]]);
            let rim = t.iter().all(|v| {
                let (p, [lo, hi, ..]) = (at[*v], e.at(at[*v].x));
                let a = angle(p.z - e.c.z, p.y - e.c.y);
                p.z > e.c.z && (p - e.c).length() < 1.6 * e.r && e.upper(p) == up && if up { a < hi + 0.2 } else { a > lo - 0.2 }
            });
            if rim {
                rims[usize::from(at[t[0]].x < 0.0) * 2 + usize::from(up)].push(*t);
            }
        }
        Some(Lids { at, head, to, both, rims })
    }

    fn eye(&self, p: Vec3) -> &Eye {
        &self.both[usize::from(p.x < 0.0)]
    }

    /// Where on a lid's edge each of these is nearest to: three places and their shares. `upper`: on
    /// which lid (None: the one it is before).
    pub fn beside(&self, points: &[Vec3], upper: Option<bool>) -> Vec<Option<([usize; 3], Vec3)>> {
        points.iter().map(|p| {
            let up = upper.unwrap_or_else(|| self.eye(*p).upper(*p));
            self.rims[usize::from(p.x < 0.0) * 2 + usize::from(up)].iter().map(|t| (nearest(*p, t.map(|v| self.at[v])), t)).min_by(|a, b| a.0.1.total_cmp(&b.0.1)).map(|((k, _), t)| (*t, k))
        }).collect()
    }

    /// How far each place of the skin goes as they shut.
    pub fn by(&self) -> Vec<Vec3> {
        self.to.iter().zip(self.at).map(|(to, at)| *to - *at).collect()
    }

    /// How far a place on the eyes in the lids' shade goes with them as they shut. `upper`: how far with
    /// the upper lid, not the lower.
    pub fn shade(&self, p: Vec3, upper: f32) -> Vec3 {
        let e = self.eye(p);
        let [lower, upper_] = [false, true].map(|u| e.turn(p, Some(u)));
        e.shut(p, lower + (upper_ - lower) * upper) - p
    }

    /// The shape of the skin with its eyes shut, and of the lashes. `places`: which place each of the
    /// skin's vertices is at (several share one along a seam).
    pub fn shut(&self, skin: &Prim, places: &[usize], lashes: Option<&Prim>) -> (Shape, Option<Shape>) {
        let (at, to) = (self.at, &self.to);
        let (was, is) = (normals(at, &self.head), normals(to, &self.head));
        // Added to the normals it has at rest, which may be evened out.
        let turned = skin.normals.as_ref().map(|rest| places.iter().zip(rest).map(|(v, n)| if was[*v] == is[*v] { Vec3::ZERO } else { (*n + is[*v] - was[*v]).normalize_or(*n) - *n }).collect());
        let body = Shape { name: NAME.into(), positions: places.iter().map(|v| to[*v] - at[*v]).collect(), normals: turned };
        (body, lashes.map(|l| self.lashes(l)))
    }

    fn lashes(&self, l: &Prim) -> Shape {
        // Each lash goes with the lid it grows from, told by what hangs together.
        let mut root: Vec<usize> = (0..l.positions.len()).collect();
        fn find(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        for t in l.indices.as_chunks::<3>().0 {
            for k in [1, 2] {
                let (a, b) = (find(&mut root, t[0] as usize), find(&mut root, t[k] as usize));
                root[a] = b;
            }
        }
        let of: Vec<usize> = (0..root.len()).map(|i| find(&mut root, i)).collect();
        let mut high = vec![0.0f32; of.len()];
        for (i, p) in l.positions.iter().enumerate() {
            let (e, [lo, hi, ..]) = (self.eye(*p), self.eye(*p).at(p.x));
            high[of[i]] += angle(p.z - e.c.z, p.y - e.c.y) - (lo + hi) * 0.5;
        }
        // Where each grows: the nearest place along it that is at the lid.
        let at = |i: usize| {
            let (p, up) = (l.positions[i], high[of[i]] > 0.0);
            let (e, [lo, hi, ..]) = (self.eye(p), self.eye(p).at(p.x));
            // At the lid's edge, straight above or below it: on the upper one where it still is seen
            // when it is shut.
            let edge = e.turned(p, if up { hi + SEEN } else { lo } - angle(p.z - e.c.z, p.y - e.c.y));
            self.beside(&[p, edge], Some(up))
        };
        let on: Vec<_> = (0..of.len()).map(at).collect();
        let mix = |of: &[Vec3], (t, k): ([usize; 3], Vec3)| of[t[0]] * k.x + of[t[1]] * k.y + of[t[2]] * k.z;
        let near = |i: usize| on[i][0].is_some_and(|o| l.positions[i].distance(mix(self.at, o)) < 0.07 * self.eye(l.positions[i]).r);
        let mut root: Vec<(f32, usize)> = (0..of.len()).map(|i| (if near(i) { 0.0 } else { f32::MAX }, i)).collect();
        for _ in 0..12 {
            for t in l.indices.as_chunks::<3>().0 {
                for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)].map(|(a, b)| (t[a] as usize, t[b] as usize)) {
                    let far = root[a].0 + l.positions[a].distance(l.positions[b]);
                    if far < root[b].0 {
                        root[b] = (far, root[a].1);
                    }
                }
            }
        }
        // It goes there with the lid, and the upper lid's turn over to lie on the lower one's.
        let turn = |i: usize| {
            let (p, up) = (l.positions[root[i].1], high[of[i]] > 0.0);
            let by = self.eye(p).turn(p, Some(up));
            (by, if up { by * LASHES } else { by })
        };
        let to: Vec<Vec3> = l.positions.iter().enumerate().map(|(i, p)| {
            let (e, (by, over), from) = (self.eye(*p), turn(i), l.positions[root[i].1]);
            let round = |d: Vec3, by: f32| e.turned(e.c + d, by) - e.c;
            let base = on[root[i].1][1].map_or_else(|| e.turned(from, by), |o| mix(&self.to, o) + round(from - mix(self.at, o), by));
            base + round(*p - from, over) - *p
        }).collect();
        let normals = l.normals.as_ref().map(|n| {
            n.iter().enumerate().map(|(i, n)| {
                let (s, k) = turn(i).1.sin_cos();
                Vec3::new(n.x, n.y * k + n.z * s, n.z * k - n.y * s) - *n
            }).collect()
        });
        Shape { name: NAME.into(), positions: to, normals }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Human, Settings};

    /// How many places on the eyeballs are seen past the skin with this much of the shape on it,
    /// from the front, the sides, above and below.
    pub(crate) fn seen(skin: &Prim, eyes: &Prim, much: f32) -> usize {
        let shape = &skin.shapes[0].positions;
        let tris = |p: &Prim, at: &[Vec3]| -> Vec<Tri> { p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| at[i as usize])).collect() };
        let at: Vec<Vec3> = skin.positions.iter().zip(shape).map(|(p, d)| *p + *d * much).collect();
        let mut seen = 0;
        for side in [1.0, -1.0] {
            let ball_: Vec<Tri> = tris(eyes, &eyes.positions).into_iter().filter(|t| t[0].x * side > 0.0).collect();
            let (c, r) = ball(&ball_.iter().flatten().copied().collect::<Vec<_>>()).unwrap();
            let near: Vec<Tri> = tris(skin, &at).into_iter().filter(|t| t.iter().any(|p| (*p - c).length() < 7.0 * r)).collect();
            for (yaw, pitch) in [(0.0f32, 0.0f32), (0.0, -35.0), (0.0, 25.0), (45.0, 0.0), (-45.0, 0.0), (40.0, -30.0), (-40.0, -30.0)] {
                let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
                let way = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
                seen += ball_.iter().filter(|t| {
                    let p = (t[0] + t[1] + t[2]) / 3.0;
                    (p - c).normalize().dot(way) > 0.2 && surface(&near, p, way) == 0.0
                }).count();
            }
        }
        seen
    }

    fn of(settings: Settings) -> Human {
        let mut h = Human::new(settings);
        h.learn_blink();
        h
    }

    fn eyes(h: &Human) -> &Prim {
        &h.model.meshes[0].prims[1 + h.slots().position(|s| s == "eyes").unwrap()]
    }

    /// Whatever the sliders say, the lids meet.
    #[test]
    fn eyes_shut_on_every_face() {
        let d = Settings::default();
        for (i, s) in [
            d,
            d.with("eye_open", 1.0).with("eye_size", 1.0).with("eye_tilt", 1.0),
            d.with("eye_open", -1.0).with("lid_heavy", 1.0),
            d.with("asian", 1.0).with("eye_fold", 1.0).with("eye_tilt", -1.0),
            d.with("eye_size", -1.0).with("eye_height", 1.0).with("weight", 0.9).with("age", 60.0),
            d.with("stylized", 1.0),
            d.with("toon_eyes", 1.0).with("toon_jaw", 1.0).with("toon_nose", 1.0).with("masculine", 1.0),
            d.with("toon_eyes", -1.0).with("toon_jaw", -1.0).with("toon_nose", -1.0),
            d.with("masculine", 1.0),
            d.with("masculine", 1.0).with("brow_ridge", 1.0).with("lid_heavy", 1.0).with("age", 60.0),
            crate::kinds::tests::cartoon("film", d),
            crate::kinds::tests::cartoon("film", d.with("masculine", 1.0).with("asian", 1.0)),
            crate::kinds::tests::cartoon("saturday", d.with("eye_tilt", 0.8).with("eye_size", 0.4)),
            crate::kinds::tests::cartoon("saturday", d.with("masculine", 1.0).with("age", 65.0)),
        ].into_iter().enumerate() {
            let h = of(s);
            let skin = &h.model.meshes[0].prims[0];
            let (open, half, shut) = (seen(skin, eyes(&h), 0.0), seen(skin, eyes(&h), 0.5), seen(skin, eyes(&h), 1.0));
            assert!(open > half && half > 0, "{i}: {open} {half}");
            assert_eq!(shut, 0, "{i}");
        }
    }

    /// Nothing but the lids moves, the upper far more than the lower, and at rest it is the face
    /// it was.
    #[test]
    fn only_the_lids_move() {
        let was = Human::new(Settings::default());
        let h = of(Settings::default());
        let (a, skin) = (&was.model.meshes[0].prims[0], &h.model.meshes[0].prims[0]);
        assert!(a.positions == skin.positions && a.normals == skin.normals);
        let ball_ = ball(&eyes(&h).positions.iter().filter(|p| p.x > 0.0).copied().collect::<Vec<_>>()).unwrap();
        let (c, r) = ball_;
        let (mut up, mut down) = (0.0f32, 0.0f32);
        for (p, d) in skin.positions.iter().zip(&skin.shapes[0].positions) {
            if d.length() > 1e-4 {
                let off = *p - Vec3::new(c.x * p.x.signum(), c.y, c.z);
                assert!(off.length() < 2.0 * r, "{p} is {} balls away", off.length() / r);
                (up, down) = (up.max(d.y), down.max(-d.y));
            }
        }
        assert!(down > 2.5 * up && up > 0.0, "{down} {up}");
        // The way it faces turns with it, and stays a direction.
        let turned = skin.shapes[0].normals.as_ref().unwrap();
        assert!(skin.normals.as_ref().unwrap().iter().zip(turned).all(|(n, d)| ((*n + *d).length() - 1.0).abs() < 1e-3));
        assert!(turned.iter().any(|d| d.length() > 0.2));
    }

    /// Looking at it shut is no part of the face, and it is worked out again for another.
    #[test]
    fn looking_at_it_shut_changes_no_setting() {
        let mut h = Human::new(Settings::default());
        let (settings, open) = (*h.settings(), h.pose(None));
        h.shut_eyes(1.0);
        assert!(*h.settings() == settings && h.pose(None).pos != open.pos);
        let first = h.model.meshes[0].prims[0].shapes[0].positions.clone();
        h.set(settings.with("eye_open", 1.0));
        h.shut_eyes(1.0);
        assert!(h.model.meshes[0].prims[0].shapes[0].positions != first);
        h.set(settings);
        h.shut_eyes(0.0);
        assert!(h.pose(None).pos == open.pos);
    }
}
