//! A character as a model for a game: each thing worn its own mesh on one skeleton with
//! Mixamo's bone names, with only what an engine's own material can draw.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::json;
use wundur_render::glam::{IVec3, Mat4, Quat, Vec3, Vec4};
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

/// How much deeper skin under clothes lies in a file of fewer triangles, in metres.
const SUNK: f32 = 0.01;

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
    // So do clothes made of few triangles already: with fewer, skin comes through them.
    let few: Vec<&str> = names.iter().zip(&prims).filter(|(n, p)| is_clothes(n.0) && p.indices.len() / 3 < 2100).map(|x| x.0.0).collect();
    let small = |slot: &str| matches!(slot, "eyes" | "brows" | "lashes" | crate::mouth::SLOT | crate::wet::SLOT | crate::gear::LENSES) || few.contains(&slot);
    if let Some(most) = o.triangles.filter(|most| *most < prims.iter().map(|p| p.indices.len() / 3).sum()) {
        // With fewer triangles, skin that curves in under cloth is cut across, and would come out
        // through it: what is left of it under there goes deeper first. (Not the head's, under
        // hair or a hat: the lids shut over the eyes by a hair's breadth.)
        let skin = &mut prims[0];
        if let Some(out) = &skin.normals {
            for (i, p) in skin.positions.iter_mut().enumerate().filter(|x| !crate::sheet::on_head(x.0) && human.hidden.get(crate::data::Body::get().verts[x.0] as usize) == Some(&true)) {
                *p -= out[i].normalize_or_zero() * SUNK;
            }
        }
        // The undercut's separate locks are closed and far enough apart to keep both sides and
        // their own light.
        let closed = human.settings().of("lock_separation") > 0.0 && human.wears_undercut();
        // Grown hair is few triangles as it is, and one closed mass: it stays whole and keeps its
        // own light, unless there is hardly room for the rest.
        let grown = human.wears_grown();
        for (p, _) in prims.iter_mut().zip(&names).filter(|x| x.1.0 == "hair" && !closed && !grown) {
            one_sided(p);
        }
        // Little is seen of the teeth, but with fewer than this they are fangs.
        if o.speech && let Some(teeth) = prims.last_mut() {
            glb::simplify(teeth, (most / 20).max(1000), true, &[]);
        }
        // The lids, with the skin round them that hardly moves, and the lips stay whole, to shut and to speak: all make way for them, not the
        // rest of the face alone.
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
            let k = room as f32 / count(true).saturating_sub(lids).max(1) as f32;
            for (p, (slot, _)) in prims.iter_mut().zip(&names).filter(|x| cut(x.1.0) && (x.1.0 == "hair") == hair) {
                let held: &[bool] = if *slot == "body" { &whole } else { &[] };
                let (n, kept) = (p.indices.len() / 3, if held.is_empty() { 0 } else { lids });
                glb::simplify(p, (((n - kept) as f32 * k) as usize + kept).max(50), *slot != "hair", held);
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
/// their outer ones; both sides of a face are drawn, so the inner ones can go. What is left
/// all faces out, and takes the light as the head's shape does.
fn one_sided(p: &mut Prim) {
    const NEAR: f32 = 0.012;
    let at = &p.positions;
    let middle = at.iter().sum::<Vec3>() / at.len().max(1) as f32;
    let faces: Vec<(Vec3, bool)> = p
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| at[i as usize]);
            let m = (a + b + c) / 3.0;
            (m, (b - a).cross(c - a).dot(m - middle) >= 0.0)
        })
        .collect();
    let cell = |v: Vec3| (v / NEAR).floor().as_ivec3();
    let mut outer: HashMap<IVec3, Vec<Vec3>> = HashMap::new();
    for (i, t) in p.indices.as_chunks::<3>().0.iter().enumerate().filter(|x| faces[x.0].1) {
        for v in t.map(|i| at[i as usize]).into_iter().chain([faces[i].0]) {
            outer.entry(cell(v)).or_default().push(v);
        }
    }
    let covered = |m: Vec3| {
        let c = cell(m);
        (0..27).any(|k| outer.get(&(c + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1)).is_some_and(|all| all.iter().any(|v| v.distance_squared(m) < NEAR * NEAR)))
    };
    let left: Vec<u32> = p.indices.as_chunks::<3>().0.iter().zip(&faces).filter(|(_, f)| f.1 || !covered(f.0)).flat_map(|([a, b, c], f)| if f.1 { [*a, *b, *c] } else { [*a, *c, *b] }).collect();
    let normals = at.iter().map(|v| (*v - middle.with_y(middle.y.min(v.y))).normalize_or(Vec3::Y)).collect();
    (p.indices, p.normals) = (left, Some(normals));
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
        assert!(of(&few, "Eyes") == of(&full, "Eyes") && of(&few, "Hair") > 200);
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

    /// Its eyes shut and its mouth speaks in the file as in the tab, also with few triangles, and
    /// its bones have the same path whatever the file is called. Without speech there is none of it.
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
