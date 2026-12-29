//! Hair that grows: guide hairs from roots all over the scalp, each the way it grows there (away
//! from the parting, and round the whorl at the crown), then left to fall. They weigh something,
//! are stiff, keep off the head, the neck and the shoulders, and take up room, so they push each
//! other out. They are waved and cut last, and strips of strands are laid along them: what a game
//! can draw.

mod combed;
mod fine;
pub(crate) mod greyer;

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
    /// How much of what grows at the sides comes before the shoulders, 0 to 1: the rest goes
    /// down the back.
    pub before: f32,
    pub layers: f32,
    /// How far it stands up from the skin, in degrees, on top and at the sides, and how much body
    /// it has.
    pub lift: f32,
    pub flat: f32,
    pub body: f32,
    /// How thick hair that hangs lies on the head, on what grows under it, and how much more in front.
    pub loft: [f32; 2],
    /// How well it holds the way it was combed as it falls, 0 to 1.
    pub hold: f32,
    pub wave: f32,
    pub length: f32,
    pub uneven: f32,
    pub frizz: f32,
    /// How far its hairs are of different colours.
    pub tones: f32,
    /// How far up the sides and back are cut close.
    pub high: f32,
    /// How far up from the hairline, in degrees, the sides and the nape are cut shorter and
    /// shorter, down to nothing.
    pub taper: f32,
    /// How far tufts of it go their own ways and end where they like, 0 to 1.
    pub choppy: f32,
    /// How far short hair gathers into small pointed tufts, each its own way, length and height, 0 to 1.
    pub tufts: f32,
    /// How near the ears short hair comes: cut well round them (-1) or down to them (1).
    pub near_ears: f32,
    /// How far what is over the forehead is brushed up and back, 0 to 1.
    pub quiff: f32,
    /// How far short hair stands out all round the head, cut to one round shape ([`Cut::ball`]), 0 to 1.
    pub ball: f32,
    /// How much gel is all over it, 0 to 1, and where it was combed and gelled by hand.
    pub gel: f32,
    /// How far all of it is in spikes, and how big they are (1: as usual).
    pub spikes: f32,
    pub spike: f32,
    pub combed: crate::comb::Combed,
    /// What kind of hair it is: how tightly it curls, 0 to 1; fine (-1) or coarse (1); how many of
    /// its hairs go their own way, 0 to 1. See [`Cut::of_kind`].
    pub curl: f32,
    pub coarse: f32,
    pub wild: f32,
    /// How far it is drawn rather than photographed: few broad strokes in a few tones, instead of
    /// every hair; and how much ink there is round them.
    pub drawn: f32,
    pub inked: f32,
    /// How much of one side is shaved (their right below 0, their left above it), and how far what
    /// falls forward may lie over the face.
    pub shave: f32,
    pub over_face: f32,
    /// How far what grows in front goes across the forehead and then back beside the cheek, 0 to 1.
    pub fall: f32,
    /// How much of what hangs is a fringe, cut straight over the brows (0 to 1), and how much
    /// lower than that it ends.
    pub bangs: [f32; 2],
    /// How far what hangs gathers into solid locks, 0 to 1.
    pub bind: f32,
    /// How far those are twisted, as dreads are, 0 to 1.
    pub twist: f32,
    /// Its locks laid by hand, not grown: as this says.
    pub laid: Option<(crate::hairdo::Shape, crate::locks::Touch)>,
    /// How far its ends turn out (or in, below 0).
    pub ends: f32,
    /// A cartoon's curls: round puffs all over.
    pub puffs: bool,
    /// The hairline's softness, in degrees.
    pub edge: f32,
    /// How many strips, and how wide each is.
    pub strips: usize,
    pub wide: f32,
    pub along: usize,
    /// How many hairs lie loose, one by one, over the rest, 0 to 1.
    pub strays: f32,
    /// How finely it is made, for a closer look: 0, as light as it can be; at 1 ten times as much.
    pub fine: f32,
    /// How far it is lit in a few painted tones.
    pub toned: f32,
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

/// A lock that is solid.
#[derive(Clone)]
struct Rope {
    at: Vec<Vec3>,
    k: u32,
    /// How thick it is to each side, at its thickest.
    half: f32,
    /// How high up it grows: what is higher lies over the rest.
    over: f32,
}

impl Rope {
    fn thick(&self, t: f32) -> f32 {
        self.half * (0.5 + 0.5 * smooth(0.0, 0.2, t)) * (1.0 - 0.96 * smooth(0.55, 1.02, t).powf(2.2))
    }
}

/// A strip: its first place, how many pairs of them there are, whether it is a single hair, and a
/// number by lot that is the same for all of its lock, if that is known.
#[derive(Clone, Copy)]
pub(crate) struct Run {
    pub first: usize,
    pub rows: usize,
    pub single: bool,
    pub lock: Option<f32>,
}

/// All a head of hair is, as strips: its mesh, how far round the head each place comes down, and
/// how much light gets to it.
pub(crate) struct Strips {
    pub made: Made,
    pub comes: Vec<f32>,
    pub open: Vec<f32>,
    /// Where it is made finely: how much light gets to each place, down to none, and a number by lot.
    pub deep: Vec<Vec2>,
    pub runs: Vec<Run>,
    /// For locks laid by hand, painted: from which place on, how far down its lock each is, how much
    /// light gets there and which lock it is.
    pub laid: (usize, Vec<Vec3>),
    /// From which of its places on it grows on the face and the body, not the scalp.
    pub skin: usize,
    /// Those that are of spikes: solid, and lit so.
    pub spikes: std::ops::Range<usize>,
    /// And of the locks it gathers into.
    pub bodies: std::ops::Range<usize>,
    /// And of the curls that stand up: lit as the head is there.
    pub coils: std::ops::Range<usize>,
    /// The places of each round puff: it goes with the head as one.
    pub puffs: Vec<std::ops::Range<usize>>,
    /// What hangs long enough to lie on the shoulders.
    pub locks: Vec<crate::settle::Lock>,
    /// For those, the three of the body's positions each is by, and how much of each.
    pub on: Vec<([usize; 3], Vec3)>,
    /// What the strips show ([`N`] a side): how light, how much covered, how near the front.
    drawn: Option<[Arc<Drawn>; 2]>,
}

/// The head's hair as pictures (the whole picture, without the beard's part of it), or the
/// beard's part: see [`Sheet`].
struct Drawn {
    px: Vec<[f32; 4]>,
    /// The way hair lies on the cap or the beard, [`WAYS`] places a side.
    ways: Vec<Vec2>,
}

impl Strips {
    fn new() -> Strips {
        Strips { made: Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] }, comes: vec![], open: vec![], deep: vec![], runs: vec![], laid: (0, vec![]), skin: 0, spikes: 0..0, bodies: 0..0, coils: 0..0, puffs: vec![], locks: vec![], on: vec![], drawn: None }
    }

    /// Something of each place of the whole picture.
    fn each_px<T: Send>(&self, f: impl Fn(usize, [f32; 4]) -> T + Sync) -> Vec<T> {
        let [head, beard] = self.drawn.as_ref().expect("strips have a picture");
        over(&(0..N).collect::<Vec<_>>(), |y| {
            (0..N).map(|x| f(y * N + x, if *y < TALL && (DENSE * WIDE..COLS * WIDE).contains(&x) { beard.px[y * BEARD + x - DENSE * WIDE] } else { head.px[y * N + x] })).collect::<Vec<_>>()
        }).into_iter().flatten().collect()
    }
}

/// The last few of what is slow to make, by what it is made from.
struct Kept<K, V>(Mutex<Vec<(K, Arc<V>)>>);

impl<K: PartialEq, V> Kept<K, V> {
    const fn new() -> Self {
        Kept(Mutex::new(vec![]))
    }

    fn get(&self, by: K, make: impl FnOnce() -> V) -> Arc<V> {
        if let Some(s) = self.0.lock().unwrap().iter().find(|x| x.0 == by) {
            return s.1.clone();
        }
        let new = Arc::new(make());
        let mut last = self.0.lock().unwrap();
        last.truncate(2);
        last.insert(0, (by, new.clone()));
        new
    }
}

/// The cap's places, round it and down it, and how many those are.
const ACROSS: usize = 36;
const DOWN: usize = 10;
pub(crate) const CAPPED: usize = ACROSS * (DOWN + 1);

/// From how far pinched on hair is a spike.
const SPIKY: f32 = 0.3;

/// How high the brows are.
const BROWS: f32 = 7.44;

/// So many points a hair has as it falls.
const POINTS: usize = 22;

fn on_line(a: Vec3, b: Vec3, p: Vec3) -> Vec3 {
    let d = b - a;
    a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
}

fn flat(v: Vec3, n: Vec3) -> Vec3 {
    v - n * v.dot(n)
}

const EAR: Vec3 = Vec3::new(0.86, 7.2, 0.36);

/// Those of `lines` that nowhere reach clearly further to the side than nearly all the rest do at
/// that height.
fn within(lines: Vec<(Vec<Vec3>, u32)>) -> Vec<(Vec<Vec3>, u32)> {
    const TALL: f32 = 0.25;
    let row = |p: &Vec3| ((MIDDLE.y + 2.0 - p.y) / TALL).max(0.0) as usize;
    let mut rows: Vec<Vec<f32>> = vec![];
    for p in lines.iter().flat_map(|l| &l.0) {
        let r = row(p);
        rows.resize(rows.len().max(r + 1), vec![]);
        rows[r].push(p.x.abs());
    }
    let most: Vec<f32> = rows.into_iter().map(|mut x| {
        x.sort_by(f32::total_cmp);
        x.get(x.len() * 88 / 100).map_or(f32::MAX, |x| x + 0.1)
    }).collect();
    lines.into_iter().filter(|l| l.0.iter().all(|p| p.x.abs() < most[row(p)])).collect()
}

/// Over an ear, if it is in it: the ear itself has edges that hair would hang on.
fn past_ear(p: Vec3) -> Vec3 {
    let d = (p - EAR.with_x(p.x)) / Vec3::new(1.0, 0.4, 0.32);
    let out = EAR.x - 0.06 + 0.18 * (1.0 - d.length_squared()).max(0.0).sqrt();
    if d.length_squared() < 1.0 && p.x.abs() < out { p.with_x(out * p.x.signum()) } else { p }
}

/// Whether it is so near an ear that short hair is cut there.
pub(crate) fn in_ear(p: &Vec3) -> bool {
    ((Vec3::new(p.x.abs(), p.y, p.z) - EAR) / Vec3::new(0.24, 0.36, 0.3)).length_squared() < 1.0
}

impl Cut {
    /// The same cut on hair of another kind. A curl is a spring: it hangs shorter than it is, bears
    /// itself, and keeps its neighbours off. Coarse hair is stiff and stands away; fine hair is limp
    /// and lies flat.
    pub fn of_kind(self, curl: f32, coarse: f32, wild: f32) -> Cut {
        let short = 1.0 - 0.15 * curl;
        // Tight curls on short hair stand as they grow.
        let up = |lift: f32| (lift + 45.0 * curl) * (1.0 + 0.35 * coarse);
        Cut {
            top: self.top * short, front: self.front * short, sides: self.sides * (1.0 - 0.2 * curl), nape: self.nape * (1.0 - 0.2 * curl),
            level: self.level.map(|l| 0.35 + (l - 0.35) * (1.0 - 0.42 * curl)),
            lift: up(self.lift), flat: up(self.flat),
            body: self.body * (1.0 + 2.2 * curl + 0.9 * curl * curl) * if coarse < 0.0 { 1.0 + 0.45 * coarse } else { 1.0 + 0.8 * coarse } * (1.0 + 0.5 * wild),
            forward: self.forward * (1.0 - 0.6 * curl), across: self.across * (1.0 - 0.6 * curl), quiff: self.quiff * (1.0 - 0.6 * curl),
            // The curls are the waves.
            wave: self.wave * (1.0 - 0.6 * curl),
            uneven: self.uneven + 0.12 * curl + 0.1 * wild,
            frizz: self.frizz * (1.0 + 0.4 * coarse) + 0.9 * wild,
            // Each lock is a few curls.
            strips: (self.strips as f32 * (1.0 + 0.5 * curl)) as usize,
            wide: self.wide * (1.0 - 0.2 * curl),
            curl, coarse, wild,
            ..self
        }
    }

    /// How thick each hair is drawn (1: as usual).
    fn width(&self) -> f32 {
        1.0 + if self.coarse < 0.0 { 0.35 } else { 0.7 } * self.coarse
    }

    /// Whether this hair is drawn: of those that are strokes, few are.
    fn is_drawn(&self, k: u32) -> bool {
        self.drawn <= 0.0 || hash(k, 701) > 0.86 * self.drawn
    }

    /// Its lines as they are drawn: broader, in a few tones, with ink round them.
    fn strokes(&self, lines: Vec<Line>, more: f32, under: bool) -> Vec<Line> {
        if self.drawn <= 0.0 {
            return lines;
        }
        let tone = |l: f32| if self.puffs { 0.95 } else if l < 0.82 { 0.7 } else if l < 1.0 { 0.95 } else { 1.3 };
        lines.into_iter().flat_map(|l| {
            let half = l.half + (3.0 + more + if self.puffs { 6.0 } else { 0.0 }) * self.drawn;
            let core = Line { half, light: l.light + (tone(l.light) - l.light) * self.drawn, warm: l.warm * (1.0 - self.drawn), ..l };
            let rim = (self.inked > 0.0 && !self.puffs).then(|| Line { at: core.at.clone(), half: half + 1.3 * self.inked, light: core.light * (1.0 - 0.6 * self.inked), ..core });
            // Dark under the rest, so that no skin is seen between them.
            let deep = under.then(|| Line { at: core.at.clone(), half: half * 2.0, light: core.light.min(0.94) * if self.puffs { 1.0 } else { 0.72 }, front: 0.0, ..core });
            deep.into_iter().chain(rim).chain([core])
        }).collect()
    }

    /// How much it falls by, and how well it keeps its own shape (1: as usual).
    pub fn fibre(&self) -> crate::settle::Fibre {
        crate::settle::Fibre {
            heft: (1.0 - 0.75 * self.curl) * (1.0 + 0.15 * self.coarse),
            stiff: (if self.coarse < 0.0 { 1.0 + 0.6 * self.coarse } else { 1.0 + 1.3 * self.coarse }) * (1.0 + 0.25 * self.curl),
            thick: 0.022 + 0.04 * self.curl + 0.012 * self.coarse.max(0.0) + 0.012 * self.wild,
        }
    }

    /// How far to the side of itself (-1 to 1) a curl is, and how far to the front, `gone` along
    /// it (tenths of a metre), and how wide it is: those of one tuft turn together.
    fn curls(&self, tuft: Vec3, k: u32, gone: f32) -> (f32, f32, f32) {
        let pitch = (1.5 - 1.2 * self.curl.powf(0.6)) * (0.8 + 0.4 * tuft.y);
        let turn = (gone / pitch + tuft.x) * std::f32::consts::TAU + (0.25 + 1.2 * self.wild) * (hash(k, 161) - 0.5);
        // Straight where it comes out of the skin.
        let wide = pitch * (0.13 + 0.1 * self.curl) * smooth(0.0, 0.15, self.curl) * smooth(0.0, 0.7 - 0.55 * self.curl, gone);
        (turn.sin(), turn.cos(), wide * (0.75 + 0.5 * hash(k, 162)))
    }

    /// How much warmer (to 1) or cooler (to -1) than the rest a hair is: by itself, and as those
    /// that grow by it are.
    fn warm(&self, k: u32, by: f32) -> f32 {
        self.tones * (1.3 * (hash(k, 90) - 0.5) + 0.7 * (crate::hairdo::thread(by * 0.14 + 9.0) - 0.5) * 2.0)
    }

    /// Some few hairs are a good deal lighter.
    fn bleached(&self, k: u32) -> f32 {
        if hash(k, 91) < 0.1 { 0.9 * self.tones } else { 0.0 }
    }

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
        if self.shave != 0.0 {
            // From the shaved side over to the other, all of it.
            let much = smooth(0.0, 0.3, self.shave.abs());
            over = -self.shave.signum();
            to = to.normalize_or(Vec3::X).lerp(Vec3::new(over, 0.0, 0.0), much);
        }
        let near = (-(p.distance_squared(whorl) / 0.42)).exp();
        let turn = n.cross(flat(p - whorl, n).normalize_or(Vec3::X));
        let up = smooth(8.0, 50.0, round(p).1);
        let tuft = if self.choppy > 0.0 { (self.tuft(root) - 0.5) * self.choppy * up } else { Vec3::ZERO };
        let front = smooth(-0.6, 0.2, p.z - MIDDLE.z);
        let to = flat(to, n).normalize_or(Vec3::NEG_Y)
            + turn * (self.swirl * near + tuft.y * 2.2)
            // Up off the forehead, before it goes over.
            + flat(Vec3::new(0.0, 0.5, -1.0), n) * (self.quiff * (1.0 - self.over_face) * 2.4 * smooth(70.0, 40.0, round(root).0.abs()) * smooth(62.0, 38.0, round(root).1))
            + flat(Vec3::new(over * self.across, 0.0, self.forward + (2.1 * self.over_face).max(0.25 * self.fall) * smooth(75.0, 35.0, round(root).0.abs())), n) * up * front
            // Down at the sides and behind.
            + flat(Vec3::new(0.0, -1.0, -0.25 * smooth(130.0, 70.0, round(p).0.abs())), n) * (1.4 * (1.0 - up) + 0.1);
        let to = flat(to, n).normalize_or(Vec3::NEG_Y);
        let done = self.combed.at(p);
        if done.combed == 0.0 {
            return to;
        }
        flat(to * (1.0 - done.combed) + flat(done.way, n).normalize_or(to) * done.combed, n).normalize_or(to)
    }

    /// How far a hair with its root there goes across the forehead.
    fn falls(&self, root: Vec3) -> f32 {
        if self.fall <= 0.0 || self.level.is_none() {
            return 0.0;
        }
        let (az, el) = round(root);
        smooth(88.0, 50.0, az.abs()) * smooth(86.0, 66.0, el) * smooth(0.0, 0.25, self.fall)
    }

    /// Whether a hair with its root there is one of the fringe that is cut over the brows: they
    /// grow in a triangle from a point on top to above the ends of the brows.
    fn bang(&self, root: Vec3, k: u32) -> bool {
        let much = self.bangs[0];
        if much <= 0.0 || self.level.is_none() {
            return false;
        }
        let z = root.z - MIDDLE.z + 0.35 * much - 0.12;
        root.x.abs() + 0.05 * (hash(k, 19) - 0.5) < z * (0.55 + 0.25 * much) && round(root).1 > 15.0 && hash(k, 20) < 0.25 + 1.5 * much
    }

    /// How far to the side what falls so begins, at a height: from the parting over one brow to the
    /// outside of the eye, and down beside the cheek.
    fn brink(&self, y: f32) -> f32 {
        let part = -self.part.unwrap_or(0.0).abs();
        let line = [(9.0, part), (8.02, part), (7.86, part * 0.3), (7.7, 0.2), (7.55, 0.44), (7.38, 0.66), (7.2, 0.78), (6.95, 0.84), (6.6, 0.8), (0.0, 0.8)];
        let on = |y: f32| {
            let i = line.iter().position(|l| l.0 <= y).unwrap_or(line.len() - 1).max(1);
            let (a, b) = (line[i - 1], line[i]);
            a.1 + (b.1 - a.1) * ((a.0 - y) / (a.0 - b.0)).clamp(0.0, 1.0)
        };
        // No corners in it.
        let x = (-3..=3).map(|i| on(y + i as f32 * 0.07)).sum::<f32>() / 7.0;
        x + (0.78 - x).max(0.0) * 0.75 * (1.0 - self.fall) * smooth(8.4, 7.7, y)
    }

    /// What was done to it by hand there, with the gel that is all over it.
    fn done(&self, p: Vec3) -> crate::comb::Done {
        let d = self.combed.at(p);
        // What is spiky all over isn't where it was combed or lifted.
        let spiky = d.spiky.max(self.spikes * (1.0 - d.laid.max(d.up)));
        crate::comb::Done { gel: (1.0 - (1.0 - d.gel) * (1.0 - self.gel)).max(0.4 * spiky), spiky, ..d }
    }

    /// How much of the head has gel on it.
    pub fn slick(&self) -> f32 {
        let at: Vec<f32> = self.roots(400, 3).iter().map(|r| self.done(r.0).gel).collect();
        at.iter().sum::<f32>() / at.len().max(1) as f32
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
        let low = el - self.starts(az);
        let taper = 1.0 - 0.93 * smooth(self.taper, 0.0, low) * smooth(62.0, 88.0, a) * f32::from(self.taper > 0.0);
        let tuft = 1.0 + self.choppy * 0.9 * (self.tuft(root).x - 0.55) * up;
        let long = (side + (top - side) * up) * (0.55 + 0.45 * first) * (1.0 - self.uneven * hash(k, 5)) * taper * tuft;
        // Nor does what grows higher up hang over that.
        let most = if self.taper > 0.0 { 0.035 + (low - 0.25 * self.taper).max(0.0) * 0.0135 * (1.0 + 2.0 * self.near_ears.max(0.0)) } else { 9.0 };
        long + (long.min(most) - long) * smooth(62.0, 88.0, a)
    }

    /// By lot, the same for all that grow in one tuft: how long it is, which way and how far up it
    /// goes.
    fn tuft(&self, root: Vec3) -> Vec3 {
        let k = Cut::nearest((root - MIDDLE) * 4.6);
        Vec3::new(hash(k, 154), hash(k, 155), hash(k, 156))
    }

    fn nearest(q: Vec3) -> u32 {
        // The nearest of places strewn about: one to each cell.
        let c = q.floor();
        let mut best = (f32::MAX, 0u32);
        for i in 0..27 {
            let d = c + Vec3::new((i % 3) as f32 - 1.0, (i / 3 % 3) as f32 - 1.0, (i / 9) as f32 - 1.0);
            let k = ((d.x as i32 + 64) as u32) << 14 | ((d.y as i32 + 64) as u32) << 7 | (d.z as i32 + 64) as u32;
            let at = d + Vec3::new(hash(k, 151), hash(k, 152), hash(k, 153));
            let far = at.distance_squared(q);
            if far < best.0 {
                best = (far, k);
            }
        }
        best.1
    }

    /// By lot, for all of a lock: those that hang by each other half way down.
    fn gathered(&self, mid: Vec3) -> f32 {
        self.tuft(MIDDLE + (mid - MIDDLE) * 0.62).x
    }

    fn lock(&self, s: &Strips, r: &Run) -> f32 {
        r.lock.or_else(|| Some(s.laid.1.get(r.first.checked_sub(s.laid.0)?)?.z)).unwrap_or_else(|| self.gathered(s.made.at[r.first + r.rows * 3 / 5 * 2]))
    }

    /// Whether it is so near an ear that this is cut there.
    fn by_ear(&self, p: &Vec3) -> bool {
        let ear = EAR.with_x(EAR.x * p.x.signum());
        in_ear(&(ear + (*p - ear) * self.ear_room()))
    }

    /// How much closer than [`in_ear`] that is.
    pub fn ear_room(&self) -> f32 {
        1.32 + if self.near_ears > 0.0 { 0.14 } else { 0.32 } * self.near_ears
    }

    /// Whether a hair with its root there comes before the shoulder.
    fn before(&self, root: Vec3, k: u32) -> bool {
        self.before > 0.0 && round(root).0.abs() < 20.0 + 70.0 * self.before + 8.0 * hash(k, 12)
    }

    /// How low hair grows that way round the head: up by the crown where that side is shaved.
    pub fn starts(&self, az: f32) -> f32 {
        // Short hair grows down close behind the ear.
        let behind = if self.level.is_none() { smooth(96.0, 108.0, az.abs()) * smooth(150.0, 122.0, az.abs()) } else { 0.0 };
        let (first, a) = (grown::first(az) - (17.0 + 5.0 * self.near_ears) * behind, az * self.shave.signum());
        if self.shave == 0.0 || a <= 0.0 {
            return first;
        }
        let high = 60.0 * self.shave.abs().sqrt();
        first + (high - first).max(0.0) * smooth(10.0, 40.0, a) * smooth(176.0, 146.0, a)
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
            if self.level.is_none() && self.by_ear(&grown::on_skull(az, el)) {
                return None;
            }
            let edge = if self.taper > 0.0 { self.edge + 0.45 * self.taper * smooth(100.0, 135.0, az.abs()) } else { self.edge };
            let there = (el - line) / edge;
            (there > 0.0 && hash(k, 3) < 0.25 * self.edge / edge + there).then(|| (grown::on_skull(az, el), k))
        }).collect()
    }

    /// How far off the head the outside of hair that stands in one round shape is, that way round it:
    /// a ball about a place over the skull's middle, so that it is fuller on top than at the nape.
    fn out_to(&self, az: f32, el: f32) -> f32 {
        let size = self.top;
        let root = grown::on_skull(az, el);
        let way = grown::out(root);
        let mid = MIDDLE + Vec3::new(0.0, 0.14 + 0.3 * size, -0.1 - 0.16 * size);
        let far = 0.98 + 0.84 * size;
        // Below its middle it is flatter, and comes in to the neck.
        let to = |tall: f32| {
            let by = Vec3::new(1.0, 1.0 / tall, 1.0);
            let (d, way) = ((root - mid) * by, way * by);
            let (a, b) = (way.length_squared(), d.dot(way));
            ((b * b - a * (d.length_squared() - far * far)).max(0.0).sqrt() - b) / a
        };
        let whole = to(1.0);
        let whole = if (root + way * whole).y < mid.y { to(0.86) } else { whole };
        // It rises from the hairline: soon over the forehead, slowly up from the nape and beside the
        // ears.
        let (a, low) = (az.abs(), el - self.starts(az));
        let soft = 17.0 + 8.0 * size + 22.0 * smooth(100.0, 140.0, a);
        let beside = 1.0 - smooth(46.0, 58.0, a) * smooth(100.0, 88.0, a) * smooth(22.0, -8.0, el);
        // Where the sides are cut close it is only on top.
        let faded = 1.0 - 0.94 * self.high * smooth(44.0, 60.0, a) * smooth(46.0, 14.0, el);
        whole.clamp(0.0, 1.2 * size + 0.1) * smooth(-3.0, soft, low) * beside * faded
    }

    /// The hair with its root there as it stands in that shape: out from the head, each tuft leaning
    /// its own way, to where it is cut.
    fn stood(&self, root: Vec3, k: u32) -> Vec<Vec3> {
        let (az, el) = round(root);
        let n = grown::out(root);
        let far = self.out_to(az, el) * (1.0 - (0.1 + 0.3 * self.uneven) * hash(k, 26).powi(2));
        let lot = self.tuft(root) - 0.5;
        let lean = flat(Vec3::new(lot.x, lot.y, lot.z) * 1.5 + Vec3::new(hash(k, 27) - 0.5, hash(k, 28) - 0.5, hash(k, 29) - 0.5) * 0.5, n);
        (0..POINTS).map(|i| {
            let t = i as f32 / (POINTS - 1) as f32;
            root + n * (0.004 + far * t) + lean * (0.08 + 0.5 * far) * t * t
        }).collect()
    }

    /// Grown and left to fall, about `n` of them.
    pub fn hairs(&self, n: usize, seed: u32) -> Vec<Hair> {
        let roots = self.roots(n, seed);
        let skull = Skull::get();
        let mut all: Vec<Vec<Vec3>> = over(&roots, |(root, k)| self.grow(*root, *k));
        let rest = all.clone();
        let mut was = all.clone();
        let done: Vec<_> = roots.iter().map(|r| self.done(r.0)).collect();
        const STEPS: usize = 36;
        let kind = self.fibre();
        for step in 0..if self.ball < 1.0 { STEPS } else { 0 } {
            let crowd = Crowd::of(&all);
            let next: Vec<(Vec<Vec3>, Vec<Vec3>)> = over(&(0..all.len()).collect::<Vec<_>>(), |h| {
                let (p, before, own) = (&all[*h], &was[*h], &rest[*h]);
                let (root, k) = roots[*h];
                let part = p[1].distance(p[0]);
                let whole = part * (POINTS - 1) as f32;
                let styled = done[*h].combed.max(done[*h].gel).max(done[*h].up);
                // Short hair stands by itself.
                let heavy = smooth(0.5, 1.6, whole);
                let mut q = p.clone();
                for i in 2..POINTS {
                    let t = i as f32 / (POINTS - 1) as f32;
                    let slow = 0.6;
                    q[i] += (p[i] - before[i]) * slow + Vec3::NEG_Y * if self.level.is_some() { 0.026 } else { 0.0028 * heavy } * kind.heft;
                    // As combed, the less the further out.
                    let keep = (0.05 + 0.3 * (1.0 - heavy)) + 0.4 * (self.hold + (1.0 - self.hold) * styled) * (1.0 - t).powi(2) + 0.45 * styled;
                    // What hangs is held by its roots, and further on only by what it lies on.
                    let keep = if self.level.is_some() { ((0.12 * kind.stiff + 0.5 * styled) * smooth(1.3, 0.3, i as f32 * part)).max(if self.bang(root, k) { 0.12 } else { 0.5 * self.falls(root) } * smooth(6.8, 7.5, p[i].y)) } else { keep };
                    q[i] += (own[i] - p[i]) * keep.min(0.9);
                    // Out of where it is crowded.
                    let o = grown::out(p[i]);
                    let push = crowd.push(p[i]);
                    let out = push.dot(o).max(0.0);
                    q[i] += (o * out + flat(push, o) * 0.35) * 0.004 * self.body * (1.0 - 0.85 * done[*h].gel.max(done[*h].up)) * (1.0 - 0.75 * smooth(0.8, 2.0, whole));
                }
                let falls = self.falls(root).max(f32::from(self.bang(root, k)));
                if self.level.is_some() {
                    // Beside the face, not over it.
                    let side = if self.part.is_some() || self.shave != 0.0 { if self.side(root) { 1.0 } else { -1.0 } } else { root.x.signum() };
                    for x in q.iter_mut().skip(2) {
                        let (az, el) = round(*x);
                        let over = smooth(62.0, 46.0, az.abs()) * smooth(34.0, 20.0, el) * smooth(-70.0, -55.0, el);
                        *x += Vec3::new(side, 0.0, -0.6) * 0.07 * over * kind.heft * (1.0 - smooth(0.0, 0.8, self.over_face)) * (1.0 - falls);
                        if falls > 0.0 && x.z > 0.2 && !self.bang(root, k) {
                            x.x += side * (self.brink(x.y) - x.x * side).max(0.0) * 0.4 * falls;
                        }
                    }
                }
                if let Some(l) = self.level && l > 1.3 {
                    // Off the shoulders it goes down before them or behind, with the rest of it, not
                    // out over the arms.
                    let front = self.before(root, k);
                    for x in q.iter_mut().skip(2).filter(|x| x.y < MIDDLE.y - 0.35) {
                        let wide = x.x.abs() - if front { 0.85 } else { 0.8 } * (0.6 + 0.4 * hash(k, 15));
                        // More and more, down to the shoulders.
                        let much = if front { smooth(MIDDLE.y - 1.0, MIDDLE.y - 2.1, x.y) } else { smooth(MIDDLE.y - 0.35, MIDDLE.y - 1.3, x.y) };
                        x.x -= x.x.signum() * wide.max(0.0) * 0.14 * much;
                        x.z += if front { (0.75 - x.z).clamp(0.0, 0.5) } else { (-0.75 - x.z).clamp(-0.5, 0.0) } * 0.12 * much;
                    }
                }
                for i in 1..POINTS {
                    // Not into the head, over what has its roots there already.
                    let (_, el) = round(q[i]);
                    let gone = root.distance(q[i]);
                    let least = 0.015 + 0.05 * smooth(0.0, 0.5, gone) * hash(k, 9) + self.held(root, k, q[i], gone);
                    let off = skull.off(q[i]);
                    if off < least {
                        let o = grown::out(q[i]);
                        q[i] += o * (least - off) * if el > -20.0 { 1.0 } else { 0.8 };
                    }
                    if self.level.is_some() {
                        q[i] = past_ear(q[i]);
                    }
                    if q[i].y < MIDDLE.y - 0.3 && !(self.level.is_some() && in_ear(&(q[i] * Vec3::new(0.95, 1.0, 1.0)))) && let Some(d) = grown::body().push_close(q[i] * 0.1, 0.004 + 0.006 * hash(k, 9), 0.03) {
                        q[i] += d * 10.0;
                        // It doesn't slide far.
                        q[i] = q[i].lerp(p[i], 0.15);
                    }
                    // As long as it is.
                    let d = (q[i] - q[i - 1]).normalize_or(Vec3::NEG_Y);
                    q[i] = q[i - 1] + d * part;
                    if i > 1 {
                        // And stiff.
                        // It bends as it grew.
                        let ahead = (q[i - 1] - q[i - 2]).normalize_or(d);
                        let bend = ((own[i] - own[i - 1]) - (own[i - 1] - own[i - 2])) / part;
                        let d = (d + (ahead + bend) * (0.3 + 0.7 * (1.0 - heavy)) * kind.stiff).normalize_or(d);
                        q[i] = q[i - 1] + d * part;
                    }
                }
                let last = if step + 1 == STEPS { q.clone() } else { p.clone() };
                (q, last)
            });
            (all, was) = next.into_iter().unzip();
        }
        if self.ball > 0.0 {
            all = over(&(0..all.len()).collect::<Vec<_>>(), |h| {
                // What was cut by the ear is as many points long.
                let (p, to) = (evenly(&all[*h], POINTS), self.stood(roots[*h].0, roots[*h].1));
                p.iter().zip(to).map(|(p, q)| p.lerp(q, self.ball)).collect()
            });
        }
        let cut = over(&(0..all.len()).collect::<Vec<_>>(), |h| Hair { at: self.finish(&all[*h], roots[*h].1), k: roots[*h].1 });
        cut.into_iter().filter(|h| h.at.len() > 2).collect()
    }

    /// How far off the head what hangs is held there, by the hair under it: that from higher up lies
    /// over the rest, and each lock is its own much.
    fn held(&self, root: Vec3, k: u32, p: Vec3, gone: f32) -> f32 {
        if self.level.is_none() || self.loft == [0.0; 2] {
            return 0.0;
        }
        let ((az, el), (to, low)) = (round(root), round(p));
        let lock = self.tuft(MIDDLE + (root - MIDDLE) * 0.5).x;
        let over = 0.62 * smooth(self.starts(az) - 10.0 - 18.0 * self.over_face.max(self.fall).max(self.bangs[0].min(0.6)) * smooth(75.0, 50.0, az.abs()), 70.0, el) + 0.2 * lock + 0.18 * hash(k, 17);
        let front = smooth(-0.5, 0.75, root.z - MIDDLE.z);
        let done = self.done(root);
        (self.loft[0] + self.loft[1] * front) * (0.3 + 0.7 * over) * smooth(0.0, 0.55, gone) * (smooth(-55.0, -5.0, low) + (smooth(18.0, 52.0, low) - smooth(-55.0, -5.0, low)) * smooth(75.0, 50.0, to.abs())) * (1.0 - 0.8 * done.gel.max(done.laid)) * (1.0 - 0.45 * self.falls(root).max(f32::from(self.bang(root, k))))
    }

    /// One hair as it is combed, before it falls.
    fn grow(&self, root: Vec3, k: u32) -> Vec<Vec3> {
        let skull = Skull::get();
        let long = if self.level.is_some() { 4.2 + 0.9 * (self.level.unwrap_or(1.0) - 1.0).max(0.0) + 1.0 } else { self.long(root, k) };
        let part = long / (POINTS - 1) as f32;
        let n = grown::out(root);
        let (az, el) = round(root);
        let own = if self.choppy > 0.0 { 1.0 + self.choppy * 1.3 * (self.tuft(root).z - 0.4) } else { 1.0 };
        let lift = (self.flat + (self.lift - self.flat) * smooth(15.0, 55.0, el)) * (0.75 + 0.5 * hash(k, 11)) * own + 50.0 * self.quiff * smooth(70.0, 40.0, az.abs()) * smooth(60.0, 36.0, el);
        // A comb lays it down, and so does gel all over it; fingers lift it.
        let done = self.done(root);
        let lift = lift * (1.0 - 0.45 * done.laid) * (1.0 - 0.65 * self.gel);
        let lift = lift + (64.0 + 14.0 * (hash(k, 11) - 0.5) - lift) * done.up;
        let bang = self.bang(root, k);
        let lift = if bang { lift.min(12.0) } else { lift };
        let (s, c) = lift.to_radians().sin_cos();
        // Straight forward, a little fanned out.
        let ahead = |p: Vec3| flat(Vec3::new(root.x * 0.8 + 0.12 * (hash(k, 22) - 0.5), 0.0, 1.0), grown::out(p)).normalize_or(Vec3::Z);
        let mut dir = (n * s + if bang { ahead(root) } else { self.flows(root, root) } * c).normalize();
        let mut p = root + n * 0.004;
        let mut at = vec![p];
        for i in 1..POINTS {
            let gone = i as f32 * part;
            let o = grown::out(p);
            let el = round(p).1;
            // Along the head on top, and straight down once that turns in under it.
            let hangs = smooth(42.0, 6.0, el) * smooth(0.25, 0.9, long) * (1.0 - 0.95 * self.combed.at(p).combed.max(done.up)) * if self.level.is_some() { 1.0 } else { 1.0 - 0.85 * self.curl };
            let mut to = if bang { ahead(p) } else { self.flows(root, p) } * (1.0 - hangs) + Vec3::NEG_Y * hangs;
            // Lifted, it stands before it goes over.
            to += o * (done.up * 1.7 * (1.0 - smooth(0.1, 0.6, i as f32 / (POINTS - 1) as f32)));
            if self.level.is_some_and(|l| l > 1.8) {
                // Down the back, but for what grows beside the face, which comes before the
                // shoulders; all of it in by the neck, not out over the arms.
                let front = self.before(root, k);
                let low = smooth(MIDDLE.y + 0.1, MIDDLE.y - if front { 1.1 } else { 0.8 }, p.y);
                let (x, z) = if front { (0.78, 0.8) } else { (0.7, -0.75) };
                let x = x * (0.55 + 0.45 * hash(k, 15));
                to += Vec3::new(if p.x.abs() > x { (x - p.x.abs()) * p.x.signum() * 1.6 } else { 0.0 }, 0.0, ((z - p.z) * 1.1).clamp(-0.85, 0.5)) * low;
            }
            if self.over_face > 0.0 && self.level.is_some() {
                // What grows over the forehead comes down before one eye, more or less far across.
                let front = smooth(100.0, 45.0, az.abs()) * smooth(84.0, 62.0, round(root).1) * smooth(0.0, 0.8, self.over_face);
                let side = if self.side(root) { 1.0 } else { -1.0 };
                // In their order from one side to the other, with no gap to what hangs beside it.
                let over = smooth(-0.5, 0.75, root.x * side);
                let across = side * (0.36 + 0.4 * (1.0 - self.over_face) + (0.62 - 0.3 * (1.0 - self.over_face)) * over + 0.12 * (hash(k, 16) - 0.5));
                to += Vec3::new(((across - p.x) * 1.8).clamp(-1.2, 1.2), 0.0, (1.1 - 0.75 * over - p.z).clamp(0.0, 0.8) * 1.6) * front;
                // Up off the skin first, and over in a wave.
                to += o * (1.1 * self.quiff * front * smooth(0.5, 0.0, gone));
            }
            let falls = if bang { 1.0 } else { self.falls(root) };
            if falls > 0.0 && !bang {
                // Over the forehead, those further along in their order, and round the cheek.
                let side = if self.side(root) { 1.0 } else { -1.0 };
                let over = smooth(-0.35, 0.8, root.x * side);
                let edge = self.brink(p.y);
                let x = edge + (0.95 - edge).max(0.0) * 0.85 * over + 0.05 * hash(k, 18);
                to += Vec3::new((x * side - p.x) * 2.0, 0.0, 0.0).clamp_length_max(1.4) * falls * smooth(8.5, 8.0, p.y);
            }
            if self.level.is_some() {
                // Beside the face, not down it.
                let (az, el) = round(p);
                let way = if self.part.is_some() || self.shave != 0.0 { if self.side(root) { 1.0 } else { -1.0 } } else { az.signum() };
                to += Vec3::new(way, 0.0, -0.5) * 1.8 * smooth(64.0, 44.0, az.abs()) * smooth(48.0, 22.0, el) * (1.0 - smooth(0.0, 0.8, self.over_face)) * (1.0 - falls);
            }
            let turn = smooth(0.0, 0.55, gone) * 0.5 + 0.12;
            dir = (dir * (1.0 - turn) + to * turn).normalize_or(to);
            p += dir * part;
            // What has come further lies over what grows there.
            let over = 0.012 + self.body * (1.0 - 0.7 * self.gel) * 0.24 * (1.0 - (-gone / 0.7).exp()) * (0.55 + 0.45 * hash(k, 13)) * smooth(-30.0, 25.0, el).max(0.45);
            let off = skull.off(p);
            let least = if long < 0.7 { 0.012 } else { over.max(self.held(root, k, p, gone)) };
            if off < least {
                p += o * (least - off);
            } else if off > least && gone > 0.25 {
                // Combed down on what is under it, which a little of it doesn't stay.
                p -= o * (off - least) * 0.5 * (1.0 - done.up) * smooth(-60.0, -10.0, el) * (0.7 + 0.3 * hash(k, 14)) * smooth(0.25, 0.7, gone);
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
        let Some(level) = self.level else {
            // Cut round the ears.
            let by = 0.94 + 0.14 * hash(k, 25);
            if let Some(i) = at.iter().position(|p| in_ear(&(EAR + (*p - EAR.with_x(EAR.x * p.x.signum())) * by * self.ear_room() * Vec3::new(p.x.signum(), 1.0, 1.0)))) {
                at.truncate(i.max(2));
            }
            return at;
        };
        let (az, el) = round(at[0]);
        let behind = smooth(70.0, 180.0, az.abs());
        let y = MIDDLE.y - level - self.vee * behind + self.layers * smooth(20.0, 75.0, el) * hash(k, 23) + self.uneven * (hash(k, 24) - 0.5);
        let y = if self.bang(at[0], k) {
            // Over the brows, a little lower towards the temples, and never as with a ruler.
            BROWS - self.bangs[1] - 0.1 * (at[0].x / 0.5).powi(2).min(1.0) + (0.05 + 0.5 * self.uneven) * (hash(k, 24) - 0.5) + 0.07 * (self.tuft(at[0]).x - 0.5)
        } else {
            y
        };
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
        if self.ends != 0.0 && self.level.is_some() {
            // Its last few centimetres, each lock its own much.
            let long = part * (p.len() - 1) as f32;
            let much = self.ends * (0.4 + 1.1 * self.tuft(p[0]).x) * 0.34;
            for (i, q) in at.iter_mut().enumerate().skip(1) {
                let t = smooth(0.8, 0.0, long - i as f32 * part);
                // To the side and behind, not off the face.
                let out = Vec3::new(p[i].x, 0.0, (p[i].z - MIDDLE.z).min(0.0)).normalize_or(Vec3::X);
                *q += (out + Vec3::Y * 0.45 * self.ends.signum().max(0.0)) * (much * t * t);
            }
        }
        if self.wave > 0.0 {
            // Hair that grows side by side waves together.
            let (az, el) = round(p[0]);
            let clump = crate::hairdo::thread(az * 0.05 + 5.0) * 3.6 + crate::hairdo::thread(el * 0.03 + 40.0) * 0.9 + 0.35 * hash(k, 21);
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
        static LAST: Kept<Cut, Strips> = Kept::new();
        LAST.get(*self, || self.lay())
    }

    /// The way hair grows on the side of the parting `root` is on.
    fn side_known(&self) -> bool {
        self.part.is_some() || self.shave != 0.0
    }

    fn side(&self, root: Vec3) -> bool {
        if self.shave != 0.0 {
            return self.shave < 0.0;
        }
        let x = self.part.unwrap_or(0.0);
        self.part.is_none() || root.z < self.whorl().z + 0.15 || on_line(MIDDLE + Vec3::new(x, 0.72, 0.78), self.whorl(), root).x < root.x
    }

    /// All of them, about `n`: between the few that were left to fall, each a little its own way.
    fn between(&self, guides: &[Hair], n: usize) -> Vec<Hair> {
        let guides: Vec<(Vec<Vec3>, bool, bool)> = guides.iter().map(|h| (evenly(&h.at, POINTS), self.side(h.at[0]), self.bang(h.at[0], h.k))).collect();
        over(&self.roots(n, 7), |(root, k)| {
            let side = self.side(*root);
            // Combed over the parting, it is one.
            let done = self.done(*root);
            let mut near = [(f32::MAX, 0usize); 3];
            let bang = self.bang(*root, *k);
            for (i, g) in guides.iter().enumerate().filter(|g| g.1.2 == bang).filter(|g| bang || g.1.1 == side || self.part.is_none() || done.combed > 0.5) {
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
            let clump = (0.55 * hash(near[0].1 as u32, 131)) * (1.0 - done.gel) + 0.88 * done.gel;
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
                let wild = if hash(*k, 141) > 0.96 - 0.2 * self.wild { 2.5 + self.wild } else { 1.0 };
                p += Vec3::new(own(4) + (t * 9.0 + 6.0 * own(5)).sin() * 0.4, own(6), own(7) + (t * 7.0 + 6.0 * own(8)).sin() * 0.4) * (0.05 + 0.12 * self.frizz) * (1.0 - 0.75 * done.gel) * (0.35 + 0.65 * short) * t * wild;
                let off = Skull::get().off(p);
                if i > 0 && off < 0.012 { p + grown::out(p) * (0.012 - off) } else { p }
            }).collect();
            let far = all.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            // Cut where it ends.
            let n = ((POINTS as f32 * whole) as usize).clamp(3, POINTS);
            Hair { at: evenly(&all[..n], ((3.0 + far * 5.5) as usize).clamp(4, 16)), k: *k }
        })
    }

    /// Worked through with the fingers: those that grow by each other come together to one point, and
    /// each such tuft turns, stands up and ends where it likes.
    fn tufted(&self, hairs: Vec<Hair>) -> Vec<Hair> {
        if self.tufts <= 0.0 || self.level.is_some() {
            return hairs;
        }
        let much = self.tufts * (1.0 - smooth(0.1, 0.5, self.curl));
        let of: Vec<u32> = over(&hairs, |h| Cut::nearest((h.at[0] - MIDDLE) * 6.2));
        let mut leads: std::collections::HashMap<u32, (Vec<Vec3>, f32)> = Default::default();
        for (h, k) in hairs.iter().zip(&of) {
            let lead = leads.entry(*k).or_insert_with(|| (vec![Vec3::ZERO; POINTS], 0.0));
            lead.0.iter_mut().zip(evenly(&h.at, POINTS)).for_each(|(a, b)| *a += b);
            lead.1 += 1.0;
        }
        leads.values_mut().for_each(|l| l.0.iter_mut().for_each(|p| *p /= l.1));
        over(&(0..hairs.len()).collect::<Vec<_>>(), |&i| {
            let (h, k) = (&hairs[i], of[i]);
            let lead = &leads[&k].0;
            let own = |s: u32| hash(k, 170 + s);
            let n = grown::out(lead[0]);
            let long = lead.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            let el = round(lead[0]).1;
            // At the sides it lies down.
            let up = 0.25 + 0.75 * smooth(5.0, 50.0, el);
            // Over the forehead it falls.
            let brow = smooth(60.0, 35.0, round(lead[0]).0.abs()) * smooth(62.0, 45.0, el);
            let turn = (own(0) - 0.5) * 1.9 * much * up;
            let lift = (own(1).powi(2) * 0.75 - 0.1) * much * up * (1.0 - 0.7 * brow) * long;
            let hook = ((own(2) - 0.5) * (0.55 + 0.6 * brow) - 1.1 * self.across * brow) * much * long;
            // A few hairs go with no tuft.
            let loose = if hash(h.k, 171) > 0.93 { 0.35 } else { 1.0 };
            let at: Vec<Vec3> = evenly(&h.at, POINTS).iter().enumerate().map(|(j, p)| {
                let t = j as f32 / (POINTS - 1) as f32;
                let by = Vec3::new(hash(h.k, 172) - 0.5, hash(h.k, 173) - 0.5, hash(h.k, 174) - 0.5) * 0.05;
                let p = p.lerp(lead[j] + by, 0.85 * much * loose * smooth(0.05, 0.95, t));
                let mid = lead[0];
                let q = mid + wundur_render::glam::Quat::from_axis_angle(n, turn * smooth(0.0, 0.7, t)) * (p - mid);
                let q = p.lerp(q, smooth(0.0, 0.3, t));
                let along = (lead[(j + 1).min(POINTS - 1)] - lead[j.max(1) - 1]).normalize_or(n);
                let q = q + n * lift * t.powf(1.4) + along.cross(n).normalize_or_zero() * hook * t * t;
                let off = Skull::get().off(q);
                if j > 0 && off < 0.014 { q + grown::out(q) * (0.014 - off) } else if j > 0 { q } else { h.at[0] }
            }).collect();
            let whole = (1.0 - 0.5 * much * own(3).powf(1.5)) * (1.0 - 0.22 * much * hash(h.k, 175).powi(2)) * (1.0 - 0.4 * much * brow * own(4));
            let end = ((POINTS as f32 * whole) as usize).clamp(3, POINTS);
            // Not over the ears.
            let end = at.iter().position(|p| self.by_ear(p)).unwrap_or(end).clamp(2, end);
            Hair { at: evenly(&at[..end], h.at.len().max(6)), k: h.k }
        })
    }

    /// The beard's and the body's hairs: short, stiff and curved, out of the skin they are on. As
    /// strips, a beard is tufts; stubble and the body's hair are in the skin's picture.
    fn on_skin(&self, s: &mut Strips) {
        s.skin = s.made.at.len();
        let Some(beard) = self.beard else { return };
        if beard.stands() {
            self.on_jaw(&beard, s);
        }
        // Made finely, single hairs and a few together, many more of them.
        let fine = self.fine > 0.0 && self.toned == 0.0;
        let all = if beard.stands() { bristles(&beard, if fine { 900.0 + 1300.0 * self.fine } else { 560.0 }, 0.0) } else { vec![] };
        for b in &all {
            // Its edge is in the skin's picture.
            if b.thick < if fine { 0.3 } else { 0.62 } * (0.35 + 0.65 * beard.much) {
                continue;
            }
            let of = |s: u32| hash(b.k, 210 + s);
            let (long, steps) = (b.long.max(0.05) * if fine { 0.95 + 0.7 * of(12) } else { 1.35 } * trim(b.root), if fine && b.long > 0.2 { 3 } else { 2 });
            let first = s.made.at.len() as u32;
            let mut q = b.root + b.out * 0.25 * thick(b.thick, b.long, beard.much) * near_ear(b.root);
            let cell = TUFTS + (of(9) * 4.0) as usize % 4;
            for i in 0..steps {
                let t = i as f32 / (steps - 1) as f32;
                let up = b.lift * if b.root.y > 6.6 && b.root.z > 1.1 { 0.2 } else { 0.55 - 0.4 * smooth(5.95, 6.25, b.root.y) * smooth(1.25, 1.0, b.root.z) };
                if i > 0 {
                    q += (b.to * up.cos() + b.out * up.sin() + b.side * b.curl * t * 0.3) * long / (steps - 1) as f32;
                }
                let w = (if b.root.y > 6.6 && b.root.z > 1.1 { 0.017 } else { 0.028 }) * (0.75 + 0.5 * of(10)) * (0.6 + 0.4 * t);
                // Short ones are each by themselves: together they'd be leaves.
                let one = fine && of(14) < 0.6 + 0.4 * smooth(0.16, 0.08, b.long);
                let w = if one { fine::THIN * (0.8 + 0.5 * of(10)) * self.width() } else if fine { w * 0.6 } else { w };
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(hang(q + b.side * x * w, beard.long * (0.82 + 0.3 * of(13))));
                    s.on.push((b.on, b.shares));
                    s.made.uv.push(if one { fine::at_one((of(9) * 32.0) as usize, x * 0.5 + 0.5, t) } else if fine { fine::at_wisp((of(9) * 12.0) as usize, x * 0.5 + 0.5, 0.72 + 0.28 * t) } else { at_cell(cell, x * 0.5 + 0.5, t) });
                    s.comes.push(0.0);
                    s.open.push((0.82 + 0.18 * t) * (0.72 + 0.2 * of(11)) * beard.lighter());
                }
            }
            s.ladder(first, steps);
        }
    }

    /// A beard's outside, as one piece over the skin it is on, with its hairs on its picture.
    fn on_jaw(&self, beard: &crate::beard::Beard, s: &mut Strips) {
        const DOWN: usize = 22;
        const ROUND: usize = 32;
        let body = crate::data::Body::get();
        let part = &body.parts[0];
        let normals = normals();
        // The skin there, laid out flat as its picture is.
        let tris: Vec<([usize; 3], [Vec2; 3])> = body.indices[part.start..part.start + part.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize))
            .filter(|t| t.iter().all(|v| { let p = body.base[*v]; (5.2..7.7).contains(&p.y) && p.z > 0.05 && !face_only(p) && normals[*v].dot(Vec3::new(p.x, 0.0, p.z).normalize()) > -0.6 }))
            // Nor the nose over the lip.
            .filter(|t| !t.iter().all(|v| { let p = body.base[*v]; p.y > 6.84 && p.z > 1.1 && p.x.abs() < 0.4 && beard.hairs(p).0 < 0.02 }))
            .map(|t| (t, t.map(|v| on_face(body.base[v])))).collect();
        let grid: Vec<usize> = (0..=DOWN * (ROUND + 1) + ROUND).collect();
        let place = |r: f32, c: f32| Vec2::new((DENSE * WIDE) as f32 + r / DOWN as f32 * BEARD as f32, c / ROUND as f32 * TALL as f32);
        let skin = |at: Vec2| {
            tris.iter().filter_map(|(on, q)| {
                let (e, f, g) = (q[1] - q[0], q[2] - q[0], at - q[0]);
                let det = e.perp_dot(f);
                let (u, v) = (g.perp_dot(f) / det, e.perp_dot(g) / det);
                (det.abs() > 1e-6 && u >= -1e-3 && v >= -1e-3 && u + v <= 1.001).then(|| {
                    let shares = Vec3::new(1.0 - u - v, u, v);
                    let p: Vec3 = (0..3).map(|i| body.base[on[i]] * shares[i]).sum();
                    (*on, shares, p, (0..3).map(|i| normals[on[i]] * shares[i]).sum::<Vec3>().normalize_or(Vec3::Z), at)
                })
            }).max_by(|a, b| a.2.x.hypot(a.2.z).total_cmp(&b.2.x.hypot(b.2.z))).or_else(|| {
                // None just there: the nearest to it.
                let (on, i, d) = tris.iter().flat_map(|(on, q)| (0..3).map(move |i| (*on, i, q[i].distance(at)))).min_by(|a, b| a.2.total_cmp(&b.2))?;
                (d < 70.0 && body.base[on[i]].z > 1.1).then(|| (on, Vec3::AXES[i], body.base[on[i]], normals[on[i]], at))
            })
        };
        let found = over(&grid, |i| skin(place((i / (ROUND + 1)) as f32, (i % (ROUND + 1)) as f32)));
        // How far the skin comes out between them, over a flat piece from one to the next.
        let mut clear = vec![0.0f32; found.len()];
        let cells: Vec<usize> = (0..DOWN * (ROUND + 1)).filter(|i| i % (ROUND + 1) < ROUND).collect();
        for (i, far) in cells.iter().zip(over(&cells, |i| {
            let of = [*i, i + 1, i + ROUND + 1, i + ROUND + 2].map(|i| found[i]);
            let [Some(a), Some(b), Some(c), Some(d)] = of else { return 0.0 };
            let mut far = 0.0f32;
            for (y, x) in [(0.5, 0.5), (0.25, 0.25), (0.25, 0.75), (0.75, 0.25), (0.75, 0.75), (0.0, 0.5), (0.5, 0.0), (1.0, 0.5), (0.5, 1.0)] {
                let Some(on) = skin(place((i / (ROUND + 1)) as f32 + y, (i % (ROUND + 1)) as f32 + x)) else { continue };
                // On either of the two triangles from the first to the last.
                let flat = if x > y { a.2 + (b.2 - a.2) * x + (d.2 - b.2) * y } else { a.2 + (c.2 - a.2) * y + (d.2 - c.2) * x };
                far = far.max((on.2 - flat).dot(on.3));
            }
            far.min(0.05)
        })) {
            for i in [*i, i + 1, i + ROUND + 1, i + ROUND + 2] {
                clear[i] = clear[i].max(far);
            }
        }
        let grows: Vec<f32> = found.iter().map(|f| f.map_or(0.0, |f| beard.hairs(f.2).0)).collect();
        let own: Vec<f32> = found.iter().zip(&grows).map(|(f, g)| f.map_or(0.0, |f| thick(*g, beard.hairs(f.2).1, beard.much) * near_ear(f.2))).collect();
        // It lies on the skin until what is on it can't be seen through all round: off it any
        // sooner, one sees in under it from the side. A thin place amid the rest is no edge.
        let by = |of: &[f32], pick: fn(f32, f32) -> f32| -> Vec<f32> {
            (0..of.len() as i32).map(|i| {
                let (r, c) = (i / (ROUND as i32 + 1), i % (ROUND as i32 + 1));
                (-1..=1).flat_map(|y| (-1..=1).map(move |x| (r + y, c + x)))
                    .map(|(r, c)| if (0..=DOWN as i32).contains(&r) && (0..=ROUND as i32).contains(&c) { of[r as usize * (ROUND + 1) + c as usize] } else { 0.0 })
                    .fold(of[i as usize], pick)
            }).collect()
        };
        let most = by(&own, f32::max);
        let inside = by(&by(&most, f32::min), f32::min);
        let high = |i: usize| {
            // Only over the lip it is kept up.
            if found[i].is_some_and(|f| f.2.z > 1.2 && f.2.x.abs() < 0.3 && (6.4..7.0).contains(&f.2.y)) {
                // Down on it again under the nose, where its hairs begin.
                let y = found[i].unwrap().2.y;
                return (own[i].max(most[i] * 0.6).max(0.022) * smooth(6.87, 6.74, y)).max(clear[i] * 1.1 + 0.004);
            }
            inside[i].max(if grows[i] < 0.02 { -0.004 } else { clear[i] * 1.1 + 0.004 })
        };
        let mut at = vec![None; found.len()];
        for r in 0..DOWN {
            for c in 0..ROUND {
                let i = r * (ROUND + 1) + c;
                let of = [i, i + 1, i + ROUND + 2, i + ROUND + 1];
                if of.iter().any(|i| found[*i].is_none()) || of.iter().all(|i| grows[*i] < 0.04) {
                    continue;
                }
                let [a, b, c, d] = of.map(|i| *at[i].get_or_insert_with(|| {
                    let (on, shares, p, out, uv) = found[i].unwrap();
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(hang(p + out * high(i), beard.long));
                    s.on.push((on, shares));
                    s.made.uv.push(uv / N as f32);
                    s.comes.push(0.0);
                    // Less light gets in under the jaw and the lip's hair.
                    s.open.push((1.0 - 0.35 * smooth(0.0, -0.8, out.y) - 0.15 * smooth(6.6, 6.5, p.y) * smooth(6.38, 6.46, p.y) * smooth(0.4, 0.2, p.x.abs())) * beard.lighter());
                    s.made.at.len() as u32 - 1
                }));
                s.made.indices.extend([a, c, b, a, d, c]);
            }
        }
    }

    fn lay(&self) -> Strips {
        // The head's is the same whatever grows on the face.
        static HEADS: Kept<Cut, Strips> = Kept::new();
        let own = Cut { beard: None, ..*self };
        let h = HEADS.get(own, || own.laid());
        let head = h.drawn.as_ref().expect("it was drawn")[0].clone();
        let m = &h.made;
        let mut s = Strips { made: Made { at: m.at.clone(), verts: m.verts.clone(), uv: m.uv.clone(), indices: m.indices.clone() }, comes: h.comes.clone(), open: h.open.clone(), deep: h.deep.clone(), runs: h.runs.clone(), laid: h.laid.clone(), skin: 0, spikes: h.spikes.clone(), bodies: h.bodies.clone(), coils: h.coils.clone(), puffs: h.puffs.clone(), locks: h.locks.clone(), on: vec![], drawn: Some([head, self.drawn_beard()]) };
        self.on_skin(&mut s);
        s
    }

    /// How far off the head the outside of the hair is, all over it, and how low it comes each way
    /// round: a cap goes there.
    fn deep(&self, hairs: &[Hair]) -> (Vec<f32>, Vec<f32>) {
        let mut off = vec![vec![]; ROUND * UP];
        let mut lows = vec![vec![]; ROUND];
        for (p, spiky) in hairs.iter().step_by(2).flat_map(|h| { let s = self.done(h.at[0]).spiky > SPIKY; h.at[1..].iter().map(move |p| (p, s)) }) {
            let (az, el) = round(*p);
            let c = ((az + 180.0) / 360.0 * ROUND as f32) as usize % ROUND;
            if self.level.is_none() || el > self.starts(az) - 4.0 {
                lows[c].push(el);
                off[(((el + 60.0) / 150.0 * UP as f32).max(0.0) as usize).min(UP - 1) * ROUND + c].push(if spiky { 0.06 } else { Skull::get().off(*p) });
            }
        }
        // What lies on others is locks of its own, over it.
        let most = if self.level.is_some() { 60 - (8.0 * smooth(0.0, 0.2, self.loft[0])) as usize } else if self.choppy > 0.5 { 58 + (20.0 * self.curl) as usize } else { 78 };
        let mut deep: Vec<Option<f32>> = off.into_iter().map(|mut o| {
            o.sort_by(f32::total_cmp);
            (o.len() > 12).then(|| o[o.len() * most / 100].clamp(0.0, 0.6 + 0.25 * self.curl + 0.4 * (self.loft[0] + self.loft[1])))
        }).collect();
        // Where there is none, as next to it.
        while deep.iter().any(Option::is_none) {
            let was = deep.clone();
            for (i, d) in deep.iter_mut().enumerate().filter(|d| d.1.is_none()) {
                let (r, c) = (i / ROUND, i % ROUND);
                let by = [(r, c + 1), (r, c + ROUND - 1), ((r + 1).min(UP - 1), c), (r.saturating_sub(1), c)].map(|(r, c)| was[r * ROUND + c % ROUND]);
                let (sum, n) = by.iter().flatten().fold((0.0, 0.0), |(s, n), d| (s + d, n + 1.0));
                *d = (n > 0.0).then(|| sum / n);
            }
        }
        let mut deep: Vec<f32> = deep.into_iter().flatten().collect();
        // Curls grow into one round shape.
        for _ in 0..1 + (4.0 * self.curl) as usize {
            let was = deep.clone();
            for r in 0..UP {
                for c in 0..ROUND {
                    let at = |r: usize, c: usize| was[r.min(UP - 1) * ROUND + c % ROUND];
                    deep[r * ROUND + c] = (at(r, c) * 4.0 + at(r, c + 1) + at(r, c + ROUND - 1) + at(r + 1, c) + at(r.saturating_sub(1), c)) / 8.0;
                }
            }
        }
        if self.ball > 0.0 {
            // Up to a little under where it is cut: curls stand on that.
            for r in 0..UP {
                for c in 0..ROUND {
                    let (az, el) = ((c as f32 + 0.5) / ROUND as f32 * 360.0 - 180.0, (r as f32 + 0.5) / UP as f32 * 150.0 - 60.0);
                    let d = &mut deep[r * ROUND + c];
                    *d += (0.9 * self.out_to(az, el) - *d) * self.ball;
                }
            }
        }
        // One height at the very top, from all round.
        for r in UP - 3..UP {
            let row = &mut deep[r * ROUND..(r + 1) * ROUND];
            let mean = row.iter().sum::<f32>() / ROUND as f32;
            let much = [0.35, 0.75, 1.0][r + 3 - UP];
            row.iter_mut().for_each(|d| *d += (mean - *d) * much);
        }
        let lows = lows.into_iter().map(|mut o| {
            o.sort_by(f32::total_cmp);
            o.get(o.len() / 200).copied().unwrap_or(0.0) - 2.0
        }).collect();
        (deep, lows)
    }

    /// The strips a game draws: a cap close to the head with all the hair near it on its picture,
    /// and over it a few broad ones, as unlike each other as there are, each as wide as the room
    /// it has.
    fn laid(&self) -> Strips {
        // Of whatever colours, they grow the same.
        static HAIRS: Kept<Cut, (Vec<Hair>, Vec<Hair>)> = Kept::new();
        let grown = HAIRS.get(Cut { tones: 0.0, ..*self }, || {
            let guides = self.hairs(1600, 1);
            let hairs = self.between(&guides, 36_000);
            (self.tufted(guides), self.tufted(hairs))
        });
        let (guides, hairs) = &*grown;
        let mut s = Strips::new();
        let crowd = Crowd::of(&hairs.iter().map(|h| h.at.clone()).collect::<Vec<_>>());
        let lit = |p: Vec3| 1.0 / (1.0 + crowd.over(p, grown::out(p)) * 0.3);
        let (mut deep, lows) = self.deep(hairs);
        // Under solid locks there is only what they grow from.
        let gathers = f32::from(self.level.is_some() && !self.puffs) * self.bind;
        deep.iter_mut().for_each(|d| *d += (0.03 - *d).min(0.0) * gathers);
        // There is more over it, which has its own depth.
        let sunk = 1.0 - 0.6 * smooth(0.0, 0.5, self.fine) * (1.0 - self.ball);
        deep.iter_mut().for_each(|d| *d *= sunk);
        let high = |az: f32, el: f32| {
            let (x, y) = ((az + 180.0).rem_euclid(360.0) / 360.0 * ROUND as f32 - 0.5, ((el + 60.0) / 150.0 * UP as f32 - 0.5).clamp(0.0, UP as f32 - 1.001));
            let (c, r) = (x.floor(), y as usize);
            let (fx, fy) = (x - c, y - r as f32);
            let at = |c: f32, r: usize| deep[r * ROUND + (c as i32).rem_euclid(ROUND as i32) as usize];
            let row = |r: usize| at(c, r) + (at(c + 1.0, r) - at(c, r)) * fx;
            0.012 + (row(r) + (row(r + 1) - row(r)) * fy) * if self.level.is_some() { smooth(0.0, 12.0, el - self.starts(az)) } else {
                // Close to the skin in front of the ears.
                let burns = smooth(44.0, 54.0, az.abs()) * smooth(100.0, 88.0, az.abs());
                // And where it is cut to nothing.
                let down = if self.taper > 0.0 { smooth(100.0, 125.0, az.abs()) * (1.0 - smooth(0.0, 1.6 * self.taper, el - self.starts(az))) } else { 0.0 };
                (1.0 - burns * (1.0 - smooth(-26.0, 12.0, el))) * (1.0 - 0.95 * down)
            }
        };
        for r in 0..=DOWN {
            for c in 0..ACROSS {
                let az = c as f32 / ACROSS as f32 * 360.0 - 180.0;
                let low = if self.level.is_some() { self.starts(az) - 9.0 } else {
                    let c = c * ROUND / ACROSS;
                    [ROUND - 1, 0, 1].map(|o| lows[(c + o) % ROUND]).into_iter().fold(f32::MAX, f32::min).max(-60.0)
                };
                // (In one round shape its places are closer where it turns in to the neck.)
                let el = low + (89.5 - low) * (r as f32 / DOWN as f32).powf(0.9 + 0.5 * self.ball);
                let p = grown::on_skull(az, el);
                // Curls don't end in one smooth line.
                let lump = self.curl * 0.09 * (hash((r * ACROSS + c) as u32, 167) - 0.4) * smooth(8.0, 30.0, el - self.starts(az)) * f32::from(r < DOWN);
                // A cartoon's head is another shape: well off it.
                let off = if self.puffs { 0.07 } else { 0.0 };
                let p = p + (p - MIDDLE).normalize() * (high(az, el) + lump + off);
                s.made.verts.push(s.made.at.len());
                s.made.at.push(p);
                s.made.uv.push(on_cap(az, el) / N as f32);
                s.comes.push(az);
                // Wet hair is darker.
                // Under what hangs over it there is less light.
                let under = if self.level.is_some() && !self.puffs { 0.3 * smooth(28.0 + 40.0 * smooth(0.0, 0.2, self.loft[0]), 0.0, el - self.starts(az)) * smooth(70.0, 110.0, az.abs()) } else { 0.0 };
                s.open.push(0.95 * (1.0 - 0.45 * gathers) * (1.0 - under) * (1.0 - 0.3 * self.done(p).gel));
            }
        }
        for r in 0..DOWN as u32 {
            for c in 0..ACROSS as u32 {
                let at = |r: u32, c: u32| r * ACROSS as u32 + c % ACROSS as u32;
                let [a, b, c, d] = [at(r, c), at(r, c + 1), at(r + 1, c + 1), at(r + 1, c)];
                s.made.indices.extend([a, b, c, a, c, d]);
            }
        }
        if self.fine > 0.0 {
            // Its flat pieces go straight from place to place, and the head is round: none of it
            // comes out between them.
            for _ in 0..3 {
                let mut up = vec![0.0f32; CAPPED];
                for t in s.made.indices.as_chunks::<3>().0 {
                    let t = t.map(|i| i as usize);
                    let [a, b, c] = t.map(|i| s.made.at[i]);
                    for (p, on) in [((a + b) * 0.5, [t[0], t[1]]), ((b + c) * 0.5, [t[1], t[2]]), ((a + c) * 0.5, [t[0], t[2]]), ((a + b + c) / 3.0, [t[0], t[2]])] {
                        let less = 0.02 - Skull::get().off(p);
                        if less > 0.0 && round(p).1 > -30.0 {
                            on.iter().for_each(|i| up[*i] = up[*i].max(less));
                        }
                    }
                }
                s.made.at.iter_mut().zip(up).for_each(|(p, up)| *p += grown::out(*p) * up.min(0.06));
            }
        }
        self.spike(&mut s);
        if self.puffs { self.puffed(&mut s, &high) } else { self.coils(&mut s, &high) }
        // The most unlike each other: by where they begin, go and end.
        let lines: Vec<(Vec<Vec3>, u32)> = guides.iter().map(|h| {
            let mut p = evenly(&h.at, POINTS);
            // Its waves are on the picture, most of them.
            for _ in 0..if self.wave > 0.0 && self.level.is_none_or(|l| l > 1.8) { 4 } else if self.wave > 0.0 { 2 } else { 1 } {
                let was = p.clone();
                (1..POINTS - 1).for_each(|i| p[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0);
            }
            (p, h.k)
        }).filter(|h| {
            // The hairline is on the cap's picture.
            let (az, el) = round(h.0[0]);
            let burns = |p: &Vec3| { let (az, el) = round(*p); (48.0..112.0).contains(&az.abs()) && el < 8.0 };
            el > self.starts(az) + if self.level.is_some() { 5.0 - 4.5 * self.over_face.max(self.fall).max(self.bangs[0].min(0.6)) * smooth(75.0, 55.0, az.abs()) } else { 8.0 } && !(self.level.is_none() && h.0.iter().any(burns))
        }).filter(|h| {
            // Nor any that ends up on the other side of the face than the rest.
            self.over_face == 0.0 || self.level.is_none() || !self.side_known() || h.0.iter().all(|p| p.z < 0.6 || round(*p).1 > 8.0 || p.x * if self.side(h.0[0]) { 1.0 } else { -1.0 } > 0.12)
        }).filter(|h| self.done(h.0[0]).spiky <= SPIKY).filter(|h| {
            // None that stands away from the rest by itself, as a loop.
            self.level.is_none() || h.0.iter().all(|p| { let (az, el) = round(*p); el < 5.0 || Skull::get().off(*p) < high(az, el) + 0.06 + 0.22 * (self.loft[0] + self.loft[1]) + 0.3 * self.over_face.max(self.fall).max(self.bangs[0].min(0.6)) * smooth(90.0, 50.0, az.abs()) })
        }).filter(|h| {
            // Nor one whose end comes up again.
            let low = h.0.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            self.level.is_none() || self.loft == [0.0; 2] || h.0[POINTS - 1].y < low + 0.07
        }).filter(|h| {
            // Nor one that ends where the nape is cut close, off the skin.
            let (az, el) = round(h.0[POINTS - 1]);
            self.taper == 0.0 || az.abs() < 100.0 || el > self.starts(az) + 1.3 * self.taper
        }).filter(|h| h.0.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() > 0.2).collect();
        let all = &lines;
        // Each goes with those round it, and one that goes nowhere near any others isn't drawn: what
        // is picked are those most unlike the rest.
        let lines = if self.level.is_some() { within(self.together(lines.clone())) } else { lines.clone() };
        let far = |a: &[Vec3], b: &[Vec3]| [(3, 0.6), (9, 1.0), (15, 1.0), (POINTS - 1, 0.9)].iter().map(|(i, w)| a[*i].distance_squared(b[*i]) * w).sum::<f32>();
        let mut left = vec![f32::MAX; lines.len()];
        let mut picked = vec![];
        let mut next = 0;
        // As close to each other, where some of it is in spikes.
        // Short curls stand up by themselves.
        let few = (1.0 - smooth(0.25, 0.75, self.curl) * f32::from(self.level.is_none())) * self.strips as f32;
        // Tufts are made of finer ones, where it has those.
        let few_left = (few * (1.0 - gathers) * (1.0 - smooth(0.0, 0.5, self.tufts) * smooth(0.0, 0.3, self.fine) * f32::from(self.level.is_none()))) as usize;
        let few = few_left * if self.level.is_some() { all.len() * 9 / 10 } else { lines.len() } / guides.len().max(1);
        while !lines.is_empty() && picked.len() < self.strips.min(few * 5 / 4).min(lines.len()).max(self.dense()) {
            picked.push(next);
            left.iter_mut().zip(&lines).for_each(|(l, h)| *l = l.min(far(&h.0, &lines[next].0)));
            // Those that lie on top count for more: the cap shows what is under them.
            next = (0..lines.len()).max_by(|a, b| {
                let much = |i: usize| left[i] * (0.4 + 0.6 * lit(lines[i].0[9]));
                much(*a).total_cmp(&much(*b))
            }).unwrap();
        }
        let mut shots = vec![];
        if self.puffs {
            // What hangs is puffs too, in rows round the head from ear to ear.
            for row in 0..self.level.map_or(0, |l| ((l + 0.75) / 0.36).ceil() as u32) {
                for c in 0..11 {
                    let k = 13000 + row * 100 + c;
                    let az = 86.0 + (c as f32 + 0.5 * (row % 2) as f32) * 18.0;
                    let top = grown::on_skull(az, 2.0);
                    let out = grown::out(top).with_y(0.0).normalize_or(Vec3::Z);
                    let mid = top + out * (high(az, 2.0) * 0.7 - 0.05 * row as f32) - Vec3::Y * (0.36 * row as f32 + 0.1 * hash(k, 721));
                    s.puff(mid, out, 0.3 * (0.88 + 0.3 * hash(k, 720)), if az > 180.0 { az - 360.0 } else { az }, true);
                }
            }
            s.spikes.end = s.made.at.len();
            picked.clear();
        }
        for (j, &i) in picked.iter().enumerate() {
            let (p, k) = &lines[i];
            // What is loose among solid locks ends before they do.
            let shorter = evenly(&p[..POINTS - (6.0 * gathers) as usize], POINTS);
            let p = if gathers > 0.0 { &shorter } else { p };
            // To the next ones on either side, where it is.
            let mut wide: Vec<f32> = p.iter().enumerate().map(|(n, q)| {
                let mut near = [f32::MAX; 3];
                for o in picked.iter().filter(|o| **o != i) {
                    let d = (n.saturating_sub(2)..(n + 3).min(POINTS)).map(|m| lines[*o].0[m].distance_squared(*q)).fold(f32::MAX, f32::min);
                    if d < near[2] {
                        near[2] = d;
                        near.sort_by(f32::total_cmp);
                    }
                }
                (near[2].sqrt() * 1.05 * self.wide * (1.0 + 0.3 * smooth(-0.6, -1.4, q.y - MIDDLE.y))).clamp(0.05, 0.36 - 0.17 * self.curl)
            }).collect();
            for _ in 0..3 {
                let was = wide.clone();
                (1..POINTS - 1).for_each(|n| wide[n] = (was[n - 1] + was[n] * 2.0 + was[n + 1]) / 4.0);
            }
            let few = self.level.is_some() && j % 8 == 7;
            // Narrow where it comes out of the rest.
            let swept = self.over_face.max(self.fall).max(self.bangs[0].min(0.6)) > 0.5 && self.level.is_some() && round(p[0]).0.abs() < 70.0;
            wide.iter_mut().enumerate().for_each(|(n, w)| *w *= 0.3 + 0.7 * smooth(0.0, if swept { 0.12 } else { 0.35 }, n as f32 / (POINTS - 1) as f32));
            if self.level.is_some() {
                // Drawn, a lock comes to a point.
                wide.iter_mut().enumerate().for_each(|(n, w)| *w *= 1.0 - 0.8 * self.drawn * smooth(0.62, 1.0, n as f32 / (POINTS - 1) as f32));
            }
            if self.level.is_none() && self.tufts > 0.0 {
                wide.iter_mut().enumerate().for_each(|(n, w)| *w *= 1.0 - 0.75 * self.tufts * smooth(0.4, 1.0, n as f32 / (POINTS - 1) as f32));
            }
            let sides = across(p, (hash(*k, 64) - 0.5) * if self.toned > 0.0 { 0.1 } else if self.level.is_some() { 0.5 } else { 0.2 });
            let cell = if few { DENSE + j / 8 % 2 } else if shots.len() < self.dense() { shots.push((p.clone(), sides.clone(), wide.clone())); shots.len() - 1 } else {
                // The picture of one that grows near it.
                (0..self.dense()).min_by(|a, b| { let of = |c: usize| shots[c].0[0].distance(p[0]) + 0.6 * hash(*k, 400 + c as u32); of(*a).total_cmp(&of(*b)) }).unwrap()
            };
            if few_left == 0 || gathers * self.over_face > 0.3 && round(p[0]).0.abs() < 75.0 {
                continue;
            }
            let turned = hash(*k, 66) > 0.5;
            let (low, _) = round(*p.iter().rev().find(|q| q.y > MIDDLE.y - 2.0).unwrap_or(&p[0]));
            let first = s.made.at.len() as u32;
            // Short ones are only their ends: the rest is on the cap.
            let from = if self.level.is_some() { 0 } else { 7 };
            let kept: Vec<usize> = fewest(&p[from..], if self.fall.max(self.bangs[0]) > 0.0 { 0.012 } else if self.wave > 0.0 { 0.02 } else if self.level.is_some() { 0.03 } else { 0.014 }).into_iter().map(|n| n + from).collect();
            for &n in &kept {
                let o = grown::out(p[n]);
                let much = if self.level.is_some() { lit(p[n]).max(0.95 * smooth(-25.0, 15.0, round(p[n]).1)).max(0.72) } else { 0.95 } * (0.9 + 0.15 * hash(*k, 65)) * (1.0 - 0.3 * self.done(p[n]).gel);
                for x in [-1.0f32, 1.0] {
                    let mut q = p[n] + sides[n] * x * wide[n];
                    let (az, el) = round(q);
                    // Its edges lie on the cap, not in it.
                    let least = if self.level.is_none() || el > self.starts(az) { high(az, el) + 0.012 } else { 0.012 };
                    let off = Skull::get().off(q);
                    if off < least && el > -30.0 {
                        q += o * (least - off);
                    }
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(q);
                    s.made.uv.push(at_cell(cell, if turned { 0.5 - x * 0.5 } else { x * 0.5 + 0.5 }, n as f32 / (POINTS - 1) as f32));
                    s.comes.push(low);
                    s.open.push(much);
                }
            }
            if self.level.is_some() {
                s.locks.push(crate::settle::Lock { first: first as usize, rows: kept.len(), round: 2, sheet: false });
            }
            s.ladder(first, kept.len());
        }
        if gathers > 0.0 {
            if let Some((shape, touch)) = &self.laid { self.by_hand(shape, touch, &mut s) } else { self.bodies(&mut s) }
        }
        if self.level.is_some_and(|l| l > 1.8) && !self.puffs {
            self.curtain(all, &mut s);
        }
        let under = s.made.at.len();
        let by_hand = self.laid.is_some() && (self.toned > 0.0 || self.is_combed());
        if self.strays > 0.0 && !self.puffs && !by_hand {
            let from = s.runs.len();
            self.stray(hairs, &crowd, &high, &mut s);
            s.runs[from..].iter_mut().for_each(|r| r.single = true);
        }
        if self.fine > 0.0 && by_hand {
            s.deep = vec![Vec2::new(if self.is_combed() { 0.08 } else { 0.6 }, 0.5); s.made.at.len()];
            let (from, of) = &s.laid;
            s.deep[*from..].iter_mut().zip(of).for_each(|(d, l)| *d = Vec2::new(l.y, l.z));
        } else if self.fine > 0.0 {
            self.hairline(hairs, &mut s);
            let line = under..s.made.at.len();
            self.layer(hairs, &crowd, &high, &lit, &mut s);
            self.deepen(&crowd, under, line, &mut s);
        }
        let head = Arc::new(self.drawn(hairs, &shots, &high));
        s.drawn = Some([head.clone(), head]);
        s
    }

    /// The locks it gathers into, as ropes: each out of its own place on the scalp, as thick as the
    /// room there, up off it and over, on or beside the others and never in them.
    fn ropes(&self) -> Vec<Rope> {
        let skull = Skull::get();
        let n = ((78.0 - 36.0 * self.bind) * (self.strips as f32 / 150.0).clamp(0.6, 1.5)) as usize;
        // As far from each other as can be.
        let all: Vec<(Vec3, u32)> = self.roots(1400, 3).into_iter().filter(|(p, _)| { let (az, el) = round(*p); el > self.starts(az) + 2.5 }).collect();
        let (mut left, mut roots, mut next) = (vec![f32::MAX; all.len()], vec![], 0);
        while roots.len() < n.min(all.len()) {
            roots.push(all[next]);
            left.iter_mut().zip(&all).for_each(|(l, h)| *l = l.min(h.0.distance_squared(all[next].0)));
            next = (0..all.len()).max_by(|a, b| left[*a].total_cmp(&left[*b])).unwrap();
        }
        let room = left.iter().copied().fold(0.0, f32::max).sqrt();
        let mut ropes: Vec<Rope> = over(&roots, |(root, k)| {
            let mut at = self.grow(*root, *k);
            for _ in 0..6 {
                let was = at.clone();
                (1..POINTS - 1).for_each(|i| at[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0);
            }
            // Not so far off as loose hair, which lies on more of it.
            at.iter_mut().skip(1).for_each(|p| { let (off, el) = (skull.off(*p), round(*p).1); *p -= grown::out(*p) * (off - 0.3 - 0.4 * self.loft[1]).max(0.0) * 0.8 * smooth(-25.0, 15.0, el); });
            Rope { at: evenly(&at, POINTS), k: *k, half: (room * 0.62).clamp(0.09, 0.24) * (0.8 + 0.45 * hash(*k, 741)), over: round(*root).1 }
        });
        let rest: Vec<Vec<Vec3>> = ropes.iter().map(|r| r.at.clone()).collect();
        const STEPS: usize = 40;
        for step in 0..STEPS {
            let now = ropes.clone();
            let firm = step as f32 / STEPS as f32;
            let next = over(&(0..now.len()).collect::<Vec<_>>(), |&i| {
                let rope = &now[i];
                let part = rest[i][0].distance(rest[i][1]);
                let mut q = rope.at.clone();
                for n in 1..POINTS {
                    let t = n as f32 / (POINTS - 1) as f32;
                    // It keeps the way it grew, the less the further out, and hangs.
                    let back = (rest[i][n] - q[n]) * (0.10 * (1.0 - 0.7 * t));
                    q[n] += back + Vec3::NEG_Y * 0.012 * t;
                    let o = grown::out(q[n]);
                    let own = rope.thick(t);
                    for (j, other) in now.iter().enumerate().filter(|x| x.0 != i) {
                        // The nearest of its places.
                        if other.at[n].distance_squared(q[n]) > 4.0 { continue }
                        let Some((m, d)) = (1..POINTS).map(|m| (m, other.at[m].distance_squared(q[n]))).min_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
                        let (d, room) = (d.sqrt(), (own + other.thick(m as f32 / (POINTS - 1) as f32)) * 0.82);
                        if d >= room { continue }
                        let away = (q[n] - other.at[m]) / d.max(1e-4);
                        // What grows higher up goes over the rest.
                        let above = ((rope.over - other.over) / 14.0 + if i > j { 0.15 } else { -0.15 }).clamp(-1.0, 1.0);
                        let to = (away + o * above * 0.9).normalize_or(o);
                        q[n] += to * (room - d) * 0.32 * smooth(0.0, 0.25, t) * if to.dot(o) < 0.0 { 0.5 } else { 1.0 };
                    }
                    let (_, el) = round(q[n]);
                    let least = own * 0.75 * smooth(0.0, 0.12, t);
                    let off = skull.off(q[n]);
                    if off < least && el > -40.0 {
                        q[n] += o * (least - off);
                    }
                    // Nor does it stand off in an arch: it lies on what is under it.
                    let most = own * 1.1 + 0.05 + 0.5 * (self.loft[0] + self.loft[1] * smooth(-0.5, 0.75, q[n].z - MIDDLE.z));
                    q[n] -= o * (off - most).max(0.0) * 0.8 * smooth(-25.0, 15.0, el);
                    q[n] = past_ear(q[n]);
                    let d = (q[n] - q[n - 1]).normalize_or(Vec3::NEG_Y);
                    q[n] = q[n - 1] + d * part;
                }
                // It doesn't bend sharply.
                let was = q.clone();
                (2..POINTS - 1).for_each(|n| q[n] = q[n].lerp((was[n - 1] + was[n + 1]) * 0.5, 0.35 + 0.15 * firm));
                q
            });
            ropes.iter_mut().zip(next).for_each(|(r, at)| r.at = at);
        }
        for r in &mut ropes {
            let of = |s: u32| hash(r.k, 750 + s);
            let part = r.at[0].distance(r.at[1]);
            let sides = across(&r.at, 0.0);
            let turn = 0.05 * round(r.at[0]).0 + 2.2 * of(1);
            let p = r.at.clone();
            for n in 1..POINTS {
                let gone = n as f32 * part;
                let t = n as f32 / (POINTS - 1) as f32;
                let o = grown::out(p[n]);
                let a = gone / (self.length * 1.45) * std::f32::consts::TAU + turn;
                let much = self.wave * 1.15 * smooth(0.5, 2.0, gone);
                // And its end curls: out to its side, and up.
                let way = Vec3::new(p[n].x, 0.0, (p[n].z - MIDDLE.z).min(0.0)).normalize_or(Vec3::X);
                let curl = self.ends * (0.35 + 0.65 * of(2)) * smooth(0.62, 1.0, t).powi(2) * 0.5;
                r.at[n] = p[n] + sides[n] * a.sin() * much + o * (a.cos() + 0.6) * much * 0.5 + (way + Vec3::Y * 0.8 * f32::from(self.ends > 0.0)) * curl;
            }
        }
        ropes
    }

    /// Locks laid by hand: each as solid as it was made, dark in its middle, with its hairs in
    /// layers over it that go out past its edges and its end.
    fn by_hand(&self, shape: &crate::hairdo::Shape, touch: &crate::locks::Touch, s: &mut Strips) {
        use crate::locks::ROUND as RING;
        let all = crate::locks::laid(shape, touch);
        if self.is_combed() {
            return self.combed(shape, &all, s);
        }
        let last = all.first().map_or(0, |l| l.rings.len() - 1);
        // The middle of each, and how thick it is there.
        let mids: Vec<Vec<(Vec3, f32)>> = all.iter().map(|l| l.rings.iter().map(|r| {
            let c = r.iter().sum::<Vec3>() / RING as f32;
            (c, r.iter().map(|p| p.distance(c)).sum::<f32>() / RING as f32)
        }).collect()).collect();
        let shade = |i: usize, p: Vec3| mids.iter().enumerate().filter(|m| m.0 != i).map(|(_, m)| {
            let (d, half) = m.iter().map(|(c, half)| (c.distance_squared(p), *half)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            1.0 - 0.4 * smooth(1.7, 0.8, d.sqrt() / half.max(0.03))
        }).product::<f32>().max(0.25);
        let low = |i: usize| round(mids[i].iter().rev().find(|q| q.0.y > MIDDLE.y - 2.0).unwrap_or(&mids[i][0]).0).0;
        let shine = |l: &crate::locks::Laid, t: f32| (0.66 + 0.34 * smooth(0.0, 0.16, t)) * (0.85 + 0.75 * (-((t - l.light) / 0.13).powi(2)).exp()) * (1.0 - 0.25 * smooth(0.75, 1.0, t)) * if l.under { 0.6 } else { 1.0 };
        let from = s.made.at.len();
        let lot = |i: usize| hash(i as u32, 897);
        let mut told: Vec<Vec3> = vec![];
        // How round a lock looks: light along its middle, dark down both sides.
        let ridge = |turn: f32| 0.12 + 0.88 * smooth(0.05, 0.85, (turn * std::f32::consts::TAU).sin());
        // With fine strips over them there is only as much of the locks as their shape needs: places
        // where they bend, and one flat side towards the head.
        let lean = self.fine > 0.0;
        // The less it is painted, the less there is of the locks themselves. (Looser than this they
        // are combed: [`Cut::is_combed`].)
        let loose = if lean { (1.0 - self.toned).min(0.4) } else { 0.0 };
        let ridge = |turn: f32| ridge(turn) + (1.0 - ridge(turn)) * 0.75 * loose;
        let bends: Vec<Vec<usize>> = mids.iter().zip(&all).map(|(m, l)| {
            let line: Vec<Vec3> = m.iter().map(|c| c.0).collect();
            fewest(&line, if l.under { 0.03 } else { 0.015 - 0.012 * self.fine })
        }).collect();
        let rows: Vec<usize> = (0..=last).filter(|i| i % 2 == 0 || *i == last).collect();
        let round_it: Vec<usize> = if lean { vec![0, 2, 3, 5, 7, RING] } else { (0..=RING).step_by(2).collect() };
        for (i, l) in all.iter().enumerate() {
            let first = s.made.at.len();
            let cell = TUFTS + i % (CELLS - TUFTS);
            let rows = if lean { &bends[i] } else { &rows };
            for &n in rows {
                let t = n as f32 / last as f32;
                // Under loose strands it stops short of their ends: its own tip isn't seen by itself.
                let n = (n as f32 * (1.0 - 0.16 * loose)).round() as usize;
                for &c in &round_it {
                    let a = c as f32 / RING as f32 * std::f32::consts::TAU;
                    // And comes up out of the scalp from next to nothing, not cut off flat.
                    let root = loose * (1.0 - smooth(0.0, 5.0, n as f32));
                    let p = l.rings[n][c % RING].lerp(mids[i][n].0, 0.15 * loose + 0.75 * root) - grown::out(mids[i][n].0) * mids[i][n].1 * 0.5 * root;
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(p);
                    s.made.uv.push(at_cell(cell, 0.5 - 0.42 * a.cos(), 0.03 + 0.74 * t));
                    s.comes.push(low(i));
                    told.push(Vec3::new(t, shade(i, p) * ridge(c as f32 / RING as f32) * (1.0 - 0.7 * loose) * if l.under { 0.6 } else { 1.0 }, lot(i)));
                    s.open.push(shine(l, t) * shade(i, p) * (0.42 + 0.58 * smooth(-0.2, 0.8, a.sin())));
                }
            }
            let wide = round_it.len();
            let at = |r: usize, c: usize| (first + r * wide + c) as u32;
            for r in 0..rows.len() - 1 {
                for c in 0..wide - 1 {
                    let [a, b, d, e] = [at(r, c), at(r, c + 1), at(r + 1, c), at(r + 1, c + 1)];
                    s.made.indices.extend([a, d, b]);
                    if r + 2 < rows.len() {
                        s.made.indices.extend([d, e, b]);
                    }
                }
            }
        }
        s.bodies = from..s.made.at.len();
        // They hang as they were laid: none is left to fall ([`crate::settle`]).
        // Its hairs: over the outside of it, from one edge to the other.
        const OVER: usize = 5;
        // (A cartoon's are smooth.)
        for (i, l) in all.iter().enumerate().filter(|l| !l.1.under && !touch.smooth) {
            for j in 0..OVER {
                let k = (i * 16 + j) as u32 + 21000;
                let of = |s: u32| hash(k, s);
                let turn = (j as f32 / (OVER - 1) as f32 * 1.06 - 0.03 + 0.05 * (of(1) - 0.5)) * 0.5;
                let first = s.made.at.len() as u32;
                // On the rows of what it lies on, or it stands off it where that bends.
                let begin = 2 + 2 * (of(2) * 3.0) as usize;
                let steps: Vec<usize> = if lean { std::iter::once(begin).chain(bends[i].iter().copied().filter(|n| *n > begin)).collect() } else { (begin..last).step_by(2).chain([last]).collect() };
                let cell = (k as usize * 5 + i) % self.dense();
                let end = (0.06 + 0.22 * of(3)) * if self.fine > 0.0 { 0.25 } else { 1.0 };
                let apart = if self.fine > 0.0 { 0.3 } else { 1.0 };
                for &n in &steps {
                    let t = n as f32 / last as f32;
                    let (c, half) = mids[i][n];
                    let ring = |a: f32| { let x = a.rem_euclid(1.0) * RING as f32; let (f, k) = (x.floor(), x.fract()); l.rings[n][f as usize % RING].lerp(l.rings[n][(f as usize + 1) % RING], k) };
                    let p = ring(turn);
                    let o = (p - c).normalize_or(grown::out(c));
                    let along = (mids[i][(n + 1).min(last)].0 - mids[i][n - 1].0).normalize_or(Vec3::NEG_Y);
                    let side = along.cross(o).normalize_or(Vec3::X);
                    // Off it a little, and apart towards its end.
                    let frays = smooth(0.6, 1.0, t);
                    let q = p + o * (0.012 + 0.012 * of(4) + 0.04 * frays * of(5)) + side * (of(6) - 0.5) * 0.16 * apart * frays + if n == last { along * end } else { Vec3::ZERO };
                    let sunk = loose * (1.0 - smooth(0.0, 6.0, (n - begin) as f32));
                    let q = q - o * half * 0.45 * sunk;
                    let w = (half * 0.62).max(0.05) * (0.5 - 0.46 * loose + (0.5 + 0.46 * loose) * smooth(begin as f32, begin as f32 + 6.0, n as f32)) * (1.0 - 0.75 * smooth(0.78, 1.0, t));
                    for x in [-1.0f32, 1.0] {
                        s.made.verts.push(s.made.at.len());
                        // Its edges lie down round the lock.
                        s.made.at.push(q + side * x * w - o * (w * w / (2.0 * half.max(0.08))).min(w * 0.25));
                        s.made.uv.push(at_cell(cell, x * 0.5 + 0.5, t));
                        s.comes.push(low(i));
                        told.push(Vec3::new(t, shade(i, q) * ridge(turn + x * 0.06) * (1.0 - 0.7 * sunk), lot(i)));
                        s.open.push((shine(l, t) * shade(i, q) * (0.62 + 0.5 * smooth(0.0, 0.8, (turn * std::f32::consts::TAU).sin()))).min(1.35) * (0.88 + 0.24 * of(7)));
                    }
                }
                s.ladder(first, steps.len());
            }
        }
        // Painted, finer ones round them: along their edges and out past their ends.
        let most = if self.fine > 0.0 { self.budget() } else { 0 };
        let seen: Vec<usize> = (0..all.len()).filter(|i| !all[*i].under).collect();
        let mut k = 0u32;
        while !seen.is_empty() && s.made.indices.len() / 3 < most {
            let i = seen[k as usize % seen.len()];
            let l = &all[i];
            let of = |s: u32| hash(k + 40_000, s);
            // Most of them by one edge or the other.
            let edge = 0.16 * of(1).powi(2);
            let turn = if of(2) < 0.75 * (1.0 - loose) { if of(3) < 0.5 { edge } else { 0.5 - edge } } else { 0.5 * of(3) };
            // Each a little its own way: beside where the lock is, off it, and in waves.
            let (aside, off) = ((of(14) - 0.5) * 1.5 * loose, loose * (0.02 + 0.07 * of(15) + 0.12 * of(16).powi(6)));
            let (bend, turned) = ((0.02 + 0.035 * of(17)) * loose, of(18) * 6.3);
            let single = loose > 0.0 && self.has_ones() && of(19) < 0.3 * self.strays;
            let begin = 2 + 2 * (of(4) * last as f32 * 0.3) as usize;
            let steps: Vec<usize> = std::iter::once(begin).chain(bends[i].iter().copied().filter(|n| *n > begin)).collect();
            let first = s.made.at.len() as u32;
            let (end, flip) = ((0.02 + 0.09 * of(5)) * (1.0 + 2.0 * loose * of(20)), of(6) < 0.5);
            for &n in &steps {
                let t = n as f32 / last as f32;
                let (c, half) = mids[i][n];
                let x = turn.rem_euclid(1.0) * RING as f32;
                let p = l.rings[n][x as usize % RING].lerp(l.rings[n][(x as usize + 1) % RING], x.fract());
                let o = (p - c).normalize_or(grown::out(c));
                let along = (mids[i][(n + 1).min(last)].0 - mids[i][n - 1].0).normalize_or(Vec3::NEG_Y);
                let side = along.cross(o).normalize_or(Vec3::X);
                let frays = smooth(0.55, 1.0, t);
                let q = p + o * (0.02 + 0.02 * of(7) + 0.05 * frays * (of(8) - 0.2)) + side * (of(9) - 0.5) * 0.05 * frays + if n == last { along * end } else { Vec3::ZERO };
                let spread = smooth(0.0, 0.5, t) * (1.0 - 0.45 * smooth(0.6, 1.0, t));
                let q = q + side * (aside * half * spread + bend * ((t * 9.0 + turned).sin() - turned.sin()) * smooth(0.0, 0.4, t)) + o * off * if single { 1.6 } else { 1.0 } * smooth(0.0, 0.4, t);
                // Where it begins it is down among the others.
                let sunk = loose * (1.0 - smooth(0.0, 5.0, (n - begin) as f32));
                let q = q - o * half * 0.35 * sunk;
                let w = if single { fine::THIN } else { 0.03 + 0.035 * of(10) + 0.04 * loose } * smooth(-2.0 + 1.6 * loose, 5.0 + 3.0 * loose, n as f32 - begin as f32) * (1.0 - 0.7 * smooth(0.7, 1.0, t));
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(q + side * x * w - o * (w * w / (2.0 * half.max(0.08))).min(w * 0.25));
                    s.made.uv.push(if single { fine::at_one((of(11) * 32.0) as usize % 32, 0.5 + x * 0.5, (n - begin) as f32 / (last - begin) as f32) } else { fine::at_wisp((of(11) * 12.0) as usize % 12, if flip { 0.5 - x * 0.5 } else { 0.5 + x * 0.5 }, (n - begin) as f32 / (last - begin) as f32) });
                    s.comes.push(low(i));
                    told.push(Vec3::new(t, shade(i, q) * ridge(turn).max(0.35 * of(13)) * (1.0 - 0.6 * sunk), lot(i)));
                    s.open.push((shine(l, t) * shade(i, q)).min(1.2) * (0.9 + 0.2 * of(12)));
                }
            }
            s.ladder(first, steps.len());
            s.runs.last_mut().unwrap().single = single;
            k += 1;
        }
        s.laid = (from, told);
    }

    fn bodies(&self, s: &mut Strips) {
        /// Places round one, the last where the first is.
        const RING: usize = 8;
        /// And how many of those down it.
        const ROWS: usize = 20;
        let from = s.made.at.len();
        let ropes = self.ropes();
        for (i, rope) in ropes.iter().enumerate() {
            let (mut line, k) = (evenly(&rope.at, ROWS), rope.k);
            // It comes out of the scalp.
            let into = grown::out(line[0]) * 0.12;
            line[0] -= into;
            let sides = across(&line, 0.0);
            let (low, _) = round(*line.iter().rev().find(|q| q.y > MIDDLE.y - 2.0).unwrap_or(&line[0]));
            let first = s.made.at.len();
            let cell = TUFTS + k as usize % (if self.curl > 0.25 { CURLED } else { CELLS } - TUFTS);
            let light = 0.9 + 0.2 * hash(k, 742);
            for n in 0..ROWS {
                let t = n as f32 / (ROWS - 1) as f32;
                let along = (line[(n + 1).min(ROWS - 1)] - line[n.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let mut ahead = along.cross(sides[n]).normalize_or(grown::out(line[n]));
                if ahead.dot(grown::out(line[n])) < 0.0 {
                    ahead = -ahead;
                }
                // A dread is as thick to its end, and lumpy.
                let half = rope.thick(t).max(rope.half * 0.62 * self.twist * f32::from(n + 1 < ROWS)) * (1.0 + self.twist * 0.24 * (hash(k + n as u32 * 31, 743) - 0.5));
                for c in 0..RING {
                    let a = c as f32 / (RING - 1) as f32 * std::f32::consts::TAU;
                    let q = line[n] + (sides[n] * a.cos() + ahead * a.sin() * (0.72 + 0.28 * self.twist)) * half;
                    // Dark where it lies against others.
                    let near = ropes.iter().enumerate().filter(|o| o.0 != i).map(|(_, o)| {
                        let (m, d) = (0..POINTS).map(|m| (m, o.at[m].distance_squared(q))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                        1.0 - 0.42 * smooth(1.75, 0.9, d.sqrt() / o.thick(m as f32 / (POINTS - 1) as f32).max(0.03))
                    }).product::<f32>().max(0.3);
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(q);
                    s.made.uv.push(at_cell(cell, 0.5 - 0.42 * (a + self.twist * 9.0 * t).cos(), 0.03 + 0.74 * t));
                    s.comes.push(low);
                    s.open.push(light * near * (0.7 + 0.3 * smooth(-0.5, 0.6, a.sin())) * (1.0 - 0.3 * self.done(line[n]).gel));
                }
            }
            let at = |r: usize, c: usize| (first + r * RING + c) as u32;
            let q = |i: u32| s.made.at[i as usize];
            let r = ROWS / 2;
            // Which way round its places go, for its outside to be out.
            let (a, b, c) = (q(at(r, 2)), q(at(r, 3)), q(at(r + 1, 2)));
            let out = (b - a).cross(c - a).dot(a - line[r]) > 0.0;
            for r in 0..ROWS - 1 {
                for c in 0..RING - 1 {
                    let [a, b, d, e] = [at(r, c), at(r, c + 1), at(r + 1, c), at(r + 1, c + 1)];
                    s.made.indices.extend(if out { [a, b, d, b, e, d] } else { [b, a, d, e, b, d] });
                }
            }
            s.locks.push(crate::settle::Lock { first, rows: ROWS, round: RING, sheet: false });
        }
        s.bodies = from..s.made.at.len();
    }

    /// Those of `lines` that lie among others, drawn in towards them.
    fn together(&self, lines: Vec<(Vec<Vec3>, u32)>) -> Vec<(Vec<Vec3>, u32)> {
        const BY: usize = 7;
        let all = over(&(0..lines.len()).collect::<Vec<_>>(), |&i| {
            let p = &lines[i].0;
            let mut near: Vec<(f32, usize)> = lines.iter().enumerate().filter(|l| l.0 != i && self.side(l.1.0[0]) == self.side(p[0])).map(|(j, l)| ((2..POINTS).step_by(3).map(|n| l.0[n].distance_squared(p[n])).fold(0.0, f32::max), j)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.truncate(BY);
            let apart = near.last().map_or(f32::MAX, |n| n.0.sqrt());
            // Its roots stay where they are.
            let at = (0..POINTS).map(|n| {
                let mid = near.iter().map(|(_, j)| lines[*j].0[n]).sum::<Vec3>() / near.len().max(1) as f32;
                p[n].lerp(mid, 0.65 * smooth(1.0, 6.0, n as f32))
            }).collect::<Vec<_>>();
            (apart, (at, lines[i].1))
        });
        let mut far: Vec<f32> = all.iter().map(|a| a.0).collect();
        far.sort_by(f32::total_cmp);
        let most = far.get(far.len() * 82 / 100).copied().unwrap_or(f32::MAX);
        all.into_iter().filter(|a| a.0 <= most).map(|a| a.1).collect()
    }

    /// Hair pinched into points: each a cone with strands on it, out of the cap.
    fn spike(&self, s: &mut Strips) {
        const SIDES: usize = 5;
        const RINGS: usize = 2;
        let from = s.made.at.len();
        // One to every so much of the head.
        let all = (230.0 / (self.spike * self.spike)) as usize;
        for i in 0..all {
            let k = i as u32 + 7000;
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / all as f32;
            let loose = 200.0 / (all as f32).sqrt();
            let (az, el) = ((i as f32 * 137.507_77 + loose * 0.5 * (hash(k, 1) - 0.5)).rem_euclid(360.0) - 180.0, y.asin().to_degrees() + loose * 0.4 * (hash(k, 2) - 0.5));
            let root = grown::on_skull(az, el);
            let done = self.done(root);
            let low = el - self.starts(az);
            if done.spiky <= SPIKY || low < 4.0 + 0.5 * self.taper * smooth(62.0, 100.0, az.abs()) || self.level.is_none() && in_ear(&root) {
                continue;
            }
            let much = smooth(0.0, 1.0, done.spiky);
            // As long as the hair is there: long hair won't stand further than this.
            let long = if self.level.is_some() { 1.3 } else { self.long(root, k).clamp(0.16, 1.3) } * (0.8 + 0.4 * hash(k, 3)) * (0.35 + 0.65 * much);
            let n = grown::out(root);
            // At the sides they lie back more than they stand.
            let lean = self.flows(root, root) * (0.25 + 0.45 * done.combed + 0.7 * smooth(45.0, 5.0, el));
            let by = Vec3::new(hash(k, 4) - 0.5, hash(k, 5) - 0.5, hash(k, 6) - 0.5);
            let dir = (n + lean + by * 0.5).normalize();
            let side = dir.cross(self.flows(root, root)).normalize_or(Vec3::X);
            let ahead = side.cross(dir);
            let wide = 0.19 * self.spike * (0.85 + 0.3 * hash(k, 7)) * smooth(0.0, 0.5, long).max(0.45);
            let first = s.made.at.len() as u32;
            let mut put = |p: Vec3, x: f32, t: f32| {
                s.made.verts.push(s.made.at.len());
                s.made.at.push(p);
                s.made.uv.push(at_cell(TUFTS + k as usize % (if self.curl > 0.25 { CURLED } else { CELLS } - TUFTS), x, t));
                s.comes.push(az);
                // Little light gets down between them.
                s.open.push((0.62 + 0.4 * smooth(0.0, 0.6, t)) * (0.9 + 0.2 * hash(k, 8)) * (1.0 - 0.2 * done.gel));
            };
            for r in 0..RINGS {
                let t = r as f32 * 0.45;
                // Bent over a little towards the point.
                let mid = root + dir * (long * t - 0.02) + (lean + by * 0.4) * (0.22 * long * t * t);
                let half = wide * (1.0 - t).powf(0.8) * if r == 0 { 1.15 } else { 1.0 };
                for c in 0..=SIDES {
                    let a = c as f32 / SIDES as f32 * std::f32::consts::TAU;
                    // There and back over the middle of the picture, where it has no gaps.
                    let x = 0.5 - 0.42 * (a + k as f32).cos();
                    put(mid + (side * a.cos() + ahead * a.sin() * 0.8) * half, x, 0.9 * t);
                }
            }
            put(root + dir * (long - 0.02) + (lean + by * 0.4) * (0.22 * long), 0.5, 0.97);
            let ring = SIDES as u32 + 1;
            for r in 0..RINGS as u32 {
                for c in 0..SIDES as u32 {
                    let [a, b] = [first + r * ring + c, first + r * ring + c + 1];
                    if r + 1 == RINGS as u32 {
                        s.made.indices.extend([b, a, first + ring * RINGS as u32]);
                    } else {
                        s.made.indices.extend([b, a, b + ring, b + ring, a, a + ring]);
                    }
                }
            }
        }
        s.spikes = from..s.made.at.len();
    }

    /// A cartoon's: round, all over the cap.
    fn puffed(&self, s: &mut Strips, high: &dyn Fn(f32, f32) -> f32) {
        // On what is larger than the head there are more of them, and larger.
        let large = self.ball * self.top;
        let all = 190 + (70.0 * large) as usize;
        for i in 0..all {
            let k = i as u32 + 12000;
            let (az, el) = ((i as f32 * 137.507_77 + 6.0 * (hash(k, 1) - 0.5)).rem_euclid(360.0) - 180.0, (1.0 - 2.0 * (i as f32 + 0.5) / all as f32).asin().to_degrees());
            let root = grown::on_skull(az, el);
            if el - self.starts(az) < 4.0 + 0.35 * self.taper * smooth(62.0, 100.0, az.abs()) || self.level.is_some() && el < -12.0 || self.level.is_none() && in_ear(&root) {
                continue;
            }
            let long = if self.level.is_some() { 1.0 } else { let long = self.long(root, k); long + (self.out_to(az, el) - long).max(0.0) * self.ball };
            let wide = (0.17 + 0.17 * smooth(0.1, 0.8, long)) * (0.85 + 0.35 * hash(k, 3)) * (1.0 + 0.6 * large * smooth(4.0, 30.0, el - self.starts(az)));
            let n = grown::out(root);
            s.puff(root + n * (high(az, el) + 0.07 - 0.15 * wide), n, wide, az, false);
        }
    }

    /// Curls that stand up out of the cap, all over it: each a small card with a bunch of them on it.
    fn coils(&self, s: &mut Strips, high: &dyn Fn(f32, f32) -> f32) {
        let much = smooth(0.25, 0.75, self.curl);
        // Where they come out of, in one round shape, and which way is out of that there.
        let on = |az: f32, el: f32| { let p = grown::on_skull(az, el); p + grown::out(p) * high(az, el) };
        let slope = |az: f32, el: f32| (on(az + 3.0, el) - on(az - 3.0, el)).cross(on(az, el + 3.0) - on(az, el - 3.0));
        // Made finely there are more of them, and smaller. As close to each other wherever it is
        // larger than the head: of so many more, those are left that it has room for.
        const MORE: f32 = 6.0;
        let more = if self.ball > 0.0 { MORE } else { 1.0 };
        let all = (780.0 * much * (1.0 + 3.5 * self.fine) * more) as usize;
        let begin = s.made.at.len();
        for i in 0..all {
            let k = i as u32 + 9000;
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / all as f32;
            let loose = 200.0 / (all as f32).sqrt();
            let (az, el) = ((i as f32 * 137.507_77 + loose * 0.6 * (hash(k, 1) - 0.5)).rem_euclid(360.0) - 180.0, y.asin().to_degrees() + loose * 0.5 * (hash(k, 2) - 0.5));
            let root = grown::on_skull(az, el);
            let low = el - self.starts(az);
            let done = self.done(root);
            if self.ball > 0.0 && (low < 0.0 || hash(k, 12) * more > 1.0 + self.ball * (slope(az, el).length() / (0.011 * el.to_radians().cos().max(0.05)) - 1.0)) {
                continue;
            }
            if low < 3.0 + 0.4 * self.taper * smooth(62.0, 100.0, az.abs()) || self.level.is_some() && el < -12.0 || done.spiky > SPIKY || self.level.is_none() && in_ear(&root) {
                continue;
            }
            let n = grown::out(root);
            let n = if self.ball > 0.0 { n.lerp(slope(az, el).normalize_or(n), self.ball).normalize_or(n) } else { n };
            // No longer than the hair there is.
            let long = if self.level.is_some() { 1.0 } else { let long = self.long(root, k); long + (self.out_to(az, el) - long).max(0.0) * self.ball };
            let tall = (0.3 * smooth(0.0, 0.5, long)).max(0.1 + 0.13 * self.ball) * (0.75 + 0.5 * hash(k, 3)) * (1.0 - 0.6 * done.gel) * (0.65 + 0.35 * smooth(3.0, 14.0, low).max(0.6 * self.ball * smooth(100.0, 125.0, az.abs())));
            let by = Vec3::new(hash(k, 4) - 0.5, hash(k, 5) - 0.5, hash(k, 6) - 0.5);
            // Raised like shingles, each its own way, and its front to the outside: engines draw the
            // back of a card as if it were in the shade.
            let to = flat(by * 2.0 + self.flows(root, root) * (0.5 * smooth(4.0, 25.0, low)), n).normalize_or(self.flows(root, root));
            let up = (28.0 + 34.0 * hash(k, 10)).to_radians();
            let dir = n * up.sin() + to * up.cos();
            let side = to.cross(n).normalize_or(Vec3::X);
            let tall = tall * (1.0 - 0.3 * self.fine);
            let wide = tall * 0.42;
            // From a little under the cap.
            let from = if self.ball > 0.0 { on(az, el) } else { root + n * high(az, el) } - dir * (tall * 0.35);
            let first = s.made.at.len() as u32;
            let cell = CURLED + k as usize % (CELLS - CURLED);
            let part = (hash(k, 7) * TUFT_ROWS as f32) as usize;
            let turned = hash(k, 8) > 0.5;
            for r in 0..2 {
                for x in [-1.0f32, 1.0] {
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(from + dir * (tall * r as f32) + side * x * wide);
                    let over = if turned { 0.5 - x * 0.5 } else { 0.5 + x * 0.5 };
                    s.made.uv.push(at_cell(cell, over, (part as f32 + 0.01 + 0.98 * r as f32) / TUFT_ROWS as f32));
                    s.comes.push(az);
                    s.open.push(if r == 0 { 0.6 } else { 0.9 + 0.2 * hash(k, 9) } * (1.0 - 0.2 * done.gel));
                }
            }
            s.ladder(first, 2);
        }
        s.coils = begin..s.made.at.len();
    }

    /// The picture of those: bunches of ringlets, one above the other.
    fn bunches(&self, cell: usize) -> Vec<[f32; 4]> {
        let mut on = Sheet::new(WIDE, TALL);
        let (w, h) = (WIDE as f32, TALL as f32 / TUFT_ROWS as f32);
        for row in 0..TUFT_ROWS {
            const MANY: u32 = 9;
            for c in 0..MANY {
                let k = c + (row + cell * TUFT_ROWS) as u32 * 100;
                let of = |s: u32| hash(k, 600 + s);
                // Fanned out from the middle, each round itself.
                let (to, end) = ((c as f32 + 0.5) / MANY as f32 * 1.3 - 0.65 + 0.15 * (of(1) - 0.5), 0.55 + 0.4 * of(2));
                let (round, turns, start) = (w * (0.075 + 0.04 * of(3)), 1.5 + 3.0 * self.curl + of(4), of(5));
                for j in 0..if self.drawn > 0.5 { 2 } else { 8u32 } {
                    let own = |s: u32| hash(k * 64 + j, 620 + s);
                    let end = end * (0.86 + 0.14 * own(1));
                    let (mut at, mut ahead) = (vec![], vec![]);
                    for i in 0..56 {
                        let t = i as f32 / 55.0;
                        let a = (start + turns * t) * std::f32::consts::TAU + 0.35 * (own(2) - 0.5);
                        let r = round * (0.35 + 0.65 * t) * (0.8 + 0.4 * own(3));
                        let wild = self.wild * w * 0.1 * t * (9.0 * t + 6.3 * own(4)).sin();
                        let x = w * (0.5 + to * 0.6 * t.powf(0.8) + 0.05 * (own(5) - 0.5)) + a.sin() * r + wild;
                        let y = h * (0.02 + end * t) + a.cos() * r * 0.8;
                        at.push(Vec2::new(x.clamp(2.0, w - 2.0), (row as f32 * h) + y.clamp(1.0, h - 3.0)));
                        ahead.push(a.cos());
                    }
                    let l = Line { at, half: (0.8 + 0.5 * own(6)) * self.width(), light: 0.72 + 0.4 * own(7) + self.bleached(k * 64 + j), front: 0.7 * of(6) + 0.3 * own(8), thin: 0.5, warm: self.warm(k * 64 + j, 0.0) };
                    let mut turns = vec![];
                    l.turned(&ahead, self.curl, &mut turns);
                    self.strokes(turns, 2.5, false).iter().for_each(|l| l.draw(&mut on.px, 0, on.w, on.fine));
                }
            }
        }
        on.done()
    }

    /// What hangs below the head, as one sheet under the strips, so that nothing is seen through
    /// between them: one before each shoulder, and one down the back.
    fn curtain(&self, lines: &[(Vec<Vec3>, u32)], s: &mut Strips) {
        const COLS: usize = 26;
        const FROM: usize = 6;
        const ROWS: usize = 11;
        let mut near = vec![(vec![Vec3::ZERO; POINTS], 0.0f32); COLS];
        for (p, _) in lines {
            // By where round the neck it comes down.
            let low = p[POINTS * 7 / 10];
            let c = (low.x.atan2(low.z) / std::f32::consts::TAU + 0.5) * COLS as f32 - 0.5;
            for o in -1i32..=1 {
                let c = c.round() as i32 + o;
                let to = &mut near[c.rem_euclid(COLS as i32) as usize];
                let w = [0.5, 1.0, 0.5][(o + 1) as usize];
                to.0.iter_mut().zip(p).for_each(|(t, p)| *t += *p * w);
                to.1 += w;
            }
        }
        let cols: Vec<Option<Vec<Vec3>>> = near.into_iter().map(|(p, w)| (w > 9.0).then(|| p.into_iter().map(|p| p / w).collect())).collect();
        for c in 0..COLS {
            let (Some(a), Some(b)) = (&cols[c], &cols[(c + 1) % COLS]) else { continue };
            // Not from before a shoulder to behind it.
            if a[POINTS - 1].distance(b[POINTS - 1]) > 0.55 {
                continue;
            }
            let first = s.made.at.len() as u32;
            for r in 0..ROWS {
                let t = (FROM as f32 + r as f32 / (ROWS - 1) as f32 * (POINTS - 1 - FROM) as f32).round() as usize;
                for (x, p) in [(0.0, a), (1.0, b)] {
                    s.made.verts.push(s.made.at.len());
                    s.made.at.push(p[t]);
                    s.made.uv.push(at_cell(c % self.dense(), if c % 2 == 0 { x } else { 1.0 - x }, t as f32 / (POINTS - 1) as f32));
                    s.comes.push(round(p[POINTS - 1]).0);
                    s.open.push(0.7);
                }
            }
            s.locks.push(crate::settle::Lock { first: first as usize, rows: ROWS, round: 2, sheet: true });
            s.ladder(first, ROWS);
        }
    }

    /// The head's pictures: hairs as they lie by some of the strips, those near the cap from above
    /// it, and tufts of a beard.
    fn drawn(&self, hairs: &[Hair], shots: &[(Vec<Vec3>, Vec<Vec3>, Vec<f32>)], high: &(dyn Fn(f32, f32) -> f32 + Sync)) -> Drawn {
        let cells = over(&(0..CELLS).collect::<Vec<_>>(), |cell| {
            let mut on = Sheet::new(WIDE, TALL);
            if self.puffs {
                on.px.fill([0.95, 1.0, 0.5, 0.0]);
                return on.px;
            }
            if self.is_combed() && *cell < DENSE {
                return self.draw_tress(*cell);
            }
            if self.fine > 0.0 && (FINE_FROM..DENSE).contains(cell) {
                return self.draw_wisps(*cell);
            }
            if *cell >= CURLED && self.curl > 0.25 {
                return self.bunches(*cell);
            }
            if *cell >= TUFTS {
                // A spike's: side by side with nothing between them, to where they end.
                for j in 0..150u32 {
                    let of = |s: u32| hash(j + *cell as u32 * 1000, 500 + s);
                    let (x, end, lean) = ((j as f32 * 0.618_034).fract(), 0.8 + 0.2 * of(1), (of(2) - 0.5) * 0.12);
                    let line: Vec<Vec2> = (0..12).map(|i| { let t = i as f32 / 11.0; Vec2::new((x + lean * t).clamp(0.01, 0.99) * WIDE as f32, t * end * TALL as f32) }).collect();
                    on.stroke(&line, 1.6 + 1.6 * of(4), 0.66 + 0.5 * of(5) + self.bleached(j), of(6), 0.5, self.warm(j + *cell as u32 * 1000, 0.0));
                }
                return on.done();
            }
            let few = *cell >= DENSE;
            let Some((line, sides, half)) = shots.get(if few { (*cell - DENSE + 3).min(self.dense() - 1) } else { *cell }) else { return on.px };
            let near: Vec<&Hair> = hairs.iter().filter(|h| {
                let d = h.at[0] - line[0];
                d.length() < (half[0] * 2.5).max(0.25) && (d.dot(sides[0]) / half[1]).powi(2) < 1.4 * hash(h.k, 310) + 0.2
            }).collect();
            let keep = if few { 18.0 } else if self.level.is_some() { 160.0 } else { 60.0 } / near.len().max(1) as f32;
            for h in near.into_iter().filter(|h| hash(h.k, 312) < keep && self.is_drawn(h.k)) {
                // Laid beside each other from the root on, however they stand.
                let away = flat(h.at[0] - line[0], sides[0]);
                let of = |s: u32| hash(h.k, 300 + s);
                let ends = 1.0 - if self.level.is_some_and(|l| l > 1.8) { 0.34 } else if self.level.is_some() { 0.12 } else { 0.4 } * of(4).powf(1.4) * (1.0 - 0.9 * self.drawn);
                let begin = if few { 0.05 + 0.3 * of(5) } else if self.level.is_some() { 0.05 + 0.4 * of(5) } else { 0.36 + 0.4 * of(5) };
                let mut i = 0;
                let mut at = vec![];
                let curly = self.curl > 0.0;
                // Curls lie side by side across a strip, each of many hairs.
                let lane = (of(7) * LANES).floor();
                let tuft = Vec3::new(hash(lane as u32 + *cell as u32 * 10, 163), hash(lane as u32 + *cell as u32 * 10, 164), 0.0);
                let so = if curly { 40 + (120.0 * self.curl) as usize } else { 40 };
                let last = (so - 1) as f32;
                let long = line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
                let (mut turns, mut front) = (vec![], vec![]);
                for (j, p) in evenly(&h.at, so).iter().map(|p| *p - away).enumerate() {
                    // The nearest place along the strip, never back up it.
                    while i + 2 < POINTS && (p - line[i + 1]).dot(line[i + 2] - line[i]) > 0.0 {
                        i += 1;
                    }
                    let d = line[i + 1] - line[i];
                    let t = (p - line[i]).dot(d) / d.length_squared();
                    let c = line[i] + d * t;
                    let k = t.clamp(0.0, 1.0);
                    let x = (p - c).dot(sides[i].lerp(sides[i + 1], k)) / (half[i] + (half[i + 1] - half[i]) * k);
                    if j as f32 / last > ends || (p - c).length() > 0.5 {
                        break;
                    }
                    if (j as f32) / last < begin {
                        continue;
                    }
                    // Nor any past the strip's end, where it would be cut off straight.
                    if self.fine > 0.0 && (i as f32 + t) / (POINTS - 1) as f32 > 0.97 - 0.3 * of(14).powi(2) {
                        break;
                    }
                    let x = if curly {
                        let wide = half[i] + (half[i + 1] - half[i]) * k;
                        let (side, ahead, much) = self.curls(tuft, h.k, long * (i as f32 + t) / (POINTS - 1) as f32);
                        front.push(ahead);
                        let own = (lane + 0.5) / LANES * 1.7 - 0.85;
                        x + ((own + (x - own) * 0.16) - x) * smooth(0.0, 0.3, self.curl) + side * (much / wide).min(1.0 / LANES)
                    } else { x };
                    let x = x + self.wild * 0.22 * (of(8) - 0.5 + 0.6 * (j as f32 / last * 40.0 * (0.6 + of(9)) + 6.3 * of(10)).sin()) * smooth(0.1, 0.6, j as f32 / last);
                    // Those at its edges stay on it.
                    let x = 0.93 * x / (1.0 + x.abs().powi(6)).powf(1.0 / 6.0);
                    at.push(Vec2::new((x * 0.5 + 0.5) * WIDE as f32, (i as f32 + t) / (POINTS - 1) as f32 * TALL as f32));
                }
                let l = Line { at, half: (0.8 + 0.5 * of(2)) * self.width(), light: 0.7 + 0.45 * of(1) + self.bleached(h.k), front: of(3), thin: 0.7, warm: self.warm(h.k, 0.0) };
                if curly { l.turned(&front, self.curl, &mut turns) } else { turns.push(l) }
                self.strokes(turns, 2.5, false).iter().for_each(|l| l.draw(&mut on.px, 0, on.w, on.fine));
            }
            on.done()
        });
        let mut cap = Sheet::new(CAP, CAP);
        let mut ways = vec![Vec2::ZERO; WAYS * WAYS];
        // Curled, many of them go as one: each its own way a little about the first of them.
        const LOCK: usize = 30;
        let one = smooth(0.0, 0.3, self.curl);
        let lines = over(&(0..hairs.len()).filter(|i| self.is_drawn(hairs[*i].k)).collect::<Vec<_>>(), |&i| {
            let (h, lead) = (&hairs[i], &hairs[i - i % LOCK]);
            let of = |s: u32| hash(h.k, 300 + s);
            let (mut at, mut up) = (vec![], 0.0);
            let curly = self.curl > 0.0;
            // At its edge every hair begins by itself; it goes with a lock or it doesn't, which may be
            // anywhere on the head.
            let (az, el) = round(h.at[0]);
            let one = one * smooth(1.5, 7.0 + 0.6 * self.taper * smooth(62.0, 88.0, az.abs()), el - self.starts(az));
            let one = f32::from(hash(h.k, 169) < one);
            let tuft = if curly { Vec3::new(hash(lead.k, 165), hash(lead.k, 166), 0.0) } else { Vec3::ZERO };
            let long = if one > 0.0 { lead } else { h }.at.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            let so = if curly { 24 + (long * 26.0 * self.curl) as usize } else { 24 };
            let mut ahead = vec![];
            let (mut was, mut way) = (None, Vec2::ZERO);
            let mut own = evenly(&h.at, so);
            if one > 0.0 {
                let by = Vec3::new(of(11) - 0.5, of(12) - 0.5, of(13) - 0.5) * (0.07 + 0.12 * self.wild);
                own.iter_mut().zip(evenly(&lead.at, so)).for_each(|(p, l)| *p = l + by);
            }
            if hash(h.k, 176) < self.ball {
                // One sees its ends, all over it: small coils that go every way, one over the other.
                let lead = &hairs[i - i % 9];
                let to = std::f32::consts::TAU * hash(lead.k, 177);
                let tuft = Vec3::new(hash(lead.k, 165), hash(lead.k, 166), 0.0);
                let (way, from) = (Vec2::from_angle(to), on_cap(az, el) - Vec2::new(0.0, TALL as f32));
                // It is stretched over more than the head.
                let one = CURL_PX / (1.0 + 0.9 * self.top);
                let by = Vec2::new(of(11) - 0.5, of(12) - 0.5) * (0.035 + 0.1 * self.wild) * one;
                let bend = (hash(lead.k, 178) - 0.5) * 2.4;
                let from = if hash(h.k, 169) < smooth(1.5, 9.0, el - self.starts(az)) { on_cap(round(lead.at[0]).0, round(lead.at[0]).1) - Vec2::new(0.0, TALL as f32) + by } else { from };
                const SO: usize = 34;
                let mut p = from;
                let (mut at, mut ahead) = (vec![], vec![]);
                for j in 0..SO {
                    let gone = 0.62 * j as f32 / (SO - 1) as f32;
                    let way = Vec2::from_angle(bend * gone).rotate(way);
                    let (side, front, much) = self.curls(tuft, h.k, gone * 1.7);
                    p += way * 0.62 / (SO - 1) as f32 * one;
                    let q = p + way.perp() * side * much * one;
                    let (az, el) = from_cap(q);
                    if el < self.starts(az) - 1.0 - 3.0 * of(15) {
                        break;
                    }
                    at.push(q);
                    ahead.push(front);
                }
                let over = 0.85 * hash(lead.k, 168) + 0.15 * of(3);
                let l = Line { at, half: (0.42 + 0.3 * of(2)) * self.width(), light: (0.62 + 0.5 * of(1)) * (0.6 + 0.55 * over) + self.bleached(h.k), front: over, thin: 0.4, warm: self.warm(h.k, az) };
                let mut turns = vec![];
                l.turned(&ahead, self.curl, &mut turns);
                return self.strokes(turns, 0.0, true);
            }
            for (j, p) in own.iter().enumerate() {
                let (az, el) = round(*p);
                let (off, top) = (Skull::get().off(*p), high(az, el));
                if el < -58.0 || self.level.is_some() && off > top + 0.12 + self.bind + 0.5 * self.falls(h.at[0]).max(f32::from(self.bang(h.at[0], h.k))) {
                    break;
                }
                up += (off / top).min(1.3);
                let q = on_cap(az, el) - Vec2::new(0.0, TALL as f32);
                if curly {
                    let (side, front, much) = self.curls(tuft, h.k, long * j as f32 / (so - 1) as f32);
                    let to = was.map_or(Vec2::ZERO, |l: Vec2| (q - l).normalize_or_zero());
                    way = way.lerp(to, if way == Vec2::ZERO { 1.0 } else { 0.25 });
                    was = Some(q);
                    ahead.push(front);
                    let to = q + way.perp() * side * much * CURL_PX * 1.3;
                    // Before the forehead none reaches the cap's edge, where all would end in one line.
                    let (az, el) = from_cap(to);
                    if self.fine > 0.0 && az.abs() < 75.0 && el < self.starts(az) - 0.5 - 4.5 * of(15) {
                        break;
                    }
                    at.push(to);
                } else {
                    at.push(q);
                }
            }
            // What lies outside is in front of the rest.
            let front = (up / at.len().max(1) as f32 * 0.6 + 0.3 * of(3)).clamp(0.0, 1.0);
            let l = Line { at, half: (0.55 + 0.4 * of(2)) * self.width(), light: 0.72 + 0.4 * of(1) + self.bleached(h.k), front, thin: 0.6, warm: self.warm(h.k, round(h.at[0]).0) };
            let mut turns = vec![];
            // A lock is over another or under it as a whole.
            let l = if curly { Line { front: l.front + (0.9 * hash(lead.k, 168) + 0.1 * of(3) - l.front) * one, light: l.light * (1.0 + (0.72 + 0.4 * hash(lead.k, 168) - 1.0) * one), ..l } } else { l };
            if curly { l.turned(&ahead, self.curl, &mut turns) } else { turns.push(l) }
            self.strokes(turns, 0.0, true)
        });
        let lines: Vec<Line> = lines.into_iter().flatten().collect();
        for l in &lines {
            for w in l.at.windows(2).filter(|w| w[0].distance(w[1]) < 200.0) {
                let c = ((w[0] + w[1]) * 0.5 / CAP as f32 * WAYS as f32).clamp(Vec2::ZERO, Vec2::splat(WAYS as f32 - 1.0));
                ways[c.y as usize * WAYS + c.x as usize] += (w[1] - w[0]).normalize_or_zero() * l.front * l.front;
            }
        }
        cap.lines(&lines);
        even(&mut ways);
        let mut cap = cap.done();
        if self.has_ones() {
            self.draw_ones(&mut cap);
        }
        let px = (0..N * N).map(|i| {
            let (x, y) = (i % N, i / N);
            if y >= TALL && x < CAP {
                return if y - TALL < CAP { cap[(y - TALL) * CAP + x] } else { [0.75, 0.0, 0.0, 0.0] };
            }
            let c = x / WIDE;
            if c >= COLS { return [0.75, 0.0, 0.0, 0.0] }
            if y < TALL && c >= DENSE { return [0.75, 0.0, 0.0, 0.0] }
            let cell = if y < TALL { c } else { DENSE + c - COLS / 2 };
            cells[cell][y % TALL * WIDE + x % WIDE]
        }).collect();
        Drawn { px, ways }
    }

    /// The beard's picture: it and its tones are all that changes it, and not how long it hangs.
    fn drawn_beard(&self) -> Arc<Drawn> {
        static BEARDS: Kept<(Option<crate::beard::Beard>, f32), Drawn> = Kept::new();
        let beard = self.beard.filter(|b| b.stands()).map(|b| b.on_face());
        BEARDS.get((beard, self.tones), || self.draw_beard(beard))
    }

    fn draw_beard(&self, b: Option<crate::beard::Beard>) -> Drawn {
        let mut beard = Sheet::new(BEARD, TALL);
        beard.fine = true;
        let mut face = vec![Vec2::ZERO; WAYS * WAYS];
        if let Some(b) = b {
            // Made finely: more of them, thinner, and dark under them only well in from the edge.
            let fine = self.fine > 0.0 && self.toned == 0.0;
            let (n, deep, under, thin) = if fine { (11_000.0, 0.72, 1.3, 0.62) } else { (5200.0, 0.5, 2.2, 1.0) };
            let all = bristles(&b, n, 0.0);
            // Dark under the rest where it is thick, so that no skin is seen through it.
            let mut lines: Vec<Line> = all.iter().filter(|h| h.thick > deep * (0.35 + 0.65 * b.much) && h.root.y < 6.95).map(|h| {
                let from = Vec2::new((DENSE * WIDE) as f32, 0.0);
                Line { at: vec![on_face(h.root) - from, on_face(h.root + h.to * h.long * trim(h.root)) - from], half: under, light: 0.62, front: 0.0, thin: 0.5, warm: 0.0 }
            }).collect();
            for h in all {
                let of = |s: u32| hash(h.k, 330 + s);
                let long = h.long * 1.25 * trim(h.root) * (0.6 + 0.4 * smooth(0.2, 0.7, h.thick / (0.35 + 0.65 * b.much)));
                let at: Vec<Vec2> = (0..6).map(|i| { let t = i as f32 / 5.0; on_face(h.root + (h.to * t + h.side * h.curl * 0.4 * t * t) * long) - Vec2::new((DENSE * WIDE) as f32, 0.0) }).collect();
                for w in at.windows(2) {
                    let c = (((w[0] + w[1]) * 0.5) / Vec2::new(BEARD as f32, TALL as f32) * WAYS as f32).clamp(Vec2::ZERO, Vec2::splat(WAYS as f32 - 1.0));
                    face[c.y as usize * WAYS + c.x as usize] += (w[1] - w[0]).normalize_or_zero();
                }
                let front = 0.05 + 0.95 * of(2);
                // Single ones at its edge are fine and light.
                let edge = smooth(0.75, 0.25, h.thick / (0.35 + 0.65 * b.much));
                lines.push(Line { at, half: (0.6 + 0.35 * of(0)) * (1.0 - 0.35 * edge) * thin, light: (1.0 + 0.6 * edge) * (0.72 + 0.3 * of(1) + self.bleached(h.k) * 0.6) * (0.6 + 0.4 * front), front, thin: 0.6, warm: 0.6 * self.warm(h.k, h.root.x * 60.0) });
            }
            beard.lines(&lines);
        }
        even(&mut face);
        Drawn { px: beard.done(), ways: face }
    }
}

impl Strips {
    /// Something round, `wide` to each side of its middle: all of it, or only what is outside.
    fn puff(&mut self, mid: Vec3, out: Vec3, wide: f32, comes: f32, whole: bool) {
        const SIDES: u32 = 7;
        let side = out.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(out);
        let first = self.made.at.len() as u32;
        let rings: &[f32] = if whole { &[-40.0, 25.0] } else { &[-10.0, 45.0] };
        let mut put = |p: Vec3, light: f32| {
            self.made.verts.push(self.made.at.len());
            self.made.at.push(p);
            self.made.uv.push(at_cell(TUFTS, 0.5, 0.5));
            self.comes.push(comes);
            self.open.push(light);
        };
        for (r, a) in rings.iter().map(|a| a.to_radians()).enumerate() {
            for c in 0..SIDES {
                let t = (c as f32 + 0.5 * r as f32) / SIDES as f32 * std::f32::consts::TAU;
                put(mid + ((side * t.cos() + up * t.sin()) * a.cos() + out * a.sin()) * wide, 0.8 + 0.1 * r as f32);
            }
        }
        put(mid + out * wide, 1.0);
        if whole {
            put(mid - out * wide, 0.6);
        }
        self.puffs.push(first as usize..self.made.at.len());
        let at = |r: u32, c: u32| first + r * SIDES + c % SIDES;
        for c in 0..SIDES {
            let top = first + 2 * SIDES;
            self.made.indices.extend([at(0, c + 1), at(0, c), at(1, c), at(0, c + 1), at(1, c), at(1, c + 1), at(1, c + 1), at(1, c), top]);
            if whole {
                self.made.indices.extend([at(0, c), at(0, c + 1), top + 1]);
            }
        }
    }

    /// Triangles between pairs of places down a strip.
    fn ladder(&mut self, first: u32, steps: usize) {
        self.runs.push(Run { first: first as usize, rows: steps, single: false, lock: None });
        for i in 0..steps as u32 - 1 {
            let [a, b, c, d] = [first + i * 2, first + i * 2 + 1, first + i * 2 + 3, first + i * 2 + 2];
            self.made.indices.extend([a, b, c, a, c, d]);
        }
    }
}

/// Across a strip along `p` as it lies on the head, turned a little.
fn across(p: &[Vec3], roll: f32) -> Vec<Vec3> {
    let mut side = Vec3::ZERO;
    (0..p.len()).map(|i| {
        let along = (p[(i + 1).min(p.len() - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
        let flat = along.cross(grown::out(p[i])).normalize_or(if side == Vec3::ZERO { Vec3::X } else { side });
        let to = flat * roll.cos() + flat.cross(along) * roll.sin();
        side = if side == Vec3::ZERO { to } else { (side * 0.5 + to * 0.5).normalize_or(to) };
        side
    }).collect()
}

/// Which of a line's places it needs so that none is further off it than that.
fn fewest(p: &[Vec3], off: f32) -> Vec<usize> {
    fn split(p: &[Vec3], a: usize, b: usize, off: f32, kept: &mut Vec<usize>) {
        let far = (a + 1..b).map(|i| (i, on_line(p[a], p[b], p[i]).distance(p[i]))).max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, d)) = far && d > off {
            split(p, a, i, off, kept);
            kept.push(i);
            split(p, i, b, off, kept);
        }
    }
    let mut kept = vec![0];
    split(p, 0, p.len() - 1, off, &mut kept);
    kept.push(p.len() - 1);
    kept
}

/// A picture hairs are drawn on: how light, how much covered, how near the front, how warm.
struct Sheet {
    w: usize,
    /// Whether hairs begin as finely as they end.
    fine: bool,
    px: Vec<[f32; 4]>,
}

impl Sheet {
    fn new(w: usize, h: usize) -> Sheet {
        Sheet { w, fine: false, px: vec![[0.0; 4]; w * h] }
    }

    fn stroke(&mut self, at: &[Vec2], half: f32, light: f32, front: f32, thin: f32, warm: f32) {
        let l = Line { at: at.to_vec(), half, light, front, thin, warm };
        l.draw(&mut self.px, 0, self.w, self.fine);
    }

    /// Many of them, in their order: each core draws all there is in some rows.
    fn lines(&mut self, lines: &[Line]) {
        let (w, fine) = (self.w, self.fine);
        const ROWS: usize = 16;
        // From which row to which each goes.
        let span: Vec<(f32, f32)> = lines.iter().map(|l| l.at.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y - l.half - 2.0), b.max(p.y + l.half + 2.0)))).collect();
        let bands = Mutex::new(self.px.chunks_mut(ROWS * w).enumerate());
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(8, |n| n.get()) {
                s.spawn(|| loop {
                    let Some((i, px)) = bands.lock().unwrap().next() else { break };
                    let (from, to) = ((i * ROWS) as f32, ((i + 1) * ROWS) as f32);
                    lines.iter().zip(&span).filter(|l| l.1.1 >= from && l.1.0 <= to).for_each(|l| l.0.draw(px, i * ROWS, w, fine));
                });
            }
        });
    }

    /// With colour under what is seen through, so that no edge is dark.
    fn done(mut self) -> Vec<[f32; 4]> {
        let (sum, n) = self.px.iter().filter(|p| p[1] > 0.5).fold((0.0f64, 0.0f64), |(s, n), p| (s + p[0] as f64, n + 1.0));
        let mean = if n > 0.0 { (sum / n) as f32 } else { 0.75 };
        self.px.iter_mut().filter(|p| p[1] < 0.5).for_each(|p| p[0] = mean + (p[0] - mean) * p[1] * 2.0);
        self.px
    }
}

/// One hair as it is drawn: `half` as thick to each side, thinner by `thin` at its end.
struct Line {
    at: Vec<Vec2>,
    half: f32,
    light: f32,
    front: f32,
    thin: f32,
    warm: f32,
}

impl Line {
    /// A curled one in pieces: what is in front of the curl is over the rest and lighter, what is
    /// behind it is under it and darker. `ahead`: how far to the front it is at each place, -1 to 1.
    fn turned(&self, ahead: &[f32], much: f32, to: &mut Vec<Line>) {
        const BY: usize = 3;
        let much = much.sqrt();
        let n = self.at.len();
        for from in (0..n.saturating_sub(1)).step_by(BY) {
            let end = (from + BY + 1).min(n);
            let a = ahead[from..end].iter().sum::<f32>() / (end - from) as f32;
            let t = |i: usize| i as f32 / n as f32;
            to.push(Line {
                at: self.at[from..end].to_vec(),
                half: self.half * (1.0 - self.thin * t(from) * t(from)),
                light: self.light * (1.0 - 0.2 * much + 0.4 * a * much),
                front: (self.front * (1.0 - 0.4 * much) + (0.5 + 0.5 * a) * 0.4 * much).clamp(0.0, 1.0),
                thin: 0.0,
                warm: self.warm,
            });
        }
    }

    /// On the rows of a picture from `top` on.
    fn draw(&self, px: &mut [[f32; 4]], top: usize, wide: usize, fine: bool) {
        let Line { at, half, light, front, thin, warm } = self;
        let (half, light, front, thin, warm) = (*half, *light, *front, *thin, *warm);
        let (n, end) = (at.len(), top + px.len() / wide);
        for (i, w) in at.windows(2).enumerate() {
            let d = w[1] - w[0];
            let long = d.length_squared().max(1e-6);
            // Straight round the back of the head is no hair.
            if long > 40_000.0 {
                continue;
            }
            let (lo, hi) = (w[0].min(w[1]) - half - 1.0, w[0].max(w[1]) + half + 1.0);
            for y in (lo.y.max(0.0) as usize).max(top)..(hi.y.max(0.0) as usize + 1).min(end) {
                for x in lo.x.max(1.0) as usize..(hi.x.max(0.0) as usize + 1).min(wide - 1) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let t = ((q - w[0]).dot(d) / long).clamp(0.0, 1.0);
                    let far = q.distance(w[0] + d * t);
                    let gone = (i as f32 + t) / (n - 1) as f32;
                    let half = half * (1.0 - thin * smooth(0.55, 1.0, gone)) * if fine { 0.55 + 0.45 * smooth(0.0, 0.3, gone) } else { 1.0 };
                    let a = smooth(half + 0.7, half - 0.5, far) * if fine { 0.62 + 0.38 * smooth(0.0, 0.25, gone) } else { 1.0 };
                    if a <= 0.0 {
                        continue;
                    }
                    let l = light * (1.0 - 0.25 * (far / (half + 0.5)).powi(2)) * (0.72 + 0.28 * front);
                    let p = &mut px[(y - top) * wide + x];
                    if front >= p[2] {
                        p[0] = if p[1] > 0.0 { p[0] + (l - p[0]) * a } else { l };
                        p[3] += (warm - p[3]) * a;
                        p[2] += (front - p[2]) * a;
                    } else if a > p[1] {
                        p[0] = l;
                    }
                    p[1] = p[1].max(a);
                }
            }
        }
    }
}

/// One hair of a beard or on the body, where it comes out.
struct Bristle {
    k: u32,
    /// The three of the body's positions round it, and how much of each; and which drawn vertices.
    on: [usize; 3],
    shares: Vec3,
    verts: [u32; 3],
    root: Vec3,
    out: Vec3,
    /// The way it lies, across that, how long it is, how far up it stands and which way it bends.
    to: Vec3,
    side: Vec3,
    long: f32,
    lift: f32,
    curl: f32,
    /// How many grow there, of all there could be.
    thick: f32,
}

/// Where a place of a short beard is in one that long: drawn down from the chin, most in front,
/// and narrower the lower it is.
fn hang(p: Vec3, long: f32) -> Vec3 {
    let low = ((6.3 - p.y) / 0.36).clamp(0.0, 1.6);
    let down = long * low * smooth(0.45, 1.25, p.z) * smooth(1.0, 0.35, p.x.abs());
    Vec3::new(p.x * (1.0 - 0.3 * down.min(1.0)), p.y - 1.5 * down, p.z + 0.1 * down)
}

/// How far a beard stands out there, of what it does elsewhere: less up the sides.
fn near_ear(p: Vec3) -> f32 {
    1.0 - 0.75 * smooth(6.3, 6.95, p.y) * smooth(1.25, 1.0, p.z)
}

/// How long hair is left there: over the lip it is kept off the mouth.
fn trim(root: Vec3) -> f32 {
    1.0 - 0.5 * smooth(6.55, 6.7, root.y) * smooth(0.42, 0.25, root.x.abs()) * smooth(1.1, 1.25, root.z)
}

/// Whether it is on an ear or the nose, where no beard grows.
fn face_only(p: Vec3) -> bool {
    p.y > 6.6 && p.z < 0.52 || p.y > 7.0 && p.x.abs() < 0.36 && p.z > 1.0
}

/// How far off the skin the outside of a beard is, where so many hairs of that length grow.
fn thick(grows: f32, long: f32, much: f32) -> f32 {
    long * 0.42 * smooth(0.3, 0.75, grows / (0.35 + 0.65 * much))
}

/// So many to a square decimetre where it is thickest, on the face and on the body.
fn bristles(beard: &crate::beard::Beard, face: f32, trunk: f32) -> Vec<Bristle> {
    let body = crate::data::Body::get();
    let part = &body.parts[0];
    let normals = normals();
    let tris = body.indices[part.start..part.start + part.len].as_chunks::<3>().0;
    over(&(0..tris.len()).collect::<Vec<_>>(), |i| {
        let on = tris[*i].map(|i| body.verts[i as usize] as usize);
        let p = on.map(|v| body.base[v]);
        let many = if p[0].y > 5.3 { face } else { trunk };
        let most = p.iter().map(|p| beard.hairs(*p).0).fold(0.0, f32::max).max(beard.hairs((p[0] + p[1] + p[2]) / 3.0).0);
        if most <= 0.0 || many <= 0.0 {
            return vec![];
        }
        let n = (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5 * many;
        let n = n as u32 + u32::from(hash(*i as u32, 201) < n.fract());
        (0..n).filter_map(|j| {
            let k = *i as u32 * 509 + j;
            let of = |s: u32| hash(k, 210 + s);
            let (mut a, mut b) = (of(0), of(1));
            if a + b > 1.0 {
                (a, b) = (1.0 - a, 1.0 - b);
            }
            let root = p[0] + (p[1] - p[0]) * a + (p[2] - p[0]) * b;
            let (grows, long, to) = beard.hairs(root);
            if of(2) > grows || face_only(root) || root.y > 7.0 + 0.25 * of(12) || (5.3..6.4).contains(&root.y) && root.z < 1.0 && grows < 0.55 * (0.35 + 0.65 * beard.much) {
                return None;
            }
            let out = (normals[on[0]] * (1.0 - a - b) + normals[on[1]] * a + normals[on[2]] * b).normalize_or(Vec3::Y);
            let to = (flat(to, out).normalize_or(Vec3::NEG_Y) + Vec3::new(of(3), of(4), of(5)) * 0.5 - 0.25).normalize_or(Vec3::NEG_Y);
            let to = flat(to, out).normalize_or(Vec3::NEG_Y);
            Some(Bristle { k, on, shares: Vec3::new(1.0 - a - b, a, b), verts: tris[*i], root, out, to, side: to.cross(out).normalize_or(Vec3::X), long: long * (0.45 + 0.75 * of(6)) * (0.5 + 0.5 * grows), lift: (18.0 + 26.0 * of(7)).to_radians(), curl: (of(8) - 0.5) * 1.1, thick: grows })
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

/// The short ones as they lie on the skin's whole picture: how much of each pixel they cover.
pub(crate) fn on_picture(beard: &crate::beard::Beard) -> Arc<Vec<(u32, f32)>> {
    static LAST: Kept<crate::beard::Beard, Vec<(u32, f32)>> = Kept::new();
    let beard = beard.uncolored();
    LAST.get(beard, || draw_on_picture(&beard))
}

fn draw_on_picture(beard: &crate::beard::Beard) -> Vec<(u32, f32)> {
    use crate::sheet::N;
    let body = crate::data::Body::get();
    let uv = crate::sheet::uv();
    let drawn = over(&bristles(beard, 9000.0, 900.0), |b| {
        let mut on = vec![];
        let p = b.on.map(|v| body.base[v]);
        let at = b.verts.map(|v| uv[v as usize] * Vec2::new(2.0 * N as f32, N as f32));
        let (e, f) = (p[1] - p[0], p[2] - p[0]);
        let (ee, ef, ff) = (e.dot(e), e.dot(f), f.dot(f));
        let det = (ee * ff - ef * ef).max(1e-9);
        // How far on the picture a way on the skin is.
        let go = |d: Vec3| {
            let (x, y) = (d.dot(e), d.dot(f));
            (at[1] - at[0]) * ((ff * x - ef * y) / det) + (at[2] - at[0]) * ((ee * y - ef * x) / det)
        };
        let from = at[0] * b.shares.x + at[1] * b.shares.y + at[2] * b.shares.z;
        let long = b.long * b.lift.cos();
        let end = |t: f32| from + go(b.to * long * t + b.side * b.curl * long * 0.4 * t * t);
        let fine = go(b.side * 0.0011).length();
        let half = fine.max(0.42);
        let dark = (fine / half).powf(0.6);
        let line = [end(0.0), end(0.33), end(0.66), end(1.0)];
        if line[0].distance(line[3]) > 60.0 {
            return on;
        }
        for (i, w) in line.windows(2).enumerate() {
            let d = w[1] - w[0];
            let long = d.length_squared().max(1e-6);
            let (lo, hi) = (w[0].min(w[1]) - half - 1.0, w[0].max(w[1]) + half + 1.0);
            for y in lo.y.max(0.0) as usize..=(hi.y.max(0.0) as usize).min(N - 1) {
                for x in lo.x.max(0.0) as usize..=(hi.x.max(0.0) as usize).min(2 * N - 1) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let t = ((q - w[0]).dot(d) / long).clamp(0.0, 1.0);
                    let a = smooth(half + 0.7, half - 0.4, q.distance(w[0] + d * t)) * dark * (1.0 - 0.5 * (i as f32 + t) / 3.0);
                    if a > 0.02 {
                        on.push(((y * 2 * N + x) as u32, a));
                    }
                }
            }
        }
        on
    });
    // The most of any on each.
    let mut much = vec![0.0f32; 2 * N * N];
    drawn.iter().flatten().for_each(|(i, a)| much[*i as usize] = much[*i as usize].max(*a));
    much.into_iter().enumerate().filter(|m| m.1 > 0.0).map(|(i, m)| (i as u32, m)).collect()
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

/// The picture: strips side by side along its top, each from its root down, of many strands; the
/// cap from above on its left; beside that two strips of few strands and four tufts of a beard; and
/// over those the beard, laid out flat.
pub(crate) const N: usize = 2048;
const COLS: usize = 12;
const WIDE: usize = N / COLS;
const TALL: usize = N / 2;
const CAP: usize = WIDE * COLS / 2;
const DENSE: usize = 8;
/// From which of those on there are wisps instead, where it is made finely.
const FINE_FROM: usize = 4;
const TUFTS: usize = DENSE + 2;
/// How wide the beard's picture is, beside the strips.
const BEARD: usize = (COLS - DENSE) * WIDE;
const CELLS: usize = TUFTS + 4;
/// On curly hair the last of them are bunches of curls, so many in each.
const CURLED: usize = TUFTS + 2;
const TUFT_ROWS: usize = 3;
/// How finely what is off the head is known, round it and up it.
const ROUND: usize = 36;
const UP: usize = 20;
/// And how finely the way it lies on the cap's picture.
const WAYS: usize = 102;

/// So many of the cap's pixels are a tenth of a metre on the head.
const CURL_PX: f32 = 200.0;
/// So many curls are side by side on a strip.
const LANES: f32 = 3.0;

fn at_cell(k: usize, over: f32, t: f32) -> Vec2 {
    let (c, r) = if k < DENSE { (k, 0) } else { (k - DENSE + COLS / 2, 1) };
    Vec2::new((c * WIDE) as f32 + 1.0 + over * (WIDE as f32 - 2.0), (r * TALL) as f32 + 2.0 + t * (TALL as f32 - 4.0)) / N as f32
}

/// Ways next to each other evened out.
fn even(ways: &mut [Vec2]) {
    for _ in 0..3 {
        let was = ways.to_vec();
        for (i, w) in ways.iter_mut().enumerate() {
            let (x, y) = (i % WAYS, i / WAYS);
            let at = |x: usize, y: usize| was[y.min(WAYS - 1) * WAYS + x.min(WAYS - 1)];
            *w = (at(x, y) * 2.0 + at(x + 1, y) + at(x.saturating_sub(1), y) + at(x, y + 1) + at(x, y.saturating_sub(1))) / 6.0;
        }
    }
}

/// A place on the lower face, laid out flat: round it down the picture, and down it and back
/// under the chin across.
fn on_face(p: Vec3) -> Vec2 {
    let (round, down) = (p.x.atan2(p.z).to_degrees(), -p.y - 0.35 * p.z - 0.35 * (p.z - 1.55) * smooth(6.55, 6.1, p.y));
    Vec2::new((DENSE * WIDE) as f32 + (down + 7.75) / 2.4 * BEARD as f32, (round / 148.0 + 0.5) * TALL as f32)
}

/// A place on the cap, as seen from straight above, flattened out.
fn on_cap(az: f32, el: f32) -> Vec2 {
    let a = az.to_radians();
    Vec2::new(CAP as f32 * 0.5, TALL as f32 + CAP as f32 * 0.5) + Vec2::new(a.sin(), a.cos()) * ((90.0 - el) / 151.0).max(0.0).powf(0.75) * (CAP as f32 * 0.5 - 2.0)
}

/// And back, from its own part of the picture.
fn from_cap(q: Vec2) -> (f32, f32) {
    let q = q - CAP as f32 * 0.5;
    (q.x.atan2(q.y).to_degrees(), 90.0 - 151.0 * (q.length() / (CAP as f32 * 0.5 - 2.0)).powf(1.0 / 0.75))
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
    let px = cut.strips().each_px(|i, p| {
        // The cap's roots are all over it.
        let t = if i / N >= TALL && i % N < CAP || i / N < TALL && i % N >= DENSE * WIDE { 0.16 } else { (i / N % TALL) as f32 / TALL as f32 };
        let l = p[0] * (0.78 + 0.22 * smooth(0.0, 0.3, t)) * 1.32 * (1.0 + 0.35 * cut.drawn) * lightest;
        // Warm ones are red, cool ones ashen: never green.
        let of = |red: f32, ash: f32| (l * (1.0 + red * p[3].max(0.0) + ash * (-p[3]).max(0.0))).clamp(0.0, 255.0) as u8;
        [of(0.18, -0.08), of(-0.2, 0.02), of(-0.45, 0.3), (p[1] * 255.0) as u8]
    }).into_flattened();
    image::RgbaImage::from_raw(N as u32, N as u32, px).unwrap()
}

/// How high the strands stand on it.
pub(crate) fn height(cut: &Cut) -> Vec<f32> {
    // A beard is lit more as one shape.
    cut.strips().each_px(|i, p| (0.3 + 0.7 * p[2]) * p[1] * if i / N < TALL && i % N >= DENSE * WIDE { 0.4 } else { 1.0 })
}

/// A number by lot for each strand on it, all along it: how far in front it was drawn is its own.
pub(crate) fn lots(cut: &Cut) -> Vec<f32> {
    cut.strips().each_px(|i, p| fine::single(i).map_or(p[2] * if i / N >= TALL { 70.0 } else { 240.0 }, |k| 60.0 * hash(k as u32, 896)))
}

/// What a game's own material for hair is told of each place, beside its picture: how far from the root
/// and how much light gets there; a number by lot for its strip, and one for the lock that is in; which
/// way hair runs there on the picture (across, down); and what it is (0 the cap, 1 a strip, 2 a single
/// hair) and how far across that.
pub(crate) fn told(cut: &Cut) -> [Vec<Vec2>; 4] {
    let s = cut.strips();
    let n = s.made.at.len();
    let ways = &s.drawn.as_ref().expect("strips have a picture")[0].ways;
    let mut to = [vec![Vec2::ZERO; n], vec![Vec2::splat(0.5); n], vec![Vec2::Y; n], vec![Vec2::new(1.0, 0.5); n]];
    to[0].iter_mut().enumerate().for_each(|(i, t)| *t = Vec2::new(0.5, s.deep.get(i).map_or(1.0, |d| d.x)));
    for (i, uv) in s.made.uv.iter().enumerate().take(CAPPED) {
        // From the crown to its edge.
        to[0][i].x = 1.0 - (i / ACROSS) as f32 / DOWN as f32;
        let q = (*uv * N as f32 - Vec2::new(0.0, TALL as f32)) / CAP as f32 * WAYS as f32;
        let q = q.clamp(Vec2::ZERO, Vec2::splat(WAYS as f32 - 1.0));
        to[2][i] = ways[q.y as usize * WAYS + q.x as usize].normalize_or(Vec2::Y);
        to[3][i].x = 0.0;
    }
    for (i, l) in s.laid.1.iter().enumerate() {
        to[0][s.laid.0 + i].x = l.x;
        to[1][s.laid.0 + i] = Vec2::splat(l.z);
    }
    for run @ &Run { first, rows, single, .. } in &s.runs {
        let lots = Vec2::new(hash(first as u32, 895), cut.lock(&s, run));
        let long: Vec<f32> = (0..rows).scan(0.0, |all, i| {
            if i > 0 { *all += s.made.at[first + i * 2].distance(s.made.at[first + i * 2 - 2]) }
            Some(*all)
        }).collect();
        for i in 0..rows * 2 {
            to[0][first + i].x = long[i / 2] / long[rows - 1].max(1e-6);
            to[1][first + i] = lots;
            to[3][first + i] = Vec2::new(if single { 2.0 } else { 1.0 }, (i % 2) as f32);
        }
    }
    to
}

/// The way they lie on its picture, over the relief `px`: a whole turn in what is seen through
/// it, which nothing else uses; all of it is down the picture.
pub(crate) fn lay_ways(cut: &Cut, px: &mut [u8]) {
    let s = cut.strips();
    let [head, beard] = s.drawn.as_ref().expect("strips have a picture");
    for (ways, from, size) in [(&head.ways, (0, TALL), (CAP, CAP)), (&beard.ways, (DENSE * WIDE, 0), (BEARD, TALL))] {
        let at = |x: usize, y: usize| ways[y.min(WAYS - 1) * WAYS + x.min(WAYS - 1)];
        for y in 0..size.1 {
            for x in 0..size.0 {
                let q = (Vec2::new(x as f32 / size.0 as f32, y as f32 / size.1 as f32) * WAYS as f32 - 0.5).max(Vec2::ZERO);
                let (i, f) = (q.floor(), q.fract());
                let (c, r) = (i.x as usize, i.y as usize);
                let way = at(c, r).lerp(at(c + 1, r), f.x).lerp(at(c, r + 1).lerp(at(c + 1, r + 1), f.x), f.y);
                if way != Vec2::ZERO {
                    let turn = way.y.atan2(way.x).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
                    px[((y + from.1) * N + x + from.0) * 4 + 3] = (turn * 255.0).min(253.0) as u8;
                }
            }
        }
    }
}

/// Across the strands and along them.
pub(crate) fn strands() -> Vec<(f32, f32)> {
    (0..N * N).map(|i| {
        let (x, y) = (i % N, i / N);
        (x as f32 / WIDE as f32 * 12.0 + (y / TALL) as f32 * 700.0, (y % TALL) as f32 / TALL as f32 * 3.0)
    }).collect()
}

