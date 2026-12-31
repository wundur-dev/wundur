//! Hair Wundur has itself, rather than packed with the others: the undercut, solid locks of
//! a side sweep made for the packed body's head, and what is painted on the scalp under them.
//! It is fitted to every other head as packed hair is ([`crate::wear`]).
//!
//! The packed body's lengths (decimetres) throughout, as it is kept in.

use std::io::Read;
use std::sync::{Arc, Mutex, OnceLock};

use wundur_render::glam::{EulerRot, Quat, Vec2, Vec3};

use crate::barber::Grey;
use crate::data::Body;
use crate::sheet;
use crate::wear::Under;

/// The middle of the skull.
pub(crate) const MIDDLE: Vec3 = Vec3::new(0.0, 7.55, 0.55);

/// The undercut's locks, already placed on the packed body's head: the counts of places,
/// corners and corners of triangles, then each place, each corner's place and where it is on
/// the picture, and the triangles. Packed from a side sweep modelled for the owner, its 19
/// locks made lighter and their shade between them baked into [`PICTURE`].
static LOCKS: &[u8] = include_bytes!("../data/undercut.bin");
/// The locks' picture: light, and darker where one goes under another.
static PICTURE: &[u8] = include_bytes!("../data/undercut.png");

/// Hair Wundur has.
#[derive(Clone)]
pub(crate) struct Made {
    /// Each place on it.
    pub at: Vec<Vec3>,
    /// Each drawn vertex's place, and where it is on the picture.
    pub verts: Vec<usize>,
    pub uv: Vec<Vec2>,
    pub indices: Vec<u32>,
}

/// What a person can change about hair: where it sits ("Hair position"), whichever it is, and
/// for the undercut its "Undercut" sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Shape {
    /// The hairline over the forehead, lower (-1) to higher (1).
    pub hairline: f32,
    /// How low the front lock sweeps across the forehead, from their right to their left.
    pub sweep: f32,
    /// How low the tip of that lock hangs, higher (-1) to lower (1).
    pub tip: f32,
    /// How far the stubble comes forward at the temple, less (-1) to more (1).
    pub reach: f32,
    /// How far it goes on down in front of the ear, instead of ending over it in a point.
    pub ear: f32,
    /// How soft the stubble's edge is.
    pub fade: f32,
    /// How far apart the locks are: none, and it is the older, solid hair; else it is made of
    /// separate ones ([`crate::locks`]).
    pub apart: f32,
    /// How the ends turn: in (-1) to out (1).
    pub flick: f32,
    /// How high the crown stands, for those: other hair has it from `sits`.
    pub crown: f32,
    /// How far the front is the varied one, of locks that cross and end each by itself: for
    /// separate locks.
    pub variety: f32,
    /// How far the sides and back of separate locks are as drawn: broad waves over each other.
    pub sides: f32,
    /// How far the stubble is drawn as dots, with a clean edge.
    pub dots: f32,
    /// The other way round, stubble and all.
    pub mirror: bool,
    /// Whether the locks are loose strands: finer stubble, and the dark under them fades out where
    /// the hair does.
    pub strands: bool,
    pub sits: Sits,
}

/// Where hair sits on the head: turned about the middle of the skull, so that it stays on it,
/// then larger and moved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Sits {
    forward: f32,
    turn: f32,
    lean: f32,
    up: f32,
    size: f32,
    /// How full it is on each side of the head, their left and their right.
    pub left: f32,
    pub right: f32,
    /// How high it stands on the crown.
    pub crown: f32,
}

impl Sits {
    pub fn of(s: &crate::Settings) -> Sits {
        Sits { forward: s.of("hair_forward"), turn: s.of("hair_turn"), lean: s.of("hair_lean"), up: s.of("hair_up"), size: s.of("hair_size"), left: s.of("hair_left"), right: s.of("hair_right"), crown: s.of("hair_crown") }
    }

    /// Only as full to their left and right as that.
    pub const fn sides(left: f32, right: f32) -> Sits {
        Sits { forward: 0.0, turn: 0.0, lean: 0.0, up: 0.0, size: 0.0, left, right, crown: 0.0 }
    }

    fn turned(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, (self.turn * 25.0).to_radians(), (self.forward * 14.0).to_radians(), (-self.lean * 12.0).to_radians())
    }

    /// Where a place on hair goes. What hangs below the skull turns less, so long hair stays
    /// on the back.
    fn lay(&self, p: Vec3) -> Vec3 {
        let d = p - MIDDLE;
        let q = Quat::IDENTITY.slerp(self.turned(), smooth(-1.6, -0.3, d.y));
        MIDDLE + q * self.fuller(d) * (1.0 + 0.15 * self.size * smooth(-1.6, -0.3, d.y)) + Vec3::Y * self.up * 0.25
    }

    /// Wider to each side from the middle of the head out, and higher on the crown only: the
    /// hairline is lower than what that moves.
    fn fuller(&self, mut d: Vec3) -> Vec3 {
        if self.crown != 0.0 {
            let up = d.y.atan2(d.x.hypot(d.z)).to_degrees();
            d.y += self.crown * if self.crown > 0.0 { 0.3 } else { 0.22 } * smooth(42.0, 66.0, up);
        }
        d.x *= 1.0 + 0.3 * if d.x > 0.0 { self.left } else { self.right } * smooth(0.0, 0.5, d.x.abs());
        d
    }

    /// The other way, for what is on the skull itself: where the hair over it was made.
    pub fn back(&self, p: Vec3) -> Vec3 {
        MIDDLE + self.turned().inverse() * (p - Vec3::Y * self.up * 0.25 - MIDDLE)
    }
}

/// How far the skull goes from its middle, each way round and up, and under that the head and
/// neck from the line straight down from it: the ears left off, which hair goes behind and over.
pub(crate) struct Skull(Vec<f32>);

impl Skull {
    /// Degrees from one to the next.
    const STEP: usize = 3;
    const ROUND: usize = 360 / Self::STEP;
    /// Rows up from the middle, and those down from it, with how far apart they are.
    const UP: usize = 90 / Self::STEP;
    const DOWN: usize = 36;
    const DROP: f32 = 0.05;
    const ROWS: usize = Self::DOWN + Self::UP + 1;

    /// Where `p` is measured from.
    pub fn from(p: Vec3) -> Vec3 {
        Vec3::new(MIDDLE.x, p.y.min(MIDDLE.y), MIDDLE.z)
    }

    pub fn get() -> &'static Skull {
        static SKULL: OnceLock<Skull> = OnceLock::new();
        SKULL.get_or_init(|| {
            let tris: Vec<[Vec3; 3]> = skin_tris();
            let row = |r: usize| -> Vec<f32> {
                let el = ((r.max(Self::DOWN) - Self::DOWN) as f32 * Self::STEP as f32).to_radians();
                let from = MIDDLE - Vec3::Y * (Self::DOWN - r.min(Self::DOWN)) as f32 * Self::DROP;
                let far: Vec<f32> = (0..Self::ROUND).map(|c| {
                    let az = ((c * Self::STEP) as f32).to_radians();
                    let d = Vec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos());
                    tris.iter().filter_map(|[a, b, c]| {
                        let (e1, e2) = (*b - *a, *c - *a);
                        let p = d.cross(e2);
                        let det = e1.dot(p);
                        let s = from - *a;
                        let q = s.cross(e1);
                        let (u, v) = (s.dot(p) / det, d.dot(q) / det);
                        (det.abs() > 1e-9 && u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002).then(|| e2.dot(q) / det)
                    }).fold(0.0, f32::max)
                }).collect();
                // What stands out no wider than an ear isn't skull.
                const EAR: usize = 15 / Skull::STEP;
                let of = |from: &[f32], f: fn(f32, f32) -> f32| -> Vec<f32> { (0..Self::ROUND).map(|c| (0..=2 * EAR).map(|k| from[(c + Self::ROUND + k - EAR) % Self::ROUND]).reduce(f).unwrap()).collect() };
                of(&of(&far, f32::min), f32::max)
            };
            let row = &row;
            Skull(std::thread::scope(|s| {
                let rows: Vec<_> = (0..Self::ROWS).step_by(8).map(|from| s.spawn(move || (from..(from + 8).min(Self::ROWS)).flat_map(row).collect::<Vec<_>>())).collect();
                rows.into_iter().flat_map(|r| r.join().unwrap()).collect()
            }))
        })
    }

    /// How far off it `p` is, straight out.
    pub fn off(&self, p: Vec3) -> f32 {
        let (az, el) = round(p);
        let up = if el < 0.0 { (p.y - MIDDLE.y) / Self::DROP } else { el / Self::STEP as f32 };
        let (x, y) = (az.rem_euclid(360.0) / Self::STEP as f32, (up + Self::DOWN as f32).max(0.0));
        let (c, r) = (x as usize, (y as usize).min(Self::ROWS - 2));
        let (fx, fy) = (x - c as f32, y - r as f32);
        let at = |c: usize, r: usize| self.0[r * Self::ROUND + c % Self::ROUND];
        let across = |r: usize| at(c, r) * (1.0 - fx) + at(c + 1, r) * fx;
        p.distance(Self::from(p)) - (across(r) * (1.0 - fy) + across(r + 1) * fy)
    }

    /// `to`, where hair made at `from` was moved, brought back out if that took it in towards
    /// the skull: it lies closer then, never in it, and what lay over it still does.
    fn keep_out(&self, from: Vec3, to: Vec3) -> Vec3 {
        // The nearest it comes, of how far off it was.
        const LEAST: f32 = 0.4;
        let (was, now) = (self.off(from), self.off(to));
        if now >= was {
            return to;
        }
        let share = if was <= 0.0 { 1.0 } else { (((now / was).max(0.0).powi(4) + LEAST.powi(4)) / (1.0 + LEAST.powi(4))).powf(0.25) };
        // What hangs as low as the shoulders is left.
        let on = smooth(-1.7, -1.2, to.y - MIDDLE.y);
        to + (to - Self::from(to)).normalize_or_zero() * (was * share - now) * on
    }
}

/// Places of hair where `sits` puts them: out of the skin, those that were.
pub(crate) fn sit(places: &[Vec3], sits: Sits) -> Vec<Vec3> {
    if sits == Sits::default() {
        return places.to_vec();
    }
    let (skin, skull) = (skin(), Skull::get());
    let dips = |p: Vec3| skin.push_close(p * 0.1, 0.002, 0.03).map(|d| d * 10.0);
    let each = |p: &Vec3| {
        let to = skull.keep_out(*p, sits.lay(*p));
        dips(to).filter(|_| dips(*p).is_none()).map_or(to, |d| to + d)
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = places.chunks(places.len().div_ceil(8).max(1)).map(|c| s.spawn(move || c.iter().map(each).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

impl Shape {
    pub fn of(s: &crate::Settings) -> Shape {
        Shape { apart: s.of("lock_separation"), flick: s.of("end_flick"), crown: s.of("hair_crown"), variety: if s.of("lock_separation") > 0.0 { s.of("front_variety") } else { 0.0 }, sides: if s.of("lock_separation") > 0.0 { s.of("full_sides") } else { 0.0 }, dots: s.of("stubble_dots"), hairline: s.of("hairline"), sweep: s.of("sweep"), tip: s.of("lock_tip"), reach: s.of("stubble_reach"), ear: s.of("stubble_ear"), fade: s.of("stubble_fade"), mirror: s.of("hair_mirror") >= 0.5, strands: false, sits: Sits::of(s) }
    }

    /// What it is the mirror image of, for one that is.
    pub fn unmirrored(&self) -> Option<Shape> {
        let s = self.sits;
        self.mirror.then_some(Shape { mirror: false, sits: Sits { turn: -s.turn, lean: -s.lean, left: s.right, right: s.left, ..s }, ..*self })
    }

    /// How far up (degrees) the hairline is moved, `az` round the head: over the forehead
    /// only, never at the temples or behind.
    fn raise(&self, az: f32) -> f32 {
        self.hairline * 11.0 * smooth(62.0, 40.0, az.abs())
    }

    /// The low ends of the solid hair turned in or out.
    fn turn_ends(&self, p: Vec3) -> Vec3 {
        let end = smooth(-0.35, -1.3, p.y - MIDDLE.y);
        if self.flick == 0.0 || end == 0.0 {
            return p;
        }
        // Not what hangs by the face, and in only as far as there is room.
        let end = end * smooth(1.35, 0.85, p.z);
        let far = Vec3::new(p.x, 0.0, p.z - MIDDLE.z);
        p + (far.normalize_or_zero() * self.flick * if self.flick > 0.0 { 0.45 } else { 0.16 } + Vec3::Y * 0.15 * self.flick.abs()) * end
    }

    /// Where a place on the locks goes: round the skull, so that what lay on it still does.
    fn lay(&self, p: Vec3) -> Vec3 {
        let (az, el) = round(p);
        // From the crown down to the edge of the locks; those hanging lower stay.
        let front = smooth(82.0, 42.0, el);
        let sweep = -self.sweep * between(&SWEEP, az) * smooth(-34.0, 6.0, el);
        // Its tip, by itself: what hangs in front of the brow.
        let tip = -self.tip * 9.0 * smooth(0.0, 12.0, az) * smooth(52.0, 34.0, az) * smooth(26.0, 4.0, el);
        let turn = (self.raise(az) * smooth(-14.0, 14.0, el) + sweep + tip) * front * if p.z > MIDDLE.z { 1.0 } else { 0.0 };
        let d = p - MIDDLE;
        let (flat, high) = (d.x.hypot(d.z), d.length());
        // Lower down the forehead it lies closer: it falls along it, and isn't a peak over it.
        let high = high - 0.011 * (-turn).max(0.0) * smooth(1.02, 1.2, high);
        let at = (el + turn).to_radians();
        if flat < 1e-4 { p } else { MIDDLE + Vec3::new(d.x / flat * at.cos(), at.sin(), d.z / flat * at.cos()) * high }
    }
}

/// How far the front lock comes down at its lowest (degrees), round the head from their right.
const SWEEP: [(f32, f32); 8] = [(-60.0, 0.0), (-10.0, 0.0), (0.0, 1.5), (6.0, 7.0), (12.0, 13.0), (18.0, 15.0), (26.0, 13.0), (46.0, 0.0)];

/// Which way a place is from the skull's middle (degrees): round from the front to their left,
/// and up.
pub(crate) fn round(p: Vec3) -> (f32, f32) {
    let d = p - MIDDLE;
    (d.x.atan2(d.z).to_degrees(), d.y.atan2(d.x.hypot(d.z)).to_degrees())
}

/// 0 at `a` to 1 at `b` (either way round), eased.
pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The undercut's places, its hairline and front lock where `shape` has them.
pub(crate) fn places(shape: Shape) -> Vec<Vec3> {
    if let Some(of) = shape.unmirrored() {
        return places(of).into_iter().map(|p| p.with_x(-p.x)).collect();
    }
    if shape.apart > 0.0 {
        // They are as full and as high as asked already.
        return sit(&crate::locks::made(&shape).at, Sits { left: 0.0, right: 0.0, crown: 0.0, ..shape.sits });
    }
    let made = undercut();
    if shape == (Shape { reach: shape.reach, ear: shape.ear, fade: shape.fade, ..Shape::default() }) {
        return made.at.clone();
    }
    let skin = skin();
    let at: Vec<Vec3> = (made.at.iter())
        .map(|p| {
            let to = shape.turn_ends(shape.lay(*p));
            if to == *p { to } else { to + skin.push_close(to * 0.1, 0.002, 0.03).map_or(Vec3::ZERO, |d| d * 10.0) }
        })
        .collect();
    // Its right side is one edge along the skull: it stands out less far.
    sit(&at, Sits { right: shape.sits.right * 0.5, ..shape.sits })
}

/// The skin of the packed body's head, to keep out of.
pub(crate) fn skin() -> &'static Under {
    static SKIN: OnceLock<Under> = OnceLock::new();
    SKIN.get_or_init(|| skin_of(&Body::get().base, 0.1))
}

/// The undercut's mesh as `shape` has it: solid, or in separate locks.
pub(crate) fn mesh(shape: &Shape) -> std::borrow::Cow<'static, Made> {
    if shape.apart > 0.0 { std::borrow::Cow::Owned(crate::locks::made(shape)) } else { std::borrow::Cow::Borrowed(undercut()) }
}

/// The skin's triangles round the packed head.
pub(crate) fn skin_tris() -> Vec<[Vec3; 3]> {
    head(&Body::get().base, 1.0).0
}

/// The undercut, read once, and out of the skin wherever it dips into it.
pub(crate) fn undercut() -> &'static Made {
    static MADE: OnceLock<Made> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(LOCKS).read_to_end(&mut raw).expect("the packed undercut");
        let mut rest = raw.as_slice();
        let mut take = |n: usize| {
            let (a, b) = rest.split_at(n);
            rest = b;
            a
        };
        let u32_of = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap()) as usize;
        let f = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
        let (places, corners, count) = (u32_of(take(4)), u32_of(take(4)), u32_of(take(4)));
        let mut at: Vec<Vec3> = (0..places).map(|_| { let b = take(12); Vec3::new(f(&b[..4]), f(&b[4..8]), f(&b[8..])) }).collect();
        let (verts, uv) = (0..corners).map(|_| { let b = take(10); (u16::from_le_bytes([b[0], b[1]]) as usize, Vec2::new(f(&b[2..6]), f(&b[6..]))) }).unzip();
        let indices = (0..count).map(|_| { let b = take(2); u16::from_le_bytes([b[0], b[1]]) as u32 }).collect();
        let skin = skin();
        for p in &mut at {
            if let Some(d) = skin.push_close(*p * 0.1, 0.002, 0.03) {
                *p += d * 10.0;
            }
        }
        Made { at, verts, uv, indices }
    })
}

/// The locks' picture: the colour is laid over it.
pub(crate) fn picture() -> image::RgbaImage {
    let img = image::load_from_memory(PICTURE).expect("the undercut's picture").into_luma8();
    image::RgbaImage::from_fn(img.width(), img.height(), |x, y| {
        let l = img.get_pixel(x, y)[0];
        image::Rgba([l, l, l, 255])
    })
}

/// The skin's triangles at and round the head, in metres, each with its corners' ways out:
/// `at` the body's positions, `unit` a metre in theirs.
fn head(at: &[Vec3], unit: f32) -> (Vec<[Vec3; 3]>, Vec<[Vec3; 3]>) {
    let body = Body::get();
    let skin = &body.parts[0];
    let tris = || body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().all(|v| body.base[*v].y > 5.0));
    let mut n = vec![Vec3::ZERO; at.len()];
    for t in tris() {
        let [a, b, c] = t.map(|v| at[v]);
        t.iter().for_each(|v| n[*v] += (b - a).cross(c - a));
    }
    tris().filter(|t| t.iter().all(|v| body.base[*v].y > 5.2)).map(|t| (t.map(|v| at[v] * unit), t.map(|v| n[v].normalize_or_zero()))).unzip()
}

/// The skin of a head, to keep out of: as [`head`].
pub(crate) fn skin_of(at: &[Vec3], unit: f32) -> Under {
    let (tris, ways) = head(at, unit);
    let mut skin = Under::default();
    skin.add(tris.into_iter().zip(ways));
    skin
}

/// What the scalp is, at a place on the packed body.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Scalp {
    Bare,
    /// Shaved to stubble: how thick it is, from none where the hair stops growing to all of it
    /// at the edge of the locks.
    Shaved(f32),
    /// Under the locks: as thick, and how far it has run together into the locks' dark.
    Covered(f32, f32),
}

/// Between heights for each way round the head (degrees), a line through them.
fn between(line: &[(f32, f32)], az: f32) -> f32 {
    let i = line.iter().position(|p| p.0 > az).unwrap_or(line.len() - 1).max(1);
    let (a, b) = (line[i - 1], line[i]);
    a.1 + (b.1 - a.1) * ((az - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// How high the shaved side may go, round the head from past the middle of the back: from the
/// temple, over the ear, down to the back of the neck. The locks decide where under that.
const EDGE: [(f32, f32); 5] = [(-195.0, 60.0), (-150.0, 75.0), (-90.0, 75.0), (-40.0, 55.0), (-14.0, 40.0)];

/// Where hair grows, and where it is shaved: on the right and the back on that side, wherever
/// the locks don't lie close over it (`near`: how far the nearest of them is, in metres).
pub(crate) fn scalp(p: Vec3, near: f32, shape: Shape) -> Scalp {
    let (d, (az, el)) = (p - MIDDLE, round(shape.sits.back(p)));
    // The lowest the hair grows, round the head from the back on the right: square at the
    // temple, a finger from the end of the brow, and down in front of the ear.
    const LINE: [(f32, f32); 21] = [(-180.0, -56.0), (-150.0, -50.0), (-115.0, -34.0), (-100.0, -12.0), (-84.0, -13.0), (-78.0, -11.0), (-72.0, -7.0), (-66.0, -1.0), (-56.0, 3.0), (-50.0, 9.0), (-47.0, 19.0), (-41.0, 26.0), (-32.0, 29.0), (-19.0, 29.0), (0.0, 27.0), (23.0, 30.0), (44.0, 27.0), (52.0, 20.0), (60.0, 6.0), (68.0, -26.0), (180.0, -56.0)];
    const LEFT: [(f32, f32); 5] = [(80.0, -12.0), (100.0, -12.0), (115.0, -34.0), (150.0, -50.0), (180.0, -56.0)];
    // The same on that side where it goes on down in front of the ear: round at the temple, and level under it.
    const DOWN: [(f32, f32); 11] = [(-115.0, -34.0), (-100.0, -34.0), (-90.0, -36.0), (-78.0, -35.0), (-71.0, -31.0), (-65.0, -22.0), (-60.0, -11.0), (-56.0, -2.0), (-52.0, 6.0), (-49.0, 13.0), (-47.0, 19.0)];
    let forward = az - shape.reach * 9.0 * smooth(-88.0, -66.0, az) * smooth(-10.0, -30.0, az);
    let right = between(&LINE, forward);
    let right = if (DOWN[0].0..DOWN[10].0).contains(&forward) { right + (between(&DOWN, forward) - right) * shape.ear } else { right };
    let low = shape.raise(az) + if az > 68.0 { between(&LEFT, az.max(80.0)) } else { right };
    // And level across the nape under separate locks, not down to a point.
    let low = if shape.apart > 0.0 && az.abs() > 100.0 { low.max(-47.0) } else { low };
    // Not the face below the brow, nor the ears. (They end a little further back than where it does in front of them.)
    let front = 0.8 - 0.2 * shape.ear;
    let ear = p.x.abs() > 0.74 - 0.06 * shape.ear && (6.75..7.37).contains(&p.y) && (-0.15..front).contains(&p.z);
    if el < low || ear || (d.z > 0.62 && p.y < 7.6) {
        return Scalp::Bare;
    }
    // The shaved edge, from the temple, high over the ear, down to the nape.
    // A clean line where it was shaved to, and into the dark under the locks a fade: no line
    // there but where the locks are. The nape fades out, as it is cut.
    // Under separate locks it fades in further: softer still where it was cut.
    let soft = if shape.apart > 0.0 { 5.0 } else { 0.0 };
    let grown = smooth(0.0, if az.abs() > 100.0 { 14.0 + soft * 3.0 } else { 1.6 + soft + 14.0 * shape.fade }, el - low);
    // And behind the ear, where that is left out, into the skin round it.
    let round_ear = if p.x.abs() > 0.74 && p.y > 6.75 && p.z < front { ((-0.15 - p.z).max(0.0)).hypot((p.y - 7.37).max(0.0) * 3.0) } else { 1.0 };
    // So it does in front of it, over a few millimetres.
    let before = if shape.ear > 0.0 && p.x < 0.0 && p.y < 7.45 { 1.0 - shape.ear * smooth(7.45, 7.37, p.y) * smooth(front + 0.07, front, p.z) * smooth(-0.15, 0.3, p.z) } else { 1.0 };
    let grown = grown * smooth(0.0, 0.16, round_ear) * before;
    // The shaved side reaches a little past the middle of the back, low down. Where the locks
    // leave it, it is shaved; a little way under them it runs together into their dark.
    let az = if az > 165.0 { az - 360.0 } else { az };
    // Separate locks leave no hard edge: the stubble darkens towards them, over a finger's
    // width, wherever they are.
    if shape.apart > 0.0 && (az < -14.0 || d.z < 0.3 || shape.variety > 0.0) {
        // Dotted, the edge by the locks is clean too.
        let deep = if shape.strands {
            // Dark all over where hair grows, not only right by a lock: from the shaved side round.
            let grows = smooth(-14.0, -6.0, az).max(smooth(0.0, 8.0, el - between(&EDGE, az)));
            smooth(0.03, 0.002, near).max(grows) * smooth(0.0, 0.7, grown)
        } else { smooth(0.034 - 0.02 * shape.dots, 0.002, near) };
        return if deep > 0.0 { Scalp::Covered(grown, deep) } else { Scalp::Shaved(grown) };
    }
    if az < -14.0 && el < between(&EDGE, az) {
        let deep = ((0.016 - near) / 0.01).clamp(0.0, 1.0);
        return if deep > 0.0 { Scalp::Covered(grown, deep * deep) } else { Scalp::Shaved(grown) };
    }
    Scalp::Covered(grown, grown * grown)
}

/// A hair's colour as it is on the scalp: its own, or as far as `dark` that of its roots, in the
/// shade of the rest and duller. Bright hair is dyed, and the skin under it isn't.
pub(crate) fn shadowed(color: [u8; 3], dark: f32) -> [u8; 3] {
    let grey = color.iter().map(|c| *c as f32).sum::<f32>() / 3.0;
    color.map(|c| {
        let root = (grey + (c as f32 - grey) * 0.6) * 0.42;
        (c as f32 + (root - c as f32) * dark) as u8
    })
}

/// Stubble and the dark under the locks painted on the skin's picture, in the hair's colour.
/// (`dark`: how much of the shaved skin it hides.)
pub(crate) fn paint_scalp(px: &mut [u8], color: [u8; 3], dark: f32, shape: Shape) {
    let n = sheet::N;
    let marks = marks(n, shape);
    let px = px.as_chunks_mut::<4>().0;
    let mut lay = |i: usize, k: f32| {
        let p = &mut px[sheet::texel(i)];
        (0..3).for_each(|c| p[c] = (p[c] as f32 + (color[c] as f32 - p[c] as f32) * k) as u8);
    };
    // How much of it is on each pixel, to carry past the edges of the head's pieces.
    let mut done = if shape.apart > 0.0 { vec![f32::NAN; n * n] } else { vec![] };
    if !done.is_empty() {
        head_at(n).iter().for_each(|(i, _)| done[*i] = 0.0);
    }
    // How much is laid on a pixel, and how much of that is carried on.
    let much = |i: usize, m: &Scalp| -> Option<(f32, f32)> {
        let (Scalp::Shaved(g) | Scalp::Covered(g, _)) = m else { return None };
        if *g == 0.0 {
            return None;
        }
        // Fine dark dots that get closer, the skin between them shadowed: the
        // stubble. Under the locks it runs together.
        let at = sheet::from_head(i % n, i / n, n)?;
        let (x, y) = ((at.x * n as f32) as u32, (at.y * n as f32) as u32);
        let deep = if let Scalp::Covered(_, d) = m { *d } else { 0.0 };
        // A few short strokes stand out, as an artist would flick them in.
        let (cx, cy) = (x / 9, y / 13);
        let r = |k: u32| hash(cx.wrapping_mul(7) + k, cy.wrapping_mul(3) + k * 5);
        let (sx, sy) = (cx * 9 + (r(1) * 6.0) as u32, cy * 13 + (r(2) * 6.0) as u32);
        let flick = r(3) < 0.4 && y >= sy && y < sy + 7 && x == sx + (y - sy) / 3;
        let grain = 0.92 + 0.1 * hash(x / 2, y / 2);
        if shape.dots > 0.0 && deep < 1.0 {
            let k = dotted(at, *g, dark, n, shape.strands) * (1.0 - deep) + 0.9 * deep;
            let plain = (g * dark * grain).min(0.95);
            let plain = plain + (0.9 - plain) * deep;
            return Some((plain + (k - plain) * shape.dots, k));
        }
        let stubble = (g * dark * grain * if flick { 1.35 } else { 1.0 }).min(0.95);
        let k = stubble + (0.9 - stubble) * deep;
        Some((k, k))
    };
    let run = n.div_ceil(16) * n;
    let all: Vec<Vec<(usize, f32, f32)>> = std::thread::scope(|s| {
        let much = &much;
        let parts: Vec<_> = marks.chunks(run).enumerate().map(|(part, marks)| s.spawn(move || marks.iter().enumerate().filter_map(|(i, m)| much(part * run + i, m).map(|(k, on)| (part * run + i, k, on))).collect())).collect();
        parts.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (i, k, on) in all.into_iter().flatten() {
        lay(i, k);
        if let Some(d) = done.get_mut(i) {
            *d = on;
        }
    }
    // Seen small, what is beside the edge shows through as a line of bare skin down the back
    // of the head, where the pieces meet.
    const OVER: usize = 24;
    if !done.is_empty() {
        for (along, next, line) in [(1, n, n), (n, 1, n)] {
            let was = done.clone();
            for l in 0..line {
                let mut run = |order: &mut dyn Iterator<Item = usize>| {
                    let (mut last, mut far) = (0.0, OVER);
                    for x in order {
                        let i = l * next + x * along;
                        if was[i].is_nan() {
                            far += 1;
                            if far <= OVER && last > 0.0 && done[i].is_nan() {
                                done[i] = last;
                                lay(i, last);
                            }
                        } else {
                            (last, far) = (was[i], 0);
                        }
                    }
                };
                run(&mut (0..n));
                run(&mut (0..n).rev());
            }
        }
    }
}

/// The dark under hair that is grown ([`crate::grown`]), painted where it is, in its colour and as
/// grey as it is there.
pub(crate) fn paint_roots(px: &mut [u8], r: &Roots) {
    let style = crate::grown::Style::of(r.id, &r.asked);
    let grey = crate::barber::GREY;
    let all = head_at(sheet::N);
    // How much of each is covered: that is the slow part.
    let much: Vec<Vec<f32>> = std::thread::scope(|s| {
        let parts: Vec<_> = all.chunks(all.len().div_ceil(12).max(1)).map(|part| s.spawn(|| part.iter().map(|(_, at)| {
            let from = r.sits.back(*at);
            0.92 * crate::grown::covered(&style, if r.mirror { from.with_x(-from.x) } else { from })
        }).collect())).collect();
        parts.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let [dots, dark] = r.asked.dots;
    for ((i, at), k) in all.iter().zip(much.into_iter().flatten()) {
        let k = if dots > 0.0 && k > 0.0 {
            let on = Vec2::new((*i % sheet::N) as f32, (*i / sheet::N) as f32) / sheet::N as f32;
            k + (dotted(on, k, dark, sheet::N, false) - k) * dots
        } else { k };
        if k > 0.0 {
            let old = 1.0 - (1.0 - r.grey.all) * (1.0 - r.grey.temples * r.grey.beside(*at));
            let p = sheet::texel(*i) * 4;
            (0..3).for_each(|c| {
                let own = r.color[c] as f32;
                let to = (own + (grey[c].max(own) - own) * old) * 0.8;
                px[p + c] = (px[p + c] as f32 + (to - px[p + c] as f32) * k) as u8;
            });
        }
    }
}

/// What the scalp is painted from under hair that is grown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Roots {
    id: &'static str,
    color: [u8; 3],
    asked: crate::grown::Asked,
    sits: Sits,
    mirror: bool,
    grey: Grey,
}

impl Roots {
    pub fn of(id: &'static str, color: [u8; 3], s: &crate::Settings) -> Roots {
        let to = crate::wear::Styled::of(s);
        // What grows on the face is no matter to the scalp.
        Roots { id, color: shadowed(color, s.of("scalp_dark")), asked: to.grown.no_beard(), sits: to.hair.sits, mirror: to.trim.mirror, grey: to.grey }
    }
}

/// Stubble as an artist dots it, at a place on the picture: an even tone that ends in a clean,
/// grainy edge where it was cut, fine grain, and here and there a round dot. (`small`: many small
/// ones instead, as hairs that were just cut are.)
pub(crate) fn dotted(at: Vec2, grown: f32, dark: f32, n: usize, small: bool) -> f32 {
    let at = at * n as f32;
    // The dots nearest it, one in each square, each somewhere in it.
    let dots = |size: f32, share: f32, r: f32, seed: u32| {
        let c = (at / size).floor();
        (-1..=1).flat_map(|y| (-1..=1).map(move |x| (x, y))).map(|(x, y)| {
            let (cx, cy) = ((c.x as i32 + x) as u32, (c.y as i32 + y) as u32);
            let h = |k: u32| hash(cx.wrapping_mul(13) + seed + k, cy.wrapping_mul(7) + k * 11);
            if h(1) > share {
                return 0.0;
            }
            let to = (Vec2::new(cx as f32 + 0.2 + 0.6 * h(2), cy as f32 + 0.2 + 0.6 * h(3)) * size - at) * Vec2::new(1.0, 0.75);
            smooth(r * (0.75 + 0.5 * h(4)) + 0.7, r * (0.75 + 0.5 * h(4)) - 0.7, to.length())
        }).fold(0.0, f32::max)
    };
    let edge = smooth(0.1, 0.34, grown + (hash(at.x as u32 / 3, at.y as u32 / 3) - 0.5) * 0.16);
    let tone = 0.62 * dark * (0.94 + 0.12 * hash(at.x as u32 / 2, at.y as u32 / 2));
    let fine = dots(7.0, 0.7, 1.1, 5) * 0.22;
    let bold = dots(19.0, 0.62, 2.4, 91) * 0.75;
    if small {
        // The further from the hair, the fewer.
        let edge = smooth(0.02, 0.6, grown + (hash(at.x as u32 / 3, at.y as u32 / 3) - 0.5) * 0.2);
        let some = dots(5.0, 0.35 + 0.45 * grown, 1.0, 33) * 0.34;
        let more = dots(8.0, 0.25 + 0.4 * grown, 1.35, 57) * 0.42;
        return (edge * (tone * 0.85 + (1.0 - tone) * some.max(more))).min(0.95);
    }
    (edge * (tone + (1.0 - tone) * fine.max(bold))).min(0.95)
}

/// Make ready what a scalp of this shape is painted with.
pub(crate) fn warm(shape: Shape) {
    marks(sheet::N, shape);
}

/// For each of the skin's picture's pixels `n` wide, what scalp it is: worked out by where it is
/// on the body, so the edge is as sharp as the picture. The last shape's are kept.
fn marks(n: usize, shape: Shape) -> Arc<Vec<Scalp>> {
    // A mirrored one is looked up on the other side.
    let (shape, side) = shape.unmirrored().map_or((shape, 1.0), |s| (s, -1.0));
    type Marks = (usize, Shape, f32, Arc<Vec<Scalp>>);
    static MARKS: Mutex<Option<Marks>> = Mutex::new(None);
    let mut last = MARKS.lock().unwrap();
    if let Some((m, s, x, marks)) = &*last
        && (*m, *s, *x) == (n, shape, side)
    {
        return marks.clone();
    }
    let at = head_at(n);
    // How near the locks are: their surface, in metres.
    let (made, places) = (mesh(&shape), places(shape));
    let mut locks = Under::default();
    locks.add(made.indices.as_chunks::<3>().0.iter().map(|t| (t.map(|i| places[made.verts[i as usize]] * 0.1), [Vec3::Y; 3])));
    let mut marks = vec![Scalp::Bare; n * n];
    let of: Vec<Vec<(usize, Scalp)>> = std::thread::scope(|s| {
        let parts: Vec<_> = at.chunks(at.len().div_ceil(8).max(1)).map(|part| {
            let locks = &locks;
            s.spawn(move || part.iter().map(|(i, p)| {
                let p = &p.with_x(p.x * side);
                // The nearest lock only matters where hair grows.
                let first = scalp(*p, 1.0, shape);
                (*i, if first == Scalp::Bare { first } else { scalp(*p, locks.nearest(*p * 0.1).map_or(1.0, |n| n.0), shape) })
            }).collect()) }).collect();
        parts.into_iter().map(|t| t.join().unwrap()).collect()
    });
    of.into_iter().flatten().for_each(|(i, m)| marks[i] = m);
    let marks = Arc::new(marks);
    *last = Some((n, shape, side, marks.clone()));
    marks
}

/// How light hair is at a place `across` its strands (one is about 1 wide) and `along` them:
/// 1 as it was, by `much` lighter on some and darker on others.
pub(crate) fn strand(across: f32, along: f32, much: f32) -> f32 {
    let noise = |x: f32, seed: u32| {
        let i = x.floor();
        let at = |i: f32| hash((i as i32 + 4096) as u32, seed);
        at(i) + (at(i + 1.0) - at(i)) * smooth(0.0, 1.0, x - i)
    };
    // Broad ones and fine ones, each stronger and weaker along it.
    let (broad, fine) = (noise(across * 0.9 + 0.25 * (along * 1.3).sin(), 11), noise(across * 2.1 + 0.2 * (along * 2.1).sin(), 23));
    let sheen = noise(along * 1.6 + broad * 1.5, 5);
    let light = smooth(0.62, 0.9, broad) * (0.45 + 0.9 * sheen) + 0.6 * smooth(0.6, 0.9, fine);
    let dark = smooth(0.42, 0.12, broad) * 0.5 + 0.35 * smooth(0.45, 0.1, fine);
    1.0 + much * (1.9 * light - 0.9 * dark)
}

/// How much ink is at a place among the strands: strokes along them, each from thin to thin, some
/// long and some short, and two or three together. `wide`: from fine (-1) to bold (1).
pub(crate) fn inked(across: f32, along: f32, wide: f32) -> f32 {
    /// How many strands there are to a stroke, and how far along one may go.
    const EACH: f32 = 4.2;
    const LONG: f32 = 3.4;
    let mut most = 0.0f32;
    // Two lots, the second shorter and finer, between the first.
    for (lot, size) in [(0u32, 1.0f32), (1, 0.6)] {
        let x = across / EACH + lot as f32 * 0.37;
        for lane in x.floor() as i32 - 1..=x.floor() as i32 + 1 {
            let y = along / (LONG * size) + hash((lane + 4096) as u32, 61 + lot);
            let run = y.floor();
            let rand = |n: u32| hash((lane + 4096) as u32 * 31 + n, (run as i32 + 512) as u32 * 7 + lot + 83);
            // They come in groups: there are places without any.
            let group = thread(lane as f32 * 0.31 + run * 5.3 + 200.0);
            if rand(0) > 0.1 + 0.8 * group {
                continue;
            }
            let long = 0.35 + 0.6 * rand(1);
            let t = (y - run - (1.0 - long) * rand(2)) / long;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let mid = lane as f32 + 0.5 + 0.6 * (rand(3) - 0.5) + 0.07 * (t * 4.0 + rand(4) * 6.0).sin();
            // Broadest nearer its beginning, as a brush leaves it.
            let press = smooth(0.0, 0.3, t) * (1.0 - t).powf(0.8);
            let half = (0.055 + 0.05 * rand(5)) * size * 1.9f32.powf(wide) * press;
            let off = (x - mid).abs();
            most = most.max(smooth(half + 0.02, half - 0.015, off) * smooth(0.0, 0.03, half));
        }
    }
    most
}

/// One strand from the next, 0 to 1, over them (one is about 1 wide).
pub(crate) fn thread(across: f32) -> f32 {
    let i = across.floor();
    let at = |i: f32| hash((i as i32 + 4096) as u32, 41);
    at(i) + (at(i + 1.0) - at(i)) * smooth(0.0, 1.0, across - i)
}

/// Where on the packed head each pixel of the skin's picture's head half is, for those that are.
fn head_at(n: usize) -> &'static [(usize, Vec3)] {
    static AT: OnceLock<Vec<(usize, Vec3)>> = OnceLock::new();
    AT.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = &body.indices[skin.start..skin.start + skin.len];
        let head: Vec<u32> = run.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| body.base[body.verts[*i as usize] as usize].y > 6.3)).flatten().copied().collect();
        let of = |k: usize| crate::paint::spread(sheet::head(), &head, &body.verts.iter().map(|v| body.base[*v as usize][k]).collect::<Vec<_>>(), n);
        let (x, y, z) = (of(0), of(1), of(2));
        (0..n * n).map(|i| (i, Vec3::new(x[i], y[i], z[i]))).filter(|p| p.1.y > 6.0).collect()
    })
}

pub(crate) fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings, Wear};

    /// The skin's triangles that move with the head alone.
    fn skull() -> Vec<[Vec3; 3]> {
        let body = Body::get();
        let h = body.joint("mixamorig:Head").expect("a head") as u16;
        let on_head = |v: usize| body.bones[v].iter().zip(body.weights[v].to_array()).filter(|x| *x.0 == h).map(|x| x.1).sum::<f32>() > 0.5;
        let skin = &body.parts[0];
        body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().all(|v| on_head(*v))).map(|t| t.map(|v| body.base[v])).collect()
    }

    /// How far the scalp is from the skull's middle, that way: where it last leaves the skin.
    fn reach(skull: &[[Vec3; 3]], d: Vec3) -> f32 {
        let mut far = 0.6f32;
        for [a, b, c] in skull {
            let (e1, e2) = (*b - *a, *c - *a);
            let p = d.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-9 {
                continue;
            }
            let s = MIDDLE - *a;
            let u = s.dot(p) / det;
            let q = s.cross(e1);
            let v = d.dot(q) / det;
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            far = far.max(e2.dot(q) / det);
        }
        far
    }

    #[test]
    fn dyed_hair_has_darker_duller_roots_when_asked() {
        let red = [200, 60, 50];
        assert_eq!(shadowed(red, 0.0), red);
        let root = shadowed(red, 1.0);
        assert!(root[0] < 90 && root[0] - root[2] < (red[0] - red[2]) / 3, "{root:?}");
        // On the skin of an undercut, and of hair that is grown.
        for hair in ["base_undercut", "base_crop"] {
            let look = |k: f32| {
                let mut h = crate::Human::new(crate::Settings::default().with("scalp_dark", k));
                let mut wear = crate::Wear::default().with("hair", hair);
                wear.paint("hair", Some(crate::Color(red)));
                h.dress(&wear);
                h.paint();
                h.model.images[0].as_ref().unwrap().levels[0].2.iter().map(|p| *p as u64).sum::<u64>()
            };
            assert!(look(1.0) < look(0.0), "{hair}");
        }
    }

    /// The undercut is solid, moves with the head alone, stays out of the skin, and has its
    /// shaved side painted on the scalp.
    #[test]
    fn the_undercut_is_solid_moves_with_the_head_and_is_shaved_on_the_right() {
        let mut h = Human::new(Settings::default());
        h.dress(&Wear::default().with("hair", "base_undercut"));
        let at = 1 + h.slots().position(|s| s == "hair").unwrap();
        let prim = &h.model.meshes[0].prims[at];
        let material = &h.model.materials[prim.material.unwrap()];
        assert!(material.alpha == wundur_render::gltf::Alpha::Opaque);
        let body = Body::get();
        let head = body.joint("mixamorig:Head").unwrap() as u16;
        assert!(prim.joints.as_ref().unwrap().iter().zip(prim.weights.as_ref().unwrap()).all(|(j, w)| j[0] == head && w.x > 0.99));
        // Out of the head: past where its skin is, each way from the skull's middle.
        let skull = skull();
        let middle = MIDDLE * 0.1;
        let inside = prim.positions.iter().filter(|p| p.y > middle.y + 0.02).filter(|p| reach(&skull, (**p - middle).normalize() * 1.0) * 0.1 > (**p - middle).length() + 0.002).count();
        assert!(inside < prim.positions.len() / 50, "{inside} of {} inside the head", prim.positions.len());
        // Right shaved, left and top not.
        assert!(matches!(scalp(Vec3::new(-0.72, 7.4, 0.3), 1.0, Shape::default()), Scalp::Shaved(g) if g > 0.5));
        assert!(matches!(scalp(Vec3::new(-0.72, 7.4, 0.3), 0.005, Shape::default()), Scalp::Covered(..)));
        assert!(matches!(scalp(Vec3::new(0.72, 7.6, 0.3), 1.0, Shape::default()), Scalp::Covered(..)));
        assert!(matches!(scalp(Vec3::new(0.0, 8.45, 0.6), 1.0, Shape::default()), Scalp::Covered(..)));
        assert_eq!(scalp(Vec3::new(0.3, 7.4, 1.4), 1.0, Shape::default()), Scalp::Bare);
        h.paint();
        assert!(h.model.images[0].is_some());
    }

    /// As it is, the shaved side ends over the ear, in a point before it. It can go on down in front of it.
    #[test]
    fn stubble_goes_down_in_front_of_the_ear_when_asked_to() {
        for (hair, reach) in [("base_undercut", 0.0), ("base_swept", 0.6)] {
            let on = |k: f32| Shape { strands: hair == "base_swept", ..Shape::of(&Settings::default().with("stubble_reach", reach).with("stubble_ear", k)) };
            let much = |k: f32, p: [f32; 3]| match scalp(Vec3::from(p), 1.0, on(k)) {
                Scalp::Shaved(g) | Scalp::Covered(g, _) => g,
                Scalp::Bare => 0.0,
            };
            // How far down it goes there.
            let [usual, half, all] = [0.0, 0.5, 1.0].map(|k| (0..100).map(|i| 7.6 - i as f32 * 0.01).take_while(|y| much(k, [-0.75, *y, 0.81]) > 0.5).last().unwrap());
            assert!(usual > 7.25 && (6.95..7.15).contains(&all) && half < usual - 0.05 && half > all + 0.05, "{hair}: down to {usual:.2}, {half:.2} and {all:.2}");
            // Not on the ear, the cheek and the jaw.
            for p in [[-0.85, 7.2, 0.5], [-0.76, 7.2, 0.54], [-0.77, 7.3, 0.57], [-0.72, 7.1, 1.05], [-0.7, 6.8, 0.8]] {
                assert_eq!((much(0.0, p), much(1.0, p)), (0.0, 0.0), "{hair} at {p:?}");
            }
            // But up to the ear: with bare skin between the two, it is a tongue on the cheek.
            for p in [[-0.72, 7.29, 0.65], [-0.72, 7.21, 0.66], [-0.71, 7.14, 0.65]] {
                assert!(much(1.0, p) > 0.5, "{hair}: {:.2} at {p:?}", much(1.0, p));
            }
            // It comes in softly beside the ear, with no edge.
            for y in [7.15, 7.25, 7.33] {
                let along: Vec<f32> = (0..18).map(|i| much(1.0, [-0.755, y, 0.6 + i as f32 * 0.01])).collect();
                let step = along.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
                assert!(step < 0.25, "{hair}: an edge at {y}: {along:.1?}");
            }
            // Nor is it another over the ear, behind it and over the forehead.
            for p in [[-0.75, 7.6, 0.4], [-0.62, 6.9, -0.35], [0.0, 8.1, 1.4], [-0.45, 7.95, 1.2], [0.72, 7.6, 0.3]] {
                assert_eq!(much(0.0, p), much(1.0, p), "{hair} at {p:?}");
            }
        }
    }

    fn hair(set: &[(&str, f32)]) -> (Human, usize) {
        let mut s = Settings::default();
        set.iter().for_each(|(k, v)| assert!(s.set(k, *v), "{k}"));
        let mut h = Human::new(s);
        h.dress(&Wear::default().with("hair", "base_undercut"));
        let at = 1 + h.slots().position(|s| s == "hair").unwrap();
        (h, at)
    }

    /// In separate locks it has no more triangles than the solid one, moves with the head alone,
    /// stays out of the head however its sliders are, and each lock ends in one point.
    #[test]
    fn separate_locks_are_as_light_and_stay_out_of_the_head() {
        let skull = skull();
        let middle = MIDDLE * 0.1;
        let head = Body::get().joint("mixamorig:Head").unwrap() as u16;
        let cases: [&[(&str, f32)]; 13] = [&[("lock_separation", 0.75), ("front_variety", 1.0), ("full_sides", 1.0)], &[("lock_separation", 0.5), ("full_sides", 1.0), ("hair_left", -1.0), ("end_flick", -1.0)], &[("lock_separation", 0.5), ("front_variety", 1.0), ("full_sides", 0.5), ("hair_crown", -1.0)], &[("lock_separation", 0.5), ("front_variety", 1.0)], &[("lock_separation", 0.5), ("front_variety", 1.0), ("end_flick", -1.0), ("hair_left", -1.0), ("hairline", -1.0)], &[("lock_separation", 0.5), ("front_variety", 0.4), ("hair_crown", -1.0)], &[("lock_separation", 0.5)], &[("lock_separation", 0.02)], &[("lock_separation", 1.0), ("end_flick", 1.0)], &[("lock_separation", 0.5), ("end_flick", -1.0)], &[("lock_separation", 0.5), ("hair_left", -1.0), ("hair_right", -1.0)], &[("lock_separation", 0.5), ("hair_crown", -1.0), ("hairline", -1.0), ("sweep", 1.0)], &[("lock_separation", 0.5), ("hair_size", -1.0), ("lock_tip", 1.0)]];
        for set in cases {
            let (h, at) = hair(set);
            let p = &h.model.meshes[0].prims[at];
            // Full sides are half as many locks again.
            let most = undercut().indices.len() * if set.iter().any(|s| s.0 == "full_sides") { 3 } else { 2 } / 2;
            assert!(p.indices.len() <= most, "{} triangles", p.indices.len() / 3);
            assert!(p.positions.iter().all(|p| p.is_finite()));
            assert!(p.joints.as_ref().unwrap().iter().zip(p.weights.as_ref().unwrap()).all(|(j, w)| j[0] == head && w.x > 0.99));
            // Its roots are in the skin.
            let inside = p.positions.iter().filter(|p| p.y > middle.y + 0.02).filter(|p| reach(&skull, (**p - middle).normalize()) * 0.1 > (**p - middle).length() + 0.003).count();
            assert!(inside < p.positions.len() / 25, "{set:?}: {inside} of {} inside the head", p.positions.len());
        }
    }

    /// The crown goes up and down and the hairline stays; each side is as wide as its own
    /// slider says.
    #[test]
    fn the_crown_and_each_side_move_by_themselves() {
        for apart in [0.0, 0.5] {
            let at = |set: &[(&str, f32)]| {
                let (h, at) = hair(&[&[("lock_separation", apart)], set].concat());
                h.model.meshes[0].prims[at].positions.clone()
            };
            let was = at(&[]);
            let edge = |at: &[Vec3], f: fn(&Vec3) -> f32| at.iter().map(f).fold(f32::MIN, f32::max);
            let (high, low) = (at(&[("hair_crown", 1.0)]), at(&[("hair_crown", -1.0)]));
            assert!(edge(&high, |p| p.y) > edge(&was, |p| p.y) + 0.015 && edge(&low, |p| p.y) < edge(&was, |p| p.y) - 0.01);
            // Over the forehead, what lies lowest.
            let laid = |crown: f32| { let mut s = Settings::default(); s.set("lock_separation", apart); s.set("hair_crown", crown); places(Shape::of(&s)) };
            let (was, high) = (laid(0.0), laid(1.0));
            let over: Vec<(usize, f32)> = was.iter().map(|p| round(*p)).enumerate().filter(|x| x.1.0.abs() < 25.0).map(|(i, (_, el))| (i, el)).collect();
            let lowest = over.iter().map(|x| x.1).fold(f32::MAX, f32::min);
            for (i, _) in over.iter().filter(|x| x.1 < lowest + 6.0) {
                assert!(was[*i].distance(high[*i]) < 0.03, "the hairline moved by {}", was[*i].distance(high[*i]));
            }
            let was = at(&[]);
            let (left, right) = (at(&[("hair_left", 1.0)]), at(&[("hair_right", 1.0)]));
            assert!(edge(&left, |p| p.x) > edge(&was, |p| p.x) + 0.015 && (edge(&left, |p| -p.x) - edge(&was, |p| -p.x)).abs() < 0.002);
            assert!(edge(&right, |p| -p.x) > edge(&was, |p| -p.x) + 0.004 && (edge(&right, |p| p.x) - edge(&was, |p| p.x)).abs() < 0.002);
        }
    }

    /// The other mesh is there as the slider leaves 0 and gone when it is back, with its own
    /// picture; strands make it lighter in some places and darker in others.
    #[test]
    fn it_goes_to_separate_locks_and_back() {
        let (mut h, at) = hair(&[]);
        h.paint();
        let image = |h: &Human| { let i = h.model.materials[at].base_tex.as_ref().unwrap().image.unwrap(); h.model.images[i].as_ref().unwrap().levels[0].2.clone() };
        let (was, picture) = (h.model.meshes[0].prims[at].clone(), image(&h));
        let mut s = *h.settings();
        s.set("lock_separation", 0.3);
        h.set(s);
        h.paint();
        assert_ne!(h.model.meshes[0].prims[at].indices.len(), was.indices.len());
        assert_ne!(image(&h), picture);
        let (plain, base) = (image(&h), h.model.materials[at].base.x);
        s.set("strands", 1.0);
        h.set(s);
        h.paint();
        let seen = |px: &[u8], base: f32| px.as_chunks::<4>().0.iter().map(|p| (p[0] as f32 / 255.0).powf(2.2) * base).collect::<Vec<_>>();
        let (a, b) = (seen(&plain, base), seen(&image(&h), h.model.materials[at].base.x));
        let part = |f: fn(f32, f32) -> bool| a.iter().zip(&b).filter(|(a, b)| f(**a, **b)).count() as f32 / a.len() as f32;
        assert!(part(|a, b| b > a * 1.3) > 0.1 && part(|a, b| b < a * 0.8) > 0.1);
        s.set("lock_separation", 0.0);
        s.set("strands", 0.0);
        h.set(s);
        h.paint();
        assert_eq!(h.model.meshes[0].prims[at].indices, was.indices);
        assert!(h.model.meshes[0].prims[at].positions == was.positions && image(&h) == picture);
    }
}

