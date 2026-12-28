//! Speaking: the teeth and the tongue, and the shapes a mouth has for each sound (`data/mouth.bin`
//! and its pictures, made by `examples/pack_mouth.rs`).
//!
//! The shapes are Meta's visemes, by the names lip-sync tools know, and ARKit's open jaw. They
//! were made on MakeHuman's own face. Here each is as large as this face's mouth and chin are
//! beside that one's, and it leaves the lids alone, which `Blink` closes.
//!
//! The file, zlib over: a JSON header (u32 length first), each place of the teeth and the tongue
//! (three of the body's positions, u16; their shares and an offset, f32), the vertices (place,
//! UV), the triangles (u16), and the shapes' rows: a position of the body (u16) and how far it
//! goes (3 i16, tenths of a millimetre).

use std::io::Read;
use std::sync::OnceLock;

use serde::Deserialize;
use wundur_render::glam::{Vec2, Vec3};
use wundur_render::gltf::Texture;

use crate::data::{Body, TARGET_UNIT, Target};
use crate::hairdo::smooth;

static MOUTH: &[u8] = include_bytes!("../data/mouth.bin");
static PICTURE: &[u8] = include_bytes!("../data/mouth.jpg");
static OPENNESS: &[u8] = include_bytes!("../data/mouth-open.jpg");

/// The slot the teeth and the tongue are in: not one a file or a person can change.
pub(crate) const SLOT: &str = "mouth";
/// The jaw open, for a mouth that only goes with how loud a voice is.
pub const OPEN: &str = "jawOpen";
/// p, b and m: the one sound with the lips together.
pub(crate) const PRESSED: &str = "viseme_PP";

/// How a sound looks, for people to choose from: a shape's name, and the sounds it is for.
pub const SOUNDS: [(&str, &str); 15] = [
    (OPEN, "jaw open"),
    ("viseme_PP", "p, b, m"),
    ("viseme_FF", "f, v"),
    ("viseme_TH", "th"),
    ("viseme_DD", "t, d"),
    ("viseme_kk", "k, g"),
    ("viseme_CH", "ch, j, sh"),
    ("viseme_SS", "s, z"),
    ("viseme_nn", "n, l"),
    ("viseme_RR", "r"),
    ("viseme_aa", "a as in car"),
    ("viseme_E", "e as in bed"),
    ("viseme_I", "i as in tip"),
    ("viseme_O", "o as in toe"),
    ("viseme_U", "u as in book"),
];

#[derive(Deserialize)]
struct Header {
    places: usize,
    verts: usize,
    indices: usize,
    rows: usize,
    scale: [(usize, usize, f32); 3],
    shapes: Vec<Span>,
}

#[derive(Deserialize)]
struct Span {
    name: String,
    start: usize,
    len: usize,
}

pub(crate) struct Mouth {
    /// As an [`Item`](crate::wear::Item)'s.
    pub scale: [(usize, usize, f32); 3],
    /// Three of the body's positions, their shares, and an offset.
    pub places: Vec<([usize; 3], Vec3, Vec3)>,
    pub verts: Vec<(usize, Vec2)>,
    pub indices: Vec<u32>,
    pub shapes: Vec<(String, Target)>,
}

impl Mouth {
    pub fn get() -> &'static Mouth {
        static READ: OnceLock<Mouth> = OnceLock::new();
        READ.get_or_init(Mouth::read)
    }

    fn read() -> Mouth {
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(MOUTH).read_to_end(&mut raw).expect("the packed mouth is whole");
        let len = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
        let h: Header = serde_json::from_slice(&raw[4..4 + len]).expect("the packed mouth's header");
        let mut rest = &raw[4 + len..];
        let mut two = || {
            let (a, b) = rest.split_at(2);
            rest = b;
            u16::from_le_bytes([a[0], a[1]])
        };
        let float = |two: &mut dyn FnMut() -> u16| {
            let low = two() as u32;
            f32::from_bits(low | (two() as u32) << 16)
        };
        let places = (0..h.places)
            .map(|_| {
                let on = [two(), two(), two()].map(usize::from);
                let f: [f32; 6] = std::array::from_fn(|_| float(&mut two));
                (on, Vec3::from_slice(&f), Vec3::from_slice(&f[3..]))
            })
            .collect();
        let verts = (0..h.verts).map(|_| (two() as usize, Vec2::new(float(&mut two), float(&mut two)))).collect();
        let indices = (0..h.indices).map(|_| two() as u32).collect();
        let rows: Target = (0..h.rows).map(|_| (two(), [two(), two(), two()].map(|v| v as i16))).collect();
        let shapes = h.shapes.into_iter().map(|s| (s.name, rows[s.start..s.start + s.len].to_vec())).collect();
        let mut m = Mouth { scale: h.scale, places, verts, indices, shapes };
        m.close_teeth();
        m
    }

    /// Make each tooth a little wider, so that the dark behind them doesn't show between two as a
    /// black speck.
    fn close_teeth(&mut self) {
        const WIDER: f32 = 0.1;
        let base = &Body::get().base;
        let scale = Vec3::from_array(std::array::from_fn(|k| (base[self.scale[k].0][k] - base[self.scale[k].1][k]).abs() / self.scale[k].2));
        let at: Vec<Vec3> = self.places.iter().map(|(on, k, off)| base[on[0]] * k.x + base[on[1]] * k.y + base[on[2]] * k.z + *off * scale).collect();
        // Which places hang together.
        let mut of: Vec<usize> = (0..at.len()).collect();
        fn top(of: &mut [usize], mut i: usize) -> usize {
            while of[i] != i {
                of[i] = of[of[i]];
                i = of[i];
            }
            i
        }
        for t in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| self.verts[i as usize].0);
            for x in [b, c] {
                let (x, a) = (top(&mut of, x), top(&mut of, a));
                of[x] = a;
            }
        }
        let mut pieces = std::collections::BTreeMap::<usize, Vec<usize>>::new();
        (0..at.len()).for_each(|i| pieces.entry(top(&mut of, i)).or_default().push(i));
        for piece in pieces.values() {
            let (lo, hi) = piece.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), i| (lo.min(at[*i]), hi.max(at[*i])));
            // Not the gums or the tongue.
            if (hi - lo).max_element() > 0.2 {
                continue;
            }
            // Along the row they stand in, which bends as half an ellipse does.
            let mid = (lo + hi) / 2.0;
            let along = Vec3::new((mid.z - 0.97) / 0.23, 0.0, -mid.x / 0.05).normalize_or(Vec3::X);
            piece.iter().for_each(|i| self.places[*i].2 += along * (at[*i] - mid).dot(along) * WIDER / scale);
        }
    }
}

/// How far a drawn outline is taken off each of the skin's vertices as it speaks (more than 1:
/// into the skin). `places`: the body's position each is at; `rest`: the way it faces.
/// All of it inside the mouth and in the fold under the nose, where a raised lip would bring it
/// out as a line; most of it where the lips face each other, or it would lie over the teeth. The
/// lips' own outline, seen from the side, stays.
pub(crate) fn unlined(body: &Body, places: &[usize], rest: &[Vec3]) -> Vec<f32> {
    static INSIDE: OnceLock<Vec<bool>> = OnceLock::new();
    let inside = INSIDE.get_or_init(|| {
        let skin = &body.parts[0];
        let near: Vec<[Vec3; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.base[body.verts[i as usize] as usize])).filter(|t| t[0].x.abs() < 0.9 && (6.0..7.2).contains(&t[0].y)).collect();
        // Something of the face lies before it.
        body.base.iter().map(|p| p.x.abs() < 0.6 && (6.2..6.8).contains(&p.y) && p.z > 0.3 && crate::blink::surface(&near, *p, Vec3::Z) > 0.05).collect()
    });
    // Between the lips, at their middle.
    const SEAM: f32 = 6.604;
    places.iter().zip(rest).map(|(v, n)| {
        let p = body.base[*v];
        if inside[*v] {
            return 1.3;
        }
        if p.z < 1.1 || p.x.abs() > 0.75 {
            return 0.0;
        }
        // The fold comes down beside the lip, and ends where the nose begins, which keeps its line.
        let low = 6.69 - 0.35 * (p.x.abs() - 0.1).max(0.0);
        let fold = 1.3 * smooth(low, low + 0.04, p.y) * smooth(6.87, 6.82, p.y) * smooth(0.72, 0.5, p.x.abs());
        let facing = if (6.5..6.67).contains(&p.y) { if p.y > SEAM { -n.y } else { n.y } } else { 0.0 };
        fold.max(0.65 * smooth(0.4, 0.75, facing))
    }).collect()
}

/// The body's positions at the corners of the mouth, under the nose, and at the chin's tip.
fn marks(body: &Body) -> [usize; 4] {
    static AT: OnceLock<[usize; 4]> = OnceLock::new();
    *AT.get_or_init(|| {
        let skin = &body.parts[0];
        let near = |p: Vec3| body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).min_by(|a, b| body.base[*a].distance_squared(p).total_cmp(&body.base[*b].distance_squared(p))).unwrap();
        [Vec3::new(0.267, 6.609, 1.415), Vec3::new(-0.267, 6.609, 1.415), Vec3::new(0.0, 6.92, 1.52), Vec3::new(0.0, 6.2, 1.4)].map(near)
    })
}

/// How large this face's mouth and chin are beside the face the shapes were made on: across, and
/// up and down. `pos`: its positions in metres.
pub(crate) fn size(body: &Body, pos: &[Vec3]) -> Vec3 {
    let at = marks(body);
    let of = |p: &[Vec3]| (p[at[0]].distance(p[at[1]]), p[at[2]].distance(p[at[3]]));
    let (now, was) = (of(pos), of(&body.base));
    let up = (now.1 / was.1).clamp(0.05, 0.18);
    Vec3::new((now.0 / was.0).clamp(0.05, 0.18), up, up)
}

/// How far each of the body's positions goes in each shape, in metres, for the face at `pos`.
pub(crate) fn moves(body: &Body, pos: &[Vec3]) -> Vec<(&'static str, Vec<Vec3>)> {
    let size = size(body, pos);
    SOUNDS
        .iter()
        .map(|(name, _)| {
            let rows = &Mouth::get().shapes.iter().find(|s| s.0 == *name).expect("every sound has its shape").1;
            let mut by = vec![Vec3::ZERO; body.base.len()];
            for (v, d) in rows {
                // The cheeks go along, the lids don't.
                let left = 1.0 - smooth(6.95, 7.2, body.base[*v as usize].y);
                by[*v as usize] = Vec3::from_array(d.map(f32::from)) * TARGET_UNIT * size * left;
            }
            (*name, by)
        })
        .collect()
}

/// The teeth's and the tongue's picture.
pub(crate) fn picture() -> Texture {
    Texture::new(image::load_from_memory(PICTURE).expect("the mouth's picture").into_rgba8())
}

/// How much light reaches each part of them (red), and how rough it is (green): less wet further
/// in, where nothing would shade what shines.
pub(crate) fn touch() -> Texture {
    let open = image::load_from_memory(OPENNESS).expect("the mouth's shade").into_luma8();
    let (w, h) = open.dimensions();
    Texture::new(image::RgbaImage::from_fn(w, h, |x, y| {
        let o = open.get_pixel(x, y)[0];
        image::Rgba([o, 255 - o / 2, 0, 255])
    }))
}

/// Whether the lips are a little apart as this face rests, so that teeth would show between them
/// as a line. `pos`: its positions in metres.
pub(crate) fn parted(body: &Body, pos: &[Vec3]) -> bool {
    static NEAR: OnceLock<Vec<[usize; 3]>> = OnceLock::new();
    let near = NEAR.get_or_init(|| {
        let skin = &body.parts[0];
        body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().any(|v| {
            let p = body.base[*v];
            p.x.abs() < 0.45 && (6.1..7.0).contains(&p.y) && p.z > 1.0
        })).collect()
    });
    let tris: Vec<[Vec3; 3]> = near.iter().map(|t| t.map(|v| pos[v])).collect();
    let [a, b, ..] = marks(body).map(|v| pos[v]);
    // Looked at from where the teeth are, a centimetre behind the lips.
    let mid = pos[493];
    // The distances are a person's: a head much larger has them larger.
    let large = (size(body, pos).x * 8.0).max(1.0);
    (-4..=4).any(|k| {
        let x = mid.x + (a.x - b.x) * 0.5 * 0.2 * k as f32;
        let c = Vec3::new(x, mid.y, mid.z - 0.009 * large - 0.10 * (k as f32 / 4.0).powi(2) * (a.x - b.x));
        [-0.003, 0.0, 0.003].iter().any(|y| crate::blink::gap(&tris, c + Vec3::Y * *y * large, x, 0.03 * large).is_some())
    })
}

/// How far a place of the teeth and the tongue is moved up as they speak, and as they rest on a
/// face whose lips are [`parted`]: out of sight (decimetres). The upper teeth end at the very edge
/// of the lip, so they come a little lower.
fn lifted(on: [usize; 3]) -> (f32, f32) {
    // The body's positions the upper teeth are fitted to come last.
    if on[0] >= 15060 { (-0.015, 0.1) } else { (0.0, -0.1) }
}

/// Lay the teeth and the tongue out of sight. `unit`: how long a decimetre of the face the shapes
/// were made on is on this one, in metres.
pub(crate) fn tuck(at: &mut [Vec3], unit: f32) {
    let m = Mouth::get();
    at.iter_mut().zip(&m.verts).for_each(|(p, v)| p.y += lifted(m.places[v.0].0).1 * unit);
}

/// How far each vertex of the teeth and the tongue goes when the body's positions go `by`.
/// `tucked`: whether they rest as [`tuck`] lays them, which they go on doing while lips are
/// `pressed` together.
pub(crate) fn within(by: &[Vec3], unit: f32, tucked: bool, pressed: bool) -> Vec<Vec3> {
    let m = Mouth::get();
    let at: Vec<Vec3> = (m.places.iter())
        .map(|(on, k, _)| {
            let (now, rest) = lifted(*on);
            by[on[0]] * k.x + by[on[1]] * k.y + by[on[2]] * k.z + Vec3::Y * if tucked { if pressed { 0.0 } else { now - rest } } else { now } * unit
        })
        .collect();
    m.verts.iter().map(|v| at[v.0]).collect()
}

/// Whether each of the skin's vertices is one of the lips or in the mouth, which must stay whole
/// to open and shut. `places`: the body's position each is at.
pub(crate) fn lips(body: &Body, places: &[usize]) -> Vec<bool> {
    places.iter().map(|v| {
        let p = body.base[*v];
        p.x.abs() < 0.33 && (6.42..6.78).contains(&p.y) && p.z > 1.1
    }).collect()
}

/// A face speaking a made-up sentence, `t` seconds in: how far it has each shape on. It goes
/// round every [`SENTENCE`] seconds.
pub fn speaking(t: f32) -> Vec<(&'static str, f32)> {
    // "Hello. How are you? Let me show you this place before the evening."
    let t = t.rem_euclid(SENTENCE);
    let mut at = 0.12;
    let mut out: Vec<(&'static str, f32)> = vec![];
    for (sound, long, much) in SAID {
        // Each comes on while the one before goes off, as mouths do.
        let (from, to) = (at - 0.05, at + long + 0.05);
        let k = smooth(from, from + 0.1, t) * (1.0 - smooth(to - 0.1, to, t)) * much;
        if k > 0.0 && !sound.is_empty() {
            let name = SOUNDS.iter().find(|s| s.0 == *sound).expect("a sound there is").0;
            match out.iter_mut().find(|x| x.0 == name) {
                Some(x) => x.1 = x.1.max(k),
                None => out.push((name, k)),
            }
        }
        at += long;
    }
    out
}

/// How long [`speaking`]'s sentence is, with the pause after it (seconds).
pub const SENTENCE: f32 = 5.4;

#[rustfmt::skip]
const SAID: &[(&str, f32, f32)] = &[
    ("viseme_E", 0.12, 0.7), ("viseme_nn", 0.08, 0.8), ("viseme_O", 0.22, 0.9), ("", 0.3, 0.0),
    ("viseme_aa", 0.14, 0.8), ("viseme_U", 0.09, 0.9), ("viseme_aa", 0.13, 0.7), ("viseme_RR", 0.08, 0.8), ("viseme_I", 0.07, 0.6), ("viseme_U", 0.2, 1.0), ("", 0.35, 0.0),
    ("viseme_nn", 0.08, 0.9), ("viseme_E", 0.1, 0.8), ("viseme_DD", 0.06, 0.8), ("viseme_PP", 0.09, 1.0), ("viseme_I", 0.12, 0.8),
    ("viseme_CH", 0.12, 1.0), ("viseme_O", 0.17, 1.0), ("viseme_I", 0.06, 0.6), ("viseme_U", 0.1, 0.9),
    ("viseme_TH", 0.09, 1.0), ("viseme_I", 0.09, 0.7), ("viseme_SS", 0.1, 0.9),
    ("viseme_PP", 0.08, 1.0), ("viseme_nn", 0.07, 0.8), ("viseme_E", 0.16, 0.9), ("viseme_SS", 0.12, 0.9), ("", 0.1, 0.0),
    ("viseme_PP", 0.08, 1.0), ("viseme_I", 0.08, 0.7), ("viseme_FF", 0.11, 1.0), ("viseme_O", 0.14, 0.9), ("viseme_RR", 0.09, 0.8),
    ("viseme_TH", 0.08, 1.0), ("viseme_I", 0.2, 0.9), ("viseme_FF", 0.09, 1.0), ("viseme_nn", 0.09, 0.8), ("viseme_I", 0.09, 0.7), ("viseme_kk", 0.12, 0.8),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings};

    fn faces() -> [Settings; 14] {
        let d = Settings::default();
        [
            d,
            d.with("mouth_width", 1.0).with("upper_lip", 1.0).with("lower_lip", 1.0),
            d.with("mouth_width", -1.0).with("upper_lip", -1.0).with("lower_lip", -1.0),
            d.with("mouth_forward", 1.0).with("mouth_corners", 1.0).with("asian", 1.0),
            d.with("weight", 0.9).with("age", 60.0).with("mouth_height", 1.0),
            d.with("stylized", 1.0),
            d.with("toon_eyes", 1.0).with("toon_jaw", 1.0).with("toon_nose", 1.0).with("masculine", 1.0),
            d.with("toon_eyes", -1.0).with("toon_jaw", -1.0).with("toon_nose", -1.0),
            d.with("masculine", 1.0),
            d.with("masculine", 1.0).with("african", 1.0).with("weight", 0.9).with("jaw_width", 1.0),
            crate::kinds::tests::cartoon("film", d),
            crate::kinds::tests::cartoon("film", d.with("masculine", 1.0).with("jaw_taper", 0.7).with("chin_point", 0.6)),
            crate::kinds::tests::cartoon("saturday", d.with("african", 1.0)),
            crate::kinds::tests::cartoon("saturday", d.with("masculine", 1.0).with("jaw_taper", 0.7)),
        ]
    }

    /// How many triangles of the teeth and the tongue are seen past the skin, from the front, the
    /// sides, above and below.
    fn seen(h: &Human, on: Option<&str>) -> usize {
        let prims = &h.model.meshes[0].prims;
        let tris = |i: usize| -> Vec<[Vec3; 3]> {
            let p = &prims[i];
            let by = on.map(|n| &p.shapes.iter().find(|s| s.name == n).unwrap().positions);
            p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|v| p.positions[v as usize] + by.map_or(Vec3::ZERO, |b| b[v as usize]))).collect()
        };
        let inside = tris(1 + h.slots().position(|s| s == SLOT).unwrap());
        let c = inside.iter().map(|t| t[0]).sum::<Vec3>() / inside.len() as f32;
        let skin: Vec<_> = tris(0).into_iter().filter(|t| t[0].distance(c) < 0.1 * (size(Body::get(), &h.bare).x * 8.0).max(1.0)).collect();
        [(0.0f32, 0.0f32), (35.0, 0.0), (-35.0, 0.0), (0.0, 15.0), (0.0, -15.0)].iter().map(|(yaw, pitch)| {
            let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
            let way = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            inside.iter().filter(|t| crate::blink::surface(&skin, (t[0] + t[1] + t[2]) / 3.0, way) == 0.0).count()
        }).sum()
    }

    /// Each tooth reaches the next: seen from outside, along the row, none ends before another begins.
    #[test]
    fn teeth_meet() {
        let mut h = Human::new(Settings::default());
        h.learn_speech();
        let p = &h.model.meshes[0].prims[1 + h.slots().position(|s| s == SLOT).unwrap()];
        // The two in the middle, above: those that come to the middle from either side.
        let m = Mouth::get();
        let front: Vec<Vec3> = p.positions.iter().zip(&m.verts).filter(|(_, v)| m.places[v.0].0[0] >= 15060).map(|x| *x.0).collect();
        let far = front.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let near: Vec<f32> = front.iter().filter(|p| p.z > far - 0.004).map(|p| p.x).collect();
        let (left, right) = (near.iter().copied().filter(|x| *x > -0.002).fold(f32::MAX, f32::min), near.iter().copied().filter(|x| *x < 0.002).fold(f32::MIN, f32::max));
        assert!(!near.is_empty() && left <= right, "{left} {right}");
    }

    /// As it speaks, a drawn face's outline leaves the mouth and the fold under the nose, and
    /// stays round the nose and the chin.
    #[test]
    fn the_outline_leaves_the_mouth_as_it_speaks() {
        let mut h = Human::new(Settings::default().with("outline", 1.0));
        h.learn_speech();
        let (body, places, things) = (Body::get(), h.skin_places(), h.things());
        let prims = &h.model.meshes[0].prims;
        let shape = |i: usize| &prims[i].shapes.iter().find(|s| s.name == "viseme_FF").unwrap().positions;
        // How far the line is off the skin, at rest and speaking.
        let off = |k: usize| { let rest = prims[things].positions[k] - prims[0].positions[k]; (rest.length(), (rest + shape(things)[k] - shape(0)[k]).dot(rest.normalize_or_zero())) };
        let at = |p: Vec3| (0..places.len()).min_by(|a, b| body.base[places[*a]].distance_squared(p).total_cmp(&body.base[places[*b]].distance_squared(p))).unwrap();
        for (p, stays) in [(Vec3::new(0.0, 6.79, 1.56), false), (Vec3::new(0.0, 6.70, 1.508), false), (Vec3::new(0.0, 6.94, 1.68), true), (Vec3::new(0.0, 6.27, 1.483), true)] {
            let (rest, now) = off(at(p));
            assert!(rest > 0.003 && if stays { (now - rest).abs() < 1e-4 } else { now < 0.0 }, "{p} {rest} {now}");
        }
    }

    /// Whatever the sliders say, next to nothing of the teeth shows at rest, the jaw opens the lips on them, and p, b
    /// and m shut them.
    #[test]
    fn lips_open_and_shut_on_every_face() {
        for (i, s) in faces().into_iter().enumerate() {
            let mut h = Human::new(s);
            h.learn_speech();
            let (rest, shut, open, a) = (seen(&h, None), seen(&h, Some("viseme_PP")), seen(&h, Some(OPEN)), seen(&h, Some("viseme_aa")));
            assert!(rest <= 50 && shut <= 20 && open > 2000 && a > 1000, "{i}: {rest} {shut} {open} {a}");
        }
    }

    /// Every sound moves the skin and what is in the mouth, and leaves what a blink moves alone.
    #[test]
    fn every_sound_has_its_shape_and_the_lids_stay() {
        let mut h = Human::new(Settings::default());
        h.learn_blink();
        h.learn_speech();
        let prims = &h.model.meshes[0].prims;
        let blink = &prims[0].shapes[0];
        assert!(blink.name == crate::BLINK && prims[0].shapes.len() == SOUNDS.len() + 1);
        let teeth = &prims[1 + h.slots().position(|s| s == SLOT).unwrap()];
        for (k, (name, _)) in SOUNDS.iter().enumerate() {
            let (skin, inside) = (&prims[0].shapes[k + 1], &teeth.shapes[k]);
            assert!(skin.name == *name && inside.name == *name);
            let most = skin.positions.iter().map(|d| d.length()).fold(0.0, f32::max);
            assert!((0.001..0.05).contains(&most), "{name}: {most}");
            let lids = blink.positions.iter().zip(&skin.positions).filter(|x| x.0.length() > 0.0015).map(|x| x.1.length()).fold(0.0, f32::max);
            assert!(lids < 2e-4, "{name}: {lids}");
            assert!(inside.positions.len() == teeth.positions.len() && inside.positions.iter().all(|d| d.length() < 0.05), "{name}");
        }
    }

    /// Speaking in the tab is no part of the character, and stops as it began.
    #[test]
    fn speaking_changes_no_setting() {
        let mut h = Human::new(Settings::default());
        let (settings, quiet) = (*h.settings(), h.pose(None));
        h.say(&[(OPEN, 1.0)]);
        let open = h.pose(None);
        assert!(*h.settings() == settings && open.pos != quiet.pos);
        h.shut_eyes(1.0);
        h.say(&[]);
        h.shut_eyes(0.0);
        assert!(h.pose(None).pos == quiet.pos);
        // For another face it is worked out again.
        let first = h.model.meshes[0].prims[0].shapes.last().unwrap().positions.clone();
        h.set(settings.with("mouth_width", 1.0));
        h.say(&[(OPEN, 1.0)]);
        assert!(h.model.meshes[0].prims[0].shapes.last().unwrap().positions != first);
    }

    /// The made-up sentence starts and ends at rest, never jumps, and never has much more than one
    /// whole shape on.
    #[test]
    fn the_sentence_flows() {
        assert!(speaking(0.0).is_empty() && speaking(SENTENCE - 0.01).is_empty());
        let on = |t: f32| SOUNDS.map(|s| speaking(t).iter().find(|x| x.0 == s.0).map_or(0.0, |x| x.1));
        let mut last = on(0.0);
        let mut said = [false; 15];
        for i in 1..(SENTENCE * 100.0) as usize {
            let now = on(i as f32 / 100.0);
            assert!(now.iter().sum::<f32>() < 1.6, "{i}: {now:?}");
            assert!(now.iter().zip(last).all(|(a, b)| (a - b).abs() < 0.25), "{i}");
            now.iter().zip(&mut said).for_each(|(k, s)| *s |= *k > 0.5);
            last = now;
        }
        assert!(said.iter().filter(|s| **s).count() >= 10);
    }
}
