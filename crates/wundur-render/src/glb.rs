//! A [`Model`] written as a GLB: its nodes, meshes, skins, materials, textures and animations.
//! [`simplify`] brings a mesh down to fewer triangles.

use glam::{Vec3, Vec4};
use serde_json::{Value, json};

use crate::gltf::{Alpha, Interp, Model, Path3, Prim, Shape, TexRef, Texture};

/// How strongly a material mirrors, beside how roughly.
const SPECULAR: &str = "KHR_materials_specular";

#[derive(Default)]
struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Bin {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        let mut v = json!({ "buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len() });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.data.extend_from_slice(bytes);
        self.views.push(v);
        self.views.len() - 1
    }

    /// `n` numbers an item; with `bounds`, the least and most of each.
    fn floats(&mut self, all: &[f32], n: usize, kind: &str, target: Option<u32>, bounds: bool) -> usize {
        let view = self.view(&all.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>(), target);
        let mut a = json!({ "bufferView": view, "componentType": 5126, "count": all.len() / n, "type": kind });
        if bounds {
            let of = |pick: fn(f32, f32) -> f32, from: f32| (0..n).map(|k| all.iter().skip(k).step_by(n).copied().fold(from, pick)).collect::<Vec<f32>>();
            (a["min"], a["max"]) = (json!(of(f32::min, f32::MAX)), json!(of(f32::max, f32::MIN)));
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn shorts(&mut self, all: &[u16], n: usize, kind: &str, target: u32) -> usize {
        let view = self.view(&all.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>(), Some(target));
        self.accessors.push(json!({ "bufferView": view, "componentType": 5123, "count": all.len() / n, "type": kind }));
        self.accessors.len() - 1
    }

    /// Three numbers for each of `all`'s corners, of which only those `on` differ from none
    /// ("sparse"): `at` is where their indices are, two or four bytes each.
    fn few(&mut self, all: &[Vec3], on: &[usize], at: usize, bounds: bool) -> usize {
        let bytes: Vec<u8> = on.iter().flat_map(|i| all[*i].to_array()).flat_map(f32::to_le_bytes).collect();
        let values = self.view(&bytes, None);
        let kind = if wide(all.len()) == 2 { 5123 } else { 5125 };
        let mut a = json!({ "componentType": 5126, "count": all.len(), "type": "VEC3", "sparse": { "count": on.len(), "indices": { "bufferView": at, "componentType": kind }, "values": { "bufferView": values } } });
        if bounds {
            // Of all of them, those that stay too.
            let first = if on.len() < all.len() { Vec3::ZERO } else { all[0] };
            let (least, most) = on.iter().fold((first, first), |(l, m), i| (l.min(all[*i]), m.max(all[*i])));
            (a["min"], a["max"]) = (json!(least.to_array()), json!(most.to_array()));
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    /// A mesh's shapes: how each moves its corners and turns the ways they face. A face has many, and
    /// each moves a small part of it: only that is written, where it is shorter. If one of them tells
    /// how corners turn all do, for engines that ask the first alone.
    fn shapes(&mut self, all: &[Shape]) -> Vec<Value> {
        /// What no one sees: how far a corner goes (metres), and how much the way it faces changes.
        const STILL: f32 = 5e-5;
        const FACES: f32 = 0.01;
        let turn = all.iter().any(|s| s.normals.is_some());
        // For all that stay as they are.
        let mut none = None;
        all.iter().map(|s| {
            let n = s.positions.len();
            let moves = |all: &[Vec3], least: f32| all.iter().map(|d| d.length_squared() > least * least).collect::<Vec<bool>>();
            let goes = moves(&s.positions, STILL);
            let turns = s.normals.as_deref().map_or_else(|| vec![false; n], |w| moves(w, FACES));
            let on: Vec<usize> = (0..n).filter(|i| goes[*i] || turns[*i]).collect();
            let lists = usize::from(goes.contains(&true)) + usize::from(turns.contains(&true));
            // (An index, and the three of each.)
            let few = on.len() * (wide(n) + 12 * lists) < n * 12 * lists;
            let at = (few && !on.is_empty()).then(|| self.view(&on.iter().flat_map(|i| (*i as u32).to_le_bytes()[..wide(n)].to_vec()).collect::<Vec<u8>>(), None));
            let mut of = |list: Option<&[Vec3]>, any: &[bool], bounds: bool| match (list.filter(|_| any.contains(&true)), at) {
                (Some(list), Some(at)) => self.few(list, &on, at, bounds),
                (Some(list), None) => self.floats(&list.iter().flat_map(|v| v.to_array()).collect::<Vec<_>>(), 3, "VEC3", Some(34962), bounds),
                (None, _) => *none.get_or_insert_with(|| {
                    // (Nor may there be no index at all.)
                    let first = self.view(&[0; 4][..wide(n)], None);
                    self.few(&vec![Vec3::ZERO; n], &[0], first, true)
                }),
            };
            let mut out = json!({ "POSITION": of(Some(&s.positions), &goes, true) });
            if turn {
                out["NORMAL"] = json!(of(s.normals.as_deref(), &turns, false));
            }
            out
        }).collect()
    }

    fn indices(&mut self, all: &[u32], verts: usize) -> usize {
        if verts < 65_535 {
            return self.shorts(&all.iter().map(|i| *i as u16).collect::<Vec<_>>(), 1, "SCALAR", 34963);
        }
        let view = self.view(&all.iter().flat_map(|i| i.to_le_bytes()).collect::<Vec<u8>>(), Some(34963));
        self.accessors.push(json!({ "bufferView": view, "componentType": 5125, "count": all.len(), "type": "SCALAR" }));
        self.accessors.len() - 1
    }
}

/// How many bytes an index takes among so many.
fn wide(n: usize) -> usize {
    if n < 65_535 { 2 } else { 4 }
}

/// A picture's bytes, and what kind they are.
type File = (Vec<u8>, &'static str);

/// A picture as a file: PNG where anything shows through it, else JPEG.
fn picture(t: &Texture, quality: u8) -> Result<File, String> {
    let (w, h, px) = &t.levels[0];
    let mut out = vec![];
    if px.as_chunks::<4>().0.iter().any(|p| p[3] < 255) {
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        image::ImageEncoder::write_image(enc, px, *w, *h, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
        return Ok((out, "image/png"));
    }
    let rgb: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode(&rgb, *w, *h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    Ok((out, "image/jpeg"))
}

/// `model` as a GLB. `copyright` and `extras` go with it as they are.
pub fn write(model: &Model, copyright: &str, extras: Value) -> Result<Vec<u8>, String> {
    let mut bin = Bin::default();
    let quick = |t: &Option<TexRef>| t.as_ref().and_then(|t| t.image);
    // Normal maps are kept finer: what a colour hides, light shows.
    let normal: Vec<usize> = model.materials.iter().filter_map(|m| quick(&m.normal_tex)).collect();
    let files: Vec<Option<Result<File, String>>> = std::thread::scope(|s| {
        let all: Vec<_> = model.images.iter().enumerate().map(|(i, t)| t.as_ref().map(|t| { let q = if normal.contains(&i) { 95 } else { 91 }; s.spawn(move || picture(t, q)) })).collect();
        all.into_iter().map(|h| h.map(|h| h.join().unwrap())).collect()
    });
    let (mut images, mut samplers, mut textures) = (vec![], Vec::<Value>::new(), Vec::<Value>::new());
    let mut image_at = vec![None; model.images.len()];
    for (i, f) in files.into_iter().enumerate() {
        let Some(f) = f else { continue };
        let (bytes, mime) = f?;
        let view = bin.view(&bytes, None);
        image_at[i] = Some(images.len());
        images.push(json!({ "bufferView": view, "mimeType": mime }));
    }
    let mut texture = |t: &TexRef| -> Option<Value> {
        let source = image_at[t.image?]?;
        let sampler = json!({ "magFilter": if t.nearest { 9728 } else { 9729 }, "minFilter": if t.mipmaps { 9987 } else if t.nearest { 9728 } else { 9729 }, "wrapS": t.wrap[0], "wrapT": t.wrap[1] });
        let of = |all: &mut Vec<Value>, v: Value| all.iter().position(|x| *x == v).unwrap_or_else(|| {
            all.push(v);
            all.len() - 1
        });
        let sampler = of(&mut samplers, sampler);
        Some(json!({ "index": of(&mut textures, json!({ "source": source, "sampler": sampler })), "texCoord": t.tex_coord }))
    };
    let materials: Vec<Value> = model
        .materials
        .iter()
        .map(|m| {
            let mut pbr = json!({ "baseColorFactor": m.base.min(Vec4::ONE).to_array(), "metallicFactor": m.metallic, "roughnessFactor": m.roughness });
            if let Some(t) = m.base_tex.as_ref().and_then(&mut texture) {
                pbr["baseColorTexture"] = t;
            }
            if let Some(t) = m.mr_tex.as_ref().and_then(&mut texture) {
                pbr["metallicRoughnessTexture"] = t;
            }
            let mut out = json!({ "name": m.name, "pbrMetallicRoughness": pbr, "doubleSided": m.double_sided });
            if let Some(mut t) = m.normal_tex.as_ref().and_then(&mut texture) {
                t["scale"] = json!(m.normal_tex.as_ref().unwrap().amount);
                out["normalTexture"] = t;
            }
            if let Some(mut t) = m.occlusion_tex.as_ref().and_then(&mut texture) {
                t["strength"] = json!(m.occlusion_tex.as_ref().unwrap().amount);
                out["occlusionTexture"] = t;
            }
            if m.emissive.max_element() > 0.0 {
                out["emissiveFactor"] = json!(m.emissive.min(Vec3::ONE).to_array());
                if let Some(t) = m.emissive_tex.as_ref().and_then(&mut texture) {
                    out["emissiveTexture"] = t;
                }
            }
            match m.alpha {
                Alpha::Opaque => {}
                Alpha::Mask(c) => (out["alphaMode"], out["alphaCutoff"]) = (json!("MASK"), json!(c)),
                Alpha::Blend | Alpha::Soft(_) => out["alphaMode"] = json!("BLEND"),
            }
            if m.lit.is_hair() {
                // Strands don't mirror as one flat surface does: without this hair is grey where one
                // looks along it. What doesn't know of it leaves it out.
                out["extensions"] = json!({ SPECULAR: { "specularFactor": (0.5 + 1.2 * (1.0 - m.roughness)).min(1.0) } });
            }
            out
        })
        .collect();

    let meshes: Vec<Value> = model
        .meshes
        .iter()
        .enumerate()
        .map(|(i, mesh)| {
            let prims: Vec<Value> = mesh
                .prims
                .iter()
                .map(|p| {
                    let verts = Some(34962);
                    let mut at = json!({ "POSITION": bin.floats(&p.positions.iter().flat_map(|v| v.to_array()).collect::<Vec<_>>(), 3, "VEC3", verts, true) });
                    if let Some(n) = &p.normals {
                        at["NORMAL"] = json!(bin.floats(&n.iter().flat_map(|v| v.to_array()).collect::<Vec<_>>(), 3, "VEC3", verts, false));
                    }
                    if let Some(uv) = &p.uv0 {
                        at["TEXCOORD_0"] = json!(bin.floats(&uv.iter().flat_map(|v| v.to_array()).collect::<Vec<_>>(), 2, "VEC2", verts, false));
                    }
                    for (k, uv) in p.told.iter().enumerate() {
                        at[format!("TEXCOORD_{}", k + 1)] = json!(bin.floats(&uv.iter().flat_map(|v| v.to_array()).collect::<Vec<_>>(), 2, "VEC2", verts, false));
                    }
                    if let Some(c) = &p.colors {
                        at["COLOR_0"] = json!(bin.floats(&c.iter().flat_map(|v| v.to_array()).collect::<Vec<_>>(), 4, "VEC4", verts, false));
                    }
                    if let (Some(j), Some(w)) = (&p.joints, &p.weights) {
                        // A joint that holds nothing is written as the first.
                        let used: Vec<u16> = j.iter().zip(w).flat_map(|(j, w)| [0, 1, 2, 3].map(|k| if w[k] > 0.0 { j[k] } else { 0 })).collect();
                        at["JOINTS_0"] = json!(bin.shorts(&used, 4, "VEC4", 34962));
                        at["WEIGHTS_0"] = json!(bin.floats(&w.iter().flat_map(|w| (*w / w.element_sum().max(1e-6)).to_array()).collect::<Vec<_>>(), 4, "VEC4", verts, false));
                    }
                    let mut out = json!({ "attributes": at, "indices": bin.indices(&p.indices, p.positions.len()) });
                    if let Some(m) = p.material {
                        out["material"] = json!(m);
                    }
                    let targets = bin.shapes(&p.shapes);
                    if !targets.is_empty() {
                        out["targets"] = json!(targets);
                    }
                    out
                })
                .collect();
            let name = model.nodes.iter().find(|n| n.mesh == Some(i)).map_or("Mesh", |n| n.name.as_str());
            let mut out = json!({ "name": name, "primitives": prims });
            // Its other shapes' names go beside it, where engines look for them; at rest it has none.
            if let Some(p) = mesh.prims.first().filter(|p| !p.shapes.is_empty()) {
                out["extras"] = json!({ "targetNames": p.shapes.iter().map(|s| s.name.as_str()).collect::<Vec<_>>() });
                out["weights"] = json!(vec![0.0; p.shapes.len()]);
            }
            out
        })
        .collect();
    let skins: Vec<Value> = model
        .skins
        .iter()
        .map(|s| {
            let bind = bin.floats(&s.inverse_bind.iter().flat_map(|m| m.to_cols_array()).collect::<Vec<_>>(), 16, "MAT4", None, false);
            json!({ "joints": s.joints, "inverseBindMatrices": bind, "skeleton": s.joints.first() })
        })
        .collect();
    let nodes: Vec<Value> = model
        .nodes
        .iter()
        .map(|n| {
            let mut out = json!({ "name": n.name });
            match n.matrix {
                Some(m) => out["matrix"] = json!(m.to_cols_array()),
                None => {
                    out["translation"] = json!(n.translation.to_array());
                    out["rotation"] = json!(n.rotation.to_array());
                    out["scale"] = json!(n.scale.to_array());
                }
            }
            if !n.children.is_empty() {
                out["children"] = json!(n.children);
            }
            if let Some(m) = n.mesh {
                out["mesh"] = json!(m);
            }
            if let Some(s) = n.skin {
                out["skin"] = json!(s);
            }
            out
        })
        .collect();
    let animations: Vec<Value> = model
        .animations
        .iter()
        .map(|a| {
            // Channels mostly share their times.
            let mut times: Vec<(&[f32], usize)> = vec![];
            let (mut samplers, mut channels) = (vec![], vec![]);
            for c in &a.channels {
                let input = times.iter().find(|t| t.0 == c.times).map(|t| t.1).unwrap_or_else(|| {
                    let i = bin.floats(&c.times, 1, "SCALAR", None, true);
                    times.push((&c.times, i));
                    i
                });
                let (n, kind, path) = match c.path {
                    Path3::Rotation => (4, "VEC4", "rotation"),
                    Path3::Translation => (3, "VEC3", "translation"),
                    Path3::Scale => (3, "VEC3", "scale"),
                };
                let interpolation = match c.interp {
                    Interp::Linear => "LINEAR",
                    Interp::Step => "STEP",
                    Interp::Cubic => "CUBICSPLINE",
                };
                channels.push(json!({ "sampler": samplers.len(), "target": { "node": c.node, "path": path } }));
                samplers.push(json!({ "input": input, "output": bin.floats(&c.values, n, kind, None, false), "interpolation": interpolation }));
            }
            json!({ "name": a.name, "samplers": samplers, "channels": channels })
        })
        .collect();

    bin.data.resize(bin.data.len().next_multiple_of(4), 0);
    let mut doc = json!({
        "asset": { "version": "2.0", "generator": format!("Wundur Studio {}", env!("CARGO_PKG_VERSION")), "extras": extras },
        "scene": 0,
        "scenes": [{ "nodes": model.roots }],
        "nodes": nodes,
        "meshes": meshes,
        "accessors": bin.accessors,
        "bufferViews": bin.views,
        "buffers": [{ "byteLength": bin.data.len() }],
    });
    if !copyright.is_empty() {
        doc["asset"]["copyright"] = json!(copyright);
    }
    // glTF has no empty lists.
    for (key, all) in [("materials", materials), ("images", images), ("samplers", samplers), ("textures", textures), ("skins", skins), ("animations", animations)] {
        if !all.is_empty() {
            doc[key] = json!(all);
        }
    }
    if model.materials.iter().any(|m| m.lit.is_hair()) {
        doc["extensionsUsed"] = json!([SPECULAR]);
    }
    let mut text = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let long = 12 + 8 + text.len() + 8 + bin.data.len();
    let mut out = Vec::with_capacity(long);
    let short = |x: usize| u32::try_from(x).map(u32::to_le_bytes).map_err(|_| "it is too large for a GLB".to_string());
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(short(long)?);
    out.extend(short(text.len())?);
    out.extend(b"JSON");
    out.extend(text);
    out.extend(short(bin.data.len())?);
    out.extend(b"BIN\0");
    out.extend(bin.data);
    Ok(out)
}

/// How many of its triangles [`simplify`] leaves as they are when these places are held.
pub fn held(p: &Prim, held: &[bool]) -> usize {
    p.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| held[*i as usize])).count()
}

/// Bring `p` down to about `triangles`, keeping its outline, its creases and where its picture
/// lies. Small loose pieces go too, with `prune`. It may stop short when nothing more can go. The places that are `held` stay (none, if it is empty): how
/// much may go is told from how it rests, and a lid that is right when open may then not close.
pub fn simplify(p: &mut Prim, triangles: usize, prune: bool, held: &[bool]) {
    if p.indices.len() / 3 <= triangles {
        return;
    }
    let pos: Vec<[f32; 3]> = p.positions.iter().map(|v| v.to_array()).collect();
    let n = pos.len();
    let mut about: Vec<f32> = Vec::with_capacity(n * 5);
    for i in 0..n {
        about.extend(p.normals.as_ref().map_or([0.0; 3], |v| v[i].to_array()));
        about.extend(p.uv0.as_ref().map_or([0.0; 2], |v| v[i].to_array()));
    }
    let bytes: Vec<u8> = pos.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
    let Ok(verts) = meshopt::VertexDataAdapter::new(&bytes, 12, 0) else { return };
    let held = if held.is_empty() { vec![false; n] } else { held.to_vec() };
    let left = |o| meshopt::simplify_with_attributes_and_locks(&p.indices, &verts, &about, &[0.5, 0.5, 0.5, 1.0, 1.0], 20, &held, triangles * 3, 1.0, o, None);
    // Where it can't come down that far a prune takes all of it at last: then it stops short too.
    let pruned = prune.then(|| left(meshopt::SimplifyOptions::Prune)).filter(|l| l.len() / 3 * 2 >= triangles);
    p.indices = pruned.unwrap_or_else(|| left(meshopt::SimplifyOptions::None));
}

/// Drop the vertices no triangle uses.
pub fn compact(p: &mut Prim) {
    let mut to = vec![u32::MAX; p.positions.len()];
    let mut keep = vec![];
    for i in &mut p.indices {
        let t = &mut to[*i as usize];
        if *t == u32::MAX {
            *t = keep.len() as u32;
            keep.push(*i as usize);
        }
        *i = *t;
    }
    fn pick<T: Copy>(v: &mut Vec<T>, keep: &[usize]) {
        *v = keep.iter().map(|i| v[*i]).collect();
    }
    pick(&mut p.positions, &keep);
    p.normals.iter_mut().for_each(|v| pick(v, &keep));
    p.uv0.iter_mut().for_each(|v| pick(v, &keep));
    p.uv1.iter_mut().for_each(|v| pick(v, &keep));
    p.told.iter_mut().for_each(|v| pick(v, &keep));
    p.colors.iter_mut().for_each(|v| pick(v, &keep));
    p.joints.iter_mut().for_each(|v| pick(v, &keep));
    p.weights.iter_mut().for_each(|v| pick(v, &keep));
    for s in &mut p.shapes {
        pick(&mut s.positions, &keep);
        s.normals.iter_mut().for_each(|v| pick(v, &keep));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gltf::{Mesh, Node, Shape};
    use glam::Quat;

    /// A strip of `n` corners that has these shapes.
    fn strip(n: usize, shapes: Vec<Shape>) -> Model {
        let prim = Prim {
            positions: (0..n).map(|i| Vec3::new(i as f32 * 0.01, (i % 2) as f32 * 0.01, 0.0)).collect(),
            normals: Some(vec![Vec3::Z; n]),
            uv0: None,
            uv1: None,
            told: vec![],
            colors: None,
            joints: None,
            weights: None,
            shapes,
            indices: (0..n as u32 - 2).flat_map(|i| [i, i + 1, i + 2]).collect(),
            material: None,
        };
        let node = Node { name: "Strip".into(), children: vec![], translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE, matrix: None, mesh: Some(0), skin: None, point: false };
        Model { nodes: vec![node], roots: vec![0], meshes: vec![Mesh { prims: vec![prim] }], skins: vec![], materials: vec![], images: vec![], animations: vec![], facts: Default::default() }
    }

    /// Shapes come back as they were, but for what no one sees, and take the room of what they move.
    #[test]
    fn a_shape_takes_the_room_of_what_it_moves() {
        let n = 400;
        let of = |name: &str, on: std::ops::Range<usize>, turns: bool| {
            let at = |k: f32| (0..n).map(|i| if on.contains(&i) { Vec3::new(0.0, k, -k) } else { Vec3::X * 2e-5 }).collect::<Vec<_>>();
            Shape { name: name.into(), positions: at(0.004), normals: turns.then(|| at(0.2)) }
        };
        let write = |shapes: &[Shape]| write(&strip(n, shapes.to_vec()), "", json!({})).unwrap();
        let shapes = [of("Few", 20..60, true), of("All", 0..n, true), of("Still", 0..0, false), of("Bare", 390..n, false)];
        let bytes = write(&shapes);
        let to = std::env::temp_dir().join(format!("wundur-shapes-{}.glb", std::process::id()));
        std::fs::write(&to, &bytes).unwrap();
        let m = crate::gltf::load(&to).unwrap();
        let _ = std::fs::remove_file(&to);
        let back = &m.meshes[0].prims[0].shapes;
        assert_eq!(back.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Few", "All", "Still", "Bare"]);
        for (was, is) in shapes.iter().zip(back) {
            let same = |a: &[Vec3], b: &[Vec3], by: f32| a.iter().zip(b).all(|(a, b)| a.distance(*b) <= by);
            assert!(same(&was.positions, &is.positions, 5e-5), "{}", was.name);
            // (All of them tell, once one does.)
            let still = vec![Vec3::ZERO; n];
            assert!(same(was.normals.as_ref().unwrap_or(&still), is.normals.as_ref().unwrap(), 0.01), "{}", was.name);
        }
        let long = |shapes: &[Shape]| write(shapes).len() - write(&[]).len();
        // (Forty corners' index, place and way, and what the file says about it.)
        assert!(long(&shapes[..1]) < 40 * 26 + 700, "{}", long(&shapes[..1]));
        assert!(long(&shapes[1..2]) >= n * 24);
        // One that does nothing here, but is among another mesh's, is only named.
        let still = |k: usize| long(&vec![shapes[2].clone(); k]);
        assert!(still(9) - still(8) < 60, "{}", still(9) - still(8));
    }
}
