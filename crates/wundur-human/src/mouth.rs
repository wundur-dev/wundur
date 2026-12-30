//! The mouth: the teeth, the gums and the tongue behind the lips, and the shapes it has for each
//! sound. All of it is of [`crate::face`]'s; here is how they lie in this face's mouth, how they are
//! painted, and what a sentence looks like.
//!
//! The sounds' shapes are Meta's visemes, by the names lip-sync tools know, each made of the face's
//! others, and ARKit's open jaw.

use std::sync::OnceLock;

use wundur_render::glam::{Mat3, Vec2, Vec3, Vec4};
use wundur_render::gltf::{Prim, Shape, Texture};

use crate::data::Body;
use crate::face::{Face, Still};
use crate::hairdo::smooth;
use crate::moods::{Faces, Part};

static PICTURE: &[u8] = include_bytes!("../data/mouth.jpg");
static OPENNESS: &[u8] = include_bytes!("../data/mouth-open.jpg");

/// The slot the teeth and the tongue are in: not one a file or a person can change.
pub(crate) const SLOT: &str = "mouth";
/// The jaw open, for a mouth that only goes with how loud a voice is.
pub const OPEN: &str = "jawOpen";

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

/// What the sounds' shapes are made of. A mouth that speaks shows little but the edges of its upper
/// teeth: the lower lip stays up before the lower ones however far the jaw goes.
#[rustfmt::skip]
pub(crate) const VISEMES: [(&str, &[(&str, f32)]); 14] = [
    ("viseme_PP", &[("mouthPressLeft", 0.45), ("mouthPressRight", 0.45), ("mouthRollLower", 0.22), ("mouthRollUpper", 0.22)]),
    ("viseme_FF", &[("mouthRollLower", 0.55), ("mouthUpperUpLeft", 0.22), ("mouthUpperUpRight", 0.22), ("jawOpen", 0.05)]),
    ("viseme_TH", &[("jawOpen", 0.15), ("tongueOut", 0.35), ("mouthUpperUpLeft", 0.1), ("mouthUpperUpRight", 0.1), ("mouthLowerDownLeft", 0.08), ("mouthLowerDownRight", 0.08)]),
    ("viseme_DD", &[("jawOpen", 0.12), ("tongue_up", 0.25), ("mouthUpperUpLeft", 0.12), ("mouthUpperUpRight", 0.12), ("mouthRollLower", 0.12)]),
    ("viseme_kk", &[("jawOpen", 0.17), ("mouthUpperUpLeft", 0.12), ("mouthUpperUpRight", 0.12), ("mouthRollLower", 0.18)]),
    ("viseme_CH", &[("jawOpen", 0.06), ("mouthPucker", 0.65), ("mouthFunnel", 0.22), ("mouthRollLower", 0.1)]),
    ("viseme_SS", &[("jawOpen", 0.03), ("mouthStretchLeft", 0.28), ("mouthStretchRight", 0.28), ("mouthSmileLeft", 0.2), ("mouthSmileRight", 0.2), ("mouthUpperUpLeft", 0.2), ("mouthUpperUpRight", 0.2), ("mouthLowerDownLeft", 0.12), ("mouthLowerDownRight", 0.12)]),
    ("viseme_nn", &[("jawOpen", 0.1), ("tongue_up", 0.3), ("mouthUpperUpLeft", 0.1), ("mouthUpperUpRight", 0.1), ("mouthRollLower", 0.1)]),
    ("viseme_RR", &[("jawOpen", 0.12), ("mouthPucker", 0.5), ("mouthUpperUpLeft", 0.08), ("mouthUpperUpRight", 0.08), ("mouthRollLower", 0.2)]),
    ("viseme_aa", &[("jawOpen", 0.5), ("mouthRollLower", 0.5), ("mouthShrugLower", 0.12), ("mouthUpperUpLeft", 0.1), ("mouthUpperUpRight", 0.1), ("mouthStretchLeft", 0.08), ("mouthStretchRight", 0.08)]),
    ("viseme_E", &[("jawOpen", 0.27), ("mouthStretchLeft", 0.25), ("mouthStretchRight", 0.25), ("mouthSmileLeft", 0.18), ("mouthSmileRight", 0.18), ("mouthUpperUpLeft", 0.12), ("mouthUpperUpRight", 0.12), ("mouthRollLower", 0.3)]),
    ("viseme_I", &[("jawOpen", 0.13), ("mouthSmileLeft", 0.3), ("mouthSmileRight", 0.3), ("mouthStretchLeft", 0.17), ("mouthStretchRight", 0.17), ("mouthUpperUpLeft", 0.1), ("mouthUpperUpRight", 0.1), ("mouthRollLower", 0.14)]),
    ("viseme_O", &[("jawOpen", 0.4), ("mouthPucker", 1.0), ("mouthRollLower", 0.45), ("mouthShrugLower", 0.3)]),
    ("viseme_U", &[("jawOpen", 0.16), ("mouthPucker", 1.0), ("mouthShrugLower", 0.12)]),
];

/// Which places are inside the mouth: those joined to its back that something of the face lies before.
pub(crate) fn inside() -> &'static [bool] {
    static INSIDE: OnceLock<Vec<bool>> = OnceLock::new();
    INSIDE.get_or_init(|| {
        let (body, face) = (Body::get(), Face::get());
        let skin = &body.parts[0];
        let near: Vec<[Vec3; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.base[body.verts[i as usize] as usize])).filter(|t| t[0].x.abs() < 0.9 && (6.0..7.2).contains(&t[0].y)).collect();
        let hid: Vec<bool> = face.base.iter().map(|p| p.x.abs() < 0.6 && (6.2..7.0).contains(&p.y) && p.z > 0.3 && crate::blink::surface(&near, *p, Vec3::Z) > 0.05).collect();
        let mut inside: Vec<bool> = hid.iter().zip(&face.base).map(|(h, p)| *h && p.z < 1.0 && (6.5..6.7).contains(&p.y)).collect();
        let tris: Vec<[usize; 3]> = face.tris.iter().map(|t| t.map(|i| face.at[i as usize])).filter(|t| t.iter().any(|v| hid[*v])).collect();
        loop {
            let more: Vec<usize> = tris.iter().filter(|t| t.iter().any(|v| inside[*v])).flatten().copied().filter(|v| hid[*v] && !inside[*v]).collect();
            if more.is_empty() {
                break inside;
            }
            more.into_iter().for_each(|v| inside[v] = true);
        }
    })
}

/// How far a drawn outline is taken off each of the skin's vertices as it speaks (more than 1:
/// into the skin). `places`: the body's position each is at; `rest`: the way it faces.
/// All of it in the fold under the nose, where a raised lip would bring it out as a line; most of it
/// where the lips face each other, or it would lie over the teeth. The lips' own outline, seen from
/// the side, stays.
pub(crate) fn unlined(places: &[usize], rest: &[Vec3]) -> Vec<f32> {
    // Between the lips, at their middle.
    const SEAM: f32 = 6.604;
    places.iter().zip(rest).map(|(v, n)| {
        let p = Face::get().base[*v];
        if p.z < 1.1 || p.x.abs() > 0.75 {
            return 0.0;
        }
        // The fold comes down beside the lip, and ends where the nose begins, which keeps its line.
        let low = 6.69 - 0.35 * (p.x.abs() - 0.1).max(0.0);
        let fold = 1.3 * smooth(low, low + 0.04, p.y) * smooth(6.87, 6.82, p.y) * smooth(0.72, 0.5, p.x.abs());
        let facing = if (6.5..6.67).contains(&p.y) { if p.y > SEAM { -n.y } else { n.y } } else { 0.0 };
        fold.max(1.3 * smooth(0.4, 0.75, facing))
    }).collect()
}

/// How wide a drawn outline is at each of the skin's vertices, as a share of its width elsewhere: a
/// line inside the face, where a fold turns away as the mouth moves, is a thin one, and the inside of
/// the mouth has none, nor the lids, where it would lie over the eyes. `places`: the place each is at.
pub(crate) fn line(places: &[usize]) -> Vec<f32> {
    const THIN: f32 = 0.3;
    let (base, inside) = (&Face::get().base, inside());
    places.iter().map(|v| {
        let p = base[*v];
        if inside[*v] {
            return 0.0;
        }
        if p.z < 0.9 {
            return 1.0;
        }
        // From under the nose to the fold over the chin, and beside the nose's wings; the wings, the
        // nose and the chin keep theirs.
        let round = |mid: Vec2, wide: Vec2| smooth(1.12, 0.88, ((Vec2::new(p.x.abs(), p.y) - mid) / wide).length());
        let beside = round(Vec2::new(0.33, 6.86), Vec2::new(0.13, 0.2));
        let lids = smooth(1.75, 0.95, ((Vec2::new(p.x.abs(), p.y) - Vec2::new(0.315, 7.285)) / Vec2::new(0.2, 0.1)).length());
        (1.0 - (1.0 - THIN) * round(Vec2::new(0.0, 6.6), Vec2::new(0.52, 0.24)).max(beside)) * (1.0 - lids)
    }).collect()
}

/// How far behind its place a drawn outline lies at each of the skin's vertices, as it is seen (metres):
/// on the neck and the face it is where one thing is before another, not in a shallow fold, which
/// would be a row of dashes as the head turns. The nose's wings, the lips and the ears keep all their
/// lines. `places`: the place each is at.
pub(crate) fn behind(places: &[usize]) -> Vec<f32> {
    const FAR: f32 = 0.009;
    let base = &Face::get().base;
    places.iter().map(|v| {
        let p = base[*v];
        let near = |mid: Vec3, wide: Vec3| smooth(1.35, 0.9, ((Vec3::new(p.x.abs(), p.y, p.z) - mid) / wide).length());
        let kept = near(Vec3::new(0.15, 6.84, 1.42), Vec3::new(0.11, 0.15, 0.2)).max(near(Vec3::new(0.0, 6.6, 1.5), Vec3::new(0.34, 0.17, 0.3))).max(smooth(0.62, 0.7, p.x.abs()) * smooth(6.5, 6.7, p.y));
        FAR * smooth(4.6, 5.2, p.y) * smooth(1.6, 1.2, p.x.abs()) * (1.0 - kept)
    }).collect()
}

/// How far a drawn outline goes into the skin where that folds, at the root of the nose and under its
/// left eye and its right, for each of the skin's vertices: a lowered brow and a raised cheek would
/// bring it out as a line across the face. `places`: the place each is at.
pub(crate) fn folded(places: &[usize]) -> Vec<[f32; 3]> {
    let base = &Face::get().base;
    places.iter().map(|v| {
        let p = base[*v];
        let round = |mid: Vec2, wide: Vec2| f32::from(p.z > 0.9) * smooth(1.4, 0.5, ((p.truncate() - mid) / wide).length());
        let under = round(Vec2::new(0.35 * p.x.signum(), 7.13), Vec2::new(0.21, 0.13));
        [round(Vec2::new(0.0, 7.26), Vec2::new(0.17, 0.15)), under * f32::from(p.x > 0.0), under * f32::from(p.x < 0.0)]
    }).collect()
}

/// How far a movement folds each of those. `parts`: what it is made of, if it is a ready face.
pub(crate) fn folds(name: &str, parts: Option<&[Part]>) -> [f32; 3] {
    if let Some(parts) = parts {
        return parts.iter().fold([0.0; 3], |all, (p, k)| { let f = folds(p, None); std::array::from_fn(|i| (all[i] + f[i] * k).min(0.9)) });
    }
    let (left, right) = (f32::from(!name.ends_with("Right")), f32::from(!name.ends_with("Left")));
    let of = |nose: f32, eye: f32| [nose, eye * left, eye * right];
    match name.trim_end_matches("Left").trim_end_matches("Right") {
        "browDown" => of(0.7, 0.0),
        "noseSneer" => of(0.7, 0.5),
        "cheekSquint" => of(0.0, 0.9),
        "eyeSquint" | "mouthSmile" | "grin" | "laugh" => of(0.0, 0.5),
        _ => [0.0; 3],
    }
}

/// How far a movement brings out the fold under the nose though the lips stay together, as one that
/// parts them does ([`parted`]).
pub(crate) fn raises(name: &str, parts: Option<&[Part]>) -> f32 {
    if let Some(parts) = parts {
        return parts.iter().map(|(p, k)| raises(p, None) * k).sum::<f32>().min(1.0);
    }
    match name.trim_end_matches("Left").trim_end_matches("Right") {
        "grin" | "laugh" => 1.0,
        "mouthSmile" | "mouthShrugUpper" | "mouthPucker" => 0.5,
        "noseSneer" | "mouthDimple" => 0.3,
        _ => 0.0,
    }
}

/// How far a movement parts the lips, 1 for as far as a mouth opens to speak. `by`: how far each
/// place goes in it.
pub(crate) fn parted(body: &Body, pos: &[Vec3], by: &[Vec3]) -> f32 {
    const WHOLE: f32 = 0.18;
    ((by[MEET[0]].y - by[MEET[1]].y) / (WHOLE * size(body, pos).y)).clamp(0.0, 1.0)
}

/// The body's positions at the corners of the mouth, under the nose, and at the chin's tip.
pub(crate) fn marks(body: &Body) -> [usize; 4] {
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

/// The teeth's, the gums' and the tongue's picture. It gets darker further in, as whatever draws it
/// may light the inside of a mouth as it does a face.
pub(crate) fn picture(teeth: &Teeth) -> Texture {
    static READ: OnceLock<image::RgbaImage> = OnceLock::new();
    let mut img = READ.get_or_init(|| image::load_from_memory(PICTURE).expect("the mouth's picture").into_rgba8()).clone();
    if teeth.drawn() != [0.0; 5] {
        let open = openness();
        let (laid, gold) = (laid(img.width() as usize, img.height() as usize), teeth.golden());
        for ((p, (what, tooth)), o) in img.pixels_mut().zip(laid).zip(open.pixels()).filter(|x| *x.0.1 != (0, 0) && x.0.1.0 != TONGUE) {
            let shade = o[0] as f32 / 255.0;
            // The gum over a tooth is painted on it.
            let bare = if *what == TOOTH { smooth(1.5, 1.25, p[0] as f32 / (p[1] as f32).max(1.0)) } else { 0.0 };
            let mut c = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
            c = c.lerp(Vec3::new(238.0, 231.0, 219.0) * shade, teeth.plain * bare);
            c *= Vec3::ONE.lerp(Vec3::new(1.0, 0.93, 0.7), teeth.yellow * bare);
            c *= Vec3::ONE.lerp(Vec3::new(0.62, 0.58, 0.6), teeth.gums * (1.0 - bare));
            if *what == TOOTH && gold[usize::from(*tooth) - 1] {
                c = c.lerp(Vec3::new(1.12, 0.8, 0.36) * c.element_sum() / 3.0, bare);
            }
            (0..3).for_each(|i| p[i] = c[i].clamp(0.0, 255.0) as u8);
        }
    }
    Texture::new(img)
}

/// How open to the light each texel of that is.
fn openness() -> &'static image::GrayImage {
    static READ: OnceLock<image::GrayImage> = OnceLock::new();
    READ.get_or_init(|| image::load_from_memory(OPENNESS).expect("the mouth's shade").into_luma8())
}

const TOOTH: u8 = 1;
const GUM: u8 = 2;
const TONGUE: u8 = 3;

/// What lies at each texel of the picture, and a little past its edge: and of which tooth it is, from 1.
fn laid(w: usize, h: usize) -> &'static [(u8, u8)] {
    const PAST: f32 = 5.0;
    static LAID: OnceLock<Vec<(u8, u8)>> = OnceLock::new();
    LAID.get_or_init(|| {
        let inside = &Face::get().inside;
        let mut out = vec![(0, 0); w * h];
        let mut near = vec![f32::MAX; w * h];
        for t in &inside.tris {
            let p = t.map(|i| inside.verts[i as usize].1 * Vec2::new(w as f32, h as f32));
            let v = inside.verts[t[0] as usize].0;
            let what = (if inside.what[v] & 3 == 3 { TONGUE } else if inside.what[v] & 4 > 0 { TOOTH } else { GUM }, inside.tooth[v]);
            let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let (lo, hi) = (p[0].min(p[1]).min(p[2]) - PAST, p[0].max(p[1]).max(p[2]) + PAST);
            for y in lo.y.max(0.0) as usize..=(hi.y.max(0.0) as usize).min(h - 1) {
                for x in lo.x.max(0.0) as usize..=(hi.x.max(0.0) as usize).min(w - 1) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    // How far past its edges it is, in texels.
                    let past = (0..3).map(|k| { let (a, b) = (p[k], p[(k + 1) % 3]); -(b - a).perp_dot(q - a) * area.signum() / (b - a).length().max(1e-6) }).fold(0.0f32, f32::max);
                    if past < PAST && past < near[y * w + x] {
                        (near[y * w + x], out[y * w + x]) = (past, what);
                    }
                }
            }
        }
        out
    })
}

/// How much light reaches each part of them (red), and how rough it is (green): less wet further
/// in, where nothing would shade what shines. Deep in the mouth it is as metal (blue), which shines
/// in no other colour than its own: there, next to none. So is gold.
pub(crate) fn touch(teeth: &Teeth) -> Texture {
    let open = openness();
    let (w, h) = open.dimensions();
    let (laid, gold) = (laid(w as usize, h as usize), teeth.golden());
    Texture::new(image::RgbaImage::from_fn(w, h, |x, y| {
        let o = open.get_pixel(x, y)[0] as f32 / 255.0;
        let (what, tooth) = laid[(y * w + x) as usize];
        let metal = what == TOOTH && gold[usize::from(tooth) - 1];
        let smoothest = match what { TOOTH => 0.3, GUM => 0.4, _ => 0.6 };
        image::Rgba([(o * 255.0) as u8, ((1.0 - (1.0 - smoothest) * smooth(0.3, 0.85, o)) * 255.0) as u8, (smooth(0.4, 0.08, o).max(if metal { 0.85 } else { 0.0 }) * 255.0) as u8, 255])
    }))
}

/// How a person's teeth are.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Teeth {
    /// How large they are beside a grown person's (-1 to 1).
    pub size: f32,
    /// How much more (1) or less (-1) of the upper and the lower ones shows.
    pub shows: [f32; 2],
    /// How far they are one clean band, as they are drawn, and not one by one.
    pub plain: f32,
    pub yellow: f32,
    /// How wide a gap there is between the two in the middle, and how far they all stand apart.
    pub gap: f32,
    pub apart: f32,
    /// How far each stands its own way.
    pub crooked: f32,
    /// The eye teeth, from blunt (-1) to long and sharp (1).
    pub eye: f32,
    pub worn: f32,
    /// How many are missing, and how many are of gold (0 to 1).
    pub missing: f32,
    pub gold: f32,
    /// The upper row before the lower (1), or behind it (-1).
    pub bite: f32,
    /// How brown the gums are.
    pub gums: f32,
    /// Which of them are crooked, missing and of gold.
    pub which: f32,
}

/// How many teeth a row has.
const ROW: usize = 14;

/// Of a tooth by its number from 0: how many are between it and the middle, which side it is on, and which
/// way its gum is.
fn told(tooth: usize) -> (usize, f32, f32) {
    let i = tooth % ROW;
    (if i < ROW / 2 { ROW / 2 - 1 - i } else { i - ROW / 2 }, if i < ROW / 2 { -1.0 } else { 1.0 }, if tooth < ROW { 1.0 } else { -1.0 })
}

impl Teeth {
    pub fn of(s: &crate::Settings) -> Teeth {
        Teeth {
            size: s.of("teeth_size"),
            shows: [s.of("teeth_upper"), s.of("teeth_lower")],
            plain: s.of("teeth_plain"),
            yellow: (s.of("teeth_yellow") + 0.3 * crate::aged::years(s)).min(1.0),
            gap: s.of("teeth_gap"),
            apart: s.of("teeth_apart"),
            crooked: s.of("teeth_crooked"),
            eye: s.of("teeth_eye"),
            worn: s.of("teeth_worn"),
            missing: s.of("teeth_missing"),
            gold: s.of("teeth_gold"),
            bite: s.of("teeth_bite"),
            gums: s.of("gums_dark"),
            which: s.of("teeth_which"),
        }
    }

    /// What of it is in their picture.
    pub fn drawn(&self) -> [f32; 5] {
        [self.plain, self.yellow, self.gums, self.gold, if self.gold > 0.0 { self.which } else { 0.0 }]
    }

    /// A number by lot (0 to 1) for a tooth, always the same.
    fn lot(&self, tooth: usize, of: u32) -> f32 {
        crate::hairdo::hash(tooth as u32 + 32 * of, self.which.round() as u32 + 3)
    }

    /// The first `much` (0 to 1) of `all` of the teeth, by lot, those that are seen most before the others.
    fn some(&self, much: f32, all: f32, of: u32) -> [bool; 2 * ROW] {
        let mut order: Vec<usize> = (0..2 * ROW).collect();
        let late = |t: usize| { let (n, _, up) = told(t); f32::from(n > 3) * 2.0 + if up < 0.0 { 0.6 } else { 0.0 } + self.lot(t, of) };
        order.sort_by(|a, b| late(*a).total_cmp(&late(*b)));
        let mut out = [false; 2 * ROW];
        order[..(much * all).ceil() as usize].iter().for_each(|t| out[*t] = true);
        out
    }

    /// Which of them are of gold.
    fn golden(&self) -> [bool; 2 * ROW] {
        self.some(self.gold, 2.0 * ROW as f32, 7)
    }

    /// Where each place of the packed mouth is with these teeth.
    fn stand(&self, inside: &crate::face::Inside) -> Vec<Vec3> {
        let mut at = inside.places.clone();
        if [self.gap, self.apart, self.crooked, self.eye, self.worn, self.missing, self.bite] == [0.0; 7] {
            return at;
        }
        // How far a tooth goes in or out and up or down, its gum with it.
        let own = |t: usize| { let k = self.crooked * if told(t).0 < 3 { 1.0 } else { 0.5 }; [k * (self.lot(t, 1) - 0.5) * 0.026, k * (self.lot(t, 2) - 0.5) * 0.016] };
        let gone = self.some(self.missing, ROW as f32, 3);
        for (v, p) in at.iter_mut().enumerate() {
            let row = inside.what[v] & 3;
            if row == 3 {
                continue;
            }
            *p = match usize::from(inside.tooth[v]).checked_sub(1) {
                Some(t) if gone[t] => { let c = &inside.teeth[t]; c.mid + Vec3::Y * told(t).2 * 0.03 + (*p - c.mid) * 0.02 }
                Some(t) => self.tooth(t, &inside.teeth[t], *p, own(t)),
                None => gum_on()[v].iter().map(|(t, k)| {
                    let (c, [far, high], out, (_, side, up)) = (&inside.teeth[*t], own(*t), ways(*t, inside.teeth[*t].way)[1], told(*t));
                    let mut q = *p;
                    if gone[*t] {
                        // It has healed over where there is none: its two edges meet over the row.
                        let (h, o) = ((q.y - c.mid.y) * up + c.high, (q - c.mid).dot(out));
                        let (to, back) = if gum_edges()[v] { (0.86 * c.high, o) } else { (h.max(c.high * 0.98), 0.0) };
                        q += Vec3::Y * up * (to - h) - out * back;
                    }
                    // What is right in the middle stays there.
                    let parted = if p.x * side < 1e-4 { Vec3::ZERO } else { self.parted(*t, c, *p) };
                    (q + out * far + Vec3::Y * up * high + parted) * *k
                }).sum(),
            };
            // One row before the other; on the way to an underbite they meet edge to edge.
            let (over, under) = (self.bite.max(0.0), (-self.bite).max(0.0));
            match row {
                1 => p.z += 0.02 * over,
                _ => {
                    p.z += 0.058 * under - 0.012 * over;
                    p.y -= 0.014 * (1.0 - (2.0 * under - 1.0).abs());
                }
            }
        }
        at
    }

    /// Where a place of tooth `t` is.
    fn tooth(&self, t: usize, c: &crate::face::Tooth, p: Vec3, [far, high]: [f32; 2]) -> Vec3 {
        let ((n, _, up), [across, out]) = (told(t), ways(t, c.way));
        // How far across it that is from its middle, how high over its edge, and how far out.
        let d = p - c.mid;
        let (mut a, mut h, mut o) = (d.dot(across), d.y * up + c.high, d.dot(out));
        if n == 2 {
            let near = (1.0 - h / c.high).clamp(0.0, 1.0).powi(2);
            let (sharp, blunt) = (self.eye.max(0.0), (-self.eye).max(0.0));
            h += blunt * 0.006 * near.powi(3) - sharp * if up > 0.0 { 0.022 } else { 0.013 } * near;
            a *= 1.0 - 0.72 * sharp * near;
            o *= 1.0 - 0.72 * sharp * near;
        }
        // Worn down it ends flat; where little is worn off, a point is still one.
        let worn = c.high * self.worn * (0.2 + 0.14 * self.lot(t, 4));
        if h < worn {
            h = worn + (h - worn) * (1.0 - 3.0 * self.worn).max(0.1);
        }
        a *= 1.0 - 0.17 * self.apart;
        if self.crooked > 0.0 {
            // It leans in its row, about its gum, and turns.
            let k = self.crooked * if n < 3 { 1.0 } else { 0.5 };
            let by = |of: u32, most: f32| Vec2::from_angle(k * (self.lot(t, of) - 0.5) * 2.0 * most);
            let leant = by(5, 0.2).rotate(Vec2::new(a, h - c.high));
            let turned = by(6, 0.6).rotate(Vec2::new(leant.x, o));
            (a, h, o) = (turned.x, leant.y + c.high, turned.y);
        }
        c.mid + across * a + Vec3::Y * up * (h - c.high + high) + out * (o + far) + self.parted(t, c, p)
    }

    /// How far a place by tooth `t` goes for the gap in the middle: those next to it make room.
    fn parted(&self, t: usize, c: &crate::face::Tooth, p: Vec3) -> Vec3 {
        const FAR: [f32; 5] = [1.0, 0.62, 0.3, 0.1, 0.0];
        let ((n, _, up), [across, _]) = (told(t), ways(t, c.way));
        if self.gap == 0.0 || n > 3 {
            return Vec3::ZERO;
        }
        let s = ((p - c.mid).dot(across) / c.wide + 0.5).clamp(0.0, 1.0);
        across * self.gap * if up > 0.0 { 0.012 } else { 0.004 } * (FAR[n] + (FAR[n + 1] - FAR[n]) * s)
    }
}

/// The way across a tooth, away from the middle of the mouth, and the way out of it.
fn ways(t: usize, way: f32) -> [Vec3; 2] {
    let out = Vec3::new(way.sin(), 0.0, way.cos());
    [Vec3::new(out.z, 0.0, -out.x) * told(t).1, out]
}

/// Whether each place of the gums is at their edge, round the teeth.
fn gum_edges() -> &'static [bool] {
    static AT: OnceLock<Vec<bool>> = OnceLock::new();
    AT.get_or_init(|| {
        let inside = &Face::get().inside;
        // Where only one triangle ends.
        let mut ends = std::collections::HashMap::<(usize, usize), i32>::new();
        for t in tris().iter().filter(|t| t.iter().all(|v| inside.tooth[*v] == 0 && inside.what[*v] & 3 != 3)) {
            (0..3).for_each(|k| { let (a, b) = (t[k], t[(k + 1) % 3]); *ends.entry((a.min(b), a.max(b))).or_default() += 1 });
        }
        let mut out = vec![false; inside.places.len()];
        for v in ends.into_iter().filter(|e| e.1 == 1).flat_map(|e| [e.0.0, e.0.1]) {
            out[v] = gum_on()[v].first().is_some_and(|(t, _)| { let c = &inside.teeth[*t]; (inside.places[v].y - c.mid.y).abs() < 0.7 * c.high });
        }
        out
    })
}

/// The two teeth each place of the gums is at, and how much of each; nothing for the others.
fn gum_on() -> &'static [Vec<(usize, f32)>] {
    static ON: OnceLock<Vec<Vec<(usize, f32)>>> = OnceLock::new();
    ON.get_or_init(|| {
        let inside = &Face::get().inside;
        inside.places.iter().enumerate().map(|(v, p)| {
            let row = usize::from(inside.what[v] & 3);
            if inside.tooth[v] > 0 || row == 3 {
                return vec![];
            }
            let far = |t: &usize| { let d = inside.teeth[*t].mid - *p; Vec2::new(d.x, d.z).length() };
            let mut near: Vec<usize> = ((row - 1) * ROW..row * ROW).collect();
            near.sort_by(|a, b| far(a).total_cmp(&far(b)));
            // Half and half between the two, all of the one right before it.
            let k = smooth(0.0, 1.0, far(&near[0]) / (far(&near[0]) + far(&near[1])).max(1e-6));
            vec![(near[0], 1.0 - k), (near[1], k)]
        }).collect()
    })
}

/// How much more or less of them can show (decimetres of the packed face).
const MORE: f32 = 0.03;
/// How much larger or smaller they can be.
pub const LARGE: f32 = 0.25;
/// How much of the light on a tooth's front there is on its back.
const THROUGH: f32 = 0.6;
/// Where the lips of the packed face meet: the body's positions at the middle of the upper one's
/// edge and the lower one's.
const MEET: [usize; 2] = [474, 523];
/// One of its cheeks beside the teeth.
const CHEEK: usize = 7597;

/// How the teeth, the gums and the tongue lie in this face's mouth: from the packed one's, turned
/// and stretched by this.
pub(crate) fn frame(body: &Body, pos: &[Vec3]) -> Mat3 {
    let size = size(body, pos);
    let wide = size.x * 0.4 + pos[CHEEK].x.abs() / body.base[CHEEK].x.abs() * 0.6;
    let tall = size.y.clamp(wide * 0.88, wide * 1.12);
    Mat3::from_diagonal(Vec3::new(wide, tall, (wide * tall).sqrt()))
}

/// Lay the teeth, the gums and the tongue behind this face's lips. `pos`: the body's positions in
/// metres, `head`: the bone that holds them.
pub(crate) fn seat(body: &Body, pos: &[Vec3], head: u16, teeth: &Teeth, prim: &mut Prim) {
    /// How near the skin they may be (metres, on a head as large as a person's).
    const NEAR: f32 = 0.0022;
    let inside = &Face::get().inside;
    let places = teeth.stand(inside);
    let mut by = frame(body, pos);
    let meet = |p: &[Vec3]| (p[MEET[0]] + p[MEET[1]]) * 0.5;
    let (from, mut to) = (meet(&body.base), meet(pos));
    let near = near_skin(body);
    let skin: Vec<[Vec3; 3]> = near.iter().map(|t| t.map(|v| pos[v])).collect();
    // Where they come nearest to the lips and the cheeks: narrower, or further back.
    for _ in 0..5 {
        let (mut back, mut less) = (0.0f32, 1.0f32);
        for (v, out) in outermost() {
            let p = to + by * (places[*v] - from);
            let far = ahead(&skin, p, *out).min(0.05);
            let need = NEAR * (by.x_axis.x * 10.0).max(0.7) - far;
            if need > 0.0 {
                back = back.max(need * out.z.max(0.0));
                less = less.min(1.0 - need * out.x.abs() / (p.x - to.x).abs().max(0.004));
            }
        }
        if back <= 1e-5 && less >= 0.999 {
            break;
        }
        to.z -= back;
        by.x_axis *= less.max(0.9);
    }
    let up = by.y_axis.y;
    // Larger or smaller each row does so about the edge of its two teeth in the middle, with its gum.
    let edge = |row: u8| {
        let of = inside.places.iter().zip(&inside.what).filter(|x| *x.1 & 3 == row && *x.1 & 8 > 0).map(|x| *x.0);
        let ends = of.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        Vec3::new(0.0, if row == 1 { ends.0.y } else { ends.1.y }, ends.1.z)
    };
    let (edges, large) = ([edge(1), edge(2)], 1.0 + LARGE * teeth.size);
    let mut at: Vec<Vec3> = places.iter().zip(&inside.what).map(|(p, what)| {
        let p = &match what & 3 { row @ (1 | 2) => { let c = edges[usize::from(row) - 1]; c + (*p - c) * large }, _ => *p };
        let shift = match what & 3 { 1 => -MORE * teeth.shows[0], 2 => MORE * teeth.shows[1], _ => MORE * teeth.shows[1].min(0.0) };
        to + by * (*p - from) + Vec3::Y * shift * up
    }).collect();
    if at.iter().any(|p| !p.is_finite()) {
        at.iter_mut().for_each(|p| *p = to);
    }
    let mut out = crate::blink::normals(&at, tris());
    // Light goes through a tooth: what faces into the mouth has some of what its front gets, or the far
    // side of a row, seen from its back, would be as good as black.
    for (n, t) in out.iter_mut().zip(&inside.tooth).filter(|x| *x.1 > 0) {
        let t = usize::from(*t) - 1;
        let front = ways(t, inside.teeth[t].way)[1];
        *n = (*n - front * n.dot(front).min(0.0) * (1.0 + THROUGH)).normalize_or(front);
    }
    if teeth.plain > 0.0 {
        // All of them face as the row does, which bends as half an ellipse does.
        let of = |v: &usize| inside.what[*v] & 4 > 0;
        let (near, far) = (0..at.len()).filter(of).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(at[v].z), hi.max(at[v].z)));
        let wide = (0..at.len()).filter(of).map(|v| at[v].x.abs()).fold(1e-4, f32::max);
        for v in (0..at.len()).filter(of) {
            let row = Vec3::new(at[v].x / (wide * wide), 0.0, ((at[v].z - near) / (far - near).powi(2)).max(0.0)).normalize_or(Vec3::Z);
            out[v] = out[v].lerp(row, teeth.plain).normalize_or(row);
        }
    }
    prim.positions = inside.verts.iter().map(|v| at[v.0]).collect();
    prim.normals = Some(inside.verts.iter().map(|v| out[v.0]).collect());
    prim.joints = Some(vec![[head, 0, 0, 0]; inside.verts.len()]);
    prim.weights = Some(vec![Vec4::X; inside.verts.len()]);
}

/// The triangles of them all, by place.
fn tris() -> &'static [[usize; 3]] {
    static TRIS: OnceLock<Vec<[usize; 3]>> = OnceLock::new();
    TRIS.get_or_init(|| {
        let inside = &Face::get().inside;
        inside.tris.iter().map(|t| t.map(|i| inside.verts[i as usize].0)).collect()
    })
}

/// The lips and the cheeks before the teeth, by the body's positions.
fn near_skin(body: &Body) -> &'static [[usize; 3]] {
    static NEAR: OnceLock<Vec<[usize; 3]>> = OnceLock::new();
    NEAR.get_or_init(|| {
        let skin = &body.parts[0];
        // Not the mouth's own lining, which has room for them.
        body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|i| crate::sheet::in_mouth(*i as usize))).map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().any(|v| {
            let p = body.base[*v];
            p.x.abs() < 0.75 && (6.35..6.95).contains(&p.y) && p.z > 0.5
        })).collect()
    })
}

/// A place far out on each tooth and on the gum over it, and the way out there.
fn outermost() -> &'static [(usize, Vec3)] {
    static OUT: OnceLock<Vec<(usize, Vec3)>> = OnceLock::new();
    OUT.get_or_init(|| {
        let inside = &Face::get().inside;
        let far = |p: Vec3| Vec2::new(p.x / 0.43, (p.z - 0.85).max(0.0) / 0.62).length();
        let mut best = std::collections::BTreeMap::<(u8, i32), usize>::new();
        for (v, p) in inside.places.iter().enumerate().filter(|x| inside.what[x.0] & 3 != 3 && x.1.z > 0.85) {
            // By tooth, and the gum by how far round it is.
            let k = (inside.what[v] & 3 | u8::from(inside.tooth[v] > 0) << 2, if inside.tooth[v] > 0 { i32::from(inside.tooth[v]) } else { (p.x.atan2(p.z - 0.85) * 8.0).round() as i32 });
            let e = best.entry(k).or_insert(v);
            if far(*p) > far(inside.places[*e]) {
                *e = v;
            }
        }
        best.into_values().map(|v| { let p = inside.places[v]; (v, Vec3::new(p.x / 0.185, 0.0, (p.z - 0.85).max(0.0) / 0.38).normalize_or(Vec3::Z)) }).collect()
    })
}

/// How far it is from `p` along `way` to the first of the triangles.
fn ahead(tris: &[[Vec3; 3]], p: Vec3, way: Vec3) -> f32 {
    tris.iter().filter_map(|[a, b, c]| {
        let (e1, e2, o) = (*b - *a, *c - *a, p - *a);
        let h = way.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-14 {
            return None;
        }
        let q = o.cross(e1);
        let (u, v, t) = (o.dot(h) / det, way.dot(q) / det, e2.dot(q) / det);
        // From a little within, as they may stand out through it.
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > -0.012).then_some(t)
    }).fold(f32::MAX, f32::min)
}

/// The shapes of them that these of the face have: the lower ones go with the jaw, the tongue by
/// itself too. `prim`: as [`seat`] laid them.
pub(crate) fn within(body: &Body, pos: &[Vec3], prim: &Prim, like: &crate::face::Like, names: &[&'static str], faces: &Faces) -> Vec<Shape> {
    let inside = &Face::get().inside;
    let by = frame(body, pos);
    let mut at = vec![Vec3::ZERO; inside.places.len()];
    inside.verts.iter().zip(&prim.positions).for_each(|(v, p)| at[v.0] = *p);
    let still = Still::new(at.clone(), tris());
    let rest = prim.normals.as_ref().expect("they have normals");
    names.iter().filter_map(|name| {
        let to = crate::face::moved_inside(name, faces.parts(name), &by, &at, like);
        to.iter().any(|d| d.length() > 1e-4).then(|| Shape { name: name.to_string(), positions: inside.verts.iter().map(|v| to[v.0]).collect(), normals: Some(still.turned(&to, inside.verts.iter().map(|v| v.0), rest)) })
    }).collect()
}

/// Whether each of the skin's vertices is one of the lips or in the mouth, which must stay whole
/// to open and shut. `places`: the place each is at.
pub(crate) fn lips(places: &[usize]) -> Vec<bool> {
    let base = &Face::get().base;
    places.iter().map(|v| {
        let p = base[*v];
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

    fn faces() -> [Settings; 16] {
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
            d.with("teeth_bite", -1.0).with("teeth_crooked", 1.0).with("teeth_eye", 1.0).with("teeth_gap", 1.0).with("teeth_size", 1.0),
            d.with("teeth_bite", 1.0).with("teeth_missing", 0.5).with("teeth_apart", 1.0).with("teeth_worn", 1.0),
        ]
    }

    /// How many triangles of the teeth and the tongue are seen past the skin, from the front, the
    /// sides, above and below.
    fn seen(h: &Human, on: &[&str]) -> usize {
        let prims = &h.model.meshes[0].prims;
        let tris = |i: usize| -> Vec<[Vec3; 3]> {
            let p = &prims[i];
            // What a shape doesn't move has none of that name.
            let by: Vec<&Vec<Vec3>> = p.shapes.iter().filter(|s| on.contains(&s.name.as_str())).map(|s| &s.positions).collect();
            p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|v| p.positions[v as usize] + by.iter().map(|b| b[v as usize]).sum::<Vec3>())).collect()
        };
        let inside = tris(1 + h.slots().position(|s| s == SLOT).unwrap());
        let c = inside.iter().map(|t| t[0]).sum::<Vec3>() / inside.len() as f32;
        let skin: Vec<_> = tris(0).into_iter().filter(|t| t[0].distance(c) < 0.1 * (size(Body::get(), &h.bare).x * 8.0).max(1.0)).collect();
        [(0.0f32, 0.0f32), (35.0, 0.0), (-35.0, 0.0), (0.0, 15.0), (0.0, -15.0)].iter().map(|(yaw, pitch)| {
            let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
            let way = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            // The skin by where it is as seen from there (2 mm): little of it is over any one place.
            let (x, y) = way.any_orthonormal_pair();
            let cell = |p: Vec3| [p.dot(x), p.dot(y)].map(|d| (d * 500.0).floor() as i32);
            let mut over: std::collections::HashMap<[i32; 2], Vec<[Vec3; 3]>> = Default::default();
            for t in &skin {
                let [a, b, c] = t.map(cell);
                let ends = |k: usize| a[k].min(b[k]).min(c[k])..=a[k].max(b[k]).max(c[k]);
                ends(0).flat_map(|i| ends(1).map(move |j| [i, j])).for_each(|at| over.entry(at).or_default().push(*t));
            }
            inside.iter().map(|t| (t[0] + t[1] + t[2]) / 3.0).filter(|p| over.get(&cell(*p)).is_none_or(|o| crate::blink::surface(o, *p, way) == 0.0)).count()
        }).sum()
    }

    /// Each slider does to the teeth what it says, and none of them set leaves them as they are.
    #[test]
    fn teeth_stand_as_they_are_told() {
        let inside = &Face::get().inside;
        let of = |id: &str, to: f32| Teeth::of(&Settings::default().with(id, to)).stand(inside);
        // The box round a tooth, by its number from the middle on their left: the upper ones, then the lower.
        let tooth = |at: &[Vec3], lower: bool, n: usize| {
            let t = ROW / 2 + n + if lower { ROW } else { 0 };
            at.iter().zip(&inside.tooth).filter(|x| usize::from(*x.1) == t + 1).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), x| (lo.min(*x.0), hi.max(*x.0)))
        };
        let usual = of("teeth_size", 0.0);
        assert!(usual == inside.places);
        let was = |lower, n| tooth(&usual, lower, n);
        assert!(tooth(&of("teeth_gap", 1.0), false, 0).0.x > was(false, 0).0.x + 0.01);
        let wide = |b: (Vec3, Vec3)| b.1.x - b.0.x;
        assert!(wide(tooth(&of("teeth_apart", 1.0), false, 0)) < 0.87 * wide(was(false, 0)));
        let sharp = of("teeth_eye", 1.0);
        assert!(tooth(&sharp, false, 2).0.y < was(false, 2).0.y - 0.015, "{} {}", tooth(&sharp, false, 2).0.y, was(false, 2).0.y);
        assert!(tooth(&sharp, false, 1).0.abs_diff_eq(was(false, 1).0, 1e-5) && tooth(&sharp, false, 1).1.abs_diff_eq(was(false, 1).1, 1e-5));
        assert!(tooth(&of("teeth_worn", 1.0), false, 0).0.y > was(false, 0).0.y + 0.01);
        // In an underbite the lower ones stand before the upper ones.
        let under = of("teeth_bite", -1.0);
        assert!(was(false, 0).1.z > was(true, 0).1.z && tooth(&under, true, 0).1.z > tooth(&under, false, 0).1.z + 0.03);
        // Some are missing: the gum has closed over them, and which they are is another slider's.
        let some = Teeth { missing: 0.3, ..Default::default() };
        let (gone, at) = (some.some(some.missing, ROW as f32, 3), some.stand(inside));
        assert!(gone.iter().filter(|g| **g).count() == 5 && gone != Teeth { which: 5.0, ..some }.some(0.3, ROW as f32, 3));
        for (t, c) in inside.teeth.iter().enumerate().filter(|t| gone[t.0]) {
            assert!(at.iter().zip(&inside.tooth).filter(|x| usize::from(*x.1) == t + 1).all(|x| (x.0.y - c.mid.y) * told(t).2 > 0.02));
            let edge = (0..at.len()).filter(|v| gum_edges()[*v] && gum_on()[*v][0].0 == t && gum_on()[*v][0].1 > 0.9);
            let high: Vec<f32> = edge.map(|v| ((at[v].y - c.mid.y) * told(t).2 + c.high) / c.high).collect();
            assert!(high.len() >= 2 && high.iter().all(|h| *h > 0.75), "{t}: {high:?}");
        }
    }

    /// A drawn face has no outline inside its mouth. As it speaks the outline leaves the fold under
    /// the nose, and stays round the nose and the chin.
    #[test]
    fn the_outline_leaves_the_mouth_as_it_speaks() {
        let mut h = Human::new(Settings::default().with("outline", 1.0));
        h.learn_speech();
        let (base, places, things) = (&Face::get().base, Face::get().at.clone(), h.things());
        let prims = &h.model.meshes[0].prims;
        let shape = |i: usize, name: &str| &prims[i].shapes.iter().find(|s| s.name == name).unwrap().positions;
        // How far the line is off the skin, at rest and speaking.
        let off = |k: usize, name: &str| { let rest = prims[things].positions[k] - prims[0].positions[k]; (rest.length(), (rest + shape(things, name)[k] - shape(0, name)[k]).dot(rest.normalize_or_zero())) };
        let at = |p: Vec3| (0..places.len()).min_by(|a, b| base[places[*a]].distance_squared(p).total_cmp(&base[places[*b]].distance_squared(p))).unwrap();
        let lining = |k: u32| super::inside()[places[k as usize]];
        assert!(places.iter().filter(|v| super::inside()[**v]).count() > 700 && prims[things].indices.as_chunks::<3>().0.iter().all(|t| !t.iter().all(|k| lining(*k))));
        for name in ["viseme_O", OPEN] {
            assert!((0..places.len()).filter(|k| lining(*k as u32)).all(|k| (prims[things].positions[k] + shape(things, name)[k]).distance(prims[0].positions[k] + shape(0, name)[k]) < 1e-6), "{name}");
        }
        for (p, stays) in [(Vec3::new(0.0, 6.79, 1.56), false), (Vec3::new(0.0, 6.94, 1.68), true), (Vec3::new(0.0, 6.27, 1.483), true)] {
            for name in ["viseme_FF", "viseme_aa", OPEN] {
                let (rest, now) = off(at(p), name);
                assert!(if stays { rest > 0.003 && (now - rest).abs() < 1e-4 } else { rest < 0.0015 && now < rest * 0.8 && (name == "viseme_FF" || now < 1e-4) }, "{p} {name} {rest} {now}");
            }
        }
    }

    /// Whatever the sliders say, next to nothing of the teeth shows at rest, the jaw opens the lips on them, and p, b
    /// and m shut them.
    #[test]
    fn lips_open_and_shut_on_every_face() {
        for (i, s) in faces().into_iter().enumerate() {
            let mut h = Human::new(s);
            h.learn(&["viseme_PP", OPEN, "viseme_aa"]);
            let (rest, shut, open, a) = (seen(&h, &[]), seen(&h, &["viseme_PP"]), seen(&h, &[OPEN]), seen(&h, &["viseme_aa"]));
            assert!(rest <= 50 && shut <= 20 && open > 2000 && a > 1000, "{i}: {rest} {shut} {open} {a}");
        }
    }

    /// Next to nothing of the teeth shows between lips at rest, and nor does it in a kiss.
    #[test]
    fn lips_rest_and_kiss_shut() {
        let people = crate::people::PEOPLE.iter().map(|p| p.instead_of(&crate::CharacterDoc::default()).settings);
        for (i, s) in faces().into_iter().chain(people).enumerate() {
            let mut h = Human::new(s);
            h.learn(&["mouthPucker"]);
            let (rest, kiss) = (seen(&h, &[]), seen(&h, &["mouthPucker"]));
            assert!(rest <= 5 && kiss <= 5, "{i}: {rest} {kiss}");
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
        for (name, _) in &SOUNDS {
            let of = |p: &Prim| p.shapes.iter().find(|s| s.name == *name).cloned();
            let (skin, inside) = (of(&prims[0]).unwrap(), of(teeth).unwrap_or(Shape { name: (*name).into(), positions: vec![Vec3::ZERO; teeth.positions.len()], normals: None }));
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

    /// With a face on that holds the lips apart they don't meet for p, b or m (thick lips nearly do); with
    /// the same face to talk with they do, on every face.
    #[test]
    fn faces_to_talk_with_let_the_lips_meet() {
        use crate::moods::{Faces, MOODS, Own, parts_the_lips, to_talk_with};
        let as_made = Faces::default();
        let own: Own = MOODS.iter().map(|m| (format!("{} talking", m.0), to_talk_with(&as_made.written(m.0)))).collect();
        for (i, s) in faces().into_iter().enumerate() {
            let mut h = Human::new(s);
            assert!(h.own_faces(&own).is_empty());
            let names = h.faces().ready();
            h.learn(&["viseme_PP"]);
            h.learn(&names);
            for (name, _) in MOODS {
                let (as_it_is, talking) = (seen(&h, &["viseme_PP", name]), seen(&h, &["viseme_PP", &format!("{name} talking")]));
                assert!(talking <= 60 && if parts_the_lips(&as_made.written(name)) { as_it_is > talking + 20 } else { as_it_is < 700 }, "{name} on {i}: {as_it_is} {talking}");
            }
        }
        assert!(own.values().all(|of| !parts_the_lips(of) && to_talk_with(of).keys().eq(of.keys())));
        let (was, to) = (as_made.written("Laugh"), &own["Laugh talking"]);
        assert!(["browOuterUp", "browDown", "eyeSquint", "cheekSquint"].iter().all(|p| was[*p] == to[*p]) && (0.3..0.8).contains(&to["mouthSmile"]) && to.len() == 5, "{to:?}");
    }
}
