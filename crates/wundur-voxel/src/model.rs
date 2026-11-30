//! A voxel model: a box of voxels of one size, coloured from a palette, split into parts
//! (each with a pivot and a parent) and carrying named points. Saved as `<name>.vox.json`.
//!
//! Coordinates are whole voxels: x right, y up, z towards the front (glTF's +Z), from the
//! box's lowest corner. Voxel `(x, y, z)` fills `[x, x+1) × [y, y+1) × [z, z+1)`.

use std::collections::BTreeMap;

use base64::Engine as _;
use serde_json::{Value, json};

/// The format name in a file, so another JSON isn't mistaken for a model.
pub const FORMAT: &str = "wundur-voxel";
pub const VERSION: u64 = 1;
/// Largest side of the box, in voxels.
pub const MAX_SIDE: u32 = 256;
/// Most voxels in the box (each part holds one byte per voxel).
pub const MAX_VOXELS: u64 = 256 * 256 * 256;
pub const MAX_PARTS: usize = 32;
/// Palette entries (index 0 is empty, so 255 colours).
pub const MAX_COLOURS: usize = 255;
pub const MAX_POINTS: usize = 64;

/// How a palette entry's surface behaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Solid,
    /// Glows with its own colour; `strength` scales the glow (0 to 1 in the export).
    Emissive { strength: f32 },
    /// See-through: the colour's alpha says how much.
    Glass,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    /// RGBA, 0 to 255.
    pub color: [u8; 4],
    pub kind: Kind,
    /// 0 (shiny) to 1 (matte).
    pub roughness: f32,
}

impl Material {
    pub fn is_glass(&self) -> bool {
        matches!(self.kind, Kind::Glass)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    /// Index of the parent part (always an earlier one).
    pub parent: Option<usize>,
    /// Where it turns about, in voxels (fractions allowed).
    pub pivot: [f32; 3],
    /// One palette index per voxel of the model's box (0 is empty), x fastest, then z, then y.
    pub voxels: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub at: [f32; 3],
    /// The part it moves with (index), or the root.
    pub part: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub name: String,
    /// Metres per voxel.
    pub voxel_size: f32,
    pub size: [u32; 3],
    /// Entry `i` is palette index `i + 1`.
    pub palette: Vec<Material>,
    pub parts: Vec<Part>,
    pub points: BTreeMap<String, Point>,
    /// What builds it, when a script does: `{ "script": path, "params": {...} }`. The file
    /// keeps it so the model can be rebuilt (with other params) from its script.
    pub source: Option<Value>,
}

/// A colour as `#rgb`, `#rrggbb` or `#rrggbbaa`.
pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let h = s.trim().strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        3 => {
            let n = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|v| v * 17);
            Some([n(0)?, n(1)?, n(2)?, 255])
        }
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

pub fn color_hex(c: [u8; 4]) -> String {
    if c[3] == 255 { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) } else { format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]) }
}

/// A name for parts, points and colours: 1 to 48 of `a-z 0-9 _ -`.
pub fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 48 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

impl Model {
    /// An empty model with one part, `body`, pivoting at the middle of the box's floor.
    pub fn new(name: &str, voxel_size: f32, size: [u32; 3]) -> Result<Model, String> {
        if !(voxel_size.is_finite() && (0.001..=10.0).contains(&voxel_size)) {
            return Err("voxel_size must be between 0.001 and 10 metres".into());
        }
        if size.iter().any(|&s| s == 0 || s > MAX_SIDE) {
            return Err(format!("each side of the box must be 1 to {MAX_SIDE} voxels"));
        }
        if size.iter().map(|&s| s as u64).product::<u64>() > MAX_VOXELS {
            return Err(format!("the box holds at most {MAX_VOXELS} voxels"));
        }
        let mut m = Model { name: name.to_string(), voxel_size, size, palette: Vec::new(), parts: Vec::new(), points: BTreeMap::new(), source: None };
        m.parts.push(Part { name: "body".into(), parent: None, pivot: m.floor_centre(), voxels: vec![0; m.len()] });
        Ok(m)
    }

    pub fn floor_centre(&self) -> [f32; 3] {
        [self.size[0] as f32 / 2.0, 0.0, self.size[2] as f32 / 2.0]
    }

    /// Voxels in the box.
    pub fn len(&self) -> usize {
        self.size.iter().map(|&s| s as usize).product()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.iter().all(|p| p.voxels.iter().all(|&v| v == 0))
    }

    pub fn inside(&self, x: i32, y: i32, z: i32) -> bool {
        x >= 0 && y >= 0 && z >= 0 && (x as u32) < self.size[0] && (y as u32) < self.size[1] && (z as u32) < self.size[2]
    }

    pub fn index(&self, x: i32, y: i32, z: i32) -> usize {
        ((y as usize * self.size[2] as usize) + z as usize) * self.size[0] as usize + x as usize
    }

    /// The palette index at a voxel of a part (0 outside the box).
    pub fn get(&self, part: usize, x: i32, y: i32, z: i32) -> u8 {
        if self.inside(x, y, z) { self.parts[part].voxels[self.index(x, y, z)] } else { 0 }
    }

    pub fn part_index(&self, name: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.name == name)
    }

    /// The palette index of a colour: by name, by number (`3`), or a hex colour (added to
    /// the palette when it isn't there yet).
    pub fn colour(&mut self, given: &Value) -> Result<u8, String> {
        if let Some(n) = given.as_u64() {
            return if n >= 1 && (n as usize) <= self.palette.len() { Ok(n as u8) } else { Err(format!("there is no colour {n} (the palette has {})", self.palette.len())) };
        }
        let s = given.as_str().map(str::trim).unwrap_or_default();
        if let Some(i) = self.palette.iter().position(|m| m.name == s) {
            return Ok(i as u8 + 1);
        }
        if let Some(c) = parse_color(s) {
            if let Some(i) = self.palette.iter().position(|m| m.color == c && m.kind == if c[3] < 255 { Kind::Glass } else { Kind::Solid }) {
                return Ok(i as u8 + 1);
            }
            let name = color_hex(c).trim_start_matches('#').to_string();
            return self.add_colour(Material { name, color: c, kind: if c[3] < 255 { Kind::Glass } else { Kind::Solid }, roughness: 0.8 });
        }
        let names: Vec<&str> = self.palette.iter().map(|m| m.name.as_str()).collect();
        Err(if s.is_empty() {
            "a colour is needed: a palette name, its number, or a hex colour like #8a5a2b".into()
        } else {
            format!("no colour \"{s}\" in the palette ({}); use a palette name or a hex colour", if names.is_empty() { "empty".to_string() } else { names.join(", ") })
        })
    }

    pub fn add_colour(&mut self, m: Material) -> Result<u8, String> {
        if self.palette.len() >= MAX_COLOURS {
            return Err(format!("the palette is full ({MAX_COLOURS} colours)"));
        }
        self.palette.push(m);
        Ok(self.palette.len() as u8)
    }

    pub fn material(&self, index: u8) -> Option<&Material> {
        index.checked_sub(1).and_then(|i| self.palette.get(i as usize))
    }

    /// Filled voxels per part.
    pub fn counts(&self) -> Vec<usize> {
        self.parts.iter().map(|p| p.voxels.iter().filter(|&&v| v != 0).count()).collect()
    }

    /// The smallest box holding a part's voxels, inclusive corners.
    pub fn bounds(&self, part: usize) -> Option<([i32; 3], [i32; 3])> {
        let (sx, sz) = (self.size[0] as usize, self.size[2] as usize);
        let mut out: Option<([i32; 3], [i32; 3])> = None;
        for (i, &v) in self.parts[part].voxels.iter().enumerate() {
            if v == 0 {
                continue;
            }
            let p = [(i % sx) as i32, (i / (sx * sz)) as i32, ((i / sx) % sz) as i32];
            out = Some(match out {
                None => (p, p),
                Some((lo, hi)) => ([lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])], [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])]),
            });
        }
        out
    }

    /// Change the box's size, keeping voxels where they are from the lowest corner (`shift`
    /// moves everything by whole voxels first). Voxels that end up outside are dropped.
    pub fn resize(&mut self, size: [u32; 3], shift: [i32; 3]) -> Result<usize, String> {
        let mut next = Model::new(&self.name, self.voxel_size, size)?;
        next.parts.clear();
        let mut lost = 0;
        for p in &self.parts {
            let mut vox = vec![0u8; next.len()];
            for y in 0..self.size[1] as i32 {
                for z in 0..self.size[2] as i32 {
                    for x in 0..self.size[0] as i32 {
                        let v = p.voxels[self.index(x, y, z)];
                        if v == 0 {
                            continue;
                        }
                        let (nx, ny, nz) = (x + shift[0], y + shift[1], z + shift[2]);
                        if next.inside(nx, ny, nz) {
                            vox[next.index(nx, ny, nz)] = v;
                        } else {
                            lost += 1;
                        }
                    }
                }
            }
            let pivot = [p.pivot[0] + shift[0] as f32, p.pivot[1] + shift[1] as f32, p.pivot[2] + shift[2] as f32];
            next.parts.push(Part { name: p.name.clone(), parent: p.parent, pivot, voxels: vox });
        }
        for pt in self.points.values_mut() {
            for (a, s) in pt.at.iter_mut().zip(shift) {
                *a += s as f32;
            }
        }
        self.size = size;
        self.parts = next.parts;
        Ok(lost)
    }

    // ---- The file ----

    pub fn to_json(&self) -> Value {
        let palette: Vec<Value> = self
            .palette
            .iter()
            .map(|m| {
                let mut e = json!({ "name": m.name, "color": color_hex(m.color), "roughness": round3(m.roughness) });
                match m.kind {
                    Kind::Solid => e["kind"] = json!("solid"),
                    Kind::Glass => e["kind"] = json!("glass"),
                    Kind::Emissive { strength } => {
                        e["kind"] = json!("emissive");
                        e["strength"] = json!(round3(strength));
                    }
                }
                e
            })
            .collect();
        let parts: Vec<Value> = self
            .parts
            .iter()
            .map(|p| {
                json!({
                    "name": p.name,
                    "parent": p.parent.map(|i| self.parts[i].name.clone()),
                    "pivot": p.pivot.map(round3),
                    "voxels": base64::engine::general_purpose::STANDARD.encode(rle_encode(&p.voxels)),
                })
            })
            .collect();
        let points: serde_json::Map<String, Value> = self
            .points
            .iter()
            .map(|(k, p)| (k.clone(), json!({ "at": p.at.map(round3), "part": p.part.map(|i| self.parts[i].name.clone()) })))
            .collect();
        let mut v = json!({
            "format": FORMAT,
            "version": VERSION,
            "name": self.name,
            "voxel_size": self.voxel_size,
            "size": self.size,
            "palette": palette,
            "parts": parts,
            "points": points,
        });
        if let Some(src) = &self.source {
            v["source"] = src.clone();
        }
        v
    }

    pub fn from_json(v: &Value) -> Result<Model, String> {
        if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(format!("not a voxel model (no \"format\": \"{FORMAT}\")"));
        }
        if v.get("version").and_then(Value::as_u64).unwrap_or(0) > VERSION {
            return Err("made by a newer Wundur".into());
        }
        let name = v.get("name").and_then(Value::as_str).unwrap_or("model").to_string();
        let voxel_size = v.get("voxel_size").and_then(Value::as_f64).ok_or("no voxel_size")? as f32;
        let size = triple_u32(v.get("size")).ok_or("no size [x, y, z]")?;
        let mut m = Model::new(&name, voxel_size, size)?;
        m.parts.clear();
        for e in v.get("palette").and_then(Value::as_array).cloned().unwrap_or_default().iter().take(MAX_COLOURS) {
            let color = e.get("color").and_then(Value::as_str).and_then(parse_color).ok_or("a palette entry has no colour")?;
            let kind = match e.get("kind").and_then(Value::as_str).unwrap_or("solid") {
                "glass" => Kind::Glass,
                "emissive" => Kind::Emissive { strength: num(e.get("strength")).unwrap_or(1.0).clamp(0.0, 10.0) },
                _ => Kind::Solid,
            };
            let roughness = num(e.get("roughness")).unwrap_or(0.8).clamp(0.0, 1.0);
            let name = e.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            m.palette.push(Material { name, color, kind, roughness });
        }
        let parts = v.get("parts").and_then(Value::as_array).cloned().unwrap_or_default();
        if parts.is_empty() || parts.len() > MAX_PARTS {
            return Err(format!("a model has 1 to {MAX_PARTS} parts"));
        }
        for p in &parts {
            let pname = p.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            if !valid_name(&pname) || m.part_index(&pname).is_some() {
                return Err(format!("bad or repeated part name \"{pname}\""));
            }
            let parent = match p.get("parent").and_then(Value::as_str) {
                Some(n) => Some(m.part_index(n).ok_or(format!("part {pname}: parent {n} must come before it"))?),
                None => None,
            };
            let pivot = triple_f32(p.get("pivot")).unwrap_or(m.floor_centre());
            let packed = base64::engine::general_purpose::STANDARD
                .decode(p.get("voxels").and_then(Value::as_str).unwrap_or_default())
                .map_err(|e| format!("part {pname}: {e}"))?;
            let voxels = rle_decode(&packed, m.len()).ok_or(format!("part {pname}: the voxel data doesn't fit the box"))?;
            if voxels.iter().any(|&c| c as usize > m.palette.len()) {
                return Err(format!("part {pname} uses a colour the palette doesn't have"));
            }
            m.parts.push(Part { name: pname, parent, pivot, voxels });
        }
        if let Some(pts) = v.get("points").and_then(Value::as_object) {
            for (k, p) in pts.iter().take(MAX_POINTS) {
                let at = triple_f32(p.get("at")).ok_or(format!("point {k} has no at"))?;
                let part = p.get("part").and_then(Value::as_str).and_then(|n| m.part_index(n));
                m.points.insert(k.clone(), Point { at, part });
            }
        }
        m.source = v.get("source").filter(|s| s.is_object()).cloned();
        Ok(m)
    }

    pub fn load(path: &std::path::Path) -> Result<Model, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Model::from_json(&v)
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(&self.to_json()).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

fn round3(x: f32) -> f64 {
    (x as f64 * 1000.0).round() / 1000.0
}

pub(crate) fn num(v: Option<&Value>) -> Option<f32> {
    v.and_then(|v| v.as_f64()).map(|x| x as f32).filter(|x| x.is_finite())
}

pub(crate) fn triple_f32(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([num(a.first())?, num(a.get(1))?, num(a.get(2))?])
}

fn triple_u32(v: Option<&Value>) -> Option<[u32; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let n = |i: usize| a.get(i)?.as_u64().filter(|&n| n <= u32::MAX as u64).map(|n| n as u32);
    Some([n(0)?, n(1)?, n(2)?])
}

/// Runs of one value: a varint count, then the value.
pub fn rle_encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let v = data[i];
        let mut n = 1usize;
        while i + n < data.len() && data[i + n] == v {
            n += 1;
        }
        let mut c = n;
        loop {
            let b = (c & 0x7f) as u8;
            c >>= 7;
            if c == 0 {
                out.push(b);
                break;
            }
            out.push(b | 0x80);
        }
        out.push(v);
        i += n;
    }
    out
}

/// The opposite of [`rle_encode`]; `None` unless it gives exactly `len` bytes.
pub fn rle_decode(data: &[u8], len: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while i < data.len() {
        let (mut n, mut shift) = (0usize, 0);
        loop {
            let b = *data.get(i)?;
            i += 1;
            n |= ((b & 0x7f) as usize).checked_shl(shift)?;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 35 {
                return None;
            }
        }
        let v = *data.get(i)?;
        i += 1;
        if out.len() + n > len {
            return None;
        }
        out.resize(out.len() + n, v);
    }
    (out.len() == len).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_round_trips() {
        let mut d = vec![0u8; 1000];
        d[10] = 3;
        d[500..700].fill(7);
        let e = rle_encode(&d);
        assert!(e.len() < 20);
        assert_eq!(rle_decode(&e, 1000).unwrap(), d);
        assert!(rle_decode(&e, 999).is_none());
    }

    #[test]
    fn file_round_trips() {
        let mut m = Model::new("crate", 0.0625, [8, 4, 6]).unwrap();
        let c = m.colour(&json!("#8a5a2b")).unwrap();
        let i = m.index(1, 2, 3);
        m.parts[0].voxels[i] = c;
        m.points.insert("top".into(), Point { at: [4.0, 4.0, 3.0], part: Some(0) });
        m.source = Some(json!({ "script": "hq.js", "params": { "W": 80 } }));
        let back = Model::from_json(&m.to_json()).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn colours_by_name_number_or_hex() {
        let mut m = Model::new("x", 0.1, [2, 2, 2]).unwrap();
        m.add_colour(Material { name: "wood".into(), color: [1, 2, 3, 255], kind: Kind::Solid, roughness: 1.0 }).unwrap();
        assert_eq!(m.colour(&json!("wood")).unwrap(), 1);
        assert_eq!(m.colour(&json!(1)).unwrap(), 1);
        assert_eq!(m.colour(&json!("#ff0000")).unwrap(), 2);
        assert_eq!(m.colour(&json!("#ff0000")).unwrap(), 2, "a hex colour already there is reused");
        assert!(m.colour(&json!("stone")).is_err());
        assert!(m.colour(&json!(9)).is_err());
    }

    #[test]
    fn refuses_bad_boxes() {
        assert!(Model::new("x", 0.0625, [0, 1, 1]).is_err());
        assert!(Model::new("x", 0.0625, [257, 1, 1]).is_err());
        assert!(Model::new("x", f32::NAN, [1, 1, 1]).is_err());
    }
}
