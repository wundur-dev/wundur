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

use crate::data::Body;
use crate::doc::{Color, Wear, is_clothes};
use crate::skin::{grain, normals};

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
        items
    })
}

pub fn item(slot: &str, id: &str) -> Option<&'static Item> {
    items().iter().find(|i| i.slot == slot && i.id == id)
}

impl Item {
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
    /// The body's positions nobody sees under it.
    pub(crate) hides: Vec<usize>,
    /// For clothes: the skin's position each place is nearest to, and how far off.
    near: Vec<(usize, usize)>,
    pub(crate) color: Option<Color>,
}

impl Piece {
    fn new(item: &'static Item, color: Option<Color>) -> Piece {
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
        let places = (0..item.places)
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
        Piece { item, places, verts, uv, indices, hides, near, color }
    }

    /// How far off the body its outer side lies there (boots have a lining too).
    fn stands_off(&self, there: &[bool]) -> usize {
        let mut off: Vec<usize> = self.near.iter().filter(|n| there[n.0]).map(|n| n.1).collect();
        off.sort_unstable();
        off.get(off.len() * 4 / 5).copied().unwrap_or(0)
    }

    /// Whether it is worn over `other` where both cover the body: tops over bottoms; of
    /// trousers and boots, the one further from the leg.
    fn over(&self, other: &Piece, bodies: usize) -> bool {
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

    /// Its triangles but those under another of `all`.
    pub(crate) fn seen(&self, all: &[Piece]) -> Vec<u32> {
        if self.near.is_empty() {
            return self.indices.clone();
        }
        let body = crate::data::Body::get();
        let bodies = body.base.len();
        let mut under = vec![false; bodies];
        all.iter().filter(|o| !std::ptr::eq(*o, self) && o.over(self, bodies)).flat_map(|o| &o.hides).for_each(|v| under[*v] = true);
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
        self.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|i| gone[self.verts[*i as usize]])).flatten().copied().collect()
    }

    pub(crate) fn slot(&self) -> &'static str {
        &self.item.slot
    }

    pub(crate) fn uv(&self) -> &[Vec2] {
        &self.uv
    }

    /// What it draws, before it is fitted.
    pub(crate) fn prim(&self, body: &Body, material: usize) -> Prim {
        // A place moves with the bones of what it sits on: the four that count most.
        let held: Vec<([u16; 4], Vec4)> = self
            .places
            .iter()
            .map(|p| {
                let mut by: Vec<(u16, f32)> = vec![];
                for (v, share) in p.on.iter().zip(p.shares.to_array()) {
                    for (b, w) in body.bones[*v].iter().zip(body.weights[*v].to_array()) {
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
            })
            .collect();
        Prim {
            positions: vec![Vec3::ZERO; self.verts.len()],
            normals: Some(vec![Vec3::Y; self.verts.len()]),
            uv0: Some(self.uv.clone()),
            uv1: None,
            colors: None,
            joints: Some(self.verts.iter().map(|v| held[*v].0).collect()),
            weights: Some(self.verts.iter().map(|v| held[*v].1).collect()),
            indices: self.indices.clone(),
            material: Some(material),
        }
    }

    /// `image`: its picture; the one after is its relief, if it has any.
    pub(crate) fn material(&self, image: usize) -> Material {
        let clothes = is_clothes(&self.item.slot);
        let tint = self.color.filter(|_| self.slot() != "eyes");
        let tex = TexRef { image: Some(image), tex_coord: 0, wrap: [if clothes { 10497 } else { 33071 }; 2], nearest: false, mipmaps: true, transform: None, amount: 1.0 };
        let linear = |c: u8| (c as f32 / 255.0 * LIGHTEST).powf(2.2);
        Material {
            name: self.item.id.clone(),
            base: tint.map_or(Vec4::ONE, |Color([r, g, b])| Vec4::new(linear(r), linear(g), linear(b), 1.0)),
            normal_tex: self.has_relief().then(|| TexRef { image: Some(image + 1), ..tex.clone() }),
            base_tex: Some(tex),
            roughness: match self.item.slot.as_str() {
                "eyes" => 0.12,
                "hair" => 0.62,
                "shoes" => 0.62,
                _ => 0.94,
            },
            alpha: if self.slot() == "eyes" || clothes && self.item.solid == 0 { Alpha::Opaque } else { Alpha::Soft },
            double_sided: true,
            ..Default::default()
        }
    }

    pub(crate) fn picture(&self) -> Texture {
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

    /// The eyes' picture, the iris in the colour chosen.
    pub(crate) fn eyes(&self) -> image::RgbaImage {
        let from = self.item.at + self.item.mesh;
        let mut img = image::load_from_memory(&WEAR[from..from + self.item.picture]).expect("a packed picture").into_rgba8();
        let Some(Color(to)) = self.color else { return img };
        let n = img.height() as f32;
        let light = |p: &image::Rgba<u8>| (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) / 255.0;
        // How far from the middle of its eye, as a share of the iris.
        let out = |x: u32, y: u32| ((x as f32 + 0.5) % n / n - 0.5).hypot((y as f32 + 0.5) / n - 0.5) / IRIS;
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

    /// Whether the light shows strands, folds or a weave on it.
    fn has_relief(&self) -> bool {
        self.slot() == "hair" || is_clothes(self.slot())
    }

    /// Its normal map: hair's from its strands, light ones standing out; clothes' as their
    /// author made it, with a weave.
    pub(crate) fn relief(&self) -> Option<Texture> {
        if !self.has_relief() {
            return None;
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

    /// Lay it on the body: `pos` its positions, `unit` the length there of one of the packed
    /// body's.
    pub(crate) fn fit(&self, pos: &[Vec3], unit: f32, prim: &mut Prim) {
        let size: Vec3 = std::array::from_fn(|k| {
            let (a, b, was) = self.item.scale[k];
            if was == 0.0 { unit } else { (pos[a][k] - pos[b][k]).abs() / was }
        })
        .into();
        debug_assert!(size.cmpgt(Vec3::splat(unit * 0.2)).all());
        let at: Vec<Vec3> = self.places.iter().map(|p| (0..3).map(|i| pos[p.on[i]] * p.shares[i]).sum::<Vec3>() + p.off * size).collect();
        let mut nrm = vec![Vec3::ZERO; at.len()];
        for t in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| self.verts[i as usize]);
            let x = (at[b] - at[a]).cross(at[c] - at[a]);
            [a, b, c].iter().for_each(|&v| nrm[v] += x);
        }
        for (i, v) in self.verts.iter().enumerate() {
            prim.positions[i] = at[*v];
        }
        if self.slot() == "hair" {
            // Hair takes the light as the head's shape does, not as each flat lock: the sheen
            // runs over all of it, and the edges of the locks don't shine.
            let body = Body::get();
            let head = &body.joints[body.joint("mixamorig:Head").expect("a head")];
            let middle = |of: &[usize]| of.iter().map(|v| pos[*v]).sum::<Vec3>() / of.len() as f32;
            let c = middle(&head.head).lerp(middle(&head.tail), 0.45);
            for (n, p) in nrm.iter_mut().zip(&at) {
                let out = (*p - Vec3::new(c.x, c.y.min(p.y), c.z)).normalize_or(Vec3::Y);
                let own = n.normalize_or(out);
                // Not the side of it that faces the head.
                let outer = (own.dot(out) * 1.5 + 0.7).clamp(0.0, 1.0);
                *n = own * (1.0 - 0.65 * outer) + out * outer;
            }
        }
        prim.normals = Some(self.verts.iter().map(|v| nrm[*v].normalize_or(Vec3::Y)).collect());
    }
}

/// Everything in `wear` there is, in the order it is drawn.
pub(crate) fn pieces(wear: &Wear) -> Vec<Piece> {
    wear.all().filter_map(|w| Some(Piece::new(item(w.slot, &w.id)?, w.color))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, SLIDERS, Settings};

    /// Tops hide the waistband under them; of trousers and boots, the outer hide the inner.
    #[test]
    fn what_is_under_something_else_is_not_drawn() {
        let left = |wear: &[(&str, &str)]| {
            let all: Vec<_> = wear.iter().map(|(s, i)| Piece::new(item(s, i).unwrap(), None)).collect();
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
            assert!(!i.name.is_empty() && !i.author.is_empty() && i.source.starts_with("http"), "{}", i.id);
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
        for i in items().iter().filter(|i| is_clothes(&i.slot)) {
            let p = Piece::new(i, Some(want));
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

    #[test]
    fn eyes_take_a_colour_in_the_iris_alone() {
        let p = |c| Piece::new(item("eyes", "brown").unwrap(), c).eyes();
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
        let ends = SLIDERS.iter().enumerate().fold(Settings::default(), |s, (i, x)| s.with(x.id, if i % 2 == 0 { x.min } else { x.max }));
        for i in items() {
            let p = Piece::new(i, None);
            assert!(p.places.iter().all(|x| x.on.iter().all(|v| *v < body.base.len()) && (x.shares.element_sum() - 1.0).abs() < 0.02), "{}", i.id);
            assert!(p.verts.iter().all(|v| *v < p.places.len()) && p.indices.iter().all(|v| (*v as usize) < p.verts.len()));
            assert_eq!(p.indices.len() % 3, 0);
            for s in [Settings::default(), ends] {
                let mut h = Human::new(s);
                h.dress(&Wear::none().with(&i.slot, &i.id));
                let prims = &h.model.meshes[0].prims;
                let n = if i.slot == "eyes" { 1 } else { 2 };
                assert_eq!(prims.len(), n + 1, "{}", i.id);
                let top = h.height();
                let (lo, hi) = prims[n].positions.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
                let (lowest, highest, wide) = match i.slot.as_str() {
                    // From the crown down to the hips at most.
                    "eyes" | "brows" | "lashes" | "hair" => (top * 0.4, top + 0.12, 0.4),
                    "top" => (top * 0.35, top * 0.92, 1.0),
                    "bottom" => (-0.01, top * 0.72, 0.6),
                    "whole" => (-0.01, top * 0.92, 1.0),
                    "shoes" => (-0.01, top * 0.5, 0.6),
                    s => panic!("slot {s}"),
                };
                assert!(hi.y < highest && lo.y > lowest && lo.x > -wide && hi.x < wide, "{}: {lo} to {hi} on {top}", i.id);
                let w = prims[n].weights.as_ref().unwrap();
                assert!(w.iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
            }
        }
    }
}
