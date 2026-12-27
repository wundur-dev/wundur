//! Clothes Wundur cuts itself, on the body as it is: front and back panels, sleeves and legs of
//! even rows, laid round it as a tailor would. Nothing is stored but how they are to be
//! ([`Cut`]), so they fit any shape.
//!
//! Round a part of the body, cloth goes straight from what stands out to what stands out (the
//! outline of a slice, pulled tight like a string), with some room; and down it, it falls from
//! what holds it up. How much room, and how straight it falls, is what makes it tight, regular or
//! baggy: each is worked out as a shape of its own, and what is asked for lies between two.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use wundur_render::glam::{Vec2, Vec3, Vec3Swizzles, Vec4};

use crate::data::Body;
use crate::doc::{Cut, Front, Neck};

/// The body to cut for, in metres.
pub(crate) struct Figure {
    at: Vec<Vec3>,
    out: Vec<Vec3>,
    joints: Vec<Vec3>,
    /// All over the skin and what is worn on it already: a place and what it is part of.
    points: Vec<Point>,
    /// How many of those are skin.
    skin: usize,
    /// What is worn, by triangles: the corners, and for each what holds it and how much it is
    /// an arm's.
    worn: Vec<[Held; 3]>,
}

#[derive(Clone, Copy)]
struct Held {
    at: Vec3,
    bones: [u16; 4],
    weights: Vec4,
    arm: f32,
}

#[derive(Clone, Copy)]
struct Point {
    at: Vec3,
    /// Of the arms, the feet, the head and neck.
    arm: f32,
    foot: f32,
    head: f32,
}

/// Parts of the body by position: arm, leg, foot, head.
fn parts() -> &'static [[f32; 4]] {
    static PARTS: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();
    PARTS.get_or_init(|| {
        let body = Body::get();
        let of: Vec<Option<usize>> = (body.joints.iter())
            .map(|j| {
                let n = j.name.as_str();
                let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
                if has(&["Foot", "Toe"]) { Some(2) } else if has(&["Leg"]) { Some(1) } else if has(&["Arm", "Hand"]) { Some(0) } else if has(&["Head", "Neck", "Eye", "Jaw"]) { Some(3) } else { None }
            })
            .collect();
        body.bones.iter().zip(&body.weights).map(|(b, w)| {
            let mut p = [0.0; 4];
            b.iter().zip(w.to_array()).for_each(|(b, w)| if let Some(k) = of[*b as usize] { p[k] += w });
            p
        }).collect()
    })
}

/// What something held by these bones is part of, as [`parts`].
pub(crate) fn held_by(bones: &[u16; 4], weights: Vec4) -> [f32; 4] {
    let mut p = [0.0; 4];
    for (b, w) in bones.iter().zip(weights.to_array()) {
        let n = Body::get().joints[*b as usize].name.as_str();
        if n.contains("Leg") { p[1] += w } else if n.contains("Arm") || n.contains("Hand") { p[0] += w } else if n.contains("Neck") || n.contains("Head") { p[3] += w }
    }
    p
}

/// How much a position of the body is an arm's.
pub(crate) fn on_arm(v: usize) -> f32 {
    parts()[v][0]
}

impl Figure {
    /// From the body's positions and which way is out at each.
    pub(crate) fn new(at: &[Vec3], out: Vec<Vec3>) -> Figure {
        let body = Body::get();
        let skin = &body.parts[0];
        let mut f = Figure { at: at.to_vec(), out, joints: body.joints.iter().map(|j| j.head.iter().map(|v| at[*v]).sum::<Vec3>() / j.head.len() as f32).collect(), points: vec![], skin: 0, worn: vec![] };
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| body.verts[i as usize] as usize);
            f.cover(t.map(|v| at[v]), t.map(|v| parts()[v]));
        }
        f.skin = f.points.len();
        f
    }

    /// Something worn under what is to be cut: its triangles, places and what holds them.
    pub(crate) fn add(&mut self, tris: &[[u32; 3]], at: &[Vec3], bones: &[[u16; 4]], weights: &[Vec4]) {
        let neck = self.joint("Neck");
        let throat = self.throat() + 0.016;
        let part: Vec<[f32; 4]> = (at.iter().zip(bones).zip(weights))
            .map(|((p, b), w)| {
                let mut part = held_by(b, *w);
                // What stands round the neck is no shoulder, whatever holds it.
                if p.y > neck.y - 0.01 && (*p - neck).xz().length() < throat {
                    part[3] = 1.0;
                }
                part
            })
            .collect();
        for t in tris {
            let t = t.map(|v| v as usize);
            self.cover(t.map(|v| at[v]), t.map(|v| part[v]));
            self.worn.push(t.map(|v| Held { at: at[v], bones: bones[v], weights: weights[v], arm: part[v][0] }));
        }
    }

    /// Half the neck's width.
    fn throat(&self) -> f32 {
        let y = self.joint("Neck").y;
        self.points[..self.skin].iter().filter(|p| p.head > 0.5 && (p.at.y - y).abs() < 0.02).map(|p| p.at.x.abs()).fold(0.04, f32::max)
    }

    fn cover(&mut self, [a, b, c]: [Vec3; 3], parts: [[f32; 4]; 3]) {
        let n = (a.distance(b).max(b.distance(c)).max(c.distance(a)) / 0.01).ceil().clamp(1.0, 12.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let w = 1.0 - u - v;
                let p: [f32; 4] = std::array::from_fn(|k| parts[0][k] * w + parts[1][k] * u + parts[2][k] * v);
                self.points.push(Point { at: a * w + b * u + c * v, arm: p[0], foot: p[2], head: p[3] });
            }
        }
    }

    fn joint(&self, name: &str) -> Vec3 {
        self.joints[Body::get().joints.iter().position(|j| j.name.trim_start_matches("mixamorig:") == name).unwrap_or_else(|| panic!("no joint {name}"))]
    }
}

/// Cloth further than this from what is under it isn't in it: it is cut to go round.
const CLOSE: f32 = 0.018;

/// Directions round a slice.
const ROUND: usize = 60;
/// From one slice to the next, in metres.
const STEP: f32 = 0.01;

/// Slices along a part of the body, each as how far it reaches every way (so it has no hollows).
#[derive(Clone)]
struct Slices {
    /// Each one's middle, and its two directions across: the first is angle 0.
    frames: Vec<(Vec3, Vec3, Vec3)>,
    reach: Vec<[f32; ROUND]>,
}

impl Slices {
    /// `points`: each with which slice it is in.
    fn new(frames: Vec<(Vec3, Vec3, Vec3)>, points: impl Iterator<Item = (f32, Vec3)>) -> Slices {
        let ways: [Vec2; ROUND] = std::array::from_fn(|i| Vec2::from_angle(i as f32 / ROUND as f32 * TAU));
        let mut reach = vec![[f32::MIN; ROUND]; frames.len()];
        for (s, p) in points {
            for i in [s.floor(), s.ceil()] {
                if i < 0.0 || i as usize >= frames.len() {
                    continue;
                }
                let (c, x, y) = frames[i as usize];
                let q = Vec2::new((p - c).dot(x), (p - c).dot(y));
                reach[i as usize].iter_mut().zip(&ways).for_each(|(r, w)| *r = r.max(q.dot(*w)));
            }
        }
        // Where there was nothing: as the one before, or after.
        for i in 1..reach.len() {
            if reach[i][0] == f32::MIN {
                reach[i] = reach[i - 1];
            }
        }
        for i in (0..reach.len().saturating_sub(1)).rev() {
            if reach[i][0] == f32::MIN {
                reach[i] = reach[i + 1];
            }
        }
        Slices { frames, reach }
    }

    /// With `room` round the body, and from each slice to the next no further in than `fall` of
    /// the way down.
    fn draped(&self, room: impl Fn(usize, usize) -> f32, fall: impl Fn(usize) -> f32) -> Slices {
        let mut to = self.clone();
        for i in 0..to.reach.len() {
            for k in 0..ROUND {
                to.reach[i][k] += room(i, k);
                if i > 0 {
                    to.reach[i][k] = to.reach[i][k].max(to.reach[i - 1][k] - fall(i) * STEP);
                }
            }
        }
        to.even(3);
        to
    }

    /// Some of the way (`much`) to how cloth with that much room round it rests on what stands
    /// out and falls in under it, rather than hanging straight down all round.
    fn rest(&mut self, bare: &Slices, much: f32, room: f32, fall: f32) {
        // The more of it there is, the further it hangs off the hollows.
        let loose = smooth(REGULAR.body, BAGGY.body, room);
        let to = bare.draped(|_, _| room.min(0.008) + (room - 0.008).max(0.0) * 0.4, |_| fall.max(mix(0.45, 0.16, loose)));
        for (r, to) in self.reach.iter_mut().flatten().zip(to.reach.iter().flatten()) {
            *r = mix(*r, r.min(*to), much);
        }
    }

    /// No slice far from those beside it.
    fn even(&mut self, times: usize) {
        for _ in 0..times {
            let was = self.reach.clone();
            for i in 0..was.len() {
                let (a, b) = (&was[i.saturating_sub(1)], &was[(i + 1).min(was.len() - 1)]);
                for k in 0..ROUND {
                    self.reach[i][k] = was[i][k] * 0.5 + (a[k] + b[k]) * 0.25;
                }
            }
        }
    }

    fn radius(&self, i: usize, angle: f32) -> f32 {
        (0..ROUND)
            .filter_map(|k| {
                let c = (angle - k as f32 / ROUND as f32 * TAU).cos();
                (c > 0.08).then(|| self.reach[i][k] / c)
            })
            .fold(f32::MAX, f32::min)
    }

    /// The outline of the slice at `s`, `angle` round it.
    fn at(&self, s: f32, angle: f32) -> Vec3 {
        let s = s.clamp(0.0, self.frames.len() as f32 - 1.001);
        let (i, f) = (s as usize, s.fract());
        let one = |i: usize| {
            let (c, x, y) = self.frames[i];
            c + (x * angle.cos() + y * angle.sin()) * self.radius(i, angle)
        };
        one(i).lerp(one(i + 1), f)
    }
}

/// What is cut: its places, and its corners, each with where it is on its picture.
#[derive(Clone, Default)]
pub(crate) struct Garment {
    pub at: Vec<Vec3>,
    pub verts: Vec<(usize, Vec2)>,
    pub tris: Vec<[u32; 3]>,
    /// How many of those are its outside; the rest are folded in.
    pub outer: usize,
    pub bones: Vec<[u16; 4]>,
    pub weights: Vec<Vec4>,
    /// Where on the body each place hangs over: what it moves with.
    on: Vec<Vec3>,
    /// What each place can be held by: which points of the body count.
    part: Vec<Part>,
    /// How far each place is from the nearest edge of the cloth, along it.
    pub edge: Vec<f32>,
    /// How far each corner is from the outside of its leg, along the cloth (1: it is on none).
    pub across: Vec<f32>,
    /// Of each corner's place on the picture: 0 free, 1 as high as it is (a hem), 2 all of it.
    held: Vec<u8>,
    /// Each sheet's first corner.
    sheets: Vec<usize>,
    /// Places folded in under a hem: how far they are kept from what they are folded in from.
    lips: Vec<(usize, usize)>,
    /// How far off the body each must stay.
    off: Vec<f32>,
    /// Below this it hangs round both legs, and only what is outside them holds it off.
    pub(crate) round: f32,
    /// How high the arms' pits are, in a top or a jacket.
    pub(crate) pit: f32,
    /// Round the neck's opening, from the middle of the front over the left shoulder: at each
    /// place of it, those from there down the cloth.
    open: Vec<Vec<usize>>,
    /// Where its sleeves or legs end: rings from each end up.
    ends: Vec<Vec<Vec<usize>>>,
    /// What is sewn on it (collar, cuffs): its places, and how many triangles were there before.
    sewn_on: std::ops::Range<usize>,
    /// Corners drawn smaller on the picture than they are, to have room there: the first and
    /// past the last of each lot, and how high they may be.
    small: Vec<(std::ops::Range<usize>, f32)>,
    plain: usize,
    /// What sewn-on places lie on, and go with: three places of the cloth and their shares.
    stuck: Vec<(usize, [(usize, f32); 3])>,
    /// Places on edges that are out of sight, and not folded in.
    shut: Vec<usize>,
    /// From the hem up, the places from the middle of the front to the left and to the right.
    front: Vec<[Vec<usize>; 2]>,
    /// Rings from the top of a waist down.
    waist: Vec<Vec<usize>>,
    /// How far each place is from the nearest seam, along the cloth.
    pub(crate) seam: Vec<f32>,
    pub(crate) marks: Marks,
    /// Places that stand out in a pleat or a wide fold, and how far.
    pleats: Vec<(usize, Vec3)>,
    /// How large its panels are on its picture, where they have no room there: 1 is as large as
    /// they are (0: they were not looked at).
    pub(crate) zoom: f32,
    /// Where each place was before the cloth fell, if it did.
    pub(crate) rest: Vec<Vec3>,
    /// Its cloth as it fell, if it did.
    pub(crate) fine: Option<crate::drape::Fine>,
    /// What that is on its picture, once it was asked for.
    pub(crate) relief: std::sync::OnceLock<std::sync::Arc<crate::fabric::Folds>>,
}

/// Heights and a width to draw a garment's parts by, in metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Marks {
    pub low: f32,
    pub high: f32,
    pub pit: f32,
    pub knee: f32,
    pub hips: f32,
    /// Where a dress's skirt is sewn on (0: it has none).
    pub waist: f32,
    /// Half as wide as a top is on the chest, or a bottom at the hips.
    pub wide: f32,
    /// How far ahead of the edge of the panels a leg's straight side seam runs, each centimetre
    /// up from `low`: where the panels meet isn't quite
    /// straight.
    pub side: Vec<f32>,
    /// Of shoes, the left and the right.
    pub feet: [Shoe; 2],
}

/// Where a shoe is, in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Shoe {
    /// The middle of its heel and of its toe, seen from above.
    pub heel: Vec2,
    pub toe: Vec2,
    /// Where its upper leaves the sole, and the sole's underside.
    pub floor: f32,
    pub under: f32,
}

impl Marks {
    /// How far from the straight seam at the side of the leg a place `y` high is, ahead of it or
    /// behind (less than 0), for one this far from the edge of its panel.
    pub fn at_side(&self, across: f32, front: bool, y: f32) -> f32 {
        let at = ((y - self.low) * 100.0).clamp(0.0, self.side.len().saturating_sub(1) as f32);
        let of = |i: usize| self.side.get(i).or(self.side.last()).copied().unwrap_or(0.0);
        (if front { across } else { -across }) - mix(of(at as usize), of(at as usize + 1), at.fract())
    }

    /// Find it, from the places on the edge.
    fn straighten(&mut self, edge: impl Iterator<Item = Vec3>) {
        let many = ((self.high - self.low) * 100.0).ceil() as usize + 1;
        let mut at: Vec<Vec3> = edge.collect();
        at.sort_by(|a, b| a.y.total_cmp(&b.y));
        if at.len() < 4 {
            return;
        }
        let z: Vec<f32> = (0..many).map(|i| {
            let y = self.low + i as f32 / 100.0;
            let k = at.partition_point(|p| p.y < y).clamp(1, at.len() - 1);
            let (a, b) = (at[k - 1], at[k]);
            mix(a.z, b.z, ((y - a.y) / (b.y - a.y).max(1e-4)).clamp(0.0, 1.0))
        }).collect();
        self.side = (0..many).map(|i| {
            let near = (i as i32 - 24..=i as i32 + 24).filter(|k| (0..many as i32).contains(k)).map(|k| (z[k as usize], (-((k - i as i32) as f32 / 10.0).powi(2)).exp()));
            let (sum, all) = near.fold((0.0, 0.0), |s, (z, w)| (s.0 + z * w, s.1 + w));
            sum / all - z[i]
        }).collect();
    }


    /// How high the middle of a pocket on the leg is.
    pub fn cargo(&self) -> f32 {
        mix(self.hips - 0.09, self.knee, 0.56)
    }
}

/// The bottom a top is tucked into.
#[derive(Default)]
pub(crate) struct Tuck {
    pub rim: Rim,
    /// How far under that it goes.
    pub deep: f32,
    pub into: crate::wear::Under,
}

const WAYS: usize = 32;

/// How high a bottom goes, each way round from behind. Not all are level.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Rim {
    high: [f32; WAYS],
    /// The middle it is seen from.
    z: f32,
}

impl Rim {
    pub(crate) fn of(tris: impl Iterator<Item = [Vec3; 3]>) -> Rim {
        let all: Vec<Vec3> = tris.flat_map(|[a, b, c]| [a, b, c, (a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0]).collect();
        let top = all.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let (lo, hi) = all.iter().filter(|p| p.y > top - 0.06).fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.z), hi.max(p.z)));
        let mut rim = Rim { high: [f32::MIN; WAYS], z: (lo + hi) / 2.0 };
        for p in &all {
            let k = rim.way(p.x.atan2(p.z - rim.z)).round() as usize % WAYS;
            rim.high[k] = rim.high[k].max(p.y);
        }
        // Belt loops and labels stand up from it.
        let was = rim.high;
        for k in 0..WAYS {
            let mut near = [WAYS - 2, WAYS - 1, 0, 1, 2].map(|d| was[(k + d) % WAYS]);
            near.sort_by(f32::total_cmp);
            rim.high[k] = near[2];
        }
        let was = rim.high;
        (0..WAYS).for_each(|k| rim.high[k] = (was[(k + WAYS - 1) % WAYS] + was[k] * 2.0 + was[(k + 1) % WAYS]) / 4.0);
        rim
    }

    fn way(&self, angle: f32) -> f32 {
        (angle / TAU + 0.5).rem_euclid(1.0) * WAYS as f32
    }

    /// How high it is to this side, 0 being the front and a quarter the left.
    fn towards(&self, angle: f32) -> f32 {
        let k = self.way(angle);
        mix(self.high[k as usize % WAYS], self.high[(k as usize + 1) % WAYS], k.fract())
    }

    /// How high it is where `p` is.
    pub(crate) fn at(&self, p: Vec3) -> f32 {
        self.towards(p.x.atan2(p.z - self.z))
    }

    fn top(&self) -> f32 {
        self.high.iter().copied().fold(f32::MIN, f32::max)
    }
}

/// One of the body's positions under cloth that is cut for it, near an edge of that.
pub(crate) struct Sunk {
    pub v: usize,
    /// How far the cloth is.
    pub far: f32,
    /// And how far in from its edge, along it.
    pub edge: f32,
    /// How far it goes in.
    pub by: f32,
    /// How much it is held as the cloth is, and how that is.
    pub much: f32,
    pub held: Vec<(u16, f32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Trunk,
    /// Left is 1.
    Arm(f32),
    Leg(f32),
    /// A boot: the foot and the leg above it.
    Foot(f32),
    /// What hangs round both legs, and goes with each on its side.
    Skirt,
}

impl Garment {
    fn place(&mut self, at: Vec3, part: Part) -> usize {
        self.place_on(at, at, part)
    }

    fn place_on(&mut self, at: Vec3, on: Vec3, part: Part) -> usize {
        self.at.push(at);
        self.on.push(on);
        self.part.push(part);
        self.off.push(0.003);
        self.at.len() - 1
    }

    /// A sheet of places by row and column, sewn into the cloth and given a part of the picture:
    /// `from` is where its first row's middle is, in metres on it. Seen from outside, columns go
    /// to the right and rows up; `flip` turns it over.
    ///
    /// `leg`: for half a leg's, whether its columns start at its outside. Its rows are level, and
    /// are laid out so: at the fork the way up the cloth goes sideways.
    fn sheet(&mut self, rows: &[Vec<usize>], from: Vec2, flip: bool, leg: Option<bool>) {
        let (nr, nc) = (rows.len(), rows[0].len());
        let gap = |a: usize, b: usize| self.at[a].distance(self.at[b]);
        // How far along its row each is from the middle, and up its column from the first row.
        let mut uv = vec![Vec2::ZERO; nr * nc];
        let mut across = vec![1.0; nr * nc];
        let mut half = vec![0.0; nr];
        let (mut up, mut level) = (0.0, 0.0);
        for (r, row) in rows.iter().enumerate() {
            let mut x = vec![0.0; nc];
            (1..nc).for_each(|c| x[c] = x[c - 1] + gap(row[c - 1], row[c]));
            half[r] = x[nc - 1] / 2.0;
            if leg.is_some() {
                let high = row.iter().map(|p| self.at[*p].y).sum::<f32>() / nc as f32;
                if r > 0 {
                    let mut gaps: Vec<f32> = (0..nc).map(|c| gap(rows[r - 1][c], row[c])).collect();
                    gaps.sort_by(f32::total_cmp);
                    up += gaps[nc / 2];
                }
                level = high;
            }
            for c in 0..nc {
                let y = match leg {
                    Some(_) => up + self.at[row[c]].y - level,
                    None if r == 0 => 0.0,
                    None => uv[(r - 1) * nc + c].y + gap(rows[r - 1][c], row[c]),
                };
                uv[r * nc + c] = Vec2::new(x[c], y);
                if let Some(first) = leg {
                    across[r * nc + c] = if first { x[c] } else { x[nc - 1] - x[c] };
                }
            }
        }
        if leg.is_some() {
            // Wider all at once at the fork: what runs up the leg goes on up.
            for _ in 0..12 {
                half = (0..nr).map(|r| (half[r.saturating_sub(1)] + half[r] * 2.0 + half[(r + 1).min(nr - 1)]) / 4.0).collect();
            }
        }
        for (r, uv) in uv.chunks_mut(nc).enumerate() {
            // From the outside of a leg, whichever end that is.
            let from = if leg == Some(false) { uv[nc - 1].x - half[r] } else { half[r] };
            uv.iter_mut().for_each(|v| v.x -= from);
        }
        // As tall everywhere as it is on the whole, where its rows are level.
        for r in 1..if leg.is_some() { 0 } else { nr } {
            let mean = (0..nc).map(|c| uv[r * nc + c].y).sum::<f32>() / nc as f32;
            for c in 0..nc {
                let y = &mut uv[r * nc + c].y;
                *y = *y * 0.5 + mean * 0.5;
            }
        }
        self.across.extend(across);
        self.sheets.push(self.verts.len());
        self.held.extend((0..nr * nc).map(|i| if nr < 4 { 2 } else { (i < nc) as u8 }));
        let first = self.verts.len() as u32;
        for (r, row) in rows.iter().enumerate() {
            for (c, p) in row.iter().enumerate() {
                self.verts.push((*p, from + uv[r * nc + c]));
            }
        }
        for r in 0..nr - 1 {
            for c in 0..nc - 1 {
                let i = first + (r * nc + c) as u32;
                let [a, b, d, e] = [i, i + 1, i + nc as u32 + 1, i + nc as u32];
                // The shorter way across.
                let at = |v: u32| self.at[self.verts[v as usize].0];
                let two = if at(a).distance(at(d)) <= at(b).distance(at(e)) { [[a, b, d], [a, d, e]] } else { [[a, b, e], [b, d, e]] };
                for mut t in two {
                    if flip {
                        t.swap(1, 2);
                    }
                    let p = t.map(|v| self.verts[v as usize].0);
                    if p[0] != p[1] && p[1] != p[2] && p[0] != p[2] {
                        self.tris.push(t);
                    }
                }
            }
        }
    }

    fn around(&self) -> Vec<Vec<usize>> {
        let mut near = vec![vec![]; self.at.len()];
        for t in &self.tris {
            let t = t.map(|v| self.verts[v as usize].0);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if !near[a].contains(&b) {
                    near[a].push(b);
                }
                if !near[b].contains(&a) {
                    near[b].push(a);
                }
            }
        }
        near
    }

    /// Places on an edge of the cloth.
    fn rims(&self) -> Vec<bool> {
        let mut seen = std::collections::HashMap::<(usize, usize), u32>::new();
        for t in &self.tris {
            let t = t.map(|v| self.verts[v as usize].0);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *seen.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let mut rim = vec![false; self.at.len()];
        seen.iter().filter(|e| *e.1 == 1).for_each(|((a, b), _)| (rim[*a], rim[*b]) = (true, true));
        rim
    }

    pub(crate) fn normals(&self) -> Vec<Vec3> {
        let mut n = vec![Vec3::ZERO; self.at.len()];
        let mut lip = vec![false; self.at.len()];
        self.lips.iter().for_each(|l| lip[l.0] = true);
        for (i, t) in self.tris.iter().enumerate() {
            let t = t.map(|v| self.verts[v as usize].0);
            let x = (self.at[t[1]] - self.at[t[0]]).cross(self.at[t[2]] - self.at[t[0]]);
            // What is folded in faces the other way: an edge is lit as the cloth outside it is.
            let folded = !self.lips.is_empty() && i >= self.outer;
            t.iter().filter(|v| !folded || lip[**v]).for_each(|v| n[*v] += x);
        }
        n.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
        n
    }

    /// Fold every edge in, so it has a thickness to be seen.
    fn fold(&mut self) {
        self.outer = self.tris.len();
        let rim = self.rims();
        let n = self.normals();
        let near = self.around();
        // Each edge with the corner of its triangle across from it.
        let mut edges = std::collections::HashMap::<(usize, usize), Vec<[u32; 2]>>::new();
        for t in &self.tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let (p, q) = (self.verts[a as usize].0, self.verts[b as usize].0);
                edges.entry((p.min(q), p.max(q))).or_default().push([a, b]);
            }
        }
        let mut lip = std::collections::HashMap::new();
        let mut shut = vec![false; self.at.len()];
        self.shut.iter().for_each(|p| shut[*p] = true);
        for p in (0..self.at.len()).filter(|p| rim[*p] && !shut[*p]) {
            // Back the way the cloth came, just inside it.
            let from: Vec<usize> = near[p].iter().copied().filter(|q| !rim[*q]).collect();
            let back = if from.is_empty() { Vec3::ZERO } else { from.iter().map(|q| self.at[*q]).sum::<Vec3>() / from.len() as f32 - self.at[p] };
            // No further than there is cloth to fold it under, as at the point of a collar.
            let back = back.normalize_or_zero() * (back.length() * 0.5).min(0.012);
            let i = self.place(self.at[p] + back - n[p] * 0.0025, self.part[p]);
            self.lips.push((i, p));
            lip.insert(p, i);
        }
        let mut corner = std::collections::HashMap::<u32, u32>::new();
        let mut open: Vec<[u32; 2]> = edges.into_values().filter(|e| e.len() == 1).map(|e| e[0]).collect();
        open.sort_unstable();
        for [a, b] in open {
            if [a, b].iter().any(|v| shut[self.verts[*v as usize].0]) {
                continue;
            }
            let [c, d] = [a, b].map(|v| {
                *corner.entry(v).or_insert_with(|| {
                    let (p, uv) = self.verts[v as usize];
                    self.verts.push((lip[&p], uv));
                    self.across.push(self.across[v as usize]);
                    self.verts.len() as u32 - 1
                })
            });
            self.tris.extend([[b, a, c], [b, c, d]]);
        }
    }

    /// Take out what the sewing left uneven, edges and all along themselves, and stay off the body.
    fn settle(&mut self, times: usize, under: &crate::wear::Under) {
        let near = self.around();
        let rim = self.rims();
        for _ in 0..times {
            let was = self.at.clone();
            for i in 0..was.len() {
                let of: Vec<usize> = near[i].iter().copied().filter(|q| !rim[i] || rim[*q]).collect();
                if of.len() < 2 {
                    continue;
                }
                let mid = of.iter().map(|q| was[*q]).sum::<Vec3>() / of.len() as f32;
                let to = was[i].lerp(mid, 0.45);
                // An edge keeps its line.
                self.at[i] = if rim[i] { was[i].lerp(to, 0.5) } else { to };
            }
            self.clear(under);
        }
    }

    fn clear(&mut self, under: &crate::wear::Under) {
        for _ in 0..2 {
            let round = self.round;
            // There it goes out and not up, or the hem is lifted where the legs part.
            let outward = |p: Vec3, d: Vec3| {
                if p.y > round {
                    return Some(d);
                }
                (d.xz().dot(p.xz().normalize_or_zero()) > 0.4 * d.length()).then(|| d.with_y(0.0))
            };
            for (p, off) in self.at.iter_mut().zip(&self.off) {
                *p += under.push_close(*p, *off, CLOSE).and_then(|d| outward(*p, d)).unwrap_or_default();
            }
            let mut more = vec![Vec3::ZERO; self.at.len()];
            for t in &self.tris {
                let t = t.map(|v| self.verts[v as usize].0);
                let off = self.off[t[0]].min(self.off[t[1]]).min(self.off[t[2]]);
                let mid = (self.at[t[0]] + self.at[t[1]] + self.at[t[2]]) / 3.0;
                if let Some(d) = under.push_close(mid, off, CLOSE).and_then(|d| outward(mid, d)) {
                    t.iter().filter(|v| d.length_squared() > more[**v].length_squared()).copied().collect::<Vec<_>>().into_iter().for_each(|v| more[v] = d);
                }
            }
            self.at.iter_mut().zip(more).for_each(|(p, d)| *p += d);
        }
    }

    /// What of its cloth is nearest to `p`: how far it is, the three places round it with their
    /// shares, and the way out there.
    fn onto(&self, p: Vec3, out: &[Vec3]) -> (f32, [(usize, f32); 3], Vec3) {
        let mut best = (f32::MAX, [(0, 0.0); 3]);
        for t in &self.tris[..self.plain] {
            let t = t.map(|v| self.verts[v as usize].0);
            let c = t.map(|v| self.at[v]);
            if c[0].distance_squared(p) > 0.02 {
                continue;
            }
            let w = nearest(c, p);
            let d = (c[0] * w.x + c[1] * w.y + c[2] * w.z).distance_squared(p);
            if d < best.0 {
                best = (d, std::array::from_fn(|k| (t[k], w[k])));
            }
        }
        (best.0.sqrt(), best.1, best.1.iter().map(|(v, k)| out[*v] * *k).sum::<Vec3>().normalize_or(Vec3::Y))
    }

    /// `p`, at least `off` outside its cloth.
    fn above(&self, p: Vec3, off: f32, out: &[Vec3]) -> Vec3 {
        let (_, on, n) = self.onto(p, out);
        let q: Vec3 = on.iter().map(|(v, k)| self.at[*v] * *k).sum();
        p + n * (off - (p - q).dot(n)).max(0.0)
    }

    /// Sew something on: rows of points from its lower edge up, in columns round it, its outside
    /// towards `way` from its first corner. It goes with the cloth it lies on.
    fn sew_on(&mut self, rows: &[Vec<Vec3>], closed: bool, way: Vec3, from: Vec2, out: &[Vec3]) {
        let mut at = self.lay(rows, out);
        if closed {
            at.iter_mut().for_each(|r| r.push(r[0]));
        }
        self.face(at, (0, 0), way, from);
    }

    /// A sheet of places already there, its outside towards `way` at one of its squares.
    fn face(&mut self, mut at: Vec<Vec<usize>>, (r, c): (usize, usize), way: Vec3, from: Vec2) {
        let p = |r: usize, c: usize| self.at[at[r][c]];
        if (p(r, c + 1) - p(r, c)).cross(p(r + 1, c) - p(r, c)).dot(way) < 0.0 {
            at.iter_mut().for_each(|r| r.reverse());
        }
        self.sheet(&at, from, false, None);
    }

    /// Places for what is sewn on, going with the cloth they lie on.
    fn lay(&mut self, rows: &[Vec<Vec3>], out: &[Vec3]) -> Vec<Vec<usize>> {
        let one = |g: &mut Garment, p: Vec3| {
            let (_, on, _) = g.onto(p, out);
            let i = g.place(p, g.part[on[0].0]);
            g.stuck.push((i, on));
            i
        };
        rows.iter().map(|r| r.iter().map(|p| one(self, *p)).collect()).collect()
    }

    /// Collar and cuffs, on cloth that lies as it will.
    fn trim(&mut self, c: &Cut, outer: bool, under: &crate::wear::Under) {
        self.plain = self.tris.len();
        let first = self.at.len();
        let out = self.normals();
        let ends = std::mem::take(&mut self.ends);
        for (i, rings) in ends.iter().enumerate().filter(|_| c.cuff) {
            let (tall, from) = if self.open.is_empty() { (TURN_UP, Vec2::new(0.5 + i as f32, TURNED)) } else { (mix(0.024, 0.058, smooth(0.2, 0.8, c.sleeve)), Vec2::new(1.5, TRIMS + 0.1 * i as f32)) };
            self.band(rings, tall, 0.005, from, &out);
        }
        let waist = std::mem::take(&mut self.waist);
        if c.tucked && !waist.is_empty() {
            self.band(&waist, 0.034, 0.0025, Vec2::new(1.0, TRIMS), &out);
        }
        let front = std::mem::take(&mut self.front);
        if c.front != Front::Plain && !front.is_empty() {
            self.strip(&front, c, &out);
        }
        if c.collar && !self.open.is_empty() {
            self.collar(c.neck, outer, under, &out);
        }
        if c.hood && !self.open.is_empty() {
            self.hood(under, &out);
        }
        self.sewn_on = first..self.at.len();
    }

    /// A band round the end of something, `thick` over its cloth; `rings` go on from that end.
    fn band(&mut self, rings: &[Vec<usize>], tall: f32, thick: f32, from: Vec2, out: &[Vec3]) {
        let leg = matches!(self.part[rings[0][0]], Part::Leg(_)) && rings[0].len() == 2 * HALF;
        // How far each row is from the end, and how far off the cloth: in under both its edges.
        let rows: Vec<Vec<Vec3>> = [(0.004, -0.001), (-0.0025, thick * 0.4), (0.002, thick), (tall * 0.5, thick + 0.0005), (tall, thick), (tall - 0.001, -0.001)]
            .iter()
            .map(|(up, off)| {
                (0..rings[0].len())
                    .map(|i| {
                        let line: Vec<usize> = rings.iter().map(|r| r[i]).collect();
                        let (p, n) = self.down(&line, *up, out);
                        p + n * *off
                    })
                    .collect()
            })
            .collect();
        self.shut.extend(self.at.len()..self.at.len() + rows.len() * rows[0].len());
        let from_verts = self.verts.len();
        self.sew_on(&rows, true, out[rings[0][0]], from, out);
        if leg {
            // Its first and last columns are at the outside.
            let n = rings[0].len() + 1;
            for row in (from_verts..self.verts.len()).step_by(n) {
                let x = |c: usize| self.verts[row + c].1.x;
                let (a, b) = (x(0), x(n - 1));
                let far: Vec<f32> = (0..n).map(|c| (x(c) - a).min(b - x(c))).collect();
                self.across[row..row + n].copy_from_slice(&far);
            }
        }
    }

    /// `far` along a line of places from its first (less than nothing: on past it), and the way
    /// out there.
    fn down(&self, line: &[usize], far: f32, out: &[Vec3]) -> (Vec3, Vec3) {
        let mut left = far;
        for (k, w) in line.windows(2).enumerate() {
            let (a, b) = (self.at[w[0]], self.at[w[1]]);
            let long = a.distance(b);
            if left <= long || k + 2 == line.len() {
                let t = left / long.max(1e-6);
                let t = if k + 2 == line.len() { t.min(1.0) } else { t };
                return (a + (b - a) * t, out[w[0]].lerp(out[w[1]], t.clamp(0.0, 1.0)).normalize_or(Vec3::Y));
            }
            left -= long;
        }
        (self.at[line[0]], out[line[0]])
    }

    /// What closes the front, or runs down each side of it when it is open: a zip, or a strip
    /// with buttons.
    fn strip(&mut self, lines: &[[Vec<usize>; 2]], c: &Cut, out: &[Vec3]) {
        let (wide, thick) = if c.front == Front::Zip { (0.009, 0.0015) } else { (0.015, 0.003) };
        // Below the rim of what it is tucked into there is none.
        let lines = &lines[c.tucked as usize..];
        let at = |g: &Garment, r: usize, far: f32, off: f32| {
            let (p, n) = g.down(&lines[r][(far > 0.0) as usize], far.abs(), out);
            p + n * off
        };
        let last = lines.len() - 1;
        let lay = |g: &mut Garment, across: &[(usize, f32, f32)], u: f32| {
            let row = |g: &Garment, r: usize, end: bool| across.iter().map(|(side, far, off)| { let (p, n) = g.down(&lines[r][*side], *far, out); p + n * if end { -0.001 } else { *off } }).collect::<Vec<_>>();
            let mut rows = vec![row(g, 0, true)];
            rows.extend((c.tucked as usize..=last).map(|r| row(g, r, false)));
            rows.push(row(g, last, true));
            let (from, way) = (g.at.len(), out[lines[last / 2][0][0]]);
            let places = g.lay(&rows, out);
            g.shut.extend(from..g.at.len());
            g.face(places, (last / 2, 1), way, Vec2::new(u, STRIPS));
        };
        if c.open {
            for (side, u) in [(0, 1.0 - APART), (1, 1.0 + APART)] {
                lay(self, &[(side, 0.004, -0.003), (side, -0.0015, thick * 0.4), (side, 0.001, thick), (side, wide * 2.0, thick), (side, wide * 2.0, -0.001)], u);
            }
        } else {
            lay(self, &[(0, wide, -0.001), (0, wide, thick), (0, 0.0, thick), (1, wide, thick), (1, wide, -0.001)], 1.0);
        }
        if c.front == Front::Buttons {
            let far = if c.open { wide } else { 1e-4 };
            let line: Vec<Vec3> = (c.tucked as usize..=last).rev().map(|r| at(self, r, far, thick)).collect();
            let n = out[lines[last / 2][1][0]];
            let long: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
            let many = ((long - 0.05) / 0.085).floor().max(1.0) as usize;
            for i in 0..=many.min(9) {
                let mut left = 0.016 + i as f32 * (long - 0.05) / many as f32;
                let Some((a, b)) = line.windows(2).map(|w| (w[0], w[1])).find(|(a, b)| { let l = a.distance(*b); if left <= l { true } else { left -= l; false } }) else { break };
                let p = a + (b - a).normalize_or_zero() * left;
                let n = self.onto(p, out).2.lerp(n, 0.2).normalize();
                self.button(p, n, (a - b).normalize_or(Vec3::Y), Vec2::new(0.9, BUTTONS + 0.026 * i as f32), out);
            }
        }
    }

    fn button(&mut self, p: Vec3, n: Vec3, up: Vec3, from: Vec2, out: &[Vec3]) {
        const ROUND: usize = 8;
        let side = up.cross(n).normalize_or(Vec3::X);
        let up = n.cross(side);
        let first = self.verts.len() as u32;
        let (_, on, _) = self.onto(p, out);
        self.sheets.push(self.verts.len());
        for (wide, high) in [(0.0068, -0.001), (0.0062, 0.0022), (0.0, 0.0018)] {
            for k in 0..if wide == 0.0 { 1 } else { ROUND } {
                let a = Vec2::from_angle(k as f32 / ROUND as f32 * TAU);
                let i = self.place(p + (side * a.x + up * a.y) * wide + n * high, self.part[on[0].0]);
                self.stuck.push((i, on));
                self.shut.push(i);
                self.verts.push((i, from + a * if high < 0.0 { 0.0095 } else { wide }));
                self.held.push(2);
                self.across.push(1.0);
            }
        }
        let r = ROUND as u32;
        for k in 0..r {
            let (a, b) = (first + k, first + (k + 1) % r);
            self.tris.extend([[a, b, b + r], [a, b + r, a + r], [a + r, b + r, first + 2 * r]]);
        }
    }

    /// A hood, down: up from the neck, over a fold, and hanging on the back as a bag does.
    fn hood(&mut self, under: &crate::wear::Under, out: &[Vec3]) {
        let open = std::mem::take(&mut self.open);
        let last = open.len() - 1;
        let middle = open.iter().map(|l| self.at[l[0]]).sum::<Vec3>() / open.len() as f32;
        let mut rows = vec![vec![]; 10];
        for (k, line) in open.iter().enumerate() {
            let back = k.min(last - k) as f32 / (last as f32 / 2.0);
            let root = self.at[line[0]];
            let way = (root - middle).with_y(0.0).normalize_or(Vec3::Z);
            let w = smooth(0.2, 1.0, back);
            let (long, bulge, high) = (mix(0.028, 0.18, w.powf(1.3)), mix(0.012, 0.042, w), mix(0.008, 0.036, smooth(0.0, 1.0, back)));
            let on = |far: f32, off: f32| { let (p, n) = self.down(line, far, out); p + n * off };
            let off = |p: Vec3| p + under.push_close(p, 0.005, CLOSE).unwrap_or_default();
            let stand = |far: f32, up: f32| off(root + way * far + Vec3::Y * up);
            let line = [
                on(long, 0.001),
                on(long * 0.88, bulge * 0.7),
                on(long * 0.55, bulge),
                on(long * 0.22, bulge * 0.98),
                stand(bulge * 0.95 + 0.004, high * 0.62),
                stand(bulge * 0.62 + 0.004, high),
                // Its opening, at the back.
                stand(bulge * 0.4 + 0.004, high * mix(0.8, 0.25, w)),
                stand(0.004, high * mix(0.5, 0.72, w)),
                stand(-0.002, high * 0.25),
                self.down(line, 0.005, out).0 - way * 0.003,
            ];
            rows.iter_mut().zip(line).for_each(|(r, p)| r.push(p));
        }
        let first = self.at.len();
        let at = self.lay(&rows, out);
        self.shut.extend(first..self.at.len());
        let held = self.held.len();
        // Two halves, sewn down the back of the head, each on its side.
        for (half, from) in [(0..=last / 2, Vec2::new(0.22, HOOD)), (last / 2..=last, Vec2::new(0.68, HOOD))] {
            let columns: Vec<Vec<usize>> = half.map(|k| at.iter().map(|r| r[k]).collect()).collect();
            let n = columns.len() / 2;
            let way = out[open[if from.x < 0.5 { n } else { last - n }][0]];
            let first = self.verts.len();
            self.face(columns, (n, 1), way, from);
            self.small.push((first..self.verts.len(), 0.265));
        }
        self.held[held..].fill(0);
    }

    /// A collar: it stands up from inside the opening, folds over and lies on the cloth.
    #[allow(clippy::needless_range_loop)]
    fn collar(&mut self, neck: Neck, outer: bool, under: &crate::wear::Under, out: &[Vec3]) {
        let open = std::mem::take(&mut self.open);
        let last = open.len() - 1;
        let closed = neck == Neck::High;
        // Over a V it ends on the way down, and is open.
        let skip = if neck == Neck::V { 3 } else { 0 };
        let middle = open.iter().map(|l| self.at[l[0]]).sum::<Vec3>() / open.len() as f32;
        let on = |g: &Garment, col: f32, far: f32| {
            let (k, t) = ((col as usize).min(last - 1), col - (col as usize).min(last - 1) as f32);
            let (a, b) = (g.down(&open[k], far, out), g.down(&open[k + 1], far, out));
            (a.0.lerp(b.0, t), a.1.lerp(b.1, t).normalize_or(Vec3::Y))
        };
        let mut rows = vec![vec![]; 7];
        for k in skip..=if closed { last - 1 } else { last - skip } {
            let near = (k - skip).min(last - skip - k) as f32;
            let back = near / (last as f32 / 2.0 - skip as f32);
            let root = self.at[open[k][0]];
            let way = (root - middle).with_y(0.0).normalize_or(Vec3::Z);
            let tip = (1.0 - near / 5.0).max(0.0);
            let (stand, falls) = match neck {
                _ if outer => (mix(0.016, 0.034, back), 0.038 + 0.036 * tip.powf(1.5)),
                Neck::High => (0.004, 0.036),
                Neck::Scoop => (mix(0.004, 0.014, back), 0.046 + 0.01 * tip),
                Neck::Crew => (mix(0.013, 0.028, back), 0.029 + 0.032 * tip.powf(1.5)),
                Neck::V => (mix(0.008, 0.028, smooth(0.0, 0.7, back)), 0.029 + 0.036 * tip.powf(1.5)),
            };
            let (lower, _) = self.down(&open[k], 0.01, out);
            let up = (root - lower).normalize_or(Vec3::Y).lerp(Vec3::new(0.0, 1.0, 0.12), 0.65).normalize();
            let off = |p: Vec3| p + under.push_close(p, 0.004, CLOSE).unwrap_or_default();
            let inside = root - way * 0.003;
            let base = self.down(&open[k], 0.005, out).0 - way * 0.003;
            let (half, top) = (off(inside + up * stand * 0.6), off(inside + up * stand));
            let over = top + way * 0.007 + up * 0.002;
            // Its points are spread.
            let aside = if closed || neck == Neck::Scoop { 0.0 } else { 2.6 * tip };
            let col = if k * 2 < last { k as f32 + aside } else { k as f32 - aside };
            let (end, n) = on(self, col, falls);
            let end = self.above(end + n * 0.005, 0.005, out);
            let between = |t: f32, bow: f32| self.above(over.lerp(end, t) + n * bow, 0.006, out);
            for (row, p) in rows.iter_mut().zip([end, between(0.7, 0.004), between(0.35, 0.005), over, top, half, base]) {
                row.push(p);
            }
        }
        let way = self.onto(rows[0][0], out).2;
        let first = self.held.len();
        let columns = rows[0].len();
        self.shut.extend(self.at.len() + 6 * columns..self.at.len() + 7 * columns);
        self.sew_on(&rows, closed, way, Vec2::new(0.5, TRIMS), out);
        // It is no straight band: it lies as it will.
        self.held[first..].fill(0);
    }

    /// Below the top of what it is tucked into, keep it inside that.
    fn tuck(&mut self, t: &Tuck) {
        for p in self.at.iter_mut().filter(|p| p.y < t.rim.at(**p) + 0.01) {
            if let Some((_, n, far)) = t.into.nearest(*p) {
                *p -= n * (far + 0.003).max(0.0);
            }
        }
    }

    /// Which of the body's positions are well under it.
    /// (`much`: skin goes on well in under every edge, so that where cloth stands off nobody sees it end.)
    pub(crate) fn covers(&self, body: &[Vec3], out: &[Vec3], much: bool) -> Vec<usize> {
        // One sees up a skirt a way.
        let (skirt, high) = (self.is_skirt(), self.round + 0.06);
        self.covers_of(body, out, parts(), |p, _| if skirt && p.y < high { 0.2 } else if much { 0.06 } else { 0.008 }, false)
    }

    /// Whether it hangs round both legs together.
    pub(crate) fn is_skirt(&self) -> bool {
        self.part.contains(&Part::Skirt)
    }

    /// Whether skin may end just inside its edge there: not where one sees up it.
    pub(crate) fn ends_skin(&self, p: Vec3) -> bool {
        !self.is_skirt() || p.y > self.round + 0.06
    }

    /// The same of anything, each with what it is part of, `deep` (by its place and how much
    /// it is an arm's) in from an edge before it may be left out. `inside`: it is known to be in
    /// it, so far from an edge there is nothing to ask.
    pub(crate) fn covers_of(&self, body: &[Vec3], out: &[Vec3], part: &[[f32; 4]], deep: impl Fn(Vec3, f32) -> f32, inside: bool) -> Vec<usize> {
        const CELL: f32 = 0.13;
        let cell = |p: Vec3| (p / CELL).floor().as_ivec3();
        let n = self.normals();
        let mut by = std::collections::HashMap::<_, Vec<usize>>::new();
        (0..self.at.len()).filter(|i| !self.sewn_on.contains(i)).for_each(|i| by.entry(cell(self.at[i])).or_default().push(i));
        let cloth: Vec<[Vec3; 3]> = self.tris[..self.outer].iter().map(|t| t.map(|v| self.at[self.verts[v as usize].0])).collect();
        (0..body.len())
            .filter(|v| out[*v] != Vec3::ZERO)
            .filter(|v| {
                let (p, k) = (body[*v], part[*v]);
                let ok = |i: usize| match self.part[i] {
                    Part::Trunk => k[0] < 0.7,
                    Part::Arm(s) => k[0] > 0.1 && p.x * s > 0.0,
                    Part::Leg(s) => k[0] < 0.3 && p.x * s > -0.01,
                    Part::Foot(s) => k[0] < 0.3 && p.x * s > 0.0,
                    Part::Skirt => k[0] < 0.3,
                };
                let c = cell(p);
                let mut best = (CELL * CELL, None);
                for d in 0..27 {
                    for i in by.get(&(c + wundur_render::glam::IVec3::new(d % 3, d / 3 % 3, d / 9) - 1)).into_iter().flatten().copied().filter(|i| ok(*i)) {
                        let far = self.at[i].distance_squared(p);
                        if far < best.0 {
                            best = (far, Some(i));
                        }
                    }
                }
                // The looser it is, the further in one sees past its edge.
                best.1.is_some_and(|i| self.edge[i] > deep(p, k[0]) + best.0.sqrt() && (inside && self.edge[i] > 0.12 || (p - self.at[i]).dot(n[i]) < 0.0 || !bared(&cloth, p, out[*v])))
            })
            .collect()
    }

    /// How skin under it stays there as it bends: it goes in, to be some way from the cloth that
    /// lies over it, and is held as that is; less so towards an edge, where what is bare begins.
    /// Only of those of the body's positions `of` asks for.
    /// (`soon`: from the edge on nearly all of it, as wide necks lie on shoulders that move.)
    pub(crate) fn sinks(&self, body: &[Vec3], of: &[usize], soon: bool) -> Vec<Sunk> {
        const ROOM: f32 = 0.007;
        const NEAR: f32 = 0.03;
        let cell = |p: Vec3| (p / NEAR).floor().as_ivec3();
        let n = self.normals();
        let part = parts();
        let mut by = std::collections::HashMap::<_, Vec<[usize; 3]>>::new();
        for t in &self.tris[..self.plain] {
            let t = t.map(|v| self.verts[v as usize].0);
            // In each cell it may be in: some are longer than one.
            let (lo, hi) = t.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), i| (a.min(self.at[*i]), b.max(self.at[*i])));
            let (lo, hi) = (cell(lo), cell(hi));
            for (x, y, z) in (lo.x..=hi.x).flat_map(|x| (lo.y..=hi.y).flat_map(move |y| (lo.z..=hi.z).map(move |z| (x, y, z)))) {
                by.entry(wundur_render::glam::IVec3::new(x, y, z)).or_default().push(t);
            }
        }
        of.iter().filter_map(|v| {
            let (p, k) = (body[*v], part[*v]);
            let ok = |i: usize| match self.part[i] {
                Part::Trunk => k[0] < 0.7,
                Part::Arm(s) => k[0] > 0.1 && p.x * s > 0.0,
                Part::Leg(s) => k[0] < 0.3 && p.x * s > -0.01,
                Part::Foot(_) => false,
                Part::Skirt => k[0] < 0.3,
            };
            let c = cell(p);
            let mut best = (NEAR * NEAR, 0.0, 0.0, [0; 3], Vec3::ZERO);
            for d in 0..27 {
                for t in by.get(&(c + wundur_render::glam::IVec3::new(d % 3, d / 3 % 3, d / 9) - 1)).into_iter().flatten().filter(|t| t.iter().all(|i| ok(*i))) {
                    let w = nearest(t.map(|i| self.at[i]), p);
                    let q = self.at[t[0]] * w.x + self.at[t[1]] * w.y + self.at[t[2]] * w.z;
                    let far = q.distance_squared(p);
                    if far < best.0 {
                        let out = (n[t[0]] * w.x + n[t[1]] * w.y + n[t[2]] * w.z).normalize_or_zero();
                        best = (far, (q - p).dot(out), self.edge[t[0]] * w.x + self.edge[t[1]] * w.y + self.edge[t[2]] * w.z, *t, w);
                    }
                }
            }
            let far = best.0.sqrt();
            // What is bare right beside the edge gives a little too, or it comes up through it there.
            let much = if soon { 0.45 * smooth(0.016, 0.004, far) + 0.55 * smooth(0.0, 0.005, best.2) } else { smooth(0.0, 0.012, best.2) };
            (far < NEAR && much > 0.0).then(|| Sunk {
                v: *v,
                far,
                edge: best.2,
                by: (ROOM * much - best.1).clamp(0.0, ROOM),
                much: much * (1.0 - smooth(NEAR / 2.0, NEAR, far)),
                held: best.3.into_iter().zip(best.4.to_array()).flat_map(|(i, w)| self.bones[i].into_iter().zip((self.weights[i] * w).to_array())).collect(),
            })
        }).collect()
    }

    /// What of the trunk of something under it still lies outside it, well in from its edges,
    /// moved in under it: a waistband or a hem can stand out further than the cloth it was cut
    /// over. Each with what it is part of, as [`Garment::covers_of`] has it. How many moved.
    pub(crate) fn press_in(&self, at: &mut [Vec3], part: &[[f32; 4]], tris: &[u32]) -> usize {
        const NEAR: f32 = 0.04;
        let cell = |p: Vec3| (p / NEAR).floor().as_ivec3();
        let n = self.normals();
        let mut by = std::collections::HashMap::<_, Vec<usize>>::new();
        for (k, t) in self.tris[..self.plain].iter().enumerate() {
            let t = t.map(|v| self.verts[v as usize].0);
            if t.iter().all(|i| self.part[*i] == Part::Trunk && self.edge[*i] > 0.003) {
                by.entry(cell(t.iter().map(|i| self.at[*i]).sum::<Vec3>() / 3.0)).or_default().push(k);
            }
        }
        let mut push = vec![Vec3::ZERO; at.len()];
        for ((p, k), push) in at.iter().zip(part).zip(&mut push) {
            if k[0] >= 0.2 {
                continue;
            }
            let c = cell(*p);
            let mut best = (NEAR * NEAR, Vec3::ZERO, Vec3::ZERO);
            for d in 0..27 {
                for t in by.get(&(c + wundur_render::glam::IVec3::new(d % 3, d / 3 % 3, d / 9) - 1)).into_iter().flatten() {
                    let t = self.tris[*t].map(|v| self.verts[v as usize].0);
                    let w = nearest(t.map(|i| self.at[i]), *p);
                    let q = self.at[t[0]] * w.x + self.at[t[1]] * w.y + self.at[t[2]] * w.z;
                    if q.distance_squared(*p) < best.0 {
                        best = (q.distance_squared(*p), q, (n[t[0]] * w.x + n[t[1]] * w.y + n[t[2]] * w.z).normalize_or_zero());
                    }
                }
            }
            let out = (*p - best.1).dot(best.2);
            // Only what is straight under the cloth, not beside it past an edge.
            let aside = (*p - best.1 - best.2 * out).length();
            if best.2 != Vec3::ZERO && out > -0.003 && aside < 0.006 {
                *push = -best.2 * (out + 0.003);
            }
        }
        let moved = push.iter().filter(|p| **p != Vec3::ZERO).count();
        // Those round them go a little way in too, so that no triangle between still stands out.
        for _ in 0..3 {
            let was = push.clone();
            for t in tris.as_chunks::<3>().0 {
                for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)] {
                    let (a, b) = (t[a] as usize, t[b] as usize);
                    if (was[b] * 0.7).length_squared() > push[a].length_squared() {
                        push[a] = was[b] * 0.7;
                    }
                }
            }
        }
        at.iter_mut().zip(push).for_each(|(p, d)| *p += d);
        moved
    }

    /// Draw what has no room on the picture a little smaller.
    fn shrink(&mut self) {
        for (of, most) in std::mem::take(&mut self.small) {
            let of = &mut self.verts[of];
            let (low, high) = of.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), v| (l.min(v.1), h.max(v.1)));
            let k = (most / (high.y - low.y)).min(1.0);
            let from = Vec2::new((low.x + high.x) / 2.0, HOOD);
            of.iter_mut().for_each(|v| v.1 = from + (v.1 - Vec2::new(from.x, low.y)) * k);
        }
    }

    /// Draw the panels of a skirt or a dress smaller on the picture, both as much, when they have no
    /// room there.
    fn fit_picture(&mut self) {
        self.zoom = 1.0;
        if !self.is_skirt() {
            return;
        }
        // Sleeves and what is sewn on have the rest of it.
        let most = Vec2::new(0.97, if self.open.is_empty() { TURNED - 0.06 } else { STRIPS - 0.05 });
        let sheets = [0..self.sheets[1], self.sheets[1]..self.sheets.get(2).copied().unwrap_or(self.verts.len())];
        let boxes = sheets.clone().map(|of| self.verts[of].iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), v| (l.min(v.1), h.max(v.1))));
        self.zoom = boxes.iter().map(|(l, h)| (most / (*h - *l)).min_element()).fold(1.0, f32::min);
        for (i, (of, (low, high))) in sheets.into_iter().zip(boxes).enumerate() {
            let to = Vec2::new(0.5 + i as f32, 0.02);
            self.verts[of].iter_mut().for_each(|v| v.1 = to + (v.1 - Vec2::new((low.x + high.x) / 2.0, low.y)) * self.zoom);
        }
    }

    /// Lay each sheet flat on the picture as its pattern would be cut: every triangle as near as
    /// can be to its own shape and size, so that a weave or a stripe runs straight. A hem stays
    /// level, and a sheet of one or two rows as it is.
    fn flatten(&mut self) {
        // Which way round each sheet's triangles go there, whatever a folded sliver says.
        let sheet = |t: &[u32; 3]| self.sheets.partition_point(|s| *s <= t[0] as usize) - 1;
        let mut way = vec![0.0f32; self.sheets.len()];
        for t in &self.tris {
            let [u, v, w] = t.map(|v| self.verts[v as usize].1);
            way[sheet(t)] += (v - u).perp_dot(w - u);
        }
        // Each triangle flat: its second and third corner from its first, turned as on the picture.
        let flat: Vec<[Vec2; 3]> = (self.tris.iter())
            .map(|t| {
                let [a, b, c] = t.map(|v| self.at[self.verts[v as usize].0]);
                let (e, f) = (b - a, c - a);
                let x = e.normalize_or_zero();
                let tall = e.cross(f).length() / e.length().max(1e-6);
                [Vec2::ZERO, Vec2::new(e.length(), 0.0), Vec2::new(f.dot(x), tall * way[sheet(t)].signum())]
            })
            .collect();
        let mut to = vec![(Vec2::ZERO, 0.0f32); self.verts.len()];
        for _ in 0..80 {
            to.fill((Vec2::ZERO, 0.0));
            for (t, q) in self.tris.iter().zip(&flat) {
                let p = t.map(|v| self.verts[v as usize].1);
                let (mp, mq) = ((p[0] + p[1] + p[2]) / 3.0, (q[0] + q[1] + q[2]) / 3.0);
                // Turned to lie as it does now.
                let (cos, sin) = (0..3).fold((0.0, 0.0), |(c, s), i| (c + (q[i] - mq).dot(p[i] - mp), s + (q[i] - mq).perp_dot(p[i] - mp)));
                let turn = Vec2::new(cos, sin).normalize_or(Vec2::X);
                for i in 0..3 {
                    let at = &mut to[t[i] as usize];
                    at.0 += mp + turn.rotate(q[i] - mq);
                    at.1 += 1.0;
                }
            }
            for ((v, (at, n)), held) in self.verts.iter_mut().zip(&to).zip(&self.held) {
                if *n > 0.0 && *held < 2 {
                    let at = *at / *n;
                    v.1 = if *held == 1 { Vec2::new(at.x, v.1.y) } else { at };
                }
            }
        }
    }

    /// How far each place is from an edge, along the cloth.
    fn measure(&mut self) {
        let near = self.around();
        let rim = self.rims();
        let mut far: Vec<f32> = rim.iter().map(|r| if *r { 0.0 } else { f32::MAX }).collect();
        // Edges are few rows apart: going over it a few times reaches everything that matters.
        for _ in 0..12 {
            for i in 0..far.len() {
                for q in &near[i] {
                    far[i] = far[i].min(far[*q] + self.at[i].distance(self.at[*q]));
                }
            }
        }
        self.edge = far;
        // A seam is where a place is on the picture twice.
        let mut many = vec![0u32; self.at.len()];
        self.verts.iter().for_each(|v| many[v.0] += 1);
        let mut far: Vec<f32> = many.iter().map(|n| if *n > 1 { 0.0 } else { 1.0 }).collect();
        for _ in 0..3 {
            for i in 0..far.len() {
                for q in &near[i] {
                    far[i] = far[i].min(far[*q] + self.at[i].distance(self.at[*q]));
                }
            }
        }
        // A corner where seams meet is not a seam all over: they fade out there.
        let all: Vec<usize> = self.tris.iter().map(|t| t.map(|v| self.verts[v as usize].0)).filter(|t| t.iter().all(|i| many[*i] > 1)).flatten().collect();
        all.into_iter().for_each(|i| far[i] = 0.02);
        self.seam = far;
    }

    /// A sleeve that lies on another goes with it as it moves, and where it hangs off it less
    /// so; and its front as well, where one sees what is under it. Nearer the shoulder it bends
    /// better with the body.
    fn hang_on(&self, f: &Figure, held: &mut [Vec<f32>]) {
        const FAR: f32 = 0.04;
        let shoulder = f.joint("LeftArm").x.abs().max(f.joint("RightArm").x.abs());
        // The middle of each triangle and how far its corners are from it.
        let balls: Vec<(Vec3, f32)> = f.worn.iter().map(|t| { let m = (t[0].at + t[1].at + t[2].at) / 3.0; (m, t.iter().map(|c| c.at.distance(m)).fold(0.0, f32::max)) }).collect();
        let one = |i: usize, held: &mut Vec<f32>| {
            let p = self.at[i];
            let (side, past) = match self.part[i] {
                Part::Arm(side) => (Some(side), smooth(0.03, 0.08, p.x * side - shoulder)),
                _ if p.z > 0.0 => (None, (1.0 - smooth(0.1, 0.17, p.x.abs())) * (1.0 - smooth(0.03, 0.11, p.y - self.pit))),
                _ => return,
            };
            if past == 0.0 {
                return;
            }
            let mut best: Option<(&[Held; 3], Vec3)> = None;
            let mut far = FAR;
            for (t, (m, r)) in f.worn.iter().zip(&balls) {
                let arm = (t[0].arm + t[1].arm + t[2].arm) / 3.0;
                if side.map_or(arm > 0.5, |side| arm < 0.5 || m.x * side < 0.0) || m.distance_squared(p) > (far + r).powi(2) {
                    continue;
                }
                let w = nearest(t.map(|c| c.at), p);
                let d = (t[0].at * w.x + t[1].at * w.y + t[2].at * w.z).distance(p);
                if d < far {
                    (best, far) = (Some((t, w)), d);
                }
            }
            let Some((t, w)) = best else { return };
            let much = past * (1.0 - smooth(0.014, FAR, far));
            held.iter_mut().for_each(|x| *x *= 1.0 - much);
            for (c, k) in t.iter().zip(w.to_array()) {
                c.bones.iter().zip(c.weights.to_array()).for_each(|(b, x)| held[*b as usize] += x * k * much);
            }
        };
        let each = held.len().div_ceil(8).max(1);
        std::thread::scope(|s| {
            for (n, some) in held.chunks_mut(each).enumerate() {
                let one = &one;
                s.spawn(move || some.iter_mut().enumerate().for_each(|(i, h)| one(n * each + i, h)));
            }
        });
    }

    /// Pockets on the legs stand off them.
    fn bulge(&mut self) {
        let (n, mid) = (self.normals(), self.marks.cargo());
        let mut out = vec![0.0f32; self.at.len()];
        for (v, across) in self.verts.iter().zip(&self.across) {
            let half = crate::stitch::CARGO;
            let k = smooth(half.x + 0.012, half.x - 0.02, *across) * smooth(half.y + 0.012, half.y - 0.02, (self.at[v.0].y - mid).abs());
            out[v.0] = out[v.0].max(k);
        }
        self.at.iter_mut().zip(&n).zip(&out).for_each(|((p, n), k)| *p += n.with_y(0.0) * 0.011 * k);
    }

    /// How much each place is held where it is when the cloth falls: round the neck, at the
    /// waistband, and where ribs or a cuff draw it in.
    fn held_by_sewing(&self, c: &Cut, ribbed: bool, tuck: Option<&Tuck>) -> Vec<f32> {
        let mut held = vec![0.0f32; self.at.len()];
        let mut hold = |p: usize, k: f32| held[p] = held[p].max(k);
        for line in &self.open {
            line.iter().zip([1.0, 1.0, 0.7, 0.3]).for_each(|(p, k)| hold(*p, k));
        }
        for (ring, k) in self.waist.iter().zip([1.0, 1.0, 0.5, 0.15]) {
            ring.iter().for_each(|p| hold(*p, k));
        }
        for rings in self.ends.iter().filter(|_| c.cuff) {
            rings.iter().zip([1.0, 1.0, 0.6]).for_each(|(ring, k)| ring.iter().for_each(|p| hold(*p, k)));
        }
        // Heels are close inside a leg's hem.
        for rings in self.ends.iter().filter(|e| !c.cuff && matches!(self.part[e[0][0]], Part::Leg(_))) {
            rings.iter().zip([0.75, 0.5, 0.2]).for_each(|(ring, k)| ring.iter().for_each(|p| hold(*p, k)));
        }
        if ribbed {
            let low = self.at.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            (0..self.at.len()).filter(|i| self.part[*i] == Part::Trunk).for_each(|i| hold(i, 1.0 - smooth(low + RIBS, low + RIBS + 0.03, self.at[i].y)));
        }
        if let Some(t) = tuck {
            (0..self.at.len()).filter(|i| self.part[*i] == Part::Trunk).for_each(|i| hold(i, 1.0 - smooth(0.0, 0.03, self.at[i].y - t.rim.at(self.at[i]))));
        }
        held
    }

    /// Where there is more cloth than its shape needs, 0 to 1: where a limb bends, over a cuff, a
    /// waistband or a shoe, and at the crotch; little on the chest, the back and the thighs.
    /// `drawn`: whether a top's hem is drawn in.
    fn gathers(&self, f: &Figure, drawn: bool) -> Vec<[f32; 2]> {
        let near = |p: Vec3, q: Vec3, far: f32| (-(p.distance(q) / far).powi(2)).exp();
        let bottom = !self.part.iter().any(|p| matches!(p, Part::Arm(_))) && self.open.is_empty();
        let low = self.at.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let (hips, chest) = (f.joint("Hips").y, self.pit);
        let limbs = [("Left", 1.0f32), ("Right", -1.0)].map(|(name, side)| (side, ["Arm", "ForeArm", "Hand", "Leg", "Foot"].map(|n| f.joint(&format!("{name}{n}")))));
        (self.at.iter().zip(&self.part)).map(|(p, part)| {
            if *part == Part::Skirt {
                // It hangs straight down, in folds that run down it.
                return [0.16, 0.0];
            }
            let of = |side: f32| limbs[(side < 0.0) as usize].1;
            let spare = match part {
                Part::Arm(side) => {
                    let [arm, elbow, hand, ..] = of(*side);
                    0.22 + 0.75 * near(*p, elbow, 0.11) + 0.6 * near(*p, hand, 0.13) + 0.35 * near(*p, arm, 0.1)
                }
                Part::Leg(side) if p.y < hips - 0.02 => {
                    let [.., knee, foot] = of(*side);
                    let fork = Vec3::new(0.0, hips - 0.1, 0.0);
                    0.14 + 0.5 * near(*p, knee, 0.13) + 0.8 * near(*p, foot, 0.17) + 0.5 * near(*p, fork, 0.13)
                }
                _ if bottom => 0.12,
                _ => {
                    // Down a top more and more, and most over what draws it in.
                    let down = ((chest - p.y) / (chest - low).max(0.05)).clamp(0.0, 1.0);
                    let side = smooth(0.06, 0.17, p.x.abs());
                    0.1 + if drawn { 0.75 * down.powi(2) } else { 0.42 * down } + 0.22 * side * near(p.with_z(0.0), Vec3::new(p.x, chest, 0.0), 0.12)
                }
            }.min(1.0);
            // What hangs free has no more length than it needs, only width: it falls straight.
            [spare, if *part == Part::Trunk && !bottom && !drawn { 0.0 } else { spare }]
        }).collect()
    }

    /// The same, as it is on clothes that are worn: what is spare is their width, which runs down
    /// from the chest, the seat and the thighs in long folds. Their length breaks over a shoe,
    /// behind a knee, inside an elbow and a little at the crotch, and a top's hangs from the
    /// shoulders (below 0: a little is taken up, so that it doesn't pile up on a waistband).
    fn flows(&self, f: &Figure, drawn: bool) -> Vec<[f32; 2]> {
        let near = |p: Vec3, q: Vec3, far: f32| (-(p.distance(q) / far).powi(2)).exp();
        let bottom = !self.part.iter().any(|p| matches!(p, Part::Arm(_))) && self.open.is_empty();
        let low = self.at.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let (hips, chest) = (f.joint("Hips").y, self.pit);
        let limbs = ["Left", "Right"].map(|name| ["Arm", "ForeArm", "Hand", "Leg", "Foot"].map(|n| f.joint(&format!("{name}{n}"))));
        self.at.iter().zip(&self.part).map(|(p, part)| match part {
            Part::Skirt => [0.16, 0.0],
            Part::Arm(side) => {
                let [arm, elbow, hand, ..] = limbs[(*side < 0.0) as usize];
                let bends = near(*p, elbow + Vec3::Z * 0.03, 0.09);
                [0.3 + 0.4 * bends, 0.55 * bends + 0.5 * near(*p, hand, 0.11) + 0.12 * near(*p, arm, 0.1)]
            }
            Part::Leg(side) if p.y < hips - 0.02 => {
                let [.., knee, foot] = limbs[(*side < 0.0) as usize];
                let behind = near(*p, knee - Vec3::Z * 0.05, 0.085);
                let breaks = near(p.with_y(p.y - 0.02), foot + Vec3::Z * 0.03, 0.12);
                let fork = near(*p, Vec3::new(0.0, hips - 0.08, 0.04), 0.1);
                [0.32 + 0.3 * breaks, 0.4 * behind + 0.6 * breaks + 0.2 * fork]
            }
            _ if bottom => [0.08, 0.0],
            _ => {
                let down = ((chest - p.y) / (chest - low).max(0.05)).clamp(0.0, 1.0);
                let side = smooth(0.05, 0.16, p.x.abs());
                let wide = 0.6 * down.powf(1.2) * mix(0.6, 1.0, side) + 0.3 * side * near(p.with_z(0.0), Vec3::new(p.x, chest - 0.03, 0.0), 0.1);
                [wide, if drawn { 0.5 * down.powi(3) } else { -0.25 * smooth(0.0, 0.2, down) }]
            }
        }).collect()
    }

    /// Let its cloth fall into folds, `much` from 0 to 1; what is sewn on it goes with it.
    fn fall(&mut self, held: &[f32], gathers: &[[f32; 2]], (much, flow): (f32, f32), stiff: f32, f: &Figure, under: &crate::wear::Under) {
        let many = held.len();
        self.rest = self.at.clone();
        let tris: Vec<[usize; 3]> = self.tris[..self.plain].iter().map(|t| t.map(|v| self.verts[v as usize].0)).collect();
        let (mut fine, on) = crate::drape::Fine::of(&self.at, &tris);
        // How far off what is under it, the cloth has room to fold.
        let room: Vec<f32> = (0..self.at.len()).map(|i| if i < many { mix(0.03, 1.0, smooth(0.006, 0.034, under.nearest(self.at[i]).map_or(1.0, |n| n.2))) } else { 0.0 }).collect();
        let of = |v: &dyn Fn(usize) -> f32| -> Vec<f32> { on.iter().map(|o| o.iter().map(|(p, k)| v(*p) * k).sum()).collect() };
        let [wide, tall] = [0, 1].map(|k| of(&|p| gathers.get(p).map_or(0.0, |g| g[k])));
        let gathers: Vec<[f32; 2]> = wide.into_iter().zip(tall).map(|(a, b)| [a, b]).collect();
        let (held, off, loose) = (of(&|p| held.get(p).copied().unwrap_or(1.0)), of(&|p| self.off[p] + 0.001), of(&|p| room[p]));
        let top = self.part.iter().any(|p| matches!(p, Part::Arm(_))) || !self.open.is_empty();
        let legs = self.part.iter().any(|p| matches!(p, Part::Leg(_)));
        let start = (flow > 0.0 && (top || legs)).then(|| fine.at.clone());
        fine.fall(&held, &off, &loose, &gathers, under, crate::drape::Fall { slack: 0.27 * much, stiff, pull: 0.4, reach: 0.05 });
        if let Some(start) = start {
            // A top's sleeves are left as they fell.
            let on = of(&|p| (p < many && (legs || self.part[p] == Part::Trunk)) as u8 as f32);
            let worn: Vec<(f32, f32)> = if legs {
                let of = Strode::of(f);
                start.iter().map(|p| of.at(*p)).collect()
            } else {
                let of = Worn::of(self, many);
                start.iter().map(|p| (of.at(*p), 0.9)).collect()
            };
            let back: Vec<f32> = on.iter().zip(&worn).map(|(k, w)| k * w.1 * flow).collect();
            let folds: Vec<f32> = (0..start.len()).map(|i| on[i] * (1.0 - held[i]) * mix(0.5, 1.0, loose[i]) * flow * much * worn[i].0).collect();
            fine.press(&start, &back, &folds);
        }
        let mut moved = vec![Vec3::ZERO; self.at.len()];
        let to = fine.broad(many);
        let mut cloth = vec![false; self.at.len()];
        tris.iter().flatten().for_each(|p| cloth[*p] = true);
        for i in (0..many).filter(|i| cloth[*i]) {
            let p = to[i] + under.push_close(to[i], self.off[i], CLOSE).unwrap_or_default();
            moved[i] = p - self.at[i];
        }
        for (i, on) in &self.stuck {
            moved[*i] = on.iter().map(|(p, k)| moved[*p] * *k).sum();
        }
        for (i, p) in &self.lips {
            moved[*i] = moved[*p];
        }
        self.at.iter_mut().zip(moved).for_each(|(p, d)| *p += d);
        self.fine = Some(fine);
    }

    /// Hold each place by the bones of the skin nearest to it, evenly from one to the next.
    fn hang(&mut self, f: &Figure, outer: bool) {
        let body = Body::get();
        // By height, for the nearest.
        let mut by: Vec<usize> = (0..f.at.len()).filter(|v| f.out[*v] != Vec3::ZERO).collect();
        by.sort_by(|a, b| f.at[*a].y.total_cmp(&f.at[*b].y));
        let ys: Vec<f32> = by.iter().map(|v| f.at[*v].y).collect();
        let joints = body.joints.len();
        let near = self.around();
        let of = |i: usize, part: Part| -> (Vec<f32>, f32, f32) {
            let p = self.on[i];
            let ok = |v: usize| {
                let (k, x) = (parts()[v], f.at[v].x);
                match part {
                    Part::Trunk => k[0] < 0.6 && k[3] < 0.6,
                    Part::Arm(side) => k[0] > 0.15 && x * side > 0.0,
                    Part::Leg(side) => k[0] < 0.1 && k[2] < 0.5 && x * side > -0.002,
                    Part::Foot(side) => k[0] < 0.1 && x * side > 0.0,
                    Part::Skirt => k[0] < 0.1 && k[2] < 0.5,
                }
            };
            let mut best: Vec<(f32, usize)> = vec![];
            let start = ys.partition_point(|y| *y < p.y);
            let (mut a, mut b) = (start, start);
            loop {
                let worst = if best.len() < 6 { f32::MAX } else { best[5].0 };
                let (da, db) = (if a > 0 { p.y - ys[a - 1] } else { f32::MAX }, if b < ys.len() { ys[b] - p.y } else { f32::MAX });
                let d = da.min(db);
                if d == f32::MAX || d * d > worst {
                    break;
                }
                let v = if da <= db { a -= 1; by[a] } else { b += 1; by[b - 1] };
                if !ok(v) {
                    continue;
                }
                let d = f.at[v].distance_squared(p);
                if d < worst {
                    let k = best.partition_point(|x| x.0 < d);
                    best.insert(k, (d, v));
                    best.truncate(6);
                }
            }
            // How loose it is there: what lies on the skin goes with it, and what hangs goes
            // with all that is round it.
            let far = best.first().map_or(0.0, |b| f.at[b.1].distance(self.at[i]));
            let loose = smooth(0.008, 0.03, far);
            let soft = mix(2e-5, 2e-4, loose);
            let mut w = vec![0.0; joints];
            let mut sum = 0.0;
            for (d, v) in best {
                let k = 1.0 / (d + soft);
                sum += k;
                body.bones[v].iter().zip(body.weights[v].to_array()).for_each(|(b, x)| w[*b as usize] += x * k);
            }
            w.iter_mut().for_each(|x| *x /= sum.max(1e-9));
            (w, loose, far)
        };
        let knee = f.joint("LeftLeg").y;
        let short = smooth(knee, knee + 0.11, self.at.iter().map(|p| p.y).fold(f32::MAX, f32::min));
        let at = |name: &str| body.joints.iter().position(|j| j.name.trim_start_matches("mixamorig:") == name).unwrap_or(0);
        let shins = [("LeftUpLeg", "LeftLeg"), ("RightUpLeg", "RightLeg")].map(|(a, b)| (at(a), at(b)));
        let apart = f.joint("LeftLeg").x.abs().max(0.04) * 0.3;
        let one = |i: usize| -> (Vec<f32>, f32) {
            if self.part[i] != Part::Skirt {
                let (w, loose, _) = of(i, self.part[i]);
                return (w, loose);
            }
            // With the leg on its side, and with both between them. What stands well off them
            // goes less with either, and hangs from the hips.
            let ((a, one, far), (b, two, other)) = (of(i, Part::Leg(1.0)), of(i, Part::Leg(-1.0)));
            let free = smooth(0.05, 0.3, far.min(other));
            // Below the knees it hangs from both, or one shin going back would take the hem up
            // with it; as one sits both do the same.
            let p = self.on[i];
            let below = smooth(knee + 0.02, knee - 0.22, p.y);
            let behind = smooth(0.03, -0.05, p.z - f.joint("LeftLeg").z);
            let both = (free * mix(0.1, 0.5, behind)).max(below * mix(0.25, 0.75, behind) * mix(0.25, 1.0, smooth(0.01, 0.07, far.min(other))));
            // In front a knee comes up under it, and takes it along.
            // But a short one's hem no further than to lie on it.
            let (off, deep) = (far.min(other), (f.joint("LeftUpLeg").y - p.y).max(0.05));
            let ahead = mix(free * 0.06, 0.5 * ((off - 0.055) / (off + deep)).max(0.0), short);
            let free = mix(ahead, free * 0.4, behind);
            let left = mix(smooth(-apart, apart, p.x), 0.5, both);
            let mut w: Vec<f32> = a.iter().zip(&b).map(|(a, b)| mix(*b, *a, left) * (1.0 - free)).collect();
            for (thigh, shin) in shins {
                let some = w[shin] * below * mix(0.1, 0.3, behind);
                w[shin] -= some;
                w[thigh] += some;
            }
            w[at("Hips")] += free;
            (w, one.min(two))
        };
        let n = self.at.len();
        let (mut held, loose): (Vec<Vec<f32>>, Vec<f32>) = std::thread::scope(|s| {
            let each = n.div_ceil(8);
            let one = &one;
            let all: Vec<_> = (0..n).step_by(each).map(|a| s.spawn(move || (a..(a + each).min(n)).map(one).collect::<Vec<_>>())).collect();
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        for _ in 0..3 {
            let was = held.clone();
            for (i, h) in held.iter_mut().enumerate() {
                let much = if self.part[i] == Part::Skirt { 0.15 } else { mix(0.12, 0.5, loose[i]) };
                let k = much / near[i].len().max(1) as f32;
                h.iter_mut().for_each(|x| *x *= 1.0 - much);
                near[i].iter().for_each(|q| h.iter_mut().zip(&was[*q]).for_each(|(x, y)| *x += y * k));
            }
        }
        if outer {
            self.hang_on(f, &mut held);
        }
        for (i, on) in &self.stuck {
            let mut to = vec![0.0; joints];
            on.iter().for_each(|(v, k)| to.iter_mut().zip(&held[*v]).for_each(|(x, y)| *x += y * k));
            held[*i] = to;
        }
        for (i, p) in &self.lips {
            held[*i] = held[*p].clone();
        }
        (self.bones, self.weights) = held
            .iter()
            .map(|h| {
                let mut by: Vec<(f32, u16)> = h.iter().enumerate().filter(|x| *x.1 > 1e-4).map(|(b, w)| (*w, b as u16)).collect();
                by.sort_by(|a, b| b.0.total_cmp(&a.0));
                by.resize(4, (0.0, 0));
                let w = Vec4::new(by[0].0, by[1].0, by[2].0, by[3].0);
                ([by[0].1, by[1].1, by[2].1, by[3].1], w / w.element_sum().max(1e-6))
            })
            .unzip();
    }
}

/// Where a top somebody wears has its folds: from under the arms down and in, from the chest
/// down, at the sides of the waist, and wide ones at the hem. No two sides are alike, and nor
/// are two bodies; both change evenly with their shape.
struct Worn {
    pit: f32,
    hem: f32,
    /// How far out its sides are under the arms.
    wide: f32,
    /// How far forward its sides are.
    mid: f32,
    /// What makes this body's its own.
    own: f32,
}

impl Worn {
    fn of(g: &Garment, many: usize) -> Worn {
        let trunk = || (0..many).filter(|i| g.part[*i] == Part::Trunk).map(|i| g.at[i]);
        let hem = trunk().map(|p| p.y).fold(f32::MAX, f32::min);
        let side = trunk().filter(|p| (p.y - g.pit + 0.03).abs() < 0.03).fold(Vec3::ZERO, |a, p| if p.x > a.x { p } else { a });
        let wide = side.x.max(0.1);
        Worn { pit: g.pit, hem, wide, mid: side.z, own: (g.pit + wide * 3.0) * 9.0 }
    }

    /// How far out a place is raised, in metres, on cloth that folds as much as it can.
    fn at(&self, p: Vec3) -> f32 {
        let long = (self.pit - self.hem).max(0.1);
        // Across from the middle to the side, and down from under the arm to the hem.
        let q = Vec2::new(p.x / self.wide, (self.pit - p.y) / long);
        let (front, half) = (p.z >= self.mid, if p.x > 0.0 { 0.0 } else { 1.0 });
        let differs = |k: f32| (self.own * (1.0 + 0.37 * k) + k * 2.4 + half * 1.9).sin();
        let x = q.x.abs();
        // A soft ridge with a hollow to either side, fading out at its ends.
        let fold = |k: f32, a: [f32; 2], b: [f32; 2], w: f32| {
            let d = Vec2::new(0.05 * differs(k), 0.05 * differs(k + 9.0));
            let (a, b) = (Vec2::from(a) + d, Vec2::from(b) + Vec2::new(d.y, -d.x));
            let scale = Vec2::new(self.wide, long);
            let (p, a, b) = (Vec2::new(x, q.y) * scale, a * scale, b * scale);
            (1.0 + 0.35 * differs(k + 2.0)) * ridge(p, a, b, w, 0.09 * differs(k + 4.0))
        };
        let mut h = 0.0;
        if front {
            h += fold(0.0, [0.92, -0.06], [0.42, 0.42], 0.011) + 0.8 * fold(1.0, [0.98, 0.1], [0.62, 0.62], 0.012) + 0.55 * fold(2.0, [0.8, -0.3], [0.6, 0.05], 0.012);
            h += 0.6 * fold(3.0, [0.38, 0.28], [0.3, 0.9], 0.015);
        } else {
            h += 0.9 * fold(5.0, [0.9, -0.1], [0.45, 0.35], 0.012) + 0.8 * fold(6.0, [0.62, 0.05], [0.4, 0.75], 0.014) + 0.6 * fold(7.0, [0.95, 0.15], [0.7, 0.6], 0.012);
            h += 0.5 * fold(8.0, [0.16, 0.2], [0.2, 0.7], 0.014);
        }
        // Where the waist goes in, short ones round the side.
        h += 0.5 * fold(10.0, [1.0, 0.52], [0.6, 0.66], 0.009) + 0.4 * fold(11.0, [1.0, 0.64], [0.72, 0.73], 0.008);
        // Wide ones at the hem.
        let down = smooth(0.45, 1.0, q.y);
        let round = p.x.atan2(p.z - self.mid);
        h += 0.55 * down * ((round * 7.0 + self.own + 1.3 * (round * 2.0 + self.own).sin()).sin() + 0.5 * (round * 12.0 + self.own * 1.7).sin());
        h * 0.016
    }
}

/// How high a fold from `a` to `b` is at `p`, up to 1: a soft ridge `w` wide with a hollow to
/// either side, which fades out at its ends and bends a little on the way.
fn ridge(p: Vec2, a: Vec2, b: Vec2, w: f32, bend: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    let c = a.lerp(b, t) + (b - a).perp() * bend * (t * PI).sin();
    let d = p.distance(c) / (w * mix(0.8, 1.3, t));
    (t * PI).sin().max(0.0).powf(0.6) * ((-d * d).exp() - 0.45 * (-(d - 1.7).powi(2) * 1.6).exp())
}

/// Where trousers somebody wears have theirs: from the crotch out across the thighs, down the
/// outside, and from behind the knees round to the front. What breaks over a shoe is left as it
/// fell.
struct Strode {
    /// Of the left leg and the right: the hip, the knee and the ankle.
    legs: [[Vec3; 3]; 2],
    fork: f32,
    own: f32,
}

impl Strode {
    fn of(f: &Figure) -> Strode {
        let legs = ["Left", "Right"].map(|name| ["UpLeg", "Leg", "Foot"].map(|n| f.joint(&format!("{name}{n}"))));
        Strode { legs, fork: legs[0][0].y - 0.05, own: (legs[0][0].y + legs[0][1].x * 3.0) * 9.0 }
    }

    /// How far out a place is raised, in metres, on cloth that folds as much as it can; and how
    /// much of how it was cut it goes back to.
    fn at(&self, p: Vec3) -> (f32, f32) {
        const ROUND: f32 = 0.075;
        let half = if p.x > 0.0 { 0.0 } else { 1.0 };
        let [hip, knee, ankle] = self.legs[half as usize];
        let c = if p.y > knee.y { knee.lerp(hip, (p.y - knee.y) / (hip.y - knee.y)) } else { knee.lerp(ankle, (knee.y - p.y) / (knee.y - ankle.y)) };
        // Round from the front, by the outside to the back; and up from the knee.
        let round = ((p.x - c.x) * if half == 0.0 { 1.0 } else { -1.0 }).atan2(p.z - c.z);
        let up = p.y - knee.y;
        let differs = |k: f32| (self.own * (1.0 + 0.37 * k) + k * 2.4 + half * 1.9).sin();
        let fold = |k: f32, a: [f32; 2], b: [f32; 2], w: f32| {
            let to = |[r, y]: [f32; 2]| Vec2::new((r + 0.18 * differs(k + r)) * ROUND, (y + 0.03 * differs(k + y + 9.0)) * if y > 0.0 { self.fork - knee.y } else { knee.y - ankle.y });
            let (a, b) = (to(a), to(b));
            // The short way round from the middle of it.
            let mid = (a.x + b.x) / 2.0 / ROUND;
            let r = mid + (round - mid + PI).rem_euclid(2.0 * PI) - PI;
            (1.0 + 0.35 * differs(k + 2.0)) * ridge(Vec2::new(r * ROUND, up), a, b, w, 0.12 * differs(k + 4.0))
        };
        let mut h = 0.0;
        // Out from the crotch, and down the thigh from the hip.
        h += 0.3 * fold(0.0, [-1.3, 1.02], [0.35, 0.86], 0.011) + 0.32 * fold(1.0, [-1.4, 0.92], [-0.1, 0.66], 0.012);
        h += 0.5 * fold(2.0, [1.5, 0.85], [0.9, 0.2], 0.014) + 0.3 * fold(3.0, [0.5, 0.62], [0.2, 0.2], 0.016);
        // Round the knee from behind it, up and down.
        h += 0.8 * fold(4.0, [2.6, 0.04], [0.9, 0.26], 0.010) + 0.75 * fold(5.0, [2.7, -0.06], [0.9, -0.22], 0.010);
        h += 0.75 * fold(6.0, [-2.6, 0.03], [-0.9, 0.2], 0.010) + 0.7 * fold(7.0, [-2.6, -0.08], [-0.8, -0.26], 0.010);
        h += 0.5 * fold(8.0, [2.5, 0.16], [1.3, 0.4], 0.011) + 0.45 * fold(9.0, [-2.4, 0.15], [-1.4, 0.38], 0.011);
        // Behind it, and under the seat.
        h += 0.7 * fold(10.0, [2.4, 0.0], [3.9, 0.03], 0.009) + 0.3 * fold(11.0, [2.5, 0.92], [3.9, 0.98], 0.011);
        // Down the shin.
        h += 0.4 * fold(12.0, [0.9, -0.2], [0.35, -0.62], 0.013) + 0.35 * fold(13.0, [-1.0, -0.25], [-0.5, -0.65], 0.013);
        // It breaks over the front of a shoe, and less down its heel.
        let shoe = (1.0 - smooth(0.13, 0.24, p.y - ankle.y)) * mix(1.0, 0.45, smooth(1.2, 2.2, round.abs()));
        (h * 0.016 * (1.0 - shoe), 1.0 - shoe)
    }
}

/// The nearest of a triangle to `p`, as its corners' shares.
fn nearest([a, b, c]: [Vec3; 3], p: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    let on = |s: f32, i: usize, j: usize| { let s = s.clamp(0.0, 1.0); let mut w = Vec3::ZERO; w[i] = 1.0 - s; w[j] = s; w };
    let (aa, bb, cc) = (ab.dot(ab), ac.dot(ac), ab.dot(ac));
    let k = aa * bb - cc * cc;
    let (v, w) = ((bb * d1 - cc * d2) / k, (aa * d2 - cc * d1) / k);
    if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
        return Vec3::new(1.0 - v - w, v, w);
    }
    let bc = c - b;
    [on(d1 / aa, 0, 1), on(d2 / bb, 0, 2), on((p - b).dot(bc) / bc.dot(bc), 1, 2)]
        .into_iter()
        .min_by(|x, y| { let far = |w: &Vec3| (a * w.x + b * w.y + c * w.z).distance_squared(p); far(x).total_cmp(&far(y)) })
        .unwrap()
}

/// Whether a ray meets a triangle.
fn hit([a, b, c]: [Vec3; 3], from: Vec3, way: Vec3) -> bool {
    let (e, f) = (b - a, c - a);
    let h = way.cross(f);
    let k = e.dot(h);
    if k.abs() < 1e-12 {
        return false;
    }
    let s = from - a;
    let u = s.dot(h) / k;
    let q = s.cross(e);
    let v = way.dot(q) / k;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && f.dot(q) / k > 0.0
}

/// Whether anything can be seen of a place from outside `cloth`, looking at it more or less
/// straight.
pub(crate) fn bared(cloth: &[[Vec3; 3]], p: Vec3, n: Vec3) -> bool {
    let side = n.any_orthonormal_vector();
    let up = n.cross(side);
    [n, n + side * 0.7, n - side * 0.7, n + up * 0.7, n - up * 0.7].iter().any(|d| !cloth.iter().any(|t| hit(*t, p + n * 5e-4, *d)))
}

/// How a shape is cut.
#[derive(Clone, Copy)]
struct Room {
    /// Round the trunk or hips, and how fast it may come in going down.
    body: f32,
    fall: f32,
    /// The same of sleeves or legs.
    limb: f32,
    limb_fall: f32,
    /// How far past the shoulder its seam is, and the armhole below the arm (or the crotch).
    drop: f32,
    deep: f32,
}

const TIGHT: Room = Room { body: 0.004, fall: 0.85, limb: 0.004, limb_fall: 1.0, drop: 0.0, deep: 0.004 };
const REGULAR: Room = Room { body: 0.018, fall: 0.08, limb: 0.018, limb_fall: 0.12, drop: 0.008, deep: 0.02 };
const BAGGY: Room = Room { body: 0.05, fall: 0.0, limb: 0.042, limb_fall: 0.0, drop: 0.05, deep: 0.06 };

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// From -1 over 0 to 1, along three values.
fn three(v: f32, of: [f32; 3]) -> f32 {
    if v < 0.0 { mix(of[0], of[1], v + 1.0) } else { mix(of[1], of[2], v) }
}

/// What is cut in one shape, made into the one asked for.
fn blend(fit: f32, cut: impl Fn(Room) -> Garment + Sync) -> Garment {
    blend_of(fit, [TIGHT, REGULAR, BAGGY], cut)
}

fn blend_of(fit: f32, [tight, regular, baggy]: [Room; 3], cut: impl Fn(Room) -> Garment + Sync) -> Garment {
    let (a, b, k) = if fit < 0.0 { (tight, regular, fit + 1.0) } else { (regular, baggy, fit) };
    let (mut one, two) = std::thread::scope(|s| {
        let t = s.spawn(|| cut(b));
        (cut(a), t.join().unwrap())
    });
    assert_eq!((one.at.len(), one.verts.len()), (two.at.len(), two.verts.len()), "two fits of one cut are laid out alike");
    one.at.iter_mut().zip(&two.at).for_each(|(p, q)| *p = p.lerp(*q, k));
    one.on.iter_mut().zip(&two.on).for_each(|(p, q)| *p = p.lerp(*q, k));
    one.across.iter_mut().zip(&two.across).for_each(|(p, q)| *p += (q - *p) * k);
    one.verts.iter_mut().zip(&two.verts).for_each(|(p, q)| p.1 = p.1.lerp(q.1, k));
    one
}

fn finish(mut g: Garment, c: &Cut, (outer, ribbed): (bool, bool), f: &Figure, under: &crate::wear::Under, tuck: Option<&Tuck>, stiff: f32) -> Garment {
    g.clear(under);
    g.settle(4, under);
    for (i, d) in std::mem::take(&mut g.pleats) {
        g.at[i] += d;
    }
    tuck.iter().for_each(|t| g.tuck(t));
    let held = g.held_by_sewing(c, ribbed, tuck);
    let drawn = ribbed || tuck.is_some();
    let gathers = if c.folds <= -1.0 {
        vec![]
    } else if c.flow <= -1.0 {
        g.gathers(f, drawn)
    } else {
        let k = (c.flow + 1.0) / 2.0;
        g.gathers(f, drawn).into_iter().zip(g.flows(f, drawn)).map(|(a, b)| [mix(a[0], b[0], k), mix(a[1], b[1], k)]).collect()
    };
    g.trim(c, outer, under);
    g.flatten();
    g.shrink();
    g.fit_picture();
    g.measure();
    g.fold();
    g.edge.resize(g.at.len(), 0.0);
    g.seam.resize(g.at.len(), 1.0);
    let of = &g.at[..held.len()];
    let legs = g.part.iter().any(|p| matches!(p, Part::Leg(_))) || g.is_skirt() && g.open.is_empty();
    let trunk = |i: &usize| legs || g.part[*i] == Part::Trunk;
    g.marks = Marks {
        low: of.iter().map(|p| p.y).fold(f32::MAX, f32::min),
        high: of.iter().map(|p| p.y).fold(f32::MIN, f32::max),
        pit: g.pit,
        waist: g.marks.waist,
        knee: f.joint("LeftLeg").y,
        hips: f.joint("Hips").y,
        wide: (0..of.len()).filter(trunk).filter(|i| if legs { (of[*i].y - f.joint("Hips").y).abs() < 0.03 } else { of[*i].y < g.pit }).map(|i| of[i].x).fold(0.0, f32::max),
        side: vec![],
        feet: g.marks.feet,
    };
    if legs {
        let edge: Vec<Vec3> = g.verts.iter().zip(&g.across).filter(|(v, far)| **far == 0.0 && v.0 < held.len() && g.at[v.0].x > 0.0).map(|(v, _)| g.at[v.0]).collect();
        g.marks.straighten(edge.into_iter());
    }
    if c.cargo {
        g.bulge();
    }
    if c.folds > -1.0 {
        g.fall(&held, &gathers, ((c.folds + 1.0) / 2.0, (c.flow + 1.0) / 2.0), stiff, f, under);
    }
    g.hang(f, outer);
    g
}

/// How tall the turned up end of a leg is.
const TURN_UP: f32 = 0.042;
/// Where that is on its picture, over the legs.
pub(crate) const TURNED: f32 = 1.5;
/// Where a top's collar and cuffs are on its picture, over everything else.
pub(crate) const TRIMS: f32 = 1.8;
/// Its sleeves, the two halves of a hood, what runs down its front (in the middle, or this far to
/// either side) and buttons.
pub(crate) const SLEEVES: f32 = 1.02;
pub(crate) const HOOD: f32 = 1.71;
pub(crate) const STRIPS: f32 = 0.9;
pub(crate) const APART: f32 = 0.04;
pub(crate) const BUTTONS: f32 = 1.06;
/// How tall the ribs at a jacket's hem are.
pub(crate) const RIBS: f32 = 0.048;

/// Cut something for this body. `c.tucked` for a bottom: that a top goes in it.
pub(crate) fn cut(id: &str, c: &Cut, f: &Figure, under: &crate::wear::Under, tuck: Option<&Tuck>, stiff: f32) -> Garment {
    let g = match id {
        "base_boots" => return boots(c, f, under),
        "base_bottom" => blend(c.fit, |r| trousers(c, f, r)),
        "base_skirt" => blend(c.fit, |r| skirt(c, f, r)),
        _ => {
            let over = if Cut::is_outer(id) { [Room { drop: 0.008, deep: 0.012, ..TIGHT }, Room { body: 0.016, limb: 0.014, drop: 0.014, ..REGULAR }, Room { body: 0.042, limb: 0.034, ..BAGGY }] } else { [TIGHT, REGULAR, BAGGY] };
            blend_of(c.fit, over, |r| shirt(id, c, f, r, tuck))
        }
    };
    finish(g, c, (Cut::is_outer(id), c.is_ribbed(id)), f, under, tuck, stiff)
}

/// Columns of a panel of a shirt, from side to side.
const WIDE: usize = 24;
/// Rows from under the arm to the shoulder.
const YOKE: usize = 9;
/// Columns of each shoulder's seam.
const SEAM: usize = 5;

/// The front or back of the chest as how far it stands out, by x and y in centimetres.
struct Relief {
    from: Vec2,
    size: [usize; 2],
    z: Vec<f32>,
}

impl Relief {
    fn at(&self, x: f32, y: f32) -> f32 {
        let p = ((Vec2::new(x, y) - self.from) / STEP).clamp(Vec2::ZERO, Vec2::new(self.size[0] as f32 - 1.001, self.size[1] as f32 - 1.001));
        let (i, j) = (p.x as usize, p.y as usize);
        let z = |i: usize, j: usize| self.z[j * self.size[0] + i];
        mix(mix(z(i, j), z(i + 1, j), p.x.fract()), mix(z(i, j + 1), z(i + 1, j + 1), p.x.fract()), p.y.fract())
    }
}

/// The line a string over points would take, at each of them (`None`: no point there).
fn taut(v: &[Option<f32>]) -> Vec<f32> {
    let mut held: Vec<(f32, f32)> = vec![];
    for (i, z) in v.iter().enumerate().filter_map(|(i, z)| z.map(|z| (i as f32, z))) {
        while let [.., a, b] = held[..] {
            if (b.0 - a.0) * (z - a.1) - (b.1 - a.1) * (i - a.0) < 0.0 {
                break;
            }
            held.pop();
        }
        held.push((i, z));
    }
    let Some((first, last)) = held.first().copied().zip(held.last().copied()) else { return vec![0.0; v.len()] };
    let mut k = 0;
    (0..v.len())
        .map(|i| {
            let x = i as f32;
            if x <= first.0 {
                return first.1;
            }
            if x >= last.0 {
                return last.1;
            }
            while held[k + 1].0 < x {
                k += 1;
            }
            mix(held[k].1, held[k + 1].1, (x - held[k].0) / (held[k + 1].0 - held[k].0))
        })
        .collect()
}

#[allow(clippy::needless_range_loop)]
fn shirt(id: &str, c: &Cut, f: &Figure, room: Room, tuck: Option<&Tuck>) -> Garment {
    let mut g = Garment::default();
    let (outer, ribbed) = (Cut::is_outer(id), c.is_ribbed(id));
    let tip = f.joint("LeftArm").x.abs().max(f.joint("RightArm").x.abs());
    // Under the arm: where what is half the arm's is lowest.
    let pit = f.points.iter().filter(|p| (0.4..0.6).contains(&p.arm)).map(|p| p.at.y).fold(f32::MAX, f32::min);
    let hips = f.joint("Hips").y;
    g.round = hips - 0.06;
    g.pit = pit;
    let dress = id == "base_dress";
    let trunk = |p: &&Point| p.arm < 0.5 && p.head < 0.5 && (!dress || p.foot < 0.5);

    // Round the trunk, from a little over the arm's pit down.
    let top = pit + 0.03;
    let low = if dress { 0.03 } else { 0.25f32 };
    let n = ((top - low) / STEP) as usize + 1;
    let mut ends = vec![(f32::MAX, f32::MIN); n];
    for p in f.points.iter().filter(trunk) {
        let s = (top - p.at.y) / STEP;
        if s >= 0.0 && (s as usize) < n {
            let e = &mut ends[s as usize];
            *e = (e.0.min(p.at.z), e.1.max(p.at.z));
        }
    }
    let mids: Vec<f32> = ends.iter().map(|e| if e.0 > e.1 { 0.0 } else { (e.0 + e.1) / 2.0 }).collect();
    let mid = |i: usize| {
        // Round both legs its middle doesn't go to and fro with them.
        let near = 6 + if dress { (24.0 * smooth(hips + 0.1, hips - 0.15, top - i as f32 * STEP)) as usize } else { 0 };
        let of = &mids[i.saturating_sub(near)..(i + near + 1).min(n)];
        of.iter().sum::<f32>() / of.len() as f32
    };
    let frames = (0..n).map(|i| (Vec3::new(0.0, top - i as f32 * STEP, mid(i)), Vec3::Z, Vec3::X)).collect();
    let body = Slices::new(frames, f.points.iter().filter(trunk).map(|p| ((top - p.at.y) / STEP, p.at)));
    let bare = body.clone();
    let rests = (c.drape + 1.0) / 2.0;
    let skirt = dress.then(|| {
        // Where the trunk is narrowest, or under the bust, or on the hips.
        let round = |i: usize| bare.reach[i].iter().sum::<f32>();
        let (a, b) = (((top - pit + 0.07) / STEP) as usize, ((top - hips - 0.04) / STEP) as usize);
        let narrow = (a..b.max(a + 1)).min_by(|x, y| round(*x).total_cmp(&round(*y))).map_or(hips + 0.12, |i| top - i as f32 * STEP);
        Skirt::of(c, f, three(c.rise, [mix(hips, narrow, 0.3), narrow, mix(narrow, pit, 0.6)]))
    });
    let mut body = body.draped(|i, k| room.body * mix(0.5, 1.1, (k as f32 / ROUND as f32 * TAU).sin().abs()) * smooth(-4.0, 10.0, i as f32).max(0.5), |_| room.fall);
    if rests > 0.0 {
        body.rest(&bare, rests, room.body, room.fall);
    }
    if let Some(s) = &skirt {
        g.marks.waist = s.waist;
        // Drawn in at the waist, and out again below it.
        for (i, (to, bare)) in body.reach.iter_mut().zip(&bare.reach).enumerate() {
            let k = (c.waist + 1.0) / 2.0 * (-((top - i as f32 * STEP - s.waist) / 0.075).powi(2)).exp();
            to.iter_mut().zip(bare).for_each(|(to, bare)| *to = mix(*to, to.min(bare + 0.006), k));
        }
        s.flare(c, f, &mut body, top);
    }
    if let Some(t) = tuck {
        // Held in by the waistband, it comes out over it.
        for (i, (to, bare)) in body.reach.iter_mut().zip(&bare.reach).enumerate() {
            for (way, (to, bare)) in to.iter_mut().zip(bare).enumerate() {
                let over = top - i as f32 * STEP - t.rim.towards(way as f32 / ROUND as f32 * TAU);
                *to = mix(bare + 0.003, *to, ((over - 0.005) / 0.07).clamp(0.0, 1.0).powf(0.6));
            }
        }
    }

    let hole = pit - room.deep;
    let hem = three(c.length, if outer { [mix(hips, pit, 0.55), hips - 0.035, hips - 0.26] } else { [mix(hips, pit, 0.62), hips - 0.01, hips - 0.2] }).min(pit - if ribbed { 0.18 } else { 0.1 });
    let hem = skirt.as_ref().map_or(hem, |s| s.hem);
    if ribbed {
        // Drawn in by its ribs, it hangs over them.
        for (i, (to, bare)) in body.reach.iter_mut().zip(&bare.reach).enumerate() {
            let k = ((top - i as f32 * STEP - hem - RIBS) / 0.08).clamp(0.0, 1.0).powf(0.6);
            to.iter_mut().zip(bare).for_each(|(to, bare)| *to = to.min(mix(bare + 0.008, *to, k)));
        }
    }
    let even = |from: f32, n: usize, r: usize| mix(from, hole, r as f32 / n as f32);
    // How high each row is: even ones, or closer where it goes into the waistband.
    let n = match tuck {
        Some(t) => ((pit - t.rim.top() - 0.03) / 0.028).round().max(2.0) as usize,
        None if ribbed => ((pit - hem - RIBS - 0.03) / 0.036).round().max(2.0) as usize,
        None => ((pit - hem) / if dress { 0.046 } else if outer { 0.036 } else { 0.028 }).round().max(3.0) as usize,
    };
    let down = if tuck.is_some() || ribbed { n + 3 } else { n };

    // The chest, back and shoulders over that, between the armholes.
    let edge = tip + room.drop;
    let wide = edge + 0.05;
    let from = Vec2::new(-wide, hole - 0.05);
    let high = f.points.iter().filter(|p| p.head < 0.5).map(|p| p.at.y).fold(f32::MIN, f32::max);
    let size = [(2.0 * wide / STEP) as usize + 2, ((high - from.y) / STEP) as usize + 4];
    let mut ridge = vec![(f32::MIN, 0.0f32); size[0]];
    let mut sides = [vec![None; size[0] * size[1]], vec![None; size[0] * size[1]]];
    for p in f.points.iter().filter(|p| p.at.x.abs() < wide && p.at.y > from.y && (p.arm < 0.5 || p.at.y > pit + 0.02) && p.head < 0.75) {
        let q = (p.at.truncate() - from) / STEP;
        for i in [q.x.floor() as usize, q.x.ceil() as usize] {
            for j in [q.y.floor() as usize, q.y.ceil() as usize] {
                if i < size[0] && j < size[1] {
                    for (side, way) in sides.iter_mut().zip([1.0, -1.0]) {
                        let z: &mut Option<f32> = &mut side[j * size[0] + i];
                        *z = Some(z.map_or(p.at.z * way, |z| z.max(p.at.z * way)));
                    }
                }
            }
            if p.head < 0.5 && i < size[0] && p.at.y > ridge[i].0 {
                ridge[i] = (p.at.y, p.at.z);
            }
        }
    }
    let [front, back] = sides.map(|mut z| {
        // Over the hollows, from side to side and then from the bust to the shoulder.
        for j in 0..size[1] {
            let row: Vec<Option<f32>> = z[j * size[0]..(j + 1) * size[0]].to_vec();
            if row.iter().any(|z| z.is_some()) {
                let (a, b) = (row.iter().position(|z| z.is_some()).unwrap(), row.iter().rposition(|z| z.is_some()).unwrap());
                let held = taut(&row);
                (a..=b).for_each(|i| z[j * size[0] + i] = Some(held[i]));
            }
        }
        let mut out = vec![0.0; z.len()];
        for i in 0..size[0] {
            let held = taut(&(0..size[1]).map(|j| z[j * size[0] + i]).collect::<Vec<_>>());
            held.into_iter().enumerate().for_each(|(j, v)| out[j * size[0] + i] = v);
        }
        for _ in 0..2 {
            let was = out.clone();
            for j in 1..size[1] - 1 {
                for i in 1..size[0] - 1 {
                    let k = j * size[0] + i;
                    out[k] = was[k] * 0.4 + (was[k - 1] + was[k + 1] + was[k - size[0]] + was[k + size[0]]) * 0.15;
                }
            }
        }
        Relief { from, size, z: out }
    });
    for _ in 0..3 {
        let was = ridge.clone();
        for i in 1..ridge.len() - 1 {
            if was[i - 1].0 > 0.0 && was[i + 1].0 > 0.0 {
                ridge[i] = ((was[i - 1].0 + was[i].0 * 2.0 + was[i + 1].0) / 4.0, (was[i - 1].1 + was[i].1 * 2.0 + was[i + 1].1) / 4.0);
            }
        }
    }
    let ridge = |x: f32| {
        let s = ((x + wide) / STEP).clamp(0.0, size[0] as f32 - 1.001);
        let (a, b) = (ridge[s as usize], ridge[s as usize + 1]);
        (mix(a.0, b.0, s.fract()), mix(a.1, b.1, s.fract()))
    };

    // The opening: how far out on the shoulder, and how low in front and behind.
    let neck = f.joint("Neck");
    let throat = f.throat();
    let (open, front_low, back_low) = match c.neck {
        _ if outer => (throat + 0.03, 0.075, 0.012),
        Neck::Crew => (throat + 0.016, 0.065, 0.018),
        Neck::Scoop => (throat + 0.034, 0.135, 0.035),
        Neck::V => (throat + 0.02, 0.16, 0.018),
        Neck::High => (throat + 0.008, 0.045, 0.006),
    };

    // The panels. Places where front and back meet are one.
    let around = |j: usize, side: usize| FRAC_PI_2 + [-1.0, 1.0][side] * PI * j as f32 / WIDE as f32;
    let ring = |y: f32, angle: f32| body.at((top - y) / STEP, angle);
    let split = skirt.as_ref().map_or(0, |s| s.slit_rows(f, |r| mix(hem, pit, r as f32 / n as f32), n - 2));
    let side_x = [ring(hole, FRAC_PI_2).x, -ring(hole, -FRAC_PI_2).x];
    let mut panels: [Vec<Vec<usize>>; 2] = [vec![], vec![]];
    for r in 0..=down + YOKE {
        for side in 0..2 {
            let mut row = vec![];
            for j in 0..=WIDE {
                let seam = j == 0 || j == WIDE;
                if side == 1 && (r <= down && seam || r == down + YOKE && !(SEAM..=WIDE - SEAM).contains(&j) || r == down + YOKE && (j == SEAM || j == WIDE - SEAM)) {
                    row.push(panels[0][r][j]);
                    continue;
                }
                let at = if r <= down {
                    {
                    let y = match tuck {
                        None if ribbed => [hem, hem + RIBS, hem + RIBS + 0.009].get(r).copied().unwrap_or_else(|| even(hem + RIBS + 0.03, n, r - 3)),
                        None => even(skirt.as_ref().map_or(hem, |s| s.hem_at(around(j, side))), n, r),
                        Some(t) => {
                            let rim = t.rim.at(ring(t.rim.top(), around(j, side)));
                            [rim - t.deep, rim - 0.006, rim + 0.006].get(r).copied().unwrap_or_else(|| even(rim + 0.03, n, r - 3))
                        }
                    };
                    ring(y, around(j, side))
                }
                } else {
                    let t = (r - down) as f32 / YOKE as f32;
                    let p0 = ring(hole, around(j, side));
                    let s = p0.x / side_x[(p0.x < 0.0) as usize];
                    let out = |j: usize| { let q = ring(hole, around(j, side)); (q.x / side_x[(q.x < 0.0) as usize]).abs() };
                    let s_open = out(SEAM);
                    let shoulder = !(SEAM + 1..WIDE - SEAM).contains(&j);
                    let sx = if j * 2 < WIDE { 1.0 } else if j * 2 > WIDE { -1.0 } else { 0.0 };
                    let (x1, y1, z1, curl) = if shoulder {
                        let k = ((s.abs() - s_open) / (1.0 - s_open)).clamp(0.0, 1.0);
                        let x = sx * mix(open, edge, k);
                        let (y, z) = ridge(x);
                        (x, y, Some(z), 1.0)
                    } else {
                        let k = s / s_open;
                        let x = k * open;
                        let (y, z) = ridge(open * if k < 0.0 { -1.0 } else { 1.0 });
                        let deep = if side == 0 { front_low } else { back_low };
                        let bow = if c.neck == Neck::V && side == 0 { 1.0 - k.abs() } else { (1.0 - k.abs().powf(2.2)).max(0.0).powf(1.0 / 2.2) };
                        let near = smooth(0.75, 1.0, k.abs());
                        (x, y - deep * bow, (near > 0.0).then_some(z), mix(0.35, 1.0, near))
                    };
                    let x = mix(p0.x, x1, t) - sx * 0.014 * (t * PI).sin() * s.abs().powi(6);
                    let y = mix(hole, y1, mix(t, (t * FRAC_PI_2).sin(), curl));
                    let way = [1.0, -1.0][side];
                    let field = |x: f32, y: f32| if side == 0 { front.at(x, y) } else { -back.at(x, y) };
                    let mut z = field(x, y);
                    if let Some(z1) = z1 {
                        z = mix(z, z1, smooth(0.6, 1.0, t) * if shoulder { 1.0 } else { smooth(0.75, 1.0, (s / s_open).abs()) });
                    }
                    // It starts where the trunk's part ends.
                    let gap = p0.z - field(p0.x, hole);
                    z += gap * (1.0 - smooth(0.0, 0.75, t));
                    Vec3::new(x, y, z) + Vec3::new(0.0, 0.3, way).normalize() * mix(room.body.min(0.012), 0.003, t) * t
                };
                let on = if r <= down { bare.at((top - at.y) / STEP, around(j, side)) } else { at };
                let i = g.place_on(at, on, if dress && at.y < hips { Part::Skirt } else { Part::Trunk });
                if let Some(s) = skirt.as_ref().filter(|_| r <= down) {
                    g.pleats.push((i, s.pleat(at, body.frames[(((top - at.y) / STEP) as usize).min(body.frames.len() - 1)].0, j)));
                }
                row.push(i);
            }
            panels[side].push(row);
        }
    }
    if split > 0 {
        let [front, back] = &mut panels;
        g.slit(front, back, split);
    }
    // Round the opening a narrow band, or a high one standing on the neck.
    let rows = panels[0].len();
    let (band, bands) = if c.neck == Neck::High { (0.05, 3) } else { (0.014, 1) };
    let axis = |y: f32| f.joint("Neck").lerp(f.joint("Head"), (y - neck.y) / (f.joint("Head").y - neck.y));
    let mut collar: [Vec<Vec<usize>>; 2] = [vec![], vec![]];
    let mut last: Option<[Vec<usize>; 2]> = None;
    for b in 0..=bands {
        let mut both: [Vec<usize>; 2] = [vec![], vec![]];
        for side in 0..2 {
            for j in SEAM..=WIDE - SEAM {
                if b == 0 {
                    both[side].push(panels[side][rows - 1][j]);
                    continue;
                }
                if side == 1 && (j == SEAM || j == WIDE - SEAM) {
                    let k = if j == SEAM { 0 } else { WIDE - 2 * SEAM };
                    let same = both[0][k];
                    both[1].push(same);
                    continue;
                }
                let before = g.at[last.as_ref().unwrap()[side][j - SEAM]];
                let on = g.at[panels[side][rows - 2][j]];
                let root = g.at[panels[side][rows - 1][j]];
                let k = b as f32 / bands as f32;
                // On from the panel, turning up along the neck.
                let way = (root - on).normalize_or(Vec3::Y);
                let way = if c.neck == Neck::High {
                    let c = axis(before.y);
                    let out = (before - c).with_y(0.0);
                    ((c + out.normalize_or_zero() * (throat + 0.006) - before).with_y(0.0) * 0.6 + Vec3::Y * 0.02).normalize().lerp(Vec3::Y, k * 0.5)
                } else {
                    way
                };
                both[side].push(g.place(before + way.normalize_or(Vec3::Y) * band / bands as f32, Part::Trunk));
            }
        }
        (0..2).for_each(|s| collar[s].push(both[s].clone()));
        last = Some(both);
    }

    // Open, what was before the middle goes to the sides, and there are two places in it.
    let half = WIDE / 2;
    let mut right: Vec<usize> = (panels[0].iter().map(|r| r[half])).chain(collar[0][1..].iter().map(|r| r[half - SEAM])).collect();
    if c.open {
        let all: Vec<Vec<usize>> = panels[0].iter().map(|r| r[SEAM..=WIDE - SEAM].to_vec()).chain(collar[0][1..].iter().cloned()).collect();
        for (r, row) in all.iter().enumerate() {
            let was: Vec<(Vec3, Vec3)> = row.iter().map(|p| (g.at[*p], g.on[*p])).collect();
            let end = was.len() - 1;
            let away = mix(0.46, 0.36, (r as f32 / rows as f32).min(1.0));
            let to = |j: usize, from: usize| {
                let x = from as f32 + (j as f32 - from as f32) * (1.0 - away);
                let (a, b) = (was[x as usize], was[(x as usize + 1).min(end)]);
                (a.0.lerp(b.0, x.fract()), a.1.lerp(b.1, x.fract()))
            };
            for (j, p) in row.iter().enumerate() {
                (g.at[*p], g.on[*p]) = to(j, if j <= end / 2 { 0 } else { end });
            }
            let (at, on) = to(end / 2, end);
            right[r] = g.place_on(at, on, Part::Trunk);
        }
    }

    // Sleeves, round each arm from its armhole.
    let mut sleeves = vec![];
    if c.sleeve > -0.98 {
        for (side, name) in [(1.0f32, "Left"), (-1.0, "Right")] {
            let [a, b, w] = ["Arm", "ForeArm", "Hand"].map(|n| f.joint(&format!("{name}{n}")));
            let (one, two) = ((b - a).normalize(), (w - b).normalize());
            let (upper, whole) = (a.distance(b), a.distance(b) + b.distance(w));
            const BEFORE: f32 = 0.06;
            let n = ((whole + BEFORE + 0.05) / STEP) as usize;
            let frames: Vec<(Vec3, Vec3, Vec3)> = (0..n)
                .map(|i| {
                    let s = i as f32 * STEP - BEFORE;
                    let k = smooth(upper - 0.06, upper + 0.06, s);
                    let way = one.lerp(two, k).normalize();
                    let at = if s < upper { a + one * s } else { b + two * (s - upper) };
                    let down = (Vec3::NEG_Y - way * Vec3::NEG_Y.dot(way)).normalize();
                    // From below by the front: a quarter round is forward.
                    let ahead = way.cross(down).normalize();
                    (at, down, if ahead.z < 0.0 { -ahead } else { ahead })
                })
                .collect();
            let along = |p: Vec3| {
                let (s, t) = ((p - a).dot(one), (p - b).dot(two));
                let s = if s < upper - 0.02 || t < 0.0 { s.min(upper) } else { upper + t };
                (s + BEFORE) / STEP
            };
            let arm = f.points.iter().filter(|p| p.arm > 0.5 && p.at.x * side > 0.0);
            let arm = Slices::new(frames, arm.map(|p| (along(p.at), p.at)));
            // It lies on the arm, and its room hangs under it.
            let hangs = |k: usize| mix(0.25, 1.35, (1.0 + (k as f32 / ROUND as f32 * TAU).cos()) / 2.0);
            let mut tube = arm.draped(|_, k| mix(TIGHT.limb, room.limb, hangs(k)), |_| room.limb_fall);
            // Towards the wrist it comes in.
            for (i, r) in tube.reach.iter_mut().enumerate() {
                let s = i as f32 * STEP - BEFORE;
                let most = mix(0.09, 0.012 + room.limb * 0.35, smooth(upper - 0.05, whole, s));
                (0..ROUND).for_each(|k| r[k] = r[k].min(arm.reach[i.min(arm.reach.len() - 1)][k] + most));
            }
            let long = mix(0.03, whole - 0.012, (c.sleeve + 1.0) / 2.0);
            let j = if side > 0.0 { 0 } else { WIDE };
            let mut hole: Vec<usize> = (down..=down + YOKE).map(|r| panels[0][r][j]).collect();
            hole.extend((down + 1..down + YOKE).rev().map(|r| panels[1][r][j]));
            let m = hole.len();
            let from: Vec<(f32, f32, f32)> = (hole.iter())
                .enumerate()
                .map(|(i, p)| {
                    let s = along(g.at[*p]).max(0.0);
                    let (c, x, y) = tube.frames[(s as usize).min(n - 1)];
                    let q = Vec2::new((g.at[*p] - c).dot(x), (g.at[*p] - c).dot(y));
                    let even = i as f32 / m as f32 * TAU;
                    let mut angle = q.y.atan2(q.x);
                    angle += ((even - angle) / TAU).round() * TAU;
                    (s, angle, q.length())
                })
                .collect();
            let end = (long + BEFORE) / STEP;
            let count = ((long + 0.03) / 0.034).round().max(2.0) as usize;
            let mut rings: Vec<Vec<usize>> = vec![hole];
            for k in 1..=count {
                let t = k as f32 / count as f32;
                let ring = (0..m)
                    .map(|i| {
                        let (s0, a0, r0) = from[i];
                        let s = mix(s0, end, t);
                        let even = i as f32 / m as f32 * TAU;
                        let turn = smooth(0.0, 9.0, (s - s0).min(9.0));
                        let angle = mix(a0, even, turn);
                        let to = tube.at(s, angle);
                        let (c, x, y) = tube.frames[(s as usize).min(n - 1)];
                        let along = if (s as usize) < n - 1 { tube.frames[s as usize + 1].0 - c } else { Vec3::ZERO };
                        let start = c + along * s.fract() + (x * angle.cos() + y * angle.sin()) * r0;
                        g.place_on(start.lerp(to, smooth(0.0, 8.0, s - s0)), arm.at(s, angle), Part::Arm(side))
                    })
                    .collect();
                rings.push(ring);
            }
            sleeves.push((side, rings));
        }
    }

    // The neck turns more than what lies round it: there the cloth keeps a little further off.
    for side in 0..2 {
        // Collar bones and shoulder blades stand out between the cloth's corners.
        panels[side][down + 2..].iter().flatten().for_each(|p| g.off[*p] = 0.005);
        for (k, r) in panels[side][rows - 3..].iter().enumerate() {
            r[SEAM - 1..=WIDE - SEAM + 1].iter().for_each(|p| g.off[*p] = 0.006 + 0.0005 * k as f32);
        }
        collar[side].iter().flatten().for_each(|p| g.off[*p] = 0.007);
    }
    if c.open {
        right[rows - 3..].iter().for_each(|p| g.off[*p] = 0.007);
    }

    // From the middle of the front over the left shoulder, round the back.
    let round = (SEAM..=half).rev().map(|j| (0, j)).chain((SEAM + 1..WIDE - SEAM).map(|j| (1, j))).chain((half..=WIDE - SEAM).rev().map(|j| (0, j)));
    g.open = round.map(|(side, j)| collar[side].iter().rev().map(|r| r[j - SEAM]).chain(panels[side][rows - 12..rows - 1].iter().rev().map(|r| r[j])).collect()).collect();
    // The last is on the other side of what is open.
    *g.open.last_mut().unwrap() = right[rows - 12..].iter().rev().copied().collect();
    let ahead = panels[0].iter().map(|r| (0, r)).chain(collar[0][1..].iter().map(|r| (SEAM, r)));
    g.front = ahead.zip(&right).map(|((from, r), right)| [(half - 6..=half).rev().map(|j| r[j - from]).collect(), std::iter::once(*right).chain((half + 1..=half + 6).map(|j| r[j - from])).collect()]).collect();
    if let Some(s) = &skirt {
        // Buttons or a zip end at the waist.
        let first = g.front.iter().position(|l| g.at[l[0][0]].y > s.waist + 0.01).unwrap_or(0);
        g.front.drain(..first);
    }
    g.ends = sleeves.iter().map(|(_, rings)| rings.iter().rev().cloned().collect()).collect();

    let rows_of = rows - 1;
    // On the picture, in metres: front, back, then sleeves and the opening's band over them.
    if c.open {
        g.sheet(&panels[0].iter().zip(&right).map(|(r, right)| r[half + 1..].iter().rev().chain([right]).copied().collect()).collect::<Vec<_>>(), Vec2::new(0.28, 0.02), false, None);
        g.sheet(&panels[0].iter().map(|r| r[..=half].iter().rev().copied().collect()).collect::<Vec<_>>(), Vec2::new(0.72, 0.02), false, None);
    } else {
        g.sheet(&panels[0].iter().map(|r| r.iter().rev().copied().collect()).collect::<Vec<_>>(), Vec2::new(0.5, 0.02), false, None);
    }
    g.sheet(&panels[1], Vec2::new(1.5, 0.02), false, None);
    for side in 0..2 {
        let rows: Vec<Vec<usize>> = collar[side].iter().map(|r| if side == 0 { r.iter().rev().copied().collect() } else { r.clone() }).collect();
        if side == 0 && c.open {
            let at = half - SEAM;
            g.sheet(&rows.iter().zip(&right[rows_of..]).map(|(r, right)| r[..at].iter().chain([right]).copied().collect()).collect::<Vec<_>>(), Vec2::new(0.28, 0.95), false, None);
            g.sheet(&rows.iter().map(|r| r[at..].to_vec()).collect::<Vec<_>>(), Vec2::new(0.72, 0.95), false, None);
            continue;
        }
        g.sheet(&rows, Vec2::new([0.5, 1.5][side], 0.95), false, None);
    }
    for (side, rings) in sleeves {
        // Opened under the arm, the cuff down.
        let rows: Vec<Vec<usize>> = rings.iter().rev().map(|r| r.iter().chain(&r[..1]).copied().collect()).collect();
        g.sheet(&rows, Vec2::new(if side > 0.0 { 0.5 } else { 1.5 }, SLEEVES), side < 0.0, None);
    }
    g
}

/// Columns round a boot, from its outside over the toe.
const BOOT: usize = 48;
/// Ways round a slice of a foot, and from one slice to the next.
const FOOT_WAYS: usize = 72;
const FINE: f32 = 0.004;
/// Where a boot's soles are on its picture, over its uppers: the painter makes them rubber.
pub(crate) const SOLES: f32 = 0.7;

/// A foot by height, as how far it reaches every way round (in x and z): what is lower takes in
/// all above it to the ankle, as a boot's last does.
struct Last {
    floor: f32,
    reach: Vec<[f32; FOOT_WAYS]>,
}

impl Last {
    fn ways() -> [Vec2; FOOT_WAYS] {
        std::array::from_fn(|k| Vec2::from_angle(k as f32 / FOOT_WAYS as f32 * TAU))
    }

    fn middle(h: &[f32; FOOT_WAYS]) -> Vec2 {
        let q = FOOT_WAYS / 4;
        Vec2::new(h[0] - h[2 * q], h[q] - h[3 * q]) / 2.0
    }

    /// Round the slice of `h`, from `side` over the front: `BOOT` places evenly along it.
    fn ring(h: &[f32; FOOT_WAYS], side: f32, y: f32) -> Vec<Vec3> {
        let ways = Last::ways();
        let c = Last::middle(h);
        const DENSE: usize = 240;
        let line: Vec<Vec2> = (0..=DENSE)
            .map(|i| {
                let a = i as f32 / DENSE as f32 * TAU;
                let d = Vec2::new(side * a.cos(), a.sin());
                let r = ways.iter().zip(h).filter_map(|(w, h)| { let k = d.dot(*w); (k > 0.08).then(|| (h - c.dot(*w)) / k) }).fold(f32::MAX, f32::min);
                c + d * r.max(0.0)
            })
            .collect();
        let mut along = vec![0.0];
        (1..line.len()).for_each(|i| along.push(along[i - 1] + line[i].distance(line[i - 1])));
        let all = *along.last().unwrap();
        let mut k = 0;
        (0..BOOT)
            .map(|i| {
                let s = all * i as f32 / BOOT as f32;
                while along[k + 1] < s {
                    k += 1;
                }
                let p = line[k].lerp(line[k + 1], (s - along[k]) / (along[k + 1] - along[k]).max(1e-9));
                Vec3::new(p.x, y, p.y)
            })
            .collect()
    }
}

/// Ankle boots with a flat, thick sole, cut round the feet as they are.
#[allow(clippy::needless_range_loop)]
fn boots(c: &Cut, f: &Figure, under: &crate::wear::Under) -> Garment {
    let mut g = Garment { round: f32::MIN, ..Default::default() };
    let room = three(c.fit, [0.002, 0.006, 0.014]);
    let thick = three(c.sole, [0.01, 0.022, 0.042]);
    let welt = three(c.sole, [0.0015, 0.003, 0.007]);
    let ways = Last::ways();
    let mut top_ring = vec![];
    for (n, (side, name)) in [(1.0f32, "Left"), (-1.0, "Right")].into_iter().enumerate() {
        let ankle = f.joint(&format!("{name}Foot")).y;
        let top = ankle + three(c.length, [0.025, 0.085, 0.2]);
        let mine: Vec<Vec3> = f.points[..f.skin].iter().filter(|p| p.at.x * side > 0.0 && p.arm < 0.3 && p.at.y < top + 0.02).map(|p| p.at).collect();
        let floor = mine.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let m = ((top - floor) / FINE) as usize + 2;
        let mut reach = vec![[f32::MIN; FOOT_WAYS]; m];
        for p in &mine {
            let s = (p.y - floor) / FINE;
            for j in [s.floor(), s.ceil()] {
                if j >= 0.0 && (j as usize) < m {
                    reach[j as usize].iter_mut().zip(&ways).for_each(|(r, w)| *r = r.max(p.xz().dot(*w)));
                }
            }
        }
        for j in 1..m {
            if reach[j][0] == f32::MIN {
                reach[j] = reach[j - 1];
            }
        }
        // Below the ankle, round all of the foot above.
        let at_ankle = (((ankle - floor) / FINE) as usize).min(m - 1);
        for j in (0..at_ankle).rev() {
            for k in 0..FOOT_WAYS {
                reach[j][k] = reach[j][k].max(reach[j + 1][k]);
            }
        }
        // A toe rounder or squarer than the foot's, and a box over the toes as high as one.
        let mut base = reach[0];
        let mid = Last::middle(&base);
        let (tip, wide) = (base[FOOT_WAYS / 4], (base[0] + base[FOOT_WAYS / 2]) / 2.0);
        let round = Vec2::new(mid.x, tip - wide * 1.1);
        let corners = [-1.0, 1.0].map(|s| Vec2::new(mid.x + s * wide * 0.97, tip - 0.005));
        for (h, w) in base.iter_mut().zip(&ways).filter(|x| x.1.y > 0.2) {
            *h = if c.toe < 0.0 { mix(*h, h.min(round.dot(*w) + wide * 1.1), -c.toe) } else { mix(*h, corners.iter().map(|c| c.dot(*w)).fold(*h, f32::max), c.toe) };
        }
        const TOE_BOX: f32 = 0.05;
        for (j, r) in reach.iter_mut().enumerate() {
            let t = j as f32 * FINE / TOE_BOX;
            if t >= 1.0 {
                break;
            }
            let fall = 0.03 * (1.0 - (1.0 - t * t).sqrt());
            for k in 0..FOOT_WAYS {
                // What is rounder in front is so all the way up.
                r[k] = if ways[k].y > 0.2 && c.toe < 0.0 { r[k].min(base[k]) } else { r[k] }.max(base[k] - fall);
            }
        }
        // The shaft as a tube going up, not into every hollow of the ankle.
        for j in at_ankle + 1..m {
            for k in 0..FOOT_WAYS {
                reach[j][k] = reach[j][k].max(reach[j - 1][k] - FINE * 0.6);
            }
        }
        for _ in 0..4 {
            let was = reach.clone();
            for j in 0..m {
                let (a, b) = (&was[j.saturating_sub(1)], &was[(j + 1).min(m - 1)]);
                for k in 0..FOOT_WAYS {
                    reach[j][k] = was[j][k] * 0.5 + (a[k] + b[k]) * 0.25;
                }
            }
        }
        reach.iter_mut().flatten().for_each(|r| *r += room);
        let last = Last { floor, reach };

        // The upper: from where the sole comes up to, rows evenly up it.
        let lip = 0.009;
        let from = (lip / FINE) as usize;
        let fine: Vec<Vec<Vec3>> = (from..m).map(|j| Last::ring(&last.reach[j], side, last.floor + j as f32 * FINE)).collect();
        let mut up = vec![0.0f32];
        for j in 1..fine.len() {
            let most = fine[j].iter().zip(&fine[j - 1]).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            up.push(up[j - 1] + most);
        }
        let all = *up.last().unwrap();
        let rows = ((all / 0.011).ceil() as usize).clamp(8, 80);
        let mut k = 0;
        let upper: Vec<Vec<usize>> = (0..=rows)
            .map(|r| {
                let s = all * r as f32 / rows as f32;
                while k + 2 < up.len() && up[k + 1] < s {
                    k += 1;
                }
                let t = ((s - up[k]) / (up[k + 1] - up[k]).max(1e-9)).clamp(0.0, 1.0);
                let ring: Vec<usize> = (0..BOOT).map(|i| g.place(fine[k][i].lerp(fine[k + 1][i], t), Part::Foot(side))).collect();
                ring.iter().chain(&ring[..1]).copied().collect()
            })
            .collect();
        top_ring.extend(upper[rows].iter().copied());
        let x = 0.5 + n as f32;
        g.face(upper.clone(), (rows / 2, 0), Vec3::X * side, Vec2::new(x, 0.03));

        // The sole: out from the upper a little, down and flat underneath.
        let mut out = last.reach[from];
        out.iter_mut().for_each(|r| *r += welt);
        let (high, low) = (last.floor + lip, last.floor - thick);
        let (from_heel, to_toe) = g.at[upper[0][0]..].iter().take(BOOT).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.z), b.max(p.z)));
        // The middle of it at the heel and across the ball of the foot.
        let across = |lo: f32, hi: f32| {
            let of = upper[0][..BOOT].iter().map(|i| g.at[*i]).filter(|p| (lo..hi).contains(&((p.z - from_heel) / (to_toe - from_heel))));
            let (a, b) = of.fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
            (a + b) / 2.0
        };
        let (heel, ball) = (Vec2::new(across(0.08, 0.25), from_heel), Vec2::new(across(0.6, 0.8), from_heel + 0.7 * (to_toe - from_heel)));
        let toe = heel + (ball - heel) * ((to_toe - from_heel) / (ball.y - heel.y));
        g.marks.feet[n] = Shoe { heel, toe, floor: high, under: low };
        let edge = |g: &mut Garment, y: f32| -> Vec<usize> { Last::ring(&out, side, y).into_iter().map(|p| g.place(p, Part::Foot(side))).collect() };
        let sole = g.at.len();
        let seam: Vec<usize> = upper[0][..BOOT].iter().map(|i| g.place(g.at[*i], Part::Foot(side))).collect();
        let rows: Vec<Vec<usize>> = [seam, edge(&mut g, high), edge(&mut g, low + 0.003)].into_iter().map(|r| r.iter().chain(&r[..1]).copied().collect()).collect();
        let first = g.at.len() - 2 * BOOT;
        g.face(rows.clone(), (1, 0), Vec3::X * side, Vec2::new(x, SOLES + 0.02));
        // Underneath, a little in from its edge, to its middle.
        let c = Last::middle(&out);
        let under_edge: Vec<usize> = (first + BOOT..first + 2 * BOOT).map(|i| { let p = g.at[i]; g.place(Vec3::new(p.x + (c.x - p.x) * 0.02, low, p.z + (c.y - p.z) * 0.02), Part::Foot(side)) }).collect();
        let middle = vec![g.place(Vec3::new(c.x, low, c.y), Part::Foot(side)); BOOT];
        let rows: Vec<Vec<usize>> = [under_edge, middle].into_iter().map(|r| r.iter().chain(&r[..1]).copied().collect()).collect();
        g.face(rows, (0, 0), Vec3::NEG_Y, Vec2::new(x, SOLES + 0.12));
        // Only the tops are edges one sees: the soles are closed.
        g.shut.extend(upper[0].iter().copied().chain(sole..g.at.len()));
    }
    let mut top = vec![false; g.at.len()];
    top_ring.iter().for_each(|i| top[*i] = true);
    g.clear(under);
    g.plain = g.tris.len();
    g.flatten();
    // How far from the opening at the top, along the boot.
    let near = g.around();
    let mut far: Vec<f32> = top.iter().map(|t| if *t { 0.0 } else { 1.0 }).collect();
    for _ in 0..80 {
        for i in 0..far.len() {
            for q in &near[i] {
                far[i] = far[i].min(far[*q] + g.at[i].distance(g.at[*q]));
            }
        }
    }
    g.edge = far;
    g.fold();
    g.edge.resize(g.at.len(), 0.0);
    g.hang(f, false);
    g
}

/// The part of a skirt or a dress that hangs from the waist.
struct Skirt {
    waist: f32,
    hem: f32,
    /// How much longer it is behind.
    dip: f32,
    pleats: f32,
    slit: f32,
    /// How far its wide folds stand out at the hem, by how long it is.
    full: f32,
}

/// From one pleat to the next, in columns.
const PLEAT: usize = 4;

impl Skirt {
    fn of(c: &Cut, f: &Figure, waist: f32) -> Skirt {
        let fork = f.points.iter().filter(|p| p.at.x.abs() < 0.008 && p.arm < 0.1).map(|p| p.at.y).fold(f32::MAX, f32::min);
        let (knee, ankle) = (f.joint("LeftLeg").y, f.joint("LeftFoot").y);
        let hem = three(c.length, [fork - 0.09, knee - 0.01, ankle + 0.015]);
        // As much longer on one side as it is shorter on the other, and between the shortest and
        // the longest it may be.
        let dip = c.dip * 0.14;
        let hem = hem.min(fork - 0.09 - dip.abs()).max(ankle + 0.015 + dip.abs());
        Skirt { waist, hem, dip, pleats: (c.pleats + 1.0) / 2.0, slit: (c.slit + 1.0) / 2.0, full: 0.13 * c.leg.max(0.0) * (c.folds + 1.0).min(1.0) }
    }

    /// Let it out from the hips, or as it is fuller from the waist, down to the hem.
    fn flare(&self, c: &Cut, f: &Figure, body: &mut Slices, top: f32) {
        let from = mix(f.joint("Hips").y - 0.05, self.waist - 0.01, c.leg.max(0.0));
        let wider = three(c.leg, [-0.3, 0.1, 0.5]) * STEP;
        for i in 1..body.reach.len() {
            if top - i as f32 * STEP < from {
                for k in 0..ROUND {
                    body.reach[i][k] = body.reach[i][k].max(body.reach[i - 1][k] + wider);
                }
            }
        }
        body.even(4);
    }

    /// How high its hem is that way round.
    fn hem_at(&self, angle: f32) -> f32 {
        self.hem + self.dip * angle.cos()
    }

    /// How far a place in column `j` stands out: in pleats, and where it is full in wide folds.
    fn pleat(&self, p: Vec3, mid: Vec3, j: usize) -> Vec3 {
        let down = ((self.waist - p.y) / (self.waist - self.hem).max(0.05)).clamp(0.0, 1.0);
        let wave = |every: f32, x: f32| (x / every * TAU).cos();
        let deep = self.pleats * mix(0.006, 0.03, down) * smooth(0.0, 0.06, self.waist - p.y) * (wave(PLEAT as f32, j as f32) + 1.0);
        // Not all as wide.
        let x = j as f32 + 0.9 * (j as f32 / WIDE as f32 * TAU).sin();
        let broad = self.full * down * down * (self.waist - self.hem) * wave(8.0, x) * (1.0 - self.pleats);
        (p - mid).with_y(0.0).normalize_or_zero() * (deep + broad)
    }

    /// Up to which of its rows it is open on the left, for how high each is.
    fn slit_rows(&self, f: &Figure, high: impl Fn(usize) -> f32, rows: usize) -> usize {
        let top = mix(self.hem, f.joint("Hips").y - 0.09, self.slit);
        if self.slit < 0.02 { 0 } else { (0..rows).take_while(|r| high(*r) < top).count() }
    }
}

impl Garment {
    /// Open the left side of two panels that meet there (in column 0) for `rows` rows up.
    fn slit(&mut self, front: &[Vec<usize>], back: &mut [Vec<usize>], rows: usize) {
        for r in 0..rows {
            let one = front[r][0];
            let two = self.place_on(self.at[one], self.on[one], self.part[one]);
            // A little apart, more the lower.
            let far = 0.022 * (1.0 - r as f32 / rows as f32) + 0.002;
            let toward = |g: &Garment, q: usize, from: usize| (g.at[q] - g.at[from]).normalize_or_zero() * far;
            let (a, b) = (toward(self, front[r][1], one), toward(self, back[r][1], one));
            self.at[one] += a;
            self.at[two] += b;
            let out: Vec<Vec3> = self.pleats.iter().filter(|p| p.0 == one).map(|p| p.1).collect();
            self.pleats.extend(out.into_iter().map(|d| (two, d)));
            back[r][0] = two;
        }
    }
}

/// A skirt: one ring over another from the hem to the waist, in a front and a back panel.
#[allow(clippy::needless_range_loop)]
fn skirt(c: &Cut, f: &Figure, room: Room) -> Garment {
    let hips = f.joint("Hips").y;
    let mut g = Garment { round: hips - 0.06, ..Default::default() };
    let waist = mix(hips, f.joint("Spine").y, three(c.rise, [0.2, 0.62, 1.2]));
    let s = Skirt::of(c, f, waist);
    let on = |p: &&Point| p.arm < 0.3 && p.foot < 0.5;
    let top = waist + 0.02;
    let n = ((top - s.hem + s.dip.abs()) / STEP) as usize + 4;
    let mids: Vec<f32> = (0..n)
        .map(|i| {
            let y = top - i as f32 * STEP;
            let (a, b) = f.points.iter().filter(on).filter(|p| (p.at.y - y).abs() < 0.01).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.at.z), b.max(p.at.z)));
            if a > b { 0.0 } else { (a + b) / 2.0 }
        })
        .collect();
    // Round both legs its middle doesn't go to and fro with them.
    let mid = |i: usize| { let near = 5 + (24.0 * smooth(hips + 0.1, hips - 0.15, top - i as f32 * STEP)) as usize; let of = &mids[i.saturating_sub(near)..(i + near + 1).min(n)]; of.iter().sum::<f32>() / of.len() as f32 };
    let frames = (0..n).map(|i| (Vec3::new(0.0, top - i as f32 * STEP, mid(i)), Vec3::Z, Vec3::X)).collect();
    let bare = Slices::new(frames, f.points.iter().filter(on).map(|p| ((top - p.at.y) / STEP, p.at)));
    // Held at the waist, with its room below that. A pencil's comes in with the legs.
    let least = if c.tucked { 0.009 } else { 0.004 };
    let fall = mix(room.fall, room.fall.max(0.3), (-c.leg).max(0.0));
    let mut body = bare.draped(|i, _| mix(least, (room.body * 0.8).max(if c.tucked { least } else { 0.0 }), smooth(3.0, 16.0, i as f32)), |_| fall);
    s.flare(c, f, &mut body, top);

    let rows = ((waist - s.hem) / 0.034).round().max(6.0) as usize;
    let mut panels: [Vec<Vec<usize>>; 2] = [vec![], vec![]];
    for r in 0..=rows {
        for side in 0..2 {
            let row = (0..=WIDE).map(|j| {
                if side == 1 && (j == 0 || j == WIDE) {
                    return panels[0][r][j];
                }
                let angle = FRAC_PI_2 + [-1.0, 1.0][side] * PI * j as f32 / WIDE as f32;
                let y = mix(s.hem_at(angle), waist, r as f32 / rows as f32);
                let at = (top - y) / STEP;
                let p = body.at(at, angle);
                let i = g.place_on(p, bare.at(at, angle), if y > hips { Part::Trunk } else { Part::Skirt });
                g.pleats.push((i, s.pleat(p, body.frames[(at as usize).min(n - 1)].0, j)));
                i
            }).collect();
            panels[side].push(row);
        }
    }
    let open = s.slit_rows(f, |r| mix(s.hem, waist, r as f32 / rows as f32), rows - 2);
    let [front, back] = &mut panels;
    g.slit(front, back, open);
    g.waist = (rows - 3..=rows).rev().map(|r| front[r].iter().chain(back[r][1..WIDE].iter().rev()).copied().collect()).collect();
    g.sheet(&front.iter().map(|r| r.iter().rev().copied().collect()).collect::<Vec<_>>(), Vec2::new(0.5, 0.02), false, None);
    g.sheet(back, Vec2::new(1.5, 0.02), false, None);
    // How far from its sides, along it.
    for (k, panel) in [&panels[0], &panels[1]].into_iter().enumerate() {
        for (r, row) in panel.iter().enumerate() {
            let mut along = [0.0f32; WIDE + 1];
            (1..=WIDE).for_each(|j| along[j] = along[j - 1] + g.at[row[j]].distance(g.at[row[j - 1]]));
            for j in 0..=WIDE {
                let c = if k == 0 { WIDE - j } else { j };
                g.across[(k * (rows + 1) + r) * (WIDE + 1) + c] = along[j].min(along[WIDE] - along[j]);
            }
        }
    }
    g
}

/// Columns round half a leg: from the outer seam over the front to the inner one.
const HALF: usize = 12;

#[allow(clippy::needless_range_loop)]
fn trousers(c: &Cut, f: &Figure, room: Room) -> Garment {
    let mut g = Garment::default();
    let (hips, spine) = (f.joint("Hips").y, f.joint("Spine").y);
    let waist = mix(hips, spine, three(c.rise, [0.2, 0.62, 1.2]));
    let fork = f.points.iter().filter(|p| p.at.x.abs() < 0.008 && p.arm < 0.1).map(|p| p.at.y).fold(f32::MAX, f32::min);
    let on = |p: &&Point| p.arm < 0.3 && p.foot < 0.5;
    let drop = fork - room.deep.max(0.004);

    // Round the hips.
    let top = waist + 0.02;
    let n = ((top - fork) / STEP) as usize + 8;
    let mids: Vec<f32> = (0..n)
        .map(|i| {
            let y = top - i as f32 * STEP;
            let (a, b) = f.points.iter().filter(on).filter(|p| (p.at.y - y).abs() < 0.01).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.at.z), b.max(p.at.z)));
            (a + b) / 2.0
        })
        .collect();
    let mid = |i: usize| { let of = &mids[i.saturating_sub(5)..(i + 6).min(n)]; of.iter().sum::<f32>() / of.len() as f32 };
    let frames = (0..n).map(|i| (Vec3::new(0.0, top - i as f32 * STEP, mid(i)), Vec3::Z, Vec3::X)).collect();
    let hip = Slices::new(frames, f.points.iter().filter(on).map(|p| ((top - p.at.y) / STEP, p.at)));
    // Held at the waist, with its room below that.
    let bare_hip = hip.clone();
    let hip = hip.draped(|i, _| mix(if c.tucked { 0.009 } else { 0.004 }, (room.body * 0.8).max(if c.tucked { 0.009 } else { 0.0 }), smooth(3.0, 16.0, i as f32)), |_| room.fall.max(0.3));
    let rests = (c.drape + 1.0) / 2.0;
    let mut hip = hip;
    if rests > 0.0 {
        hip.rest(&bare_hip, rests, room.body * 0.8, room.fall.max(0.3));
    }

    let ankle = f.joint("LeftFoot").y;
    // The same hem and rows whatever the fit, so one fit can be made into another.
    let hem = mix(fork - 0.13, ankle - 0.012, (c.length + 1.0) / 2.0);
    let up = ((waist - fork) / 0.03).round().max(4.0) as usize;
    let long = ((fork - hem) / 0.034).round().max(3.0) as usize;
    let mut legs = vec![];
    let mut fork_at = None;
    let mut upper: Vec<[usize; 2]> = vec![];
    for (side, name) in [(1.0f32, "Left"), (-1.0, "Right")] {
        let head = drop + 0.05;
        let m = ((head - ankle.min(hem) + 0.04) / STEP) as usize + 2;
        let mut ends = vec![(Vec2::MAX, Vec2::MIN); m];
        for p in f.points.iter().filter(on).filter(|p| p.at.x * side > 0.0) {
            let s = (head - p.at.y) / STEP;
            if s >= 0.0 && (s as usize) < m {
                let e = &mut ends[s as usize];
                *e = (e.0.min(p.at.xz()), e.1.max(p.at.xz()));
            }
        }
        for i in 1..m {
            if ends[i].0.x > ends[i].1.x {
                ends[i] = ends[i - 1];
            }
        }
        let mid = |i: usize| { let of = &ends[i.saturating_sub(5)..(i + 6).min(m)]; of.iter().map(|e| (e.0 + e.1) / 2.0).sum::<Vec2>() / of.len() as f32 };
        let frames = (0..m).map(|i| { let c = mid(i); (Vec3::new(c.x, head - i as f32 * STEP, c.y), Vec3::Z, Vec3::X * side) }).collect();
        let leg = Slices::new(frames, f.points.iter().filter(on).filter(|p| p.at.x * side > 0.0).map(|p| ((head - p.at.y) / STEP, p.at)));
        let bare = leg.clone();
        let mut leg = leg.draped(|_, _| room.limb * 0.8, |_| room.limb_fall.max(0.05) * 1.2);
        if rests > 0.0 {
            leg.rest(&bare, rests, room.limb * 0.8, room.limb_fall.max(0.05) * 1.2);
        }
        // From the thigh straight to the hem, as wide as that is cut.
        let knee = f.joint(&format!("{name}Leg")).y;
        let loose = (room.limb - TIGHT.limb) / (REGULAR.limb - TIGHT.limb);
        let bottom = three(c.leg, [0.052, 0.074, 0.118]) * mix(0.56, 1.0, loose.min(1.0)) + (loose - 1.0).max(0.0) * 0.012;
        let bottom = bottom * mix(1.0, 0.88, rests * (1.0 - c.leg.max(0.0)));
        let thigh = leg.reach[8.min(m - 1)].iter().sum::<f32>() / ROUND as f32;
        let wide = |y: f32| {
            let k = ((drop - 0.05 - y) / (drop - 0.05 - ankle)).clamp(0.0, 1.0);
            let bend = ((knee + 0.02 - y) / (knee + 0.02 - ankle)).clamp(0.0, 1.0);
            if c.leg > 0.0 { mix(mix(thigh, bottom, k), mix(thigh * 0.9, bottom, bend), c.leg) } else { mix(thigh, bottom, k) }
        };
        let most = leg.reach.clone();
        for (i, r) in leg.reach.iter_mut().enumerate() {
            let want = wide(head - i as f32 * STEP);
            for k in 0..ROUND {
                r[k] = if i > 12 { mix(most[i][k], want, if room.limb <= TIGHT.limb { 0.0 } else { 0.25 }).max(want.min(most[i][k].max(want))) } else { most[i][k] };
            }
        }
        // But off the leg.
        leg.even(4);

        let ring = |y: f32, i: usize| {
            let angle = FRAC_PI_2 - PI * i as f32 / HALF as f32;
            let mut p = leg.at((head - y) / STEP, angle);
            // The legs don't go through each other.
            let gap = 0.002 + 0.012 * smooth(drop, drop - 0.15, y);
            if p.x * side < gap {
                p.x = gap * side;
            }
            p
        };
        let mut rows: Vec<Vec<usize>> = vec![];
        for r in 0..=long {
            let y = mix(hem, drop, r as f32 / long as f32);
            rows.push((0..2 * HALF).map(|i| {
                if r == long && i == HALF {
                    if let Some(p) = fork_at {
                        return p;
                    }
                    let a = leg.at((head - y) / STEP, -FRAC_PI_2);
                    let p = g.place(Vec3::new(0.0, y, a.z), Part::Trunk);
                    fork_at = Some(p);
                    return p;
                }
                let mut p = ring(y, i);
                if r == long {
                    // Up from the fork to the sides.
                    let out = (i as f32 - HALF as f32).abs() / HALF as f32;
                    p.y += 0.03 * smooth(0.1, 0.8, out);
                }
                g.place_on(p, bare.at((head - p.y) / STEP, FRAC_PI_2 - PI * i as f32 / HALF as f32), Part::Leg(side))
            }).collect());
        }
        // From there to the waist: the front's half and the back's, meeting the other leg's.
        let mut over: [Vec<Vec<usize>>; 2] = [vec![rows[long][..=HALF].to_vec()], vec![rows[long][HALF..].iter().chain(&rows[long][..1]).copied().collect()]];
        for r in 1..=up {
            let t = r as f32 / up as f32;
            let mut outer = None;
            for half in 0..2 {
                let row = (0..=HALF)
                    .map(|i| {
                        // From the outer seam in front; from the middle behind.
                        let (angle, middle, seam) = if half == 0 { (FRAC_PI_2 * (1.0 - i as f32 / HALF as f32), i == HALF, i == 0) } else { (PI - FRAC_PI_2 * i as f32 / HALF as f32, i == 0, i == HALF) };
                        if middle && side < 0.0 {
                            return upper[r - 1][half];
                        }
                        if seam && half == 1 {
                            return outer.unwrap();
                        }
                        let inner = if half == 0 { i } else { HALF - i } as f32 / HALF as f32;
                        let start = drop + 0.03 * smooth(0.1, 0.8, 1.0 - inner);
                        let y = mix(start, waist, t);
                        let mut p = hip.at((top - y) / STEP, angle);
                        p.x *= side;
                        if middle {
                            p.x = 0.0;
                        }
                        let mut on = bare_hip.at((top - y) / STEP, angle);
                        on.x = if middle { 0.0 } else { on.x * side };
                        let i = g.place_on(p, on, if middle { Part::Trunk } else { Part::Leg(side) });
                        if seam {
                            outer = Some(i);
                        }
                        i
                    })
                    .collect::<Vec<_>>();
                over[half].push(row);
            }
            if side > 0.0 {
                let (a, b) = (over[0][r][HALF], over[1][r][0]);
                upper.push([a, b]);
            }
        }
        legs.push((side, rows, over));
    }
    g.ends = legs.iter().map(|(_, rows, _)| rows.clone()).collect();
    // Round the waist: the left leg's front, the right's, and so on behind.
    g.waist = (1..=up).rev().take(4).map(|r| {
        let [(_, _, left), (_, _, right)] = &legs[..] else { unreachable!() };
        let mut ring = left[0][r].clone();
        ring.extend(right[0][r][..HALF].iter().rev());
        ring.extend(right[1][r][..HALF].iter().rev());
        ring.extend(&left[1][r][1..HALF]);
        ring
    }).collect();
    for (side, rows, over) in legs {
        for half in 0..2 {
            let mut all: Vec<Vec<usize>> = rows[..rows.len() - 1].iter().map(|r| if half == 0 { r[..=HALF].to_vec() } else { r[HALF..].iter().chain(&r[..1]).copied().collect() }).collect();
            all.extend(over[half].iter().cloned());
            // Left to right as seen from its own side.
            if side > 0.0 {
                all.iter_mut().for_each(|r| r.reverse());
            }
            let x = match (half, side > 0.0) { (0, false) => 0.25, (0, true) => 0.75, (1, true) => 1.25, _ => 1.75 };
            g.sheet(&all, Vec2::new(x, 0.02), false, Some((half == 0) != (side > 0.0)));
        }
    }
    g
}

/// The side of the picture a garment is laid out on, in metres.
pub(crate) const PICTURE: f32 = 2.0;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Men: an average one, one as strong as they come, and a heavy one.
    fn men() -> [Settings; 3] {
        let man = Settings::default().with("masculine", 1.0);
        let strong = ["muscle", "proportions", "arms", "deltoids", "chest_muscle", "lats"].iter().fold(man, |s, id| s.with(id, 1.0));
        [man, strong, man.with("weight", 0.95).with("belly", 1.0)]
    }
    use crate::{Clips, Human, Settings, Wear};

    /// Less than this through cloth can't be seen.
    const SEEN: f32 = 0.0005;

    /// The clips clothes are checked in.
    pub(crate) const MOVES: [&str; 6] = ["Crouch", "Sit down", "Sitting", "Jog", "Sprint", "Reach up"];

    /// What comes through clothes as they move, a line for each clip: how many of the corners of
    /// what is drawn under them are to be seen over them in any frame, and by how much
    /// the worst of them.
    pub(crate) fn through(settings: Settings, wear: &str, clips: &Clips) -> Vec<(String, usize, f32, Vec3)> {
        let wear: Wear = serde_json::from_str(wear).unwrap();
        let mut h = Human::new(settings);
        h.dress(&wear);
        let rest = h.pose(None);
        let prims = &h.model.meshes[0].prims;
        let mut first = vec![0];
        prims.iter().for_each(|p| first.push(first.last().unwrap() + p.positions.len()));
        let slots: Vec<&str> = h.slots().collect();
        let into = h.worn.iter().find(|p| p.slot() == "bottom").and_then(|p| p.cut).is_some_and(|c| c.boots);
        let body = Body::get();
        let skin = &body.parts[0];
        let lo = *body.indices[skin.start..skin.start + skin.len].iter().min().unwrap() as usize;
        // Each corner under a piece, with the triangles of it that were near.
        let mut watch: Vec<(usize, Vec<[usize; 3]>)> = vec![];
        let mut edge = vec![f32::MAX; rest.pos.len()];
        let mut cloth: Vec<[usize; 3]> = vec![];
        for (i, piece) in h.worn.iter().enumerate().filter(|x| x.1.sewn.is_some()) {
            let g = piece.sewn.as_ref().unwrap();
            let own = first[1 + i];
            g.verts.iter().enumerate().for_each(|(v, p)| edge[own + v] = g.edge[p.0]);
            let tris: Vec<([usize; 3], f32)> = g.tris[..g.plain].iter().map(|t| (t.map(|v| own + v as usize), t.iter().filter(|v| matches!(g.part[g.verts[**v as usize].0], Part::Arm(_))).count() as f32 / 3.0)).collect();
            cloth.extend(prims[1 + i].indices.as_chunks::<3>().0.iter().map(|t| t.map(|v| own + v as usize)));
            let mut low = vec![0];
            low.extend(slots.iter().enumerate().filter(|x| match (piece.slot(), *x.1) {
                ("outer", "top" | "bottom") => true,
                ("bottom", "top") => h.tucked(),
                ("top", "bottom") => !h.tucked(),
                // Trousers in boots, or boots under trousers.
                ("shoes", "bottom") => into,
                ("bottom", "shoes") => !into,
                _ => false,
            }).map(|x| 1 + x.0));
            for q in low {
                let of: std::collections::BTreeSet<u32> = prims[q].indices.iter().copied().collect();
                for v in of {
                    let p = rest.pos[first[q] + v as usize];
                    // Arms are in sleeves and the rest in the shirt: what is under one can be
                    // outside the other and not be seen.
                    let arm = if q == 0 { parts()[body.verts[lo + v as usize] as usize][0] } else { held_by(&prims[q].joints.as_ref().unwrap()[v as usize], prims[q].weights.as_ref().unwrap()[v as usize])[0] };
                    let near: Vec<[usize; 3]> = tris.iter().filter(|t| if arm > 0.8 { t.1 > 0.5 } else if arm < 0.2 { t.1 < 0.5 } else { true }).map(|t| t.0).filter(|t| t.iter().any(|c| rest.pos[*c].distance_squared(p) < 0.01)).collect();
                    if out(&rest.pos, &rest.nrm, &edge, &near, p).is_some_and(|d| d < 0.0) {
                        watch.push((first[q] + v as usize, near));
                    }
                }
            }
        }
        // What can be seen past an edge as it stands may be seen.
        let now: Vec<[Vec3; 3]> = cloth.iter().map(|t| t.map(|v| rest.pos[v])).collect();
        watch.retain(|(v, _)| !bared(&now, rest.pos[*v], rest.nrm[*v]));
        // As an export rests.
        let mut t = Human::new(settings);
        t.dress(&wear);
        crate::export::t_pose(&mut t.model);
        let t = wundur_render::pose::pose(&t.model, None);
        let list = clips.list();
        let solid = h.solid();
        // Where each corner watched comes through in a pose, and how far.
        let seen = |at: &wundur_render::pose::Scene| {
            let now: Vec<[Vec3; 3]> = cloth.iter().map(|t| t.map(|v| at.pos[v])).collect();
            watch.iter().map(|(v, near)| {
                let far = out(&at.pos, &at.nrm, &edge, near, at.pos[*v]).unwrap_or(0.0);
                // Through one layer and still behind another, it isn't seen.
                if far > SEEN && bared(&now, at.pos[*v], at.nrm[*v]) { far } else { 0.0 }
            }).collect::<Vec<f32>>()
        };
        let told = |name: &str, each: Vec<f32>| {
            let Some(most) = (0..each.len()).max_by(|a, b| each[*a].total_cmp(&each[*b])) else { return (name.to_string(), 0, 0.0, Vec3::ZERO) };
            (name.to_string(), each.iter().filter(|d| **d > SEEN).count(), each[most], rest.pos[watch[most].0])
        };
        std::iter::once(told("T-pose", seen(&t))).chain(MOVES.iter().map(|name| {
            let clip = list.iter().position(|c| c.0 == *name).unwrap_or_else(|| panic!("no clip {name}"));
            let fit = h.fit_on(&solid, clips, clip, None);
            let frames: Vec<f32> = (0..12).map(|k| list[clip].1 * k as f32 / 12.0).collect();
            let worst: Vec<Vec<f32>> = std::thread::scope(|s| {
                let all: Vec<_> = frames.iter().map(|t| { let (h, fit, seen) = (&h, &fit, &seen); s.spawn(move || seen(&h.pose_fitted(clips, clip, *t, fit))) }).collect();
                all.into_iter().map(|t| t.join().unwrap()).collect()
            });
            told(name, (0..watch.len()).map(|i| worst.iter().map(|w| w[i]).fold(0.0, f32::max)).collect())
        })).collect()
    }

    /// How far out of the cloth `p` is, unless it is past its edge.
    fn out(pos: &[Vec3], nrm: &[Vec3], edge: &[f32], near: &[[usize; 3]], p: Vec3) -> Option<f32> {
        let mut best = (f32::MAX, 0.0, 0.0);
        for t in near {
            let c = t.map(|v| pos[v]);
            let w = nearest(c, p);
            let q = c[0] * w.x + c[1] * w.y + c[2] * w.z;
            let d = q.distance_squared(p);
            if d < best.0 {
                let n = nrm[t[0]] * w.x + nrm[t[1]] * w.y + nrm[t[2]] * w.z;
                best = (d, (p - q).dot(n.normalize_or_zero()), edge[t[0]] * w.x + edge[t[1]] * w.y + edge[t[2]] * w.z);
            }
        }
        (best.0 < f32::MAX && best.2 > 0.004).then_some(best.1)
    }

    /// However they are cut and for whatever body, clothes are of one kind of mesh: whole, the
    /// right way out, not too many triangles, with room on their picture.
    #[test]
    fn what_is_cut_is_whole_in_any_cut_and_shape() {
        let wide = Settings::default().with("weight", 0.95).with("bust", 1.0);
        let narrow = Settings::default().with("weight", 0.05).with("waist", -1.0);
        let cuts = [
            r#"{"top":{"id":"base_top"},"bottom":{"id":"base_bottom"}}"#,
            r#"{"top":{"id":"base_top","fit":-1,"length":-1,"sleeve":-1,"neck":"scoop"},"bottom":{"id":"base_bottom","fit":-1,"length":-1,"rise":-1}}"#,
            r#"{"top":{"id":"base_top","fit":1,"length":1,"sleeve":1,"neck":"v"},"bottom":{"id":"base_bottom","fit":1,"length":1,"rise":1,"leg":1}}"#,
            r#"{"top":{"id":"base_top","sleeve":1,"neck":"high"},"bottom":{"id":"base_bottom","leg":-1}}"#,
            r#"{"top":{"id":"base_top","collar":true,"cuff":true},"bottom":{"id":"base_bottom","cuff":true}}"#,
            r#"{"top":{"id":"base_top","collar":true,"cuff":true,"tucked":true,"sleeve":1,"fit":1,"neck":"v"},"bottom":{"id":"base_bottom","cuff":true,"fit":1,"rise":1,"leg":1}}"#,
            r#"{"top":{"id":"base_top","collar":true,"cuff":true,"tucked":true,"sleeve":1,"neck":"high"},"bottom":{"id":"base_bottom","cuff":true,"length":-1,"rise":-1}}"#,
            r#"{"top":{"id":"base_top","collar":true,"cuff":true,"tucked":true,"sleeve":-0.9,"fit":-1,"neck":"scoop"},"bottom":{"id":"base_bottom","fit":-1}}"#,
            r#"{"top":{"id":"base_top","collar":true,"neck":"high","front":"buttons"},"bottom":{"id":"base_bottom"},"outer":{"id":"base_jacket"}}"#,
            r#"{"top":{"id":"base_top","tucked":true,"front":"zip"},"bottom":{"id":"base_bottom"},"outer":{"id":"base_jacket","open":false,"fit":1,"length":-1,"sleeve":-1}}"#,
            r#"{"top":{"id":"base_top"},"bottom":{"id":"base_bottom"},"outer":{"id":"base_overshirt","fit":-1,"length":1}}"#,
            r#"{"top":{"id":"base_top"},"bottom":{"id":"base_bottom"},"outer":{"id":"base_hoodie","fit":1,"length":1}}"#,
            r#"{"outer":{"id":"base_hoodie","open":false,"fit":-1,"length":-1,"cuff":false},"bottom":{"id":"base_bottom"},"top":{"id":"base_top"}}"#,
            r#"{"top":{"id":"base_top","drape":1},"bottom":{"id":"base_bottom","drape":1}}"#,
            r#"{"top":{"id":"base_top","drape":1,"fit":1,"length":1,"tucked":true},"bottom":{"id":"base_bottom","drape":1,"fit":1,"leg":-1}}"#,
            r#"{"top":{"id":"base_top","drape":1,"fit":-1},"bottom":{"id":"base_bottom","drape":1,"fit":-1},"outer":{"id":"base_jacket","drape":1}}"#,
            r#"{"top":{"id":"base_top"},"bottom":{"id":"base_skirt","folds":0}}"#,
            r#"{"top":{"id":"base_top","tucked":true},"bottom":{"id":"base_skirt","fit":-1,"length":-1,"rise":-1,"leg":-1,"dip":1,"slit":1}}"#,
            r#"{"top":{"id":"base_top"},"bottom":{"id":"base_skirt","fit":0.6,"length":1,"rise":1,"leg":1,"pleats":1,"dip":-1,"slit":0.5}}"#,
            r#"{"whole":{"id":"base_dress","folds":0}}"#,
            r#"{"whole":{"id":"base_dress","fit":-1,"length":-1,"rise":1,"leg":-1,"sleeve":-1,"waist":1,"neck":"v","dip":1,"slit":1}}"#,
            r#"{"whole":{"id":"base_dress","fit":0.7,"length":1,"rise":-1,"leg":1,"sleeve":1,"waist":-1,"pleats":1,"dip":-1,"slit":1,"collar":true,"cuff":true,"front":"buttons"}}"#,
        ];
        for s in [Settings::default(), wide, narrow].into_iter().chain(men()) {
            for wear in cuts {
                let mut h = Human::new(s);
                h.dress(&serde_json::from_str(wear).unwrap());
                assert_eq!(h.worn.iter().filter(|p| p.sewn.is_some()).count(), if wear.contains("whole") { 1 } else if wear.contains("outer") { 3 } else { 2 });
                for (slot, g) in h.worn.iter().filter_map(|p| Some((p.slot(), p.sewn.as_ref()?))) {
                    assert!((1000..=5600).contains(&g.tris.len()), "{slot} {wear}: {} triangles, {} of them outside, {} before trims", g.tris.len(), g.outer, g.plain);
                    assert!(g.at.iter().all(|p| p.is_finite()) && g.weights.iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
                    assert!(g.verts.iter().all(|v| v.1.cmpge(Vec2::ZERO).all() && v.1.cmple(Vec2::splat(PICTURE)).all()), "{slot} {wear}: off its picture");
                    // Each edge once each way at most.
                    let mut edges = std::collections::HashSet::new();
                    for t in &g.tris {
                        let t = t.map(|v| g.verts[v as usize].0);
                        (0..3).for_each(|k| assert!(edges.insert((t[k], t[(k + 1) % 3])), "{slot} {wear}: {:?}", g.at[t[k]]));
                    }
                }
            }
        }
    }

    /// Every triangle is nearly its own size and shape on the picture, and none is turned over.
    #[test]
    fn its_sheets_lie_flat() {
        for wear in [r#"{"bottom":{"id":"base_skirt"}}"#, r#"{"whole":{"id":"base_dress","length":-0.4}}"#, r#"{"top":{"id":"base_top","sleeve":1.0},"bottom":{"id":"base_bottom"}}"#, r#"{"top":{"id":"base_top","fit":1.0,"length":1.0,"sleeve":1.0},"bottom":{"id":"base_bottom","fit":1.0,"leg":1.0}}"#, r#"{"top":{"id":"base_top","fit":-1.0,"neck":"high"},"bottom":{"id":"base_bottom","fit":-1.0,"length":-1.0}}"#, r#"{"top":{"id":"base_top","collar":true,"cuff":true,"sleeve":1.0,"tucked":true},"bottom":{"id":"base_bottom","cuff":true}}"#, r#"{"top":{"id":"base_top","collar":true,"cuff":true,"fit":1.0,"neck":"scoop"},"bottom":{"id":"base_bottom","cuff":true,"fit":1.0,"length":-1.0,"leg":1.0}}"#, r#"{"top":{"id":"base_top","front":"buttons"},"outer":{"id":"base_jacket","fit":1.0,"length":1.0}}"#, r#"{"outer":{"id":"base_jacket","open":false}}"#, r#"{"outer":{"id":"base_hoodie"}}"#, r#"{"outer":{"id":"base_hoodie","open":false,"fit":1.0,"length":1.0}}"#, r#"{"outer":{"id":"base_overshirt","fit":-1.0}}"#] {
            for body in [Settings::default(), Settings::default().with("weight", 0.95)] {
            let mut h = Human::new(body);
            h.dress(&serde_json::from_str(wear).unwrap());
            for g in h.sewn() {
                let (mut off, mut all, mut over) = (0.0, 0.0, 0.0);
                let (mut area, mut way) = (0.0, vec![0.0f32; g.sheets.len()]);
                let sheet = |t: &[u32; 3]| g.sheets.partition_point(|s| *s <= t[0] as usize) - 1;
                let flat = |t: &[u32; 3]| { let [u, v, w] = t.map(|v| g.verts[v as usize].1); (v - u).perp_dot(w - u) };
                g.tris[..g.outer].iter().for_each(|t| way[sheet(t)] += flat(t));
                // Each has its own place there.
                let mut room = vec![(Vec2::MAX, Vec2::MIN); g.sheets.len()];
                for t in &g.tris[..g.outer] {
                    let b = &mut room[sheet(t)];
                    t.iter().for_each(|v| *b = (b.0.min(g.verts[*v as usize].1), b.1.max(g.verts[*v as usize].1)));
                }
                for (i, a) in room.iter().enumerate() {
                    // The neckband curves round its own middle over the front.
                    assert!(room[..i].iter().all(|b| a.0.cmpge(b.1).any() || b.0.cmpge(a.1).any()), "{wear}: sheet {i} at {a:?} over one of {:?}", &room[..i]);
                }
                for t in &g.tris[..g.outer] {
                    let v = t.map(|v| g.verts[v as usize]);
                    assert!(v.iter().all(|v| v.1.cmpgt(Vec2::ZERO).all() && v.1.cmplt(Vec2::splat(PICTURE)).all()), "{wear}: off the picture at {:?}", v.map(|v| v.1));
                    for k in 0..3 {
                        let (a, b) = (v[k], v[(k + 1) % 3]);
                        let long = g.at[a.0].distance(g.at[b.0]);
                        off += (a.1.distance(b.1) - long).abs();
                        all += long;
                    }
                    area += flat(t).abs();
                    over += (-flat(t) * way[sheet(t)].signum()).max(0.0);
                }
                assert!(off / all < 0.09 && over / area < 0.002, "{wear}: {} off, {} folded", off / all, over / area);
            }
            }
        }
    }

    const IN: &str = r#","collar":true,"cuff":true,"tucked":true"#;

    /// What is sewn on lies outside the cloth it is sewn to and goes with it, and a shirt that is
    /// tucked in is inside the waist and over it.
    #[test]
    fn collar_and_cuffs_lie_on_the_cloth_and_a_shirt_goes_in_at_the_waist() {
        for (body, fit) in [(Settings::default(), -1.0), (Settings::default(), 0.0), (Settings::default(), 1.0), (Settings::default().with("weight", 0.95), 0.0)] {
            for neck in ["crew", "scoop", "v", "high"] {
                let wear = format!(r#"{{"top":{{"id":"base_top","fit":{fit},"neck":"{neck}"{IN}}},"bottom":{{"id":"base_bottom","fit":{fit},"cuff":true}}}}"#);
                let mut h = Human::new(body);
                h.dress(&serde_json::from_str(&wear).unwrap());
                let g: Vec<&Garment> = h.sewn().collect();
                let (top, bottom) = if g[0].open.is_empty() && g[0].part.iter().any(|p| matches!(p, Part::Arm(_))) { (g[0], g[1]) } else { (g[1], g[0]) };
                for g in [top, bottom] {
                    assert!(!g.sewn_on.is_empty());
                    let out = g.normals();
                    // Corners out of sight are meant to be under it.
                    for i in g.sewn_on.clone().filter(|i| !g.shut.contains(i) && !matches!(neck, "high")) {
                        let (far, on, n) = g.onto(g.at[i], &out);
                        let q: Vec3 = on.iter().map(|(v, k)| g.at[*v] * *k).sum();
                        assert!((g.at[i] - q).dot(n) > -0.004 && far < 0.05, "{neck} at {fit}: {:?} is {far} from the cloth", g.at[i]);
                    }
                }
                let waist = bottom.at.iter().map(|p| p.y).fold(f32::MIN, f32::max);
                let hem = top.at.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                assert!((0.02..0.08).contains(&(waist - hem)), "its hem is {} below the waist", waist - hem);
                // Level by level, it is nowhere further out than what it is in.
                for p in top.at.iter().filter(|p| p.y < waist - 0.01) {
                    let way = p.xz().normalize();
                    let most = bottom.at.iter().filter(|q| (q.y - p.y).abs() < 0.03).map(|q| q.xz().dot(way)).fold(f32::MIN, f32::max);
                    assert!(p.xz().dot(way) < most, "{neck} at {fit}: {p} is outside the waist, {most}");
                }
            }
        }
    }

    /// Into every bottom there is, level or not and as close as the skin: the shirt's end is under
    /// the rim all the way round.
    #[test]
    fn a_shirt_goes_into_any_bottom() {
        for item in crate::wear::items().iter().filter(|i| i.slot == "bottom") {
            let mut h = Human::new(Settings::default());
            h.dress(&serde_json::from_str(&format!(r#"{{"top":{{"id":"base_top"{IN}}},"bottom":{{"id":"{}"}}}}"#, item.id)).unwrap());
            let k = h.worn.iter().position(|p| p.slot() == "bottom").unwrap();
            let b = &h.model.meshes[0].prims[1 + k];
            let rim = Rim::of(b.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| b.positions[i as usize])));
            let g = h.worn.iter().find(|p| p.slot() == "top").unwrap().sewn.as_ref().unwrap();
            let ends: Vec<f32> = g.verts[..=WIDE].iter().map(|v| g.at[v.0]).map(|p| rim.at(p) - p.y).collect();
            assert!(ends.iter().all(|d| (0.005..0.06).contains(d)), "{}: {ends:?}", item.id);
        }
    }

    /// Skin, and trousers under a shirt, stay under as it moves.
    #[test]
    fn nothing_comes_through_as_it_moves() {
        let clips = Clips::built_in();
        const RESTS: &str = r#","drape":1"#;
        for (fit, neck, more) in [(0.0, "crew", r#","drape":0.5,"folds":-0.2"#), (-0.5, "crew", RESTS), (0.0, "v", RESTS), (0.6, "crew", RESTS), (-1.0, "crew", ""), (-1.0, "v", ""), (0.0, "crew", ""), (0.0, "high", ""), (1.0, "crew", ""), (1.0, "v", ""), (-1.0, "crew", IN), (0.0, "crew", IN), (1.0, "v", IN)] {
            let wear = format!(r#"{{"top":{{"id":"base_top","fit":{fit},"neck":"{neck}"{more}}},"bottom":{{"id":"base_bottom","fit":{fit}{}}}}}"#, if more == IN { "" } else { more });
            for (who, clip, n, far, at) in [Settings::default()].into_iter().chain(men()).enumerate().flat_map(|(i, s)| through(s, &wear, &clips).into_iter().map(move |x| (i, x.0, x.1, x.2, x.3))) {
                // Deep in a wide sleeve a little of the side may be seen, and in a thick arm's
                // armpit, which the arm hides.
                let pit = who > 0 && (0.2..0.36).contains(&at.x.abs()) && at.y > 1.2;
                assert!(n <= if fit > 0.5 { 6 } else { 3 } && (fit > 0.5 || pit || far < 0.005), "{who}, {clip} at {fit}{more}: {n} places, {:.0} mm at {at}", far * 1000.0);
            }
        }
    }

    /// Cloth that rests on the body goes in where that does: at the waist and behind under the
    /// seat, not at the chest; and what was cut before there was a choice is as it was.
    #[test]
    fn cloth_rests_on_the_body_and_falls_in() {
        let s = Settings::default();
        let of = |drape: &str| sewn(s, &format!(r#"{{"top":{{"id":"base_top"{drape}}}}}"#));
        let (hangs, rests) = (of(""), of(r#","drape":1"#));
        assert!(hangs.at == of(r#","drape":-1"#).at);
        // How wide and how deep it is at a height.
        let size = |g: &Garment, y: f32| {
            let near: Vec<Vec3> = g.at.iter().zip(&g.part).filter(|(p, part)| **part == Part::Trunk && (p.y - y).abs() < 0.03).map(|x| *x.0).collect();
            let span = |of: fn(&Vec3) -> f32| near.iter().map(of).fold(f32::MIN, f32::max) - near.iter().map(of).fold(f32::MAX, f32::min);
            Vec2::new(span(|p| p.x), span(|p| p.z))
        };
        let (chest, waist) = (hangs.pit, hangs.pit - 0.2);
        let less = |y: f32| size(&hangs, y).x - size(&rests, y).x;
        assert!(less(waist) > 0.02 && less(chest) < 0.012, "{} at the waist, {} at the chest", less(waist), less(chest));
    }

    /// Folds that run down leave a shirt's front as it was cut, but for folds of a few
    /// millimetres; they are on both sides, and nobody has quite another's.
    #[test]
    fn worn_clothes_fold_evenly_and_nobodys_are_anothers() {
        let of = |s: Settings, flow: f32| {
            let mut h = Human::new(s);
            let wear: Wear = serde_json::from_str(&format!(r#"{{"top":{{"id":"base_top","fit":-0.2,"drape":0.6,"folds":0,"flow":{flow}}}}}"#)).unwrap();
            h.dress(&wear);
            let g = h.sewn().next().unwrap();
            let (n, cut) = (g.normals(), &g.rest);
            (0..cut.len().min(g.at.len())).filter(|i| g.part[*i] == Part::Trunk && cut[*i].y < g.pit).map(|i| (cut[i], (g.at[i] - cut[i]).dot(n[i]))).collect::<Vec<_>>()
        };
        let d = Settings::default();
        let (woman, man) = (of(d, 1.0), of(d.with("masculine", 1.0), 1.0));
        for all in [&woman, &man] {
            let most = all.iter().map(|x| x.1.abs()).fold(0.0, f32::max);
            assert!((0.002..0.02).contains(&most), "{most}");
            for side in [-1.0, 1.0] {
                assert!(all.iter().any(|x| x.0.x * side > 0.03 && x.1.abs() > 0.0015));
            }
        }
        let far = |a: &[(Vec3, f32)]| a.iter().map(|x| x.1.abs()).sum::<f32>() / a.len() as f32;
        assert!(far(&woman) < far(&of(d, -1.0)));
    }

    /// Nor do legs through a skirt or a dress.
    #[test]
    fn no_leg_comes_through_a_skirt() {
        let clips = Clips::built_in();
        for wear in SKIRTS {
            for (who, clip, n, far, at) in [Settings::default()].into_iter().chain(men()).enumerate().flat_map(|(i, s)| through(s, wear, &clips).into_iter().map(move |x| (i, x.0, x.1, x.2, x.3))) {
                // In a sprint a little of a thigh or a knee, for a frame; and at a sleeve's end the
                // armpit, which the arm hides.
                let pit = at.x.abs() > 0.2 && at.y > 1.1;
                assert!(far < 0.005 || (n <= 8 && (pit || far < 0.015)), "{who}, {clip}, {wear}: {n} places, {:.0} mm at {at}", far * 1000.0);
            }
        }
    }

    const SKIRTS: [&str; 6] = [
        r#"{"bottom":{"id":"base_skirt"}}"#,
        r#"{"bottom":{"id":"base_skirt","fit":-1,"leg":-1,"length":0.2}}"#,
        r#"{"bottom":{"id":"base_skirt","length":1,"leg":1}}"#,
        r#"{"bottom":{"id":"base_skirt","length":-0.8,"leg":0.5,"pleats":0.5}}"#,
        r#"{"whole":{"id":"base_dress"}}"#,
        r#"{"whole":{"id":"base_dress","length":1,"leg":0.4,"slit":0.4}}"#,
    ];

    #[test]
    #[ignore = "prints what comes through skirts, by clip"]
    fn measure_skirts() {
        let clips = Clips::built_in();
        for wear in SKIRTS {
            for (i, s) in [Settings::default()].into_iter().chain(men()).enumerate() {
                println!("{i} {wear}: {}", through(s, wear, &clips).iter().map(|(c, n, far, at)| format!("{c} {n}/{:.0}mm@{:.2},{:.2},{:.2}", far * 1000.0, at.x, at.y, at.z)).collect::<Vec<_>>().join("  "));
            }
        }
    }

    /// A slider of a skirt does what it says.
    #[test]
    fn a_skirts_sliders_do_what_they_say() {
        let of = |more: &str| { let mut g = sewn(Settings::default(), &format!(r#"{{"bottom":{{"id":"base_skirt"{more}}}}}"#)); g.at.truncate(g.edge.len()); g };
        let low = |g: &Garment, on: fn(&Vec3) -> bool| g.at.iter().filter(|p| on(p)).map(|p| p.y).fold(f32::MAX, f32::min);
        let wide = |g: &Garment| { let y = low(g, |_| true); g.at.iter().filter(|p| p.y < y + 0.05).map(|p| p.x).fold(0.0, f32::max) };
        let (one, knee) = (of(""), Figure::new(&Human::new(Settings::default()).bare, vec![]).joint("LeftLeg").y);
        assert!((low(&one, |_| true) - knee).abs() < 0.04);
        assert!(low(&of(r#","length":-1"#), |_| true) > knee + 0.15 && low(&of(r#","length":1"#), |_| true) < knee - 0.25);
        assert!(wide(&of(r#","leg":-1"#)) < wide(&one) - 0.02 && wide(&of(r#","leg":1"#)) > wide(&one) + 0.08);
        let dip = of(r#","dip":1"#);
        assert!(low(&dip, |p| p.z > 0.08) > low(&dip, |p| p.z < -0.08) + 0.15);
        // Open on their left alone: there is an edge up that side.
        let up = |g: &Garment, side: f32| (0..g.at.len()).filter(|i| g.edge[*i] < 1e-4 && g.at[*i].x * side > 0.1).map(|i| g.at[i].y).filter(|y| *y < knee + 0.3).fold(0.0, f32::max);
        let slit = of(r#","slit":0"#);
        assert!(up(&slit, 1.0) > up(&one, 1.0) + 0.1 && up(&slit, -1.0) < up(&one, -1.0) + 0.02, "{} {}", up(&slit, 1.0), up(&slit, -1.0));
    }

    /// Nor does a shirt, or trousers, through a jacket.
    #[test]
    fn nothing_comes_through_a_jacket_as_it_moves() {
        let clips = Clips::built_in();
        for (id, fit, open, more) in [("base_jacket", -1.0, true, ""), ("base_jacket", 0.0, false, IN), ("base_jacket", 1.0, true, ""), ("base_overshirt", 0.0, true, r#","collar":true"#), ("base_hoodie", -1.0, false, ""), ("base_hoodie", 1.0, false, "")] {
            let wear = format!(r#"{{"top":{{"id":"base_top"{more}}},"bottom":{{"id":"base_bottom"}},"outer":{{"id":"{id}","fit":{fit},"open":{open}}}}}"#);
            for (who, clip, n, far, at) in [Settings::default()].into_iter().chain(men()).enumerate().flat_map(|(i, s)| through(s, &wear, &clips).into_iter().map(move |x| (i, x.0, x.1, x.2, x.3))) {
                // Behind the zip at the hem.
                assert!(n <= 6 && far < 0.002, "{who}, {clip}, {id} at {fit}{more}: {n} places, {:.1} mm at {at}", far * 1000.0);
            }
        }
    }

    #[test]
    #[ignore = "prints what comes through a jacket over everything there is, to look at while changing a cut"]
    fn measure_jackets() {
        let clips = Clips::built_in();
        let told = |name: String, s: Settings, inner: &str, outer: &str| {
            let t = through(s, &format!("{{{inner},{outer}}}"), &clips);
            let n: usize = t.iter().map(|x| x.1).sum();
            if let Some(x) = t.iter().filter(|_| n > 0).max_by(|a, b| a.2.total_cmp(&b.2)) {
                println!("{name}: {n}, worst {} {:.1}mm {:.2?}", x.0, x.2 * 1000.0, x.3.to_array());
            }
        };
        let own = r#""top":{"id":"base_top"},"bottom":{"id":"base_bottom"}"#;
        for (body, s) in [("wide", Settings::default().with("weight", 0.95)), ("narrow", Settings::default().with("weight", 0.05)), ("man", men()[0]), ("strong man", men()[1]), ("heavy man", men()[2])] {
            for (id, fit) in ["base_jacket", "base_hoodie"].into_iter().flat_map(|i| [-1.0, 0.0, 1.0].map(|f| (i, f))) {
                told(format!("{body} {id} {fit}"), s, own, &format!(r#""outer":{{"id":"{id}","fit":{fit}}}"#));
            }
        }
        for item in crate::wear::items().iter().filter(|i| matches!(i.slot.as_str(), "top" | "whole")) {
            let inner = format!(r#""{}":{{"id":"{}"}}"#, item.slot, item.id);
            told(item.id.clone(), Settings::default(), &inner, r#""outer":{"id":"base_jacket"}"#);
        }
    }

    /// Nor does the skin at a low waist, where the hip folds, however tight they are.
    #[test]
    fn nothing_comes_through_a_low_waist() {
        let clips = Clips::built_in();
        let s = Settings::default();
        for (s, fit, rise) in [s, s.with("seat", 0.5).with("hips", 0.2).with("waist", -0.5), men()[0]].into_iter().flat_map(|s| [(-1.0, -0.6), (-1.0, -1.0), (-0.5, -1.0), (0.0, -1.0), (0.5, -1.0), (1.0, -1.0)].map(|x| (s, x.0, x.1))) {
            for (clip, n, far, at) in through(s, &format!(r#"{{"bottom":{{"id":"base_bottom","fit":{fit},"rise":{rise}}}}}"#), &clips) {
                // In the crease of the hip the thigh folds up over it: what is out there isn't seen.
                let crease = at.x.abs() > 0.1 && at.z > 0.08;
                assert!(n <= 5 && far < if crease { 0.004 } else { 0.001 }, "{clip} at {fit}, rise {rise}: {n} places, {:.1} mm at {at}", far * 1000.0);
            }
        }
    }

    #[test]
    #[ignore = "prints what comes through on many bodies, to look at while changing a cut"]
    fn measure_through() {
        let clips = Clips::built_in();
        for (body, s) in [("average", Settings::default()), ("wide", Settings::default().with("weight", 0.95)), ("narrow", Settings::default().with("weight", 0.05)), ("man", men()[0]), ("strong man", men()[1]), ("heavy man", men()[2])] {
            for (fit, neck) in [-1.0, 0.0, 1.0].into_iter().flat_map(|f| ["crew", "scoop", "v", "high"].map(|n| (f, n))) {
                let wear = format!(r#"{{"top":{{"id":"base_top","fit":{fit},"neck":"{neck}"}},"bottom":{{"id":"base_bottom","fit":{fit}}}}}"#);
                println!("{body} {fit} {neck}: {}", through(s, &wear, &clips).iter().filter(|x| x.1 > 0).map(|x| format!("{} {} {:.0}mm {:.2?}", x.0, x.1, x.2 * 1000.0, x.3.to_array())).collect::<Vec<_>>().join(" | "));
            }
        }
    }

    /// Boots of any cut, on any body: whole, the right way out, on their picture, and as thick
    /// underneath as they are cut, which lifts the body that much.
    #[test]
    fn boots_are_whole_and_stand_on_their_soles() {
        let wide = Settings::default().with("weight", 0.95);
        let narrow = Settings::default().with("weight", 0.05);
        for s in [Settings::default(), wide, narrow].into_iter().chain(men()) {
            let mut lift = vec![];
            for wear in [
                r#"{"shoes":{"id":"base_boots","sole":-1}}"#,
                r#"{"shoes":{"id":"base_boots"}}"#,
                r#"{"shoes":{"id":"base_boots","sole":1,"length":1,"toe":1,"fit":1}}"#,
                r#"{"shoes":{"id":"base_boots","length":-1,"toe":-1,"fit":-1},"bottom":{"id":"base_bottom","boots":true}}"#,
            ] {
                let mut h = Human::new(s);
                h.dress(&serde_json::from_str(wear).unwrap());
                let k = h.worn.iter().position(|p| p.slot() == "shoes").unwrap();
                let g = h.worn[k].sewn.as_ref().unwrap();
                assert!((1500..=9000).contains(&g.tris.len()), "{wear}: {} triangles", g.tris.len());
                assert!(g.at.iter().all(|p| p.is_finite()) && g.weights.iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
                assert!(g.verts.iter().all(|v| v.1.cmpge(Vec2::ZERO).all() && v.1.cmple(Vec2::splat(PICTURE)).all()), "{wear}: off its picture");
                let mut edges = std::collections::HashSet::new();
                for t in &g.tris {
                    let t = t.map(|v| g.verts[v as usize].0);
                    (0..3).for_each(|k| assert!(edges.insert((t[k], t[(k + 1) % 3])), "{wear}: {:?}", g.at[t[k]]));
                }
                // Out from the middle of each foot, the right way round.
                let n = g.normals();
                for side in [1.0f32, -1.0] {
                    let of: Vec<usize> = (0..g.at.len()).filter(|i| g.at[*i].x * side > 0.0 && g.at[*i].y > 0.0).collect();
                    let mid = of.iter().map(|i| g.at[*i]).sum::<Vec3>() / of.len() as f32;
                    let out = of.iter().filter(|i| (g.at[**i] - mid).dot(n[**i]) > 0.0).count();
                    assert!(out as f32 > of.len() as f32 * 0.85, "{wear}: {out} of {} face out", of.len());
                }
                let rest = h.pose(None);
                let skin = rest.pos[..h.model.meshes[0].prims[0].positions.len()].iter().map(|p| p.y).fold(f32::MAX, f32::min);
                let sole = rest.pos.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                assert!(sole.abs() < 1e-4, "{wear}: stands {sole} off the floor");
                lift.push(skin);
            }
            assert!((0.008..0.02).contains(&lift[0]) && lift[0] < lift[1] && lift[1] < lift[2] && lift[2] < 0.05, "lifted by {lift:?}");
        }
    }

    /// The feet stay in boots as they move, and trousers in shoes or over them, ours or not.
    #[test]
    fn nothing_comes_through_shoes_as_they_move() {
        let clips = Clips::built_in();
        let ours = [("base_boots", ""), ("base_boots", r#","fit":-1,"length":1"#), ("base_boots", r#","fit":1,"length":-1,"sole":1"#)];
        let theirs = ["toigo_ankle_boots_male", "shoes01", "mindfront_shoes_biker_boots_female"].map(|id| (id, ""));
        for (id, shoes) in ours.into_iter().chain(theirs) {
            for more in ["", r#","boots":true"#, r#","fit":1,"leg":1"#, r#","fit":-1,"boots":true"#] {
                let wear = format!(r#"{{"shoes":{{"id":"{id}"{shoes}}},"bottom":{{"id":"base_bottom"{more}}}}}"#);
                for (clip, n, far, at) in through(Settings::default(), &wear, &clips) {
                    // A sliver of a toe under a hem, sitting down.
                    assert!(n <= 3 && far < 0.003, "{clip}, {wear}: {n} places, {:.1} mm at {at}", far * 1000.0);
                }
            }
        }
    }

    /// At rest, nothing of a shirt or trousers stands out of a close jacket: not a waistband
    /// that stood further out than the shirt the jacket was cut over.
    #[test]
    fn nothing_stands_out_of_a_jacket_at_rest() {
        let wear = r#"{"bottom":{"id":"base_bottom","fit":-0.77,"length":0.93,"rise":-0.59,"leg":0.37,"material":"canvas"},"outer":{"id":"base_jacket","fit":-1,"length":-0.19,"cuff":false},"top":{"id":"base_top","fit":-1,"length":-0.59,"sleeve":-0.96,"neck":"scoop","cuff":true,"tucked":true,"material":"knit"}}"#;
        for s in [Settings::default(), Settings::default().with("weight", 0.95), Settings::default().with("weight", 0.05).with("bust", 1.0)].into_iter().chain(men()) {
            let mut h = Human::new(s);
            h.dress(&serde_json::from_str(wear).unwrap());
            let rest = h.pose(None);
            let prims = &h.model.meshes[0].prims;
            let mut first = vec![0];
            prims.iter().for_each(|p| first.push(first.last().unwrap() + p.positions.len()));
            let slots: Vec<&str> = h.slots().collect();
            let j = slots.iter().position(|s| *s == "outer").unwrap();
            let g = h.worn[j].sewn.as_ref().unwrap();
            let own = first[1 + j];
            let mut edge = vec![f32::MAX; rest.pos.len()];
            g.verts.iter().enumerate().for_each(|(v, p)| edge[own + v] = g.edge[p.0]);
            let tris: Vec<[usize; 3]> = g.tris[..g.plain].iter().map(|t| t.map(|v| own + v as usize)).collect();
            let cloth: Vec<[Vec3; 3]> = prims[1 + j].indices.as_chunks::<3>().0.iter().map(|t| t.map(|v| rest.pos[own + v as usize])).collect();
            for (q, name) in slots.iter().enumerate().filter(|x| matches!(*x.1, "top" | "bottom")) {
                let of: std::collections::BTreeSet<u32> = prims[1 + q].indices.iter().copied().collect();
                let out: Vec<(f32, Vec3)> = of.into_iter().filter_map(|v| {
                    let (p, n) = (rest.pos[first[1 + q] + v as usize], rest.nrm[first[1 + q] + v as usize]);
                    let near: Vec<[usize; 3]> = tris.iter().filter(|t| t.iter().any(|c| rest.pos[*c].distance_squared(p) < 0.0016)).copied().collect();
                    out(&rest.pos, &rest.nrm, &edge, &near, p).filter(|d| *d > SEEN && !bared(&cloth, p, n)).map(|d| (d, p))
                }).collect();
                let worst = out.iter().map(|x| x.0).fold(0.0, f32::max);
                assert!(out.len() <= 2 && worst < 0.0025, "{name}: {} out, the worst {:.1} mm", out.len(), worst * 1000.0);
            }
        }
    }

    fn sewn(settings: Settings, wear: &str) -> Garment {
        let mut h = Human::new(settings);
        h.dress(&serde_json::from_str(wear).unwrap());
        h.worn.iter().find_map(|p| p.sewn.clone()).unwrap()
    }

    /// Folds come of the room there is: none unless asked for, few in what fits close, and the
    /// same ones each time.
    #[test]
    fn loose_cloth_folds_and_close_cloth_hardly() {
        let deep = |fit: f32, folds: f32| {
            let g = sewn(Settings::default(), &format!(r#"{{"bottom":{{"id":"base_bottom","fit":{fit},"folds":{folds}}}}}"#));
            let high = g.fine.as_ref().map_or(0.0, |f| f.high.iter().map(|h| h * h).sum::<f32>() / f.high.len() as f32);
            let far = g.at.iter().zip(&g.rest).map(|(p, q)| p.distance(*q)).fold(0.0, f32::max);
            (high.sqrt(), far, g.at)
        };
        let [none, tight, loose, more, again] = [(1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (1.0, 1.0)].map(|(a, b)| deep(a, b));
        assert_eq!((none.0, none.1), (0.0, 0.0));
        assert!(tight.0 < loose.0 && loose.0 < more.0, "{} {} {}", tight.0, loose.0, more.0);
        assert!(more.1 > 0.008 && more.1 < 0.07, "{}", more.1);
        assert!(more.2 == again.2);
    }

    /// Nothing comes through cloth that has fallen, on women and men, as they move.
    #[test]
    fn folds_keep_what_is_under_them_in() {
        let clips = Clips::built_in();
        const F: &str = r#""folds":0,"pockets":true"#;
        let wear = [
            format!(r#"{{"top":{{"id":"base_top","fit":0.8,"sleeve":1,{F}}},"bottom":{{"id":"base_bottom","fit":0.6,"cargo":true,{F}}}}}"#),
            format!(r#"{{"top":{{"id":"base_top","tucked":true,{F}}},"outer":{{"id":"base_jacket",{F}}},"bottom":{{"id":"base_bottom","fit":-0.8,{F}}}}}"#),
        ];
        let man = Settings::default().with("masculine", 1.0);
        std::thread::scope(|s| {
            for (who, w) in [(Settings::default(), 0), (man, 0), (Settings::default(), 1), (man, 1)] {
                let (clips, folded) = (&clips, &wear[w]);
                s.spawn(move || {
                    // No worse than the same clothes without.
                    let plain = folded.replace(r#""folds":0,"#, "");
                    let (now, was) = (through(who, folded, clips), through(who, &plain, clips));
                    for (a, b) in now.iter().zip(&was) {
                        assert!(a.2 < b.2.max(0.004) + 0.003, "{w} {}: {} by {} at {} (without folds {} by {})", a.0, a.1, a.2, a.3, b.1, b.2);
                    }
                });
            }
        });
    }
}
