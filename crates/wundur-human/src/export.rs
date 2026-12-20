//! A character as a model for a game: each thing worn its own mesh on one skeleton with
//! Mixamo's bone names, with only what an engine's own material can draw.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::json;
use wundur_render::glam::{IVec3, Quat, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Animation, Channel, Interp, Mesh, Model, Node, Path3, Prim, Skin, Texture};
use wundur_render::glb;

use crate::clips::{BUILT_IN_BY, Clips};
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

/// The character as it stands, as a model of its own.
pub fn model(human: &mut Human, name: &str, clips: &Clips, o: &Options) -> Model {
    human.paint();
    let from = &human.model;
    // What each mesh is called: the body, then each slot worn.
    let names: Vec<(&str, &str)> = std::iter::once(("body", "Body")).chain(human.slots().map(|s| (s, SLOTS.iter().find(|x| x.0 == s).map_or(s, |x| x.1)))).collect();
    let mut prims = from.meshes[0].prims.clone();
    // Faces are read from their eyes, brows and lashes, which are small: the rest makes way.
    let small = |slot: &str| matches!(slot, "eyes" | "brows" | "lashes");
    if let Some(most) = o.triangles.filter(|most| *most < prims.iter().map(|p| p.indices.len() / 3).sum()) {
        for (p, _) in prims.iter_mut().zip(&names).filter(|x| x.1.0 == "hair") {
            one_sided(p);
        }
        // Hair first: it is loose locks, all of which must stay, so it may not come down as far
        // as its share. The rest share what it leaves.
        for hair in [true, false] {
            let cut = |slot: &str| !small(slot) && (hair || slot != "hair");
            let count = |of: bool| prims.iter().zip(&names).filter(|x| cut(x.1.0) == of).map(|x| x.0.indices.len() / 3).sum::<usize>();
            let k = most.saturating_sub(count(false)) as f32 / count(true).max(1) as f32;
            for (p, (slot, _)) in prims.iter_mut().zip(&names).filter(|x| cut(x.1.0) && (x.1.0 == "hair") == hair) {
                let n = p.indices.len() / 3;
                glb::simplify(p, ((n as f32 * k) as usize).max(50), *slot != "hair");
            }
        }
    }
    prims.iter_mut().for_each(glb::compact);

    let mut materials = from.materials.clone();
    let mut images = from.images.clone();
    images.iter_mut().flatten().for_each(|t| t.cap(o.texture.max(64)));
    for (m, (slot, label)) in materials.iter_mut().zip(&names) {
        m.name = label.to_string();
        // A colour laid on a picture can be lighter than white, which no file can say: it goes
        // into the picture.
        if m.base != Vec4::ONE
            && let Some(i) = m.base_tex.as_ref().and_then(|t| t.image)
            && let Some(t) = &mut images[i]
        {
            *t = tinted(t, m.base);
            m.base = Vec4::ONE;
        }
        // Engines sort blended triangles badly when there are many over each other: hair and
        // lace are cut out, and only what lies flat on the skin blends.
        if m.alpha == Alpha::Soft {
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
    let mut nodes = vec![Node { children: (1..first).chain(hips).collect(), ..node(name) }];
    nodes.extend(names.iter().enumerate().map(|(i, n)| Node { mesh: Some(i), skin: Some(0), ..node(n.1) }));
    nodes.extend(from.nodes[1..].iter().map(|n| Node { children: n.children.iter().map(|c| c - 1 + first).collect(), ..n.clone() }));
    let skin = Skin { joints: (first..first + joints).collect(), inverse_bind: from.skins[0].inverse_bind.clone() };

    let list = clips.list();
    let hip = human.joint("mixamorig:Hips").expect("the body has hips");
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
            for t in &times {
                for (j, trs) in clips.pose(human, i, *t)[1..].iter().enumerate() {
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
    Model { nodes, roots: vec![0], meshes: meshes.collect(), skins: vec![skin], materials, images, animations, facts: Default::default() }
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
    let stem = to.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty()).ok_or("it needs a file name")?;
    let m = model(human, &stem, clips, o);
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
        let full = write(&doc, &mut human, &clips, &to, &Options { triangles: None, texture: 512, clips: vec![walk] }).unwrap();
        assert!(ours(&to) && !ours(&dir.join("none.glb")));
        assert_eq!(full.meshes.iter().map(|m| m.1).sum::<usize>(), human.triangles());

        let m = wundur_render::gltf::load(&to).unwrap();
        assert_eq!(m.facts.joints, human.joint_names().count());
        assert!(m.node("mixamorig:Hips").is_some() && m.node("Hair").is_some() && m.node("Top").is_some());
        assert!(m.materials.iter().all(|m| m.base.max_element() <= 1.0));
        assert!(m.images.iter().flatten().all(|t| t.levels[0].0 <= 512));
        // Each bone is where it is in the live one, half way through a step.
        let (there, here) = (wundur_render::pose::world_at(&m, 0, 0.5), human.pose(Some((&clips, walk, 0.5))));
        let ends = wundur_render::pose::pose(&m, Some((0, 0.5)));
        assert!((ends.radius() - here.radius()).abs() < 0.02, "{} {}", ends.radius(), here.radius());
        assert!((ends.center() - here.center()).length() < 0.02);
        assert_eq!(there.len(), m.nodes.len());

        let few = write(&doc, &mut human, &clips, &to, &Options { triangles: Some(12_000), texture: 512, clips: vec![] }).unwrap();
        let of = |e: &Exported, n: &str| e.meshes.iter().find(|m| m.0 == n).unwrap().1;
        assert!(few.meshes.iter().map(|m| m.1).sum::<usize>() <= 12_200, "{:?}", few.meshes);
        assert!(of(&few, "Eyes") == of(&full, "Eyes") && of(&few, "Hair") > 200);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
