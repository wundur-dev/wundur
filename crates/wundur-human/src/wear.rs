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
//! colour, with a second, grey one of how solid when there is anything to see through.

use std::io::Read;
use std::sync::OnceLock;

use serde::Deserialize;
use wundur_render::glam::{Vec2, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Material, Prim, TexRef, Texture};

use crate::data::Body;
use crate::doc::{Color, Wear, is_clothes};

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
            at += i.mesh + i.picture + i.solid;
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

    pub(crate) fn material(&self, image: usize) -> Material {
        let clothes = is_clothes(&self.item.slot);
        let tex = TexRef { image: Some(image), tex_coord: 0, wrap: [if clothes { 10497 } else { 33071 }; 2], nearest: false, mipmaps: true, transform: None, amount: 1.0 };
        let linear = |c: u8| (c as f32 / 255.0 * LIGHTEST).powf(2.2);
        Material {
            name: self.item.id.clone(),
            base: self.color.map_or(Vec4::ONE, |Color([r, g, b])| Vec4::new(linear(r), linear(g), linear(b), 1.0)),
            base_tex: Some(tex),
            roughness: match self.item.slot.as_str() {
                "hair" => 0.65,
                "shoes" => 0.55,
                _ => 0.9,
            },
            alpha: if clothes && self.item.solid == 0 { Alpha::Opaque } else { Alpha::Soft },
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
        let img = img.into_luma8();
        let n = img.width();
        Texture::new(image::RgbaImage::from_fn(n, n, |x, y| {
            let s = img.get_pixel(x, y)[0];
            image::Rgba([s, s, s, img.get_pixel(x, y + n)[0]])
        }))
    }

    /// Clothes in the colours they were made in, or only how light they are to lay a colour on.
    fn cloth(&self, img: image::RgbImage) -> Texture {
        let (w, h) = img.dimensions();
        let at = self.item.at + self.item.mesh + self.item.picture;
        let solid = (self.item.solid > 0).then(|| image::load_from_memory(&WEAR[at..at + self.item.solid]).expect("a packed picture").into_luma8());
        let light = |p: &image::Rgb<u8>| (p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8;
        let shade = self.color.map(|_| {
            // Its lighter parts become the colour chosen, however dark it was.
            let mut many = [0u32; 256];
            img.pixels().for_each(|p| many[light(p) as usize] += 1);
            let mut left = w * h / 10;
            let top = (0..256).rev().find(|&i| {
                left = left.saturating_sub(many[i]);
                left == 0
            });
            255.0 / LIGHTEST / top.unwrap_or(255).max(20) as f32
        });
        Texture::new(image::RgbaImage::from_fn(w, h, |x, y| {
            let p = img.get_pixel(x, y);
            let a = solid.as_ref().map_or(255, |s| s.get_pixel(x, y)[0]);
            let c = shade.map_or(p.0, |k| [(light(p) as f32 * k).min(255.0) as u8; 3]);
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
                assert_eq!(prims.len(), 3, "{}", i.id);
                let top = h.height();
                let (lo, hi) = prims[2].positions.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
                let (lowest, highest, wide) = match i.slot.as_str() {
                    // From the crown down to the hips at most.
                    "brows" | "lashes" | "hair" => (top * 0.4, top + 0.12, 0.4),
                    "top" => (top * 0.35, top * 0.92, 1.0),
                    "bottom" => (-0.01, top * 0.72, 0.6),
                    "whole" => (-0.01, top * 0.92, 1.0),
                    "shoes" => (-0.01, top * 0.5, 0.6),
                    s => panic!("slot {s}"),
                };
                assert!(hi.y < highest && lo.y > lowest && lo.x > -wide && hi.x < wide, "{}: {lo} to {hi} on {top}", i.id);
                let w = prims[2].weights.as_ref().unwrap();
                assert!(w.iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
            }
        }
    }
}
