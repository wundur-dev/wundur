//! Writing a baked model as GLB: one node per part (at its pivot, under its parent), its
//! solid and see-through surfaces as two primitives, points as empty nodes, and the atlas
//! with nearest filtering so each voxel stays a crisp square.

use serde_json::{Value, json};

use crate::model::Model;
use crate::sheets::{Baked, Mode, Prim, Seams, bake, to_metres};

/// What an export wrote, for the agent.
#[derive(Debug)]
pub struct Exported {
    pub bytes: Vec<u8>,
    pub triangles: usize,
    pub quads: usize,
    /// Triangles added to close seams (see [`Seams`]).
    pub seam_triangles: usize,
    pub atlas: (u32, u32),
    pub notes: Vec<String>,
}

#[derive(Default)]
struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Bin {
    fn align(&mut self) {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
    }

    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.align();
        let mut v = json!({ "buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len() });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.data.extend_from_slice(bytes);
        self.views.push(v);
        self.views.len() - 1
    }

    fn floats<const N: usize>(&mut self, items: &[[f32; N]], kind: &str, bounds: bool) -> usize {
        let bytes: Vec<u8> = items.iter().flat_map(|v| v.iter().flat_map(|f| f.to_le_bytes())).collect();
        let view = self.view(&bytes, Some(34962));
        let mut a = json!({ "bufferView": view, "componentType": 5126, "count": items.len(), "type": kind });
        if bounds && !items.is_empty() {
            let mut lo = [f32::MAX; N];
            let mut hi = [f32::MIN; N];
            for v in items {
                for i in 0..N {
                    lo[i] = lo[i].min(v[i]);
                    hi[i] = hi[i].max(v[i]);
                }
            }
            a["min"] = json!(lo.to_vec());
            a["max"] = json!(hi.to_vec());
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn indices(&mut self, idx: &[u32]) -> usize {
        let bytes: Vec<u8> = idx.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(34963));
        self.accessors.push(json!({ "bufferView": view, "componentType": 5125, "count": idx.len(), "type": "SCALAR" }));
        self.accessors.len() - 1
    }
}

fn png(img: &image::RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img.clone()).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).expect("PNG encoding into memory");
    out
}

/// Bake and write `m` as GLB bytes.
pub fn export(m: &Model, mode: Mode, texel: u32, seams: Seams) -> Result<Exported, String> {
    if m.is_empty() {
        return Err("the model has no voxels yet".into());
    }
    let baked = bake(m, mode, texel, seams)?;
    write(m, &baked, mode)
}

fn write(m: &Model, baked: &Baked, mode: Mode) -> Result<Exported, String> {
    let mut bin = Bin::default();
    let mut notes = Vec::new();

    // Textures: base colour, then glow and roughness when there are any. One sampler:
    // nearest, clamped.
    let mut images = Vec::new();
    let mut textures = Vec::new();
    let mut add_tex = |bin: &mut Bin, img: &image::RgbaImage| {
        let view = bin.view(&png(img), None);
        images.push(json!({ "bufferView": view, "mimeType": "image/png" }));
        textures.push(json!({ "source": images.len() - 1, "sampler": 0 }));
        textures.len() - 1
    };
    let base_tex = add_tex(&mut bin, &baked.base);
    let glow_tex = baked.emissive.as_ref().map(|e| add_tex(&mut bin, e));
    let rough_tex = baked.roughness.as_ref().map(|r| add_tex(&mut bin, r));

    let material = |glass: bool| {
        let mut pbr = json!({ "baseColorTexture": { "index": base_tex }, "metallicFactor": 0.0, "roughnessFactor": if rough_tex.is_some() { 1.0 } else { baked.roughness_all } });
        if let Some(r) = rough_tex {
            pbr["metallicRoughnessTexture"] = json!({ "index": r });
        }
        let mut mat = json!({ "name": if glass { "voxels_glass" } else { "voxels" }, "pbrMetallicRoughness": pbr });
        if let Some(g) = glow_tex {
            mat["emissiveTexture"] = json!({ "index": g });
            mat["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
        }
        if glass {
            mat["alphaMode"] = json!("BLEND");
            mat["doubleSided"] = json!(true);
        }
        mat
    };
    // The see-through material only when something is see-through.
    let any_glass = baked.parts.iter().any(|p| !p.glass.indices.is_empty());
    let materials = if any_glass { vec![material(false), material(true)] } else { vec![material(false)] };

    let mut meshes = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut triangles = 0;
    let mut prim_json = |bin: &mut Bin, p: &Prim, mat: usize| -> Option<Value> {
        if p.indices.is_empty() {
            return None;
        }
        triangles += p.indices.len() / 3;
        let pos = bin.floats(&p.positions, "VEC3", true);
        let nor = bin.floats(&p.normals, "VEC3", false);
        let uv = bin.floats(&p.uvs, "VEC2", false);
        let idx = bin.indices(&p.indices);
        Some(json!({ "attributes": { "POSITION": pos, "NORMAL": nor, "TEXCOORD_0": uv }, "indices": idx, "material": mat, "mode": 4 }))
    };

    // Part nodes first (index = part index), so parents and points can refer to them.
    for (i, part) in m.parts.iter().enumerate() {
        let pm = &baked.parts[i];
        let prims: Vec<Value> = [prim_json(&mut bin, &pm.solid, 0), prim_json(&mut bin, &pm.glass, 1)].into_iter().flatten().collect();
        let parent_pivot = part.parent.map(|p| m.parts[p].pivot).unwrap_or(m.floor_centre());
        let mut node = json!({ "name": part.name, "translation": to_metres(m, part.pivot, parent_pivot) });
        if !prims.is_empty() {
            meshes.push(json!({ "name": part.name, "primitives": prims }));
            node["mesh"] = json!(meshes.len() - 1);
        }
        nodes.push(node);
    }
    let mut roots: Vec<usize> = Vec::new();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); m.parts.len()];
    for (i, part) in m.parts.iter().enumerate() {
        match part.parent {
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
    }
    for (name, pt) in &m.points {
        let (pivot, parent) = match pt.part {
            Some(p) => (m.parts[p].pivot, Some(p)),
            None => (m.floor_centre(), None),
        };
        nodes.push(json!({ "name": name, "translation": to_metres(m, pt.at, pivot), "extras": { "point": true } }));
        let i = nodes.len() - 1;
        match parent {
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
    }
    for (i, c) in children.into_iter().enumerate() {
        if !c.is_empty() {
            nodes[i]["children"] = json!(c);
        }
    }
    if baked.emissive.is_some() {
        notes.push("Glowing colours export as an emissive texture at strength 1 at most; set a higher glow in the engine if needed.".into());
    }
    if mode == Mode::Sheets {
        notes.push("The texture asks for nearest filtering; an engine that filters it smoothly (or makes mipmaps) blurs the voxels: set the texture to point/nearest there.".into());
    }

    bin.align();
    let gltf = json!({
        "asset": { "version": "2.0", "generator": format!("Wundur voxel maker {}", env!("CARGO_PKG_VERSION")) },
        "scene": 0,
        "scenes": [{ "name": m.name, "nodes": roots }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "textures": textures,
        "images": images,
        "samplers": [{ "magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071 }],
        "accessors": bin.accessors,
        "bufferViews": bin.views,
        "buffers": [{ "byteLength": bin.data.len() }],
    });
    let mut json_bytes = serde_json::to_vec(&gltf).map_err(|e| e.to_string())?;
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let total = 12 + 8 + json_bytes.len() + 8 + bin.data.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin.data);
    Ok(Exported { bytes: out, triangles, quads: baked.quads, seam_triangles: baked.seam_triangles, atlas: (baked.base.width(), baked.base.height()), notes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::apply;
    use serde_json::json;

    #[test]
    fn the_renderer_reads_what_is_written() {
        let mut m = Model::new("lamp", 0.0625, [16, 24, 16]).unwrap();
        apply(
            &mut m,
            &[
                json!({ "op": "add", "shape": "cylinder", "base": [8, 0, 8], "height": 2, "radius": 6, "color": "#444444" }),
                json!({ "op": "add", "shape": "box", "from": [7, 2, 7], "to": [8, 15, 8], "color": "#888888" }),
                json!({ "op": "part", "name": "shade", "pivot": [8, 16, 8] }),
                json!({ "op": "add", "shape": "cone", "base": [8, 16, 8], "height": 7, "radius": 7, "radius_top": 3, "color": "#ffd27a", "hollow": 1, "part": "shade" }),
                json!({ "op": "point", "name": "bulb", "at": [8, 18, 8], "part": "shade" }),
            ],
        )
        .unwrap();
        m.palette[2].kind = crate::model::Kind::Emissive { strength: 1.0 };
        let out = export(&m, Mode::Sheets, 1, Seams::Closed).unwrap();
        let dir = std::env::temp_dir().join(format!("wundur-voxel-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lamp.glb");
        std::fs::write(&path, &out.bytes).unwrap();
        let model = wundur_render::gltf::load(&path).unwrap();
        let tris: usize = model.meshes.iter().flat_map(|m| &m.prims).map(|p| p.indices.len() / 3).sum();
        assert_eq!(tris, out.triangles);
        assert_eq!(model.meshes.len(), 2, "body and shade");
        assert!(model.nodes.iter().any(|n| n.name == "bulb"));
        assert!(model.materials[0].emissive_tex.is_some());
        assert_eq!(model.materials.len(), 1, "no glass material without glass");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
