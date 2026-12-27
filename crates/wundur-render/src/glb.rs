//! A [`Model`] written as a GLB: its nodes, meshes, skins, materials, textures and animations.
//! [`simplify`] brings a mesh down to fewer triangles.

use glam::{Vec3, Vec4};
use serde_json::{Value, json};

use crate::gltf::{Alpha, Interp, Model, Path3, Prim, TexRef, Texture};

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

    fn indices(&mut self, all: &[u32], verts: usize) -> usize {
        if verts < 65_535 {
            return self.shorts(&all.iter().map(|i| *i as u16).collect::<Vec<_>>(), 1, "SCALAR", 34963);
        }
        let view = self.view(&all.iter().flat_map(|i| i.to_le_bytes()).collect::<Vec<u8>>(), Some(34963));
        self.accessors.push(json!({ "bufferView": view, "componentType": 5125, "count": all.len(), "type": "SCALAR" }));
        self.accessors.len() - 1
    }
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
                    let targets: Vec<Value> = p.shapes.iter().map(|s| {
                        let mut of = |all: &[Vec3], bounds| bin.floats(&all.iter().flat_map(|v| v.to_array()).collect::<Vec<_>>(), 3, "VEC3", verts, bounds);
                        let mut t = json!({ "POSITION": of(&s.positions, true) });
                        if let Some(n) = &s.normals {
                            t["NORMAL"] = json!(of(n, false));
                        }
                        t
                    }).collect();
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
/// lies. Small loose pieces go too, with `prune`; without it, it may stop short when nothing
/// more can go. The places that are `held` stay (none, if it is empty): how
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
    p.indices = meshopt::simplify_with_attributes_and_locks(&p.indices, &verts, &about, &[0.5, 0.5, 0.5, 1.0, 1.0], 20, &held, triangles * 3, 1.0, if prune { meshopt::SimplifyOptions::Prune } else { meshopt::SimplifyOptions::None }, None);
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
