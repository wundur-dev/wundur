//! Animations made to fit the body. A clip was made for one body; on another, hands sink into
//! thighs or float off them. Here a clip is gone through on the body as it is, dressed as it
//! is: hands and forearms that are inside it are moved out, those meant to touch are laid on
//! it, and feet are put on the floor.
//!
//! What is kept is never a pose: it is which hand touches what ([`ClipRules`], and [`MADE`] for
//! the clips that come with Wundur), so it is worked out again for any shape and any clothes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wundur_render::glam::{Mat3, Quat, Vec3};
use wundur_render::pose::{Scene, Trs};

use crate::body::{Human, node_of};
use crate::clips::Clips;

/// Deeper than this is seen.
pub const DEEP: f32 = 0.005;
/// Moved further than this, a hand may no longer do what it did.
pub const FAR: f32 = 0.1;
/// The furthest a hand is moved by hand, each way.
pub const MOST: f32 = 0.25;
/// A foot lower than this in the floor is seen.
const SUNK: f32 = 0.02;
const FPS: f32 = 30.0;

pub const HANDS: [&str; 2] = ["left hand", "right hand"];

/// Parts of the body a hand can be on.
pub const PLACES: [&str; 8] = ["left thigh", "right thigh", "left lower leg", "right lower leg", "hips", "belly", "chest", "head"];

/// Said after a place: the hand is laid on it only when the clip brings it near.
const NEAR: &str = " when near";

/// A place from its words, and whether only when near.
pub fn touch(words: &str) -> Option<(usize, bool)> {
    let words = words.trim().to_lowercase();
    let near = words.ends_with(NEAR);
    let place = words.strip_suffix(NEAR).unwrap_or(&words);
    Some((PLACES.iter().position(|p| *p == place)?, near))
}

/// What a person or an agent decided about one clip. What isn't here is as the clip has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipRules {
    /// By hand: what it touches, like "left thigh" or "left thigh when near"; null: nothing,
    /// whatever the clip says.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub touch: BTreeMap<String, Option<String>>,
    /// By hand: moved this far out from the middle of the body, up and forward, in metres on
    /// a body 1.7 m tall.
    #[serde(default, rename = "move", skip_serializing_if = "BTreeMap::is_empty")]
    pub shift: BTreeMap<String, [f32; 3]>,
}

impl ClipRules {
    pub fn is_empty(&self) -> bool {
        self.touch.is_empty() && self.shift.is_empty()
    }

    /// How far a hand is moved, within reason.
    pub fn moved(&self, hand: &str) -> [f32; 3] {
        self.shift.get(hand).map_or([0.0; 3], |m| m.map(|x| if x.is_finite() { x.clamp(-MOST, MOST) } else { 0.0 }))
    }

    /// Move a hand so far (no way at all: as it was), kept to the millimetre.
    pub fn set_moved(&mut self, hand: &str, by: [f32; 3]) {
        let by = by.map(|x| (x.clamp(-MOST, MOST) * 1000.0).round() / 1000.0);
        if by == [0.0; 3] {
            self.shift.remove(hand);
        } else {
            self.shift.insert(hand.into(), by);
        }
    }
}

/// By clip.
pub type Motion = BTreeMap<String, ClipRules>;

/// What hands touch in the clips that come with Wundur: the left one, then the right.
const MADE: [(&str, [Option<&str>; 2]); 5] = [
    ("Sit down", [Some("left thigh when near"), Some("right thigh when near")]),
    ("Sitting", [Some("left thigh"), Some("right thigh")]),
    ("Sitting, upright", [Some("left thigh"), Some("right thigh")]),
    ("Get up", [Some("left thigh when near"), Some("right thigh when near")]),
    ("On the phone", [None, Some("head")]),
];

/// What each hand touches in a clip, as the clip has it.
pub fn made(clip: &str) -> [Option<&'static str>; 2] {
    MADE.iter().find(|m| m.0 == clip).map_or([None; 2], |m| m.1)
}

/// What each hand touches in a clip: as the character says, or else as the clip has it.
pub fn touches(clip: &str, rules: Option<&ClipRules>) -> [Option<(usize, bool)>; 2] {
    std::array::from_fn(|i| {
        let usual = made(clip)[i].and_then(touch);
        match rules.and_then(|r| r.touch.get(HANDS[i])) {
            Some(Some(own)) => touch(own).or(usual),
            Some(None) => None,
            None => usual,
        }
    })
}

/// How one hand is moved from where the clip has it.
#[derive(Clone, Copy, Debug, Default)]
struct Arm {
    by: Vec3,
    /// The elbow, round the line from the shoulder to the hand.
    swing: f32,
}

/// What is changed at one moment.
#[derive(Clone, Copy, Debug, Default)]
struct Change {
    lift: f32,
    feet: [f32; 2],
    arms: [Arm; 2],
}

impl Change {
    fn add(self, o: Change, k: f32) -> Change {
        let arm = |i: usize| Arm { by: self.arms[i].by + o.arms[i].by * k, swing: self.arms[i].swing + o.arms[i].swing * k };
        Change { lift: self.lift + o.lift * k, feet: [0, 1].map(|i| self.feet[i] + o.feet[i] * k), arms: [arm(0), arm(1)] }
    }
}

/// One arm at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// How deep the hand or forearm was inside the body, and is now, in metres.
    pub was: f32,
    pub is: f32,
    /// In which of [`PLACES`] (more of them: the floor).
    pub inside: usize,
    /// How far the hand was moved to fit, besides what was asked for.
    pub moved: f32,
    /// How far it is from what it should touch.
    pub apart: f32,
}

/// One moment of a clip, gone through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    pub time: f32,
    pub hands: [Hand; 2],
    /// How far the lower foot is under the floor (below zero), before and now; above it only
    /// where it stands.
    pub feet: [f32; 2],
}

impl Moment {
    /// Whether something is still wrong, or was put right by moving a hand a long way.
    pub fn flagged(&self) -> bool {
        !self.wrong().is_empty()
    }

    /// Whether something is still wrong, not only moved far.
    pub fn amiss(&self) -> bool {
        self.hands.iter().any(|h| h.is > DEEP || h.apart > 0.02) || self.feet[1] < -SUNK
    }

    /// What is to be looked at, in words; the worst of it first.
    pub fn wrong(&self) -> Vec<String> {
        let mut all: Vec<(f32, String)> = vec![];
        for (h, name) in self.hands.iter().zip(HANDS) {
            let cm = |x: f32| format!("{:.1} cm", x * 100.0);
            if h.is > DEEP {
                all.push((1.0 + h.is, format!("{name} {} inside the {}", cm(h.is), PLACES.get(h.inside).unwrap_or(&"floor"))));
            }
            if h.apart > 0.02 {
                all.push((0.5 + h.apart, format!("{name} {} short of what it should touch", cm(h.apart))));
            }
            if h.moved > FAR {
                all.push((h.moved, format!("{name} moved {} to fit", cm(h.moved))));
            }
        }
        if self.feet[1] < -SUNK {
            all.push((0.4, format!("a foot {:.1} cm under the floor", -self.feet[1] * 100.0)));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().map(|x| x.1).collect()
    }

    fn how_bad(&self) -> f32 {
        self.hands.iter().map(|h| h.is * 10.0 + h.apart * 2.0 + h.moved).fold(-self.feet[1].min(0.0), f32::max)
    }
}

/// A clip made to fit one body.
#[derive(Clone, Debug, Default)]
pub struct Fitted {
    long: f32,
    changes: Vec<Change>,
    pub moments: Vec<Moment>,
}

impl Fitted {
    /// Tells it from another.
    pub(crate) fn id(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        for c in &self.changes {
            [c.lift, c.feet[0], c.feet[1], c.arms[0].swing, c.arms[1].swing].map(f32::to_bits).hash(&mut h);
            c.arms.iter().for_each(|a| a.by.to_array().map(f32::to_bits).hash(&mut h));
        }
        h.finish()
    }

    fn at(&self, time: f32) -> Change {
        let n = self.changes.len();
        if n == 0 {
            return Change::default();
        }
        let x = (time / self.long.max(1e-3) * (n - 1) as f32).clamp(0.0, (n - 1) as f32);
        let i = x as usize;
        let (a, b) = (self.changes[i], self.changes[(i + 1).min(n - 1)]);
        a.add(a, -x.fract()).add(b, x.fract())
    }

    /// Runs of flagged moments: from, until, and the worst of them. What is still wrong and
    /// what was only moved far are runs of their own.
    pub fn flags(&self) -> Vec<(f32, f32, Moment)> {
        let runs = |amiss: bool| {
            let mut out: Vec<(f32, f32, Moment)> = vec![];
            for m in self.moments.iter().filter(|m| m.flagged() && m.amiss() == amiss) {
                // One a few frames after another is the same one.
                match out.last_mut().filter(|r| m.time - r.1 < 0.25) {
                    Some(run) => {
                        run.1 = m.time;
                        if m.how_bad() > run.2.how_bad() {
                            run.2 = *m;
                        }
                    }
                    None => out.push((m.time, m.time, *m)),
                }
            }
            out
        };
        // Those still wrong last, so they are drawn over the others.
        [runs(false), runs(true)].concat()
    }
}

/// Where the hands are in a pose, to take hold of them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held {
    pub hands: [Vec3; 2],
    turn: Quat,
    tall: f32,
}

impl Held {
    /// A way in the world as a [`ClipRules::shift`] of a hand.
    pub fn shift(&self, side: usize, by: Vec3) -> [f32; 3] {
        let v = self.turn.inverse() * by * 1.7 / self.tall.max(0.1);
        [if side == 0 { v.x } else { -v.x }, v.y, v.z]
    }
}

/// Where and how each joint is in the world.
pub(crate) type World = Vec<(Vec3, Quat)>;

/// A point of the body and what it moves with.
#[derive(Clone, Copy)]
struct Point {
    at: Vec3,
    out: Vec3,
    /// How thick what is worn over it is.
    thick: f32,
    bones: [u16; 4],
    weights: [f32; 4],
    place: usize,
}

impl Point {
    fn now(&self, skin: &[(Quat, Vec3)]) -> (Vec3, Vec3) {
        let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
        for (b, w) in self.bones.iter().zip(self.weights).filter(|x| x.1 > 0.0) {
            let (q, t) = skin[*b as usize];
            p += (q * self.at + t) * w;
            n += q * self.out * w;
        }
        (p, n)
    }
}

/// Joints from the one that swings to the one that is placed.
#[derive(Clone, Copy)]
struct Limb {
    joints: [usize; 3],
}

/// The body as something to bump into: as it is shaped and dressed now.
pub struct Solid {
    body: Vec<Point>,
    /// By side: points on the hand, then on the forearm.
    hands: [Vec<Point>; 2],
    fores: [Vec<Point>; 2],
    feet: [Vec<Point>; 2],
    arms: [Limb; 2],
    legs: [Limb; 2],
    parents: Vec<Option<usize>>,
    rest: World,
    hips: usize,
    tall: f32,
}

impl Solid {
    fn new(h: &Human) -> Solid {
        let names: Vec<&str> = h.joint_names().collect();
        let find = |n: String| names.iter().position(|x| *x == format!("mixamorig:{n}")).expect("a joint of the body");
        let limb = |side: &str, of: [&str; 3]| Limb { joints: of.map(|n| find(format!("{side}{n}"))) };
        let sides = ["Left", "Right"];
        let has = |b: u16, n: &str| names[b as usize].contains(n);
        let mut s = Solid {
            body: vec![],
            hands: Default::default(),
            fores: Default::default(),
            feet: Default::default(),
            arms: sides.map(|s| limb(s, ["Arm", "ForeArm", "Hand"])),
            legs: sides.map(|s| limb(s, ["UpLeg", "Leg", "Foot"])),
            parents: (0..names.len()).map(|i| h.parent(i)).collect(),
            rest: h.rest().iter().map(|r| (r.at, r.turn)).collect(),
            hips: find("Hips".into()),
            tall: h.height(),
        };
        let (points, thick) = h.surface();
        let mut faces = 0;
        for ((at, out, bones, w), thick) in points.into_iter().zip(thick) {
            let share = |f: &dyn Fn(u16) -> bool| bones.iter().zip(w).filter(|x| f(*x.0)).map(|x| x.1).sum::<f32>();
            let mut p = Point { at, out, thick, bones, weights: w, place: 4 };
            for (i, side) in sides.iter().enumerate() {
                let mine = |b: u16, n: &str| has(b, side) && has(b, n);
                if share(&|b| mine(b, "Hand")) > 0.7 {
                    s.hands[i].push(p);
                } else if share(&|b| mine(b, "ForeArm")) > 0.75 {
                    s.fores[i].push(p);
                } else if share(&|b| mine(b, "Foot") || mine(b, "Toe")) > 0.6 {
                    s.feet[i].push(p);
                }
            }
            if share(&|b| has(b, "Arm") || has(b, "Hand") || has(b, "Shoulder")) > 0.12 || share(&|b| has(b, "Foot") || has(b, "Toe")) > 0.5 {
                continue;
            }
            let most = bones.iter().zip(w).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |x| *x.0);
            let n = names[most as usize].trim_start_matches("mixamorig:");
            p.place = match n {
                "LeftUpLeg" => 0,
                "RightUpLeg" => 1,
                "LeftLeg" => 2,
                "RightLeg" => 3,
                "Hips" => 4,
                "Spine" => 5,
                "Spine1" | "Spine2" => 6,
                _ => 7,
            };
            // Faces are made of far more points than hands need.
            faces += (p.place == 7) as usize;
            if p.place != 7 || faces % 6 == 0 {
                s.body.push(p);
            }
        }
        let thin = |of: &mut Vec<Point>, n: usize| {
            let step = (of.len() / n).max(1);
            *of = of.iter().copied().step_by(step).collect();
        };
        s.hands.iter_mut().for_each(|h| thin(h, 90));
        s.fores.iter_mut().for_each(|h| thin(h, 40));
        s.feet.iter_mut().for_each(|h| thin(h, 90));
        s
    }

    fn skin(&self, w: &World) -> Vec<(Quat, Vec3)> {
        w.iter().zip(&self.rest).map(|((p, q), (at, turn))| (*q * turn.inverse(), *p - *q * (turn.inverse() * *at))).collect()
    }

    /// Everything under a joint goes along with it.
    fn carry(&self, w: &mut World, from: usize, was: (Vec3, Quat)) {
        let now = w[from];
        let turn = now.1 * was.1.inverse();
        let mut under = vec![false; w.len()];
        under[from] = true;
        for i in from + 1..w.len() {
            if self.parents[i].is_some_and(|p| under[p]) {
                under[i] = true;
                w[i] = (now.0 + turn * (w[i].0 - was.0), (turn * w[i].1).normalize());
            }
        }
    }

    /// Move a limb's end by so much, its middle swung round; the end faces as it did.
    fn reach(&self, w: &mut World, limb: Limb, by: Vec3, swing: f32) {
        if by.length_squared() < 1e-10 && swing.abs() < 1e-5 {
            return;
        }
        let [a, b, c] = limb.joints;
        let (root, mid, end) = (w[a].0, w[b].0, w[c].0);
        let (l1, l2) = (root.distance(mid), mid.distance(end));
        let was = (end - root).normalize_or(Vec3::NEG_Y);
        let to = end + by - root;
        // Never further than it is, or nearly straight: a locked elbow pops.
        let far = to.length().clamp((l1 - l2).abs() + 0.01, ((l1 + l2) * 0.998).max(end.distance(root)));
        let now = to.normalize_or(was);
        let bent = mid - root - was * was.dot(mid - root);
        let side = if bent.length() > 0.004 { bent.normalize() } else { (w[a].1 * Vec3::Z).reject_from(was).normalize_or(was.any_orthonormal_vector()) };
        let new_side = Quat::from_axis_angle(now, swing) * (Quat::from_rotation_arc(was, now) * side);
        let along = (l1 * l1 - l2 * l2 + far * far) / (2.0 * far);
        let out = (l1 * l1 - along * along).max(0.0).sqrt();
        let (new_mid, new_end) = (root + now * along + new_side * out, root + now * far);
        let frame = |dir: Vec3, side: Vec3, axis: Vec3| {
            let x = dir.normalize_or(Vec3::Y);
            let z = side.cross(axis).normalize_or(x.any_orthonormal_vector());
            Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
        };
        let turn = |d0: Vec3, d1: Vec3| frame(d1, new_side, now) * frame(d0, side, was).inverse();
        let hand = w[c];
        w[a].1 = (turn(mid - root, new_mid - root) * w[a].1).normalize();
        w[b] = (new_mid, (turn(end - mid, new_end - new_mid) * w[b].1).normalize());
        w[c] = (new_end, hand.1);
        self.carry(w, c, hand);
    }

    fn change(&self, w: &mut World, c: &Change) {
        self.ground(w, c);
        for i in 0..2 {
            self.reach(w, self.arms[i], c.arms[i].by, c.arms[i].swing);
        }
    }

    fn ground(&self, w: &mut World, c: &Change) {
        w.iter_mut().for_each(|j| j.0.y += c.lift);
        for i in 0..2 {
            self.reach(w, self.legs[i], Vec3::Y * c.feet[i], 0.0);
        }
    }

    /// How low a foot's sole is.
    fn sole(&self, skin: &[(Quat, Vec3)], side: usize) -> f32 {
        self.feet[side].iter().map(|p| { let (at, out) = p.now(skin); at.y - p.thick * (-out.y).max(0.0) }).fold(f32::MAX, f32::min)
    }
}

/// The body at one moment, near the arms.
struct Around<'a> {
    solid: &'a Solid,
    floor: bool,
    /// Lowest first.
    at: Vec<(Vec3, Vec3, f32, usize)>,
}

/// Where a point is against the body: how deep in it, the way out, and what it is in.
#[derive(Clone, Copy)]
struct Hit {
    deep: f32,
    out: Vec3,
    place: usize,
}

const FLOOR: usize = PLACES.len();

impl<'a> Around<'a> {
    fn new(solid: &'a Solid, w: &World, floor: bool) -> Around<'a> {
        let skin = solid.skin(w);
        let mut at: Vec<_> = solid.body.iter().map(|p| { let (at, out) = p.now(&skin); (at, out, p.thick, p.place) }).collect();
        at.sort_unstable_by(|a, b| a.0.y.total_cmp(&b.0.y));
        Around { solid, floor, at }
    }

    /// The nearest of the body to a point, or of one place on it, nearer than `far`.
    fn nearest<'b>(&'b self, p: Vec3, only: Option<usize>, far: f32) -> Option<&'b (Vec3, Vec3, f32, usize)> {
        let mut best = (far * far, None);
        // Up from its height, then down, until height alone is further than the best.
        let from = self.at.partition_point(|b| b.0.y < p.y);
        let (below, above) = self.at.split_at(from);
        let mut look = |b: &'b (Vec3, Vec3, f32, usize)| {
            if (b.0.y - p.y).powi(2) >= best.0 {
                return false;
            }
            let d = b.0.distance_squared(p);
            if d < best.0 && only.is_none_or(|o| b.3 == o) {
                best = (d, Some(b));
            }
            true
        };
        above.iter().take_while(|b| look(b)).for_each(drop);
        below.iter().rev().take_while(|b| look(b)).for_each(drop);
        best.1
    }

    fn hit(&self, p: Vec3, thick: f32) -> Hit {
        let mut hit = Hit { deep: if self.floor { thick - p.y } else { f32::MIN }, out: Vec3::Y, place: FLOOR };
        if let Some((at, out, over, place)) = self.nearest(p, None, 0.11) {
            let deep = over + thick - (p - *at).dot(*out);
            if deep > hit.deep {
                hit = Hit { deep, out: *out, place: *place };
            }
        }
        hit
    }

    /// The deepest of some points: where along them it is, too.
    fn deepest(&self, points: &[Point], skin: &[(Quat, Vec3)]) -> (Hit, Vec3) {
        let mut worst = (Hit { deep: f32::MIN, out: Vec3::Y, place: FLOOR }, Vec3::ZERO);
        for p in points {
            let (at, _) = p.now(skin);
            let h = self.hit(at, p.thick);
            if h.deep > worst.0.deep {
                worst = (h, at);
            }
        }
        worst
    }

    /// How deep a whole arm is in the body.
    fn arm(&self, side: usize, w: &World) -> (f32, usize) {
        let skin = self.solid.skin(w);
        let (a, b) = (self.deepest(&self.solid.hands[side], &skin).0, self.deepest(&self.solid.fores[side], &skin).0);
        let worst = if a.deep > b.deep { a } else { b };
        (worst.deep.max(0.0), worst.place)
    }

    /// A hand's nearest point to a place: how far it is from touching it, and the way out.
    fn gap(&self, side: usize, skin: &[(Quat, Vec3)], place: usize) -> Option<(f32, Vec3)> {
        // Closer than the body's points are to each other is over the place, not beside it.
        const BESIDE: f32 = 0.02;
        let of = self.solid.hands[side].iter().filter_map(|p| {
            let (at, _) = p.now(skin);
            let (b, out, over, _) = self.nearest(at, Some(place), f32::MAX)?;
            let v = at - *b;
            let up = v.dot(*out) - over - p.thick;
            let side = v.reject_from_normalized(out.normalize_or(Vec3::Y));
            let off = side.length() - BESIDE;
            // Behind a place but far from it is on the other side of the body, not in it.
            if up <= 0.0 && off <= 0.0 && v.length() < 0.09 {
                return Some((up, *out));
            }
            let way = *out * up.max(0.0) + side.normalize_or_zero() * off.max(0.0);
            Some((if up < -0.09 { v.length() } else { way.length() }, way.normalize_or(*out)))
        });
        of.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Move the arms until they are out of the body and where they should touch it.
    fn settle(&self, w: &World, from: [Arm; 2], rules: &[Option<(usize, bool)>; 2], together: f32, most: [f32; 2], rounds: usize) -> [Arm; 2] {
        let mut arms = from;
        for _ in 0..rounds {
            let mut still = true;
            let mut push = [Vec3::ZERO; 2];
            for i in 0..2 {
                let mut now = w.clone();
                self.solid.reach(&mut now, self.solid.arms[i], arms[i].by, arms[i].swing);
                let skin = self.solid.skin(&now);
                if let Some((place, near)) = rules[i] {
                    let held = self.solid.skin(w);
                    let on = if near { self.gap(i, &held, place).map_or(0.0, |g| 1.0 - ((g.0 - 0.03) / 0.07).clamp(0.0, 1.0)) } else { 1.0 };
                    if on > 0.0
                        && let Some((gap, out)) = self.gap(i, &skin, place).filter(|g| g.0 > 0.0015)
                    {
                        push[i] -= out * gap * on * 0.8;
                        still = false;
                    }
                }
                let (hit, _) = self.deepest(&self.solid.hands[i], &skin);
                if hit.deep > 0.0005 {
                    push[i] += hit.out * hit.deep;
                    still = false;
                }
                let (hit, at) = self.deepest(&self.solid.fores[i], &skin);
                if hit.deep > 0.0005 {
                    still = false;
                    let [root, elbow, wrist] = self.solid.arms[i].joints.map(|j| now[j].0);
                    let s = ((at - elbow).dot(wrist - elbow) / elbow.distance_squared(wrist)).clamp(0.0, 1.0);
                    // Near the elbow it swings out; near the wrist the hand has to go along.
                    let axis = (wrist - root).normalize_or(Vec3::Y);
                    let arm = (elbow - root).reject_from(axis);
                    let round = axis.cross(arm);
                    let by = hit.out * hit.deep;
                    if arm.length() > 0.02 {
                        arms[i].swing = (arms[i].swing + (by.dot(round) / arm.length_squared() * (1.0 - s * 0.5)).clamp(-0.25, 0.25)).clamp(-1.2, 1.2);
                    }
                    push[i] += by * (0.25 + 0.75 * s);
                }
            }
            // Hands on one thing stay together.
            let both = if push[0].dot(push[1]) > 0.0 { if push[0].length() > push[1].length() { push[0] } else { push[1] } } else { push[0] + push[1] };
            for i in 0..2 {
                arms[i].by = (arms[i].by + push[i].lerp(both, together)).clamp_length_max(most[i]);
            }
            if still {
                break;
            }
        }
        arms
    }
}

/// Each value the mean of those round it, weighted by how near they are: `wide` frames.
fn smooth(of: &[Change], wide: impl Fn(usize) -> f32, loops: bool) -> Vec<Change> {
    let n = of.len() as i32;
    (0..n)
        .map(|i| {
            let wide = wide(i as usize);
            let reach = (wide * 2.5).ceil() as i32;
            let (mut sum, mut all) = (Change::default(), 0.0);
            for d in -reach..=reach {
                // The last is the first again.
                let j = if loops && n > 1 { (i + d).rem_euclid(n - 1) } else { (i + d).clamp(0, n - 1) };
                let k = (-0.5 * (d as f32 / wide).powi(2)).exp();
                sum = sum.add(of[j as usize], k);
                all += k;
            }
            Change::default().add(sum, 1.0 / all)
        })
        .collect()
}

/// `each` of `0..n`, on all the processor's cores.
pub(crate) fn all<T: Send>(n: usize, each: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).min(n.max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, T)> = std::thread::scope(|s| {
        let work = || {
            let mut mine = vec![];
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    return mine;
                }
                mine.push((i, each(i)));
            }
        };
        let hands: Vec<_> = (0..cores).map(|_| s.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

impl Human {
    pub(crate) fn world(&self, set: &[Option<Trs>]) -> World {
        let mut w: World = vec![];
        for i in 0..self.rest().len() {
            let nd = &self.model.nodes[node_of(i)];
            let (p, q) = set.get(node_of(i)).copied().flatten().map_or((nd.translation, nd.rotation), |t| (t.0, t.1));
            let (at, turn) = self.parent(i).map_or((Vec3::ZERO, Quat::IDENTITY), |p| w[p]);
            w.push((at + turn * p, (turn * q).normalize()));
        }
        w
    }

    fn unworld(&self, w: &World) -> Vec<Option<Trs>> {
        let mut set = vec![None; w.len() + 1];
        for (i, (p, q)) in w.iter().enumerate() {
            let (at, turn) = self.parent(i).map_or((Vec3::ZERO, Quat::IDENTITY), |p| w[p]);
            set[node_of(i)] = Some((turn.inverse() * (*p - at), (turn.inverse() * *q).normalize(), Vec3::ONE));
        }
        set
    }

    /// How a clip that goes somewhere walks, in each of `n` moments of it: how far the left thigh is
    /// forward of straight down, how far the knee bends, how far the trunk leans and the head tips
    /// forward (degrees), how high the hips are (in lengths of the leg), and how much faster or
    /// slower than its speed the foot on the floor goes (a share of it, the same in each).
    pub fn gait(&self, clips: &Clips, clip: usize, n: usize) -> Vec<[f32; 6]> {
        let at = |n: &str| self.joint(&format!("mixamorig:{n}")).expect("a joint of the body");
        let (hips, thigh, knee, foot, toe, neck, head) = (at("Hips"), at("LeftUpLeg"), at("LeftLeg"), at("LeftFoot"), at("LeftToeBase"), at("Neck"), at("Head"));
        let long = clips.list()[clip].1;
        let rest = self.rest();
        let leg = rest[thigh].at.distance(rest[knee].at) + rest[knee].at.distance(rest[foot].at);
        let w: Vec<World> = (0..=n).map(|i| self.world(&clips.pose(self, clip, long * i as f32 / n as f32))).collect();
        let ahead = |v: Vec3| v.z.atan2(v.y.abs()).to_degrees();
        // How fast the toe goes back while it bears the weight.
        let mut back: Vec<f32> = (0..n).filter(|i| w[*i][toe].0.y < rest[toe].at.y + 0.02 && w[i + 1][toe].0.y < rest[toe].at.y + 0.02).map(|i| (w[i][toe].0.z - w[i + 1][toe].0.z) * n as f32 / long).collect();
        back.sort_by(f32::total_cmp);
        let speed = clips.speed(self, clip).unwrap_or(0.0);
        let slip = if back.is_empty() || speed == 0.0 { 0.0 } else { back[back.len() / 2] / speed - 1.0 };
        w[..n].iter().map(|w| {
            let (t, s) = (w[knee].0 - w[thigh].0, w[foot].0 - w[knee].0);
            let face = w[head].1 * rest[head].turn.inverse() * Vec3::Z;
            [ahead(t), t.angle_between(s).to_degrees(), ahead(w[neck].0 - w[hips].0), (-face.y).atan2(face.z).to_degrees(), w[hips].0.y / leg, slip]
        }).collect()
    }

    /// How much of a clip each hand spends within `far` of a place: to find what it is meant to touch.
    pub fn beside(&self, clips: &Clips, clip: usize, far: f32) -> [[f32; PLACES.len()]; 2] {
        let solid = Solid::new(self);
        let long = clips.list()[clip].1;
        let n = (long * 10.0) as usize + 2;
        let each = all(n, |i| {
            let w = self.world(&clips.pose(self, clip, long * i as f32 / (n - 1) as f32));
            let (skin, a) = (solid.skin(&w), Around::new(&solid, &w, false));
            [0, 1].map(|s| std::array::from_fn::<f32, { PLACES.len() }, _>(|p| a.gap(s, &skin, p).is_some_and(|g| g.0 < far) as u8 as f32))
        });
        [0, 1].map(|s| std::array::from_fn(|p| each.iter().map(|e| e[s][p]).sum::<f32>() / n as f32))
    }

    /// Go through a clip and make it fit this body and what it wears.
    pub fn fit_clip(&self, clips: &Clips, clip: usize, rules: Option<&ClipRules>) -> Fitted {
        self.fit_on(&self.solid(), clips, clip, rules)
    }

    /// This body, for going through many clips on it.
    pub fn solid(&self) -> Solid {
        Solid::new(self)
    }

    pub fn fit_on(&self, solid: &Solid, clips: &Clips, clip: usize, rules: Option<&ClipRules>) -> Fitted {
        let Some((name, long)) = clips.list().into_iter().nth(clip) else { return Fitted::default() };
        let touch = touches(&name, rules);
        let n = (long * FPS).round().max(1.0) as usize + 1;
        let time = |i: usize| long * i as f32 / (n - 1) as f32;
        let worlds: Vec<World> = all(n, |i| self.world(&clips.pose(self, clip, time(i))));
        let (first, last) = (&worlds[0], &worlds[n - 1]);
        let loops = n > 8 && first.iter().zip(last).all(|(a, b)| a.0.distance(b.0) < 0.02);

        // The floor first: it moves the legs, which hands may be on.
        let soles: Vec<[f32; 2]> = worlds.iter().map(|w| { let s = solid.skin(w); [0, 1].map(|i| solid.sole(&s, i)) }).collect();
        // Swimmers have none.
        let floor = soles.iter().flatten().all(|y| *y > -0.2);
        let stands = |i: usize, side: usize| {
            let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
            let foot = solid.legs[side].joints[2];
            let speed = worlds[a][foot].0.distance(worlds[b][foot].0) / (time(b) - time(a)).max(1e-3);
            floor && soles[i][side].abs() < 0.05 && speed < 0.3
        };
        let mut changes: Vec<Change> = (0..n)
            .map(|i| {
                let on: Vec<f32> = (0..2).filter(|s| stands(i, *s)).map(|s| soles[i][s]).collect();
                let lift = if on.is_empty() { 0.0 } else { -on.iter().copied().fold(f32::MAX, f32::min) };
                Change { lift: lift.clamp(-0.03, 0.03), ..Default::default() }
            })
            .collect();
        changes = smooth(&changes, |_| 4.0, loops);
        for (i, c) in changes.iter_mut().enumerate() {
            c.feet = [0, 1].map(|s| {
                let low = soles[i][s] + c.lift;
                if (floor && low < 0.0) || stands(i, s) { (-low).clamp(-0.04, 0.12) } else { 0.0 }
            });
        }
        let feet = smooth(&changes, |_| 1.5, loops);
        changes.iter_mut().zip(feet).for_each(|(c, f)| c.feet = f.feet);
        let stood: Vec<World> = worlds.iter().zip(&changes).map(|(w, c)| { let mut w = w.clone(); solid.ground(&mut w, c); w }).collect();
        // Hands close to each other hold one thing, or each other.
        let [l, r] = solid.arms.map(|a| a.joints[2]);
        let together = |w: &World| 1.0 - ((w[l].0.distance(w[r].0) - 0.14) / 0.1).clamp(0.0, 1.0);
        let own = HANDS.map(|h| rules.map_or([0.0; 3], |r| r.moved(h)));
        // One that must touch something goes as far as that is.
        let most = [0, 1].map(|i| if matches!(touch[i], Some((_, false))) { 0.6 } else { 0.25 + Vec3::from_array(own[i]).length() });
        let shift = |w: &World, i: usize| {
            let by = Vec3::from_array(own[i]) * solid.tall / 1.7;
            let turn = w[solid.hips].1 * solid.rest[solid.hips].1.inverse();
            turn * Vec3::new(if i == 0 { by.x } else { -by.x }, by.y, by.z)
        };
        let around: Vec<Around> = all(n, |i| Around::new(solid, &stood[i], floor));
        let solve = |from: &[Change], rounds: usize| -> Vec<Change> { all(n, |i| Change { arms: around[i].settle(&stood[i], from[i].arms, &touch, together(&stood[i]), most, rounds), ..from[i] }) };
        let start: Vec<Change> = (0..n).map(|i| Change { arms: [0, 1].map(|s| Arm { by: shift(&stood[i], s), swing: 0.0 }), ..changes[i] }).collect();
        let keep = |arms: Vec<Change>| arms.into_iter().zip(&changes).map(|(a, c)| Change { arms: a.arms, ..*c }).collect::<Vec<_>>();
        // Each moment by itself, then evened out over time; what that puts back inside is
        // moved out once more, and evened out a little.
// Where hands are nearly still the least jump is seen, and evening out costs nothing;
        // where they are fast it would put them back inside.
        let calm: Vec<f32> = (0..n)
            .map(|i| {
                let (a, b) = (&worlds[i.saturating_sub(1)], &worlds[(i + 1).min(n - 1)]);
                let dt = (time((i + 1).min(n - 1)) - time(i.saturating_sub(1))).max(1e-3);
                let fast = [l, r].iter().map(|h| (b[*h].0 - b[solid.hips].0).distance(a[*h].0 - a[solid.hips].0) / dt).fold(0.0, f32::max);
                1.0 - ((fast - 0.08) / 0.2).clamp(0.0, 1.0)
            })
            .collect();
        let still: Vec<f32> = (0..n).map(|i| calm[i.saturating_sub(4)..(i + 5).min(n)].iter().copied().fold(1.0, f32::min)).collect();
        let one = keep(smooth(&solve(&start, 10), |_| 3.0, loops));
        let two = keep(smooth(&solve(&one, 8), |i| 1.2 + 2.0 * still[i], loops));
        let changes = keep(smooth(&solve(&two, 4), |i| 0.6 + 1.6 * still[i], loops));

        let moments = all(n, |i| {
            let before = Around::new(solid, &worlds[i], floor);
            let mut w = stood[i].clone();
            for s in 0..2 {
                solid.reach(&mut w, solid.arms[s], changes[i].arms[s].by, changes[i].arms[s].swing);
            }
            let low = solid.skin(&w);
            let hands = [0, 1].map(|s| {
                let ((was, place), (is, now)) = (before.arm(s, &worlds[i]), around[i].arm(s, &w));
                let hand = solid.arms[s].joints[2];
                let apart = touch[s].filter(|t| !t.1).and_then(|t| around[i].gap(s, &low, t.0)).map_or(0.0, |g| g.0.max(0.0));
                Hand { was, is, inside: if is > DEEP { now } else { place }, moved: w[hand].0.distance(stood[i][hand].0 + shift(&stood[i], s)), apart }
            });
            let foot = |of: [f32; 2]| { let m = of[0].min(of[1]); if (floor && m < 0.0) || stands(i, 0) || stands(i, 1) { m } else { 0.0 } };
            Moment { time: time(i), hands, feet: [foot(soles[i]), foot([solid.sole(&low, 0), solid.sole(&low, 1)])] }
        });
        Fitted { long, changes, moments }
    }

    pub fn held(&self, scene: &Scene) -> Held {
        let at = |n: &str| self.joint(&format!("mixamorig:{n}")).map(|j| (j, scene.world[node_of(j)]));
        let hands = ["Left", "Right"].map(|s| {
            let [a, b] = ["Hand", "HandMiddle1"].map(|n| at(&format!("{s}{n}")).map_or(Vec3::ZERO, |x| x.1.w_axis.truncate()));
            (a + b) * 0.5
        });
        let turn = at("Hips").map_or(Quat::IDENTITY, |(j, m)| m.to_scale_rotation_translation().1 * self.rest()[j].turn.inverse());
        Held { hands, turn, tall: self.height() }
    }

    /// `time` seconds into a clip that was made to fit.
    pub fn pose_fitted(&self, clips: &Clips, clip: usize, time: f32, fitted: &Fitted) -> Scene {
        self.posed(&self.swinging(self.fitted(clips, clip, time, fitted), clips, clip, time, Some(fitted)))
    }

    pub(crate) fn fitted(&self, clips: &Clips, clip: usize, time: f32, fitted: &Fitted) -> Vec<Option<Trs>> {
        let mut w = self.world(&clips.pose(self, clip, time));
        let find = |n: String| self.joint(&format!("mixamorig:{n}")).expect("a joint of the body");
        let limbs = |of: [&str; 3]| ["Left", "Right"].map(|s| Limb { joints: of.map(|n| find(format!("{s}{n}"))) });
        let solid = Solid {
            body: vec![],
            hands: Default::default(),
            fores: Default::default(),
            feet: Default::default(),
            arms: limbs(["Arm", "ForeArm", "Hand"]),
            legs: limbs(["UpLeg", "Leg", "Foot"]),
            parents: (0..w.len()).map(|i| self.parent(i)).collect(),
            rest: vec![],
            hips: 0,
            tall: 0.0,
        };
        solid.change(&mut w, &fitted.at(time));
        self.unworld(&w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterDoc, Settings};

    fn named(clips: &Clips, name: &str) -> usize {
        clips.list().iter().position(|c| c.0 == name).unwrap()
    }

    fn wide() -> Settings {
        Settings::default().with("hips", 1.0).with("thighs", 1.0).with("weight", 0.7)
    }

    #[test]
    fn words_are_read_and_unknown_ones_leave_it_as_it_was() {
        assert_eq!((touch("Left thigh"), touch("belly when near"), touch("wing")), (Some((0, false)), Some((5, true)), None));
        let rules = |t: Option<&str>| ClipRules { touch: [(HANDS[0].to_string(), t.map(str::to_string))].into(), ..Default::default() };
        let usual = [Some((0, false)), Some((1, false))];
        assert_eq!(touches("Sitting", None), usual);
        assert_eq!(touches("Sitting", Some(&rules(None))), [None, usual[1]]);
        assert_eq!(touches("Sitting", Some(&rules(Some("belly")))), [Some((5, false)), usual[1]]);
        assert_eq!(touches("Sitting", Some(&rules(Some("wing")))), usual);
        assert_eq!(touches("Walk", None), [None; 2]);
        // Everything made for a clip is a place, and a clip there is.
        let clips = Clips::built_in();
        for (clip, hands) in MADE {
            named(&clips, clip);
            assert!(hands.iter().flatten().all(|w| touch(w).is_some()), "{clip}");
        }
    }

    /// Hands that were inside wide thighs lie on them; the same clip on another body is worked
    /// out for that one, and one that was right is left alone.
    #[test]
    fn hands_come_out_of_the_body_and_stay_on_it_whatever_its_shape() {
        let clips = Clips::built_in();
        let worst = |f: &Fitted, g: &dyn Fn(&Hand) -> f32| f.moments.iter().flat_map(|m| m.hands).map(|h| g(&h)).fold(0.0, f32::max);
        let sit = named(&clips, "Sitting");
        let mut h = Human::new(wide());
        let f = h.fit_clip(&clips, sit, None);
        assert!(worst(&f, &|h| h.was) > 0.02, "it was wrong: {}", worst(&f, &|h| h.was));
        assert!(worst(&f, &|h| h.is) < DEEP && worst(&f, &|h| h.apart) < 0.01, "{} {}", worst(&f, &|h| h.is), worst(&f, &|h| h.apart));
        assert!(f.moments.iter().all(|m| m.feet[1].abs() < 0.005), "feet on the floor");
        h.set(Settings::default());
        let thin = h.fit_clip(&clips, sit, None);
        assert!(worst(&thin, &|h| h.is) < DEEP && worst(&thin, &|h| h.moved) < worst(&f, &|h| h.moved));
        let dance = h.fit_clip(&clips, named(&clips, "Jab"), None);
        assert!(worst(&dance, &|h| h.was) > DEEP || worst(&dance, &|h| h.moved) < 0.005);
    }

    #[test]
    fn clothes_count() {
        let clips = Clips::built_in();
        let mut h = Human::new(Settings::default());
        let walk = named(&clips, "Sitting");
        let depth = |f: &Fitted| f.moments.iter().flat_map(|m| m.hands).map(|h| h.was).fold(0.0, f32::max);
        let bare = depth(&h.fit_clip(&clips, walk, None));
        h.dress(&CharacterDoc::default().wear.with("bottom", "cortu_cargo_pants"));
        let dressed = h.fit_clip(&clips, walk, None);
        assert!(depth(&dressed) > bare + 0.005, "{} {bare}", depth(&dressed));
        assert!(dressed.moments.iter().flat_map(|m| m.hands).all(|h| h.is < DEEP + 0.002));
    }

    /// A hand moved by hand ends up that far from where it was, through the whole clip; a way
    /// on the screen is the same way in the rule; a hand told to touch what it can't is flagged.
    #[test]
    fn a_hand_goes_where_it_is_put() {
        let clips = Clips::built_in();
        let h = Human::new(Settings::default());
        let idle = named(&clips, "Sitting, talking");
        let mut rules = ClipRules::default();
        rules.set_moved(HANDS[1], [0.06, 0.0, 0.04]);
        let (plain, moved) = (h.fit_clip(&clips, idle, None), h.fit_clip(&clips, idle, Some(&rules)));
        let t = clips.list()[idle].1 * 0.2;
        let (a, b) = (h.held(&h.pose_fitted(&clips, idle, t, &plain)), h.held(&h.pose_fitted(&clips, idle, t, &moved)));
        let by = a.shift(1, b.hands[1] - a.hands[1]);
        assert!((by[0] - 0.06).abs() < 0.02 && (by[2] - 0.04).abs() < 0.02, "{by:?}");
        assert!(a.hands[0].distance(b.hands[0]) < 0.005);
        rules.set_moved(HANDS[1], [0.0002, 0.0, 0.0]);
        assert!(rules.is_empty());
        rules.touch.insert(HANDS[0].into(), Some("right lower leg".into()));
        let far = h.fit_clip(&clips, named(&clips, "Idle"), Some(&rules));
        assert!(far.flags()[0].2.wrong().iter().any(|w| w.contains("short of")), "{:?}", far.flags().first().map(|f| f.2.wrong()));
    }

    /// It never jumps: between frames a hand goes hardly faster than it did.
    #[test]
    fn it_stays_smooth_and_loops_close() {
        let clips = Clips::built_in();
        let h = Human::new(wide());
        for name in ["Sitting", "Walk", "Idle"] {
            let i = named(&clips, name);
            let f = h.fit_clip(&clips, i, None);
            let long = clips.list()[i].1;
            let n = (long * 60.0) as usize;
            let path = |fit: bool| -> Vec<[Vec3; 2]> {
                (0..=n).map(|k| { let t = long * k as f32 / n as f32; h.held(&if fit { h.pose_fitted(&clips, i, t, &f) } else { h.pose(Some((&clips, i, t))) }).hands }).collect()
            };
            let step = |p: &[[Vec3; 2]]| p.windows(2).flat_map(|w| [0, 1].map(|s| w[0][s].distance(w[1][s]))).fold(0.0, f32::max);
            let (was, is) = (path(false), path(true));
            assert!(step(&is) < step(&was) + 0.004, "{name}: {} then {}", step(&was), step(&is));
            assert!(is[0][0].distance(is[n][0]) < was[0][0].distance(was[n][0]) + 0.003, "{name}");
        }
    }
}
