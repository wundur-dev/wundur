//! A character as a model for a game: each thing worn its own mesh on one skeleton with
//! Mixamo's bone names, with only what an engine's own material can draw.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::json;
use wundur_render::glam::{IVec3, Mat4, Quat, Vec2, Vec3, Vec4};
use wundur_render::gltf::{self, Alpha, Animation, Channel, Interp, Material, Mesh, Model, Node, Path3, Prim, Shape, Texture};
use wundur_render::glb;

use crate::clips::{BUILT_IN_BY, Clips};
use crate::contact::Motion;
use crate::doc::{CharacterDoc, SLOTS, is_clothes};
use crate::wear::{credit_lines, credits};
use crate::Human;

#[derive(Clone, Debug)]
pub struct Options {
    /// At most about this many triangles (None: all there are).
    pub triangles: Option<usize>,
    /// The largest picture's width.
    pub texture: u32,
    /// Which animations go with it, by their place in the list.
    pub clips: Vec<usize>,
    /// Each animation made to fit this body and what it wears, as the live view shows it:
    /// hands kept out of the body and clothes, feet on the floor. Otherwise as it came.
    pub fit: bool,
    /// With the shapes of speaking ([`crate::mouth::SOUNDS`]). The blink is always there; with these
    /// or either of the next, so are teeth and a tongue.
    pub speech: bool,
    /// Which of the ready faces it has, each in one shape ([`crate::moods::MOODS`] and the character's own):
    /// all of them, for None.
    pub faces: Option<Vec<String>>,
    /// With the 52 shapes that face capture knows (ARKit's), of which the ready faces are made.
    pub capture: bool,
    /// With what a material for hair can use in further texture coordinates ([`crate::groom::told`]).
    pub hair: bool,
    /// With the bones that help where limbs bend and turn (`Helper_*`), if the character has them.
    /// The animations in the file move them. One that is added in an engine doesn't, and without
    /// their turns joints bend worse than with none of them ([`UNITY_JOINTS`] gives them).
    pub helpers: bool,
}

impl Default for Options {
    /// Everything a game is likely to use, as large as it is.
    fn default() -> Options {
        Options { triangles: None, texture: 2048, clips: vec![], fit: true, speech: true, faces: None, capture: false, hair: false, helpers: true }
    }
}

impl Options {
    /// The face's shapes a file has, in their order, of a character that has those ready faces.
    fn shapes(&self, all: &crate::moods::Faces) -> Vec<&'static str> {
        let sounds = |n: &str| crate::mouth::SOUNDS.iter().any(|s| s.0 == n);
        let asked = |n: &str| self.faces.as_ref().is_none_or(|f| f.iter().any(|f| all.named(f) == Some(n)));
        all.names().into_iter().filter(|n| *n == crate::BLINK || if all.parts(n).is_some() { asked(n) } else { self.speech && sounds(n) || self.capture && !n.starts_with("viseme_") }).collect()
    }

    /// Whether what is behind the lips is ever seen.
    pub fn mouth(&self) -> bool {
        self.speech || self.capture || self.faces.as_ref().is_none_or(|f| !f.is_empty())
    }
}

/// What was written.
#[derive(Debug)]
pub struct Exported {
    pub files: Vec<PathBuf>,
    pub bytes: usize,
    /// Each mesh's name and triangles.
    pub meshes: Vec<(String, usize)>,
    pub animations: usize,
}

const FPS: f32 = 30.0;

/// How dark the colour of hair is in a file, to look there as it does here.
const HAIR: f32 = 0.7;

/// What the skeleton is called in every file. Engines find a clip's bones by their path from
/// here, so it may not be called after the file: a character written again under another name
/// would lose its animations.
pub const SKELETON: &str = "Skeleton";

/// A component for Unity that moves the bones that help ([`Options::helpers`]) in any animation,
/// one that isn't in the file too: what [`crate::joints`] works out, worked out there. Checked
/// by hand in Unity against the animations of a file, which it matches to a few degrees.
pub const UNITY_JOINTS: &str = include_str!("../data/unity/WundurJoints.cs");
/// What it must be called there.
pub const UNITY_JOINTS_FILE: &str = "WundurJoints.cs";

/// The bones the eyes turn on, their left and their right, as Mixamo's characters that have some call them.
pub const EYES: [&str; 2] = ["mixamorig:LeftEye", "mixamorig:RightEye"];

/// How much deeper skin and clothes under other clothes lie in a file of fewer triangles, in metres.
const SUNK: f32 = 0.01;

/// From how many triangles on a file keeps all of what lids and lips are made of.
const FINE: usize = 25_000;

/// How wide the picture of what is under hair is.
const UNDER: usize = 1024;

/// What is known of a skin's corners: what of it matters where a file is to have fewer triangles.
pub struct Skin {
    /// Which place each corner is at. Those of a seam's two sides are at the same.
    pub at: Vec<usize>,
    /// Where each place is on the body everyone is made from (decimetres).
    pub from: Vec<Vec3>,
    /// Whether each corner is the head's.
    pub head: Vec<bool>,
    /// Whether nobody sees it under what is worn.
    pub hidden: Vec<bool>,
    /// From which corner on they are only there to make a face finer.
    pub finer: usize,
}

impl Skin {
    /// Our own body's.
    fn ours(human: &Human) -> Skin {
        let (face, body) = (crate::face::Face::get(), crate::data::Body::get());
        let head: Vec<bool> = (0..face.at.len()).map(crate::sheet::on_head).collect();
        let hidden = head.iter().enumerate().map(|(i, head)| !head && human.hidden.get(body.verts[i] as usize) == Some(&true)).collect();
        Skin { at: face.at.clone(), from: face.base.clone(), head, hidden, finer: face.own() }
    }

    fn from(&self, corner: usize) -> Vec3 {
        self.from[self.at[corner]]
    }
}

/// What a file of somebody is made of: their skin, then each thing they wear, and what is behind their
/// lips last, each held by the body's bones and with the shapes a face gives it. [`model`] gathers
/// those of our own body; whoever is drawn in another skin brings theirs.
pub struct Things {
    /// The slot of each ("body" is the skin's), and what its mesh is called.
    pub names: Vec<(&'static str, &'static str)>,
    /// The skin's second coordinates are where it is laid on its pictures; its first are where
    /// nothing is stretched, by which it is settled which of its triangles can go.
    pub prims: Vec<Prim>,
    pub materials: Vec<Material>,
    /// The skin's own come first.
    pub images: Vec<Option<Texture>>,
    pub skin: Skin,
    /// What each eye turns round, their left and their right.
    pub eyes: Option<[Vec3; 2]>,
    /// Where on the skin's picture hair lies over it, which part that is, and how much is hidden by it.
    under: Option<(usize, Vec<f32>)>,
}

/// Where a line from `p` along `way` goes through a triangle: how far off, and how far across it
/// towards its second and third corner.
fn hit([a, b, c]: [Vec3; 3], p: Vec3, way: Vec3) -> Option<(f32, f32, f32)> {
    let (u, v) = (b - a, c - a);
    let h = way.cross(v);
    let d = u.dot(h);
    if d.abs() < 1e-12 {
        return None;
    }
    let from = p - a;
    let x = from.dot(h) / d;
    let q = from.cross(u);
    let y = way.dot(q) / d;
    let far = v.dot(q) / d;
    (x >= 0.0 && y >= 0.0 && x + y <= 1.0 && far > 0.0).then_some((far, x, y))
}

/// How far it is from `p` along `way` (of length one) to a triangle, if that is less than `most`.
fn ahead(tris: &[[Vec3; 3]], p: Vec3, way: Vec3, most: f32) -> Option<f32> {
    let mut near = most;
    for [a, b, c] in tris {
        if a.distance_squared(p).min(b.distance_squared(p)).min(c.distance_squared(p)) > 0.01 {
            continue;
        }
        if let Some((far, ..)) = hit([*a, *b, *c], p, way).filter(|h| h.0 < near) {
            near = far;
        }
    }
    (near < most).then_some(near)
}

/// How each vertex of clothes that lie under other clothes goes deeper, though not into the skin
/// or the clothes under them: a shirt just inside the edge of a jacket comes through it
/// otherwise. All at one place go the same way, or it would come apart there.
fn deeper(own: &Prim, over: &[[Vec3; 3]], skin: &[[Vec3; 3]]) -> Vec<Vec3> {
    /// How far it stays over what is under it.
    const OVER: f32 = 0.004;
    let mut by = vec![Vec3::ZERO; own.positions.len()];
    let Some(normals) = &own.normals else { return by };
    let place = |i: usize| (own.positions[i] * 1e5).round().as_ivec3();
    let mut out = HashMap::<_, Vec3>::new();
    own.indices.iter().for_each(|i| *out.entry(place(*i as usize)).or_default() += normals[*i as usize]);
    let mut known = HashMap::<_, Vec3>::new();
    for i in own.indices.iter().map(|i| *i as usize) {
        by[i] = *known.entry(place(i)).or_insert_with(|| {
            let (p, way) = (own.positions[i], out[&place(i)].normalize_or_zero());
            if way == Vec3::ZERO || ahead(over, p + way * 5e-4, way, 0.04).is_none() {
                return Vec3::ZERO;
            }
            let under = |of: &[[Vec3; 3]]| ahead(of, p - way * 5e-4, -way, SUNK + OVER);
            let far = under(skin).into_iter().chain(under(over)).fold(SUNK + OVER, f32::min);
            -way * (far - OVER).max(0.0)
        });
    }
    // Nor into skin that comes up between them, under one of its large triangles: that goes only as deep as there is room.
    for _ in 0..3 {
        let mut less = HashMap::<_, f32>::new();
        for t in own.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).filter(|t| t.iter().any(|i| by[*i] != Vec3::ZERO)) {
            let middle = t.iter().map(|i| own.positions[*i]).sum::<Vec3>() / 3.0;
            let round = t.iter().map(|i| own.positions[*i].distance(middle)).fold(0.0, f32::max) + 0.03;
            let near: Vec<[Vec3; 3]> = skin.iter().filter(|u| u.iter().any(|p| p.distance_squared(middle) < round * round)).copied().collect();
            for k in &SPOTS[3..] {
                let mix = |of: &[Vec3]| (0..3).map(|c| of[t[c]] * k[c]).sum::<Vec3>();
                let (at, down) = (mix(&own.positions), mix(&by));
                let deep = down.length();
                if deep > 1e-4 && let Some(far) = ahead(&near, at + down / deep * 5e-4, down / deep, deep + OVER) {
                    let share = ((far - OVER) / deep).clamp(0.0, 1.0);
                    t.iter().for_each(|i| { let l = less.entry(place(*i)).or_insert(1.0); *l = l.min(share); });
                }
            }
        }
        if less.is_empty() {
            break;
        }
        own.indices.iter().map(|i| *i as usize).collect::<std::collections::BTreeSet<_>>().into_iter().filter_map(|i| Some((i, less.get(&place(i))?))).for_each(|(i, share)| by[i] *= *share);
    }
    by
}

/// Where on the skin's picture hair lies over it, [`UNDER`] wide and half as high: 1 where nothing
/// is seen of the skin, down to 0 at the hairline and wherever there is none.
fn under_hair(skin: &Prim, of: &Skin, laid: &[Vec2], hair: &Prim, picture: &Texture) -> Vec<f32> {
    /// How near the edge of hair the skin stays as it is, and from where on it is all its colour (metres).
    const EDGE: (f32, f32) = (0.004, 0.008);
    let mut out = vec![0.0f32; UNDER * UNDER / 2];
    let (Some(normals), Some(uv)) = (&skin.normals, &hair.uv0) else { return out };
    let (w, h, px) = &picture.levels[0];
    let opaque = |at: Vec2| {
        let on = |v: f32, n: u32| ((v.rem_euclid(1.0) * n as f32) as u32).min(n - 1) as usize;
        px[(on(at.y, *h) * *w as usize + on(at.x, *w)) * 4 + 3] > 100
    };
    let known = std::cell::RefCell::new(HashMap::<usize, f32>::new());
    // How much of a place's surroundings hair takes up.
    let hidden = |i: usize| -> f32 {
        *known.borrow_mut().entry(of.at[i]).or_insert_with(|| {
            let (p, out) = (skin.positions[i], normals[i].normalize_or_zero());
            let near: Vec<[usize; 3]> = hair.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).filter(|t| t.iter().any(|i| hair.positions[*i].distance_squared(p) < 0.0036)).collect();
            let (a, b) = out.any_orthonormal_pair();
            let ways = [Vec3::ZERO, a, -a, b, -b].map(|d| (out + d * 0.5).normalize());
            let hidden = ways.iter().filter(|way| near.iter().any(|t| {
                hit(t.map(|i| hair.positions[i]), p - **way * 0.002, **way).is_some_and(|(far, x, y)| far < 0.05 && opaque(uv[t[0]] * (1.0 - x - y) + uv[t[1]] * x + uv[t[2]] * y))
            })).count();
            hidden as f32 / ways.len() as f32
        })
    };
    let head: Vec<usize> = (0..skin.positions.len()).filter(|i| of.head[*i]).collect();
    let much = |i: usize| -> f32 {
        let from = of.from(i);
        let (az, el) = crate::hairdo::round(from);
        // Not the forehead under a fringe, nor the ears and the neck under long hair.
        let above = el - crate::grown::first(az);
        let (grows, begins) = (crate::hairdo::smooth(1.0, 7.0, above), crate::hairdo::smooth(0.5, 2.0, above));
        if !of.head[i] || from.y < 6.6 || begins == 0.0 || crate::hairdo::Skull::get().off(from).abs() > 0.12 {
            return 0.0;
        }
        let over = grows * crate::hairdo::smooth(0.3, 0.9, hidden(i));
        if grows == 1.0 || hidden(i) < 1.0 {
            return over;
        }
        // Where it only just begins, what has hair well past it on all sides. Nearer to its edge the skin would be dark in
        // front of what is left of the hair.
        let far = |j: &usize| skin.positions[*j].distance(skin.positions[i]);
        let edge = head.iter().filter(|j| far(j) < EDGE.1 && hidden(**j) < 1.0).map(far).fold(EDGE.1, f32::min);
        over.max(begins * crate::hairdo::smooth(EDGE.0, EDGE.1, edge))
    };
    for t in skin.indices.as_chunks::<3>().0 {
        let k = t.map(|i| much(i as usize));
        if k == [0.0; 3] {
            continue;
        }
        let [a, b, c] = t.map(|i| laid[i as usize] * Vec2::new(UNDER as f32, UNDER as f32 / 2.0));
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-6 {
            continue;
        }
        // A little past its edges, or the seams between the picture's pieces show.
        let (lo, hi) = (a.min(b).min(c) - 1.5, a.max(b).max(c) + 1.5);
        for y in lo.y.max(0.0) as usize..=(hi.y as usize).min(UNDER / 2 - 1) {
            for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(UNDER - 1) {
                let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let on = [(c - b).perp_dot(at - b), (a - c).perp_dot(at - c), (b - a).perp_dot(at - a)].map(|v| v / area);
                let past = |v: f32, long: f32| v * area.abs() / long.max(1e-3) > -1.5;
                if past(on[0], b.distance(c)) && past(on[1], c.distance(a)) && past(on[2], a.distance(b)) {
                    let on = on.map(|v| v.max(0.0));
                    let here = (on[0] * k[0] + on[1] * k[1] + on[2] * k[2]) / (on[0] + on[1] + on[2]);
                    let o = &mut out[y * UNDER + x];
                    *o = o.max(here);
                }
            }
        }
    }
    out
}

/// The skin's places with the middle of the face drawn larger, and what is round it less so.
fn face_larger(skin: &[Vec3], of: &Skin) -> Vec<Vec3> {
    /// Just above the mouth on the packed body: the chin, whose shape a face is known by, is as near as the brows.
    const FACE: Vec3 = Vec3::new(0.0, 6.85, 1.35);
    const LARGER: f32 = 1.5;
    let much: Vec<f32> = (0..skin.len()).map(|i| crate::hairdo::smooth(1.15, 0.5, of.from(i).distance(FACE))).collect();
    let middle = skin.iter().zip(&much).fold(Vec4::ZERO, |s, (p, k)| s + p.extend(1.0) * *k);
    let middle = middle.truncate() / middle.w.max(1e-6);
    skin.iter().zip(&much).map(|(p, k)| *p + (*p - middle) * *k * LARGER).collect()
}

/// The skin's picture with what hair lies over in that hair's colour, in its own shade.
fn as_hair(skin: &Texture, under: &[f32], hair: &Texture) -> Texture {
    let (mut sum, mut n) = ([0.0f64; 3], 0.0);
    for p in hair.levels[0].2.as_chunks::<4>().0.iter().filter(|p| p[3] > 100) {
        (0..3).for_each(|c| sum[c] += f64::from(p[c]));
        n += 1.0;
    }
    let color = sum.map(|c| (c / f64::max(n, 1.0) * 0.85) as f32);
    let (w, h, mut px) = skin.levels[0].clone();
    let scale = UNDER as f32 / w as f32;
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % w) as f32, (i as u32 / w) as f32);
        // Between the four round it.
        let (x, y) = (((x + 0.5) * scale - 0.5).max(0.0), ((y + 0.5) * scale - 0.5).max(0.0));
        let at = |x: usize, y: usize| under[y.min(UNDER / 2 - 1) * UNDER + x.min(UNDER - 1)];
        let (l, t) = (x as usize, y as usize);
        let across = |y: usize| at(l, y) + (at(l + 1, y) - at(l, y)) * x.fract();
        let k = 0.95 * (across(t) + (across(t + 1) - across(t)) * y.fract());
        (0..3).for_each(|c| p[c] = (f32::from(p[c]) + (color[c] - f32::from(p[c])) * k) as u8);
    }
    Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
}

/// Hair's picture so that dark curls are seen on it, `much` (0 to 1). In black hair one strand is a
/// few shades of black from the next: here it is the light along them that tells them apart, which an
/// engine's own material doesn't do. So those that lie in front are lighter in the picture itself, and
/// what is between them darker.
fn curls_told(hair: &mut Texture, much: f32) {
    let light = |p: &[u8; 4]| 0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2]);
    let (w, h, mut px) = hair.levels[0].clone();
    let all = px.as_chunks_mut::<4>().0;
    let (mut sum, mut n) = ([0.0f64; 3], 0.0f64);
    for p in all.iter().filter(|p| p[3] > 100) {
        (0..3).for_each(|c| sum[c] += f64::from(p[c]));
        n += 1.0;
    }
    let color = sum.map(|c| (c / n.max(1.0)) as f32);
    let usual = (0.3 * color[0] + 0.59 * color[1] + 0.11 * color[2]).max(1.0);
    // Lighter hair shows them as it is.
    let much = much * crate::hairdo::smooth(70.0, 20.0, usual);
    if much <= 0.0 {
        return;
    }
    for p in all.iter_mut() {
        let by = light(p).max(0.5) / usual;
        let (k, more) = (1.0 + (by.powf(0.6).min(1.0) - 1.0) * much, 46.0 * much * crate::hairdo::smooth(0.75, 2.0, by));
        (0..3).for_each(|c| p[c] = (f32::from(p[c]) * k + more * (0.8 + 0.2 * color[c] / usual)).min(255.0) as u8);
    }
    *hair = Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap());
}

/// The character as it stands, as a model of its own. Its skin and lashes have the eyes shut as
/// another shape (`Blink`), and its skin, all that lies on it, its teeth and its tongue those of
/// speaking, the ready faces and what they are made of, as asked for; at rest none is taken on. Every
/// mesh that a face moves has them all, in one order, some of them empty.
/// `motion` is what is decided about fitting each animation; with none, they go as they came.
pub fn model(human: &mut Human, clips: &Clips, motion: Option<&Motion>, o: &Options) -> Model {
    let was = *human.settings();
    if !o.helpers && was.of("natural_joints") > 0.0 {
        human.set(was.with("natural_joints", 0.0));
        let m = model(human, clips, motion, o);
        human.set(was);
        return m;
    }
    human.paint();
    let shapes = o.shapes(human.faces());
    human.learn(&shapes);
    let mut things = Things::ours(human, &shapes, o.mouth());
    things.lighten(human, o);
    things.into_model(human, clips, motion, o)
}

/// What the mesh of each slot worn is called, and of the mouth.
pub fn label(slot: &str) -> &'static str {
    let own = crate::growths::label(slot).or(match slot { crate::wet::SLOT => Some(crate::wet::LABEL), crate::gear::LENSES => Some(crate::gear::LABEL), _ => None });
    own.unwrap_or_else(|| SLOTS.iter().find(|x| x.0 == slot).map_or("Mouth", |x| x.1))
}

impl Things {
    /// These parts of `human`, the skin first; not thinned out yet. The eyes turn round `eyes`, on bones of
    /// their own, the first two after those there are.
    pub fn new(human: &Human, names: Vec<(&'static str, &'static str)>, mut prims: Vec<Prim>, materials: Vec<Material>, images: Vec<Option<Texture>>, skin: Skin, eyes: Option<[Vec3; 2]>) -> Things {
        let joints = human.model.nodes.len() - 1;
        for (p, (slot, _)) in prims.iter_mut().zip(&names).filter(|x| eyes.is_some() && matches!(x.1.0, "eyes" | crate::wet::SLOT)) {
            // What lies at the lids stays there.
            let stays = if *slot == crate::wet::SLOT { crate::wet::stays() } else { vec![] };
            let (Some(of), Some(much)) = (&mut p.joints, &mut p.weights) else { continue };
            for (v, at) in p.positions.iter().enumerate().filter(|x| stays.binary_search(&x.0).is_err()) {
                (of[v], much[v]) = ([(joints + usize::from(at.x < 0.0)) as u16, 0, 0, 0], Vec4::X);
            }
        }
        Things { names, prims, materials, images, skin, eyes, under: None }
    }

    /// Those of our own body, with these of its face's shapes, and with or without its `mouth`.
    fn ours(human: &Human, shapes: &[&'static str], mouth: bool) -> Things {
        let from = &human.model;
        let names: Vec<(&str, &str)> = std::iter::once(("body", "Body")).chain(human.slots().map(|s| (s, label(s)))).filter(|n| mouth || n.0 != crate::mouth::SLOT).collect();
        // Not the outline: an engine draws its own, as wide on the screen from near and far.
        let things = names.len();
        let mut prims = from.meshes[0].prims[..things].to_vec();
        // The live view may have looked at others, and in another order. What a face moves has all that are
        // asked for, so that one list of them does for every mesh.
        for p in &mut prims {
            let mut all = std::mem::take(&mut p.shapes);
            let known: Vec<Option<Shape>> = shapes.iter().map(|n| all.iter().position(|s| s.name == *n).map(|i| all.swap_remove(i))).collect();
            if known.iter().any(Option::is_some) {
                let still = vec![Vec3::ZERO; p.positions.len()];
                p.shapes = known.into_iter().zip(shapes).map(|(s, n)| s.unwrap_or_else(|| Shape { name: n.to_string(), positions: still.clone(), normals: None })).collect();
            }
        }
        // Which of its triangles go is settled in the body's own layout, where nothing is stretched.
        let face = crate::face::Face::get();
        let mut own = crate::data::Body::get().uv[..face.own()].to_vec();
        own.extend(face.between(&own));
        let laid = prims[0].uv0.replace(own);
        prims[0].uv1 = laid;
        let eyes = names.iter().position(|n| n.0 == "eyes").and_then(|i| turn_round(&prims[i].positions));
        Things::new(human, names, prims, from.materials[..things].to_vec(), from.images.clone(), Skin::ours(human), eyes)
    }

    /// Bring them down to as few triangles as are asked for.
    pub fn lighten(&mut self, human: &Human, o: &Options) {
        let Things { names, prims, materials, images, skin: of, under, .. } = self;
        let things = names.len();
        for (p, (slot, _)) in prims.iter_mut().zip(&*names).skip(1) {
            if !o.hair {
                // Of use to the live view alone.
                p.uv1 = None;
            } else if let Some(told) = human.worn.iter().find(|w| *slot == "hair" && w.slot() == "hair").and_then(crate::wear::Piece::told) {
                (p.uv1, p.told) = (None, told);
            }
        }
        let shapes: Vec<String> = prims[0].shapes.iter().map(|s| s.name.clone()).collect();
        // Faces are read from their eyes, brows and lashes, which are small: the rest makes way.
        // So do clothes made of few triangles already, for how many there are to be: with fewer they
        // lose their shape. Not a shirt under a jacket, of which little is seen.
        let jacket = names.iter().any(|n| n.0 == "outer");
        let under_jacket = |slot: &str| jacket && matches!(slot, "top" | "whole");
        let enough = o.triangles.map_or(0, |most| most / 9).min(2100);
        let few: Vec<&str> = names.iter().zip(&*prims).filter(|(n, p)| is_clothes(n.0) && !under_jacket(n.0) && p.indices.len() / 3 < enough).map(|x| x.0.0).collect();
        let small = |slot: &str| matches!(slot, "eyes" | "brows" | "lashes" | crate::mouth::SLOT | crate::wet::SLOT | crate::gear::LENSES) || few.contains(&slot);
        if let Some(most) = o.triangles.filter(|most| *most < prims.iter().map(|p| p.indices.len() / 3).sum()) {
            // Thinned out, hair no longer covers all the skin under it, which then takes its colour.
            let hair = names.iter().position(|n| n.0 == "hair");
            let picture = hair.and_then(|i| materials[i].base_tex.as_ref()).and_then(|t| images[t.image?].as_ref());
            if let (Some(i), Some(picture), Some(laid)) = (hair, picture, &prims[0].uv1) {
                *under = Some((i, under_hair(&prims[0], of, laid, &prims[i], picture)));
            }
            // With fewer triangles, skin that curves in under cloth is cut across, and would come out
            // through it: what is left of it under there goes deeper first. (Not the head's, under
            // hair or a hat: the lids shut over the eyes by a hair's breadth.)
            let skin = &mut prims[0];
            if let Some(out) = &skin.normals {
                for (i, p) in skin.positions.iter_mut().enumerate().filter(|x| of.hidden[x.0]) {
                    *p -= out[i].normalize_or_zero() * SUNK;
                }
            }
            let tris = |p: &Prim| -> Vec<[Vec3; 3]> { p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| p.positions[i as usize])).collect() };
            let cloth = |i: &usize| is_clothes(names[*i].0) && !crate::doc::is_on_head(names[*i].0);
            let all: Vec<Vec<[Vec3; 3]>> = prims.iter().map(tris).collect();
            let mut covered = vec![];
            let tucked = human.tucked();
            for i in (0..things).filter(cloth) {
                let over: Vec<[Vec3; 3]> = (0..things).filter(cloth).filter(|j| *j != i).flat_map(|j| all[j].iter().copied()).collect();
                let mut by = deeper(&prims[i], &over, &all[0]);
                if tucked && names[i].0 == "bottom" {
                    // A waistband faces the shirt that is tucked into it: it makes a little room for it.
                    by.iter_mut().for_each(|d| *d *= 0.2);
                }
                prims[i].positions.iter_mut().zip(&by).for_each(|(p, d)| *p += *d);
                covered.push((i, by));
            }
            // How much of the file hair may keep, however little that leaves the rest. A hat has most
            // of it in it, where none is drawn, and what comes out from under it needs less.
            let mut for_hair = most * 3 / 10;
            if let Some(on) = names.iter().position(|n| n.0 == crate::hats::SLOT) {
                if let (Some(i), Some(piece)) = (hair, human.worn.iter().find(|w| w.slot() == "hair")) {
                    let many = |all: &[u32], beard: bool| all.as_chunks::<3>().0.iter().filter(|t| piece.is_beard(t[0] as usize) == beard).count();
                    let out = many(&prims[i].indices, false) as f32 / many(piece.all(), false).max(1) as f32;
                    for_hair = for_hair.min((for_hair as f32 * out.min(1.0).powf(0.75)) as usize + many(&prims[i].indices, true));
                }
                // All on a head goes with it: what can't be seen there now never can. (Hair that isn't
                // grown is see-through in places.)
                let head: Vec<[Vec3; 3]> = prims[0].indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| of.head[*i as usize])).map(|t| t.map(|i| prims[0].positions[i as usize])).collect();
                let solid = hair.filter(|_| human.wears_grown());
                for i in solid.into_iter().chain([on]) {
                    let others = [&head[..], &solid.into_iter().chain([on]).filter(|j| *j != i).flat_map(|j| tris(&prims[j])).collect::<Vec<_>>()].concat();
                    let seen = seen(&tris(&prims[i]), &others, false);
                    let p = &mut prims[i];
                    p.indices = p.indices.as_chunks::<3>().0.iter().zip(seen).filter(|x| x.1).flat_map(|x| *x.0).collect();
                }
            }
            // The undercut's separate locks are closed and far enough apart to keep both sides and
            // their own light.
            let closed = human.settings().of("lock_separation") > 0.0 && human.wears_undercut();
            // Grown hair is few triangles as it is, and one closed mass: it stays whole and keeps its
            // own light, unless there is hardly room for the rest.
            let grown = human.wears_grown();
            if let Some(i) = hair.filter(|_| !closed && !grown) {
                let (skin, rest) = prims.split_at_mut(1);
                one_sided(&mut rest[i - 1], &skin[0], &of.head);
            }
            // Of a face, what no one ever sees goes: how far the ears and the nose go in, the roots of
            // the teeth. (The eyes stay as they are: they turn.)
            let mut teeth_left = 1.0;
            {
                let on = |n: &str| names.iter().position(|x| x.0 == n);
                let face: Vec<usize> = [Some(0), on("eyes"), on(crate::mouth::SLOT)].into_iter().flatten().collect();
                let head = |i: usize, t: &[u32; 3]| i > 0 || t.iter().all(|c| of.head[*c as usize]);
                let parts: Vec<Prim> = face.iter().map(|i| {
                    let mut p = prims[*i].clone();
                    p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| head(*i, t)).flatten().copied().collect();
                    p
                }).collect();
                for (i, never) in face.iter().zip(never_seen(&parts, &shapes)).filter(|x| names[*x.0].0 != "eyes") {
                    let p = &mut prims[*i];
                    let mut never = never.into_iter();
                    let was = p.indices.len();
                    p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| !head(*i, t) || !never.next().unwrap_or(false)).flatten().copied().collect();
                    if *i > 0 {
                        teeth_left = p.indices.len() as f32 / was.max(1) as f32;
                    }
                }
            }
            // Little is seen of the teeth, but with fewer than this they are fangs.
            if o.mouth() && let Some(teeth) = prims.last_mut() {
                glb::simplify(teeth, ((most / 20).max(1000) as f32 * teeth_left) as usize, true, &[]);
            }
            // Eyes are round and the water on them flat: far fewer do from where such a file is seen.
            for (p, (slot, _)) in prims.iter_mut().zip(&*names) {
                match *slot {
                    "eyes" => glb::simplify(p, (most / 25).max(300), false, &[]),
                    "brows" => glb::simplify(p, (most / 45).max(200), false, &[]),
                    crate::wet::SLOT => glb::simplify(p, (most / 45).max(160), false, &[]),
                    _ => {}
                }
            }
            // The lids, with the skin round them that hardly moves, and the lips stay whole, to shut
            // and to speak: all make way for them, not the rest of the face alone.
            let mut whole: Vec<bool> = prims[0].shapes.iter().find(|s| s.name == crate::BLINK).map_or_else(Vec::new, |s| s.positions.iter().map(|d| d.length() > 0.0003).collect());
            whole.resize(prims[0].positions.len(), false);
            if o.mouth() {
                whole.iter_mut().enumerate().for_each(|(i, w)| *w |= crate::mouth::is_lip(of.from(i)));
            }
            // The corners that make a face finer are for one seen up close.
            if most < FINE {
                whole[of.finer..].fill(false);
            }
            // Hair first: it is loose locks, all of which must stay, so it may not come down as far
            // as its share. The rest share what it leaves.
            for hair in [true, false] {
                if hair && grown {
                    // Strips of it that begin at the hairline stay there, or that would move up the forehead.
                    let held = human.worn.iter().find(|w| w.slot() == "hair").map_or_else(Vec::new, crate::wear::Piece::hairline);
                    prims.iter_mut().zip(&*names).filter(|x| x.1.0 == "hair").for_each(|(p, _)| glb::simplify(p, for_hair, false, &held));
                    continue;
                }
                let cut = |slot: &str| !small(slot) && (hair || slot != "hair");
                let count = |cuts: bool| prims.iter().zip(&*names).filter(|x| cut(x.1.0) == cuts).map(|x| x.0.indices.len() / 3).sum::<usize>();
                let lids = glb::held(&prims[0], &whole);
                // Hair of many separate locks can take more than the whole budget. The body and clothes
                // keep a third of it all the same: rather too many triangles than nobody there.
                let room = most.saturating_sub(count(false) + lids).max(if hair { 0 } else { most / 3 });
                // By how much each is seen: what is worn on the trunk is large and has folds, edges and
                // pockets, and comes apart first; shoes are small, and made of as many.
                let weight = |slot: &str| match slot { _ if under_jacket(slot) => 2.4, "outer" | "top" | "whole" => 1.7, "shoes" => 0.45, "body" => 0.8, _ => 1.0 };
                // (What a face is finer by is no reason for more of a file that has no room for it.)
                let finer = if most < FINE { prims[0].indices.as_chunks::<3>().0.iter().filter(|t| t.iter().any(|c| *c as usize >= of.finer)).count() / 2 } else { 0 };
                let free = |p: &Prim, slot: &str| (p.indices.len() / 3).saturating_sub(if slot == "body" { lids + finer } else { 0 }) as f32;
                let all: f32 = prims.iter().zip(&*names).filter(|x| cut(x.1.0)).map(|(p, (slot, _))| weight(slot) * free(p, slot)).sum();
                let k = room as f32 / all.max(1.0);
                for (p, (slot, _)) in prims.iter_mut().zip(&*names).filter(|x| cut(x.1.0) && (x.1.0 == "hair") == hair) {
                    let held: &[bool] = if *slot == "body" { &whole } else { &[] };
                    let kept = if held.is_empty() { 0 } else { lids };
                    // Which triangles go is told from how far off they would be: seen larger, a nose
                    // and a mouth keep more of theirs than an elbow.
                    let larger = (*slot == "body").then(|| face_larger(&p.positions, of));
                    let was = larger.map(|l| std::mem::replace(&mut p.positions, l));
                    let share = (free(p, slot) * k * weight(slot)) as usize + kept;
                    // Hair made of few triangles is as large as any other, and has holes sooner.
                    glb::simplify(p, share.max(if hair { for_hair } else { 50 }), *slot != "hair", held);
                    was.into_iter().for_each(|was| p.positions = was);
                }
            }
            // Skin near a hem can be seen past it and wasn't sunk: where cloth lay over it, it goes
            // under what is left of that.
            let (was, is): (Vec<_>, Vec<_>) = (0..things).filter(cloth).map(|i| (&all[i][..], tris(&prims[i]))).unzip();
            let (was, is) = (was.concat(), is.concat());
            let used: std::collections::BTreeSet<usize> = prims[0].indices.iter().map(|i| *i as usize).filter(|i| !of.head[*i]).collect();
            if let Some(out) = prims[0].normals.clone() {
                const BACK: f32 = 0.015;
                const ROOM: f32 = 0.003;
                for i in used {
                    let (p, way) = (&mut prims[0].positions[i], out[i].normalize_or_zero());
                    if ahead(&was, *p, way, 0.03).is_some()
                        && let Some(far) = ahead(&is, *p - way * BACK, way, BACK + ROOM)
                    {
                        *p -= way * (BACK + ROOM - far);
                    }
                }
            }
            // What lies over them has fewer triangles now too, and may have come down through them. A
            // jacket is over all else, a top over a bottom unless it is tucked in, and either over shoes.
            let rank = |j: usize| match names[j].0 { "outer" => 5, "bottom" if tucked => 4, "top" | "whole" => 3, "bottom" => 2, "shoes" => 1, _ => 0 };
            for (i, by) in covered {
                const BACK: f32 = 0.03;
                const ROOM: f32 = 0.006;
                let of = |higher: bool| -> Vec<[Vec3; 3]> { (0..things).filter(cloth).filter(|j| *j != i && (rank(*j) > rank(i)) == higher).flat_map(|j| tris(&prims[j])).collect() };
                let (over, lower) = (of(true), of(false));
                let lay = (0..things).filter(cloth).filter(|j| *j != i && rank(*j) > rank(i)).flat_map(|j| all[j].iter().copied()).collect::<Vec<_>>();
                for (p, by) in prims[i].positions.iter_mut().zip(by).filter(|x| x.1 != Vec3::ZERO) {
                    let way = -by.normalize();
                    if let Some(far) = ahead(&over, *p - way * BACK, way, BACK + ROOM) {
                        let back = BACK + ROOM - far;
                        let under = |tris: &[[Vec3; 3]]| ahead(tris, *p - way * 5e-4, -way, back + 0.002);
                        // (Cloth right behind it may be what came through.)
                        let near = under(&all[0]).into_iter().chain(under(&lower)).fold(f32::MAX, f32::min);
                        *p -= way * back.min((near - 0.0015).max(0.0));
                    }
                }
                // Not boots: trousers go into them as often as over them.
                if names[i].0 != "shoes" {
                    drop_what_came_through(&mut prims[i], &lay, &over);
                }
            }
            cover(prims, &all, &of.head, |i, j| cloth(&j) && (i == 0 || cloth(&i) && names[i].0 != "shoes") && rank(j) > rank(i));
        }
    }

    /// Put them together: each a mesh of its own on one skeleton, with these animations.
    pub fn into_model(self, human: &Human, clips: &Clips, motion: Option<&Motion>, o: &Options) -> Model {
        let Things { names, mut prims, mut materials, mut images, eyes, under, .. } = self;
        let from = &human.model;
        let joints = from.nodes.len() - 1;
        prims.iter_mut().for_each(glb::compact);
        prims[0].uv0 = prims[0].uv1.take();

        // The skin's are two squares side by side, each as large as that.
        images.iter_mut().enumerate().for_each(|(i, t)| if let Some(t) = t { t.cap(o.texture.max(64) * if i < crate::body::PICTURES { 2 } else { 1 }) });
        for (m, (slot, label)) in materials.iter_mut().zip(&names) {
            m.name = label.to_string();
            // A colour laid on a picture can be lighter than white, which no file can say: it goes
            // into the picture.
            let (color, left, own) = crate::body::unlit(m);
            m.base = color;
            if m.lit.is_hair() {
                // The live view has a way of its own to light hair. An engine's own material shows it
                // lighter, and grey where one looks along it.
                m.base = (m.base.truncate() * HAIR).extend(m.base.w);
                m.roughness = (m.roughness + 0.2).min(1.0);
                m.metallic = 0.0;
            }
            if m.base != Vec4::ONE
                && let Some(i) = m.base_tex.as_ref().and_then(|t| t.image)
                && let Some(t) = &mut images[i]
            {
                *t = tinted(t, m.base);
                m.base = Vec4::ONE;
            }
            if *slot == "hair" && human.wears_grown() && let Some(t) = m.base_tex.as_ref().and_then(|t| t.image).and_then(|i| images[i].as_mut()) {
                // (On a head's own shape the light still does some of it.)
                curls_told(t, crate::hairdo::smooth(0.2, 0.6, human.settings().of("cut_curl")) * (0.45 + 0.55 * human.settings().of("cut_round")));
            }
            // Lit evenly: part of its colour shines by itself.
            m.emissive = m.base.truncate() * own.min(1.0);
            m.base = (m.base.truncate() * left).extend(m.base.w);
            // Engines sort blended triangles badly when there are many over each other: hair and
            // lace are cut out, and only what lies flat on the skin blends.
            if matches!(m.alpha, Alpha::Soft(_)) {
                m.alpha = match *slot {
                    "hair" => Alpha::Mask(0.4),
                    s if is_clothes(s) => Alpha::Mask(0.5),
                    _ => Alpha::Blend,
                };
            }
        }

        let picture = |i: usize| materials[i].base_tex.as_ref().and_then(|t| t.image);
        if let Some((hair, under)) = under
            && let (Some(on), Some(hair)) = (picture(0), picture(hair))
            && let (Some(skin), Some(hair)) = (&images[on], &images[hair])
        {
            images[on] = Some(as_hair(skin, &under, hair));
        }

        let first = 1 + prims.len();
        let node = |name: &str| Node { name: name.into(), children: vec![], translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE, matrix: None, mesh: None, skin: None, point: false };
        let hips = from.roots.iter().copied().filter(|r| *r != 0).map(|r| r - 1 + first);
        let mut nodes = vec![Node { children: (1..first).chain(hips).collect(), ..node(SKELETON) }];
        nodes.extend(names.iter().enumerate().map(|(i, n)| Node { mesh: Some(i), skin: Some(0), ..node(n.1) }));
        nodes.extend(from.nodes[1..].iter().map(|n| Node { children: n.children.iter().map(|c| c - 1 + first).collect(), ..n.clone() }));
        let mut skin = gltf::Skin { joints: (first..first + joints).collect(), inverse_bind: from.skins[0].inverse_bind.clone() };
        if let (Some(at), Some(head)) = (eyes, human.joint("mixamorig:Head")) {
            // They rest looking straight ahead, along the file's own axes.
            let from = skin.inverse_bind[head];
            for (name, at) in EYES.iter().zip(at) {
                let bone = nodes.len();
                nodes[first + head].children.push(bone);
                skin.joints.push(bone);
                skin.inverse_bind.push(Mat4::from_translation(-at));
                nodes.push(Node { translation: from.transform_point3(at), rotation: from.to_scale_rotation_translation().1, ..node(name) });
            }
        }

        let list = clips.list();
        let hip = human.joint("mixamorig:Hips").expect("the body has hips");
        let solid = motion.map(|_| human.solid());
        let animations = o
            .clips
            .iter()
            .filter(|i| **i < list.len())
            .map(|&i| {
                let (name, long) = &list[i];
                let frames = (long * FPS).round().max(1.0) as usize;
                let times: Vec<f32> = (0..=frames).map(|f| (f as f32 / FPS).min(*long)).collect();
                let mut turns = vec![Vec::with_capacity(times.len() * 4); joints];
                let mut at = vec![];
                let mut last = vec![Quat::IDENTITY; joints];
                let fitted = solid.as_ref().zip(motion).map(|(s, m)| human.fit_on(s, clips, i, m.get(name)));
                for t in &times {
                    let pose = match &fitted {
                        Some(f) => human.fitted(clips, i, *t, f),
                        None => clips.pose(human, i, *t),
                    };
                    let pose = human.swinging(pose, clips, i, *t, fitted.as_ref());
                    for (j, trs) in pose[1..].iter().enumerate() {
                        let Some((p, mut q, _)) = *trs else { continue };
                        // The short way round between frames.
                        if q.dot(last[j]) < 0.0 {
                            q = -q;
                        }
                        last[j] = q;
                        turns[j].extend(q.to_array());
                        if j == hip {
                            at.extend(p.to_array());
                        }
                    }
                }
                let mut channels: Vec<Channel> = turns.into_iter().enumerate().filter(|t| !t.1.is_empty()).map(|(j, v)| {
                    // One that never moves needs one key.
                    let still = v.as_chunks::<4>().0.iter().all(|q| q.iter().zip(&v[..4]).all(|(a, b)| (a - b).abs() < 1e-5));
                    let (times, values) = if still { (vec![0.0], v[..4].to_vec()) } else { (times.clone(), v) };
                    Channel { node: first + j, path: Path3::Rotation, interp: Interp::Linear, times, values }
                }).collect();
                channels.push(Channel { node: first + hip, path: Path3::Translation, interp: Interp::Linear, times: times.clone(), values: at });
                Animation { name: name.clone(), duration: *long, channels }
            })
            .collect();
        let meshes = prims.into_iter().enumerate().map(|(i, mut p)| {
            p.material = Some(i);
            Mesh { prims: vec![p] }
        });
        let mut m = Model { nodes, roots: vec![0], meshes: meshes.collect(), skins: vec![skin], materials, images, animations, facts: Default::default() };
        t_pose(&mut m);
        m
    }
}

/// What each of these eyeballs turns round, their left and their right.
fn turn_round(eyes: &[Vec3]) -> Option<[Vec3; 2]> {
    let at = [1.0, -1.0].map(|side| crate::face::Ball::of(eyes, side).map(|b| {
        // The middle of the ball its front is part of: a drawn eye is wide and flat, and would come
        // out through the lids if it turned round its own.
        let round = (b.wide.x * b.wide.x + b.wide.y * b.wide.y) * 0.5 / b.wide.z;
        b.mid + Vec3::Z * (b.wide.z - round)
    }));
    let [Some(left), Some(right)] = at else { return None };
    Some([left, right])
}

/// Have it rest in a T-pose: arms straight out, palms down, legs straight down and soles flat.
/// The body is made in a relaxed stance, but engines that carry animations over from other
/// skeletons (Unity's Humanoid) measure how far a bone has turned from its rest, and the
/// animations people have were made from a T. Each bone's own axes turn with it, so the
/// animations in the file stay as they are.
pub(crate) fn t_pose(m: &mut Model) {
    let joints = m.skins[0].joints.clone();
    let mut parent = vec![None; m.nodes.len()];
    m.nodes.iter().enumerate().for_each(|(i, n)| n.children.iter().for_each(|c| parent[*c] = Some(i)));
    // Parents come first among the joints.
    let mut at: Vec<(Vec3, Quat)> = vec![(Vec3::ZERO, Quat::IDENTITY); m.nodes.len()];
    let place = |nodes: &[Node], at: &mut Vec<(Vec3, Quat)>| {
        for &j in &joints {
            let (p, q) = parent[j].map_or((Vec3::ZERO, Quat::IDENTITY), |p| at[p]);
            at[j] = (p + q * nodes[j].translation, (q * nodes[j].rotation).normalize());
        }
    };
    place(&m.nodes, &mut at);
    let was = at.clone();
    let find = |nodes: &[Node], name: &str| nodes.iter().position(|n| n.name.strip_prefix("mixamorig:") == Some(name));
    for (side, x) in [("Left", 1.0), ("Right", -1.0)] {
        let mut aims: Vec<(String, String, Vec3)> = [("UpLeg", "Leg", Vec3::NEG_Y), ("Leg", "Foot", Vec3::NEG_Y), ("Arm", "ForeArm", Vec3::X * x), ("ForeArm", "Hand", Vec3::X * x), ("Hand", "HandMiddle1", Vec3::X * x)]
            .map(|(a, b, d)| (format!("{side}{a}"), format!("{side}{b}"), d))
            .into();
        for finger in ["Index", "Middle", "Ring", "Pinky"] {
            aims.extend((1..4).map(|k| (format!("{side}Hand{finger}{k}"), format!("{side}Hand{finger}{}", k + 1), Vec3::ZERO)));
        }
        let mut spread = 0.0;
        for (a, b, to) in aims {
            let (Some(i), Some(next)) = (find(&m.nodes, &a), find(&m.nodes, &b)) else { continue };
            let d = (at[next].0 - at[i].0).normalize_or_zero();
            // Fingers lie level, each spread as it was at its root.
            let to = if to == Vec3::ZERO {
                if a.ends_with('1') {
                    spread = d.z;
                }
                Vec3::new((1.0f32 - spread * spread).sqrt() * x, 0.0, spread)
            } else {
                to
            };
            let turn = Quat::from_rotation_arc(d, to);
            let up = parent[i].map_or(Quat::IDENTITY, |p| at[p].1);
            m.nodes[i].rotation = (up.inverse() * turn * at[i].1).normalize();
            place(&m.nodes, &mut at);
        }
        if let Some(i) = find(&m.nodes, &format!("{side}Foot")) {
            let up = parent[i].map_or(Quat::IDENTITY, |p| at[p].1);
            m.nodes[i].rotation = (up.inverse() * was[i].1).normalize();
            place(&m.nodes, &mut at);
        }
    }
    // Those between the body's own go as they do in any pose.
    if let Some(own) = crate::joints::Joints::new(|n| find(&m.nodes, n)) {
        for (b, q) in own.bones(&was).into_iter().zip(own.turned(&was, &at)) {
            if let Some(i) = m.nodes.iter().position(|n| n.name == b.name) {
                m.nodes[i].rotation = (at[b.parent].1.inverse() * q * was[i].1).normalize();
            }
        }
        place(&m.nodes, &mut at);
    }
    // The mesh, as those bones now hold it.
    let by = |at: &[(Vec3, Quat)], inverse: &[Mat4]| -> Vec<Mat4> { joints.iter().zip(inverse).map(|(j, i)| Mat4::from_rotation_translation(at[*j].1, at[*j].0) * *i).collect() };
    let turned = by(&at, &m.skins[0].inverse_bind);
    let mut floor = f32::MAX;
    for p in m.meshes.iter_mut().flat_map(|m| &mut m.prims) {
        let (Some(of), Some(w)) = (&p.joints, &p.weights) else { continue };
        for (i, (of, w)) in of.iter().zip(w).enumerate() {
            let t = of.iter().zip(w.to_array()).fold(Mat4::ZERO, |t, (j, w)| t + turned[*j as usize] * w);
            p.positions[i] = t.transform_point3(p.positions[i]);
            floor = floor.min(p.positions[i].y);
            if let Some(n) = &mut p.normals {
                n[i] = t.transform_vector3(n[i]).normalize_or(Vec3::Y);
            }
            for s in &mut p.shapes {
                s.positions[i] = t.transform_vector3(s.positions[i]);
                if let Some(n) = &mut s.normals {
                    n[i] = t.transform_vector3(n[i]);
                }
            }
        }
    }
    // Straight legs reach further down or less far: it stands on the floor again.
    m.meshes.iter_mut().flat_map(|m| &mut m.prims).flat_map(|p| &mut p.positions).for_each(|p| p.y -= floor);
    for &j in joints.iter().filter(|j| parent[**j].is_none_or(|p| !joints.contains(&p))) {
        m.nodes[j].translation.y -= floor;
    }
    place(&m.nodes, &mut at);
    m.skins[0].inverse_bind = joints.iter().map(|j| Mat4::from_rotation_translation(at[*j].1, at[*j].0).inverse()).collect();
}

/// Places on a triangle, by how much of each corner is in them.
const SPOTS: [[f32; 3]; 10] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.5, 0.5, 0.0], [0.0, 0.5, 0.5], [0.5, 0.0, 0.5], [0.34, 0.33, 0.33], [0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6]];

/// Cloth that lay under other cloth all over (`was`) and is now over some of it (`is`) goes: there
/// is no hole, for the other is right behind it.
fn drop_what_came_through(p: &mut Prim, was: &[[Vec3; 3]], is: &[[Vec3; 3]]) {
    let Some(normals) = &p.normals else { return };
    let through = |t: &[u32; 3]| {
        let t = t.map(|c| c as usize);
        let way = t.iter().map(|c| normals[*c]).sum::<Vec3>().normalize_or_zero();
        let at = SPOTS.map(|k| (0..3).map(|c| p.positions[t[c]] * k[c]).sum::<Vec3>());
        at.iter().any(|at| ahead(is, *at, way, 0.03).is_none() && ahead(is, *at, -way, 0.015).is_some())
            // (From a little under it: it may have come through that already.)
            && at.iter().all(|at| ahead(was, *at - way * 0.004, way, 0.04).is_some())
    };
    p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| !through(t)).flatten().copied().collect();
}

/// Cloth goes out over what comes through it now and didn't before (`was`: all as they were), by the
/// few millimetres it takes: the middle of a large triangle comes through where no corner does.
/// `under` tells what lies under which, and `head` which corners of the first of them, the skin, are the
/// head's: nothing goes over those.
fn cover(prims: &mut [Prim], was: &[Vec<[Vec3; 3]>], head: &[bool], under: impl Fn(usize, usize) -> bool) {
    /// How far out it goes at most, and how far over what is under it.
    const MOST: f32 = 0.012;
    const OVER: f32 = 0.0015;
    let place = |p: Vec3| (p * 1e5).round().as_ivec3();
    for _ in 0..2 {
        // By how much each of its corners goes out. Those at one place go together.
        let mut out: Vec<HashMap<IVec3, f32>> = vec![HashMap::new(); prims.len()];
        for (i, low) in prims.iter().enumerate() {
            let Some(normals) = &low.normals else { continue };
            let over: Vec<usize> = (0..prims.len()).filter(|j| under(i, *j)).collect();
            let is: Vec<([Vec3; 3], usize)> = over.iter().flat_map(|j| prims[*j].indices.as_chunks::<3>().0.iter().map(|t| (t.map(|c| prims[*j].positions[c as usize]), *j))).collect();
            let near = |p: Vec3, way: Vec3, most: f32| {
                let close = is.iter().filter(|(t, _)| t.iter().any(|c| c.distance_squared(p) < 0.01));
                close.filter_map(|(t, j)| hit(*t, p, way).filter(|h| h.0 < most).map(|h| (h.0, *t, *j))).min_by(|a, b| a.0.total_cmp(&b.0))
            };
            for t in low.indices.as_chunks::<3>().0.iter().map(|t| t.map(|c| c as usize)).filter(|t| i > 0 || !t.iter().any(|c| head[*c])) {
                let way = t.iter().map(|c| normals[*c]).sum::<Vec3>().normalize_or_zero();
                for k in SPOTS {
                    let at = (0..3).map(|c| low.positions[t[c]] * k[c]).sum::<Vec3>();
                    let Some((far, cloth, j)) = near(at, -way, MOST).filter(|_| near(at, way, 0.03).is_none()) else { continue };
                    // (From a little under it: it may have come through that already.)
                    if over.iter().any(|j| ahead(&was[*j], at - way * 0.004, way, 0.04).is_some()) {
                        cloth.iter().for_each(|c| { let by = out[j].entry(place(*c)).or_default(); *by = by.max(far + OVER); });
                    }
                }
            }
        }
        for (p, out) in prims.iter_mut().zip(out).filter(|x| !x.1.is_empty()) {
            let Some(normals) = &p.normals else { continue };
            let mut way = HashMap::<_, Vec3>::new();
            p.indices.iter().for_each(|c| *way.entry(place(p.positions[*c as usize])).or_default() += normals[*c as usize]);
            for v in &mut p.positions {
                if let (Some(by), Some(way)) = (out.get(&place(*v)), way.get(&place(*v))) {
                    *v += way.normalize_or_zero() * *by;
                }
            }
        }
    }
}

/// Which of these triangles can be seen from anywhere round them, past what else is there
/// (`others`): a lining in a hat can't, nor the side of a beard that lies on the chin. What lies
/// this close under what is seen counts as seen as well, so nothing gets a hole. `outer`: only
/// their outer sides count, as the inside of a head is nothing one sees.
fn seen(of: &[[Vec3; 3]], others: &[[Vec3; 3]], outer: bool) -> Vec<bool> {
    const CELL: f32 = 0.0015;
    const CLOSE: f32 = 0.0008;
    const WAYS: usize = 90;
    // Places all over each, near enough together to leave no gap between them.
    let spots = |t: &[Vec3; 3]| -> Vec<Vec3> {
        let long = t[0].distance(t[1]).max(t[1].distance(t[2])).max(t[2].distance(t[0]));
        let n = ((long / (CELL * 0.7)).ceil() as usize).clamp(3, 300);
        (0..=n).flat_map(|i| (0..=n - i).map(move |j| (i, j))).map(|(i, j)| t[0] + (t[1] - t[0]) * (i as f32 / n as f32) + (t[2] - t[0]) * (j as f32 / n as f32)).collect()
    };
    let own: Vec<(usize, Vec3)> = of.iter().enumerate().flat_map(|(i, t)| spots(t).into_iter().map(move |p| (i, p))).collect();
    let rest: Vec<Vec3> = others.iter().flat_map(spots).collect();
    let faces: Vec<Vec3> = of.iter().map(|t| if outer { (t[1] - t[0]).cross(t[2] - t[0]) } else { Vec3::ZERO }).collect();
    let mut seen = vec![false; of.len()];
    let Some(first) = own.first() else { return seen };
    let (low, high) = own.iter().map(|x| x.1).chain(rest.iter().copied()).fold((first.1, first.1), |(l, h), p| (l.min(p), h.max(p)));
    let (middle, far) = ((low + high) * 0.5, low.distance(high) * 0.5 + CELL);
    let wide = (2.0 * far / CELL).ceil() as usize + 1;
    for k in 0..WAYS {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / WAYS as f32;
        let (sin, cos) = (k as f32 * 2.399_963).sin_cos();
        let way = Vec3::new(cos * (1.0 - y * y).sqrt(), y, sin * (1.0 - y * y).sqrt());
        let (right, up) = way.any_orthonormal_pair();
        let at = |p: Vec3| {
            let p = p - middle;
            (((p.dot(up) + far) / CELL) as usize * wide + ((p.dot(right) + far) / CELL) as usize, p.dot(way))
        };
        let mut front = vec![f32::MIN; wide * wide];
        for p in own.iter().map(|x| x.1).chain(rest.iter().copied()) {
            let (cell, near) = at(p);
            front[cell] = front[cell].max(near);
        }
        for (i, p) in &own {
            if !seen[*i] && faces[*i].dot(way) >= 0.0 {
                let (cell, near) = at(*p);
                seen[*i] = near > front[cell] - CLOSE;
            }
        }
    }
    seen
}

/// Which triangles of these parts of a face are never seen, at rest, with the eyes shut or in
/// speaking: the inside of the lids, how far the mouth goes in, the roots of the teeth. `shapes`
/// are those it takes on. What is next to something seen stays too, for what is between them.
fn never_seen(parts: &[Prim], shapes: &[String]) -> Vec<Vec<bool>> {
    let place = |p: Vec3| (p * 1e5).round().as_ivec3();
    let tris = |p: &Prim, shape: Option<&str>| -> Vec<[Vec3; 3]> {
        let by = shape.and_then(|n| p.shapes.iter().find(|s| s.name == n));
        p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| p.positions[i as usize] + by.map_or(Vec3::ZERO, |s| s.positions[i as usize]))).collect()
    };
    let all = |shape: Option<&str>| -> Vec<[Vec3; 3]> { parts.iter().flat_map(|p| tris(p, shape)).collect() };
    let rest = all(None);
    let mut shown = seen(&rest, &[], true);
    let still: Vec<usize> = (0..rest.len()).filter(|i| !shown[*i]).collect();
    let more: Vec<Vec<bool>> = std::thread::scope(|s| {
        let runs: Vec<_> = shapes.iter().map(|shape| {
            let (all, still, shown) = (&all, &still, &shown);
            s.spawn(move || {
                let now = all(Some(shape));
                let others: Vec<[Vec3; 3]> = now.iter().zip(shown).filter(|x| *x.1).map(|x| *x.0).collect();
                seen(&still.iter().map(|i| now[*i]).collect::<Vec<_>>(), &others, true)
            })
        }).collect();
        runs.into_iter().map(|r| r.join().expect("a face")).collect()
    });
    for one in more {
        still.iter().zip(one).for_each(|(i, s)| shown[*i] |= s);
    }
    let near: std::collections::HashSet<IVec3> = rest.iter().zip(&shown).filter(|x| *x.1).flat_map(|x| x.0.map(place)).collect();
    let mut never = rest.iter().map(|t| !t.iter().any(|p| near.contains(&place(*p))));
    parts.iter().map(|p| never.by_ref().take(p.indices.len() / 3).collect()).collect()
}

/// Locks of hair are thin shells. Brought down to few triangles, their inner sides come through
/// their outer ones; both sides of a face are drawn, so the inner ones can go where there is an
/// outer one by them. Which is which is told by the way each faces, from the head (`skin`) under it.
fn one_sided(p: &mut Prim, skin: &Prim, head: &[bool]) {
    const NEAR: f32 = 0.012;
    let Some(normals) = &p.normals else { return };
    let head: Vec<Vec3> = skin.positions.iter().zip(head).filter(|x| *x.1).map(|x| *x.0).collect();
    let faces: Vec<(Vec3, bool)> = p
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let t = t.map(|i| i as usize);
            let middle = t.iter().map(|i| p.positions[*i]).sum::<Vec3>() / 3.0;
            let under = head.iter().min_by(|a, b| a.distance_squared(middle).total_cmp(&b.distance_squared(middle))).copied().unwrap_or_default();
            (middle, t.iter().map(|i| normals[*i]).sum::<Vec3>().dot(middle - under) >= 0.0)
        })
        .collect();
    let cell = |v: Vec3| (v / NEAR).floor().as_ivec3();
    let mut outer: HashMap<IVec3, Vec<Vec3>> = HashMap::new();
    for (i, t) in p.indices.as_chunks::<3>().0.iter().enumerate().filter(|x| faces[x.0].1) {
        for v in t.map(|i| p.positions[i as usize]).into_iter().chain([faces[i].0]) {
            outer.entry(cell(v)).or_default().push(v);
        }
    }
    let covered = |m: Vec3| {
        let c = cell(m);
        (0..27).any(|k| outer.get(&(c + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1)).is_some_and(|all| all.iter().any(|v| v.distance_squared(m) < NEAR * NEAR)))
    };
    p.indices = p.indices.as_chunks::<3>().0.iter().zip(&faces).filter(|(_, f)| f.1 || !covered(f.0)).flat_map(|(t, _)| *t).collect();
}

fn tinted(t: &Texture, by: Vec4) -> Texture {
    let table = [by.x, by.y, by.z].map(|k| {
        std::array::from_fn::<u8, 256, _>(|i| {
            let c = i as f32 / 255.0;
            let c = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } * k;
            let c = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.min(1.0).powf(1.0 / 2.4) - 0.055 };
            (c * 255.0).round() as u8
        })
    });
    let mut out = t.clone();
    for p in out.levels[0].2.as_chunks_mut::<4>().0 {
        (0..3).for_each(|c| p[c] = table[c][p[c] as usize]);
    }
    let (w, h, px) = out.levels.swap_remove(0);
    Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
}

/// Whether the file there is a character written by [`write`], which may be written over.
pub fn ours(path: &Path) -> bool {
    use std::io::Read;
    let read = || -> Option<bool> {
        let mut f = std::fs::File::open(path).ok()?;
        let mut head = [0; 20];
        f.read_exact(&mut head).ok()?;
        let long = u32::from_le_bytes(head[12..16].try_into().ok()?);
        let mut text = vec![];
        f.take(long as u64).read_to_end(&mut text).ok()?;
        let v: serde_json::Value = serde_json::from_slice(&text).ok()?;
        Some(head.starts_with(b"glTF") && v["asset"]["extras"]["character"]["format"] == crate::doc::FORMAT)
    };
    read().unwrap_or(false)
}

/// Whose the shapes of a face are, and the licences that have to be passed on with them.
const FACE_BY: [&str; 2] = [include_str!("../data/face-licence.txt"), include_str!("../data/GNM-LICENSE.txt")];

/// Write `doc`'s character to `to` (a `.glb`), and beside it what must be credited, if
/// anything must. Its settings go inside the file (`asset.extras.character`).
pub fn write(doc: &CharacterDoc, human: &mut Human, clips: &Clips, to: &Path, o: &Options) -> Result<Exported, String> {
    named(to)?;
    let m = model(human, clips, o.fit.then_some(&doc.motion), o);
    // (A blink is worked out here, from this face's own lids.)
    save(doc, &m, to, o.mouth().then(|| FACE_BY.concat()).as_deref())
}

/// Whether a file can be written there at all: known before there is anything to write.
pub fn named(to: &Path) -> Result<(), String> {
    to.file_stem().filter(|s| !s.is_empty()).map(|_| ()).ok_or("it needs a file name".into())
}

/// Write this model of `doc`'s character, as [`write`] does. `by` is whose some of its shapes are, with the licences
/// that have to be passed on.
pub fn save(doc: &CharacterDoc, m: &Model, to: &Path, by: Option<&str>) -> Result<Exported, String> {
    let owed = credits(&doc.wear);
    let lines = credit_lines(owed.iter().copied());
    let settings = serde_json::to_value(doc).map_err(|e| e.to_string())?;
    let bytes = glb::write(m, lines.trim_end(), json!({ "character": settings }))?;
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't make {}: {e}", dir.display()))?;
    }
    let mut files = vec![];
    let mut put = |path: PathBuf, bytes: &[u8]| -> Result<(), String> {
        // Whole or not at all: an engine may be watching the folder.
        let part = path.with_extension("part");
        std::fs::write(&part, bytes).and_then(|_| std::fs::rename(&part, &path)).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
        files.push(path);
        Ok(())
    };
    put(to.to_path_buf(), &bytes)?;
    let credit = to.with_extension("credits.txt");
    let mut said = vec![];
    if !owed.is_empty() {
        said.push(format!("A game (or anything else) with this character in it must credit:\n\n{lines}"));
    }
    if (by.is_some() || !said.is_empty()) && !m.animations.is_empty() {
        said.push(format!("No credit is asked for these animations, unless you added your own: {BUILT_IN_BY}\n"));
    }
    if let Some(by) = by {
        said.push(format!("Put this with its licences:\n\n{by}"));
    }
    if !said.is_empty() {
        put(credit, said.join("\n").as_bytes())?;
    } else if credit.is_file() {
        // From when it had something else in it.
        std::fs::remove_file(&credit).map_err(|e| format!("Couldn't remove {}: {e}", credit.display()))?;
    }
    let meshes = m.nodes.iter().filter_map(|n| Some((n.name.clone(), m.meshes[n.mesh?].prims.iter().map(|p| p.indices.len() / 3).sum())));
    Ok(Exported { files, bytes: bytes.len(), meshes: meshes.collect(), animations: m.animations.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_the_character() {
        let dir = std::env::temp_dir().join(format!("wundur-human-export-{}", std::process::id()));
        let doc = CharacterDoc::parse(r##"{ "format": "wundur-character", "version": 1, "settings": { "waist": -0.4 }, "wear": { "hair": { "id": "braid01", "color": "#f0e0c0" }, "top": { "id": "joepal_crude_t-shirt_female", "color": "#ffffff" } } }"##).unwrap();
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let clips = Clips::built_in();
        let walk = clips.list().iter().position(|c| c.0 == "Walk").unwrap();
        let to = dir.join("Ada.glb");
        let full = write(&doc, &mut human, &clips, &to, &Options { triangles: None, texture: 512, clips: vec![walk], fit: true, speech: true, faces: Some(vec![]), capture: false, hair: false, helpers: true }).unwrap();
        assert!(ours(&to) && !ours(&dir.join("none.glb")));
        assert_eq!(full.meshes.iter().map(|m| m.1).sum::<usize>(), human.triangles());
        let said = std::fs::read_to_string(&full.files[1]).unwrap();
        assert!(["Copyright 2026 Google LLC", "Quaternius", "TERMS AND CONDITIONS FOR USE", "Copyright (c) 2022 Salvador Medina"].iter().all(|x| said.contains(x)), "{said}");

        let m = wundur_render::gltf::load(&to).unwrap();
        assert_eq!(m.facts.joints, human.joint_names().count() + EYES.len());
        assert!(m.node("mixamorig:Hips").is_some() && m.node("Hair").is_some() && m.node("Top").is_some());
        assert!(m.materials.iter().all(|m| m.base.max_element() <= 1.0));
        // The skin's is the body and the head side by side, each that large.
        assert!(m.images.iter().flatten().all(|t| t.levels[0].0 <= if t.levels[0].0 == t.levels[0].1 * 2 { 1024 } else { 512 }));
        // Each bone is where it is in the live one, half way through a step, fitted to the body.
        let fitted = human.fit_clip(&clips, walk, doc.motion.get("Walk"));
        let (there, here) = (wundur_render::pose::world_at(&m, 0, 0.5), human.pose_fitted(&clips, walk, 0.5, &fitted));
        let ends = wundur_render::pose::pose(&m, Some((0, 0.5)));
        assert!((ends.radius() - here.radius()).abs() < 0.02, "{} {}", ends.radius(), here.radius());
        assert!((ends.center() - here.center()).length() < 0.02);
        assert_eq!(there.len(), m.nodes.len());
        // And so is the skin: resting in another pose changes nothing once it moves.
        let off = |p: &Vec3| here.pos.iter().map(|q| q.distance_squared(*p)).fold(f32::MAX, f32::min).sqrt();
        let worst = ends.pos.iter().step_by(40).map(off).fold(0.0, f32::max);
        // (Where two limbs meet it is a little fuller, having been a T once.)
        assert!(worst < 0.02, "{worst}");

        // The fingers too, to their ends.
        let live = human.world(&human.fitted(&clips, walk, 0.5, &fitted));
        for n in human.joint_names().filter(|n| n.contains("Hand")) {
            let i = human.joint(n).unwrap();
            let moves = |name: &str, at: Vec3| there[m.node(name).unwrap()].w_axis.truncate().distance(at);
            assert!(moves(n, live[i].0) < 0.02, "{n}");
            let hand = human.joint(&n[..n.find("Hand").unwrap() + 4]).unwrap();
            let p = human.parent(i).filter(|_| i != hand);
            if let Some(p) = p {
                // How it is bent on the bone before it, from the T it rests in.
                let name = |j: usize| human.joint_names().nth(j).unwrap();
                let turn = |j: usize| wundur_render::glam::Quat::from_mat4(&there[m.node(name(j)).unwrap()]);
                let (file, tab) = (turn(p).inverse() * turn(i), live[p].1.inverse() * live[i].1);
                assert!(file.angle_between(tab).to_degrees() < 1.0, "{n}: {}", file.angle_between(tab).to_degrees());
            }
        }

        // It rests in a T, its soles on the floor.
        let rest = wundur_render::pose::world_at(&m, usize::MAX, 0.0);
        let at = |n: &str| rest[m.node(&format!("mixamorig:{n}")).unwrap()].w_axis.truncate();
        for (a, b, to) in [("LeftArm", "LeftForeArm", Vec3::X), ("LeftForeArm", "LeftHand", Vec3::X), ("RightArm", "RightHand", Vec3::NEG_X), ("LeftUpLeg", "LeftFoot", Vec3::NEG_Y), ("RightLeg", "RightFoot", Vec3::NEG_Y), ("LeftHandIndex2", "LeftHandIndex3", Vec3::X)] {
            assert!((at(b) - at(a)).normalize().dot(to) > 0.97, "{a}: {}", (at(b) - at(a)).normalize());
        }
        let low = m.meshes.iter().flat_map(|m| &m.prims).flat_map(|p| &p.positions).map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(low.abs() < 1e-3, "{low}");

        let few = write(&doc, &mut human, &clips, &to, &Options { triangles: Some(12_000), texture: 512, clips: vec![], fit: true, speech: true, faces: Some(vec![]), capture: false, hair: false, helpers: true }).unwrap();
        let of = |e: &Exported, n: &str| e.meshes.iter().find(|m| m.0 == n).unwrap().1;
        assert!(few.meshes.iter().map(|m| m.1).sum::<usize>() <= 12_200, "{:?}", few.meshes);
        assert!(of(&full, "Eyes") > of(&few, "Eyes") && of(&few, "Eyes") >= 300 && of(&few, "Hair") > 200);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With as few triangles as may be asked for, and all a face can do, everything is still there:
    /// what can't come down that far stays rather than goes.
    #[test]
    fn the_smallest_file_has_all_of_them() {
        let doc = crate::people::person("Nora").unwrap().instead_of(&CharacterDoc::default());
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let m = model(&mut human, &Clips::built_in(), None, &Options { triangles: Some(3_000), texture: 64, ..Options::default() });
        let of: Vec<(&str, usize)> = m.nodes.iter().filter_map(|n| Some((n.name.as_str(), m.meshes[n.mesh?].prims[0].indices.len() / 3))).collect();
        assert!(of.len() > 9 && of.iter().all(|x| x.1 >= 40) && of.iter().find(|x| x.0 == "Body").unwrap().1 > 900, "{of:?}");
        assert!(of.iter().map(|x| x.1).sum::<usize>() < 7_000, "{of:?}");
        glb::write(&m, "", json!({})).unwrap();
    }

    /// The undercut's locks can't come down to a small budget, and must not take the body's part.
    #[test]
    fn hair_of_many_locks_leaves_the_body_there() {
        let dir = std::env::temp_dir().join(format!("wundur-human-locks-{}", std::process::id()));
        let doc = CharacterDoc::parse(r##"{ "format": "wundur-character", "version": 1, "settings": { "toon_build": 1, "masculine": 1 }, "wear": { "hair": { "id": "base_undercut" }, "top": { "id": "base_top" }, "bottom": { "id": "base_bottom" }, "shoes": { "id": "base_boots" } } }"##).unwrap();
        let doc = doc.styled(crate::kinds::style("saturday").unwrap());
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        for most in [6_000, 10_000] {
            let e = write(&doc, &mut human, &Clips::built_in(), &dir.join("a.glb"), &Options { triangles: Some(most), texture: 64, clips: vec![], fit: true, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true }).unwrap();
            let body = e.meshes.iter().find(|m| m.0 == "Body").unwrap().1;
            assert!(body > most / 10, "{most}: {:?}", e.meshes);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A flat cartoon's colours shine by themselves in the file as well, and only a cartoon's.
    #[test]
    fn the_file_of_a_flat_cartoon_is_lit_evenly() {
        let dir = std::env::temp_dir().join(format!("wundur-human-flat-{}", std::process::id()));
        let doc = CharacterDoc::parse(r##"{ "format": "wundur-character", "version": 1, "settings": {}, "wear": { "hair": { "id": "base_bob", "color": "#604030" }, "top": { "id": "base_top", "color": "#a03040" } } }"##).unwrap();
        for (name, flat) in [("realistic", false), ("saturday", true)] {
            let doc = doc.styled(crate::kinds::style(name).unwrap());
            let mut human = Human::new(doc.settings);
            human.dress(&doc.wear);
            let to = dir.join(format!("{name}.glb"));
            write(&doc, &mut human, &Clips::built_in(), &to, &Options { triangles: None, texture: 512, clips: vec![], fit: true, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true }).unwrap();
            // Of these nothing has to be credited, and the shapes that are Google's aren't in it.
            assert!(!to.with_extension("credits.txt").exists());
            let m = wundur_render::gltf::load(&to).unwrap();
            assert!(!m.facts.warnings.iter().any(|w| w.contains("metallic")), "{:?}", m.facts.warnings);
            for of in ["body", "head", "hair", "top"] {
                let Some(m) = m.materials.iter().find(|m| m.name.to_lowercase().contains(of)) else { continue };
                assert_eq!(m.emissive.max_element() > 0.3, flat, "{name} {of}");
            }
            assert!(m.materials.iter().any(|m| m.emissive.max_element() > 0.3) == flat, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Heavy old lids in a file of few triangles, where the skin round them once let the eye through.
    #[test]
    fn old_eyes_shut_in_a_light_file() {
        let to = std::env::temp_dir().join(format!("wundur-human-old-{}", std::process::id())).join("Old.glb");
        let mut doc = crate::people::person("Daniel").unwrap().instead_of(&CharacterDoc::default());
        doc.settings.set("age", 90.0);
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        write(&doc, &mut human, &Clips::built_in(), &to, &Options { triangles: Some(9_000), texture: 64, clips: vec![], fit: true, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true }).unwrap();
        let m = wundur_render::gltf::load(&to).unwrap();
        let prim = |n: &str| &m.meshes[m.nodes[m.node(n).unwrap()].mesh.unwrap()].prims[0];
        let seen = |much| crate::blink::tests::seen(prim("Body"), prim("Eyes"), much);
        assert!(seen(0.0) > 50 && seen(1.0) == 0, "{} {}", seen(0.0), seen(1.0));
        let _ = std::fs::remove_dir_all(to.parent().unwrap());
    }

    /// A file is as light as was asked, most of what is left is in what one looks at, and where
    /// its hair is thinned out no bare skin shows, while the face keeps its colour.
    #[test]
    fn a_light_file_spends_its_triangles_well() {
        let doc = crate::people::person("Omar").unwrap().instead_of(&CharacterDoc::default());
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let clips = Clips::built_in();
        let mut of = |triangles| model(&mut human, &clips, None, &Options { triangles, texture: 1024, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true });
        let (full, light) = (of(None), of(Some(9_000)));
        let prim = |m: &Model, n: &str| m.meshes[m.nodes[m.node(n).unwrap()].mesh.unwrap()].prims[0].clone();
        let many = |n: &str| prim(&light, n).indices.len() / 3;
        let all: usize = light.meshes.iter().map(|m| m.prims[0].indices.len() / 3).sum();
        assert!((8_500..9_300).contains(&all), "{all}");
        assert!(many("Top") < many("Jacket") / 2, "{} {}", many("Top"), many("Jacket"));
        assert!(many("Jacket") > 1_100 && many("Body") > 2_000 && many("Eyes") + many("Eye water") < 700, "{} {} {}", many("Jacket"), many("Body"), many("Eyes") + many("Eye water"));
        // The skin's colour at the top of the head, and at the tip of the nose.
        let light_at = |m: &Model, best: fn(&Vec3) -> f32| {
            let skin = prim(m, "Body");
            let i = (0..skin.positions.len()).filter(|i| skin.positions[*i].y > 1.6).max_by(|a, b| best(&skin.positions[*a]).total_cmp(&best(&skin.positions[*b]))).unwrap();
            let (w, h, px) = &m.images[0].as_ref().unwrap().levels[0];
            let at = skin.uv0.unwrap()[i] * Vec2::new(*w as f32, *h as f32);
            let p = (at.y as u32 * w + at.x as u32) as usize * 4;
            px[p..p + 3].iter().map(|c| u32::from(*c)).sum::<u32>() / 3
        };
        let (top, nose): (fn(&Vec3) -> f32, fn(&Vec3) -> f32) = (|p| p.y, |p| p.z);
        assert!(light_at(&full, top) > light_at(&light, top) * 3, "{} {}", light_at(&full, top), light_at(&light, top));
        assert!(light_at(&full, nose).abs_diff(light_at(&light, nose)) < 12, "{} {}", light_at(&full, nose), light_at(&light, nose));
    }

    #[test]
    fn dark_curls_are_seen_in_a_file() {
        let of = |color: [u8; 3]| {
            let px = (0..64 * 64u32).flat_map(|i| { let k = [0.4, 1.0, 1.9][i as usize % 3]; [(f32::from(color[0]) * k) as u8, (f32::from(color[1]) * k) as u8, (f32::from(color[2]) * k) as u8, 255] }).collect();
            Texture::new(image::RgbaImage::from_raw(64, 64, px).unwrap())
        };
        let light = |t: &Texture, i: usize| i32::from(t.levels[0].2[i * 4 + 1]);
        let mut black = of([10, 8, 7]);
        let was = black.clone();
        curls_told(&mut black, 1.0);
        assert!(light(&black, 2) > light(&was, 2) + 25 && light(&black, 0) <= light(&was, 0), "{} {}", light(&black, 0), light(&black, 2));
        // Fair hair shows them by itself.
        let mut fair = of([120, 90, 60]);
        let was = fair.clone();
        curls_told(&mut fair, 1.0);
        assert!(fair.levels[0].2 == was.levels[0].2);
    }

    /// A flat square of cloth at this height, facing up.
    fn sheet(y: f32, half: f32) -> Prim {
        let at = [(-half, -half), (-half, half), (half, half), (half, -half)].map(|(x, z)| Vec3::new(x, y, z));
        Prim { positions: at.to_vec(), normals: Some(vec![Vec3::Y; 4]), uv0: None, uv1: None, told: vec![], colors: None, joints: None, weights: None, shapes: vec![], indices: vec![0, 1, 2, 0, 2, 3], material: None }
    }

    fn tris(p: &Prim) -> Vec<[Vec3; 3]> {
        p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| p.positions[i as usize])).collect()
    }

    /// A shirt goes deeper under a jacket, but not into skin that is higher between its corners than right under them.
    #[test]
    fn cloth_under_cloth_stays_over_what_is_between_its_corners() {
        let (shirt, jacket, skin) = (sheet(0.0, 0.04), sheet(0.01, 0.05), sheet(-0.012, 0.05));
        let mut bump = sheet(-0.002, 0.004);
        bump.positions.iter_mut().for_each(|p| *p += Vec3::new(0.013, 0.0, -0.013));
        // How high the shirt then is over the middle of that.
        let over = |under: &[[Vec3; 3]]| {
            let by = deeper(&shirt, &tris(&jacket), under);
            shirt.indices.as_chunks::<3>().0.iter().find_map(|t| hit(t.map(|i| shirt.positions[i as usize] + by[i as usize]), Vec3::new(0.013, -0.1, -0.013), Vec3::Y)).unwrap().0 - 0.1
        };
        assert!((-0.009..-0.006).contains(&over(&tris(&skin))), "{}", over(&tris(&skin)));
        let there = over(&[tris(&skin), tris(&bump)].concat());
        assert!(there > -0.001, "the shirt is at {there}, and what is under it at -0.002");
    }

    /// A closed box, its sides facing out.
    fn shell() -> Prim {
        let corner = |k: usize| Vec3::new([-0.05, 0.05][k & 1], [-0.05, 0.05][k >> 1 & 1], [-0.05, 0.05][k >> 2]);
        let mut p = sheet(0.0, 0.0);
        p.positions = (0..8).map(corner).collect();
        p.normals = Some(p.positions.iter().map(|p| p.normalize()).collect());
        p.indices = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]).flat_map(|t| {
            let [a, b, c] = t.map(corner);
            if (b - a).cross(c - a).dot(a + b + c) > 0.0 { t } else { [t[0], t[2], t[1]] }
        }).map(|i| i as u32).collect();
        p
    }

    /// What is shut in on all sides isn't seen, and all else is, also right under the surface.
    #[test]
    fn only_what_is_shut_in_is_unseen() {
        let mut shell = tris(&shell());
        assert!(seen(&shell, &[], false).iter().all(|s| *s));
        let inside = [tris(&sheet(0.0, 0.03)), tris(&sheet(0.0497, 0.03))].concat();
        assert_eq!(seen(&inside, &shell, false), [false, false, true, true]);
        // With a side gone one looks in.
        shell.drain(..2);
        assert!(seen(&inside, &shell, false).iter().all(|s| *s));
    }

    /// What only a shape brings out counts as seen, with what is next to it, and the rest doesn't.
    #[test]
    fn what_a_face_never_shows_is_told_from_what_it_does() {
        let mut face = shell();
        let own = face.indices.len() / 3;
        for x in [-0.02, 0.02] {
            let (at, n) = (sheet(0.0, 0.01), face.positions.len() as u32);
            face.positions.extend(at.positions.iter().map(|p| *p + Vec3::X * x));
            face.normals.as_mut().unwrap().extend(at.normals.unwrap());
            face.indices.extend(at.indices.iter().map(|i| i + n));
        }
        let of = |face: &Prim, shapes: &[&str]| never_seen(std::slice::from_ref(face), &shapes.iter().map(|s| s.to_string()).collect::<Vec<_>>())[0].clone();
        let never = of(&face, &[]);
        assert!(never[..own].iter().all(|n| !n) && never[own..] == [true; 4], "{never:?}");
        // The shape lifts the first of them out of the box.
        let by = (0..face.positions.len()).map(|i| if (8..12).contains(&i) { Vec3::Y * 0.08 } else { Vec3::ZERO }).collect();
        face.shapes = vec![wundur_render::gltf::Shape { name: "Out".into(), positions: by, normals: None }];
        assert_eq!(of(&face, &["Out"])[own..], [false, false, true, true]);
    }

    /// A shirt that comes through a jacket goes, where the jacket lay over all of it; where some
    /// of it is to be seen past the edge it stays, and the jacket goes out over it.
    #[test]
    fn cloth_stays_under_what_lies_over_it() {
        // (A little aside, or places fall right on the line between two triangles.)
        let aside = |mut p: Prim| { p.positions.iter_mut().for_each(|p| p.x += 0.0013); p };
        let (was, is) = (aside(sheet(0.005, 0.03)), aside(sheet(-0.004, 0.03)));
        let (mut small, mut wide) = (sheet(0.0, 0.02), sheet(0.0, 0.04));
        drop_what_came_through(&mut small, &tris(&was), &tris(&is));
        drop_what_came_through(&mut wide, &tris(&was), &tris(&is));
        assert!(small.indices.is_empty() && wide.indices.len() == 6);
        // (The skin comes first; there is none here.)
        let skin = || { let mut p = sheet(0.0, 0.0); p.indices.clear(); p };
        let mut prims = [skin(), wide, is.clone()];
        cover(&mut prims, &[vec![], vec![], tris(&was)], &[], |i, j| i > 0 && j > i);
        assert!(prims[1].positions == sheet(0.0, 0.04).positions);
        assert!(prims[2].positions.iter().all(|p| (0.001..0.004).contains(&p.y)), "{:?}", prims[2].positions);
        // Cloth that was never over it stays where it is.
        let mut prims = [skin(), sheet(0.0, 0.04), is.clone()];
        cover(&mut prims, &[vec![], vec![], tris(&aside(sheet(-0.03, 0.03)))], &[], |i, j| i > 0 && j > i);
        assert!(prims[2].positions == is.positions);
    }

    /// A shirt tucked into trousers stays in them in a light file too, all round, and the waistband
    /// stands off no further than it did.
    #[test]
    fn a_tucked_shirt_stays_in_the_trousers() {
        let doc = CharacterDoc::parse(r##"{ "format": "wundur-character", "version": 1, "settings": {}, "wear": { "top": { "id": "base_top", "tucked": true, "front": "buttons", "fit": -0.2, "length": 0.25, "drape": 0.6 }, "bottom": { "id": "base_bottom", "fit": -0.4, "drape": 0.6 } } }"##).unwrap();
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let mut wide = None;
        for triangles in [None, Some(24_000), Some(9_000)] {
            let m = model(&mut human, &Clips::built_in(), None, &Options { triangles, texture: 64, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true });
            let of = |n: &str| &m.meshes[m.nodes[m.node(n).unwrap()].mesh.unwrap()].prims[0];
            let (shirt, trousers) = (of("Top"), tris(of("Bottom")));
            let rim = trousers.iter().flatten().map(|p| p.y).fold(f32::MIN, f32::max);
            let band = |p: &Vec3| (rim - 0.03..rim - 0.008).contains(&p.y);
            // Past the shirt, away from the middle of the waist, there is still the band.
            let middle = Vec3::new(0.0, 0.0, 0.04);
            let on = |t: [Vec3; 3]| SPOTS.map(|k| t[0] * k[0] + t[1] * k[1] + t[2] * k[2]);
            let out = tris(shirt).into_iter().flat_map(on).filter(band).filter(|p| ahead(&trousers, *p, ((*p - middle) * Vec3::new(1.0, 0.0, 1.0)).normalize(), 0.04).is_none()).count();
            let far = trousers.iter().flatten().filter(|p| band(p)).map(|p| p.x).fold(0.0, f32::max);
            assert!(out == 0 && far < *wide.get_or_insert(far) + 0.004, "{triangles:?}: {out} out, {far} of {wide:?}");
        }
    }

    /// How many places there are across a head, a millimetre each.
    const WIDE: usize = 260;

    /// What is in front at each of them, looked down on from so many degrees up: which mesh, and the colour there.
    fn in_front(m: &Model, down: f32) -> Vec<Option<(usize, Vec3)>> {
        const CELL: f32 = 0.001;
        let (sin, cos) = down.to_radians().sin_cos();
        let from = wundur_render::pose::pose(m, None).world[m.node("mixamorig:Head").unwrap()].w_axis.truncate() + Vec3::Y * 0.1;
        let turned = |p: Vec3| { let p = p - from; Vec3::new(p.x / CELL + WIDE as f32 / 2.0, (p.y * cos - p.z * sin) / CELL + WIDE as f32 / 2.0, p.y * sin + p.z * cos) };
        let (mut depth, mut on) = (vec![f32::MIN; WIDE * WIDE], vec![None; WIDE * WIDE]);
        for (k, p) in m.meshes.iter().map(|m| &m.prims[0]).enumerate() {
            let picture = m.materials[p.material.unwrap()].base_tex.as_ref().and_then(|t| m.images[t.image?].as_ref());
            let at: Vec<Vec3> = p.positions.iter().map(|p| turned(*p)).collect();
            for t in p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)) {
                let [a, b, c] = t.map(|i| at[i]);
                let area = (b - a).truncate().perp_dot((c - a).truncate());
                let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
                if area.abs() < 1e-6 || hi.x < 0.0 || hi.y < 0.0 || lo.x >= WIDE as f32 || lo.y >= WIDE as f32 {
                    continue;
                }
                for (x, y) in (lo.y.max(0.0) as usize..=(hi.y as usize).min(WIDE - 1)).flat_map(|y| (lo.x.max(0.0) as usize..=(hi.x as usize).min(WIDE - 1)).map(move |x| (x, y))) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let k3 = [(b, c), (c, a), (a, b)].map(|(u, v)| (u.truncate() - q).perp_dot(v.truncate() - q) / area);
                    let z = a.z * k3[0] + b.z * k3[1] + c.z * k3[2];
                    if k3.iter().any(|k| *k < 0.0) || z <= depth[y * WIDE + x] {
                        continue;
                    }
                    let color = picture.zip(p.uv0.as_ref()).map(|(t2, uv)| {
                        let (w, h, px) = &t2.levels[0];
                        let uv = (0..3).map(|i| uv[t[i]] * k3[i]).sum::<Vec2>();
                        let i = |v: f32, n: u32| ((v.rem_euclid(1.0) * n as f32) as u32).min(n - 1) as usize;
                        let i = (i(uv.y, *h) * *w as usize + i(uv.x, *w)) * 4;
                        [px[i], px[i + 1], px[i + 2], px[i + 3]]
                    });
                    if color.is_none_or(|c| c[3] > 100) {
                        (depth[y * WIDE + x], on[y * WIDE + x]) = (z, Some((k, color.map_or(Vec3::ONE, |c| Vec3::new(c[0].into(), c[1].into(), c[2].into())))));
                    }
                }
            }
        }
        on
    }

    /// Hair of fewer triangles has gaps, and its edge would be further up the forehead. No light patch of skin is seen in
    /// it, which is seen from far off, nor skin in the hair's colour in front of it.
    #[test]
    fn no_skin_is_seen_through_hair_that_is_thinned_out() {
        let cut = |hair: &str| CharacterDoc::parse(&format!(r##"{{ "format": "wundur-character", "version": 1, "settings": {{ "head": 0.6, "head_forward": 0.15, "cut_real": 1.0, "cut_length": 0.9, "cut_volume": 0.9, "cut_part": 0.5, "cut_lift": 0.1, "cut_wave": 1.0, "cut_curl": 0.1, "cut_uneven": 0.35, "cut_sweep": 0.2, "cut_across": 0.2, "cut_detail": 0.8 }}, "wear": {{ "hair": {{ "id": "{hair}", "color": "#4e3e31" }}, "top": {{ "id": "base_top" }} }} }}"##)).unwrap();
        for id in ["base_bob", "base_side_part", "base_crop"] {
            let doc = cut(id);
            let mut human = Human::new(doc.settings);
            human.dress(&doc.wear);
            let mut of = |triangles| model(&mut human, &Clips::built_in(), None, &Options { triangles, texture: 1024, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true });
            let full = of(None);
            let mesh = |name: &str| full.nodes[full.node(name).unwrap()].mesh.unwrap();
            let (hair, body) = (mesh("Hair"), mesh("Body"));
            for (most, one_in) in [(30_000, 2500), (18_000, 700)] {
                let light = of(Some(most));
                for down in [0.0, 25.0, 50.0] {
                    let (was, is) = (in_front(&full, down), in_front(&light, down));
                    let usual = |k: usize| { let all: Vec<f32> = was.iter().flatten().filter(|x| x.0 == k).map(|x| x.1.element_sum()).collect(); all.iter().sum::<f32>() / all.len() as f32 };
                    let (between, all) = ((usual(hair) + usual(body)) / 2.0, was.iter().flatten().filter(|x| x.0 == hair).count());
                    // Where hair was, and all round there for a few millimetres.
                    let well_in = |i: usize| (0..81).all(|k| was.get((i + k / 9 * WIDE + k % 9).wrapping_sub(4 * WIDE + 4)).is_some_and(|x| x.is_some_and(|x| x.0 == hair)));
                    let skin = |light: bool, inside: bool| (0..is.len()).filter(|i| was[*i].is_some_and(|x| x.0 == hair) && is[*i].is_some_and(|x| x.0 == body && (x.1.element_sum() > between) == light) && well_in(*i) == inside).count();
                    assert!(skin(true, true) * one_in < all, "{id}, {most}, from {down}: {} mm² of bare skin in {all} of hair", skin(true, true));
                    if down == 0.0 && id != "base_bob" {
                        assert!(skin(false, false) * 120 < all, "{id}, {most}: {} mm² of dark skin in front of {all} of hair", skin(false, false));
                    }
                }
            }
        }
    }

    /// Hair a hat has most of takes less of a light file, and the rest of them gets it.
    #[test]
    fn hair_under_a_hat_makes_room() {
        let mut doc = crate::people::person("Mei").unwrap().instead_of(&CharacterDoc::default());
        doc.wear.put("hat", Some("base_beanie"));
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let m = model(&mut human, &Clips::built_in(), None, &Options { triangles: Some(9_000), texture: 64, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true });
        let many = |n: &str| m.meshes[m.nodes[m.node(n).unwrap()].mesh.unwrap()].prims[0].indices.len() / 3;
        let all: usize = m.meshes.iter().map(|m| m.prims[0].indices.len() / 3).sum();
        assert!((8_500..9_300).contains(&all), "{all}");
        assert!((1_200..2_300).contains(&many("Hair")) && many("Body") > 3_300 && many("Hat") > 700, "{} {} {}", many("Hair"), many("Body"), many("Hat"));
    }

    /// A braid keeps the way its sides face and enough of itself to cover the head.
    #[test]
    fn a_braid_stays_whole_in_a_light_file() {
        let doc = CharacterDoc::parse(r##"{ "format": "wundur-character", "version": 1, "settings": {}, "wear": { "hair": { "id": "braid01" }, "top": { "id": "base_top" }, "bottom": { "id": "base_bottom" }, "shoes": { "id": "base_boots" } } }"##).unwrap();
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let clips = Clips::built_in();
        let mut of = |triangles| {
            let m = model(&mut human, &clips, None, &Options { triangles, texture: 64, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true });
            m.meshes[m.nodes[m.node("Hair").unwrap()].mesh.unwrap()].prims[0].clone()
        };
        let (full, light) = (of(None), of(Some(9_000)));
        assert!(light.indices.len() / 3 > 2_400, "{}", light.indices.len() / 3);
        // Each corner that is left is one there was, and is lit as it was.
        let normal = |p: &Prim, i: usize| p.normals.as_ref().unwrap()[i];
        for i in (0..light.positions.len()).step_by(7) {
            let best = (0..full.positions.len()).filter(|j| full.positions[*j].distance(light.positions[i]) < 1e-3).map(|j| normal(&full, j).dot(normal(&light, i))).fold(-1.0, f32::max);
            assert!(best > 0.95, "{i}: {best}");
        }
    }

    /// Its eyes shut and its mouth speaks in the file as in the tab, also with few triangles, and
    /// its bones have the same path whatever the file is called. Without speech there is none of it.
    #[test]
    fn the_file_can_blink_and_speak() {
        let dir = std::env::temp_dir().join(format!("wundur-human-blink-{}", std::process::id()));
        let doc = CharacterDoc::default();
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let sounds = crate::mouth::SOUNDS.map(|s| s.0);
        for (name, triangles, speech) in [("Ada.glb", None, true), ("Another name.glb", Some(9_000), true), ("Quiet.glb", Some(9_000), false)] {
            let to = dir.join(name);
            write(&doc, &mut human, &Clips::built_in(), &to, &Options { triangles, texture: 64, clips: vec![], fit: true, speech, faces: Some(vec![]), capture: false, hair: false, helpers: true }).unwrap();
            let m = wundur_render::gltf::load(&to).unwrap();
            assert!(m.roots.iter().all(|r| m.nodes[*r].name == SKELETON) && m.roots.len() == 1);
            let prim = |n: &str| &m.meshes[m.nodes[m.node(n).unwrap()].mesh.unwrap()].prims[0];
            assert_eq!(prim("Body").shapes.len(), if speech { 16 } else { 1 });
            for n in ["Body", "Lashes"] {
                let s = &prim(n).shapes;
                assert!(s[0].name == crate::BLINK && s[0].normals.is_some(), "{n}");
                assert!(s[0].positions.iter().any(|d| d.length() > 0.004), "{n}");
            }
            // The eyes turn only when they are told to look somewhere.
            assert!(prim("Eyes").shapes.is_empty() && (speech || prim("Brows").shapes.is_empty()));
            for n in ["Lashes", "Mouth"].iter().filter(|_| speech) {
                assert!(prim(n).shapes.iter().map(|s| &s.name).eq(prim("Body").shapes.iter().map(|s| &s.name)), "{n}");
            }
            let seen = |much| crate::blink::tests::seen(prim("Body"), prim("Eyes"), much);
            assert!(seen(0.0) > 50, "{name}: {}", seen(0.0));
            assert_eq!(seen(1.0), 0, "{name}");
            // At rest none of it is on.
            let bytes = std::fs::read(&to).unwrap();
            let long = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + long]).unwrap();
            let body = json["meshes"].as_array().unwrap().iter().find(|m| m["name"] == "Body").unwrap();
            let names: Vec<&str> = [crate::BLINK].into_iter().chain(sounds.into_iter().filter(|_| speech)).collect();
            assert!(body["weights"] == serde_json::json!(vec![0.0; names.len()]) && body["extras"]["targetNames"] == serde_json::json!(names));
            assert_eq!(m.node("Mouth").is_some(), speech);
            if speech {
                let inside = prim("Mouth");
                assert!(inside.indices.len() / 3 > 700, "{}", inside.indices.len() / 3);
                let open = prim("Body").shapes.iter().find(|s| s.name == crate::mouth::OPEN).unwrap();
                assert!(open.positions.iter().any(|d| d.y < -0.015), "{name}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file has the faces it is asked for and no others, in their order whatever was looked at
    /// before, on all that a face moves; and each looks as it does in the tab.
    #[test]
    fn a_file_has_the_faces_it_is_asked_for() {
        let mut doc = crate::people::person("Nora").unwrap().instead_of(&CharacterDoc::default());
        doc.wear.put("lashes", Some("eyelashes01"));
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        // (As someone may have looked at these.)
        human.express(&[("Laugh", 1.0), ("eyeLookUpLeft", 0.5), ("viseme_O", 0.3)]);
        let clips = Clips::built_in();
        let mut of = |triangles, speech, faces: bool, capture| model(&mut human, &clips, None, &Options { triangles, texture: 64, clips: vec![], fit: false, speech, faces: if faces { None } else { Some(vec![]) }, capture, hair: false, helpers: true });
        let names = |m: &Model, n: &str| -> Vec<String> { m.node(n).map_or(vec![], |i| m.meshes[m.nodes[i].mesh.unwrap()].prims[0].shapes.iter().map(|s| s.name.clone()).collect()) };
        let ready: Vec<&str> = crate::moods::MOODS.iter().map(|m| m.0).collect();

        let quiet = of(None, false, false, false);
        assert!(names(&quiet, "Body") == ["Blink"] && names(&quiet, "Brows").is_empty() && quiet.node("Mouth").is_none());
        for most in [None, Some(12_000)] {
            let moods = of(most, false, true, false);
            assert_eq!(names(&moods, "Body"), [&["Blink"][..], &ready].concat());
            for n in ["Brows", "Lashes", "Mouth"] {
                assert_eq!(names(&moods, n), names(&moods, "Body"), "{n}");
                let p = &moods.meshes[moods.nodes[moods.node(n).unwrap()].mesh.unwrap()].prims[0];
                let laugh = p.shapes.iter().find(|s| s.name == "Laugh").unwrap();
                assert!(laugh.positions.iter().any(|d| d.length() > 0.001), "{n}");
            }
        }
        let all = of(None, true, true, true);
        assert_eq!(names(&all, "Body"), crate::face::names().collect::<Vec<_>>());
        assert_eq!(names(&all, "Eyes"), names(&all, "Body"));
        let capture = names(&of(None, false, false, true), "Body");
        assert!(capture.len() == 53 && capture[1..].iter().all(|n| !n.starts_with("viseme_") && !ready.contains(&n.as_str())), "{capture:?}");
    }

    /// Its eyes turn on bones of their own, the dome over each with it, and not the water at its lid.
    #[test]
    fn the_eyes_of_a_file_look_about() {
        for style in ["realistic", "saturday"] {
            let doc = crate::people::person("Nora").unwrap().instead_of(&CharacterDoc::default()).styled(crate::kinds::style(style).unwrap());
            let mut human = Human::new(doc.settings);
            human.dress(&doc.wear);
            let m = model(&mut human, &Clips::built_in(), None, &Options { triangles: None, texture: 64, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true });
            let rest = wundur_render::pose::pose(&m, None);
            let head = m.node("mixamorig:Head").unwrap();
            let mut set = vec![None; m.nodes.len()];
            for name in EYES {
                let i = m.node(name).unwrap();
                assert!(m.nodes[head].children.contains(&i) && m.skins[0].joints.contains(&i));
                // Along the file's own axes: up is up, whatever way the head's bone lies.
                let at = wundur_render::pose::world_at(&m, usize::MAX, 0.0)[i];
                assert!(at.to_scale_rotation_translation().1.angle_between(Quat::IDENTITY) < 0.02, "{style}");
                set[i] = Some((m.nodes[i].translation, m.nodes[i].rotation * Quat::from_rotation_y(0.3), Vec3::ONE));
            }
            let turned = wundur_render::pose::pose_with(&m, None, &set);
            // How far the places of each mesh went, in the order the scene has them.
            let mut from = 0;
            for n in m.nodes.iter().filter(|n| n.mesh.is_some()) {
                let many = m.meshes[n.mesh.unwrap()].prims[0].positions.len();
                let went: Vec<f32> = (from..from + many).map(|i| rest.pos[i].distance(turned.pos[i])).collect();
                from += many;
                let most = went.iter().copied().fold(0.0, f32::max);
                match n.name.as_str() {
                    "Eyes" => assert!((0.002..0.02).contains(&most) && went.iter().filter(|w| **w > 1e-4).count() * 10 > many * 8, "{style}: {most}"),
                    crate::wet::LABEL => assert!(most > 0.002 && went.iter().filter(|w| **w < 1e-6).count() == crate::wet::stays().len(), "{style}"),
                    other => assert!(most < 1e-6, "{style} {other}: {most}"),
                }
            }
        }
    }

    /// What a game plays is what the tab shows: a clip made to fit a wide body, its hands kept
    /// out of the thighs, and not the clip as it came.
    #[test]
    fn the_file_moves_as_it_was_fitted() {
        use crate::Settings;
        let settings = Settings::default().with("hips", 1.0).with("thighs", 1.0).with("weight", 0.7);
        let mut human = Human::new(settings);
        human.dress(&CharacterDoc::default().wear.with("bottom", "cortu_cargo_pants"));
        let clips = Clips::built_in();
        let sit = clips.list().iter().position(|c| c.0 == "Sitting").unwrap();
        let fitted = human.fit_clip(&clips, sit, None);
        // When a hand was moved most.
        let time_side = fitted.moments.iter().flat_map(|m| [0, 1].map(|s| (m.time, s, m.hands[s].moved))).fold((0.0, 0, 0.0), |a, b| if b.2 > a.2 { b } else { a });
        let (time, side) = (time_side.0, time_side.1);
        let o = |fit| Options { triangles: Some(12_000), texture: 256, clips: vec![sit], fit, speech: true, faces: Some(vec![]), capture: false, hair: false, helpers: true };
        let motion = crate::contact::Motion::default();
        let (on, off) = (model(&mut human, &clips, Some(&motion), &o(true)), model(&mut human, &clips, None, &o(false)));
        let hand = ["mixamorig:LeftHand", "mixamorig:RightHand"][side];
        let at = |m: &Model| wundur_render::pose::world_at(m, 0, time)[m.node(hand).unwrap()].w_axis.truncate();
        let live = |w: crate::contact::World| w[human.joint(hand).unwrap()].0;
        let (fit, came) = (live(human.world(&human.fitted(&clips, sit, time, &fitted))), live(human.world(&clips.pose(&human, sit, time))));
        assert!(fit.distance(came) > 0.01, "fitting moved it {}", fit.distance(came));
        assert!(at(&on).distance(fit) < 0.005, "{}", at(&on).distance(fit));
        assert!(at(&off).distance(came) < 0.005, "{}", at(&off).distance(came));
    }
}
