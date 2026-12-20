//! What a character wears: hair, brows and lashes (`data/wear.bin`, made by
//! `examples/pack_wear.rs`).
//!
//! Each vertex is kept as shares of three of the body's positions and an offset from them,
//! scaled with the part of the body it sits on, so a piece follows the shape and moves with
//! the bones under it.
//!
//! The file: a JSON list (u32 length first), then for each item its mesh (zlib: the vertices'
//! places, the corners' places and UVs, the triangles) and its picture (a grey JPEG: how light
//! it is, and below that how solid).

use std::io::Read;
use std::sync::OnceLock;

use serde::Deserialize;
use wundur_render::glam::{Vec2, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Material, Prim, TexRef, Texture};

use crate::data::Body;
use crate::doc::{Color, Wear};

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
    /// For x, y and z: two of the body's positions, and how far apart they were when it was
    /// made.
    scale: [(usize, usize, f32); 3],
    places: usize,
    verts: usize,
    indices: usize,
    mesh: usize,
    picture: usize,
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
            at += i.mesh + i.picture;
        }
        items
    })
}

pub fn item(slot: &str, id: &str) -> Option<&'static Item> {
    items().iter().find(|i| i.slot == slot && i.id == id)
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
    pub(crate) color: Color,
}

impl Piece {
    fn new(item: &'static Item, color: Color) -> Piece {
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
        Piece { item, places, verts, uv, indices, color }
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
        let tex = TexRef { image: Some(image), tex_coord: 0, wrap: [33071; 2], nearest: false, mipmaps: true, transform: None, amount: 1.0 };
        let linear = |c: u8| (c as f32 / 255.0 * LIGHTEST).powf(2.2);
        let Color([r, g, b]) = self.color;
        Material {
            name: self.item.id.clone(),
            base: Vec4::new(linear(r), linear(g), linear(b), 1.0),
            base_tex: Some(tex),
            roughness: if self.item.slot == "hair" { 0.65 } else { 0.9 },
            alpha: Alpha::Soft,
            double_sided: true,
            ..Default::default()
        }
    }

    pub(crate) fn picture(&self) -> Texture {
        let from = self.item.at + self.item.mesh;
        let img = image::load_from_memory(&WEAR[from..from + self.item.picture]).expect("a packed picture").into_luma8();
        let n = img.width();
        Texture::new(image::RgbaImage::from_fn(n, n, |x, y| {
            let s = img.get_pixel(x, y)[0];
            image::Rgba([s, s, s, img.get_pixel(x, y + n)[0]])
        }))
    }

    /// Lay it on the body: `pos` its positions, `unit` the length there of one of the packed
    /// body's.
    pub(crate) fn fit(&self, pos: &[Vec3], unit: f32, prim: &mut Prim) {
        let size: Vec3 = std::array::from_fn(|k| {
            let (a, b, was) = self.item.scale[k];
            (pos[a][k] - pos[b][k]).abs() / was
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

    #[test]
    fn every_item_is_whole_and_stays_on_the_body_in_any_shape() {
        let body = Body::get();
        assert!(items().len() >= 26);
        let ends = SLIDERS.iter().enumerate().fold(Settings::default(), |s, (i, x)| s.with(x.id, if i % 2 == 0 { x.min } else { x.max }));
        for i in items() {
            let p = Piece::new(i, Color([90, 60, 40]));
            assert!(p.places.iter().all(|x| x.on.iter().all(|v| *v < body.base.len()) && (x.shares.element_sum() - 1.0).abs() < 0.02), "{}", i.id);
            assert!(p.verts.iter().all(|v| *v < p.places.len()) && p.indices.iter().all(|v| (*v as usize) < p.verts.len()));
            assert_eq!(p.indices.len() % 3, 0);
            for s in [Settings::default(), ends] {
                let mut h = Human::new(s);
                h.dress(&Wear::none().with(&i.slot, &i.id));
                let prims = &h.model.meshes[0].prims;
                assert_eq!(prims.len(), 3);
                let top = h.height();
                let (lo, hi) = prims[2].positions.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
                // From the crown down to the waist at most, and no wider than the shoulders.
                assert!(hi.y < top + 0.12 && lo.y > top * 0.5 && lo.x > -0.35 && hi.x < 0.35, "{}: {lo} to {hi} on {top}", i.id);
                let w = prims[2].weights.as_ref().unwrap();
                assert!(w.iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
            }
        }
    }
}
