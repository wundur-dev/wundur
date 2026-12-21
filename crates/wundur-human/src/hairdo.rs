//! Hair Wundur has itself, rather than packed with the others: the undercut, solid locks of
//! a side sweep made for the packed body's head, and what is painted on the scalp under them.
//! It is fitted to every other head as packed hair is ([`crate::wear`]).
//!
//! The packed body's lengths (decimetres) throughout, as it is kept in.

use std::io::Read;
use std::sync::{Arc, Mutex, OnceLock};

use wundur_render::glam::{EulerRot, Quat, Vec2, Vec3};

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
    /// How soft the stubble's edge is.
    pub fade: f32,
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
}

impl Sits {
    pub fn of(s: &crate::Settings) -> Sits {
        Sits { forward: s.of("hair_forward"), turn: s.of("hair_turn"), lean: s.of("hair_lean"), up: s.of("hair_up"), size: s.of("hair_size") }
    }

    fn turned(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, (self.turn * 25.0).to_radians(), (self.forward * 14.0).to_radians(), (-self.lean * 12.0).to_radians())
    }

    /// Where a place on hair goes. What hangs below the skull turns less, so long hair stays
    /// on the back.
    fn lay(&self, p: Vec3) -> Vec3 {
        let d = p - MIDDLE;
        let q = Quat::IDENTITY.slerp(self.turned(), smooth(-1.6, -0.3, d.y));
        MIDDLE + q * d * (1.0 + 0.15 * self.size * smooth(-1.6, -0.3, d.y)) + Vec3::Y * self.up * 0.25
    }

    /// The other way, for what is on the skull itself: where the hair over it was made.
    fn back(&self, p: Vec3) -> Vec3 {
        MIDDLE + self.turned().inverse() * (p - Vec3::Y * self.up * 0.25 - MIDDLE)
    }
}

/// Places of hair where `sits` puts them: out of the skin, those that were.
pub(crate) fn sit(places: &[Vec3], sits: Sits) -> Vec<Vec3> {
    if sits == Sits::default() {
        return places.to_vec();
    }
    let skin = skin();
    let dips = |p: Vec3| skin.push_close(p * 0.1, 0.002, 0.03).map(|d| d * 10.0);
    let each = |p: &Vec3| {
        let to = sits.lay(*p);
        dips(to).filter(|_| dips(*p).is_none()).map_or(to, |d| to + d)
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = places.chunks(places.len().div_ceil(8).max(1)).map(|c| s.spawn(move || c.iter().map(each).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

impl Shape {
    pub fn of(s: &crate::Settings) -> Shape {
        Shape { hairline: s.of("hairline"), sweep: s.of("sweep"), tip: s.of("lock_tip"), reach: s.of("stubble_reach"), fade: s.of("stubble_fade"), sits: Sits::of(s) }
    }

    /// How far up (degrees) the hairline is moved, `az` round the head: over the forehead
    /// only, never at the temples or behind.
    fn raise(&self, az: f32) -> f32 {
        self.hairline * 11.0 * smooth(62.0, 40.0, az.abs())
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
    let made = undercut();
    if shape == (Shape { reach: shape.reach, fade: shape.fade, ..Shape::default() }) {
        return made.at.clone();
    }
    let skin = skin();
    let at: Vec<Vec3> = (made.at.iter())
        .map(|p| {
            let to = shape.lay(*p);
            if to == *p { to } else { to + skin.push_close(to * 0.1, 0.002, 0.03).map_or(Vec3::ZERO, |d| d * 10.0) }
        })
        .collect();
    sit(&at, shape.sits)
}

/// The skin of the packed body's head, to keep out of.
pub(crate) fn skin() -> &'static Under {
    static SKIN: OnceLock<Under> = OnceLock::new();
    SKIN.get_or_init(|| skin_of(&Body::get().base, 0.1))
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
    let low = shape.raise(az) + if az > 68.0 { between(&LEFT, az.max(80.0)) } else { between(&LINE, az - shape.reach * 9.0 * smooth(-88.0, -66.0, az) * smooth(-10.0, -30.0, az)) };
    // Not the face below the brow, nor the ears.
    let ear = p.x.abs() > 0.74 && (6.75..7.37).contains(&p.y) && (-0.15..0.8).contains(&p.z);
    if el < low || ear || (d.z > 0.62 && p.y < 7.6) {
        return Scalp::Bare;
    }
    // The shaved edge, from the temple, high over the ear, down to the nape.
    // A clean line where it was shaved to, and into the dark under the locks a fade: no line
    // there but where the locks are. The nape fades out, as it is cut.
    let grown = smooth(0.0, if az.abs() > 100.0 { 14.0 } else { 1.6 + 14.0 * shape.fade }, el - low);
    // And behind the ear, where that is left out, into the skin round it.
    let round_ear = if p.x.abs() > 0.74 && p.y > 6.75 && p.z < 0.8 { ((-0.15 - p.z).max(0.0)).hypot((p.y - 7.37).max(0.0) * 3.0) } else { 1.0 };
    let grown = grown * smooth(0.0, 0.16, round_ear);
    // The shaved side reaches a little past the middle of the back, low down. Where the locks
    // leave it, it is shaved; a little way under them it runs together into their dark.
    let az = if az > 165.0 { az - 360.0 } else { az };
    if az < -14.0 && el < between(&EDGE, az) {
        let deep = ((0.016 - near) / 0.01).clamp(0.0, 1.0);
        return if deep > 0.0 { Scalp::Covered(grown, deep * deep) } else { Scalp::Shaved(grown) };
    }
    Scalp::Covered(grown, grown * grown)
}

/// Stubble and the dark under the locks painted on the skin's picture, in the hair's colour.
/// (`dark`: how much of the shaved skin it hides.)
pub(crate) fn paint_scalp(px: &mut [u8], color: [u8; 3], dark: f32, shape: Shape) {
    let n = sheet::N;
    let marks = marks(n, shape);
    let px = px.as_chunks_mut::<4>().0;
    for (i, m) in marks.iter().enumerate() {
        let p = &mut px[sheet::texel(i)];
        let k = match m {
            Scalp::Bare | Scalp::Shaved(0.0) | Scalp::Covered(0.0, _) => continue,
            Scalp::Shaved(g) | Scalp::Covered(g, _) => {
                // Fine dark dots that get closer, the skin between them shadowed: the
                // stubble. Under the locks it runs together.
                let Some(at) = sheet::from_head(i % n, i / n, n) else { continue };
                let (x, y) = ((at.x * n as f32) as u32, (at.y * n as f32) as u32);
                let deep = if let Scalp::Covered(_, d) = m { *d } else { 0.0 };
                // A few short strokes stand out, as an artist would flick them in.
                let (cx, cy) = (x / 9, y / 13);
                let r = |k: u32| hash(cx.wrapping_mul(7) + k, cy.wrapping_mul(3) + k * 5);
                let (sx, sy) = (cx * 9 + (r(1) * 6.0) as u32, cy * 13 + (r(2) * 6.0) as u32);
                let flick = r(3) < 0.4 && y >= sy && y < sy + 7 && x == sx + (y - sy) / 3;
                let grain = 0.92 + 0.1 * hash(x / 2, y / 2);
                let stubble = (g * dark * grain * if flick { 1.35 } else { 1.0 }).min(0.95);
                stubble + (0.9 - stubble) * deep
            }
        };
        (0..3).for_each(|c| p[c] = (p[c] as f32 + (color[c] as f32 - p[c] as f32) * k) as u8);
    }
}

/// For each of the skin's picture's pixels `n` wide, what scalp it is: worked out by where it is
/// on the body, so the edge is as sharp as the picture. The last shape's are kept.
fn marks(n: usize, shape: Shape) -> Arc<Vec<Scalp>> {
    type Marks = (usize, Shape, Arc<Vec<Scalp>>);
    static MARKS: Mutex<Option<Marks>> = Mutex::new(None);
    static AT: OnceLock<Vec<(usize, Vec3)>> = OnceLock::new();
    let mut last = MARKS.lock().unwrap();
    if let Some((m, s, marks)) = &*last
        && (*m, *s) == (n, shape)
    {
        return marks.clone();
    }
    // Where on the head each pixel is, for those that are.
    let at = AT.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = &body.indices[skin.start..skin.start + skin.len];
        let head: Vec<u32> = run.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| body.base[body.verts[*i as usize] as usize].y > 6.3)).flatten().copied().collect();
        let of = |k: usize| crate::paint::spread(sheet::head(), &head, &body.verts.iter().map(|v| body.base[*v as usize][k]).collect::<Vec<_>>(), n);
        let (x, y, z) = (of(0), of(1), of(2));
        (0..n * n).map(|i| (i, Vec3::new(x[i], y[i], z[i]))).filter(|p| p.1.y > 6.0).collect()
    });
    // How near the locks are: their surface, in metres.
    let (made, places) = (undercut(), places(shape));
    let mut locks = Under::default();
    locks.add(made.indices.as_chunks::<3>().0.iter().map(|t| (t.map(|i| places[made.verts[i as usize]] * 0.1), [Vec3::Y; 3])));
    let mut marks = vec![Scalp::Bare; n * n];
    let of: Vec<Vec<(usize, Scalp)>> = std::thread::scope(|s| {
        let parts: Vec<_> = at.chunks(at.len().div_ceil(8).max(1)).map(|part| {
            let locks = &locks;
            s.spawn(move || part.iter().map(|(i, p)| {
                // The nearest lock only matters where hair grows.
                let first = scalp(*p, 1.0, shape);
                (*i, if first == Scalp::Bare { first } else { scalp(*p, locks.nearest(*p * 0.1).map_or(1.0, |n| n.0), shape) })
            }).collect()) }).collect();
        parts.into_iter().map(|t| t.join().unwrap()).collect()
    });
    of.into_iter().flatten().for_each(|(i, m)| marks[i] = m);
    let marks = Arc::new(marks);
    *last = Some((n, shape, marks.clone()));
    marks
}

fn hash(x: u32, y: u32) -> f32 {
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
}

