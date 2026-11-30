//! Edits: shapes added, cut away or painted, copies, parts and points. An agent sends a list
//! of these as JSON; [`apply`] runs them in order on a model.
//!
//! Shapes are tested at each voxel's centre (`x + 0.5`, ...), in voxel units.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::model::{MAX_PARTS, MAX_POINTS, MAX_SIDE, Model, Part, Point, num, triple_f32, valid_name};
use crate::paint::{Rule, Where};

/// Most ops in one call.
pub const MAX_OPS: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Add,
    Subtract,
    Paint,
}

/// A solid, as a test of whether a point is inside, and the box it fits in.
struct Solid {
    lo: [f32; 3],
    hi: [f32; 3],
    test: Box<dyn Fn([f32; 3]) -> bool>,
}

fn axis_index(v: Option<&Value>) -> Result<usize, String> {
    match v.and_then(Value::as_str).unwrap_or("y") {
        "x" => Ok(0),
        "y" => Ok(1),
        "z" => Ok(2),
        a => Err(format!("axis must be x, y or z, not \"{a}\"")),
    }
}

/// The two axes across `a`, in turn order.
fn across(a: usize) -> (usize, usize) {
    ((a + 1) % 3, (a + 2) % 3)
}

fn need3(op: &Value, k: &str) -> Result<[f32; 3], String> {
    triple_f32(op.get(k)).ok_or(format!("needs {k}: [x, y, z]"))
}

fn need(op: &Value, k: &str) -> Result<f32, String> {
    num(op.get(k)).ok_or(format!("needs {k}: a number"))
}

fn points2(v: Option<&Value>, what: &str) -> Result<Vec<[f32; 2]>, String> {
    let a = v.and_then(Value::as_array).ok_or(format!("needs {what}: a list of [a, b] points"))?;
    let pts: Option<Vec<[f32; 2]>> = a
        .iter()
        .map(|p| {
            let p = p.as_array()?;
            Some([num(p.first())?, num(p.get(1))?])
        })
        .collect();
    let pts = pts.ok_or(format!("{what}: every point is [a, b]"))?;
    if pts.len() < 3 || pts.len() > 256 {
        return Err(format!("{what} needs 3 to 256 points"));
    }
    Ok(pts)
}

/// Even-odd point in polygon.
fn in_polygon(pts: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn bounds2(pts: &[[f32; 2]]) -> ([f32; 2], [f32; 2]) {
    let mut lo = pts[0];
    let mut hi = pts[0];
    for p in pts {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    (lo, hi)
}

fn solid(op: &Value) -> Result<Solid, String> {
    let shape = shape_name(op);
    Ok(match shape {
        "all" => {
            // The whole box (the fill clips it).
            let (lo, hi) = ([0.0; 3], [MAX_SIDE as f32; 3]);
            Solid { lo, hi, test: Box::new(|_| true) }
        }
        "box" => {
            let (a, b) = (need3(op, "from")?, need3(op, "to")?);
            // Corners inclusive, whole voxels.
            let lo = [a[0].min(b[0]).floor(), a[1].min(b[1]).floor(), a[2].min(b[2]).floor()];
            let hi = [a[0].max(b[0]).floor() + 1.0, a[1].max(b[1]).floor() + 1.0, a[2].max(b[2]).floor() + 1.0];
            Solid { lo, hi, test: Box::new(move |p| (0..3).all(|i| p[i] >= lo[i] && p[i] < hi[i])) }
        }
        "sphere" | "ellipsoid" => {
            let c = need3(op, "center")?;
            let r = if shape == "sphere" {
                let r = need(op, "radius")?;
                [r, r, r]
            } else {
                need3(op, "radii")?
            };
            if r.iter().any(|&r| r <= 0.0) {
                return Err("radius must be above 0".into());
            }
            Solid {
                lo: [c[0] - r[0], c[1] - r[1], c[2] - r[2]],
                hi: [c[0] + r[0], c[1] + r[1], c[2] + r[2]],
                test: Box::new(move |p| (0..3).map(|i| ((p[i] - c[i]) / r[i]).powi(2)).sum::<f32>() <= 1.0),
            }
        }
        "cylinder" | "cone" => {
            let a = axis_index(op.get("axis"))?;
            let base = need3(op, "base")?;
            let h = need(op, "height")?;
            let r0 = need(op, "radius")?;
            let r1 = if shape == "cone" { num(op.get("radius_top")).unwrap_or(0.0) } else { num(op.get("radius_top")).unwrap_or(r0) };
            if h == 0.0 || r0 < 0.0 || r1 < 0.0 || (r0 == 0.0 && r1 == 0.0) {
                return Err("needs a height and a radius above 0".into());
            }
            let (u, v) = across(a);
            let rm = r0.max(r1);
            let mut lo = base;
            let mut hi = base;
            lo[a] = base[a].min(base[a] + h);
            hi[a] = base[a].max(base[a] + h);
            lo[u] -= rm;
            hi[u] += rm;
            lo[v] -= rm;
            hi[v] += rm;
            Solid {
                lo,
                hi,
                test: Box::new(move |p| {
                    let t = (p[a] - base[a]) / h;
                    if !(0.0..=1.0).contains(&t) {
                        return false;
                    }
                    let r = r0 + (r1 - r0) * t;
                    (p[u] - base[u]).powi(2) + (p[v] - base[v]).powi(2) <= r * r
                }),
            }
        }
        "torus" => {
            let a = axis_index(op.get("axis"))?;
            let c = need3(op, "center")?;
            let big = need(op, "radius")?;
            let tube = need(op, "tube")?;
            if big <= 0.0 || tube <= 0.0 {
                return Err("needs radius and tube above 0".into());
            }
            let (u, v) = across(a);
            let mut lo = c;
            let mut hi = c;
            lo[a] -= tube;
            hi[a] += tube;
            for i in [u, v] {
                lo[i] -= big + tube;
                hi[i] += big + tube;
            }
            Solid {
                lo,
                hi,
                test: Box::new(move |p| {
                    let ring = ((p[u] - c[u]).powi(2) + (p[v] - c[v]).powi(2)).sqrt() - big;
                    ring * ring + (p[a] - c[a]).powi(2) <= tube * tube
                }),
            }
        }
        "lathe" => {
            // A profile of [radius, height] points spun around an axis through `base`.
            let a = axis_index(op.get("axis"))?;
            let base = need3(op, "base")?;
            let prof = points2(op.get("profile"), "profile")?;
            let (plo, phi) = bounds2(&prof);
            let rm = phi[0].abs().max(plo[0].abs());
            let (u, v) = across(a);
            let mut lo = base;
            let mut hi = base;
            lo[a] = base[a] + plo[1];
            hi[a] = base[a] + phi[1];
            for i in [u, v] {
                lo[i] -= rm;
                hi[i] += rm;
            }
            Solid {
                lo,
                hi,
                test: Box::new(move |p| {
                    let r = ((p[u] - base[u]).powi(2) + (p[v] - base[v]).powi(2)).sqrt();
                    in_polygon(&prof, [r, p[a] - base[a]])
                }),
            }
        }
        "extrude" => {
            // A polygon in the two axes across `axis` (in turn order: for y that's z then x;
            // given as [first, second] with `plane` naming them), pushed from `from` to `to`.
            let a = axis_index(op.get("axis"))?;
            let poly = points2(op.get("polygon"), "polygon")?;
            let (f, t) = (need(op, "from")?, need(op, "to")?);
            let (u, v) = plane_axes(a);
            let (plo, phi) = bounds2(&poly);
            let mut lo = [0.0; 3];
            let mut hi = [0.0; 3];
            lo[a] = f.min(t).floor();
            hi[a] = f.max(t).floor() + 1.0;
            lo[u] = plo[0];
            hi[u] = phi[0];
            lo[v] = plo[1];
            hi[v] = phi[1];
            let (alo, ahi) = (lo[a], hi[a]);
            Solid { lo, hi, test: Box::new(move |p| p[a] >= alo && p[a] < ahi && in_polygon(&poly, [p[u], p[v]])) }
        }
        "line" => {
            let (a, b) = (need3(op, "from")?, need3(op, "to")?);
            let r = num(op.get("radius")).unwrap_or(0.5).max(0.5);
            let lo = [a[0].min(b[0]) - r, a[1].min(b[1]) - r, a[2].min(b[2]) - r];
            let hi = [a[0].max(b[0]) + r, a[1].max(b[1]) + r, a[2].max(b[2]) + r];
            // Ends at voxel centres, so a line from [0,0,0] to [4,0,0] covers those voxels.
            let (a, b) = (a.map(|x| x + 0.5), b.map(|x| x + 0.5));
            Solid {
                lo,
                hi: hi.map(|x| x + 1.0),
                test: Box::new(move |p| {
                    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let w = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
                    let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                    let t = if dd == 0.0 { 0.0 } else { ((w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / dd).clamp(0.0, 1.0) };
                    let q = [w[0] - d[0] * t, w[1] - d[1] * t, w[2] - d[2] * t];
                    q[0] * q[0] + q[1] * q[1] + q[2] * q[2] <= r * r
                }),
            }
        }
        "voxels" => {
            let list = op.get("at").and_then(Value::as_array).ok_or("voxels needs at: a list of [x, y, z]")?;
            let cells: Vec<[i32; 3]> = list
                .iter()
                .filter_map(|c| triple_f32(Some(c)))
                .map(|c| [c[0].floor() as i32, c[1].floor() as i32, c[2].floor() as i32])
                .collect();
            if cells.is_empty() {
                return Err("voxels needs at least one [x, y, z]".into());
            }
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for c in &cells {
                for i in 0..3 {
                    lo[i] = lo[i].min(c[i] as f32);
                    hi[i] = hi[i].max(c[i] as f32 + 1.0);
                }
            }
            let set: std::collections::HashSet<[i32; 3]> = cells.into_iter().collect();
            Solid { lo, hi, test: Box::new(move |p| set.contains(&[p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32])) }
        }
        other => return Err(format!("unknown shape \"{other}\": box, sphere, ellipsoid, cylinder, cone, torus, lathe, extrude, line, voxels or all")),
    })
}

/// For `extrude`: the polygon's two axes, in reading order (x before y before z).
fn plane_axes(a: usize) -> (usize, usize) {
    match a {
        0 => (2, 1), // seen from the side: z across, y up
        1 => (0, 2), // seen from above: x across, z down
        _ => (0, 1), // seen from the front: x across, y up
    }
}

/// Which mirrors to apply: every combination of the named axes.
fn mirrors(op: &Value) -> Result<Vec<[bool; 3]>, String> {
    let s = op.get("mirror").and_then(Value::as_str).unwrap_or("");
    let mut axes = [false; 3];
    for ch in s.chars() {
        match ch {
            'x' => axes[0] = true,
            'y' => axes[1] = true,
            'z' => axes[2] = true,
            ' ' | ',' => {}
            _ => return Err(format!("mirror takes x, y and z, not \"{s}\"")),
        }
    }
    let mut out = vec![[false; 3]];
    for (i, &on) in axes.iter().enumerate() {
        if on {
            let more: Vec<[bool; 3]> = out
                .iter()
                .map(|m| {
                    let mut m = *m;
                    m[i] = true;
                    m
                })
                .collect();
            out.extend(more);
        }
    }
    Ok(out)
}

/// What a list of ops did.
#[derive(Debug, Default)]
pub struct Applied {
    /// One line per op.
    pub lines: Vec<String>,
    pub changed: usize,
}

/// Run `ops` on `model` in order. Stops at the first op that fails, with its number; the ops
/// before it stay done (the caller decides whether to keep them).
pub fn apply(model: &mut Model, ops: &[Value]) -> Result<Applied, String> {
    if ops.len() > MAX_OPS {
        return Err(format!("at most {MAX_OPS} ops in one call"));
    }
    let mut done = Applied::default();
    for (i, op) in ops.iter().enumerate() {
        let line = apply_one(model, op).map_err(|e| format!("op {} ({}): {e}", i + 1, describe(op)))?;
        done.changed += line.1;
        done.lines.push(line.0);
    }
    Ok(done)
}

fn describe(op: &Value) -> String {
    let kind = op.get("op").and_then(Value::as_str).unwrap_or("?");
    match op.get("shape").and_then(Value::as_str) {
        Some(s) => format!("{kind} {s}"),
        None => kind.to_string(),
    }
}

fn part_of(model: &Model, op: &Value) -> Result<usize, String> {
    match op.get("part").and_then(Value::as_str) {
        Some(n) => model.part_index(n).ok_or_else(|| format!("no part \"{n}\" (parts: {})", model.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))),
        None => Ok(0),
    }
}

fn apply_one(model: &mut Model, op: &Value) -> Result<(String, usize), String> {
    let kind = op.get("op").and_then(Value::as_str).unwrap_or("add");
    match kind {
        "add" | "subtract" | "paint" => {
            let mode = match kind {
                "add" => Mode::Add,
                "subtract" => Mode::Subtract,
                _ => Mode::Paint,
            };
            let part = part_of(model, op)?;
            let seed = op.get("seed").and_then(Value::as_u64).unwrap_or(1) as u32;
            let rule = match mode {
                Mode::Subtract => Rule::One(0),
                _ => match Rule::parse(model, op)? {
                    Some(r) if r.is_shade() && mode == Mode::Add => return Err("lighten, darken and tint change colours that are there: use them with paint".into()),
                    Some(r) => r,
                    None => return Err("needs a color (or colors, noise, and for paint lighten, darken or tint)".into()),
                },
            };
            let filter = Where::parse(model, op.get("where"), seed)?;
            let s = solid(op)?;
            let hollow = op.get("hollow").and_then(|v| v.as_u64().or_else(|| v.as_bool().map(u64::from))).unwrap_or(0).min(64) as i32;
            let n = fill(model, part, &s, mode, &rule, filter.as_ref(), seed, hollow, &mirrors(op)?)?;
            Ok((format!("{} {}: {n} voxels", kind, shape_name(op)), n))
        }
        "copy" => {
            // A box of voxels to another place, turned in quarter turns about y.
            let part = part_of(model, op)?;
            let to_part = match op.get("to_part").and_then(Value::as_str) {
                Some(n) => model.part_index(n).ok_or(format!("no part \"{n}\""))?,
                None => part,
            };
            let (a, b) = (need3(op, "from")?, need3(op, "to")?);
            let at = need3(op, "at")?;
            let turns = op.get("turn").and_then(Value::as_i64).unwrap_or(0).rem_euclid(4) as i32;
            let lo = [a[0].min(b[0]) as i32, a[1].min(b[1]) as i32, a[2].min(b[2]) as i32];
            let hi = [a[0].max(b[0]) as i32, a[1].max(b[1]) as i32, a[2].max(b[2]) as i32];
            let mut picked = Vec::new();
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    for x in lo[0]..=hi[0] {
                        let v = model.get(part, x, y, z);
                        if v != 0 {
                            picked.push(([x - lo[0], y - lo[1], z - lo[2]], v));
                        }
                    }
                }
            }
            let (w, d) = (hi[0] - lo[0], hi[2] - lo[2]);
            let mut n = 0;
            for (p, v) in picked {
                let (x, z) = match turns {
                    1 => (d - p[2], p[0]),
                    2 => (w - p[0], d - p[2]),
                    3 => (p[2], w - p[0]),
                    _ => (p[0], p[2]),
                };
                let q = [at[0] as i32 + x, at[1] as i32 + p[1], at[2] as i32 + z];
                if model.inside(q[0], q[1], q[2]) {
                    let i = model.index(q[0], q[1], q[2]);
                    model.parts[to_part].voxels[i] = v;
                    n += 1;
                }
            }
            Ok((format!("copy: {n} voxels"), n))
        }
        "move" => {
            // Shift every voxel of a part by whole voxels.
            let part = part_of(model, op)?;
            let by = need3(op, "by")?.map(|x| x.round() as i32);
            let len = model.len();
            let old = std::mem::replace(&mut model.parts[part].voxels, vec![0; len]);
            let (sx, sz) = (model.size[0] as usize, model.size[2] as usize);
            let mut lost = 0;
            for (i, v) in old.into_iter().enumerate() {
                if v == 0 {
                    continue;
                }
                let p = [(i % sx) as i32 + by[0], (i / (sx * sz)) as i32 + by[1], ((i / sx) % sz) as i32 + by[2]];
                if model.inside(p[0], p[1], p[2]) {
                    let j = model.index(p[0], p[1], p[2]);
                    model.parts[part].voxels[j] = v;
                } else {
                    lost += 1;
                }
            }
            Ok((if lost > 0 { format!("move: {lost} voxels went outside the box and were dropped") } else { "move: done".into() }, 0))
        }
        "replace" => {
            // Every voxel of one colour becomes another, in one part or all.
            let from = model.colour(op.get("from").unwrap_or(&Value::Null))?;
            let to = model.colour(op.get("color").unwrap_or(&Value::Null))?;
            let parts: Vec<usize> = match op.get("part") {
                Some(_) => vec![part_of(model, op)?],
                None => (0..model.parts.len()).collect(),
            };
            let mut n = 0;
            for p in parts {
                for v in model.parts[p].voxels.iter_mut().filter(|v| **v == from) {
                    *v = to;
                    n += 1;
                }
            }
            Ok((format!("replace: {n} voxels"), n))
        }
        "clear" => {
            let part = part_of(model, op)?;
            let n = model.parts[part].voxels.iter().filter(|&&v| v != 0).count();
            model.parts[part].voxels.fill(0);
            Ok((format!("clear: {n} voxels"), n))
        }
        "part" => {
            let name = op.get("name").and_then(Value::as_str).unwrap_or_default();
            if !valid_name(name) {
                return Err("a part needs a name: 1 to 48 of a-z 0-9 _ -".into());
            }
            let parent = match op.get("parent").and_then(Value::as_str) {
                Some(n) => Some(model.part_index(n).ok_or(format!("no part \"{n}\" to be the parent"))?),
                None => None,
            };
            let pivot = triple_f32(op.get("pivot"));
            if let Some(i) = model.part_index(name) {
                if let Some(p) = pivot {
                    model.parts[i].pivot = p;
                }
                if let Some(pa) = parent.filter(|&pa| pa != i) {
                    if pa > i {
                        return Err("a part's parent must have been made before it".into());
                    }
                    model.parts[i].parent = parent;
                }
                return Ok((format!("part {name}: updated"), 0));
            }
            if model.parts.len() >= MAX_PARTS {
                return Err(format!("at most {MAX_PARTS} parts"));
            }
            let pivot = pivot.unwrap_or(model.floor_centre());
            let len = model.len();
            model.parts.push(Part { name: name.to_string(), parent: parent.or(Some(0)).filter(|_| op.get("parent") != Some(&Value::Null)), pivot, voxels: vec![0; len] });
            Ok((format!("part {name}: made"), 0))
        }
        "point" => {
            let name = op.get("name").and_then(Value::as_str).unwrap_or_default();
            if !valid_name(name) {
                return Err("a point needs a name: 1 to 48 of a-z 0-9 _ -".into());
            }
            if op.get("at").is_some_and(Value::is_null) {
                model.points.remove(name);
                return Ok((format!("point {name}: removed"), 0));
            }
            let at = need3(op, "at")?;
            let part = match op.get("part").and_then(Value::as_str) {
                Some(_) => Some(part_of(model, op)?),
                None => None,
            };
            if !model.points.contains_key(name) && model.points.len() >= MAX_POINTS {
                return Err(format!("at most {MAX_POINTS} points"));
            }
            model.points.insert(name.to_string(), Point { at, part });
            Ok((format!("point {name}: set"), 0))
        }
        other => Err(format!("unknown op \"{other}\": add, subtract, paint, copy, move, replace, clear, part or point")),
    }
}

/// The shape an op names: `box` unless it says, or `all` (the whole box) for a paint with
/// no corners, or a subtract with a `where` and no corners.
fn shape_name(op: &Value) -> &str {
    let kind = op.get("op").and_then(Value::as_str);
    match op.get("shape").and_then(Value::as_str) {
        Some(s) => s,
        None if op.get("from").is_none() && (kind == Some("paint") || (kind == Some("subtract") && op.get("where").is_some())) => "all",
        None => "box",
    }
}

#[allow(clippy::too_many_arguments)]
fn fill(model: &mut Model, part: usize, s: &Solid, mode: Mode, rule: &Rule, filter: Option<&Where>, seed: u32, hollow: i32, mirrors: &[[bool; 3]]) -> Result<usize, String> {
    let size = model.size.map(|v| v as i32);
    let lo: Vec<i32> = (0..3).map(|i| (s.lo[i].floor() as i32).max(0)).collect();
    let hi: Vec<i32> = (0..3).map(|i| (s.hi[i].ceil() as i32).min(size[i])).collect();
    let at = |x: i32, y: i32, z: i32| (s.test)([x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5]);
    let mut cells = Vec::new();
    for y in lo[1]..hi[1] {
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                if !at(x, y, z) {
                    continue;
                }
                if hollow > 0 {
                    // In the shell: within `hollow` voxels of the outside along an axis.
                    let shell = (1..=hollow).any(|d| [[d, 0, 0], [-d, 0, 0], [0, d, 0], [0, -d, 0], [0, 0, d], [0, 0, -d]].iter().any(|o| !at(x + o[0], y + o[1], z + o[2])));
                    if !shell {
                        continue;
                    }
                }
                cells.push([x, y, z]);
            }
        }
    }
    // Every place written, mirrors included, chosen on the model as it was before the op.
    let mut places = Vec::with_capacity(cells.len() * mirrors.len());
    let mut seen = std::collections::HashSet::new();
    for m in mirrors {
        for c in &cells {
            let p = [0, 1, 2].map(|i| if m[i] { size[i] - 1 - c[i] } else { c[i] });
            if !seen.insert(p) {
                continue;
            }
            if mode == Mode::Paint && model.get(part, p[0], p[1], p[2]) == 0 {
                continue;
            }
            if filter.is_some_and(|w| !w.matches(model, part, p[0], p[1], p[2])) {
                continue;
            }
            places.push(p);
        }
    }
    let mut shades = HashMap::new();
    let mut n = 0;
    for p in places {
        let i = model.index(p[0], p[1], p[2]);
        let cur = model.parts[part].voxels[i];
        let next = rule.pick(model, &mut shades, cur, p, seed)?;
        if cur != next {
            model.parts[part].voxels[i] = next;
            n += 1;
        }
    }
    Ok(n)
}

/// A short summary of a model for an agent: the box, the palette, each part's voxels and
/// extent, the points.
pub fn summary(model: &Model) -> String {
    let m = model;
    let metres = |v: u32| v as f32 * m.voxel_size;
    let mut s = format!(
        "{}: {}×{}×{} voxels of {} m ({:.2}×{:.2}×{:.2} m; x right, y up, z towards the front).\n",
        m.name,
        m.size[0],
        m.size[1],
        m.size[2],
        m.voxel_size,
        metres(m.size[0]),
        metres(m.size[1]),
        metres(m.size[2])
    );
    let pal: Vec<String> = m
        .palette
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let kind = match c.kind {
                crate::model::Kind::Solid => String::new(),
                crate::model::Kind::Glass => " glass".into(),
                crate::model::Kind::Emissive { .. } => " glowing".into(),
            };
            format!("{} {} {}{}", i + 1, c.name, crate::model::color_hex(c.color), kind)
        })
        .collect();
    s.push_str(&format!("Palette: {}.\n", if pal.is_empty() { "empty".to_string() } else { pal.join(", ") }));
    let counts = m.counts();
    for (i, p) in m.parts.iter().enumerate() {
        let extent = match m.bounds(i) {
            Some((lo, hi)) => format!("from {:?} to {:?}", lo, hi),
            None => "empty".into(),
        };
        let parent = p.parent.map(|j| format!(", child of {}", m.parts[j].name)).unwrap_or_default();
        s.push_str(&format!("Part {}: {} voxels, {extent}, pivot {:?}{parent}.\n", p.name, counts[i], p.pivot));
    }
    if !m.points.is_empty() {
        let pts: Vec<String> = m.points.iter().map(|(k, p)| format!("{k} {:?}", p.at)).collect();
        s.push_str(&format!("Points: {}.\n", pts.join(", ")));
    }
    s
}

/// The ops as JSON for a test or an example.
pub fn example_ops() -> Value {
    json!([
        { "op": "add", "shape": "box", "from": [0, 0, 0], "to": [15, 1, 15], "color": "#6b4a2b" },
        { "op": "add", "shape": "cylinder", "base": [8, 2, 8], "height": 10, "radius": 5, "color": "#8a8a8a", "hollow": 1 },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        Model::new("t", 0.0625, [32, 32, 32]).unwrap()
    }

    #[test]
    fn box_corners_are_inclusive() {
        let mut m = model();
        let r = apply(&mut m, &[json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [3, 1, 2], "color": "#ff0000" })]).unwrap();
        assert_eq!(r.changed, 4 * 2 * 3);
        assert_eq!(m.bounds(0), Some(([0, 0, 0], [3, 1, 2])));
    }

    #[test]
    fn subtract_and_paint() {
        let mut m = model();
        apply(
            &mut m,
            &[
                json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [9, 9, 9], "color": "#ffffff" }),
                json!({ "op": "subtract", "shape": "box", "from": [0, 0, 0], "to": [4, 9, 9] }),
                json!({ "op": "paint", "shape": "box", "from": [0, 0, 0], "to": [31, 0, 31], "color": "#000000" }),
            ],
        )
        .unwrap();
        assert_eq!(m.counts()[0], 5 * 10 * 10);
        assert_eq!(m.get(0, 6, 0, 3), 2, "the floor row is painted black");
        assert_eq!(m.get(0, 2, 0, 3), 0, "paint never fills empty voxels");
    }

    #[test]
    fn sphere_is_round_and_hollow_is_thin() {
        let mut m = model();
        apply(&mut m, &[json!({ "op": "add", "shape": "sphere", "center": [16, 16, 16], "radius": 8, "color": "#ffffff" })]).unwrap();
        let solid = m.counts()[0] as f32;
        let ideal = 4.0 / 3.0 * std::f32::consts::PI * 512.0;
        assert!((solid - ideal).abs() / ideal < 0.05, "{solid} vs {ideal}");
        let mut h = model();
        apply(&mut h, &[json!({ "op": "add", "shape": "sphere", "center": [16, 16, 16], "radius": 8, "color": "#ffffff", "hollow": 1 })]).unwrap();
        assert!(h.counts()[0] < m.counts()[0] / 2);
        assert_eq!(h.get(0, 16, 16, 16), 0, "the middle is empty");
    }

    #[test]
    fn mirror_copies_across_the_box() {
        let mut m = model();
        apply(&mut m, &[json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [1, 0, 0], "color": "#ffffff", "mirror": "x" })]).unwrap();
        assert_eq!(m.get(0, 31, 0, 0), 1);
        assert_eq!(m.get(0, 30, 0, 0), 1);
        assert_eq!(m.counts()[0], 4);
    }

    #[test]
    fn cone_tapers_and_lathe_spins() {
        let mut m = model();
        apply(&mut m, &[json!({ "op": "add", "shape": "cone", "base": [16, 0, 16], "height": 10, "radius": 6, "color": "#ffffff" })]).unwrap();
        assert!(m.get(0, 20, 0, 16) != 0 && m.get(0, 20, 9, 16) == 0);
        let mut l = model();
        apply(&mut l, &[json!({ "op": "add", "shape": "lathe", "base": [16, 0, 16], "profile": [[0, 0], [6, 0], [6, 4], [2, 8], [0, 8]], "color": "#ffffff" })]).unwrap();
        assert!(l.get(0, 21, 1, 16) != 0, "wide at the bottom");
        assert!(l.get(0, 21, 7, 16) == 0, "narrow at the top");
    }

    #[test]
    fn parts_points_and_errors() {
        let mut m = model();
        apply(
            &mut m,
            &[
                json!({ "op": "part", "name": "lid", "pivot": [0, 10, 0] }),
                json!({ "op": "add", "shape": "box", "from": [0, 10, 0], "to": [5, 10, 5], "color": "#ffffff", "part": "lid" }),
                json!({ "op": "point", "name": "hinge", "at": [0, 10, 0], "part": "lid" }),
            ],
        )
        .unwrap();
        assert_eq!(m.parts.len(), 2);
        assert_eq!(m.parts[1].parent, Some(0));
        assert_eq!(m.counts(), vec![0, 36]);
        let err = apply(&mut m, &[json!({ "op": "add", "shape": "blob" })]).unwrap_err();
        assert!(err.starts_with("op 1"), "{err}");
    }

    #[test]
    fn copy_turns_a_quarter() {
        let mut m = model();
        apply(
            &mut m,
            &[
                json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [3, 0, 0], "color": "#ffffff" }),
                json!({ "op": "copy", "from": [0, 0, 0], "to": [3, 0, 0], "at": [10, 0, 10], "turn": 1 }),
            ],
        )
        .unwrap();
        assert_eq!(m.bounds(0), Some(([0, 0, 0], [10, 0, 13])));
        assert_eq!(m.get(0, 10, 0, 13), 1);
    }
}
