//! A character as a model for a game: each thing worn its own mesh on one skeleton with
//! Mixamo's bone names, with only what an engine's own material can draw.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::json;
use wundur_render::glam::{IVec3, Mat4, Quat, Vec2, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Animation, Channel, Interp, Mesh, Model, Node, Path3, Prim, Skin, Texture};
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
    /// With teeth, a tongue and the shapes of speaking ([`crate::mouth`]); the blink is always
    /// there. Without them a file is some 4 MB smaller.
    pub speech: bool,
    /// With what a material for hair can use in further texture coordinates ([`crate::groom::told`]).
    pub hair: bool,
    /// With the bones that help where limbs bend and turn (`Helper_*`), if the character has them.
    /// The animations in the file move them. One that is added in an engine doesn't, and without
    /// their turns joints bend worse than with none of them ([`UNITY_JOINTS`] gives them).
    pub helpers: bool,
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

/// How much deeper skin and clothes under other clothes lie in a file of fewer triangles, in metres.
const SUNK: f32 = 0.01;

/// How wide the picture of what is under hair is.
const UNDER: usize = 1024;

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
fn deeper(own: &Prim, over: &[[Vec3; 3]], under: &[[Vec3; 3]]) -> Vec<Vec3> {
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
            let room = ahead(under, p - way * 5e-4, -way, SUNK + 0.004).map_or(SUNK, |far| (far - 0.004).max(0.0));
            -way * room
        });
    }
    by
}

/// Where on the skin's picture hair lies over it, [`UNDER`] wide and half as high: 1 where nothing
/// is seen of the skin, down to 0 at the hairline and wherever there is none.
fn under_hair(skin: &Prim, laid: &[Vec2], hair: &Prim, picture: &Texture) -> Vec<f32> {
    let mut out = vec![0.0f32; UNDER * UNDER / 2];
    let (Some(normals), Some(uv)) = (&skin.normals, &hair.uv0) else { return out };
    let (w, h, px) = &picture.levels[0];
    let opaque = |at: Vec2| {
        let on = |v: f32, n: u32| ((v.rem_euclid(1.0) * n as f32) as u32).min(n - 1) as usize;
        px[(on(at.y, *h) * *w as usize + on(at.x, *w)) * 4 + 3] > 100
    };
    let body = crate::data::Body::get();
    let mut known = HashMap::new();
    let mut much = |i: usize| -> f32 {
        *known.entry(body.verts[i]).or_insert_with(|| {
            let from = body.base[usize::from(body.verts[i])];
            let (az, el) = crate::hairdo::round(from);
            // Not the forehead under a fringe, nor the ears and the neck under long hair.
            let grows = crate::hairdo::smooth(1.0, 7.0, el - crate::grown::first(az));
            if !crate::sheet::on_head(i) || from.y < 6.6 || grows == 0.0 || crate::hairdo::Skull::get().off(from).abs() > 0.12 {
                return 0.0;
            }
            let (p, out) = (skin.positions[i], normals[i].normalize_or_zero());
            let near: Vec<[usize; 3]> = hair.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).filter(|t| t.iter().any(|i| hair.positions[*i].distance_squared(p) < 0.0036)).collect();
            let (a, b) = out.any_orthonormal_pair();
            let ways = [Vec3::ZERO, a, -a, b, -b].map(|d| (out + d * 0.5).normalize());
            let hidden = ways.iter().filter(|way| near.iter().any(|t| {
                hit(t.map(|i| hair.positions[i]), p - **way * 0.002, **way).is_some_and(|(far, x, y)| far < 0.05 && opaque(uv[t[0]] * (1.0 - x - y) + uv[t[1]] * x + uv[t[2]] * y))
            })).count();
            grows * crate::hairdo::smooth(0.3, 0.9, hidden as f32 / ways.len() as f32)
        })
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
fn face_larger(skin: &[Vec3]) -> Vec<Vec3> {
    /// Between the nose and the mouth on the packed body.
    const FACE: Vec3 = Vec3::new(0.0, 7.1, 1.4);
    const LARGER: f32 = 1.5;
    let body = crate::data::Body::get();
    let much: Vec<f32> = (0..skin.len()).map(|i| crate::hairdo::smooth(1.1, 0.4, body.base[usize::from(body.verts[i])].distance(FACE))).collect();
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
/// another shape (`Blink`), and its skin, teeth and tongue the shapes of speaking
/// ([`crate::mouth::SOUNDS`]), at rest not taken on at all.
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
    human.learn_blink();
    if o.speech {
        human.learn_speech();
    }
    let from = &human.model;
    // What each mesh is called: the body, then each slot worn.
    let names: Vec<(&str, &str)> = std::iter::once(("body", "Body")).chain(human.slots().map(|s| (s, crate::growths::label(s).or(match s { crate::wet::SLOT => Some(crate::wet::LABEL), crate::gear::LENSES => Some(crate::gear::LABEL), _ => None }).unwrap_or_else(|| SLOTS.iter().find(|x| x.0 == s).map_or("Mouth", |x| x.1))))).filter(|n| o.speech || n.0 != crate::mouth::SLOT).collect();
    // Not the outline: an engine draws its own, as wide on the screen from near and far.
    let things = names.len();
    let mut prims = from.meshes[0].prims[..things].to_vec();
    if !o.speech {
        // As the live view may have looked at it speaking.
        prims.iter_mut().for_each(|p| p.shapes.retain(|s| s.name == crate::BLINK));
    }
    if o.hair {
        human.worn.iter().zip(&mut prims[1..]).filter(|x| x.0.slot() == "hair").for_each(|(w, p)| if let Some(t) = w.told() { p.uv1 = None; p.told = t });
    } else {
        // Of use to the live view alone.
        prims[1..].iter_mut().for_each(|p| p.uv1 = None);
    }
    // Which of its triangles go is settled in the body's own layout, where nothing is stretched.
    let own = crate::data::Body::get().uv[..prims[0].positions.len()].to_vec();
    let laid = prims[0].uv0.replace(own);
    prims[0].uv1 = laid;
    // Faces are read from their eyes, brows and lashes, which are small: the rest makes way.
    // So do clothes made of few triangles already, for how many there are to be: with fewer they
    // lose their shape.
    let enough = o.triangles.map_or(0, |most| most / 9).min(2100);
    let few: Vec<&str> = names.iter().zip(&prims).filter(|(n, p)| is_clothes(n.0) && p.indices.len() / 3 < enough).map(|x| x.0.0).collect();
    let small = |slot: &str| matches!(slot, "eyes" | "brows" | "lashes" | crate::mouth::SLOT | crate::wet::SLOT | crate::gear::LENSES) || few.contains(&slot);
    let mut under = None;
    if let Some(most) = o.triangles.filter(|most| *most < prims.iter().map(|p| p.indices.len() / 3).sum()) {
        // Thinned out, hair no longer covers all the skin under it, which then takes its colour.
        let hair = names.iter().position(|n| n.0 == "hair");
        let picture = hair.and_then(|i| from.materials[i].base_tex.as_ref()).and_then(|t| from.images[t.image?].as_ref());
        if let (Some(i), Some(picture), Some(laid)) = (hair, picture, &prims[0].uv1) {
            under = Some((i, under_hair(&prims[0], laid, &prims[i], picture)));
        }
        // With fewer triangles, skin that curves in under cloth is cut across, and would come out
        // through it: what is left of it under there goes deeper first. (Not the head's, under
        // hair or a hat: the lids shut over the eyes by a hair's breadth.)
        let skin = &mut prims[0];
        if let Some(out) = &skin.normals {
            for (i, p) in skin.positions.iter_mut().enumerate().filter(|x| !crate::sheet::on_head(x.0) && human.hidden.get(crate::data::Body::get().verts[x.0] as usize) == Some(&true)) {
                *p -= out[i].normalize_or_zero() * SUNK;
            }
        }
        let tris = |p: &Prim| -> Vec<[Vec3; 3]> { p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| p.positions[i as usize])).collect() };
        let cloth = |i: &usize| is_clothes(names[*i].0) && !crate::doc::is_on_head(names[*i].0);
        let all: Vec<Vec<[Vec3; 3]>> = prims.iter().map(tris).collect();
        let mut covered = vec![];
        for i in (0..things).filter(cloth) {
            let over: Vec<[Vec3; 3]> = (0..things).filter(cloth).filter(|j| *j != i).flat_map(|j| all[j].iter().copied()).collect();
            let by = deeper(&prims[i], &over, &[&all[0][..], &over].concat());
            prims[i].positions.iter_mut().zip(&by).for_each(|(p, d)| *p += *d);
            covered.push((i, by));
        }
        // The undercut's separate locks are closed and far enough apart to keep both sides and
        // their own light.
        let closed = human.settings().of("lock_separation") > 0.0 && human.wears_undercut();
        // Grown hair is few triangles as it is, and one closed mass: it stays whole and keeps its
        // own light, unless there is hardly room for the rest.
        let grown = human.wears_grown();
        if let Some(i) = hair.filter(|_| !closed && !grown) {
            let (skin, rest) = prims.split_at_mut(1);
            one_sided(&mut rest[i - 1], &skin[0]);
        }
        // Little is seen of the teeth, but with fewer than this they are fangs.
        if o.speech && let Some(teeth) = prims.last_mut() {
            glb::simplify(teeth, (most / 20).max(1000), true, &[]);
        }
        // Eyes are round and the water on them flat: far fewer do from where such a file is seen.
        for (p, (slot, _)) in prims.iter_mut().zip(&names) {
            match *slot {
                "eyes" => glb::simplify(p, (most / 25).max(300), false, &[]),
                crate::wet::SLOT => glb::simplify(p, (most / 45).max(160), false, &[]),
                _ => {}
            }
        }
        // The lids, with the skin round them that hardly moves, and the lips stay whole, to shut
        // and to speak: all make way for them, not the rest of the face alone.
        let mut whole: Vec<bool> = prims[0].shapes.iter().find(|s| s.name == crate::BLINK).map_or_else(Vec::new, |s| s.positions.iter().map(|d| d.length() > 0.0003).collect());
        whole.resize(prims[0].positions.len(), false);
        if o.speech {
            crate::mouth::lips(crate::data::Body::get(), &human.skin_places()).into_iter().zip(&mut whole).for_each(|(l, w)| *w |= l);
        }
        // Hair first: it is loose locks, all of which must stay, so it may not come down as far
        // as its share. The rest share what it leaves.
        for hair in [true, false] {
            if hair && grown {
                prims.iter_mut().zip(&names).filter(|x| x.1.0 == "hair").for_each(|(p, _)| glb::simplify(p, most * 3 / 10, false, &[]));
                continue;
            }
            let cut = |slot: &str| !small(slot) && (hair || slot != "hair");
            let count = |of: bool| prims.iter().zip(&names).filter(|x| cut(x.1.0) == of).map(|x| x.0.indices.len() / 3).sum::<usize>();
            let lids = glb::held(&prims[0], &whole);
            // Hair of many separate locks can take more than the whole budget. The body and clothes
            // keep a third of it all the same: rather too many triangles than nobody there.
            let room = most.saturating_sub(count(false) + lids).max(if hair { 0 } else { most / 3 });
            // By how much each is seen: what is worn on the trunk is large and has folds, edges and
            // pockets, and comes apart first; shoes are small, and made of as many.
            let weight = |slot: &str| match slot { "outer" | "top" | "whole" => 1.7, "shoes" => 0.45, "body" => 0.8, _ => 1.0 };
            let all: f32 = prims.iter().zip(&names).filter(|x| cut(x.1.0)).map(|(p, (slot, _))| weight(slot) * (p.indices.len() / 3 - if *slot == "body" { lids } else { 0 }) as f32).sum();
            let k = room as f32 / all.max(1.0);
            for (p, (slot, _)) in prims.iter_mut().zip(&names).filter(|x| cut(x.1.0) && (x.1.0 == "hair") == hair) {
                let held: &[bool] = if *slot == "body" { &whole } else { &[] };
                let (n, kept) = (p.indices.len() / 3, if held.is_empty() { 0 } else { lids });
                // Which triangles go is told from how far off they would be: seen larger, a nose
                // and a mouth keep more of theirs than an elbow.
                let larger = (*slot == "body").then(|| face_larger(&p.positions));
                let was = larger.map(|l| std::mem::replace(&mut p.positions, l));
                let share = ((n - kept) as f32 * k * weight(slot)) as usize + kept;
                // Hair made of few triangles is as large as any other, and has holes sooner.
                glb::simplify(p, share.max(if hair { most * 3 / 10 } else { 50 }), *slot != "hair", held);
                was.into_iter().for_each(|was| p.positions = was);
            }
        }
        // Skin near a hem can be seen past it and wasn't sunk: where cloth lay over it, it goes
        // under what is left of that.
        let (was, is): (Vec<_>, Vec<_>) = (0..things).filter(cloth).map(|i| (&all[i][..], tris(&prims[i]))).unzip();
        let (was, is) = (was.concat(), is.concat());
        let used: std::collections::BTreeSet<usize> = prims[0].indices.iter().map(|i| *i as usize).filter(|i| !crate::sheet::on_head(*i)).collect();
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
        // What lies over them has fewer triangles now too, and may have come down through them.
        for (i, by) in covered {
            const BACK: f32 = 0.03;
            const ROOM: f32 = 0.006;
            // A jacket is over all else, a top over a bottom, and either over shoes.
            let rank = |j: usize| match names[j].0 { "outer" => 4, "top" | "whole" => 3, "bottom" => 2, "shoes" => 1, _ => 0 };
            let of = |higher: bool| -> Vec<[Vec3; 3]> { (0..things).filter(cloth).filter(|j| *j != i && (rank(*j) > rank(i)) == higher).flat_map(|j| tris(&prims[j])).collect() };
            let (over, lower) = (of(true), of(false));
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
        }
    }
    prims.iter_mut().for_each(glb::compact);
    prims[0].uv0 = prims[0].uv1.take();

    let mut materials = from.materials[..things].to_vec();
    let mut images = from.images.clone();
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
            curls_told(t, crate::hairdo::smooth(0.2, 0.6, was.of("cut_curl")) * (0.45 + 0.55 * was.of("cut_round")));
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

    let joints = from.nodes.len() - 1;
    let first = 1 + prims.len();
    let node = |name: &str| Node { name: name.into(), children: vec![], translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE, matrix: None, mesh: None, skin: None, point: false };
    let hips = from.roots.iter().copied().filter(|r| *r != 0).map(|r| r - 1 + first);
    let mut nodes = vec![Node { children: (1..first).chain(hips).collect(), ..node(SKELETON) }];
    nodes.extend(names.iter().enumerate().map(|(i, n)| Node { mesh: Some(i), skin: Some(0), ..node(n.1) }));
    nodes.extend(from.nodes[1..].iter().map(|n| Node { children: n.children.iter().map(|c| c - 1 + first).collect(), ..n.clone() }));
    let skin = Skin { joints: (first..first + joints).collect(), inverse_bind: from.skins[0].inverse_bind.clone() };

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

/// Locks of hair are thin shells. Brought down to few triangles, their inner sides come through
/// their outer ones; both sides of a face are drawn, so the inner ones can go where there is an
/// outer one by them. Which is which is told by the way each faces, from the head (`skin`) under it.
fn one_sided(p: &mut Prim, skin: &Prim) {
    const NEAR: f32 = 0.012;
    let Some(normals) = &p.normals else { return };
    let head: Vec<Vec3> = skin.positions.iter().enumerate().filter(|x| crate::sheet::on_head(x.0)).map(|x| *x.1).collect();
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

/// Write `doc`'s character to `to` (a `.glb`), and beside it what must be credited, if
/// anything must. Its settings go inside the file (`asset.extras.character`).
pub fn write(doc: &CharacterDoc, human: &mut Human, clips: &Clips, to: &Path, o: &Options) -> Result<Exported, String> {
    to.file_stem().filter(|s| !s.is_empty()).ok_or("it needs a file name")?;
    let m = model(human, clips, o.fit.then_some(&doc.motion), o);
    let owed = credits(&doc.wear);
    let lines = credit_lines(owed.iter().copied());
    let settings = serde_json::to_value(doc).map_err(|e| e.to_string())?;
    let bytes = glb::write(&m, lines.trim_end(), json!({ "character": settings }))?;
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
    if !owed.is_empty() {
        let animated = if m.animations.is_empty() { String::new() } else { format!("\nNo credit is asked for these animations, unless you added your own: {BUILT_IN_BY}\n") };
        put(credit, format!("A game (or anything else) with this character in it must credit:\n\n{lines}{animated}").as_bytes())?;
    } else if credit.is_file() {
        // From when it wore something else.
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
        let full = write(&doc, &mut human, &clips, &to, &Options { triangles: None, texture: 512, clips: vec![walk], fit: true, speech: true, hair: false, helpers: true }).unwrap();
        assert!(ours(&to) && !ours(&dir.join("none.glb")));
        assert_eq!(full.meshes.iter().map(|m| m.1).sum::<usize>(), human.triangles());

        let m = wundur_render::gltf::load(&to).unwrap();
        assert_eq!(m.facts.joints, human.joint_names().count());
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
        assert!(worst < 0.015, "{worst}");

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

        let few = write(&doc, &mut human, &clips, &to, &Options { triangles: Some(12_000), texture: 512, clips: vec![], fit: true, speech: true, hair: false, helpers: true }).unwrap();
        let of = |e: &Exported, n: &str| e.meshes.iter().find(|m| m.0 == n).unwrap().1;
        assert!(few.meshes.iter().map(|m| m.1).sum::<usize>() <= 12_200, "{:?}", few.meshes);
        assert!(of(&full, "Eyes") > of(&few, "Eyes") && of(&few, "Eyes") >= 300 && of(&few, "Hair") > 200);
        let _ = std::fs::remove_dir_all(&dir);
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
            let e = write(&doc, &mut human, &Clips::built_in(), &dir.join("a.glb"), &Options { triangles: Some(most), texture: 64, clips: vec![], fit: true, speech: false, hair: false, helpers: true }).unwrap();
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
            write(&doc, &mut human, &Clips::built_in(), &to, &Options { triangles: None, texture: 512, clips: vec![], fit: true, speech: false, hair: false, helpers: true }).unwrap();
            let m = wundur_render::gltf::load(&to).unwrap();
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
        write(&doc, &mut human, &Clips::built_in(), &to, &Options { triangles: Some(9_000), texture: 64, clips: vec![], fit: true, speech: false, hair: false, helpers: true }).unwrap();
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
        let mut of = |triangles| model(&mut human, &clips, None, &Options { triangles, texture: 1024, clips: vec![], fit: false, speech: false, hair: false, helpers: true });
        let (full, light) = (of(None), of(Some(9_000)));
        let prim = |m: &Model, n: &str| m.meshes[m.nodes[m.node(n).unwrap()].mesh.unwrap()].prims[0].clone();
        let many = |n: &str| prim(&light, n).indices.len() / 3;
        let all: usize = light.meshes.iter().map(|m| m.prims[0].indices.len() / 3).sum();
        assert!((8_500..9_300).contains(&all), "{all}");
        assert!(many("Jacket") > 900 && many("Body") > 2_000 && many("Eyes") + many("Eye water") < 700, "{} {} {}", many("Jacket"), many("Body"), many("Eyes") + many("Eye water"));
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

    /// A braid keeps the way its sides face and enough of itself to cover the head.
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

    #[test]
    fn a_braid_stays_whole_in_a_light_file() {
        let doc = CharacterDoc::parse(r##"{ "format": "wundur-character", "version": 1, "settings": {}, "wear": { "hair": { "id": "braid01" }, "top": { "id": "base_top" }, "bottom": { "id": "base_bottom" }, "shoes": { "id": "base_boots" } } }"##).unwrap();
        let mut human = Human::new(doc.settings);
        human.dress(&doc.wear);
        let clips = Clips::built_in();
        let mut of = |triangles| {
            let m = model(&mut human, &clips, None, &Options { triangles, texture: 64, clips: vec![], fit: false, speech: false, hair: false, helpers: true });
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
            write(&doc, &mut human, &Clips::built_in(), &to, &Options { triangles, texture: 64, clips: vec![], fit: true, speech, hair: false, helpers: true }).unwrap();
            let m = wundur_render::gltf::load(&to).unwrap();
            assert!(m.roots.iter().all(|r| m.nodes[*r].name == SKELETON) && m.roots.len() == 1);
            let prim = |n: &str| &m.meshes[m.nodes[m.node(n).unwrap()].mesh.unwrap()].prims[0];
            for n in ["Body", "Lashes"] {
                let s = &prim(n).shapes;
                assert!(s.len() == if speech && n == "Body" { 16 } else { 1 } && s[0].name == crate::BLINK && s[0].normals.is_some(), "{n}");
                assert!(s[0].positions.iter().any(|d| d.length() > 0.004), "{n}");
            }
            assert!(prim("Eyes").shapes.is_empty() && prim("Brows").shapes.is_empty());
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
                assert!(inside.shapes.iter().map(|s| s.name.as_str()).eq(sounds) && inside.indices.len() / 3 > 900);
                let open = prim("Body").shapes.iter().find(|s| s.name == crate::mouth::OPEN).unwrap();
                assert!(open.positions.iter().any(|d| d.y < -0.015), "{name}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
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
        let o = |fit| Options { triangles: Some(12_000), texture: 256, clips: vec![sit], fit, speech: true, hair: false, helpers: true };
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
