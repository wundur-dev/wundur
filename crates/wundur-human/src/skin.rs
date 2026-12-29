//! The skin: MakeHuman's three (one per heritage) mixed by the settings' shares and made
//! lighter or darker, with lines, a flush, shadows under the eyes, freckles and moles laid on.
//! They share one layout. What is worn under the clothes ([`crate::under`]) goes over it all.

use wundur_render::glam::Vec3;
use wundur_render::gltf::Texture;

use std::sync::OnceLock;

use crate::data::Body;
use crate::doc::Settings;
use crate::paint;
use crate::under::{self, Layer};

/// In the settings' order.
static SKINS: [&[u8]; 3] = [include_bytes!("../data/skin-african.jpg"), include_bytes!("../data/skin-asian.jpg"), include_bytes!("../data/skin-caucasian.jpg")];
/// The same of men, whose chests are as they are.
static MALE: [&[u8]; 3] = [include_bytes!("../data/skin-african-male.jpg"), include_bytes!("../data/skin-asian-male.jpg"), include_bytes!("../data/skin-caucasian-male.jpg")];
/// What old skin has that young skin hasn't, as 200ths of a logarithm around 128.
static LINES: &[u8] = include_bytes!("../data/skin-lines.jpg");
/// Red: where the cheeks flush. Green: where eyes look tired.
static FLUSH: &[u8] = include_bytes!("../data/skin-flush.png");
/// Relief, then roughness and openness (see `examples/pack_skin.rs`).
static SURFACE: &[u8] = include_bytes!("../data/skin-surface.jpg");
/// Freckles and moles, 8 bytes each (see `examples/pack_skin.rs`).
static SPOTS: &[u8] = include_bytes!("../data/skin-spots.bin");

/// What the skin is painted from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    shares: [f32; 3],
    /// How much of it is a man's.
    male: f32,
    tone: f32,
    lined: f32,
    blush: f32,
    tired: f32,
    /// How many, and how dark.
    freckles: (f32, f32),
    moles: f32,
    /// How far it is from a photograph to a painting.
    painted: f32,
    /// What is painted on it by hand, and how golden it is.
    pub much: crate::painting::Amounts,
    /// How that is done: with what edges, and which marks.
    hand: crate::painting::Hand,
    /// How much of the skin's own pores show, over what a painting or a photograph leaves.
    pores: f32,
    /// How much of what a photograph has lost is laid on again ([`crate::natural`]).
    pub natural: f32,
    warmth: f32,
    /// Another colour than people have.
    tint: crate::tint::Tint,
    /// How far it is one flat colour.
    flat: f32,
    /// How far the body's broad colour is the same all over ([`Packed::even`]).
    even: f32,
    /// How defined the abs are.
    abs: f32,
    /// What else shows under the skin.
    shows: crate::muscles::Shows,
    neck: crate::neck::Neck,
    /// How dark the line along the lashes is.
    pub ink: f32,
    /// How dark it is in between the breasts, in a neckline.
    pub crease: f32,
    /// And how far that is moved up or down.
    pub crease_up: f32,
    /// What is worn under the clothes, above and below.
    under: [Option<Layer>; 2],
    /// It is a mannequin up to the neck.
    pub mannequin: bool,
    /// Hair painted on the scalp, in its colour: stubble where it is shaved.
    pub scalp: Option<([u8; 3], f32, crate::hairdo::Shape)>,
    /// And the dark under hair that is grown.
    pub roots: Option<crate::hairdo::Roots>,
    /// A beard and body hair.
    pub beard: Option<crate::beard::Beard>,
    /// Wrinkles that are lines of their own.
    pub creases: Option<crate::creases::Creases>,
    /// How spotted old skin is, and how thin and worn.
    pub spots: f32,
    pub worn: f32,
}

impl Look {
    pub fn of(s: &Settings, under: [Option<Layer>; 2]) -> Look {
        let freckles = s.of("freckles");
        // How dark none are makes no difference.
        let shade = if freckles > 0.0 { s.of("freckle_shade") } else { 0.0 };
        let shows = crate::muscles::Shows::of(s);
        Look { shares: s.heritage(), male: crate::hairdo::smooth(0.25, MAN, s.of("masculine")), tone: s.of("tone"), lined: s.lined(), blush: s.of("blush"), tired: s.of("tired"), freckles: (freckles, shade), moles: s.of("moles"), painted: s.of("painted"), much: crate::painting::amounts(s), hand: crate::painting::Hand::of(s), pores: s.of("pores"), natural: s.of("skin_natural") * (1.0 - s.of("painted")) * (1.0 - s.of("toon_flat")), warmth: s.of("skin_warmth"), tint: crate::tint::Tint::of(s), flat: s.of("toon_flat"), even: s.of("skin_even"), abs: (s.of("abs") + shows.abs).min(1.0), shows, neck: crate::neck::Neck::of(s), ink: s.of("ink"), crease: 0.0, crease_up: 0.0, under, mannequin: false, scalp: None, roots: None, beard: None, creases: crate::creases::Creases::of(s), spots: crate::aged::much(s, "age_spots"), worn: crate::aged::much(s, "worn_skin") }
    }

    /// Whether the light catches both alike.
    pub fn same_relief(&self, other: &Look) -> bool {
        self.lined == other.lined && self.painted == other.painted && self.pores == other.pores && self.abs == other.abs && self.shows == other.shows && self.same_cover(other)
    }

    /// Whether the same skin is under cloth.
    pub fn same_cover(&self, other: &Look) -> bool {
        self.creases == other.creases && self.neck == other.neck && self.worn == other.worn && self.mannequin == other.mannequin && self.natural == other.natural && self.flat == other.flat && Layer::same_shape(&self.under, &other.under)
    }
}

/// The lines are drawn deeper than the old skins have them, which are lit from all sides.
const DEEP: f32 = 2.0;

/// From here up a body is a man's: his chest is as bare as people see it anywhere, and nothing is
/// drawn over it unless he wears it. Under it nobody's is.
pub(crate) const MAN: f32 = 0.8;

type Levels = Vec<(u32, u32, Vec<u8>)>;

pub struct Skins {
    packed: &'static Packed,
    /// What is worn under the clothes ([`under::depths`]), and what it was laid for.
    cover: Levels,
    laid: Option<[Option<Layer>; 2]>,
}

/// What comes with Wundur, read once for every character.
pub struct Packed {
    /// Each skin at every size, RGBA (nothing in A).
    skins: [Levels; 3],
    /// The men's, once one is drawn.
    men: OnceLock<[Levels; 3]>,
    /// Lines, flush, tiredness and openness in R, G, B and A.
    details: Levels,
    /// Relief around a half, as wide as the skins.
    relief: image::GrayImage,
    /// Roughness and openness, half as wide, side by side.
    touch: image::GrayImage,
    /// The skins with their pores and blotches brushed out, for those that are painted.
    brushed: OnceLock<[Levels; 3]>,
    brushed_men: OnceLock<[Levels; 3]>,
    /// How the body's shape is shaded by hand, as wide as the skins.
    form: OnceLock<Vec<f32>>,
    /// How abs stand out ([`crate::painting::abs`]), as wide as the skins.
    abs: OnceLock<Vec<f32>>,
    /// And bones, muscles and the chest's ([`crate::muscles`]), in 100ths.
    under: OnceLock<Vec<[i8; 3]>>,
    neck: OnceLock<Vec<crate::neck::Fine>>,
    /// How much of each texel is a mannequin's ([`under::plain`]), as wide as the skins.
    plain: OnceLock<Vec<f32>>,
    /// What makes each skin's broad colour even, women's then men's: [`EVEN`] wide.
    even: OnceLock<[Vec<[f32; 3]>; 3]>,
    even_men: OnceLock<[Vec<[f32; 3]>; 3]>,
}

/// How wide the pictures of what evens a skin are: it is broad.
const EVEN: usize = 512;

impl std::ops::Deref for Skins {
    type Target = Packed;
    fn deref(&self) -> &Packed {
        self.packed
    }
}

/// How deep the relief and the lines are, as slopes between texels.
const RELIEF: f32 = 2.4;
const LINE: f32 = 5.5;
/// How deep abs are at most, in texels: a few millimetres.
const ABS: f32 = 7.0;
/// Texels to a millimetre (two on the chest) of what lies under the neck's skin, less what the mesh has of it.
const NECK: f32 = 0.5;

/// Three packed skins, at every size.
fn read(of: [&'static [u8]; 3]) -> [Levels; 3] {
    std::thread::scope(|s| of.map(|b| s.spawn(move || Texture::new(image::load_from_memory(b).expect("a packed skin").to_rgba8()).levels)).map(|t| t.join().unwrap()))
}

impl Packed {
    fn get() -> &'static Packed {
        static READ: OnceLock<Packed> = OnceLock::new();
        READ.get_or_init(Packed::read)
    }

    /// Make ready what a skin of this look is painted with.
    pub fn warm(look: &Look) {
        let packed = Packed::get();
        std::thread::scope(|s| {
            for men in [false, true] {
                if (if men { look.male } else { 1.0 - look.male }) > 0.0 {
                    s.spawn(move || if look.painted > 0.0 || look.pores > 0.0 { packed.brushed(men); } else { packed.skins(men); });
                }
            }
            if look.painted > 0.0 {
                s.spawn(|| { packed.form(); });
            }
            if look.abs > 0.0 {
                s.spawn(|| { packed.abs(); });
            }
            if look.shows != Default::default() {
                s.spawn(|| { packed.under(); });
            }
            if look.even > 0.0 {
                for men in [false, true] {
                    if (if men { look.male } else { 1.0 - look.male }) > 0.0 {
                        s.spawn(move || { packed.even(men); });
                    }
                }
            }
        });
    }

    fn read() -> Packed {
        std::thread::scope(|s| {
            let surface = image::load_from_memory(SURFACE).expect("the packed surface").into_luma8();
            let n = surface.width();
            let relief = image::imageops::crop_imm(&surface, 0, 0, n, n).to_image();
            let touch = image::imageops::crop_imm(&surface, 0, n, n, n / 2).to_image();
            let open = image::imageops::resize(&image::imageops::crop_imm(&touch, n / 2, 0, n / 2, n / 2).to_image(), n, n, image::imageops::FilterType::Triangle);
            let details = s.spawn(move || {
                let lines = image::load_from_memory(LINES).expect("the packed lines").into_luma8();
                let flush = image::load_from_memory(FLUSH).expect("the packed flush").into_rgb8();
                let flush = image::imageops::resize(&flush, lines.width(), lines.height(), image::imageops::FilterType::Triangle);
                let px = lines.pixels().zip(flush.pixels()).zip(open.pixels()).flat_map(|((l, f), o)| [l[0], f[0], f[1], o[0]]).collect();
                Texture::new(image::RgbaImage::from_raw(lines.width(), lines.height(), px).unwrap()).levels
            });
            Packed { skins: read(SKINS), men: OnceLock::new(), brushed_men: OnceLock::new(), details: details.join().unwrap(), relief, touch, brushed: OnceLock::new(), form: OnceLock::new(), abs: OnceLock::new(), under: OnceLock::new(), neck: OnceLock::new(), plain: OnceLock::new(), even: OnceLock::new(), even_men: OnceLock::new() }
        })
    }

    fn skins(&self, men: bool) -> &[Levels; 3] {
        if men { self.men.get_or_init(|| read(MALE)) } else { &self.skins }
    }

    fn brushed(&self, men: bool) -> &[Levels; 3] {
        (if men { &self.brushed_men } else { &self.brushed }).get_or_init(|| {
            self.skins(men).each_ref().map(|s| {
                let (n, _, px) = &s[1];
                let soft = paint::brushed(px, *n as usize, 7, 26.0);
                let soft = image::RgbaImage::from_raw(*n, *n, soft).unwrap();
                Texture::new(image::imageops::resize(&soft, n * 2, n * 2, image::imageops::FilterType::Triangle)).levels
            })
        })
    }

    /// What each skin's colour is to be multiplied by for its legs, knees and feet to be of the
    /// colour of its chest and belly: they were photographed redder, and the feet paler. What is
    /// small stays, and so do the face and most of what hands have of their own.
    fn even(&self, men: bool) -> &[Vec<[f32; 3]>; 3] {
        (if men { &self.even_men } else { &self.even }).get_or_init(|| {
            let (body, stood) = (Body::get(), crate::painting::stood());
            let run = &body.indices[body.parts[0].start..body.parts[0].start + body.parts[0].len];
            let mut next: Vec<Vec<u32>> = vec![vec![]; stood.len()];
            for t in run.as_chunks::<3>().0 {
                let t = t.map(|i| body.verts[i as usize] as usize);
                (0..3).for_each(|k| next[t[k]].extend([t[(k + 1) % 3] as u32, t[(k + 2) % 3] as u32]));
            }
            // Which places are the body's, and which it takes its colour from.
            let drawn: std::collections::BTreeSet<u32> = run.iter().copied().collect();
            let held = |v: usize, names: &[&str]| -> f32 { (0..4).filter(|k| names.iter().any(|n| body.joints[body.bones[v][*k] as usize].name.contains(n))).map(|k| body.weights[v][k]).sum() };
            let trunk = |v: usize| held(v, &["Spine"]) > 0.6;
            self.skins(men).each_ref().map(|s| {
                // Blurred a little already: the small size of it.
                let (n, _, px) = &s[3];
                let mut color = vec![[0f32; 4]; stood.len()];
                for i in &drawn {
                    let uv = body.uv[*i as usize];
                    let at = |x: f32| ((x - x.floor()) * *n as f32) as usize % *n as usize;
                    let p = (at(uv.y) * *n as usize + at(uv.x)) * 4;
                    let c = &mut color[body.verts[*i as usize] as usize];
                    (0..3).for_each(|k| c[k] += (px[p + k].max(1) as f32).ln());
                    c[3] += 1.0;
                }
                let mut soft: Vec<[f32; 3]> = color.iter().map(|c| [0, 1, 2].map(|k| c[k] / c[3].max(1.0))).collect();
                let mut near_knees = vec![];
                for round in 0..30 {
                    if round == 4 {
                        near_knees = soft.clone();
                    }
                    let was = soft.clone();
                    for (v, near) in next.iter().enumerate().filter(|x| !x.1.is_empty()) {
                        (0..3).for_each(|k| soft[v][k] = 0.4 * was[v][k] + 0.6 * near.iter().map(|w| was[*w as usize][k]).sum::<f32>() / near.len() as f32);
                    }
                }
                let of: Vec<usize> = (0..stood.len()).filter(|v| color[*v][3] > 0.0 && trunk(*v)).collect();
                let usual = [0, 1, 2].map(|k| of.iter().map(|v| soft[*v][k]).sum::<f32>() / of.len() as f32);
                // Knees are red in a smaller patch, and legs have nothing small to be kept.
                for (v, s) in soft.iter_mut().enumerate() {
                    let leg = held(v, &["Leg", "Foot"]);
                    (0..3).for_each(|k| s[k] += (near_knees[v][k] - s[k]) * leg);
                }
                let gain: Vec<[f32; 3]> = (0..stood.len()).map(|v| {
                    let k = (1.0 - held(v, &["Head", "Neck", "Eye"])).clamp(0.0, 1.0) * (1.0 - 0.45 * held(v, &["Hand"]));
                    [0, 1, 2].map(|c| ((usual[c] - soft[v][c]) * k).clamp(-0.5, 0.5).exp())
                }).collect();
                let of = [0, 1, 2].map(|c| paint::spread(&body.uv, run, &body.verts.iter().map(|v| gain[*v as usize][c]).collect::<Vec<_>>(), EVEN));
                (0..EVEN * EVEN).map(|i| [0, 1, 2].map(|c| if of[c][i] > 0.0 { of[c][i] } else { 1.0 })).collect()
            })
        })
    }

    fn form(&self) -> &[f32] {
        self.form.get_or_init(|| {
            let body = Body::get();
            let run = &body.indices[body.parts[0].start..body.parts[0].start + body.parts[0].len];
            let tris: Vec<[usize; 3]> = run.as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).collect();
            // As it lies under cloth there, so nothing more than that is drawn.
            let metres: Vec<_> = crate::body::usual().iter().map(|p| *p * 0.1).collect();
            let form = paint::form(&metres, &tris);
            // The neck isn't a hollow, though it is behind the chin: its shade is painted apart.
            let values: Vec<f32> = body.verts.iter().map(|v| form[*v as usize] * (1.0 - 0.8 * crate::painting::neck(crate::painting::stood()[*v as usize]))).collect();
            paint::spread(&body.uv, run, &values, self.relief.width() as usize)
        })
    }

    fn plain(&self) -> &[f32] {
        self.plain.get_or_init(|| {
            let body = Body::get();
            let run = &body.indices[body.parts[0].start..body.parts[0].start + body.parts[0].len];
            let values: Vec<f32> = body.verts.iter().map(|v| crate::body::usual()[*v as usize].y).collect();
            paint::spread(&body.uv, run, &values, self.relief.width() as usize).into_iter().map(under::plain).collect()
        })
    }

    fn abs(&self) -> &[f32] {
        self.abs.get_or_init(|| self.by_place(crate::painting::abs))
    }

    fn neck(&self) -> &[crate::neck::Fine] {
        self.neck.get_or_init(|| self.by_place(crate::neck::fine))
    }

    fn under(&self) -> &[[i8; 3]] {
        self.under.get_or_init(|| {
            // -128 where no skin is: it goes on past its edges there, or each would be a cliff.
            const NONE: i8 = -128;
            let mut out = self.by_place(|p| if p == Vec3::ZERO { [NONE; 3] } else { [crate::muscles::bones(p), crate::muscles::muscles(p), crate::muscles::chest(p)].map(|h| (h * 100.0).clamp(-127.0, 127.0) as i8) });
            let n = self.relief.width() as usize;
            // Each size half the last, of what there is; then each hole filled from the next one down.
            let mut sizes = vec![];
            let (mut of, mut w) = (&out, n);
            while w > 16 {
                let half: Vec<[i8; 3]> = (0..w * w / 4).map(|i| {
                    let (x, y) = (i % (w / 2) * 2, i / (w / 2) * 2);
                    let four = [y * w + x, y * w + x + 1, (y + 1) * w + x, (y + 1) * w + x + 1].map(|i| of[i]);
                    let many = four.iter().filter(|p| p[0] != NONE).count() as i32;
                    if many == 0 { [NONE; 3] } else { [0, 1, 2].map(|c| (four.iter().filter(|p| p[0] != NONE).map(|p| p[c] as i32).sum::<i32>() / many) as i8) }
                }).collect();
                sizes.push(half);
                (of, w) = (sizes.last().unwrap(), w / 2);
            }
            let hole = |i: usize| {
                let (mut x, mut y, mut w) = (i % n, i / n, n);
                for s in &sizes {
                    (x, y, w) = (x / 2, y / 2, w / 2);
                    if s[y * w + x][0] != NONE {
                        return s[y * w + x];
                    }
                }
                [0; 3]
            };
            let holes: Vec<(usize, [i8; 3])> = (0..n * n).filter(|i| out[*i][0] == NONE).map(|i| (i, hole(i))).collect();
            holes.into_iter().for_each(|(i, v)| out[i] = v);
            out
        })
    }

    /// Something of each texel by where on the body it is ([`crate::painting::stood`]).
    fn by_place<T: Send + Clone + Default>(&self, of: impl Fn(Vec3) -> T + Sync) -> Vec<T> {
        let body = Body::get();
        let run = &body.indices[body.parts[0].start..body.parts[0].start + body.parts[0].len];
        // Where each texel is, then what is there: smooth across the triangles.
        let (stood, n) = (crate::painting::stood(), self.relief.width() as usize);
        let at = |k: usize| paint::spread(&body.uv, run, &body.verts.iter().map(|v| stood[*v as usize][k]).collect::<Vec<_>>(), n);
        let [x, y, z] = std::thread::scope(|s| [0, 1, 2].map(|k| s.spawn(move || at(k))).map(|t| t.join().unwrap()));
        let mut out = vec![T::default(); n * n];
        std::thread::scope(|s| {
            for (part, out) in out.chunks_mut(n * n.div_ceil(8)).enumerate() {
                let (x, y, z, of) = (&x, &y, &z, &of);
                s.spawn(move || out.iter_mut().enumerate().for_each(|(i, o)| {
                    let i = part * n * n.div_ceil(8) + i;
                    *o = of(Vec3::new(x[i], y[i], z[i]));
                }));
            }
        });
        out
    }

}

impl Skins {
    pub fn read() -> Skins {
        Skins { packed: Packed::get(), cover: vec![], laid: None }
    }

    /// Lay out what this look has under the clothes: before painting it.
    pub fn lay(&mut self, look: &Look) {
        if self.laid.is_none_or(|l| !Layer::same_shape(&l, &look.under)) {
            self.cover = under::depths(&look.under, self.relief.width() as usize);
            self.laid = Some(look.under);
        }
    }

    /// Lay the painter's shadows and lights on the skin and the cloth, and stronger colour on the skin.
    fn painted(&self, look: &Look, px: &mut [u8], n: usize) {
        let form = self.form();
        let depth = self.cover[0].2.as_chunks::<4>().0;
        let k = look.painted;
        let run = n.div_ceil(8);
        std::thread::scope(|s| {
            for (part, px) in px.chunks_mut(run * n * 4).enumerate() {
                s.spawn(move || {
                    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let i = part * run * n + i;
                        let more = if inside(&depth[i]) > 20 { 0.0 } else { 0.2 * k };
                        let left = paint::shaded(form[i], k * (1.0 - 0.85 * look.flat), true);
                        let c: [f32; 3] = std::array::from_fn(|c| p[c] as f32 * left[c]);
                        let grey = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
                        (0..3).for_each(|j| p[j] = (grey + (c[j] - grey) * (1.0 + more)).clamp(0.0, 255.0) as u8);
                    }
                });
            }
        });
    }

    /// Bring the body's broad colour to that of its chest and belly.
    fn evened(&self, shares: &[(bool, usize, u32)], much: f32, px: &mut [u8]) {
        let n = crate::sheet::N;
        let depth = self.cover[0].2.as_chunks::<4>().0;
        let maps: Vec<(&[[f32; 3]], f32)> = shares.iter().filter(|x| x.2 > 0).map(|(men, i, k)| (&self.even(*men)[*i][..], *k as f32 / 256.0)).collect();
        let one: Vec<[f32; 3]> = (0..EVEN * EVEN).map(|i| [0, 1, 2].map(|c| 1.0 + (maps.iter().map(|(m, k)| m[i][c] * k).sum::<f32>() / maps.iter().map(|m| m.1).sum::<f32>() - 1.0) * much)).collect();
        let step = EVEN as f32 / n as f32;
        std::thread::scope(|s| {
            let run = n / 8;
            for (part, px) in px.chunks_mut(run * n * 4).enumerate() {
                let one = &one;
                s.spawn(move || {
                    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let i = part * run * n + i;
                        let skin = 1.0 - ((inside(&depth[i]) as f32 - 10.0) / 16.0).clamp(0.0, 1.0);
                        if skin <= 0.0 {
                            continue;
                        }
                        let (x, y) = (((i % n) as f32 + 0.5) * step - 0.5, ((i / n) as f32 + 0.5) * step - 0.5);
                        let (x, y) = (x.clamp(0.0, EVEN as f32 - 1.001), y.clamp(0.0, EVEN as f32 - 1.001));
                        let (a, b, u, v) = (x as usize, y as usize, x.fract(), y.fract());
                        for c in 0..3 {
                            let g = (one[b * EVEN + a][c] * (1.0 - u) + one[b * EVEN + a + 1][c] * u) * (1.0 - v) + (one[(b + 1) * EVEN + a][c] * (1.0 - u) + one[(b + 1) * EVEN + a + 1][c] * u) * v;
                            p[c] = (p[c] as f32 * (1.0 + (g - 1.0) * skin)).round().min(255.0) as u8;
                        }
                    }
                });
            }
        });
    }

    /// Draw the skin in to the one colour it has where nothing is on it. Freckles are laid on that
    /// again, and what ails someone is still seen.
    fn flatten(&self, look: &Look, px: &mut [u8]) {
        let n = crate::sheet::N;
        let depth = self.cover[0].2.as_chunks::<4>().0;
        let (x, y) = (n * 38 / 100, n * 17 / 100);
        let mut mean = [0f32; 3];
        for i in (y - 24..y + 24).flat_map(|y| (x - 24..x + 24).map(move |x| (y * n + x) * 4)) {
            (0..3).for_each(|c| mean[c] += px[i + c] as f32 / (48.0 * 48.0));
        }
        let details = self.details[0].2.as_chunks::<4>().0;
        for ((p, d), at) in px.as_chunks_mut::<4>().0.iter_mut().zip(details).zip(depth) {
            let k = look.flat * 0.95 * (1.0 - ((inside(at) as f32 - 10.0) / 16.0).clamp(0.0, 1.0));
            if k <= 0.0 {
                continue;
            }
            let tired = look.tired * d[2] as f32 / 255.0;
            (0..3).for_each(|c| p[c] = (p[c] as f32 + (mean[c] * (1.0 - tired * [0.28, 0.38, 0.33][c]) - p[c] as f32) * k).clamp(0.0, 255.0) as u8);
        }
        spot(px, n as u32, &Look { moles: 0.0, ..*look }, depth);
    }

    /// Lay a mannequin's body over the skin: one colour that is nobody's skin, and nothing under it
    /// to be seen. What is worn stays.
    fn plainly(&self, px: &mut [u8]) {
        let color = under::PLAIN.0;
        for ((p, k), depth) in px.as_chunks_mut::<4>().0.iter_mut().zip(self.plain()).zip(self.cover[0].2.as_chunks::<4>().0) {
            let k = k * (1.0 - ((inside(depth) as f32 - 12.0) / 16.0).clamp(0.0, 1.0));
            (0..3).for_each(|c| p[c] = (p[c] as f32 + (color[c] as f32 - p[c] as f32) * k).round() as u8);
        }
    }

    /// The skin for this look, darker for a `tone` under one and lighter over it, in MakeHuman's
    /// layout (RGBA, [`crate::sheet::N`] wide).
    pub fn mix<'a>(&'a self, look: &Look) -> Vec<u8> {
        let tone = look.tone;
        // Those it is made of, each with its share: the women's, the men's or both.
        let of: Vec<(bool, usize, u32)> = [(false, 1.0 - look.male), (true, look.male)].into_iter().filter(|x| x.1 > 0.0).flat_map(|(men, m)| (0..3).map(move |i| (men, i, m))).map(|(men, i, m)| (men, i, (look.shares[i] * m * 256.0).round() as u32)).collect();
        let toned: [u8; 256] = std::array::from_fn(|i| {
            let x = i as f32 / 255.0;
            let y = if tone < 1.0 { x * tone } else { 1.0 - (1.0 - x).powf(1.0 + (tone - 1.0) * 2.5) };
            (y * 255.0).round() as u8
        });
        // What each detail leaves of red, green and blue, in 4096ths.
        let table = |k: f32, left: [f32; 3]| -> Vec<[u32; 3]> { (0..256).map(|i| left.map(|l| ((1.0 - k * (1.0 - l) * i as f32 / 255.0) * 4096.0) as u32)).collect() };
        let (flush, tired) = (table(look.blush, [0.98, 0.74, 0.75]), table(look.tired, [0.72, 0.62, 0.67]));
        let lines: Vec<u32> = (0..256).map(|i| (((i as f32 - 128.0) / 200.0 * look.lined * DEEP).exp() * 4096.0) as u32).collect();
        // Light that gets in a hollow (beside the nose, under the lip, between fingers) has been
        // through skin: what is left of it is warm.
        let warm: Vec<[u32; 3]> = (0..256).map(|i| [0.12, 0.3, 0.34].map(|l| ((1.0 - l * (1.0 - i as f32 / 255.0)) * 4096.0) as u32)).collect();
        let detailed = look.lined > 0.0 || look.blush > 0.0 || look.tired > 0.0;
        // The cloth by how far inside it a texel is: how much of it shows, and its colour, darker
        // along its edge.
        let cloth = look.under.map(|u| -> Vec<[u32; 4]> {
            let color = u.map_or([0; 3], |u| u.color.0);
            (0..256)
                .map(|i| {
                    let d = i as f32 / 1000.0 - 0.02;
                    let (shows, hem) = (if u.is_some() { (d / 0.02 + 0.5).clamp(0.0, 1.0) } else { 0.0 }, (d / 0.02 - 5.5).clamp(0.0, 1.0));
                    let [r, g, b] = color.map(|c| (c as f32 * (0.78 + 0.22 * hem)) as u32);
                    [r, g, b, (shows * 256.0) as u32]
                })
                .collect()
        });
        // A waistband: lighter on a dark one, darker on a light one.
        let band = look.under[1].filter(|u| u.band).map(|u| {
            let c = u.color.0.map(|c| c as f32);
            let light = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11 > 110.0;
            c.map(|c| if light { c * 0.5 } else { c + (255.0 - c) * 0.6 })
        });
        let (shares, even) = (of.clone(), look.even);
        let mut px = {
                let l = 0;
                let (w, _, depth) = &self.cover[l];
                let details = &self.details[l].2;
                let from: Vec<(&'a [u8], u32)> = of.iter().map(|(men, i, k)| (&self.skins(*men)[*i][l].2[..], *k)).collect();
                let soft: Option<Vec<(&'a [u8], u32)>> = (look.painted > 0.0 || look.pores > 0.0).then(|| of.iter().map(|(men, i, k)| (&self.brushed(*men)[*i][l].2[..], *k)).collect());
                let much = (look.painted * 256.0) as u32;
                let pores = (look.pores * 1.3 * 256.0) as i32;
                let mut out = vec![255u8; depth.len()];
                let run = (out.len() / 8 / 4 * 4).max(4096);
                std::thread::scope(|s| {
                    for (n, out) in out.chunks_mut(run).enumerate() {
                        let at = n * run..n * run + out.len();
                        let cut = |of: &[(&'a [u8], u32)]| -> Vec<(&'a [[u8; 4]], u32)> { of.iter().map(|(f, k)| (f[at.clone()].as_chunks::<4>().0, *k)).collect() };
                        let (from, soft) = (cut(&from), soft.as_deref().map(cut));
                        let (depth, details) = (depth[at.clone()].as_chunks::<4>().0, details[at].as_chunks::<4>().0);
                        let (flush, tired, lines, cloth, toned, warm) = (&flush, &tired, &lines, &cloth, &toned, &warm);
                        let mut work = move || {
                            for (i, o) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                                // The top goes over the bottom.
                                let (upper, lower) = (cloth[0][depth[i][0] as usize], cloth[1][depth[i][1] as usize]);
                                let mut lower = lower;
                                if let Some(band) = band.filter(|_| depth[i][2] > 0) {
                                    let k = (depth[i][2] as f32 / 40.0).min(1.0);
                                    (0..3).for_each(|c| lower[c] = (lower[c] as f32 + (band[c] - lower[c] as f32) * k) as u32);
                                }
                                let d = &details[i];
                                for c3 in 0..3 {
                                    let sum = |of: &[(&[[u8; 4]], u32)]| ((of.iter().map(|(f, k)| f[i][c3] as u32 * k).sum::<u32>() + 128) >> 8).min(255);
                                    let mut x = sum(&from);
                                    if let Some(soft) = &soft {
                                        let s = sum(soft);
                                        let fine = ((x as i32 - s as i32) * pores) >> 8;
                                        x = (((x * (256 - much) + s * much) >> 8) as i32 + fine).clamp(0, 255) as u32;
                                    }
                                    let mut t = toned[x as usize] as u32;
                                    t = (t * warm[d[3] as usize][c3]) >> 12;
                                    if detailed {
                                        let left = (((lines[d[0] as usize] * flush[d[1] as usize][c3]) >> 12) * tired[d[2] as usize][c3]) >> 12;
                                        t = ((t * left) >> 12).min(255);
                                    }
                                    for cloth in [lower, upper] {
                                        t = (t * (256 - cloth[3]) + cloth[c3] * cloth[3]) >> 8;
                                    }
                                    o[c3] = t as u8;
                                }
                            }
                        };
                        if *w < 256 { work() } else { s.spawn(work); }
                    }
                });
                spot(&mut out, *w, look, depth.as_chunks::<4>().0);
                out
        };
        if even > 0.0 {
            self.evened(&shares, even, &mut px);
        }
        if look.flat > 0.0 {
            self.flatten(look, &mut px);
        }
        if look.painted > 0.0 {
            self.painted(look, &mut px, self.cover[0].0 as usize);
        }
        if look.warmth != 0.0 {
            let left = crate::painting::warmed(look.warmth);
            for (p, _) in px.as_chunks_mut::<4>().0.iter_mut().zip(self.cover[0].2.as_chunks::<4>().0).filter(|x| inside(x.1) <= 20) {
                let k = 1.0 - 0.85 * crate::painting::pale(p[2]);
                (0..3).for_each(|c| p[c] = (p[c] as f32 * (1.0 + (left[c] - 1.0) * k)).min(255.0) as u8);
            }
        }
        if look.tint.is_any() {
            // What skin is where nothing is on it, as `lay_out` has it.
            let n = crate::sheet::N;
            look.tint.paint(&mut px, (n * 38 / 100, n * 17 / 100), n, |i| 1.0 - ((inside(&self.cover[0].2.as_chunks::<4>().0[i]) as f32 - 10.0) / 20.0).clamp(0.0, 1.0));
        }
        if look.mannequin {
            self.plainly(&mut px);
        }
        px
    }

    /// The skin for this look, laid out as it is drawn ([`crate::sheet`]).
    pub fn lay_out(&self, look: &Look) -> Vec<u8> {
        let mut px = self.mix(look);
        if look.neck.is_any() {
            // What light gets into a hollow has been through skin; over a bone it is paler.
            let (depth, plain) = (self.cover[0].2.as_chunks::<4>().0, look.mannequin.then(|| self.plain()));
            for (i, (p, f)) in px.as_chunks_mut::<4>().0.iter_mut().zip(self.neck()).enumerate().filter(|x| *x.1.1 != [0; 3]) {
                let k = (1.0 - ((inside(&depth[i]) as f32 - 12.0) / 16.0).clamp(0.0, 1.0)) * plain.map_or(1.0, |p| 1.0 - p[i]) * (1.0 - 0.6 * look.flat);
                let (dark, pale) = (look.neck.dark(f) * k, 0.03 * (look.neck.at(f) / 4.0).clamp(0.0, 1.0) * k);
                (0..3).for_each(|c| p[c] = (p[c] as f32 * (1.0 - [0.2, 0.31, 0.34][c] * dark + pale)).clamp(0.0, 255.0) as u8);
            }
        }
        // Past its pieces, their usual colour: smaller sizes of it mix with that.
        let at = |x: usize, y: usize| px.as_chunks::<4>().0[y * crate::sheet::N + x];
        let usual = at(crate::sheet::N * 38 / 100, crate::sheet::N * 17 / 100);
        let mut px = crate::sheet::lay_out(&px, crate::sheet::N, false, usual);
        // Nothing that draws it would shade the inside of a mouth.
        for (i, k) in crate::sheet::throat(crate::sheet::N) {
            (0..3).for_each(|c| px[i * 4 + c] = (px[i * 4 + c] as f32 * (1.0 + ([0.42, 0.15, 0.14][c] - 1.0) * k)) as u8);
        }
        px
    }

    /// How much of a texel of the picture isn't under what is painted on as cloth.
    pub fn bare(&self, i: usize) -> f32 {
        let (x, y) = (i % (crate::sheet::N * 2), i / (crate::sheet::N * 2));
        if x >= crate::sheet::N {
            return 1.0;
        }
        1.0 - ((inside(&self.cover[0].2.as_chunks::<4>().0[y * crate::sheet::N + x]) as f32 - 12.0) / 16.0).clamp(0.0, 1.0)
    }

    /// How much of it is skin: not under such cloth, nor a mannequin's.
    pub fn skin(&self, look: &Look, i: usize) -> f32 {
        let (x, y) = (i % (crate::sheet::N * 2), i / (crate::sheet::N * 2));
        self.bare(i) * if look.mannequin && x < crate::sheet::N { 1.0 - self.plain()[y * crate::sheet::N + x] } else { 1.0 }
    }

    /// Paint that by hand.
    pub fn by_hand(&self, look: &Look, px: &mut [u8], cast: &crate::painting::Cast) {
        let depth = self.cover[0].2.as_chunks::<4>().0;
        let plain = look.mannequin.then(|| self.plain());
        crate::painting::lay(px, &look.much, look.hand, cast, |i| ((inside(&depth[i]) as f32 - 12.0) / 16.0).clamp(0.0, 1.0).max(plain.map_or(0.0, |p| p[i])));
    }

    /// What catches the light: pores and creases, the lines, and the weave of the cloth, as a
    /// normal map.
    pub fn relief(&self, look: &Look) -> Texture {
        let n = self.relief.width() as usize;
        let (relief, lines, depth) = (self.relief.as_raw(), &self.details[0].2, &self.cover[0].2);
        let abs = (look.abs > 0.0).then(|| self.abs());
        let shows = [look.shows.bones, look.shows.muscles, look.shows.chest].map(|k| k * crate::muscles::DEEP / 100.0 * (1.0 - 0.6 * look.painted));
        let under = (shows != [0.0; 3]).then(|| self.under());
        let plain = look.mannequin.then(|| self.plain());
        let neck = look.neck.is_any().then(|| self.neck());
        let height: Vec<f32> = (0..n * n)
            .map(|i| {
                let at: &[u8; 4] = depth[i * 4..i * 4 + 4].try_into().unwrap();
                let cloth = ((inside(at) as f32 - 10.0) / 20.0).clamp(0.0, 1.0);
                let mut skin = (1.0 - look.painted + look.pores) * (1.0 - 0.55 * look.natural) * (relief[i] as f32 / 255.0 - 0.5) * RELIEF + (1.0 - 0.6 * look.painted) * (lines[i * 4] as f32 - 128.0) / 200.0 * look.lined * LINE;
                if let Some(plain) = plain {
                    skin *= 1.0 - plain[i];
                }
                if let Some(abs) = abs {
                    skin += (1.0 - 0.6 * look.painted) * abs[i] * look.abs * ABS;
                }
                if let Some(under) = under {
                    // (A mannequin is smooth.)
                    skin += plain.map_or(1.0, |p| 1.0 - p[i]) * (0..3).map(|k| under[i][k] as f32 * shows[k]).sum::<f32>();
                }
                if let Some(neck) = neck {
                    // The mesh has the broad of it already.
                    skin += plain.map_or(1.0, |p| 1.0 - p[i]) * (1.0 - 0.6 * look.painted) * look.neck.at(&neck[i]) * NECK;
                }
                skin * (1.0 - 0.92 * look.flat) * (1.0 - cloth) + grain(i % n, i / n) * 0.12 * cloth
            })
            .collect();
        let map = normals(&height, n, 1.0).levels.swap_remove(0).2;
        let mut px = crate::sheet::lay_out(&map, n, true, [128, 128, 255, 255]);
        if look.natural > 0.0 {
            crate::natural::relief(&mut px, look.natural, |i| self.skin(look, i));
        }
        picture(px)
    }

    /// Occlusion in red, roughness in green, metal (none) in blue.
    pub fn touch(&self, look: &Look) -> Texture {
        let n = self.touch.height();
        let plain = look.mannequin.then(|| self.plain());
        let (w, _, depth) = &self.cover[1];
        assert_eq!(*w, n);
        let px = image::RgbaImage::from_fn(n, n, |x, y| {
            let i = (y * n + x) as usize * 4;
            let at: &[u8; 4] = depth[i..i + 4].try_into().unwrap();
            let cloth = inside(at) > 20;
            let rough = if cloth { 225 } else { self.touch.get_pixel(x, y)[0] };
            let k = plain.map_or(0.0, |p| p[(y * 2 * n * 2 + x * 2) as usize]);
            let shut = if look.neck.is_any() { 0.5 * look.neck.dark(&self.neck()[(y * 2 * n * 2 + x * 2) as usize]) * (1.0 - k) } else { 0.0 };
            let to = |a: u8, b: f32| (a as f32 + (b - a as f32) * k).round() as u8;
            let flat = |a: u8, b: f32| (a as f32 + (b - a as f32) * look.flat * 0.85).round() as u8;
            image::Rgba([(flat(to(self.touch.get_pixel(n + x, y)[0], 255.0), 255.0) as f32 * (1.0 - shut)) as u8, if cloth { rough } else { flat(to(rough, 170.0), 215.0) }, 0, 255])
        });
        let mut px = crate::sheet::lay_out(&px, n as usize, false, [255, 200, 0, 255]);
        for (i, k) in crate::sheet::throat(n as usize) {
            (px[i * 4], px[i * 4 + 1]) = ((px[i * 4] as f32 * (1.0 - 0.75 * k)) as u8, (px[i * 4 + 1] as f32 + (250.0 - px[i * 4 + 1] as f32) * k) as u8);
        }
        if look.natural > 0.0 {
            crate::natural::touch(&mut px, look.natural, |i| self.skin(look, i));
        }
        // Last, as it is so on glossy lips too.
        for (i, rough, shut) in crate::sheet::dull(n as usize) {
            (px[i * 4], px[i * 4 + 1]) = ((px[i * 4] as f32 * (1.0 - shut)) as u8, (px[i * 4 + 1] as f32 + (250.0 - px[i * 4 + 1] as f32) * rough) as u8);
        }
        picture(px)
    }
}

/// A picture twice as wide as it is high.
pub(crate) fn picture(px: Vec<u8>) -> Texture {
    let h = (px.len() / 8).isqrt() as u32;
    Texture::new(image::RgbaImage::from_raw(h * 2, h, px).expect("two squares"))
}

/// How far inside either a texel is.
fn inside(depth: &[u8; 4]) -> u8 {
    depth[0].max(depth[1])
}

/// An uneven weave: a height for each texel, the same every time.
pub(crate) fn grain(x: usize, y: usize) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 13;
    (h & 0xffff) as f32 / 65535.0 - 0.5
}

/// The normal map (glTF's: green up the picture) of a square height map `n` wide, whose
/// heights are in texels when `k` is one.
pub(crate) fn normals(height: &[f32], n: usize, k: f32) -> Texture {
    let mut px = vec![255u8; n * n * 4];
    let run = n.div_ceil(8).max(16);
    std::thread::scope(|s| {
        for (part, out) in px.chunks_mut(run * n * 4).enumerate() {
            s.spawn(move || {
                for (i, o) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let (x, y) = (i % n, part * run + i / n);
                    let at = |x: usize, y: usize| height[y.min(n - 1) * n + x.min(n - 1)];
                    let dx = (at(x + 1, y) - at(x.saturating_sub(1), y)) * 0.5 * k;
                    let dy = (at(x, y + 1) - at(x, y.saturating_sub(1))) * 0.5 * k;
                    let long = (dx * dx + dy * dy + 1.0).sqrt();
                    let byte = |v: f32| ((v / long * 0.5 + 0.5) * 255.0).round() as u8;
                    *o = [byte(-dx), byte(dy), byte(1.0), 255];
                }
            });
        }
    });
    Texture::new(image::RgbaImage::from_raw(n as u32, n as u32, px).unwrap())
}

/// Lay the freckles and moles on a level of the skin, `w` texels wide.
fn spot(px: &mut [u8], w: u32, look: &Look, depth: &[[u8; 4]]) {
    if (look.freckles.0 <= 0.0 && look.moles <= 0.0) || w < 64 {
        return;
    }
    let k = w as f32 / 2048.0;
    for s in SPOTS.as_chunks::<8>().0 {
        let short = |i: usize| u16::from_le_bytes([s[i], s[i + 1]]) as f32 / 16.0 * k;
        let (x, y, r, rank, shade) = (short(1), short(3), s[5] as f32 / 32.0 * k, s[6] as f32 / 255.0, s[7] as f32 / 255.0);
        let (many, dark, left) = if s[0] == 0 { (look.freckles.0, 0.4 + 0.6 * look.freckles.1, [0.66, 0.47, 0.33]) } else { (look.moles, 1.0, [0.38, 0.26, 0.22]) };
        // It comes in softly as the slider passes it.
        let here = ((many * 1.1 - rank) / 0.1).clamp(0.0, 1.0) * shade * dark;
        if here <= 0.0 {
            continue;
        }
        // Layer a texel wide, it is fainter instead of smaller.
        let (wide, faint) = (r.max(0.6), (r / 0.6).min(1.0).powi(2));
        let reach = wide + 0.7;
        for ty in (y - reach).max(0.0) as u32..=((y + reach) as u32).min(w - 1) {
            for tx in (x - reach).max(0.0) as u32..=((x + reach) as u32).min(w - 1) {
                let far = ((tx as f32 + 0.5 - x).powi(2) + (ty as f32 + 0.5 - y).powi(2)).sqrt();
                let a = ((wide + 0.7 - far) / 1.4).clamp(0.0, 1.0) * here * faint;
                let at = (ty * w + tx) as usize;
                if inside(&depth[at]) > 8 {
                    continue;
                }
                let at = at * 4;
                for c in 0..3 {
                    px[at + c] = (px[at + c] as f32 * (1.0 - a * (1.0 - left[c]))) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every detail only darkens skin, more of it darkens more places, and the cloth stays.
    #[test]
    fn details_are_laid_on_the_skin_and_never_on_the_cloth() {
        let mut skins = Skins::read();
        let under = [0, 1].map(|half| Some(under::cover(half, true, false)));
        skins.lay(&Look::of(&Settings::default(), under));
        let d = Settings::default();
        let of = |s: Settings| skins.mix(&Look::of(&s, under));
        let plain = of(d);
        let cloth = &skins.cover[0].2;
        let mut before = 0;
        for at in [0.3, 0.6, 1.0] {
            let px = of(d.with("freckles", at));
            assert!(px.iter().zip(&plain).all(|(a, b)| a <= b));
            let n = px.iter().zip(&plain).filter(|(a, b)| a < b).count();
            assert!(n > before + 1000, "{at}: {n} after {before}");
            before = n;
        }
        for (id, at) in [("wrinkles", 1.0), ("freckles", 1.0), ("moles", 1.0), ("blush", 1.0), ("tired", 1.0)] {
            let px = of(d.with(id, at));
            assert!(px != plain, "{id}");
            let on_cloth = px.iter().zip(&plain).enumerate().map(|(i, p)| (p, &cloth.as_chunks::<4>().0[i / 4])).filter(|((a, b), s)| inside(s) > 40 && a.abs_diff(**b) > 0).count();
            assert_eq!(on_cloth, 0, "{id}");
        }
    }

    /// Evened out, the legs are of the trunk's colour and what is fine in the skin is still
    /// there; muscles are in its relief only, and none are there unless asked for.
    #[test]
    fn skin_is_evened_out_and_muscles_are_in_its_relief() {
        let mut skins = Skins::read();
        let under = [0, 1].map(|half| Some(under::cover(half, true, false)));
        let d = Settings::default();
        skins.lay(&Look::of(&d, under));
        let of = |s: Settings| skins.mix(&Look::of(&s, under));
        let (plain, even) = (of(d), of(d.with("skin_even", 1.0)));
        let (body, n) = (Body::get(), crate::sheet::N);
        let held = |v: usize, names: [&str; 2]| (0..4).filter(|k| names.iter().any(|n| body.joints[body.bones[v][*k] as usize].name.ends_with(n))).map(|k| body.weights[v][k]).sum::<f32>();
        // How much redder than green it is on the whole where these bones both hold it.
        let red = |px: &[u8], pick: &dyn Fn(usize) -> bool| {
            let px = px.as_chunks::<4>().0;
            let of: Vec<f32> = body.indices[body.parts[0].start..body.parts[0].start + body.parts[0].len].iter().filter(|i| pick(body.verts[**i as usize] as usize)).filter_map(|i| {
                let uv = body.uv[*i as usize];
                let c = px[((uv.y.fract() * n as f32) as usize).min(n - 1) * n + ((uv.x.fract() * n as f32) as usize).min(n - 1)];
                (c[1] > 0).then(|| c[0] as f32 / c[1] as f32)
            }).collect();
            of.iter().sum::<f32>() / of.len() as f32
        };
        let knee = |v: usize| (0.3..0.7).contains(&held(v, ["LeftLeg", "RightLeg"])) && held(v, ["LeftUpLeg", "RightUpLeg"]) > 0.3;
        let trunk = |v: usize| held(v, ["Spine1", "Spine2"]) > 0.9;
        let apart = |px: &[u8]| (red(px, &knee) / red(px, &trunk) - 1.0).abs();
        assert!(apart(&plain) > 0.015 && apart(&even) < apart(&plain) * 0.75, "{} {}", apart(&plain), apart(&even));
        assert!(of(d.with("definition", 1.0)) == plain);
    }

    /// Skin takes any colour, dark and light; what is under the clothes keeps its own.
    #[test]
    fn skin_takes_any_colour_and_the_cloth_none() {
        let mut skins = Skins::read();
        let under = [0, 1].map(|half| Some(under::cover(half, true, false)));
        let d = Settings::default();
        skins.lay(&Look::of(&d, under));
        let of = |s: Settings| skins.mix(&Look::of(&s, under));
        let plain = of(d);
        let cloth = skins.cover[0].2.as_chunks::<4>().0;
        let mean = |px: &[u8]| {
            let all: Vec<_> = px.as_chunks::<4>().0.iter().zip(cloth).filter(|x| inside(x.1) == 0).map(|x| x.0).collect();
            [0, 1, 2].map(|c| all.iter().map(|p| p[c] as f32).sum::<f32>() / all.len() as f32)
        };
        let light = |c: [f32; 3]| c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
        // Which colour does nothing until there is some of it.
        assert!(of(d.with("skin_hue", 300.0).with("skin_vivid", 1.0)) == plain);
        for tone in [0.55, 1.0, 1.35] {
            let d = d.with("tone", tone);
            let was = mean(&of(d));
            for (hue, most) in [(0.0, 0), (120.0, 1), (240.0, 2)] {
                let c = mean(&of(d.with("skin_color", 1.0).with("skin_hue", hue).with("skin_vivid", 0.6)));
                assert!((0..3).all(|i| i == most || c[i] < c[most]), "{hue} is {c:?}");
                assert!((light(c) - light(was)).abs() < 6.0, "as light as it was: {was:?} to {c:?}");
            }
            let (black, white) = (mean(&of(d.with("skin_light", -1.0))), mean(&of(d.with("skin_light", 1.0))));
            assert!(light(black) < 45.0 && light(white) > 195.0, "{black:?} {white:?}");
            let grey = mean(&of(d.with("drained", 1.0)));
            assert!(grey[0] - grey[2] < 0.4 * (was[0] - was[2]), "{was:?} to {grey:?}");
        }
        let all = of(d.with("skin_color", 1.0).with("skin_light", -1.0).with("drained", 1.0));
        let changed = all.as_chunks::<4>().0.iter().zip(plain.as_chunks::<4>().0).zip(cloth).filter(|((a, b), at)| inside(at) > 40 && a != b).count();
        assert_eq!(changed, 0);
    }

    #[test]
    fn lines_come_with_age_and_the_slider_moves_them() {
        let at = |age: f32, w: f32| Settings::default().with("age", age).with("wrinkles", w).lined();
        assert_eq!((at(25.0, 0.0), at(80.0, 0.0), at(25.0, 1.0), at(90.0, -1.0)), (0.0, 1.0, 1.0, 0.0));
        assert!(at(50.0, 0.0) > 0.2 && at(50.0, 0.0) < at(65.0, 0.0));
    }
}
