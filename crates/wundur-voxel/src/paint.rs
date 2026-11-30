//! Choosing voxels by where they sit, and colours by rule: what makes a colour pass one op
//! instead of a script that walks every voxel.
//!
//! - [`Where`] (an op's `where`): its colour, which faces are open (`exposed`), a height
//!   range, whether something overhangs it (`under`), a seeded `chance`, and a brick or
//!   plank `pattern`.
//! - [`Rule`] (an op's colour): one `color`, a seeded pick from `colors`, `noise` across
//!   colours, or a shade of each voxel's own colour (`lighten`, `darken`, `tint`), made as
//!   palette entries when first needed.

use std::collections::HashMap;

use serde_json::Value;

use crate::model::{Kind, Material, Model, color_hex, parse_color};

/// Open-face bits, as [`open_faces`] gives them.
pub const PX: u8 = 1;
pub const NX: u8 = 2;
pub const PY: u8 = 4;
pub const NY: u8 = 8;
pub const PZ: u8 = 16;
pub const NZ: u8 = 32;
pub const SIDES: u8 = PX | NX | PZ | NZ;
const DIRS: [(u8, [i32; 3]); 6] = [(PX, [1, 0, 0]), (NX, [-1, 0, 0]), (PY, [0, 1, 0]), (NY, [0, -1, 0]), (PZ, [0, 0, 1]), (NZ, [0, 0, -1])];

/// Whether any part fills a voxel.
pub fn filled(m: &Model, x: i32, y: i32, z: i32) -> bool {
    m.inside(x, y, z) && {
        let i = m.index(x, y, z);
        m.parts.iter().any(|p| p.voxels[i] != 0)
    }
}

/// Which faces of a part's voxel are open: no voxel of any part beyond them (bits [`PX`],
/// [`NX`], [`PY`], [`NY`], [`PZ`], [`NZ`]). 0 for an empty voxel.
pub fn open_faces(m: &Model, part: usize, x: i32, y: i32, z: i32) -> u8 {
    if m.get(part, x, y, z) == 0 {
        return 0;
    }
    DIRS.iter().filter(|(_, d)| !filled(m, x + d[0], y + d[1], z + d[2])).fold(0, |acc, (b, _)| acc | b)
}

/// A number from 0 to 1 that depends only on a position and a seed.
fn hash(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise, 0 to 1, varying over about `scale` voxels.
fn noise(x: i32, y: i32, z: i32, scale: f32, seed: u32) -> f32 {
    let p = [(x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale, (z as f32 + 0.5) / scale];
    let c = p.map(|v| v.floor());
    let f = [p[0] - c[0], p[1] - c[1], p[2] - c[2]].map(|t| t * t * (3.0 - 2.0 * t));
    let ci = c.map(|v| v as i32);
    let mut v = 0.0;
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let w = (if dx == 1 { f[0] } else { 1.0 - f[0] }) * (if dy == 1 { f[1] } else { 1.0 - f[1] }) * (if dz == 1 { f[2] } else { 1.0 - f[2] });
                v += w * hash(ci[0] + dx, ci[1] + dy, ci[2] + dz, seed);
            }
        }
    }
    v
}

#[derive(Clone, Debug, Default)]
struct Pattern {
    courses: i32,
    block: i32,
    stagger: bool,
    offset: i32,
}

/// An op's `where`.
#[derive(Clone, Debug, Default)]
pub struct Where {
    colors: Option<Vec<u8>>,
    exposed: Option<u8>,
    buried: Option<bool>,
    range: [Option<(i32, i32)>; 3],
    under: Option<i32>,
    chance: Option<f32>,
    pattern: Option<Pattern>,
    seed: u32,
}

fn face_bits(s: &str) -> Result<u8, String> {
    Ok(match s.trim() {
        "top" | "+y" => PY,
        "bottom" | "-y" => NY,
        "side" | "sides" => SIDES,
        "+x" => PX,
        "-x" => NX,
        "+z" | "front" => PZ,
        "-z" | "back" => NZ,
        "any" => 63,
        other => return Err(format!("exposed takes top, bottom, side, front, back, +x, -x, +y, -y, +z, -z or any, not \"{other}\"")),
    })
}

fn range(v: Option<&Value>, axis: &str) -> Result<Option<(i32, i32)>, String> {
    let Some(v) = v else { return Ok(None) };
    if let Some(n) = v.as_f64() {
        return Ok(Some((n.floor() as i32, n.floor() as i32)));
    }
    let a = v.as_array().filter(|a| a.len() == 2).ok_or(format!("{axis} is a number or [from, to] (null for open-ended)"))?;
    let lo = a[0].as_f64().map(|n| n.floor() as i32).unwrap_or(i32::MIN);
    let hi = a[1].as_f64().map(|n| n.floor() as i32).unwrap_or(i32::MAX);
    Ok(Some((lo, hi)))
}

impl Where {
    /// Read an op's `where` (`None` when it has none). Colours named in it must exist.
    pub fn parse(m: &mut Model, v: Option<&Value>, seed: u32) -> Result<Option<Where>, String> {
        let Some(v) = v.filter(|v| !v.is_null()) else { return Ok(None) };
        let o = v.as_object().ok_or("where is an object, e.g. { color: 'stone', exposed: 'top' }")?;
        let known = ["color", "colors", "exposed", "buried", "x", "y", "z", "under", "chance", "pattern"];
        if let Some(k) = o.keys().find(|k| !known.contains(&k.as_str())) {
            return Err(format!("where has no \"{k}\" (it takes {})", known.join(", ")));
        }
        let mut w = Where { seed, ..Default::default() };
        let colours: Vec<&Value> = match o.get("color").or(o.get("colors")) {
            Some(Value::Array(a)) => a.iter().collect(),
            Some(c) => vec![c],
            None => Vec::new(),
        };
        if !colours.is_empty() {
            let mut ids = Vec::new();
            for c in colours {
                ids.push(m.colour(c)?);
            }
            w.colors = Some(ids);
        }
        w.exposed = match o.get("exposed") {
            None => None,
            Some(Value::String(s)) => Some(face_bits(s)?),
            Some(Value::Array(a)) => Some(a.iter().map(|f| f.as_str().ok_or("exposed lists face names".to_string()).and_then(face_bits)).collect::<Result<Vec<_>, _>>()?.into_iter().fold(0, |a, b| a | b)),
            Some(Value::Bool(true)) => Some(63),
            Some(_) => return Err("exposed is a face name or a list of them".into()),
        };
        w.buried = o.get("buried").and_then(Value::as_bool);
        w.range = [range(o.get("x"), "x")?, range(o.get("y"), "y")?, range(o.get("z"), "z")?];
        w.under = o.get("under").and_then(Value::as_u64).map(|n| n.clamp(1, 256) as i32);
        w.chance = o.get("chance").and_then(Value::as_f64).map(|c| c.clamp(0.0, 1.0) as f32);
        if let Some(p) = o.get("pattern") {
            let courses = p.get("courses").and_then(Value::as_u64).unwrap_or(0) as i32;
            if courses < 2 {
                return Err("pattern needs courses: the height of a row in voxels (2 or more)".into());
            }
            w.pattern = Some(Pattern {
                courses,
                block: p.get("block").and_then(Value::as_u64).unwrap_or(0) as i32,
                stagger: p.get("stagger").and_then(Value::as_bool).unwrap_or(false),
                offset: p.get("offset").and_then(Value::as_i64).unwrap_or(0) as i32,
            });
        }
        Ok(Some(w))
    }

    /// Whether a part's voxel is chosen (on the model as it is before the op).
    pub fn matches(&self, m: &Model, part: usize, x: i32, y: i32, z: i32) -> bool {
        let p = [x, y, z];
        if self.range.iter().zip(p).any(|(r, v)| r.is_some_and(|(lo, hi)| v < lo || v > hi)) {
            return false;
        }
        let cur = m.get(part, x, y, z);
        if let Some(cs) = &self.colors
            && !cs.contains(&cur)
        {
            return false;
        }
        let needs_faces = self.exposed.is_some() || self.buried.is_some() || self.under.is_some() || self.pattern.is_some();
        let open = if needs_faces { open_faces(m, part, x, y, z) } else { 0 };
        if let Some(mask) = self.exposed
            && open & mask == 0
        {
            return false;
        }
        if let Some(b) = self.buried
            && (open == 0) != b
        {
            return false;
        }
        if let Some(n) = self.under {
            // Shadowed: in front of one of its open sides, something within n voxels above.
            let shaded = DIRS.iter().filter(|(b, _)| open & b & SIDES != 0).any(|(_, d)| (1..=n).any(|k| filled(m, x + d[0], y + k, z + d[2])));
            if !shaded {
                return false;
            }
        }
        if let Some(pt) = &self.pattern {
            let row = (y - pt.offset).rem_euclid(pt.courses) == 0;
            let course = (y - pt.offset).div_euclid(pt.courses);
            let joint = pt.block > 1 && {
                let shift = if pt.stagger && course.rem_euclid(2) == 1 { pt.block / 2 } else { 0 };
                let along_x = open & (PZ | NZ) != 0 && (x + shift).rem_euclid(pt.block) == 0;
                let along_z = open & (PX | NX) != 0 && (z + shift).rem_euclid(pt.block) == 0;
                along_x || along_z
            };
            if !(row || joint) {
                return false;
            }
        }
        if let Some(c) = self.chance
            && hash(x, y, z, self.seed ^ 0x5bd1_e995) >= c
        {
            return false;
        }
        true
    }
}

/// How an op picks each voxel's colour.
#[derive(Clone, Debug)]
pub enum Rule {
    One(u8),
    Pick(Vec<u8>),
    Noise { colors: Vec<u8>, scale: f32 },
    /// A shade of the voxel's own colour: towards white (`amount` > 0), black (< 0), or a tint.
    Shade { amount: f32, tint: Option<[u8; 4]> },
}

impl Rule {
    /// The rule an op gives (`color`, `colors`, `noise`, `lighten`, `darken`, `tint`).
    /// `None` when it gives none.
    pub fn parse(m: &mut Model, op: &Value) -> Result<Option<Rule>, String> {
        let list = |m: &mut Model, v: &Value, what: &str| -> Result<Vec<u8>, String> {
            let a = v.as_array().filter(|a| !a.is_empty()).ok_or(format!("{what} is a list of colours"))?;
            a.iter().map(|c| m.colour(c)).collect()
        };
        if let Some(n) = op.get("noise") {
            let colors = list(m, n.get("colors").unwrap_or(&Value::Null), "noise.colors")?;
            let scale = n.get("scale").and_then(Value::as_f64).unwrap_or(6.0).clamp(1.0, 256.0) as f32;
            return Ok(Some(Rule::Noise { colors, scale }));
        }
        if let Some(c) = op.get("colors") {
            return Ok(Some(Rule::Pick(list(m, c, "colors")?)));
        }
        if let Some(a) = op.get("lighten").and_then(Value::as_f64) {
            return Ok(Some(Rule::Shade { amount: a.clamp(0.0, 1.0) as f32, tint: None }));
        }
        if let Some(a) = op.get("darken").and_then(Value::as_f64) {
            return Ok(Some(Rule::Shade { amount: -(a.clamp(0.0, 1.0) as f32), tint: None }));
        }
        if let Some(t) = op.get("tint") {
            let c = t.get("color").and_then(Value::as_str).and_then(parse_color).ok_or("tint is { color: '#rrggbb', amount }")?;
            let amount = t.get("amount").and_then(Value::as_f64).unwrap_or(0.3).clamp(0.0, 1.0) as f32;
            return Ok(Some(Rule::Shade { amount, tint: Some(c) }));
        }
        match op.get("color") {
            Some(c) => Ok(Some(Rule::One(m.colour(c)?))),
            None => Ok(None),
        }
    }

    /// Whether it needs the voxel's own colour (paint only).
    pub fn is_shade(&self) -> bool {
        matches!(self, Rule::Shade { .. })
    }

    /// The colour for a voxel now coloured `cur`. Shades are made in the palette (named after
    /// their colour, `stone-l12`) the first time they're needed, and reused.
    pub fn pick(&self, m: &mut Model, cache: &mut HashMap<u8, u8>, cur: u8, [x, y, z]: [i32; 3], seed: u32) -> Result<u8, String> {
        Ok(match self {
            Rule::One(c) => *c,
            Rule::Pick(cs) => cs[((hash(x, y, z, seed) * cs.len() as f32) as usize).min(cs.len() - 1)],
            Rule::Noise { colors, scale } => colors[((noise(x, y, z, *scale, seed) * colors.len() as f32) as usize).min(colors.len() - 1)],
            Rule::Shade { amount, tint } => {
                if cur == 0 {
                    return Ok(0);
                }
                if let Some(&c) = cache.get(&cur) {
                    return Ok(c);
                }
                let base = m.material(cur).cloned().ok_or("a voxel has a colour the palette lacks")?;
                let (target, suffix) = match tint {
                    Some(t) => (*t, format!("t{}{}", color_hex(*t).trim_start_matches('#'), (amount * 100.0).round() as i32)),
                    None if *amount >= 0.0 => ([255, 255, 255, base.color[3]], format!("l{}", (amount * 100.0).round() as i32)),
                    None => ([0, 0, 0, base.color[3]], format!("d{}", (-amount * 100.0).round() as i32)),
                };
                let a = amount.abs();
                let mut color = base.color;
                for i in 0..3 {
                    color[i] = (base.color[i] as f32 + (target[i] as f32 - base.color[i] as f32) * a).round().clamp(0.0, 255.0) as u8;
                }
                let name = format!("{}-{suffix}", base.name);
                let id = match m.palette.iter().position(|p| p.name == name || (p.color == color && p.kind == base.kind)) {
                    Some(i) => i as u8 + 1,
                    None => m.add_colour(Material { name, color, kind: if base.kind == Kind::Glass { Kind::Glass } else { base.kind }, roughness: base.roughness })?,
                };
                cache.insert(cur, id);
                id
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::apply;
    use serde_json::json;

    fn tower() -> Model {
        let mut m = Model::new("t", 0.0625, [16, 16, 16]).unwrap();
        apply(&mut m, &[json!({ "op": "add", "shape": "box", "from": [2, 0, 2], "to": [13, 11, 13], "color": "#888888" })]).unwrap();
        m.palette[0].name = "stone".into();
        m
    }

    #[test]
    fn exposed_top_paints_only_the_top() {
        let mut m = tower();
        apply(&mut m, &[json!({ "op": "paint", "where": { "color": "stone", "exposed": "top" }, "color": "#aaaaaa" })]).unwrap();
        assert_eq!(m.get(0, 5, 11, 5), 2, "the top layer");
        assert_eq!(m.get(0, 5, 10, 5), 1, "below it, untouched");
        assert_eq!(m.get(0, 2, 5, 5), 1, "a side, untouched");
    }

    #[test]
    fn shades_are_made_once_and_reused() {
        let mut m = tower();
        apply(&mut m, &[json!({ "op": "paint", "where": { "exposed": "side" }, "darken": 0.2 })]).unwrap();
        assert_eq!(m.palette.len(), 2);
        assert_eq!(m.palette[1].name, "stone-d20");
        assert!(m.palette[1].color[0] < 0x88);
        apply(&mut m, &[json!({ "op": "paint", "where": { "color": "stone", "exposed": "top" }, "darken": 0.2 })]).unwrap();
        assert_eq!(m.palette.len(), 2, "the same shade is reused");
    }

    #[test]
    fn chance_and_noise_are_seeded_and_mixed() {
        let mut a = tower();
        let mut b = tower();
        let op = json!({ "op": "paint", "where": { "exposed": "any", "chance": 0.5 }, "colors": ["#ff0000", "#00ff00"], "seed": 3 });
        apply(&mut a, std::slice::from_ref(&op)).unwrap();
        apply(&mut b, std::slice::from_ref(&op)).unwrap();
        assert_eq!(a, b);
        let counts: Vec<usize> = (1..=3u8).map(|c| a.parts[0].voxels.iter().filter(|&&v| v == c).count()).collect();
        assert!(counts.iter().all(|&n| n > 50), "{counts:?}");
        let mut n = tower();
        apply(&mut n, &[json!({ "op": "paint", "noise": { "scale": 4, "colors": ["#111111", "#222222", "#333333"] } })]).unwrap();
        assert!((2..=4u8).all(|c| n.parts[0].voxels.contains(&c)));
    }

    #[test]
    fn under_finds_overhangs_and_pattern_draws_joints() {
        let mut m = tower();
        // A ledge sticking out over the front at y 8.
        apply(&mut m, &[json!({ "op": "add", "shape": "box", "from": [2, 8, 14], "to": [13, 8, 15], "color": "stone" })]).unwrap();
        apply(&mut m, &[json!({ "op": "paint", "where": { "color": "stone", "exposed": "front", "under": 3 }, "color": "#333333" })]).unwrap();
        assert_eq!(m.get(0, 6, 6, 13), 2, "just under the ledge");
        assert_eq!(m.get(0, 6, 2, 13), 1, "too far below");
        let mut b = tower();
        apply(&mut b, &[json!({ "op": "paint", "where": { "exposed": "front", "pattern": { "courses": 4, "block": 6, "stagger": true } }, "color": "#000000" })]).unwrap();
        assert_eq!(b.get(0, 7, 4, 13), 2, "a bed joint every 4 rows");
        assert_eq!(b.get(0, 6, 2, 13), 2, "a head joint every 6 voxels");
        assert_eq!(b.get(0, 9, 5, 13), 2, "staggered by 3 on the next course");
        assert_eq!(b.get(0, 6, 5, 13), 1);
        assert_eq!(b.get(0, 7, 2, 13), 1);
    }

    #[test]
    fn open_faces_counts_other_parts() {
        let mut m = tower();
        apply(&mut m, &[json!({ "op": "part", "name": "cap" }), json!({ "op": "add", "shape": "box", "from": [2, 12, 2], "to": [13, 12, 13], "color": "stone", "part": "cap" })]).unwrap();
        assert_eq!(open_faces(&m, 0, 5, 11, 5) & PY, 0, "covered by the cap");
    }
}
