//! What a character wears: hair, brows, lashes and clothes (`data/wear.bin`, made by
//! `examples/pack_wear.rs`).
//!
//! Each vertex is kept as shares of three of the body's positions and an offset from them,
//! scaled with the part of the body it sits on, so a piece follows the shape and moves with
//! the bones under it.
//!
//! The file: a JSON list (u32 length first), then for each item its mesh (zlib: the vertices'
//! places, the corners' places and UVs, the triangles, the body's positions it hides,
//! and for clothes the position each place is nearest to with how far off it is, in 0.1 mm) and its
//! picture. Hair's is a grey JPEG: how light it is, and below that how solid. Clothes' is in
//! colour, with a second, grey one of how solid when there is anything to see through, and a
//! normal map of its folds where its author made one.

use std::io::Read;
use std::sync::OnceLock;

use serde::Deserialize;
use wundur_render::glam::{Vec2, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Material, Prim, TexRef, Texture};

use crate::barber::{self, Grey, Locks, Trim};
use crate::data::Body;
use crate::doc::{Color, Cut, Finish, Fit, Wear, is_clothes, is_under};
use crate::fabric;
use crate::paint;
use crate::skin::{grain, normals};
use crate::tailor::{self, Figure, Garment, Tuck};

static WEAR: &[u8] = include_bytes!("../data/wear.bin");

/// A picture's white is this much lighter than the colour chosen.
pub const LIGHTEST: f32 = 1.3;

/// Something to wear.
#[derive(Deserialize)]
pub struct Item {
    /// One of [`SLOTS`](crate::doc::SLOTS).
    pub slot: String,
    pub id: String,
    pub name: String,
    pub author: String,
    /// `CC0`, or a licence that asks for the author to be named (`CC BY 4.0`).
    pub licence: String,
    /// The page it comes from.
    pub source: String,
    /// Who made what its author worked from.
    #[serde(default)]
    pub after: Option<String>,
    /// For x, y and z: two of the body's positions, and how far apart they were when it was
    /// made (zero: it keeps its size).
    scale: [(usize, usize, f32); 3],
    places: usize,
    verts: usize,
    indices: usize,
    mesh: usize,
    picture: usize,
    #[serde(default)]
    solid: usize,
    #[serde(default)]
    hides: usize,
    #[serde(default)]
    bumps: usize,
    /// Cloth's middle lightness, and how far from it it goes.
    #[serde(default)]
    mid: f32,
    #[serde(default)]
    spread: f32,
    #[serde(skip)]
    at: usize,
}

/// Everything there is to wear.
pub fn items() -> &'static [Item] {
    static READ: OnceLock<Vec<Item>> = OnceLock::new();
    READ.get_or_init(|| {
        let len = u32::from_le_bytes(WEAR[..4].try_into().unwrap()) as usize;
        let mut items: Vec<Item> = serde_json::from_slice(&WEAR[4..4 + len]).expect("the packed wardrobe");
        let mut at = 4 + len;
        for i in &mut items {
            i.at = at;
            at += i.mesh + i.picture + i.solid + i.bumps;
        }
        // Wundur's own first: cut for the body, they need no mesh here.
        let own = |slot: &str, id: &str, name: &str| Item { slot: slot.into(), id: id.into(), name: name.into(), author: "Wundur".into(), licence: "CC0".into(), source: String::new(), after: None, scale: [(0, 0, 0.0); 3], places: 0, verts: 0, indices: 0, mesh: 0, picture: 0, solid: 0, hides: 0, bumps: 0, mid: 0.0, spread: 0.0, at: 0 };
        [own("hair", "base_undercut", "Undercut")].into_iter().chain(crate::grown::KINDS.map(|(id, name)| own("hair", id, name))).chain([own("brows", "base_brows", "Drawn"), own("top", "base_top", "T-shirt"), own("bottom", "base_bottom", "Trousers"), own("bottom", "base_skirt", "Skirt"), own("whole", "base_dress", "Dress"), own("outer", "base_jacket", "Jacket"), own("outer", "base_overshirt", "Overshirt"), own("outer", "base_hoodie", "Hoodie"), own("under_top", "base_under_top", "Plain"), own("under_bottom", "base_under_bottom", "Plain"), own("shoes", "base_boots", "Ankle boots")]).chain(crate::hats::KINDS.map(|(id, name, _)| own("hat", id, name))).chain(crate::gear::KINDS.map(|(slot, id, name, _)| own(slot, id, name))).chain(items).collect()
    })
}

pub fn item(slot: &str, id: &str) -> Option<&'static Item> {
    items().iter().find(|i| i.slot == slot && i.id == id)
}

impl Item {
    /// Whether Wundur cuts it ([`crate::tailor`]).
    pub fn is_cut(&self) -> bool {
        Cut::usual(&self.id).is_some()
    }

    /// Whether it is hair or brows Wundur makes ([`crate::hairdo`], `crate::brows`): solid, not
    /// packed.
    pub fn is_made(&self) -> bool {
        self.is_undercut() || self.is_grown() || self.id == "base_brows"
    }

    /// Whether it is hair that is grown from its sliders ([`crate::grown`]).
    pub fn is_grown(&self) -> bool {
        crate::grown::is_grown(&self.id)
    }

    /// Whether it is the undercut, which is painted on the scalp too.
    pub fn is_undercut(&self) -> bool {
        self.id == "base_undercut"
    }

    /// Whether something of Wundur's own took its place: it is there for those who wear it already,
    /// and nobody is offered it.
    pub fn is_old(&self) -> bool {
        self.id == "afro01"
    }

    /// Whether a game (or anything else) with it in must name its author.
    pub fn needs_credit(&self) -> bool {
        self.licence != "CC0"
    }

    /// The credit to give: what it is, who made it, where it is from, its licence, and that it
    /// was changed.
    pub fn credit(&self) -> String {
        let after = self.after.as_ref().map(|a| format!(", after {a}")).unwrap_or_default();
        // The licence's own page, when its version is known.
        let page = self.licence.strip_prefix("CC BY ").map(|v| format!(" (https://creativecommons.org/licenses/by/{v}/)")).unwrap_or_default();
        format!("\"{}\" ({}) by {}{after}, {}, {}{page}, changed to fit", self.name, self.id, self.author, self.source, self.licence)
    }
}

/// What is worn that must be credited wherever the character goes.
pub fn credits(wear: &Wear) -> Vec<&'static Item> {
    wear.all().filter_map(|w| item(w.slot, &w.id)).filter(|i| i.needs_credit()).collect()
}

/// Every credit in `items`, a line each, to put in a game's credits.
pub fn credit_lines<'a>(items: impl IntoIterator<Item = &'a Item>) -> String {
    items.into_iter().map(|i| i.credit() + "\n").collect()
}

/// The iris's radius on its eye's square of the picture.
const IRIS: f32 = 0.2;

/// Points all over some triangles, none further than `STEP` from the next, with the way out there.
pub(crate) fn all_over(tris: impl Iterator<Item = ([Vec3; 3], [Vec3; 3])>, mut each: impl FnMut(Vec3, Vec3)) {
    const STEP: f32 = 0.012;
    for ([a, b, c], [na, nb, nc]) in tris {
        let n = (a.distance(b).max(b.distance(c)).max(c.distance(a)) / STEP).ceil().clamp(1.0, 12.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let w = 1.0 - u - v;
                each(a * w + b * u + c * v, (na * w + nb * u + nc * v).normalize_or_zero());
            }
        }
    }
}

/// What cloth lies over: points on it with the way out of it there, kept by where they are.
#[derive(Default)]
pub(crate) struct Under {
    at: Vec<(Vec3, Vec3)>,
    /// The grid's corner, its size, and where each of its cells starts in `sorted`.
    from: Vec3,
    size: [usize; 3],
    starts: Vec<u32>,
    sorted: Vec<(Vec3, Vec3)>,
}

impl Under {
    /// How near counts.
    const CELL: f32 = 0.025;

    /// Triangles, each with its corners' places and ways out.
    pub(crate) fn add(&mut self, tris: impl Iterator<Item = ([Vec3; 3], [Vec3; 3])>) {
        all_over(tris, |p, n| self.at.push((p, n)));
        let (lo, hi) = self.at.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
        self.from = lo;
        self.size = if self.at.is_empty() { [0; 3] } else { ((hi - lo) / Self::CELL).to_array().map(|s| s as usize + 1) };
        let cell = |p: Vec3| self.cell(p).map(|c| c as usize);
        let mut starts = vec![0u32; self.size.iter().product::<usize>() + 1];
        let of: Vec<usize> = self.at.iter().map(|p| self.index(cell(p.0))).collect();
        of.iter().for_each(|c| starts[c + 1] += 1);
        (1..starts.len()).for_each(|i| starts[i] += starts[i - 1]);
        let (mut next, mut sorted) = (starts.clone(), self.at.clone());
        for (c, p) in of.iter().zip(&self.at) {
            sorted[next[*c] as usize] = *p;
            next[*c] += 1;
        }
        (self.starts, self.sorted) = (starts, sorted);
    }

    fn cell(&self, p: Vec3) -> [i32; 3] {
        ((p - self.from) / Self::CELL).floor().to_array().map(|c| c as i32)
    }

    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (y * self.size[2] + z) * self.size[0] + x
    }

    /// The way out of it near `p`, and how far out it already is.
    fn near(&self, p: Vec3) -> Option<(Vec3, f32)> {
        self.nearest(p).map(|(_, n, out)| (n, out))
    }

    /// The same, with how far the nearest of it is.
    pub(crate) fn nearest(&self, p: Vec3) -> Option<(f32, Vec3, f32)> {
        let c = self.cell(p);
        let run = |k: usize| (c[k] - 1).max(0) as usize..(c[k] + 2).clamp(0, self.size[k] as i32) as usize;
        let mut best = (f32::MAX, Vec3::ZERO, Vec3::ZERO);
        let x = run(0);
        if x.is_empty() {
            return None;
        }
        // How far something in the cell it is in is: what is in cells further off isn't looked at.
        let mut far = f32::MAX;
        if (0..3).all(|k| (0..self.size[k] as i32).contains(&c[k])) {
            let i = self.index(c.map(|c| c as usize));
            far = self.sorted[self.starts[i] as usize..self.starts[i + 1] as usize].iter().map(|q| q.0.distance_squared(p)).fold(far, f32::min) + 1e-9;
        }
        // From it to the cells `d` over, along one way.
        let within = (p - self.from) / Self::CELL - Vec3::from(c.map(|c| c as f32));
        let to = |k: usize, i: usize| match i as i32 - c[k] {
            0 => 0.0,
            d => (((if d > 0 { 1.0 - within[k] } else { within[k] }) - 1e-3).max(0.0) * Self::CELL).powi(2),
        };
        for y in run(1) {
            for z in run(2) {
                let aside = to(1, y) + to(2, z);
                let x = if aside + to(0, x.start) > far { x.start + 1 } else { x.start }..if aside + to(0, x.end - 1) > far { x.end - 1 } else { x.end };
                if aside > far || x.is_empty() {
                    continue;
                }
                let (a, b) = (self.starts[self.index([x.start, y, z])], self.starts[self.index([x.end - 1, y, z]) + 1]);
                for (at, n) in &self.sorted[a as usize..b as usize] {
                    let d = at.distance_squared(p);
                    if d < best.0 {
                        best = (d, *at, *n);
                    }
                }
            }
        }
        (best.0 < f32::MAX).then(|| (best.0.sqrt(), best.2, (p - best.1).dot(best.2)))
    }

    /// [`Under::push`] for what may be near something it is nowhere inside of.
    pub(crate) fn push_close(&self, p: Vec3, off: f32, within: f32) -> Option<Vec3> {
        self.nearest(p).filter(|n| n.0 < within && n.2 < off).map(|(_, n, there)| n * (off - there))
    }

    /// What of `at` (with its triangles `tris`) lies over it or comes through it, close by,
    /// moved in under it by `gap`; those round them go a little way in too, so that no triangle
    /// between stands out. Not what is beside it, past its edge. How many were moved.
    pub(crate) fn press(&self, at: &mut [Vec3], tris: &[u32], gap: f32) -> usize {
        const REACH: f32 = 0.025;
        let mut push: Vec<Vec3> = at.iter().map(|p| {
            let c = self.cell(*p);
            let run = |k: usize| (c[k] - 1).max(0) as usize..(c[k] + 2).clamp(0, self.size[k] as i32) as usize;
            let (x, mut best) = (run(0), (REACH * REACH, Vec3::ZERO, Vec3::ZERO));
            if x.is_empty() {
                return Vec3::ZERO;
            }
            for y in run(1) {
                for z in run(2) {
                    let (a, b) = (self.starts[self.index([x.start, y, z])], self.starts[self.index([x.end - 1, y, z]) + 1]);
                    for (q, n) in &self.sorted[a as usize..b as usize] {
                        if q.distance_squared(*p) < best.0 {
                            best = (q.distance_squared(*p), *q, *n);
                        }
                    }
                }
            }
            let out = (*p - best.1).dot(best.2);
            let aside = (*p - best.1 - best.2 * out).length();
            if best.2 != Vec3::ZERO && out > -gap && aside < 0.006 { -best.2 * (out + gap) } else { Vec3::ZERO }
        }).collect();
        let moved = push.iter().filter(|p| **p != Vec3::ZERO).count();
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

    /// How `p` is to move to be `off` outside it, if it isn't.
    fn push(&self, p: Vec3, off: f32) -> Option<Vec3> {
        self.near(p).filter(|n| n.1 < off).map(|(n, there)| n * (off - there))
    }
}

/// `f` of each of `items`, worked out side by side.
pub(crate) fn over<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|s| {
        let parts: Vec<_> = items.chunks(items.len().div_ceil(8).max(1)).map(|c| s.spawn(|| c.iter().map(&f).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

/// How far cloth that hangs is from what it would cling to, round the body and down it: a
/// straight line from what stands out above to what stands out below.
struct Hang {
    middle: f32,
    top: f32,
    rows: usize,
    out: Vec<f32>,
}

impl Hang {
    const ROUND: usize = 36;
    const ROW: f32 = 0.015;

    /// From points on the cloth, between two heights.
    fn new(points: &[Vec3], top: f32, low: f32) -> Option<Hang> {
        let points: Vec<Vec3> = points.iter().copied().filter(|p| p.y <= top && p.y >= low).collect();
        let rows = ((top - low) / Self::ROW).ceil() as usize + 1;
        if points.len() < 50 || rows < 4 || top <= low {
            return None;
        }
        let (a, b) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.z), b.max(p.z)));
        let mut hang = Hang { middle: (a + b) / 2.0, top, rows, out: vec![] };
        let mut far = vec![0.0f32; rows * Self::ROUND];
        for p in &points {
            let (r, s, y) = hang.place(*p);
            let at = &mut far[(y.round() as usize).min(rows - 1) * Self::ROUND + s.round() as usize % Self::ROUND];
            *at = at.max(r);
        }
        let mut out = vec![0.0f32; far.len()];
        for s in 0..Self::ROUND {
            // Those that a string held tight round them from outside would touch.
            let mut held: Vec<(f32, f32)> = vec![];
            for y in 0..rows {
                let c = (y as f32, far[y * Self::ROUND + s]);
                if c.1 == 0.0 {
                    continue;
                }
                while let [.., a, b] = held[..] {
                    if (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) < 0.0 {
                        break;
                    }
                    held.pop();
                }
                held.push(c);
            }
            for w in held.windows(2) {
                for y in w[0].0 as usize..=w[1].0 as usize {
                    let here = far[y * Self::ROUND + s];
                    if here > 0.0 {
                        out[y * Self::ROUND + s] = (w[0].1 + (w[1].1 - w[0].1) * (y as f32 - w[0].0) / (w[1].0 - w[0].0) - here).max(0.0);
                    }
                }
            }
        }
        for _ in 0..3 {
            let was = out.clone();
            for y in 0..rows {
                for s in 0..Self::ROUND {
                    let of = |y: usize, s: usize| was[y * Self::ROUND + s % Self::ROUND];
                    let sides = of(y, s + 1) + of(y, s + Self::ROUND - 1) + of(y.saturating_sub(1), s) + of((y + 1).min(rows - 1), s);
                    out[y * Self::ROUND + s] = of(y, s) * 0.4 + sides * 0.15;
                }
            }
        }
        hang.out = out;
        Some(hang)
    }

    /// How far from the middle, where round it and how far down.
    fn place(&self, p: Vec3) -> (f32, f32, f32) {
        let (x, z) = (p.x, p.z - self.middle);
        (x.hypot(z), (x.atan2(z) / std::f32::consts::TAU).rem_euclid(1.0) * Self::ROUND as f32, ((self.top - p.y) / Self::ROW).max(0.0))
    }

    fn at(&self, p: Vec3) -> Vec3 {
        let (_, s, y) = self.place(p);
        if p.y > self.top || y > self.rows as f32 {
            return Vec3::ZERO;
        }
        let of = |y: usize, s: usize| self.out[y.min(self.rows - 1) * Self::ROUND + s % Self::ROUND];
        let (i, j) = (y as usize, s as usize);
        let (fy, fs) = (y.fract(), s.fract());
        let far = (of(i, j) * (1.0 - fs) + of(i, j + 1) * fs) * (1.0 - fy) + (of(i + 1, j) * (1.0 - fs) + of(i + 1, j + 1) * fs) * fy;
        Vec3::new(p.x, 0.0, p.z - self.middle).normalize_or_zero() * far
    }
}

/// How much each of the body's positions is the arms'.
fn arms() -> &'static [f32] {
    static ARMS: OnceLock<Vec<f32>> = OnceLock::new();
    ARMS.get_or_init(|| {
        let body = Body::get();
        let arm: Vec<bool> = body.joints.iter().map(|j| ["Arm", "Hand"].iter().any(|a| j.name.contains(a))).collect();
        body.bones.iter().zip(&body.weights).map(|(b, w)| b.iter().zip(w.to_array()).filter(|(b, _)| arm[**b as usize]).map(|x| x.1).sum()).collect()
    })
}

/// The four bones that most hold a place that moves with these positions of the body, each as
/// much as it counts.
fn held(on: impl Iterator<Item = (usize, f32)>) -> ([u16; 4], Vec4) {
    let body = Body::get();
    held_as(on.map(|(v, share)| (body.bones[v], body.weights[v], share)))
}

/// The same for what goes with these: the bones each has, how much they hold it, and its share.
pub(crate) fn held_as(on: impl Iterator<Item = ([u16; 4], Vec4, f32)>) -> ([u16; 4], Vec4) {
    let mut by: Vec<(u16, f32)> = vec![];
    for (bones, weights, share) in on {
        for (b, w) in bones.iter().zip(weights.to_array()) {
            match by.iter_mut().find(|x| x.0 == *b) {
                Some(x) => x.1 += w * share.max(0.0),
                None => by.push((*b, w * share.max(0.0))),
            }
        }
    }
    by.sort_by(|a, b| b.1.total_cmp(&a.1));
    by.resize(4, (0, 0.0));
    let w = Vec4::new(by[0].1, by[1].1, by[2].1, by[3].1);
    ([by[0].0, by[1].0, by[2].0, by[3].0], w / w.element_sum().max(1e-6))
}

/// How much longer some are by themselves, as made for trousers with a higher waist.
const LONGER: [(&str, f32); 4] = [("toigo_basic_tucked_t-shirt", 0.45), ("elvs_male_shirt_tie_tucked1", 0.4), ("joepal_crude_t-shirt_female", 0.12), ("elvs_crude_t-shirt_male", 0.15)];

/// Tops cut to lie close: they don't hang.
const CLOSE: [&str; 5] = ["toigo_bodice-style_top", "toigo_camisole_top", "toigo_keyhole_tank_top", "toigo_turtleneck_halter_top", "punkduck_off-shoulder_long-sleeve_top"];

/// Clothes of fewer triangles are made finer.
const COARSE: usize = 1000;

/// How hair and brows are laid: their sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Styled {
    pub hair: crate::hairdo::Shape,
    pub brows: crate::brows::Shape,
    /// How large the iris is, smaller (-1) to larger (1).
    pub iris: f32,
    /// How light and dark the undercut's strands are.
    pub strands: f32,
    /// How any hair is cut, how grey it is and how much finer its strands are.
    pub trim: Trim,
    pub grey: Grey,
    pub fine: f32,
    /// How much ink is drawn along its strands, and how bold.
    pub ink: [f32; 2],
    /// How hair that is grown is.
    pub grown: crate::grown::Asked,
    /// Horns, tusks and a tail.
    pub growths: crate::growths::Growths,
    /// How wet the eyes are.
    pub wet: f32,
    pub teeth: crate::mouth::Teeth,
    /// Whether the undercut's separate locks have bones to swing by.
    pub swings: bool,
}

/// What a hair needs to be cut and coloured.
#[derive(Default)]
struct Barbered {
    locks: OnceLock<Locks>,
    /// What each place moved with as it was made, once it was cut.
    anchors: Vec<([usize; 3], Vec3)>,
    /// Which places are cut off.
    gone: Vec<bool>,
    /// Its picture's pieces, when it is greyer in some places.
    sheet: Option<barber::Sheet>,
    grey: Grey,
    fine: f32,
    ink: [f32; 2],
    /// For hair that is grown: how.
    grown: Option<crate::grown::Style>,
    /// And how far round the head the strands at each place come down.
    comes: Vec<f32>,
    /// What holds it, if it is long.
    rig: Option<crate::swing::Rig>,
}

impl Styled {
    pub fn of(s: &crate::Settings) -> Styled {
        Styled { hair: crate::hairdo::Shape::of(s), brows: crate::brows::Shape::of(s), iris: { let own = s.of("iris") * (1.0 + 0.5 * s.of("toon_likeness")); own + s.of("toon_iris") * (1.0 + own.min(0.0)).max(0.0) }, strands: s.of("strands"), trim: Trim::of(s), grey: Grey { all: s.of("hair_grey"), temples: s.of("grey_temples"), streak: s.of("grey_streak"), side: s.of("grey_streak_side"), width: s.of("grey_streak_width"), narrow: s.of("grey_narrow"), salt: s.of("grey_salt") }, fine: s.of("hair_strands"), ink: [s.of("hair_ink"), s.of("hair_ink_width")], grown: crate::grown::Asked::of(s), growths: crate::growths::Growths::of(s), wet: crate::wet::much(s), teeth: crate::mouth::Teeth::of(s), swings: s.of("hair_swing") > 0.0 && s.of("lock_separation") > 0.0 }
    }
}

struct Place {
    on: [usize; 3],
    shares: Vec3,
    off: Vec3,
}

/// An item being worn.
pub(crate) struct Piece {
    item: &'static Item,
    places: Vec<Place>,
    /// Each drawn vertex's place.
    verts: Vec<usize>,
    uv: Vec<Vec2>,
    indices: Vec<u32>,
    /// How many of those were one triangle before it was split.
    group: usize,
    /// The body's positions nobody sees under it.
    hides: Vec<usize>,
    /// For clothes: the skin's position each place is nearest to, and how far off.
    near: Vec<(usize, usize)>,
    pub(crate) color: Option<Color>,
    pub(crate) sits: Fit,
    /// How much of each place is on the body or legs, and not the arms.
    trunk: Vec<f32>,
    /// Each place's height as it was made, in the packed body's lengths.
    made: Vec<f32>,
    /// For what Wundur cuts: how, and as it was last cut.
    pub(crate) cut: Option<Cut>,
    pub(crate) sewn: Option<Garment>,
    /// For that: what it is made of.
    pub(crate) finish: Option<Finish>,
    /// For hair and brows: how its places were last laid, and what they were at first.
    pub(crate) styled: Styled,
    first: Vec<Vec3>,
    /// For hair: how far off the skin its places were made, and the middles of its triangles.
    clear: OnceLock<(Vec<f32>, Vec<f32>)>,
    /// Its triangles that are drawn, before what is over it for this body is known.
    pub(crate) shown: Vec<u32>,
    /// For the undercut: how light and dark its strands are.
    pub(crate) strands: f32,
    barber: Barbered,
}

/// Cloth cut off below a line.
struct Cropped {
    /// For each corner of a triangle below the line that is kept: those above it there, and
    /// how far it goes towards each.
    up: std::collections::HashMap<u32, Vec<(u32, f32)>>,
    /// The triangles left.
    left: Vec<u32>,
}

/// Where one sees through something worn.
pub(crate) struct Gaps {
    near: f32,
    by: std::collections::HashMap<[i32; 3], Vec<Vec3>>,
}

impl Gaps {
    pub(crate) fn at(&self, p: Vec3) -> bool {
        if self.by.is_empty() {
            return false;
        }
        let [x, y, z] = (p / self.near).floor().as_ivec3().to_array();
        (0..27).filter_map(|d| self.by.get(&[x + d % 3 - 1, y + d / 3 % 3 - 1, z + d / 9 - 1])).flatten().any(|q| q.distance_squared(p) < self.near * self.near)
    }
}

impl Piece {
    pub(crate) fn new(item: &'static Item, color: Option<Color>, sits: Fit) -> Piece {
        Piece::styled(item, color, sits, &Styled::default())
    }

    /// `to`: for the undercut, which of its meshes it is; it isn't laid as that says yet.
    fn styled(item: &'static Item, color: Option<Color>, sits: Fit, to: &Styled) -> Piece {
        if item.is_cut() {
            return Piece { item, places: vec![], verts: vec![], uv: vec![], indices: vec![], group: 3, hides: vec![], near: vec![], color, sits, trunk: vec![], made: vec![], cut: Cut::usual(&item.id), sewn: None, finish: Some(Finish::usual(&item.id)), styled: Default::default(), first: vec![], clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Default::default() };
        }
        if item.is_grown() {
            let style = crate::grown::Style::of(&item.id, &to.grown);
            let (mut made, mut comes) = crate::grown::made(&style);
            if to.trim.mirror {
                made.at.iter_mut().for_each(|p| p.x = -p.x);
                comes.iter_mut().for_each(|az| *az = -*az);
                made.indices.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
            }
            // What grows on the face isn't what hangs from the head.
            let scalp = style.groom.map_or(made.at.len(), |c| c.strips().skin);
            let rig = style.swings().then(|| {
                let mut rig = crate::swing::Rig::new(&made.at[..scalp], &comes[..scalp], !style.is_long());
                rig.held.resize(made.at.len(), ([0; 4], wundur_render::glam::Vec4::ZERO));
                rig
            });
            let mut piece = Piece { item, places: grown_places(&made.at, scalp, style.groom.as_ref(), if item.id == crate::grown::SWEPT { Low::No } else if style.is_long() { Low::Long } else { Low::Hangs }), verts: made.verts, uv: made.uv, indices: made.indices, group: 3, hides: vec![], near: vec![], color, sits, trunk: vec![], made: vec![], cut: None, sewn: None, finish: None, styled: Default::default(), first: made.at, clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Barbered { grown: Some(style), comes, rig, ..Default::default() } };
            piece.greying(&to.grey);
            return piece;
        }
        if item.is_made() {
            let shape = crate::hairdo::Shape { apart: if item.is_undercut() { to.hair.apart } else { 0.0 }, variety: if item.is_undercut() { to.hair.variety } else { 0.0 }, sides: if item.is_undercut() { to.hair.sides } else { 0.0 }, mirror: item.is_undercut() && to.hair.mirror, ..Default::default() };
            let made = if item.is_undercut() { crate::hairdo::mesh(&shape) } else { std::borrow::Cow::Borrowed(crate::brows::drawn()) };
            let at = if shape.mirror { made.at.iter().map(|p| p.with_x(-p.x)).collect() } else { made.at.clone() };
            let places = if shape.apart > 0.0 { on_skull(&at, Low::No) } else { on_head(&at) };
            let styled = Styled { hair: shape, ..Default::default() };
            let mut piece = Piece { item, places, verts: made.verts.clone(), uv: made.uv.clone(), indices: made.indices.clone(), group: 3, hides: vec![], near: vec![], color, sits, trunk: vec![], made: vec![], cut: None, sewn: None, finish: None, styled, first: vec![], clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Default::default() };
            if shape.mirror {
                piece.indices.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
            }
            if item.is_undercut() && to.swings {
                // Held as its locks lie with all the sliders.
                let at = crate::hairdo::places(to.hair);
                piece.barber.rig = Some(crate::swing::Rig::new(&at, &crate::locks::comes(&at), true));
            }
            piece.greying(&to.grey);
            return piece;
        }
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(&WEAR[item.at..item.at + item.mesh]).read_to_end(&mut raw).expect("a packed mesh");
        let mut rest = raw.as_slice();
        let mut short = || {
            let (a, b) = rest.split_at(2);
            rest = b;
            u16::from_le_bytes([a[0], a[1]]) as usize
        };
        // Floats are two shorts, the low one first.
        let float = |short: &mut dyn FnMut() -> usize| {
            let low = short() as u32;
            f32::from_bits(low | (short() as u32) << 16)
        };
        let places: Vec<Place> = (0..item.places)
            .map(|_| {
                let on = [short(), short(), short()];
                let f: [f32; 6] = std::array::from_fn(|_| float(&mut short));
                Place { on, shares: Vec3::from_slice(&f), off: Vec3::from_slice(&f[3..]) }
            })
            .collect();
        let (verts, uv) = (0..item.verts).map(|_| (short(), Vec2::new(float(&mut short), float(&mut short)))).unzip();
        let indices = (0..item.indices).map(|_| short() as u32).collect();
        let hides = (0..item.hides).map(|_| short()).collect();
        let near = (0..if is_clothes(&item.slot) { item.places } else { 0 }).map(|_| (short(), short())).collect();
        let mut trunk = vec![];
        if is_clothes(&item.slot) {
            trunk = places.iter().map(|p| 1.0 - arms()[p.on[0]]).collect();
        }
        let mut piece = Piece { item, places, verts, uv, indices, group: 3, hides, near, color, sits, trunk, made: vec![], cut: None, sewn: None, finish: None, styled: Default::default(), first: vec![], clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Default::default() };
        while piece.slot() != "shoes" && !piece.near.is_empty() && piece.indices.len() / 3 < COARSE {
            piece.split();
        }
        if !piece.near.is_empty() {
            piece.made = piece.as_made().0.iter().map(|p| p.y).collect();
        }
        if piece.slot() == "hair" && to.trim.mirror {
            // The body is the same on both sides.
            let twins = barber::twins();
            piece.places.iter_mut().for_each(|p| (p.on, p.off.x) = (p.on.map(|v| twins[v]), -p.off.x));
            piece.indices.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
        }
        piece.greying(&to.grey);
        piece
    }

    /// The locks a hair is made of, as it was made.
    fn locks(&self) -> &Locks {
        self.barber.locks.get_or_init(|| {
            let made = if self.first.is_empty() { self.as_made().0 } else { self.first.clone() };
            let mut on = vec![Vec2::ZERO; made.len()];
            self.verts.iter().zip(&self.uv).rev().for_each(|(v, p)| on[*v] = *p);
            // An undercut's picture is laid out by hand.
            let px = if self.item.is_made() { None } else { self.picture().levels.into_iter().next() };
            Locks::of(&made, &self.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| self.verts[i as usize])).collect::<Vec<_>>(), &on, px.and_then(|(n, _, px)| barber::runs(&px, n as usize)))
        })
    }

    /// Have what is greyer than the rest on pieces of its picture of its own.
    fn greying(&mut self, grey: &Grey) {
        if self.slot() != "hair" || !grey.is_part() {
            return;
        }
        let much = match &self.barber.grown {
            Some(style) => grey.on_grown(style, &self.first, &self.barber.comes),
            None => self.locks().greying(&self.as_made().0, grey),
        };
        let n = self.picture().levels[0].0 as usize;
        let much = self.verts.iter().map(|v| much[*v]).collect();
        self.barber.sheet = Some(match self.barber.grown.as_ref().and_then(|g| g.groom.as_ref()) {
            Some(cut) => barber::Sheet::stranded(cut, &self.uv, &self.indices, much, n, grey.few()),
            None => barber::Sheet::new(&self.uv, &self.indices, much, n, self.item.is_undercut() || self.item.is_grown()),
        });
    }

    /// Lay hair and brows as the sliders say; nothing is done when they are so already.
    /// Whether its picture changed with them (an iris).
    pub(crate) fn style(&mut self, to: &Styled) -> bool {
        // The undercut has a slider of its own for them.
        self.strands = if self.item.is_undercut() { to.strands.max(to.fine) } else { 0.0 };
        if self.slot() == "hair" {
            self.barber.ink = to.ink;
            (self.barber.grey, self.barber.fine) = (to.grey, if self.item.is_undercut() || self.item.is_grown() { 0.0 } else { to.fine });
        }
        let same = match self.slot() {
            "brows" => self.styled.brows == to.brows,
            "hair" if self.item.is_undercut() => self.styled.hair == to.hair && self.styled.trim == to.trim,
            "hair" => self.styled.hair.sits == to.hair.sits && self.styled.trim == to.trim,
            "eyes" => {
                let same = self.styled.iris == to.iris;
                self.styled = *to;
                return !same;
            }
            crate::wet::SLOT => {
                self.styled.wet = to.wet;
                return false;
            }
            _ => true,
        };
        if same {
            return false;
        }
        let (now, size) = self.as_made();
        if self.first.is_empty() {
            self.first = now.clone();
        }
        if self.item.is_undercut() {
            let mut at = crate::hairdo::places(to.hair);
            // Whole, its picture is in pieces that don't run from root to tip: it can't be cut.
            let trim = Trim { length: if to.hair.apart > 0.0 { to.trim.length } else { 0.0 }, ..to.trim };
            if trim.length < 0.0 || trim.front != 0.0 {
                let (cut, _, gone) = self.locks().trim(&at, trim);
                (at, self.barber.gone) = (cut, gone);
            } else {
                self.barber.gone.clear();
            }
            self.places = if to.hair.apart > 0.0 { on_skull(&at, Low::No) } else { on_head(&at) };
        } else if self.item.is_grown() {
            // How long it is it was grown.
            // Locks laid by hand were laid where it sits.
            let by_hand = self.item.id == crate::grown::SWEPT;
            let at = crate::hairdo::sit(&self.first, if by_hand { Default::default() } else { to.hair.sits });
            let (at, ..) = self.locks().trim(&at, Trim { length: 0.0, ..to.trim });
            self.places = grown_places(&at, self.on_scalp(), self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()), if by_hand { Low::No } else if self.barber.grown.as_ref().is_some_and(|s| s.is_long()) { Low::Long } else { Low::Hangs });
        } else if self.slot() == "brows" {
            // On the skin it is over now, so that it moves as that does.
            let plain = to.brows == Default::default();
            self.places = on_head(&if plain { self.first.clone() } else { crate::brows::lay(&self.first, to.brows) });
            self.places.iter_mut().for_each(|p| p.off /= size);
        } else {
            let at = crate::hairdo::sit(&self.first, to.hair.sits);
            if to.trim.length < 0.0 || to.trim.front != 0.0 || !self.barber.anchors.is_empty() {
                if self.barber.anchors.is_empty() {
                    self.barber.anchors = self.places.iter().map(|p| (p.on, p.shares)).collect();
                }
                let (at, like, gone) = self.locks().trim(&at, to.trim);
                self.barber.gone = gone;
                let base = &Body::get().base;
                for (n, ((p, at), like)) in self.places.iter_mut().zip(at).zip(like).enumerate() {
                    (p.on, p.shares) = self.barber.anchors[like as usize];
                    if like as usize != n {
                        // Some are held from far outside their triangle, which only does for the
                        // place it was made for: any other would fly off with a small change.
                        let on = p.shares.max(Vec3::ZERO);
                        p.shares = on / on.element_sum();
                    }
                    p.off = (at - (0..3).map(|i| base[p.on[i]] * p.shares[i]).sum::<Vec3>()) / size;
                }
                self.styled = *to;
                return false;
            }
            self.places.iter_mut().zip(at.iter().zip(&now)).for_each(|(p, (to, now))| p.off += (*to - *now) / size);
        }
        self.styled = *to;
        false
    }

    /// Where each place is on the packed body, and how its offsets are scaled there.
    fn as_made(&self) -> (Vec<Vec3>, Vec3) {
        let base = &Body::get().base;
        let size: Vec3 = std::array::from_fn(|k| {
            let (a, b, was) = self.item.scale[k];
            if was == 0.0 { 1.0 } else { (base[a][k] - base[b][k]).abs() / was }
        })
        .into();
        (self.places.iter().map(|p| (0..3).map(|i| base[p.on[i]] * p.shares[i]).sum::<Vec3>() + p.off * size).collect(), size)
    }

    /// A shorter hem: how much of its height is cut off.
    fn crop(&self) -> f32 {
        if self.slot() == "shoes" { 0.0 } else { (-self.length()).max(0.0) * 0.33 }
    }

    /// Cut at the height its fit asks (None: it is whole). Squeezed up instead, its hem would
    /// bunch.
    fn cropped(&self) -> Option<Cropped> {
        let crop = self.crop();
        if crop <= 0.0 {
            return None;
        }
        let (lo, hi) = self.made.iter().zip(&self.trunk).filter(|x| *x.1 > 0.6).fold((f32::MAX, f32::MIN), |(lo, hi), (y, _)| (lo.min(*y), hi.max(*y)));
        let line = lo + (hi - lo) * crop;
        // Not sleeves, which hang lower than some hems.
        let below = |i: u32| self.trunk[self.verts[i as usize]] > 0.5 && self.made[self.verts[i as usize]] < line;
        let mut cut = Cropped { up: Default::default(), left: vec![] };
        for t in self.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|i| below(*i))) {
            cut.left.extend(t);
            for v in t.iter().filter(|v| below(**v)) {
                let on = cut.up.entry(*v).or_default();
                for u in t.iter().filter(|u| !below(**u)) {
                    let (a, b) = (self.made[self.verts[*v as usize]], self.made[self.verts[*u as usize]]);
                    if on.iter().all(|x| x.0 != *u) {
                        on.push((*u, ((line - a) / (b - a).max(1e-6)).clamp(0.0, 1.0)));
                    }
                }
            }
        }
        Some(cut)
    }

    /// Each triangle made four, the new corners where a curve through the old ones would be and
    /// each on the skin nearest to it: cloth of few triangles folds in hard creases otherwise.
    fn split(&mut self) {
        let body = Body::get();
        let (at, size) = self.as_made();
        let mut nrm = vec![Vec3::ZERO; at.len()];
        for t in self.indices.as_chunks::<3>().0 {
            let t = t.map(|i| self.verts[i as usize]);
            let x = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]);
            t.iter().for_each(|v| nrm[*v] += x);
        }
        nrm.iter_mut().for_each(|n| *n = n.normalize_or_zero());
        let skin = &body.parts[0];
        let skin: Vec<([usize; 3], Vec3, Vec3)> = (body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter())
            .map(|t| {
                let on = t.map(|i| body.verts[i as usize] as usize);
                let [a, b, c] = on.map(|v| body.base[v]);
                (on, (a + b + c) / 3.0, (b - a).cross(c - a).normalize_or_zero())
            })
            .collect();
        // By the two places, and the two corners, a new one is between.
        let (mut places, mut corners) = (std::collections::HashMap::new(), std::collections::HashMap::new());
        let mut out = Vec::with_capacity(self.indices.len() * 4);
        for t in std::mem::take(&mut self.indices).as_chunks::<3>().0 {
            let mid = [(0, 1), (1, 2), (2, 0)].map(|(i, j)| {
                let (a, b) = (t[i].min(t[j]), t[i].max(t[j]));
                *corners.entry((a, b)).or_insert_with(|| {
                    let (p, q) = (self.verts[a as usize], self.verts[b as usize]);
                    let place = *places.entry((p.min(q), p.max(q))).or_insert_with(|| {
                        let m = (at[p] + at[q]) / 2.0;
                        let down = |v: usize| nrm[v] * (m - at[v]).dot(nrm[v]);
                        let m = m - (down(p) + down(q)) * 0.375;
                        let out = nrm[p] + nrm[q];
                        // Facing the way it does, so not the other leg's.
                        let (on, ..) = skin.iter().filter(|s| s.2.dot(out) > 0.0).min_by(|a, b| a.1.distance_squared(m).total_cmp(&b.1.distance_squared(m))).expect("the body has skin");
                        let [a, b, c] = on.map(|v| body.base[v]);
                        // Where on it, or at its nearest edge.
                        let n = (b - a).cross(c - a);
                        let share = |x: Vec3, y: Vec3| ((y - x).cross(m - x).dot(n) / n.length_squared()).max(0.0);
                        let shares = Vec3::new(share(b, c), share(c, a), share(a, b));
                        let shares = shares / shares.element_sum();
                        let foot = a * shares.x + b * shares.y + c * shares.z;
                        self.places.push(Place { on: *on, shares, off: (m - foot) / size });
                        let near = [p, q].map(|v| self.near[v]).into_iter().min_by_key(|n| n.1).unwrap();
                        self.near.push(near);
                        self.trunk.push((self.trunk[p] + self.trunk[q]) / 2.0);
                        self.places.len() - 1
                    });
                    self.verts.push(place);
                    self.uv.push((self.uv[a as usize] + self.uv[b as usize]) / 2.0);
                    self.verts.len() as u32 - 1
                })
            });
            let ([a, b, c], [ab, bc, ca]) = (*t, mid);
            out.extend([a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca]);
        }
        self.indices = out;
        self.group *= 4;
    }

    /// How far off the body its outer side lies there (boots have a lining too).
    fn stands_off(&self, there: &[bool]) -> usize {
        let mut off: Vec<usize> = self.near.iter().filter(|n| there[n.0]).map(|n| n.1).collect();
        off.sort_unstable();
        off.get(off.len() * 4 / 5).copied().unwrap_or(0)
    }

    /// Whether it is worn over `other` where both cover the body: tops over bottoms; of
    /// trousers and boots, the one further from the leg.
    pub(crate) fn over(&self, other: &Piece, bodies: usize) -> bool {
        let rank = |p: &Piece| match p.slot() {
            "top" => 2,
            "bottom" | "whole" | "shoes" => 1,
            _ => 0,
        };
        if rank(self).min(rank(other)) == 0 || rank(self) != rank(other) {
            return rank(self) > rank(other) && rank(other) > 0;
        }
        let mut both = vec![false; bodies];
        let theirs: std::collections::HashSet<_> = other.hides.iter().collect();
        self.hides.iter().filter(|v| theirs.contains(v)).for_each(|v| both[*v] = true);
        let (a, b) = (self.stands_off(&both), other.stands_off(&both));
        // Never each over the other.
        a > b || (a == b && self.slot() < other.slot())
    }

    /// How many of its places are on the scalp, for hair that is grown; the rest are on the skin.
    fn on_scalp(&self) -> usize {
        self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()).map_or(self.places.len(), |c| c.strips().skin)
    }

    /// All its triangles, also those that aren't drawn.
    pub(crate) fn all(&self) -> &[u32] {
        &self.indices
    }

    /// Whether a corner of it is of a hair that grows on the face or the body.
    pub(crate) fn is_beard(&self, corner: usize) -> bool {
        self.verts.get(corner).is_some_and(|v| *v >= self.on_scalp())
    }

    /// Whether any of it is.
    pub(crate) fn has_beard(&self) -> bool {
        self.item.is_grown() && self.on_scalp() < self.places.len()
    }

    /// Where on the packed body the hair each of its corners is of grows, if it is a beard's.
    pub(crate) fn beard_roots(&self) -> Vec<Option<Vec3>> {
        let base = &Body::get().base;
        let scalp = self.on_scalp();
        self.verts.iter().map(|v| (*v >= scalp).then(|| { let p = &self.places[*v]; (0..3).map(|i| base[p.on[i]] * p.shares[i]).sum() })).collect()
    }

    /// Where each of its corners is on the packed body.
    pub(crate) fn on_packed(&self) -> Vec<Vec3> {
        let base = &Body::get().base;
        self.verts.iter().map(|v| { let p = &self.places[*v]; (0..3).map(|i| base[p.on[i]] * p.shares[i]).sum::<Vec3>() + p.off }).collect()
    }

    /// Hair on skin nobody sees isn't drawn (`hidden`: the body's positions).
    pub(crate) fn shave(&self, hidden: &[bool], prim: &mut Prim) {
        let scalp = self.on_scalp();
        if self.item.is_grown() && scalp < self.places.len() {
            prim.indices = prim.indices.as_chunks::<3>().0.iter().filter(|t| { let p = self.verts[t[0] as usize]; p < scalp || !self.places[p].on.iter().any(|v| hidden[*v]) }).flatten().copied().collect();
        }
    }

    /// Whether it is hair that hangs in one sheet.
    pub(crate) fn is_sheet(&self) -> bool {
        self.barber.grown.as_ref().is_some_and(crate::grown::Style::is_sheet)
    }

    /// Long hair in one sheet, laid over what is worn (`over`) and the skin: before the chest or
    /// behind the back, no part of it in them.
    pub(crate) fn drape_over(&self, over: &[&Prim], skin: (f32, &Under), prim: &mut Prim) {
        /// How fine, and how fast it may come in again beside or over what it lies on.
        const CELL: f32 = 0.01;
        const STEEP: f32 = 1.3;
        const WIDE: usize = 41;
        let Some(stands) = self.barber.grown.as_ref().and_then(|s| crate::grown::stands(s, &self.first, &self.barber.comes)) else { return };
        let low = prim.positions.iter().map(|p| p.y).fold(f32::MAX, f32::min) - 0.03;
        let high = ((prim.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max) - low) / CELL) as usize + 2;
        let from = Vec2::new(-(WIDE as f32 - 1.0) * 0.5 * CELL, low);
        // How far forward and how far back what is there reaches: the trunk, not the head or arms.
        let mut reach = [1.0f32, -1.0].map(|way| (way, vec![f32::MIN; WIDE * high]));
        let body = Body::get();
        let not: Vec<bool> = body.joints.iter().map(|j| ["Head", "Arm", "Hand"].iter().any(|n| j.name.contains(n))).collect();
        for p in over {
            let (joints, weights) = (p.joints.as_ref().unwrap(), p.weights.as_ref().unwrap());
            let aside = |v: usize| joints[v].iter().zip(weights[v].to_array()).filter(|x| not.get(*x.0 as usize) == Some(&true)).map(|x| x.1).sum::<f32>() > 0.6;
            for t in p.indices.as_chunks::<3>().0 {
                let t = t.map(|i| i as usize);
                if t.iter().any(|v| aside(*v)) {
                    continue;
                }
                let at = t.map(|v| p.positions[v]);
                let q = at.map(|p| (p.truncate() - from) / CELL);
                let area = (q[1] - q[0]).perp_dot(q[2] - q[0]);
                let (lo, hi) = (q[0].min(q[1]).min(q[2]).floor().max(Vec2::ZERO), q[0].max(q[1]).max(q[2]).ceil().min(Vec2::new(WIDE as f32 - 1.0, high as f32 - 1.0)));
                if area.abs() < 1e-9 || lo.x > hi.x || lo.y > hi.y {
                    continue;
                }
                for y in lo.y as usize..=hi.y as usize {
                    for x in lo.x as usize..=hi.x as usize {
                        let c = Vec2::new(x as f32, y as f32);
                        let k = [0, 1, 2].map(|k| (q[(k + 1) % 3] - c).perp_dot(q[(k + 2) % 3] - c) / area);
                        if k.iter().all(|v| *v >= -0.05) {
                            let z = (0..3).map(|i| at[i].z * k[i]).sum::<f32>();
                            reach.iter_mut().for_each(|(way, all)| all[y * WIDE + x] = all[y * WIDE + x].max(z * *way));
                        }
                    }
                }
            }
        }
        for (_, all) in &mut reach {
            for _ in 0..2 {
                for y in 0..high {
                    for x in 0..WIDE {
                        let near = [(x > 0).then(|| y * WIDE + x - 1), (y > 0).then(|| (y - 1) * WIDE + x)];
                        all[y * WIDE + x] = near.into_iter().flatten().map(|i| all[i] - STEEP * CELL).fold(all[y * WIDE + x], f32::max);
                    }
                }
                for y in (0..high).rev() {
                    for x in (0..WIDE).rev() {
                        let near = [(x + 1 < WIDE).then(|| y * WIDE + x + 1), (y + 1 < high).then(|| (y + 1) * WIDE + x)];
                        all[y * WIDE + x] = near.into_iter().flatten().map(|i| all[i] - STEEP * CELL).fold(all[y * WIDE + x], f32::max);
                    }
                }
            }
        }
        let mut moved = false;
        // Outside the ears, the jaw and the neck, which a cartoon may have wider than its head: how
        // far those reach each way round, by height.
        const ROUND: usize = 72;
        let (middle, skin) = skin;
        let floor = skin.at.iter().map(|p| p.0.y).fold(f32::MAX, f32::min);
        let tall = (skin.at.iter().map(|p| p.0.y).fold(floor, f32::max) - floor) / CELL;
        let tall = tall as usize + 2;
        let cell = |p: Vec3| ((p.x.atan2(p.z - middle) / std::f32::consts::TAU + 0.5) * ROUND as f32, (p.y - floor) / CELL);
        let mut wide = vec![0f32; ROUND * tall];
        for (p, _) in &skin.at {
            let (a, y) = cell(*p);
            let at = &mut wide[y as usize * ROUND + a as usize % ROUND];
            *at = at.max(p.x.hypot(p.z - middle));
        }
        // Eased, so that hair comes over an ear and not round it.
        for _ in 0..4 {
            let was = wide.clone();
            for (i, w) in wide.iter_mut().enumerate() {
                let (y, a) = (i / ROUND, i % ROUND);
                let near = [Some(y * ROUND + (a + 1) % ROUND), Some(y * ROUND + (a + ROUND - 1) % ROUND), (y > 0).then(|| i - ROUND), (y + 1 < tall).then(|| i + ROUND)];
                *w = near.into_iter().flatten().map(|j| was[j] - 0.004).fold(*w, f32::max);
            }
        }
        for (p, v) in prim.positions.iter_mut().zip(&self.verts) {
            let low = crate::hairdo::smooth(-0.3, 0.2, crate::hairdo::MIDDLE.y - self.first[*v].y);
            let (a, y) = cell(*p);
            if low <= 0.0 || y < 0.0 || y as usize >= tall {
                continue;
            }
            let far = p.x.hypot(p.z - middle);
            let by = (wide[y as usize * ROUND + a as usize % ROUND] + 0.007 + stands[*v] * 0.05 - far) * low;
            if by > 0.0 && far > 1e-3 {
                (p.x, p.z) = (p.x * (1.0 + by / far), middle + (p.z - middle) * (1.0 + by / far));
                moved = true;
            }
        }
        for (p, v) in prim.positions.iter_mut().zip(&self.verts) {
            // What is still on the head stays on it.
            let hangs = crate::hairdo::smooth(0.55, 1.1, crate::hairdo::MIDDLE.y - self.first[*v].y);
            let (way, all) = &reach[usize::from(self.barber.comes[*v].abs() > crate::grown::BEHIND)];
            let q = ((p.truncate() - from) / CELL).clamp(Vec2::ZERO, Vec2::new(WIDE as f32 - 1.01, high as f32 - 1.01));
            let i = q.y as usize * WIDE + q.x as usize;
            let to = [all[i], all[i + 1], all[i + WIDE], all[i + WIDE + 1]].into_iter().fold(f32::MIN, f32::max) + 0.007 + stands[*v] * 0.1;
            let by = (to - p.z * way).max(0.0) * hangs;
            if by > 0.0 && by < 0.4 {
                p.z += by * way;
                moved = true;
            }
        }
        if moved {
            let mut out = vec![Vec3::ZERO; self.first.len()];
            for t in self.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| prim.positions[i as usize]);
                t.iter().for_each(|i| out[self.verts[*i as usize]] += (b - a).cross(c - a));
            }
            prim.normals = Some(self.verts.iter().map(|v| out[*v].normalize_or(Vec3::Y)).collect());
        }
    }

    /// Its triangles but those under another of `all`.
    pub(crate) fn seen(&self, all: &[Piece]) -> Vec<u32> {
        if self.near.is_empty() {
            return self.indices.clone();
        }
        let body = crate::data::Body::get();
        let bodies = body.base.len();
        let mut under = vec![false; bodies];
        all.iter().filter(|o| !std::ptr::eq(*o, self) && o.over(self, bodies)).flat_map(|o| o.hides()).for_each(|v| under[v] = true);
        // Skin is hidden only well away from a hem, as it can be seen past it. Cloth under
        // cloth goes to nearer the edge.
        let last = under.clone();
        for t in body.indices.as_chunks::<3>().0 {
            let t = t.map(|i| body.verts[i as usize] as usize);
            if t.iter().any(|v| last[*v]) {
                t.iter().for_each(|v| under[*v] = true);
            }
        }
        let gone: Vec<bool> = self.near.iter().map(|n| under[n.0]).collect();
        // Those split go by what they were, or a waistband would be gone right up to the hem.
        let seen = self.indices.chunks(self.group).filter(|t| !t.iter().all(|i| gone[self.verts[*i as usize]])).flatten().copied();
        let Some(cut) = self.cropped() else { return seen.collect() };
        let left: std::collections::HashSet<[u32; 3]> = cut.left.as_chunks::<3>().0.iter().copied().collect();
        seen.collect::<Vec<u32>>().as_chunks::<3>().0.iter().filter(|t| left.contains(*t)).flatten().copied().collect()
    }

    /// Its picture made to look drawn: cloth and hair shaded by their shape and their grain
    /// brushed out, hems inked, and brows and lashes solid strokes.
    pub(crate) fn drawn(&self, from: Texture, prim: &Prim, painted: f32, ink: f32, short: f32) -> Texture {
        let (w, h, mut px) = from.levels.into_iter().next().unwrap();
        let n = w as usize;
        if w != h {
            return Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap());
        }
        if self.slot() == "brows" && self.item.is_made() {
            return Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap());
        }
        if matches!(self.slot(), "brows" | "lashes") {
            // Hairs run together into one stroke.
            let alpha = image::GrayImage::from_fn(w, h, |x, y| image::Luma([px[((y * w + x) * 4 + 3) as usize]]));
            let soft = image::imageops::blur(&alpha, n as f32 / if self.slot() == "brows" { 90.0 } else { 200.0 });
            let (lo, hi) = if self.slot() == "brows" { (0.2, 0.38) } else { (0.16, 0.4) };
            // Lower lashes are left out, as a brush would: the line of the lid is enough.
            let low = self.lower(prim, n);
            // Lashes painted as one line stand off the lid less: a line with a wing, not hairs.
            let mut tall = vec![0f32; 0];
            if short > 0.0 && self.slot() == "lashes" {
                let far: Vec<f32> = self.places.iter().map(|p| p.off.length()).collect();
                let most = far.iter().copied().fold(0.0, f32::max);
                let far: Vec<f32> = self.verts.iter().map(|v| far[*v] / most).collect();
                tall = paint::spread(&self.uv, &self.indices, &far, n);
            }
            for (p, a) in px.as_chunks_mut::<4>().0.iter_mut().zip(soft.pixels()) {
                let k = ((a[0] as f32 / 255.0 - lo) / (hi - lo)).clamp(0.0, 1.0);
                p[3] = (p[3] as f32 * (1.0 - ink) + (k * 255.0).max(p[3] as f32) * ink) as u8;
            }
            for (p, low) in px.as_chunks_mut::<4>().0.iter_mut().zip(low) {
                p[3] = (p[3] as f32 * (1.0 - low.clamp(0.0, 1.0) * ink)) as u8;
            }
            for (p, tall) in px.as_chunks_mut::<4>().0.iter_mut().zip(tall) {
                let left = 1.0 - 1.15 * short.min(1.0);
                p[3] = (p[3] as f32 * ((left - tall) / 0.12 + 0.5).clamp(0.0, 1.0)) as u8;
            }
            return Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap());
        }
        // Where each vertex's place is, one for all that share it.
        let mut at = vec![Vec3::ZERO; self.sewn.as_ref().map_or(self.places.len(), |g| g.at.len())];
        self.verts.iter().zip(&prim.positions).for_each(|(v, p)| at[*v] = *p);
        if painted > 0.0 {
            // What Wundur makes has its weave left out already.
            let soft = if self.finish.is_some() { px.clone() } else { paint::brushed(&px, n, 5, 34.0) };
            let tris: Vec<[usize; 3]> = self.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| self.verts[i as usize])).collect();
            let form = paint::form(&at, &tris);
            // Cloth lies over the body's small hollows: they show less than on skin.
            let deep = if is_clothes(self.slot()) { 0.55 } else { 1.0 };
            let values: Vec<f32> = self.verts.iter().map(|v| form[*v].max(form[*v] * deep)).collect();
            let form = paint::spread(&self.uv, &self.indices, &values, n);
            for ((p, s), f) in px.as_chunks_mut::<4>().0.iter_mut().zip(soft.as_chunks::<4>().0).zip(&form) {
                let left = paint::shaded(*f, painted, false);
                // Cloth's shade is cooler than skin's: the same depth, less red.
                let grey = (left[0] + left[1] + left[2]) / 3.0;
                for c in 0..3 {
                    let soft = p[c] as f32 * (1.0 - painted) + s[c] as f32 * painted;
                    p[c] = (soft * (grey * 0.75 + left[c] * 0.25)).min(255.0) as u8;
                }
            }
        }
        if ink > 0.0 && is_clothes(self.slot()) {
            let hems = paint::hems(&self.verts, &self.indices);
            // A line as wide everywhere, however its picture is stretched over it there.
            let tall = |a: Vec3, b: Vec3, c: Vec3| (b - a).cross(c - a).length() / (b - a).length().max(1e-6);
            let hems: Vec<([u32; 2], f32)> = hems
                .into_iter()
                .map(|[a, b, c]| {
                    let there = [a, b, c].map(|i| at[self.verts[i as usize]]);
                    let here = [a, b, c].map(|i| (self.uv[i as usize] * n as f32).extend(0.0));
                    let k = tall(here[0], here[1], here[2]) / tall(there[0], there[1], there[2]).max(1e-4);
                    ([a, b], (k * 0.0035).min(n as f32 / 40.0))
                })
                .collect();
            for (p, k) in px.as_chunks_mut::<4>().0.iter_mut().zip(paint::lines(&self.uv, &hems, n)) {
                (0..3).for_each(|c| p[c] = (p[c] as f32 * (1.0 - k * ink * 0.75)) as u8);
            }
        }
        Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
    }

    /// Where its picture is of the lower lashes: the loose pieces that lie lowest.
    fn lower(&self, prim: &Prim, n: usize) -> Vec<f32> {
        if self.slot() != "lashes" {
            return vec![0.0; n * n];
        }
        let mut piece: Vec<usize> = (0..self.places.len()).collect();
        fn top(piece: &mut [usize], mut i: usize) -> usize {
            while piece[i] != i {
                piece[i] = piece[piece[i]];
                i = piece[i];
            }
            i
        }
        for t in self.indices.as_chunks::<3>().0 {
            let t = t.map(|i| self.verts[i as usize]);
            for k in 1..3 {
                let (a, b) = (top(&mut piece, t[0]), top(&mut piece, t[k]));
                piece[a] = b;
            }
        }
        let mut y: std::collections::HashMap<usize, (f32, usize)> = Default::default();
        for (v, p) in self.verts.iter().zip(&prim.positions) {
            let e = y.entry(top(&mut piece, *v)).or_default();
            *e = (e.0 + p.y, e.1 + 1);
        }
        let middle = prim.positions.iter().map(|p| p.y).sum::<f32>() / prim.positions.len().max(1) as f32;
        let values: Vec<f32> = self.verts.iter().map(|v| { let e = y[&top(&mut piece, *v)]; if e.0 / (e.1 as f32) < middle - 0.001 { 1.0 } else { 0.0 } }).collect();
        paint::spread(&self.uv, &self.indices, &values, n)
    }

    /// The lashes' roots as lines on the body's picture, in shares of it: from edge to edge of
    /// the lids.
    pub(crate) fn roots(&self, body: &Body) -> (Vec<Vec2>, Vec<[u32; 2]>) {
        let mut laid = vec![Vec2::ZERO; body.base.len()];
        body.verts.iter().zip(&body.uv).for_each(|(v, uv)| laid[*v as usize] = *uv);
        let mut far: Vec<f32> = self.places.iter().map(|p| p.off.length()).collect();
        let on: Vec<Vec2> = self.places.iter().map(|p| (0..3).map(|i| laid[p.on[i]] * p.shares[i]).sum()).collect();
        let each = far.clone();
        far.sort_by(f32::total_cmp);
        let near = far[far.len() / 4];
        let mut out = vec![];
        for t in self.indices.as_chunks::<3>().0 {
            for i in 0..3 {
                let (a, b) = (self.verts[t[i] as usize], self.verts[t[(i + 1) % 3] as usize]);
                if each[a].max(each[b]) <= near && on[a].distance(on[b]) < 0.02 {
                    out.push([a as u32, b as u32]);
                }
            }
        }
        (on, out)
    }

    /// Its triangles as it lies on the packed body, in metres.
    pub(crate) fn at_first(&self) -> Vec<[Vec3; 3]> {
        let base = &Body::get().base;
        let at: Vec<Vec3> = self.places.iter().map(|p| ((0..3).map(|i| base[p.on[i]] * p.shares[i]).sum::<Vec3>() + p.off) * 0.1).collect();
        self.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| at[self.verts[i as usize]])).collect()
    }

    pub(crate) fn slot(&self) -> &'static str {
        &self.item.slot
    }

    pub(crate) fn uv(&self) -> &[Vec2] {
        &self.uv
    }

    /// What it draws, before it is fitted.
    pub(crate) fn prim(&self, material: usize) -> Prim {
        let mut held: Vec<_> = self.places.iter().map(|p| held(p.on.into_iter().zip(p.shares.to_array()))).collect();
        if self.item.is_grown() {
            let scalp = self.on_scalp();
            let skin = held.split_off(scalp.min(held.len()));
            held = self.barber.rig.as_ref().map_or_else(|| self.first.iter().map(|p| crate::grown::held(*p)).collect(), |r| r.held.clone());
            held.truncate(scalp);
            held.extend(skin);
        } else if let Some(rig) = &self.barber.rig {
            held = rig.held.clone();
        }
        // Less light gets to hair under other hair.
        let open = self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()).map(|c| c.strips().open.iter().map(|o| wundur_render::glam::Vec4::new(*o, *o, *o, 1.0)).collect());
        Prim {
            positions: vec![Vec3::ZERO; self.verts.len()],
            normals: Some(vec![Vec3::Y; self.verts.len()]),
            uv0: Some(self.barber.sheet.as_ref().map_or(&self.uv, |s| &s.uv).clone()),
            uv1: self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()).filter(|c| c.fine > 0.0).map(|c| { let mut d = c.strips().deep.clone(); d.resize(self.verts.len(), Vec2::new(1.0, 0.5)); d }),
            colors: open,
            joints: Some(self.verts.iter().map(|v| held[*v].0).collect()),
            weights: Some(self.verts.iter().map(|v| held[*v].1).collect()),
            indices: self.indices.clone(),
            material: Some(material),
            shapes: vec![],
            told: vec![],
        }
    }

    /// The bones it hangs from, as it lies now.
    pub(crate) fn strung(&self, prim: &Prim) -> Option<Vec<crate::swing::Bone>> {
        let rig = self.barber.rig.as_ref()?;
        let mut at = vec![Vec3::ZERO; self.places.len()];
        self.verts.iter().zip(&prim.positions).for_each(|(v, p)| at[*v] = *p);
        Some(rig.bones(&at))
    }

    pub(crate) fn id(&self) -> &'static str {
        &self.item.id
    }

    pub(crate) fn is_undercut(&self) -> bool {
        self.item.is_undercut()
    }

    pub(crate) fn is_grown(&self) -> bool {
        self.item.is_grown()
    }

    /// Have all of it drawn, whatever else is worn.
    pub(crate) fn show_all(&mut self) {
        self.shown = self.indices.clone();
    }

    /// Its locks, where it is long hair of single strands.
    pub(crate) fn hanging(&self) -> (Vec<crate::settle::Lock>, crate::settle::Fibre) {
        let cut = self.barber.grown.as_ref().and_then(|g| g.groom.as_ref());
        cut.map_or((vec![], crate::settle::Fibre { heft: 1.0, stiff: 1.0, thick: 0.022 }), |c| (c.strips().locks.clone(), c.fibre()))
    }

    /// Which of the places of hair of single strands are of solid things (its cap, spikes and puffs):
    /// the rest is cards, in pairs of places across each.
    pub(crate) fn solids(&self) -> Option<[std::ops::Range<usize>; 3]> {
        let cut = self.barber.grown.as_ref().filter(|g| g.real > 0.0)?.groom.as_ref()?;
        Some([0..crate::groom::CAPPED, cut.strips().spikes.clone(), cut.strips().bodies.clone()])
    }

    /// How far its hair is lit in painted tones.
    pub(crate) fn toned(&self) -> f32 {
        self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()).filter(|c| c.fine > 0.0).map_or(0.0, |c| c.toned)
    }

    /// How far lashes are as metal is, in a look this painted: what isn't has a grey sheen where light
    /// falls on it, and dark ones stay dark, those drawn most of all. Never quite all the way: what
    /// reads a file takes a metal without a picture of where it is one for a mistake.
    pub(crate) fn sheenless(&self, painted: f32) -> f32 {
        let light = self.color.map_or(1.0, |Color(c)| c.into_iter().map(|c| (c as f32 / 255.0).powf(2.2)).sum::<f32>() / 3.0);
        (1.0 - crate::hairdo::smooth(0.02, 0.2, light)) * (0.5 + 0.39 * painted)
    }

    /// Its places that are of single hairs.
    pub(crate) fn singles(&self) -> Vec<std::ops::Range<usize>> {
        let Some(c) = self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()) else { return vec![] };
        c.strips().runs.iter().filter(|r| r.single).map(|r| r.first..r.first + r.rows * 2).collect()
    }

    /// Which of its places are where a strip of hair begins at the hairline (none, if it isn't made of strips).
    pub(crate) fn hairline(&self) -> Vec<bool> {
        let Some(c) = self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()) else { return vec![] };
        let (strips, mut at) = (c.strips(), vec![false; self.verts.len()]);
        for run in &strips.runs {
            let (az, el) = crate::hairdo::round(strips.made.at[run.first]);
            if (-4.0..8.0).contains(&(el - crate::grown::first(az))) {
                at[run.first..run.first + 2].fill(true);
            }
        }
        at
    }

    /// What a game is told of its hair ([`crate::groom::told`]).
    pub(crate) fn told(&self) -> Option<Vec<Vec<Vec2>>> {
        let c = self.barber.grown.as_ref()?.groom.as_ref()?;
        Some(crate::groom::told(c).into_iter().map(|mut t| { t.resize(self.verts.len(), Vec2::ZERO); t }).collect())
    }

    /// Whether it is hair of single strands.
    fn is_real(&self) -> bool {
        self.barber.grown.as_ref().is_some_and(|g| g.real > 0.0)
    }

    pub(crate) fn roughness(&self) -> f32 {
        match self.slot() {
            // In its picture.
            _ if self.finish.is_some() => 1.0,
            "eyes" => 0.12,
            crate::mouth::SLOT => 1.0,
            crate::wet::SLOT => 0.06,
            crate::growths::HORNS => 0.42,
            crate::growths::TAIL => 0.7,
            // Solid locks show their shape better less glossy.
            "hair" if self.is_real() => 0.78 - 0.5 * self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()).map_or(0.0, |c| c.slick()),
            "hair" if self.item.is_made() => 0.86,
            "hair" | "shoes" => 0.62,
            _ => 0.94,
        }
    }

    /// Its pictures when Wundur makes them, for a look this painted: its colour and how rough
    /// it is.
    pub(crate) fn finished(&self, finish: &Finish, painted: f32, relieved: bool) -> ([Texture; 2], Option<Texture>) {
        let color = self.color.unwrap_or_else(|| fabric::usual_color(finish.material, self.slot()));
        let sheet = self.sewn.as_ref().filter(|_| fabric::placed(finish, self.slot()) || fabric::is_sewn(finish, self.trims())).map(|g| {
            fabric::Sheet { uv: &self.uv, indices: &self.indices, at: fabric::places(g, self.slot()) }
        });
        fabric::finish(finish, color, (self.slot(), &self.item.id), sheet.as_ref(), painted, self.trims(), self.sewn.as_ref(), relieved)
    }

    /// Whether it has holes or ragged hems.
    pub(crate) fn is_torn(&self) -> bool {
        self.finish.is_some_and(|f| fabric::is_torn(&f, self.slot()))
    }

    /// What isn't covered by it although it lies over it: what is at its holes.
    pub(crate) fn gaps(&self) -> Gaps {
        const NEAR: f32 = 0.075;
        let mut by = std::collections::HashMap::<_, Vec<Vec3>>::new();
        if let Some((f, g)) = self.finish.as_ref().zip(self.sewn.as_ref()) {
            fabric::gaps(f, self.slot(), g).into_iter().for_each(|p| by.entry((p / NEAR).floor().as_ivec3().to_array()).or_default().push(p));
        }
        Gaps { near: NEAR, by }
    }

    /// Its picture with creases drawn in ink on its collar and down its front.
    pub(crate) fn creased(&self, from: Texture, much: f32) -> Texture {
        let Some(g) = self.sewn.as_ref().filter(|_| much > 0.0 && matches!(self.slot(), "top" | "outer" | "whole")) else { return from };
        let (w, h, mut px) = from.levels.into_iter().next().unwrap();
        fabric::crease(&mut px, &fabric::Sheet { uv: &self.uv, indices: &self.indices, at: fabric::places(g, self.slot()) }, self.trims(), much);
        Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
    }

    /// Whether it hangs round both legs together.
    pub(crate) fn is_skirt(&self) -> bool {
        Cut::is_skirt(&self.item.id)
    }

    /// What is sewn on it that is drawn otherwise: what closes it, whether it is open, and
    /// whether its hem and cuffs are ribbed.
    pub(crate) fn trims(&self) -> fabric::Trims {
        self.cut.map_or_else(Default::default, |c| fabric::Trims { front: c.front, open: c.open, ribbed: c.is_ribbed(&self.item.id), cuff: c.cuff, tucked: c.tucked, pockets: c.pockets, cargo: c.cargo, laces: c.laces, zoom: self.sewn.as_ref().map_or(0.0, |g| if g.zoom < 1.0 { g.zoom } else { 0.0 }) })
    }

    /// What those depend on beside its finish, its colour and the look.
    pub(crate) fn laid(&self, finish: &Finish, drawn: bool) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        if drawn || fabric::placed(finish, self.slot()) || fabric::is_sewn(finish, self.trims()) || self.sewn.as_ref().is_some_and(|g| g.fine.is_some()) {
            self.uv.iter().for_each(|v| v.to_array().map(f32::to_bits).hash(&mut h));
            self.sewn.iter().flat_map(|g| &g.at).for_each(|v| v.to_array().map(f32::to_bits).hash(&mut h));
        }
        h.finish()
    }

    /// `image`: its picture; after it its relief and how rough it is, if it has any.
    pub(crate) fn material(&self, image: usize) -> Material {
        if self.slot() == crate::wet::SLOT {
            return crate::wet::material(image);
        }
        if self.slot() == crate::gear::LENSES {
            return crate::gear::glass(&self.cut.unwrap_or_default(), self.color);
        }
        let clothes = is_clothes(&self.item.slot);
        // What Wundur makes has its colour in its picture.
        let grey = self.barber.grey.is_any();
        let tint = self.color.filter(|_| self.slot() != "eyes" && self.finish.is_none() && !grey);
        let tex = TexRef { image: Some(image), tex_coord: 0, wrap: [if clothes { 10497 } else { 33071 }; 2], nearest: false, mipmaps: true, transform: None, amount: 1.0 };
        let linear = |c: u8| (c as f32 / 255.0 * LIGHTEST).powf(2.2);
        Material {
            name: self.item.id.clone(),
            lit: match self.barber.grown.as_ref().and_then(|s| s.groom.as_ref()) {
                Some(c) if c.fine > 0.0 && c.toned > 0.0 => wundur_render::gltf::Lit::Toned,
                Some(c) if c.fine > 0.0 => wundur_render::gltf::Lit::Strands,
                Some(_) => wundur_render::gltf::Lit::Hair,
                None => Default::default(),
            },
            base: (tint.map_or(Vec4::ONE, |Color([r, g, b])| Vec4::new(linear(r), linear(g), linear(b), 1.0)) * if grey { 1.0 } else { self.room().powf(2.2) }).with_w(1.0),
            normal_tex: self.has_relief().then(|| TexRef { image: Some(image + 1), ..tex.clone() }),
            mr_tex: (self.finish.is_some() || self.slot() == crate::mouth::SLOT).then(|| TexRef { image: Some(image + 2), ..tex.clone() }),
            occlusion_tex: (self.slot() == crate::mouth::SLOT).then(|| TexRef { image: Some(image + 2), ..tex.clone() }),
            base_tex: Some(tex),
            roughness: self.roughness(),
            // Its picture says where it is metal.
            metallic: if matches!(self.slot(), crate::gear::EYEWEAR | crate::mouth::SLOT) { 1.0 } else { self.toned() },
            alpha: match self.slot() {
                // Fading out all the way, without a step.
                "brows" if self.styled.brows.soft > 0.0 || self.item.is_made() && self.styled.brows.hairs > 0.0 => Alpha::Soft(0.995),
                "eyes" | crate::mouth::SLOT | crate::growths::HORNS | crate::growths::TAIL => Alpha::Opaque,
                _ if self.is_torn() => Alpha::Mask(0.5),
                _ if self.item.is_made() && !self.item.is_grown() || clothes && self.item.solid == 0 => Alpha::Opaque,
                _ if self.barber.grown.as_ref().is_some_and(|s| s.groom.is_some()) => Alpha::Soft(0.5),
                _ => Alpha::Soft(0.8),
            },
            double_sided: true,
            ..Default::default()
        }
    }

    /// Whether its relief goes with where it lies: folds, seams or pockets, not only its weave.
    pub(crate) fn is_drawn_on(&self) -> bool {
        self.sewn.as_ref().is_some_and(|g| g.fine.is_some()) || self.finish.is_some_and(|f| fabric::is_sewn(&f, self.trims()))
    }

    /// How much darker its picture is than it is to be drawn, for its lightest strands to have
    /// room to be lighter than its colour.
    fn room(&self) -> f32 {
        1.0 + 1.1 * self.strands.max(self.barber.fine)
    }

    /// Its colour and how it is seen through, which some sliders change.
    pub(crate) fn now(&self) -> (Vec4, Alpha) {
        let m = self.material(0);
        (m.base, m.alpha)
    }

    /// Its picture with what is drawn on it by itself: hair's strands, and the brows' inner
    /// ends fading out.
    pub(crate) fn finer(&self, from: Texture) -> Texture {
        if self.slot() != "brows" || self.styled.brows.soft <= 0.0 {
            return self.dressed(self.stranded(from));
        }
        let left = crate::brows::fades(&self.first, self.styled.brows.soft);
        let (w, h, mut px) = from.levels.into_iter().next().unwrap();
        let left = paint::spread(&self.uv, &self.indices, &self.verts.iter().map(|v| left[*v]).collect::<Vec<_>>(), w as usize);
        px.as_chunks_mut::<4>().0.iter_mut().zip(left).for_each(|(p, k)| p[3] = (p[3] as f32 * k.clamp(0.0, 1.0)) as u8);
        Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
    }

    /// Any hair's finer strands, the ink along them, and what of it is grey.
    fn dressed(&self, from: Texture) -> Texture {
        let (fine, grey, [ink, bold]) = (self.barber.fine, self.barber.grey, self.barber.ink);
        // Single strands have theirs drawn with them.
        let ink = if self.is_real() { 0.0 } else { ink };
        if self.slot() != "hair" || fine <= 0.0 && ink <= 0.0 && !grey.is_any() {
            return from;
        }
        let (w, _, mut px) = from.levels.into_iter().next().unwrap();
        let n = w as usize;
        let flow = if let Some(s) = &self.barber.grown {
            crate::grown::strands(s)
        } else if self.item.is_undercut() && self.styled.hair.apart > 0.0 {
            crate::locks::strands(&self.styled.hair)
        } else if self.item.is_undercut() {
            self.across(n)
        } else {
            let made = if self.first.is_empty() { self.as_made().0 } else { self.first.clone() };
            let (across, along): (Vec<f32>, Vec<f32>) = self.locks().flow(&made, &self.verts, &self.uv).into_iter().unzip();
            paint::spread(&self.uv, &self.indices, &across, n).into_iter().zip(paint::spread(&self.uv, &self.indices, &along, n)).collect()
        };
        if fine > 0.0 {
            for (p, (a, b)) in px.as_chunks_mut::<4>().0.iter_mut().zip(&flow) {
                let k = if a.is_finite() && b.is_finite() { crate::hairdo::strand(*a, *b, fine) } else { 1.0 } / self.room();
                (0..3).for_each(|c| p[c] = (p[c] as f32 * k).min(255.0) as u8);
            }
        }
        if ink > 0.0 {
            // The undercut's locks are few, and their strands broad.
            let finer = if self.item.is_undercut() { 1.4 } else { 1.0 };
            for (p, (a, b)) in px.as_chunks_mut::<4>().0.iter_mut().zip(&flow).filter(|x| x.1.0.is_finite() && x.1.1.is_finite()) {
                let k = 1.0 - 0.86 * ink * crate::hairdo::inked(*a * finer, *b, bold);
                (0..3).for_each(|c| p[c] = (p[c] as f32 * k) as u8);
            }
        }
        let mut wide = n;
        if grey.is_any() {
            let color = self.color.map_or(Vec3::splat(255.0), |c| Vec3::from(c.0.map(|c| c as f32)) * LIGHTEST) * self.room();
            // One strand is grey and the next isn't, where they are drawn one by one.
            let flow = match self.barber.grown.as_ref().and_then(|g| g.groom.as_ref()) {
                Some(cut) if grey.salt > 0.0 || grey.is_part() => crate::groom::lots(cut).into_iter().map(|a| (a, 0.0)).collect(),
                _ => flow,
            };
            (px, wide) = barber::greyed(&px, n, color, self.room(), grey, &flow, self.barber.sheet.as_ref().map(|s| (s, self.indices.as_slice())));
        }
        Texture::new(image::RgbaImage::from_raw(wide as u32, wide as u32, px).unwrap())
    }

    /// Lighter and darker strands along the undercut's locks, on its picture.
    fn stranded(&self, from: Texture) -> Texture {
        if self.strands <= 0.0 {
            return from;
        }
        let (w, h, mut px) = from.levels.into_iter().next().unwrap();
        let at = if self.styled.hair.apart > 0.0 { crate::locks::strands(&self.styled.hair) } else { self.across(w as usize) };
        // A varied front has them painted another way, and the rest of the hair with it.
        let variety = self.styled.hair.variety.max(self.styled.hair.sides);
        let shine = if variety > 0.0 { crate::locks::shine(self.strands, &self.styled.hair) } else { vec![] };
        for (i, (p, (across, along))) in px.as_chunks_mut::<4>().0.iter_mut().zip(at).enumerate() {
            let k = crate::hairdo::strand(across, along, self.strands);
            let k = shine.get(i).map_or(k, |to| k + (to - k) * variety) / self.room();
            (0..3).for_each(|c| p[c] = (p[c] as f32 * k).min(255.0) as u8);
        }
        Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
    }

    /// For the solid hair's picture, whose pieces lie any way round: across the strands and
    /// along them by where on the head each pixel is. They run over it from right to left.
    fn across(&self, n: usize) -> Vec<(f32, f32)> {
        let made = self.as_made().0;
        let at = if self.first.is_empty() { &made } else { &self.first };
        let of = |k: usize| paint::spread(&self.uv, &self.indices, &self.verts.iter().map(|v| at[*v][k]).collect::<Vec<_>>(), n);
        let (x, y, z) = (of(0), of(1), of(2));
        (0..n * n).map(|i| {
            // From front to back over the top, and on down the back; a little down to the left.
            let turn = (z[i] - 0.55).atan2(y[i] + 0.3 * x[i] - 5.6);
            let long = y[i] - x[i];
            (turn * 26.0 + 0.5 * (long * 4.0).sin(), long * 1.4)
        }).collect()
    }

    pub(crate) fn picture(&self) -> Texture {
        if self.slot() == crate::mouth::SLOT {
            return crate::mouth::picture(&self.styled.teeth);
        }
        if let Some(s) = &self.barber.grown {
            return Texture::new(crate::grown::picture(s));
        }
        if self.item.is_undercut() && self.styled.hair.apart > 0.0 {
            return Texture::new(crate::locks::picture(&self.styled.hair));
        }
        if self.item.is_made() {
            return Texture::new(if self.item.is_undercut() { crate::hairdo::picture() } else { crate::brows::picture(if self.styled.brows.soft > 0.0 { 256 } else { 16 }, self.styled.brows.hairs) });
        }
        let from = self.item.at + self.item.mesh;
        let img = image::load_from_memory(&WEAR[from..from + self.item.picture]).expect("a packed picture");
        if is_clothes(&self.item.slot) {
            return self.cloth(img.into_rgb8());
        }
        if self.slot() == "eyes" {
            return Texture::new(self.eyes());
        }
        let img = img.into_luma8();
        let n = img.width();
        Texture::new(image::RgbaImage::from_fn(n, n, |x, y| {
            let s = img.get_pixel(x, y)[0];
            image::Rgba([s, s, s, img.get_pixel(x, y + n)[0]])
        }))
    }

    /// How large the iris is on its eye's square of the picture.
    pub(crate) fn iris(&self) -> f32 {
        IRIS * if self.styled.iris > 0.0 { 1.0 + 0.6 * self.styled.iris } else { (1.0 + 0.4 * self.styled.iris).max(0.34) }
    }

    /// The eyes' picture, the iris in the colour chosen.
    pub(crate) fn eyes(&self) -> image::RgbaImage {
        let from = self.item.at + self.item.mesh;
        let mut img = image::load_from_memory(&WEAR[from..from + self.item.picture]).expect("a packed picture").into_rgba8();
        let n = img.height() as f32;
        let iris = self.iris() / IRIS;
        if self.styled.iris != 0.0 {
            // The iris and its pupil larger or smaller, the white round them drawn in or out.
            let k = IRIS * iris;
            let from = img.clone();
            for (x, y, p) in img.enumerate_pixels_mut() {
                let eye = (x as f32 / n).floor();
                let d = Vec2::new((x as f32 + 0.5) / n - eye - 0.5, (y as f32 + 0.5) / n - 0.5);
                let r = d.length();
                if r < 0.499 {
                    let was = if r < k { r / k * IRIS } else { IRIS + (r - k) / (0.5 - k) * (0.5 - IRIS) };
                    let at = (d / r.max(1e-6) * was + Vec2::new(eye + 0.5, 0.5)) * n - Vec2::splat(0.5);
                    if let Some(c) = image::imageops::interpolate_bilinear(&from, at.x.max(0.0), at.y.max(0.0)) {
                        *p = c;
                    }
                }
            }
        }
        let Some(Color(to)) = self.color else { return img };
        let light = |p: &image::Rgba<u8>| (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) / 255.0;
        // How far from the middle of its eye, as a share of the iris.
        let out = |x: u32, y: u32| ((x as f32 + 0.5) % n / n - 0.5).hypot((y as f32 + 0.5) / n - 0.5) / (IRIS * iris);
        let ring: Vec<f32> = img.enumerate_pixels().filter(|(x, y, _)| (0.45..0.85).contains(&out(*x, *y))).map(|(.., p)| light(p)).collect();
        let mid = (ring.iter().sum::<f32>() / ring.len() as f32).max(0.02);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let here = ((1.04 - out(x, y)) / 0.08).clamp(0.0, 1.0);
            let k = light(p) / mid;
            for c in 0..3 {
                p[c] = (p[c] as f32 * (1.0 - here) + (to[c] as f32 * k).min(255.0) * here) as u8;
            }
        }
        img
    }

    /// Its picture with less of what is light and dark on it, by `much`.
    pub(crate) fn plainer(&self, from: Texture, much: f32) -> Texture {
        if much <= 0.0 {
            return from;
        }
        let (w, h, mut px) = from.levels.into_iter().next().unwrap();
        let (sum, all) = px.as_chunks::<4>().0.iter().filter(|p| p[3] > 128).fold(([0u64; 3], 0u64), |(s, n), p| (std::array::from_fn(|c| s[c] + p[c] as u64), n + 1));
        let mean = sum.map(|c| c as f32 / all.max(1) as f32);
        px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| (0..3).for_each(|c| p[c] = (p[c] as f32 + (mean[c] - p[c] as f32) * much) as u8));
        Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
    }

    /// Whether the light shows strands, folds or a weave on it.
    fn has_relief(&self) -> bool {
        self.slot() == "hair" || is_clothes(self.slot()) || crate::growths::is(self.slot())
    }

    /// Its normal map: hair's from its strands, light ones standing out; clothes' as their
    /// author made it, with a weave.
    pub(crate) fn relief(&self) -> Option<Texture> {
        if !self.has_relief() {
            return None;
        }
        if self.finish.is_some() {
            // Drawn with its picture.
            return None;
        }
        if let Some(s) = self.barber.grown.as_ref().filter(|s| s.real > 0.0) {
            if let Some(cut) = &s.groom {
                let mut t = normals(&crate::groom::height(cut), crate::groom::N, 1.2);
                crate::groom::lay_ways(cut, &mut t.levels[0].2);
                return Some(t);
            }
            let px = crate::grown::picture(s);
            let height: Vec<f32> = px.pixels().map(|p| p[0] as f32 / 255.0 * (p[3] as f32 / 255.0)).collect();
            return Some(normals(&height, px.width() as usize, 1.6));
        }
        if self.item.is_made() {
            // Its shape is in the locks themselves.
            return Some(normals(&[0.0; 16], 4, 1.0));
        }
        let from = self.item.at + self.item.mesh;
        let img = image::load_from_memory(&WEAR[from..from + self.item.picture]).expect("a packed picture").into_luma8();
        let n = img.width() as usize;
        let light = img.as_raw();
        if self.slot() == "hair" {
            let height: Vec<f32> = light[..n * n].iter().map(|l| *l as f32 / 255.0).collect();
            return Some(normals(&height, n, 3.0));
        }
        let cloth = self.slot() != "shoes";
        let height: Vec<f32> = (0..n * n).map(|i| light[i] as f32 / 255.0 * 1.2 + if cloth { grain(i % n, i / n) * 0.35 } else { 0.0 }).collect();
        let fine = normals(&height, n, 1.0);
        if self.item.bumps == 0 {
            return Some(fine);
        }
        let at = from + self.item.picture + self.item.solid;
        let made = image::load_from_memory(&WEAR[at..at + self.item.bumps]).expect("a packed relief").into_rgb8();
        let made = image::imageops::resize(&made, n as u32, n as u32, image::imageops::FilterType::Triangle);
        let px = fine.levels[0].2.as_chunks::<4>().0.iter().zip(made.pixels()).flat_map(|(f, m)| {
            let v = |p: [u8; 3]| Vec3::from(p.map(|c| c as f32 / 127.5 - 1.0));
            let (f, m) = (v([f[0], f[1], f[2]]), v(m.0));
            let b = Vec3::new(f.x + m.x, f.y + m.y, (f.z * m.z).max(0.05)).normalize();
            let byte = |c: f32| ((c * 0.5 + 0.5) * 255.0).round() as u8;
            [byte(b.x), byte(b.y), byte(b.z), 255]
        });
        Some(Texture::new(image::RgbaImage::from_raw(n as u32, n as u32, px.collect()).unwrap()))
    }

    /// Clothes in the colours they were made in, or only how light they are to lay a colour on.
    fn cloth(&self, img: image::RgbImage) -> Texture {
        let (w, h) = img.dimensions();
        let at = self.item.at + self.item.mesh + self.item.picture;
        let solid = (self.item.solid > 0).then(|| image::load_from_memory(&WEAR[at..at + self.item.solid]).expect("a packed picture").into_luma8());
        let light = |p: &image::Rgb<u8>| ((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8) as usize;
        // The cloth's middle lightness becomes the colour chosen, however dark it was made; its
        // folds and seams stay, but no deeper than cloth's are.
        let k = (0.22 / self.item.spread.max(1e-3)).min(1.0);
        let shade: Option<Vec<u8>> = self.color.map(|_| (0..256).map(|l| (255.0 / LIGHTEST * ((l as f32).max(2.0) / 255.0 / self.item.mid.max(0.01)).powf(k)).min(255.0) as u8).collect());
        Texture::new(image::RgbaImage::from_fn(w, h, |x, y| {
            let p = img.get_pixel(x, y);
            let a = solid.as_ref().map_or(255, |s| s.get_pixel(x, y)[0]);
            let c = shade.as_ref().map_or(p.0, |s| [s[light(p)]; 3]);
            image::Rgba([c[0], c[1], c[2], a])
        }))
    }

    /// How much longer it is than it was made.
    fn length(&self) -> f32 {
        self.sits.length + LONGER.iter().find(|l| l.0 == self.item.id).map_or(0.0, |l| l.1)
    }

    /// How far a place on it moves up for its fit: `down` from its top (0) to its hem (1), and
    /// `tall` from one to the other.
    fn up(&self, down: f32, tall: f32) -> f32 {
        // The hem moves, and what is above it less and less.
        let reach = if self.slot() == "shoes" { 0.0 } else { 0.3 * tall };
        self.sits.raise * 0.05 - self.length().max(0.0) * reach * (down * 1.4 - 0.4).max(0.0).powf(1.5)
    }

    /// Have cloth lie as cloth does: `at`, where each place would be if it clung to the body.
    /// It hangs straight from what stands out, sits as its fit asks, and stays outside `under`.
    fn drape(&self, at: &mut [Vec3], left: &[u32], hips: f32, under: &Under) {
        let loose = self.sits.loose;
        let slot = self.slot();
        // Whatever isn't moved lies as it was made to; tops go over whatever trousers there are.
        if slot == "shoes" || (slot != "top" && self.sits == Fit::default() && self.length() == 0.0) {
            return;
        }
        // Outer layers stay further out than inner ones: pockets, collars, a bib over a shirt.
        let off: Vec<f32> = at.iter().map(|p| 0.003 + 0.4 * under.near(*p).map_or(0.01, |n| n.1.clamp(0.0, 0.01))).collect();
        let (lo, hi) = at.iter().zip(&self.trunk).filter(|x| *x.1 > 0.6).fold((f32::MAX, f32::MIN), |(lo, hi), (p, _)| (lo.min(p.y), hi.max(p.y)));
        let tris = || left.as_chunks::<3>().0.iter().map(|t| t.map(|i| self.verts[i as usize]));
        let usual = if slot == "top" && !CLOSE.contains(&self.item.id.as_str()) { 0.7 } else { 0.0 };
        let hang = if loose > 0.0 { usual + (1.0 - usual) * loose } else { usual * (1.0 + loose) };
        if hang > 0.0 && matches!(slot, "top" | "whole") {
            let mut on = vec![];
            all_over(tris().filter(|t| t.iter().all(|v| self.trunk[*v] > 0.6)).map(|t| (t.map(|v| at[v]), [Vec3::Z; 3])), |p, _| on.push(p));
            // From the armpits down: where sleeves join, or where they would.
            let join = at.iter().zip(&self.trunk).filter(|x| (0.35..0.65).contains(x.1)).map(|x| x.0.y).fold(f32::MAX, f32::min);
            let top = if join < hi { join } else { hi - 0.16 };
            if let Some(h) = Hang::new(&on, top, if slot == "whole" { lo.max(hips) } else { lo }) {
                at.iter_mut().zip(&self.trunk).for_each(|(p, k)| *p += h.at(*p) * hang * ((k - 0.5) * 2.5).clamp(0.0, 1.0));
            }
        }
        let tall = (hi - lo).max(0.01);
        if self.length() != 0.0 || self.sits.raise != 0.0 {
            at.iter_mut().zip(&self.trunk).for_each(|(p, k)| p.y += k * self.up(((hi - p.y) / tall).clamp(0.0, 1.0), tall));
        }
        if loose > 0.0 {
            let mut n = vec![Vec3::ZERO; at.len()];
            for t in tris() {
                let x = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]);
                t.iter().for_each(|v| n[*v] += x);
            }
            at.iter_mut().zip(&n).for_each(|(p, n)| *p += n.normalize_or_zero() * loose * 0.012);
        }
        // Out of whatever is under it: its corners, then what is between them.
        for _ in 0..if loose < 0.0 { 8 } else { 3 } {
            at.iter_mut().zip(&off).for_each(|(p, off)| *p += under.push(*p, *off).unwrap_or_default());
            let mut more = vec![Vec3::ZERO; at.len()];
            for t in tris() {
                let [a, b, c] = t.map(|v| at[v]);
                let off = t.iter().map(|v| off[*v]).fold(f32::MAX, f32::min);
                for (q, of) in [((a + b + c) / 3.0, [true; 3]), ((a + b) / 2.0, [true, true, false]), ((b + c) / 2.0, [false, true, true]), ((c + a) / 2.0, [true, false, true])] {
                    if let Some(d) = under.push(q, off) {
                        for (v, _) in t.iter().zip(of).filter(|x| x.1) {
                            if d.length_squared() > more[*v].length_squared() {
                                more[*v] = d;
                            }
                        }
                    }
                }
            }
            at.iter_mut().zip(&more).for_each(|(p, d)| *p += *d);
        }
    }

    /// Hair back out of the skin wherever a wider skull, or where it is put, has it go in:
    /// as far off as it was made, and no closer to it than that in the middle of a lock.
    fn lift(&self, at: &mut [Vec3], skin: &Under) {
        const OFF: f32 = 0.002;
        let corners = |t: &[u32; 3]| t.map(|i| self.verts[i as usize]);
        let middle = |at: &[Vec3], t: &[u32; 3]| corners(t).iter().map(|v| at[*v]).sum::<Vec3>() / 3.0;
        let tris = self.indices.as_chunks::<3>().0;
        let (places, middles) = self.clear.get_or_init(|| {
            let now = self.as_made().0;
            let made: Vec<Vec3> = if self.first.is_empty() { &now } else { &self.first }.iter().map(|p| *p * 0.1).collect();
            let off = |p: Vec3| crate::hairdo::skin().near(p).map_or(OFF, |n| n.1.min(OFF));
            (over(&made, |p| off(*p)), over(tris, |t| off(middle(&made, t))))
        });
        for _ in 0..4 {
            let by = over(at, |p| skin.nearest(*p));
            let mut moved = false;
            for ((p, near), off) in at.iter_mut().zip(by).zip(places) {
                if let Some((_, n, there)) = near.filter(|n| n.2 < off - 1e-4) {
                    *p += n * (off - there);
                    moved = true;
                }
            }
            let by = over(tris, |t| skin.near(middle(at, t)));
            let mut more = vec![Vec3::ZERO; at.len()];
            for ((t, near), off) in tris.iter().zip(by).zip(middles) {
                if let Some((n, there)) = near.filter(|n| n.1 < off - 1e-4) {
                    let d = n * (off - there);
                    corners(t).iter().filter(|v| d.length_squared() > more[**v].length_squared()).copied().collect::<Vec<_>>().into_iter().for_each(|v| more[v] = d);
                    moved = true;
                }
            }
            at.iter_mut().zip(&more).for_each(|(p, d)| *p += *d);
            if !moved {
                break;
            }
        }
    }

    /// The body's positions it hides, as it sits: not those a shorter hem or a lower neck bares.
    pub(crate) fn hides(&self) -> Vec<usize> {
        if self.length() >= 0.0 && self.sits.raise == 0.0 {
            return self.hides.clone();
        }
        let on = |p: &Place| (0..3).map(|i| Body::get().base[p.on[i]].y * p.shares[i]).sum::<f32>();
        let (lo, hi) = self.places.iter().zip(&self.trunk).filter(|x| *x.1 > 0.6).map(|x| on(x.0)).fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
        // The body is kept in tenths of a metre.
        let (hem, neck) = (self.up(1.0, (hi - lo) / 10.0) * 10.0 + self.crop() * (hi - lo), self.up(0.0, 0.0) * 10.0);
        let arms = arms();
        self.hides.iter().copied().filter(|v| arms[*v] > 0.5 || (Body::get().base[*v].y > lo + hem.max(0.0) + 0.3 && Body::get().base[*v].y < hi + neck.min(0.0) * 2.0 - if neck < 0.0 { 0.3 } else { 0.0 })).collect()
    }

    /// Cut it for the body `f`, and make it ready to draw.
    /// `tucked`: whether a top goes inside a bottom; `tuck`: for that top, into what.
    pub(crate) fn sew(&mut self, f: &Figure, under: &Under, tucked: bool, tuck: Option<&Tuck>, prim: &mut Prim) {
        let Some(cut) = self.cut else { return };
        let g = tailor::cut(&self.item.id, &Cut { tucked, ..cut }, f, under, tuck, fabric::stiff(self.finish.unwrap_or_default().material));
        let n = g.normals();
        self.verts = g.verts.iter().map(|v| v.0).collect();
        // The picture's rows go down.
        self.uv = g.verts.iter().map(|v| Vec2::new(v.1.x, tailor::PICTURE - v.1.y) / tailor::PICTURE).collect();
        self.indices = g.tris.iter().flatten().copied().collect();
        prim.positions = self.verts.iter().map(|v| g.at[*v]).collect();
        prim.normals = Some(self.verts.iter().map(|v| n[*v]).collect());
        prim.uv0 = Some(self.uv.clone());
        prim.joints = Some(self.verts.iter().map(|v| g.bones[*v]).collect());
        prim.weights = Some(self.verts.iter().map(|v| g.weights[*v]).collect());
        prim.indices = self.indices.clone();
        self.sewn = Some(g);
    }

    /// Of a hat, laid on the head: its mesh.
    pub(crate) fn shape(&mut self, prim: &Prim) {
        // Where a sheet closes on itself its places are there twice, and are one: it has no hem there.
        let mut first = std::collections::HashMap::new();
        self.verts = prim.positions.iter().enumerate().map(|(i, p)| *first.entry((*p * 2e4).round().as_ivec3()).or_insert(i)).collect();
        self.uv = prim.uv0.clone().unwrap_or_default();
        self.indices.clone_from(&prim.indices);
        self.places = self.verts.iter().map(|_| Place { on: [0; 3], shares: Vec3::X, off: Vec3::ZERO }).collect();
    }

    /// Lay it on the body: `pos` its positions, `unit` the length there of one of the packed
    /// body's.
    pub(crate) fn fit(&self, pos: &[Vec3], unit: f32, under: &Under, prim: &mut Prim) {
        let size: Vec3 = std::array::from_fn(|k| {
            let (a, b, was) = self.item.scale[k];
            if was == 0.0 { unit } else { (pos[a][k] - pos[b][k]).abs() / was }
        })
        .into();
        debug_assert!(size.cmpgt(Vec3::splat(unit * 0.2)).all());
        // Tight: what stands off the body comes to it, inner layers still under outer ones, and
        // the collar less.
        let tight = if matches!(self.slot(), "top" | "bottom" | "whole") { (-self.sits.loose).max(0.0) } else { 0.0 };
        let high = self.made.iter().copied().fold(f32::MIN, f32::max);
        let mut at: Vec<Vec3> = (self.places.iter().enumerate())
            .map(|(i, p)| {
                let mut off = p.off * size;
                if tight > 0.0 {
                    const LIES: f32 = 0.004;
                    let (far, k) = (off.length(), tight * 0.8 * ((high - self.made[i]) / 0.8).clamp(0.0, 1.0));
                    if far > LIES {
                        off *= (LIES + (far - LIES) * (1.0 - k)) / far;
                    }
                }
                (0..3).map(|i| pos[p.on[i]] * p.shares[i]).sum::<Vec3>() + off
            })
            .collect();
        let cut = self.cropped();
        if let Some(cut) = &cut {
            let mut moved = std::collections::HashMap::<usize, (Vec3, f32)>::new();
            for (v, on) in &cut.up {
                let v = self.verts[*v as usize];
                let e = moved.entry(v).or_default();
                on.iter().for_each(|(u, k)| *e = (e.0 + at[v].lerp(at[self.verts[*u as usize]], *k), e.1 + 1.0));
            }
            let mut kept = vec![false; at.len()];
            cut.left.iter().for_each(|i| kept[self.verts[*i as usize]] = true);
            moved.iter().for_each(|(v, (p, n))| at[*v] = *p / *n);
            // What is cut off is nowhere; out of the way, at what is left.
            if let Some(some) = moved.keys().min().map(|v| at[*v]) {
                at.iter_mut().zip(&kept).filter(|x| !x.1).for_each(|x| *x.0 = some);
            }
        }
        if !self.barber.gone.is_empty() {
            prim.indices = prim.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|i| self.barber.gone[self.verts[*i as usize]])).flatten().copied().collect();
        }
        if self.slot() == "hair" && !self.barber.anchors.is_empty() {
            // Cut, it goes with what is by it now.
            let held: Vec<_> = self.places.iter().map(|p| held(p.on.into_iter().zip(p.shares.to_array()))).collect();
            prim.joints = Some(self.verts.iter().map(|v| held[*v].0).collect());
            prim.weights = Some(self.verts.iter().map(|v| held[*v].1).collect());
        }
        if self.slot() == "hair" {
            self.lift(&mut at, &crate::hairdo::skin_of(pos, 1.0));
        }
        let left = cut.as_ref().map_or(&self.indices, |c| &c.left);
        if is_clothes(self.slot()) {
            let mut uv = self.uv.clone();
            for (v, on) in cut.iter().flat_map(|c| &c.up) {
                uv[*v as usize] = on.iter().map(|(u, k)| self.uv[*v as usize].lerp(self.uv[*u as usize], *k)).sum::<Vec2>() / on.len() as f32;
            }
            prim.uv0 = Some(uv);
        }
        if is_clothes(self.slot()) {
            let body = Body::get();
            let hip = &body.joints[body.joint("mixamorig:Hips").expect("hips")].head;
            self.drape(&mut at, left, hip.iter().map(|v| pos[*v].y).sum::<f32>() / hip.len() as f32, under);
            // What was moved along the body goes with what it now lies on.
            let moved = self.length() != 0.0 || self.sits.raise != 0.0;
            let skin: Vec<usize> = if moved { (0..pos.len()).filter(|v| arms()[*v] < 0.3).collect() } else { vec![] };
            let held: Vec<_> = (self.places.iter().zip(&self.trunk).zip(&at))
                .map(|((p, trunk), at)| {
                    if !moved || *trunk < 0.9 {
                        return held(p.on.into_iter().zip(p.shares.to_array()));
                    }
                    let mut by: Vec<(usize, f32)> = skin.iter().map(|v| (*v, pos[*v].distance_squared(*at))).filter(|x| x.1 < 0.01).collect();
                    by.sort_by(|a, b| a.1.total_cmp(&b.1));
                    by.truncate(8);
                    if by.is_empty() { held(p.on.into_iter().zip(p.shares.to_array())) } else { held(by.into_iter().map(|(v, d)| (v, 1.0 / (d + 1e-4)))) }
                })
                .collect();
            prim.joints = Some(self.verts.iter().map(|v| held[*v].0).collect());
            prim.weights = Some(self.verts.iter().map(|v| held[*v].1).collect());
        }
        let mut nrm = vec![Vec3::ZERO; at.len()];
        for t in left.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| self.verts[i as usize]);
            let x = (at[b] - at[a]).cross(at[c] - at[a]);
            [a, b, c].iter().for_each(|&v| nrm[v] += x);
        }
        for (i, v) in self.verts.iter().enumerate() {
            prim.positions[i] = at[*v];
        }
        if self.slot() == "hair" && (!self.item.is_made() || self.is_real()) {
            // Hair takes the light as the head's shape does, not as each flat lock: the sheen
            // runs over all of it, and the edges of the locks don't shine.
            let body = Body::get();
            let head = &body.joints[body.joint("mixamorig:Head").expect("a head")];
            let middle = |of: &[usize]| of.iter().map(|v| pos[*v]).sum::<Vec3>() / of.len() as f32;
            let c = middle(&head.head).lerp(middle(&head.tail), 0.45);
            let groom = self.barber.grown.as_ref().and_then(|s| s.groom.as_ref());
            let (spikes, coils, bodies) = groom.map_or((0..0, 0..0, 0..0), |c| { let s = c.strips(); (s.spikes.clone(), s.coils.clone(), s.bodies.clone()) });
            let ball = groom.map_or(0.0, |c| c.ball);
            for (i, (n, p)) in nrm.iter_mut().zip(&at).enumerate() {
                let out = (*p - Vec3::new(c.x, c.y.min(p.y), c.z)).normalize_or(Vec3::Y);
                // A round shape has an underside.
                let out = if ball > 0.0 { out.lerp((*p - c).normalize_or(out), ball).normalize_or(out) } else { out };
                if coils.contains(&i) {
                    *n = out;
                    continue;
                }
                let own = n.normalize_or(out);
                // Not the side of it that faces the head.
                let outer = (own.dot(out) * 1.5 + 0.7).clamp(0.0, 1.0);
                let solid = spikes.contains(&i) || bodies.contains(&i);
                let flat = if solid { 0.35 } else if groom.is_some() { 1.0 } else { 0.65 };
                *n = own * (1.0 - flat * outer) + out * outer * flat.max(if solid { 0.0 } else { 1.0 });
            }
        }
        prim.normals = Some(self.verts.iter().map(|v| nrm[*v].normalize_or(Vec3::Y)).collect());
    }
}

/// Brows' places on the packed body, as they were made.
pub(crate) fn brow_places(item: &'static Item) -> Vec<Vec3> {
    Piece::new(item, None, Fit::default()).as_made().0
}

/// What hair below the head goes with: the head, or the neck and the chest there; long hair with
/// the same places all over the chest or the back, so that it stays even.
#[derive(Clone, Copy, PartialEq)]
enum Low {
    No,
    Hangs,
    Long,
}

/// For hair that is grown: what is on the scalp, and from `scalp` on what is on the skin elsewhere.
fn grown_places(at: &[Vec3], scalp: usize, groom: Option<&crate::groom::Cut>, low: Low) -> Vec<Place> {
    let mut all = on_skull(&at[..scalp], low);
    let Some(groom) = groom else { return all };
    let (base, strips) = (&Body::get().base, groom.strips());
    // Each puff goes with one place, whole.
    let mids: Vec<Vec3> = strips.puffs.iter().map(|r| at[r.clone()].iter().sum::<Vec3>() / r.len() as f32).collect();
    for ((of, mid), on) in strips.puffs.iter().zip(&mids).zip(on_skull(&mids, Low::No)) {
        of.clone().for_each(|i| all[i] = Place { on: on.on, shares: on.shares, off: on.off + at[i] - *mid });
    }
    all.extend(at[scalp..].iter().zip(&strips.on).map(|(m, (on, shares))| Place { on: *on, shares: *shares, off: *m - (0..3).map(|i| base[on[i]] * shares[i]).sum::<Vec3>() }));
    all
}

/// The same for separate locks: each on the skull behind it the same way round, over the ears for
/// what hangs lower, so that along a lock it goes evenly from one to the next. (`low`: how what
/// hangs below the head goes with the body.)
fn on_skull(points: &[Vec3], low: Low) -> Vec<Place> {
    let body = Body::get();
    let h = body.joint("mixamorig:Head").expect("a head") as u16;
    let on = |v: usize| body.bones[v].iter().zip(body.weights[v].to_array()).filter(|x| *x.0 == h).map(|x| x.1).sum::<f32>() > 0.9;
    let skin = &body.parts[0];
    let middle = crate::hairdo::MIDDLE;
    // Those that face outward above the ears.
    let tris: Vec<[usize; 3]> = (body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter())
        .map(|t| t.map(|i| body.verts[i as usize] as usize))
        .filter(|t| t.iter().all(|v| on(*v)) && t.iter().any(|v| body.base[*v].y > middle.y - 0.1))
        .collect();
    let place = |m: &Vec3| {
        let (az, el) = crate::hairdo::round(*m);
        // Nothing lower than a little over the ears, eased.
        let el = if el > 20.0 { el } else { 4.0 + 16.0 * ((el - 20.0) / 16.0).exp() };
        let (a, e) = (az.to_radians(), el.to_radians());
        let d = Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos());
        let hit = tris.iter().filter_map(|t| {
            let [a, b, c] = t.map(|v| body.base[v]);
            let (e1, e2, s) = (b - a, c - a, middle - a);
            let p = d.cross(e2);
            let det = e1.dot(p);
            let q = s.cross(e1);
            let (u, v, far) = (s.dot(p) / det, d.dot(q) / det, e2.dot(q) / det);
            (det.abs() > 1e-9 && u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 && far > 0.0).then_some((*t, Vec3::new(1.0 - u - v, u, v), far))
        }).max_by(|a, b| a.2.total_cmp(&b.2)).expect("skin all round the skull");
        if low != Low::No && let Some((on, shares)) = crate::grown::hangs(*m, hit.0[hit.1.max_position()], low == Low::Long) {
            let at: Vec3 = on.iter().zip(shares.to_array()).map(|(v, s)| body.base[*v] * s).sum();
            return Place { on, shares, off: *m - at };
        }
        Place { on: hit.0, shares: hit.1, off: *m - (middle + d * hit.2) }
    };
    over(points, place)
}

/// Places for points round the packed body's head, each on the skin nearest it that moves with
/// the head alone: hair made for it then moves as the head does.
fn on_head(points: &[Vec3]) -> Vec<Place> {
    let body = Body::get();
    let h = body.joint("mixamorig:Head").expect("a head") as u16;
    let on = |v: usize| body.bones[v].iter().zip(body.weights[v].to_array()).filter(|x| *x.0 == h).map(|x| x.1).sum::<f32>() > 0.9;
    let skin = &body.parts[0];
    let tris: Vec<([usize; 3], Vec3)> = (body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter())
        .map(|t| t.map(|i| body.verts[i as usize] as usize))
        .filter(|t| t.iter().all(|v| on(*v)))
        .map(|t| (t, t.iter().map(|v| body.base[*v]).sum::<Vec3>() / 3.0))
        .collect();
    let place = |m: &Vec3| {
            let (t, _) = tris.iter().min_by(|a, b| a.1.distance_squared(*m).total_cmp(&b.1.distance_squared(*m))).expect("the head has skin");
            let [a, b, c] = t.map(|v| body.base[v]);
            let n = (b - a).cross(c - a);
            let share = |x: Vec3, y: Vec3| ((y - x).cross(*m - x).dot(n) / n.length_squared()).max(0.0);
            let shares = Vec3::new(share(b, c), share(c, a), share(a, b));
            let shares = shares / shares.element_sum().max(1e-6);
            let foot = a * shares.x + b * shares.y + c * shares.z;
            Place { on: *t, shares, off: *m - foot }
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = points.chunks(points.len().div_ceil(8).max(1)).map(|c| s.spawn(|| c.iter().map(place).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

/// The teeth, the gums and the tongue, which everyone has: where they are is worked out for each face.
fn mouth(to: &Styled) -> Piece {
    let inside = &crate::face::Face::get().inside;
    static ITEM: OnceLock<Item> = OnceLock::new();
    let item = ITEM.get_or_init(|| Item { slot: crate::mouth::SLOT.into(), id: "teeth_tongue".into(), name: "Teeth, gums and tongue".into(), author: "Wundur, the tongue by Google (GNM)".into(), licence: "Apache-2.0".into(), source: "https://github.com/google/GNM".into(), after: None, scale: [(0, 0, 0.0); 3], places: 0, verts: 0, indices: 0, mesh: 0, picture: 0, solid: 0, hides: 0, bumps: 0, mid: 0.0, spread: 0.0, at: 0 });
    let uv: Vec<Vec2> = inside.verts.iter().map(|v| v.1).collect();
    let places = uv.iter().map(|_| Place { on: [0; 3], shares: Vec3::X, off: Vec3::ZERO }).collect();
    Piece { item, places, verts: (0..uv.len()).collect(), uv, indices: inside.tris.iter().flatten().copied().collect(), group: 3, hides: vec![], near: vec![], color: None, sits: Fit::default(), trunk: vec![], made: vec![], cut: None, sewn: None, finish: None, styled: *to, first: vec![], clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Default::default() }
}

/// Horns and tusks, or a tail: where they are is worked out for each body.
fn growth(slot: &'static str, of: &crate::growths::Growths) -> Piece {
    static ITEMS: OnceLock<[Item; 2]> = OnceLock::new();
    let items = ITEMS.get_or_init(|| [crate::growths::HORNS, crate::growths::TAIL].map(|s| Item { slot: s.into(), id: s.into(), name: s.into(), author: "Wundur".into(), licence: "CC0".into(), source: String::new(), after: None, scale: [(0, 0, 0.0); 3], places: 0, verts: 0, indices: 0, mesh: 0, picture: 0, solid: 0, hides: 0, bumps: 0, mid: 0.0, spread: 0.0, at: 0 }));
    let item = items.iter().find(|i| i.slot == slot).expect("one of the two");
    let (uv, indices) = of.mesh(slot);
    let places = uv.iter().map(|_| Place { on: [0; 3], shares: Vec3::X, off: Vec3::ZERO }).collect();
    Piece { item, places, verts: (0..uv.len()).collect(), uv, indices, group: 3, hides: vec![], near: vec![], color: None, sits: Fit::default(), trunk: vec![], made: vec![], cut: None, sewn: None, finish: None, styled: Default::default(), first: vec![], clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Default::default() }
}

/// The clear layer over the eyes: where it is is worked out for each face.
fn water(to: &Styled) -> Piece {
    static ITEM: OnceLock<Item> = OnceLock::new();
    let item = ITEM.get_or_init(|| Item { slot: crate::wet::SLOT.into(), id: crate::wet::SLOT.into(), name: crate::wet::LABEL.into(), author: "Wundur".into(), licence: "CC0".into(), source: String::new(), after: None, scale: [(0, 0, 0.0); 3], places: 0, verts: 0, indices: 0, mesh: 0, picture: 0, solid: 0, hides: 0, bumps: 0, mid: 0.0, spread: 0.0, at: 0 });
    let (uv, indices) = crate::wet::mesh();
    let places = uv.iter().map(|_| Place { on: [0; 3], shares: Vec3::X, off: Vec3::ZERO }).collect();
    Piece { item, places, verts: (0..uv.len()).collect(), uv, indices, group: 3, hides: vec![], near: vec![], color: None, sits: Fit::default(), trunk: vec![], made: vec![], cut: None, sewn: None, finish: None, styled: *to, first: vec![], clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Default::default() }
}

/// The glass of what is worn over the eyes: where it is is worked out for each face.
fn lenses(of: &crate::doc::Worn) -> Piece {
    static ITEM: OnceLock<Item> = OnceLock::new();
    let item = ITEM.get_or_init(|| Item { slot: crate::gear::LENSES.into(), id: crate::gear::LENSES.into(), name: crate::gear::LABEL.into(), author: "Wundur".into(), licence: "CC0".into(), source: String::new(), after: None, scale: [(0, 0, 0.0); 3], places: 0, verts: 0, indices: 0, mesh: 0, picture: 0, solid: 0, hides: 0, bumps: 0, mid: 0.0, spread: 0.0, at: 0 });
    let (uv, indices) = crate::gear::lens_mesh();
    let places = uv.iter().map(|_| Place { on: [0; 3], shares: Vec3::X, off: Vec3::ZERO }).collect();
    Piece { item, places, verts: (0..uv.len()).collect(), uv, indices, group: 3, hides: vec![], near: vec![], color: of.finish.and_then(|f| f.trim), sits: Fit::default(), trunk: vec![], made: vec![], cut: of.cut, sewn: None, finish: None, styled: Default::default(), first: vec![], clear: OnceLock::new(), shown: vec![], strands: 0.0, barber: Default::default() }
}

/// What is worn as hair, by itself.
pub(crate) fn hair(wear: &Wear, to: &Styled) -> Option<Piece> {
    let w = wear.get("hair")?;
    Some(Piece::styled(item("hair", &w.id)?, w.color, w.fit, to))
}

/// Everything in `wear` there is, in the order it is drawn, and the teeth and the tongue last.
pub(crate) fn pieces(wear: &Wear, to: &Styled) -> Vec<Piece> {
    // What goes under the clothes is in the skin's picture.
    wear.all().filter(|w| !is_under(w.slot)).filter_map(|w| {
        let mut p = Piece::styled(item(w.slot, &w.id)?, w.color, w.fit, to);
        (p.cut, p.finish) = (w.cut, w.finish);
        Some(p)
    }).chain(to.growths.slots().map(|s| growth(s, &to.growths))).chain(wear.get(crate::gear::EYEWEAR).filter(|w| crate::gear::has_lenses(&w.id)).map(|w| lenses(&w))).chain((to.wet > 0.0 && wear.get("eyes").is_some()).then(|| water(to))).chain([mouth(to)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, SLIDERS, Settings};

    /// Lashes painted as a line are cut short for it. Brows are drawn the same way, and aren't.
    #[test]
    fn a_painted_lash_line_leaves_the_brows_whole() {
        let solid = |slot: &str, line: f32| {
            let mut h = Human::new(Settings::default().with("ink", 1.0).with("paint_all", 1.0).with("paint_lash", line));
            h.dress(&Wear::default().with("brows", "eyebrow012").with("lashes", "eyelashes02"));
            h.paint();
            let at = 1 + h.slots().position(|s| s == slot).unwrap();
            let picture = h.model.materials[h.model.meshes[0].prims[at].material.unwrap()].base_tex.as_ref().unwrap().image.unwrap();
            h.model.images[picture].as_ref().unwrap().levels[0].2.as_chunks::<4>().0.iter().map(|p| p[3] as u64).sum::<u64>()
        };
        assert!(solid("lashes", 0.5) < solid("lashes", 0.0));
        assert_eq!(solid("brows", 0.5), solid("brows", 0.0));
    }

    /// Clothes hang and go longer, shorter, looser and closer as asked, and stay out of the body.
    #[test]
    fn clothes_sit_as_their_fit_says() {
        let top = "elvs_crude_t-shirt_male";
        let worn = |loose: f32, length: f32, raise: f32| {
            let mut wear = Wear::default().with("top", top).with("bottom", "cortu_cargo_pants");
            wear.refit("top", Fit { loose, length, raise });
            let mut h = Human::new(Settings::default().with("bust", 0.5).with("waist", -0.6));
            h.dress(&wear);
            let at = 1 + h.slots().position(|s| s == "top").unwrap();
            h.model.meshes[0].prims[at].clone()
        };
        let low = |p: &Prim| p.positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let usual = worn(0.0, 0.0, 0.0);
        // Round the waist: how far out it is at the sides.
        let wide = |p: &Prim| p.positions.iter().zip(&usual.positions).filter(|x| (1.0..1.1).contains(&x.1.y) && x.1.x.abs() < 0.3).map(|x| x.0.x.abs()).fold(0.0, f32::max);
        assert!(low(&worn(0.0, 0.6, 0.0)) < low(&usual) - 0.04);
        assert!(low(&worn(0.0, -0.6, 0.0)) > low(&usual) + 0.04);
        assert!(low(&worn(0.0, 0.0, 1.0)) > low(&usual) + 0.02);
        let (close, loose) = (wide(&worn(-1.0, 0.0, 0.0)), wide(&worn(1.0, 0.0, 0.0)));
        assert!(close + 0.01 < wide(&usual) && wide(&usual) + 0.005 < loose, "{close} {} {loose}", wide(&usual));
        // Set another way and back, it is as it was.
        let mut wear = Wear::default().with("top", top);
        let mut h = Human::new(Settings::default());
        h.dress(&wear);
        let was = h.pose(None).pos;
        wear.refit("top", Fit { loose: 0.5, length: -1.0, raise: 0.0 });
        h.dress(&wear);
        assert!(h.pose(None).pos != was);
        wear.refit("top", Fit::default());
        h.dress(&wear);
        assert!(h.pose(None).pos == was);
    }

    /// A shorter hem is cut, not squeezed: level, and nothing above it moved.
    #[test]
    fn a_shorter_hem_is_cut() {
        for id in ["namuhekam_male_polo_shirt", "elvs_crude_t-shirt_male"] {
            let worn = |length: f32| {
                let mut wear = Wear::default().with("top", id);
                wear.refit("top", Fit { length, ..Default::default() });
                let mut h = Human::new(Settings::default());
                h.dress(&wear);
                let at = 1 + h.slots().position(|s| s == "top").unwrap();
                h.model.meshes[0].prims[at].clone()
            };
            let (whole, short) = (worn(0.0), worn(-1.0));
            assert!(short.indices.len() < whole.indices.len());
            // Edges of one triangle only, near the bottom: the hem.
            let drawn = |p: &Prim| p.indices.iter().map(|i| p.positions[*i as usize].y).fold(f32::MAX, f32::min);
            assert!(drawn(&short) > drawn(&whole) + 0.1, "{id}: {} {}", drawn(&whole), drawn(&short));
            let hem: Vec<f32> = short.indices.iter().map(|i| *i as usize).filter(|i| short.positions[*i].y < drawn(&short) + 0.012).map(|i| short.positions[i].x).collect();
            let wide = hem.iter().copied().fold(f32::MIN, f32::max) - hem.iter().copied().fold(f32::MAX, f32::min);
            assert!(wide > 0.12, "{id}: a hem that isn't level, {wide}");
        }
    }

    /// Few triangles fold in creases: those are made finer, and stay the same piece.
    #[test]
    fn coarse_clothes_are_made_finer() {
        let p = Piece::new(item("bottom", "cortu_cargo_pants").unwrap(), None, Fit::default());
        assert_eq!((p.indices.len() / 3, p.item.indices / 3, p.group), (1568, 392, 12));
        assert!(p.near.len() == p.places.len() && p.trunk.len() == p.places.len() && p.uv.len() == p.verts.len());
        assert!(items().iter().filter(|i| !i.is_cut() && matches!(i.slot.as_str(), "top" | "bottom" | "whole")).all(|i| Piece::new(i, None, Fit::default()).indices.len() / 3 >= COARSE));
    }

    /// Tops hide the waistband under them; of trousers and boots, the outer hide the inner.
    #[test]
    fn what_is_under_something_else_is_not_drawn() {
        let left = |wear: &[(&str, &str)]| {
            let all: Vec<_> = wear.iter().map(|(s, i)| Piece::new(item(s, i).unwrap(), None, Fit::default())).collect();
            all.iter().map(|p| p.seen(&all).len() as f32 / p.indices.len() as f32).collect::<Vec<_>>()
        };
        let a = left(&[("top", "mindfront_lusekofta"), ("bottom", "elvs_jeans_bootcut")]);
        assert!(a[0] == 1.0 && a[1] < 0.95 && a[1] > 0.3, "{a:?}");
        let a = left(&[("whole", "male_worksuit01"), ("shoes", "mindfront_shoes_biker_boots_female")]);
        assert!(a[0] == 1.0 && a[1] < 0.95 && a[1] > 0.3, "{a:?}");
        let a = left(&[("bottom", "mindfront_female_trousers_1"), ("shoes", "culturalibre_hero_boots_4")]);
        assert!(a[0] < 0.95 && a[1] == 1.0, "{a:?}");
        assert_eq!(left(&[("hair", "long01"), ("top", "mindfront_lusekofta")]), [1.0, 1.0]);
    }

    #[test]
    fn every_item_says_who_made_it_and_asks_for_credit_when_it_must() {
        for i in items() {
            assert!(!i.name.is_empty() && !i.author.is_empty() && (i.source.starts_with("http") || (i.is_cut() || i.is_made()) && i.author == "Wundur"), "{}", i.id);
            assert!(i.licence == "CC0" || i.licence.starts_with("CC BY"), "{}: {}", i.id, i.licence);
            assert!(!i.needs_credit() || i.credit().contains(&i.author) && i.credit().contains(&i.licence));
        }
        let owed = items().iter().find(|i| i.needs_credit() && i.slot == "bottom").unwrap();
        let wear = Wear::default().with("bottom", &owed.id);
        assert_eq!(credits(&wear).iter().map(|i| &i.id).collect::<Vec<_>>(), [&owed.id]);
        assert!(credits(&Wear::default()).is_empty());
    }

    /// A colour chosen is what a piece mostly shows, whatever it was made in.
    #[test]
    fn clothes_come_out_in_the_colour_chosen() {
        let want = Color([110, 110, 112]);
        for i in items().iter().filter(|i| is_clothes(&i.slot) && !is_under(&i.slot)) {
            let p = Piece::new(i, Some(want), Fit::default());
            if i.is_cut() {
                for (name, _, material) in crate::Fabric::ALL {
                    let ([pic, _], _) = p.finished(&Finish { material, ..Default::default() }, 0.0, false);
                    let (w, _, px) = &pic.levels[0];
                    // Not a boot's sole, which is rubber, at the top of its picture.
                    let sole = if i.slot == "shoes" { ((crate::tailor::PICTURE - crate::tailor::SOLES + 0.01) / crate::tailor::PICTURE * *w as f32) as usize * *w as usize } else { 0 };
                    let px = &px.as_chunks::<4>().0[sole..];
                    let mean = px.iter().map(|p| p[0] as f32).sum::<f32>() / px.len() as f32;
                    assert!((mean - 110.0).abs() < 8.0, "{} of {name} shows {mean}", i.id);
                }
                continue;
            }
            let (pic, k) = (p.picture(), p.material(0).base.x);
            let (w, h, px) = &pic.levels[0];
            // Where its triangles' middles are on it.
            let mut shown: Vec<f32> = p
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| {
                    let uv = t.iter().map(|i| p.uv[*i as usize]).sum::<Vec2>() / 3.0;
                    let (x, y) = ((uv.x.rem_euclid(1.0) * *w as f32) as u32 % w, (uv.y.rem_euclid(1.0) * *h as f32) as u32 % h);
                    ((px[((y * w + x) * 4) as usize] as f32 / 255.0).powf(2.2) * k).powf(1.0 / 2.2) * 255.0
                })
                .collect();
            shown.sort_by(f32::total_cmp);
            let mid = shown[shown.len() / 2];
            assert!((mid - 110.0).abs() < 34.0, "{} shows {mid}", i.id);
        }
    }

    /// Cells too far off are passed over, and what is found is what looking at all of them finds.
    #[test]
    fn the_nearest_is_the_nearest_of_all() {
        let h = |i: u32, k: u32| crate::hairdo::hash(i, k);
        let at = |i: u32, k: u32| Vec3::new(h(i, k), h(i, k + 1), h(i, k + 2)) * 0.12;
        let mut u = Under::default();
        u.add((0..60).map(|i| { let p = at(i, 1); ([p, p + at(i, 5) * 0.2, p + at(i, 9) * 0.2], [Vec3::Y, Vec3::X, Vec3::Z]) }));
        let mut found = 0;
        for i in 0..4000 {
            let p = at(i, 21) * 1.5 - 0.03;
            let near = u.at.iter().map(|q| q.0.distance_squared(p)).fold(f32::MAX, f32::min).sqrt();
            match u.nearest(p) {
                Some(n) if near < Under::CELL => { assert_eq!(n.0, near); found += 1; }
                Some(n) => assert!(n.0 >= near),
                None => assert!(near >= Under::CELL * 0.999, "{near}"),
            }
        }
        assert!(found > 1000, "{found}");
    }

    #[test]
    fn eyes_take_a_colour_in_the_iris_alone() {
        let p = |c| Piece::new(item("eyes", "brown").unwrap(), c, Fit::default()).eyes();
        let (own, green) = (p(None), p(Some(Color([60, 130, 60]))));
        assert_eq!(own.dimensions(), (1024, 512));
        for mid in [256, 768] {
            assert!(green.get_pixel(mid, 256)[1] < 30, "a black pupil");
            let iris = green.get_pixel(mid + 70, 256);
            assert!(iris[1] > iris[0] + 20 && iris[1] > iris[2] + 20, "{iris:?}");
            assert_eq!(green.get_pixel(mid + 130, 256), own.get_pixel(mid + 130, 256));
        }
    }

    #[test]
    fn every_item_is_whole_and_stays_on_the_body_in_any_shape() {
        let body = Body::get();
        assert!(items().len() >= 26);
        // Each slider at one end, by its own name: a new one leaves the others where they are.
        let ends = SLIDERS.iter().fold(Settings::default(), |s, x| s.with(x.id, if x.id.bytes().map(u32::from).sum::<u32>() % 2 == 0 { x.min } else { x.max })).with("outline", 0.0);
        // Nor anything grown on it, which is drawn on its own.
        let ends = ["horn_long", "horn_middle", "tusk_long", "fang_long", "tail_long"].iter().fold(ends, |s, id| s.with(id, 0.0));
        for i in items().iter().filter(|i| !is_under(&i.slot)) {
            let p = Piece::new(i, None, Fit::default());
            assert!(p.places.iter().all(|x| x.on.iter().all(|v| *v < body.base.len()) && (x.shares.element_sum() - 1.0).abs() < 0.02), "{}", i.id);
            assert!(p.verts.iter().all(|v| *v < p.places.len()) && p.indices.iter().all(|v| (*v as usize) < p.verts.len()));
            assert_eq!(p.indices.len() % 3, 0);
            for s in [Settings::default(), ends] {
                let mut h = Human::new(s);
                h.dress(&Wear::none().with(&i.slot, &i.id));
                let prims = &h.model.meshes[0].prims;
                let n = if i.slot == "eyes" { 1 } else { 2 };
                // The mouth comes last, and the glass of glasses before it.
                assert_eq!(prims.len(), n + 2 + crate::gear::has_lenses(&i.id) as usize, "{}", i.id);
                let top = h.height();
                let (lo, hi) = prims[n].positions.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
                let (lowest, highest, wide) = match i.slot.as_str() {
                    // From the crown down to the hips at most.
                    "eyes" | "brows" | "lashes" | "hair" => (top * 0.4, top + 0.17, 0.46),
                    "top" => (top * 0.3, top * 0.92, 1.0),
                    "bottom" => (-0.01, top * 0.72, 0.6),
                    "outer" => (top * 0.3, top * 0.95, 1.0),
                    // The longest dress, on a very tall man.
                    "whole" => (-0.025, top * 0.92, 1.0),
                    "shoes" => (-0.01, top * 0.5, 0.6),
                    // A mask that hangs, or a bandana's tip, down to the chest.
                    "hat" | "mask" | "eyewear" => (top * 0.7, top + 0.2, 0.3),
                    s => panic!("slot {s}"),
                };
                assert!(hi.y < highest && lo.y > lowest && lo.x > -wide && hi.x < wide, "{}: {lo} to {hi} on {top}", i.id);
                let w = prims[n].weights.as_ref().unwrap();
                assert!(w.iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
            }
        }
    }
}
