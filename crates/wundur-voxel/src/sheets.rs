//! Block sheets: a model's visible surfaces as few, large quads.
//!
//! For each direction and each plane, the voxel faces that show are covered with rectangles.
//! In [`Mode::Sheets`] the rectangles ignore colour (they follow the shape) and each gets a
//! patch of a texture atlas holding its voxels' colours, with a pixel of padding so patches
//! don't bleed into each other. In [`Mode::Palette`] only faces of one colour merge, and every
//! quad points at its colour in a one-row palette texture. Where a quad's edge meets the
//! corners of smaller quads, those corners are added to its edge (it is then drawn as a fan
//! from its middle), so no cracks show between them.

use std::collections::HashMap;

use image::{Rgba, RgbaImage};

use crate::model::{Kind, Model};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Sheets,
    Palette,
}

/// What to do where a quad's edge meets the corners of smaller quads (a T-junction).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Seams {
    /// Add those corners to its edge, so no hairline cracks can show (one more triangle each).
    #[default]
    Closed,
    /// Leave them: two triangles a quad, but some engines show hairline cracks or sparkles
    /// along those edges, mostly at a distance.
    Open,
}

/// Largest atlas side, in pixels.
pub const MAX_ATLAS: u32 = 8192;
const PAD: u32 = 1;

/// Triangles of one kind of surface (solid or see-through) of one part.
#[derive(Clone, Debug, Default)]
pub struct Prim {
    /// Metres, relative to the part's pivot.
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct PartMesh {
    pub solid: Prim,
    pub glass: Prim,
}

/// What the export draws from: a mesh per part and the textures they share.
pub struct Baked {
    pub parts: Vec<PartMesh>,
    pub base: RgbaImage,
    /// Glow colours, when anything glows.
    pub emissive: Option<RgbaImage>,
    /// glTF's metallic-roughness texture (roughness in green), when roughness varies.
    pub roughness: Option<RgbaImage>,
    /// The roughness of every colour, when it doesn't vary.
    pub roughness_all: f32,
    pub quads: usize,
    /// Triangles added to close seams (0 with [`Seams::Open`]).
    pub seam_triangles: usize,
}

/// One rectangle of faces before it is placed in the atlas.
struct Quad {
    axis: usize,
    positive: bool,
    /// The plane, in voxels along `axis`.
    plane: i32,
    /// Corners in the two axes across (`across(axis)`), voxel units, `u0 < u1`, `v0 < v1`.
    u0: i32,
    v0: i32,
    u1: i32,
    v1: i32,
    glass: bool,
    /// Sheets: palette index per voxel, `(u1-u0) × (v1-v0)`, u fastest. Palette: one entry.
    colours: Vec<u8>,
    /// Where its patch sits in the atlas (pixels, its padding included).
    at: (u32, u32),
}

fn across(a: usize) -> (usize, usize) {
    ((a + 1) % 3, (a + 2) % 3)
}

fn is_glass(m: &Model, c: u8) -> bool {
    m.material(c).is_some_and(|m| m.is_glass())
}

/// The visible faces of one part as quads.
fn quads(m: &Model, part: usize, mode: Mode) -> Vec<Quad> {
    let size = m.size.map(|s| s as i32);
    let mut out = Vec::new();
    for axis in 0..3 {
        let (u, v) = across(axis);
        let (su, sv) = (size[u] as usize, size[v] as usize);
        for positive in [true, false] {
            let step = if positive { 1 } else { -1 };
            let mut key = vec![0u16; su * sv];
            let mut col = vec![0u8; su * sv];
            for k in 0..size[axis] {
                key.fill(0);
                for b in 0..size[v] {
                    for a in 0..size[u] {
                        let mut p = [0; 3];
                        p[axis] = k;
                        p[u] = a;
                        p[v] = b;
                        let c = m.get(part, p[0], p[1], p[2]);
                        if c == 0 {
                            continue;
                        }
                        let mut q = p;
                        q[axis] += step;
                        let n = m.get(part, q[0], q[1], q[2]);
                        if n != 0 && !(is_glass(m, n) && n != c) {
                            continue;
                        }
                        let i = b as usize * su + a as usize;
                        col[i] = c;
                        key[i] = match mode {
                            Mode::Sheets => 1 + is_glass(m, c) as u16,
                            Mode::Palette => c as u16,
                        };
                    }
                }
                let plane = k + positive as i32;
                for (a0, b0, w, h) in best_rectangles(&key, su, sv) {
                    let glass = is_glass(m, col[b0 * su + a0]);
                    let colours = match mode {
                        Mode::Palette => vec![col[b0 * su + a0]],
                        Mode::Sheets => {
                            let mut c = Vec::with_capacity(w * h);
                            for j in 0..h {
                                c.extend_from_slice(&col[(b0 + j) * su + a0..(b0 + j) * su + a0 + w]);
                            }
                            c
                        }
                    };
                    out.push(Quad { axis, positive, plane, u0: a0 as i32, v0: b0 as i32, u1: (a0 + w) as i32, v1: (b0 + h) as i32, glass, colours, at: (0, 0) });
                }
            }
        }
    }
    out
}

/// [`rectangles`] scanning along rows and along columns; whichever needs fewer.
fn best_rectangles(key: &[u16], w: usize, h: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut rows = key.to_vec();
    let by_rows = rectangles(&mut rows, w, h);
    let mut cols = vec![0u16; w * h];
    for b in 0..h {
        for a in 0..w {
            cols[a * h + b] = key[b * w + a];
        }
    }
    let by_cols = rectangles(&mut cols, h, w);
    if by_cols.len() < by_rows.len() { by_cols.into_iter().map(|(b, a, rh, rw)| (a, b, rw, rh)).collect() } else { by_rows }
}

/// Cover the non-zero cells of `key` (`w × h`, row by row) with rectangles of one key each:
/// grow along a row, then down while the whole run matches. Clears what it covers.
fn rectangles(key: &mut [u16], w: usize, h: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut out = Vec::new();
    for b in 0..h {
        let mut a = 0;
        while a < w {
            let k = key[b * w + a];
            if k == 0 {
                a += 1;
                continue;
            }
            let mut rw = 1;
            while a + rw < w && key[b * w + a + rw] == k {
                rw += 1;
            }
            let mut rh = 1;
            'down: while b + rh < h {
                for i in 0..rw {
                    if key[(b + rh) * w + a + i] != k {
                        break 'down;
                    }
                }
                rh += 1;
            }
            for j in 0..rh {
                key[(b + j) * w + a..(b + j) * w + a + rw].fill(0);
            }
            out.push((a, b, rw, rh));
            a += rw;
        }
    }
    out
}

/// Shelf-pack patches of the given sizes; their places and the atlas size (powers of two).
/// Patch places, then the atlas width and height.
type Packed = (Vec<(u32, u32)>, u32, u32);

fn pack(sizes: &[(u32, u32)]) -> Result<Packed, String> {
    if sizes.is_empty() {
        return Ok((Vec::new(), 1, 1));
    }
    let area: u64 = sizes.iter().map(|&(w, h)| w as u64 * h as u64).sum();
    let widest = sizes.iter().map(|s| s.0).max().unwrap_or(1);
    let mut width = ((area as f64 * 1.15).sqrt().ceil() as u32).max(widest).next_power_of_two();
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(sizes[i].1), std::cmp::Reverse(sizes[i].0)));
    loop {
        let mut at = vec![(0, 0); sizes.len()];
        let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
        for &i in &order {
            let (w, h) = sizes[i];
            if x + w > width {
                x = 0;
                y += shelf;
                shelf = 0;
            }
            at[i] = (x, y);
            x += w;
            shelf = shelf.max(h);
        }
        let height = (y + shelf).next_power_of_two();
        if height <= width || width >= MAX_ATLAS {
            if width > MAX_ATLAS || height > MAX_ATLAS {
                return Err(format!("the surfaces need a texture larger than {MAX_ATLAS}×{MAX_ATLAS}: use a lower texel or the palette mode"));
            }
            return Ok((at, width, height));
        }
        width *= 2;
    }
}

/// Bake every part of `m`. `texel` is pixels per voxel side in sheets mode (1 to 8).
pub fn bake(m: &Model, mode: Mode, texel: u32, seams: Seams) -> Result<Baked, String> {
    let t = texel.clamp(1, 8);
    let mut per_part: Vec<Vec<Quad>> = (0..m.parts.len()).map(|p| quads(m, p, mode)).collect();
    let palette_w = (m.palette.len().max(1) as u32).next_power_of_two();
    let (aw, ah) = match mode {
        Mode::Palette => (palette_w, 1),
        Mode::Sheets => {
            let sizes: Vec<(u32, u32)> = per_part.iter().flatten().map(|q| ((q.u1 - q.u0) as u32 * t + 2 * PAD, (q.v1 - q.v0) as u32 * t + 2 * PAD)).collect();
            let (places, w, h) = pack(&sizes)?;
            for (q, at) in per_part.iter_mut().flatten().zip(places) {
                q.at = at;
            }
            (w, h)
        }
    };

    let used: Vec<u8> = {
        let mut seen = [false; 256];
        for p in &m.parts {
            for &v in &p.voxels {
                seen[v as usize] = true;
            }
        }
        (1..=255u8).filter(|&i| seen[i as usize] && m.material(i).is_some()).collect()
    };
    let glows = used.iter().any(|&i| matches!(m.material(i).map(|c| c.kind), Some(Kind::Emissive { .. })));
    let roughs: Vec<f32> = used.iter().filter_map(|&i| m.material(i).map(|c| c.roughness)).collect();
    let rough_varies = roughs.windows(2).any(|w| (w[0] - w[1]).abs() > 0.01);
    let roughness_all = roughs.first().copied().unwrap_or(0.8);

    let base_px = |c: u8| m.material(c).map(|c| Rgba(c.color)).unwrap_or(Rgba([255, 0, 255, 255]));
    let glow_px = |c: u8| match m.material(c) {
        Some(mat) => match mat.kind {
            Kind::Emissive { strength } => {
                let s = strength.min(1.0);
                Rgba([(mat.color[0] as f32 * s) as u8, (mat.color[1] as f32 * s) as u8, (mat.color[2] as f32 * s) as u8, 255])
            }
            _ => Rgba([0, 0, 0, 255]),
        },
        None => Rgba([0, 0, 0, 255]),
    };
    let rough_px = |c: u8| Rgba([255, (m.material(c).map(|c| c.roughness).unwrap_or(0.8) * 255.0).round() as u8, 0, 255]);

    let mut base = RgbaImage::from_pixel(aw, ah, Rgba([0, 0, 0, 0]));
    let mut emissive = glows.then(|| RgbaImage::from_pixel(aw, ah, Rgba([0, 0, 0, 255])));
    let mut roughness = rough_varies.then(|| RgbaImage::from_pixel(aw, ah, Rgba([255, 204, 0, 255])));
    match mode {
        Mode::Palette => {
            for i in 0..m.palette.len() as u32 {
                let c = i as u8 + 1;
                base.put_pixel(i, 0, base_px(c));
                if let Some(e) = emissive.as_mut() {
                    e.put_pixel(i, 0, glow_px(c));
                }
                if let Some(r) = roughness.as_mut() {
                    r.put_pixel(i, 0, rough_px(c));
                }
            }
        }
        Mode::Sheets => {
            for q in per_part.iter().flatten() {
                let (w, h) = ((q.u1 - q.u0) as u32, (q.v1 - q.v0) as u32);
                let (pw, ph) = (w * t + 2 * PAD, h * t + 2 * PAD);
                for py in 0..ph {
                    for px in 0..pw {
                        // Padding repeats the edge voxels.
                        let i = (px.saturating_sub(PAD) / t).min(w - 1);
                        let j = (py.saturating_sub(PAD) / t).min(h - 1);
                        let c = q.colours[(j * w + i) as usize];
                        let (x, y) = (q.at.0 + px, q.at.1 + py);
                        base.put_pixel(x, y, base_px(c));
                        if let Some(e) = emissive.as_mut() {
                            e.put_pixel(x, y, glow_px(c));
                        }
                        if let Some(r) = roughness.as_mut() {
                            r.put_pixel(x, y, rough_px(c));
                        }
                    }
                }
            }
        }
    }

    let mut parts = Vec::new();
    let mut count = 0;
    for (pi, qs) in per_part.iter().enumerate() {
        count += qs.len();
        parts.push(mesh_part(m, pi, qs, mode, t, (aw, ah), seams));
    }
    let tris: usize = parts.iter().map(|p| (p.solid.indices.len() + p.glass.indices.len()) / 3).sum();
    Ok(Baked { parts, base, emissive, roughness, roughness_all, quads: count, seam_triangles: tris.saturating_sub(2 * count) })
}

/// Metres of a voxel-space point, relative to a part's pivot: the box is centred on x and
/// z and stands on y = 0.
pub fn to_metres(m: &Model, p: [f32; 3], pivot: [f32; 3]) -> [f32; 3] {
    let s = m.voxel_size;
    [(p[0] - pivot[0]) * s, (p[1] - pivot[1]) * s, (p[2] - pivot[2]) * s]
}

/// Where a voxel-space point lands in the model, in metres (the box centred on x and z,
/// standing on y = 0).
pub fn world_metres(m: &Model, p: [f32; 3]) -> [f32; 3] {
    to_metres(m, p, m.floor_centre())
}

fn mesh_part(m: &Model, part: usize, qs: &[Quad], mode: Mode, t: u32, (aw, ah): (u32, u32), seams: Seams) -> PartMesh {
    // Every corner of every quad, by the line it lies on: (axis of the line, the other two
    // coordinates) -> positions along it.
    let mut lines: HashMap<(usize, i32, i32), Vec<i32>> = HashMap::new();
    let corner = |q: &Quad, a: i32, b: i32| {
        let (u, v) = across(q.axis);
        let mut p = [0; 3];
        p[q.axis] = q.plane;
        p[u] = a;
        p[v] = b;
        p
    };
    for q in qs {
        for (a, b) in [(q.u0, q.v0), (q.u1, q.v0), (q.u1, q.v1), (q.u0, q.v1)] {
            let p = corner(q, a, b);
            // Only along the quad's own edges (its two axes): a corner only touching a line at
            // a point shares no edge with what lies along it, so no crack can open there.
            let (qu, qv) = across(q.axis);
            for axis in [qu, qv] {
                let (x, y) = across(axis);
                lines.entry((axis, p[x], p[y])).or_default().push(p[axis]);
            }
        }
    }
    for v in lines.values_mut() {
        v.sort_unstable();
        v.dedup();
    }
    let pivot = m.parts[part].pivot;
    let mut out = PartMesh::default();
    for q in qs {
        let (u, v) = across(q.axis);
        // The outline, counter-clockwise seen from outside.
        let ring: [(i32, i32); 4] = if q.positive { [(q.u0, q.v0), (q.u1, q.v0), (q.u1, q.v1), (q.u0, q.v1)] } else { [(q.u0, q.v0), (q.u0, q.v1), (q.u1, q.v1), (q.u1, q.v0)] };
        let mut outline: Vec<(i32, i32)> = Vec::with_capacity(8);
        for i in 0..4 {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            outline.push(a);
            if seams == Seams::Open {
                continue;
            }
            let (pa, pb) = (corner(q, a.0, a.1), corner(q, b.0, b.1));
            let along = if a.0 != b.0 { u } else { v };
            let (x, y) = across(along);
            if let Some(stops) = lines.get(&(along, pa[x], pa[y])) {
                let (lo, hi) = (pa[along].min(pb[along]), pa[along].max(pb[along]));
                let mut mid: Vec<i32> = stops.iter().copied().filter(|&s| s > lo && s < hi).collect();
                if pa[along] > pb[along] {
                    mid.reverse();
                }
                for s in mid {
                    outline.push(if along == u { (s, a.1) } else { (a.0, s) });
                }
            }
        }
        let prim = if q.glass { &mut out.glass } else { &mut out.solid };
        let mut normal = [0.0; 3];
        normal[q.axis] = if q.positive { 1.0 } else { -1.0 };
        let uv = |a: f32, b: f32| -> [f32; 2] {
            match mode {
                Mode::Palette => [((q.colours[0] as f32 - 1.0) + 0.5) / aw as f32, 0.5],
                Mode::Sheets => {
                    let x = q.at.0 as f32 + PAD as f32 + (a - q.u0 as f32) * t as f32;
                    let y = q.at.1 as f32 + PAD as f32 + (b - q.v0 as f32) * t as f32;
                    [x / aw as f32, y / ah as f32]
                }
            }
        };
        let pos = |a: f32, b: f32| -> [f32; 3] {
            let mut p = [0.0; 3];
            p[q.axis] = q.plane as f32;
            p[u] = a;
            p[v] = b;
            to_metres(m, p, pivot)
        };
        let first = prim.positions.len() as u32;
        let mut push = |a: f32, b: f32| {
            prim.positions.push(pos(a, b));
            prim.normals.push(normal);
            prim.uvs.push(uv(a, b));
        };
        if outline.len() == 4 {
            for &(a, b) in &outline {
                push(a as f32, b as f32);
            }
            prim.indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
        } else if let Some(tris) = clip_ears(&outline) {
            // Cut from the corners: n - 2 triangles for n outline points, no extra vertex.
            for &(a, b) in &outline {
                push(a as f32, b as f32);
            }
            for t in tris {
                prim.indices.extend_from_slice(&[first + t[0] as u32, first + t[1] as u32, first + t[2] as u32]);
            }
        } else {
            // A fan from the middle (never needed for a rectangle, kept as a safe fallback).
            let (ca, cb) = ((q.u0 + q.u1) as f32 / 2.0, (q.v0 + q.v1) as f32 / 2.0);
            push(ca, cb);
            for &(a, b) in &outline {
                push(a as f32, b as f32);
            }
            let n = outline.len() as u32;
            for i in 0..n {
                prim.indices.extend_from_slice(&[first, first + 1 + i, first + 1 + (i + 1) % n]);
            }
        }
    }
    out
}

/// Triangulate a convex outline whose points may lie along its edges (a rectangle with extra
/// edge points): `n - 2` triangles, none of them flat, in the outline's own turning order.
/// `None` when it can't (it always can for a rectangle).
fn clip_ears(pts: &[(i32, i32)]) -> Option<Vec<[usize; 3]>> {
    let cross = |a: usize, b: usize, c: usize| -> i64 {
        let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
        (pb.0 - pa.0) as i64 * (pc.1 - pb.1) as i64 - (pb.1 - pa.1) as i64 * (pc.0 - pb.0) as i64
    };
    let mut ring: Vec<usize> = (0..pts.len()).collect();
    let mut out = Vec::with_capacity(pts.len().saturating_sub(2));
    let strict = |ring: &[usize], k: usize| -> bool {
        let n = ring.len();
        cross(ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]) != 0
    };
    while ring.len() > 3 {
        let n = ring.len();
        let count = (0..n).filter(|&k| strict(&ring, k)).count();
        let mut picked = None;
        for k in 0..n {
            if !strict(&ring, k) {
                continue;
            }
            // What the two neighbours become once k is gone; the rest must keep a shape.
            let (p, nx) = ((k + n - 1) % n, (k + 1) % n);
            let mut rest = ring.clone();
            rest.remove(k);
            let m = rest.len();
            let (rp, rn) = (if p > k { p - 1 } else { p }, if nx > k { nx - 1 } else { nx });
            let after = count - 1 - strict(&ring, p) as usize - strict(&ring, nx) as usize + strict(&rest, rp % m) as usize + strict(&rest, rn % m) as usize;
            if after >= 3 {
                picked = Some(k);
                break;
            }
        }
        let k = picked?;
        out.push([ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]]);
        ring.remove(k);
    }
    if cross(ring[0], ring[1], ring[2]) == 0 {
        return None;
    }
    out.push([ring[0], ring[1], ring[2]]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::apply;

    #[test]
    fn ears_give_n_minus_two_triangles() {
        // A rectangle with one point on its bottom edge: 3 triangles, not a 5-triangle fan.
        let t = clip_ears(&[(0, 0), (2, 0), (4, 0), (4, 3), (0, 3)]).unwrap();
        assert_eq!(t.len(), 3);
        // Points on every edge.
        let pts = [(0, 0), (1, 0), (3, 0), (4, 0), (4, 1), (4, 3), (2, 3), (0, 3), (0, 2)];
        let t = clip_ears(&pts).unwrap();
        assert_eq!(t.len(), pts.len() - 2);
        let area: i64 = t.iter().map(|&[a, b, c]| (pts[b].0 - pts[a].0) as i64 * (pts[c].1 - pts[a].1) as i64 - (pts[b].1 - pts[a].1) as i64 * (pts[c].0 - pts[a].0) as i64).sum();
        assert_eq!(area, 2 * 12, "the triangles cover the rectangle exactly, all one way round");
    }
    use serde_json::json;

    fn tris(b: &Baked) -> usize {
        b.parts.iter().map(|p| (p.solid.indices.len() + p.glass.indices.len()) / 3).sum()
    }

    #[test]
    fn a_painted_box_is_twelve_triangles() {
        let mut m = Model::new("crate", 0.0625, [16, 16, 16]).unwrap();
        apply(
            &mut m,
            &[
                json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [15, 15, 15], "color": "#8a5a2b" }),
                json!({ "op": "paint", "shape": "box", "from": [0, 0, 0], "to": [15, 15, 0], "color": "#222222" }),
                json!({ "op": "paint", "shape": "line", "from": [0, 0, 15], "to": [15, 15, 15], "color": "#eeeeee" }),
            ],
        )
        .unwrap();
        let sheets = bake(&m, Mode::Sheets, 1, Seams::Closed).unwrap();
        assert_eq!(tris(&sheets), 12, "colour doesn't split sheets");
        let palette = bake(&m, Mode::Palette, 1, Seams::Closed).unwrap();
        assert!(tris(&palette) > 12, "palette mode splits by colour");
    }

    #[test]
    fn hidden_faces_are_dropped_and_glass_shows_what_is_behind() {
        let mut m = Model::new("g", 0.1, [4, 4, 4]).unwrap();
        apply(
            &mut m,
            &[
                json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [1, 0, 0], "color": "#ffffff" }),
                json!({ "op": "add", "shape": "box", "from": [2, 0, 0], "to": [2, 0, 0], "color": "#88ccff80" }),
            ],
        )
        .unwrap();
        let b = bake(&m, Mode::Sheets, 1, Seams::Closed).unwrap();
        // Solid 2×1×1 bar: 6 faces, the +x end against glass still shows. Glass cube: its
        // -x face touches the solid and is hidden, so 5.
        assert_eq!(b.parts[0].solid.indices.len() / 6, 6);
        assert!(b.parts[0].glass.indices.len() / 3 >= 10);
    }

    #[test]
    fn t_junctions_get_edge_points() {
        // A slab with a bump: the slab's top is split around the bump, and the bump's sides
        // meet the slab's top along edges whose corners land on the slab quads' edges.
        let mut m = Model::new("t", 0.1, [8, 8, 8]).unwrap();
        apply(
            &mut m,
            &[
                json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [7, 0, 7], "color": "#ffffff" }),
                json!({ "op": "add", "shape": "box", "from": [3, 1, 3], "to": [4, 1, 4], "color": "#ffffff" }),
            ],
        )
        .unwrap();
        let b = bake(&m, Mode::Sheets, 1, Seams::Closed).unwrap();
        // The slab's long side faces get the corners of... nothing; but the top pieces share
        // edges with each other at different lengths, so some quads are fans.
        let p = &b.parts[0].solid;
        assert!(p.indices.len() / 3 > 2 * b.quads, "some quads got edge points");
        // Every triangle has area (no slivers).
        for t in p.indices.chunks(3) {
            let [a, b2, c] = [p.positions[t[0] as usize], p.positions[t[1] as usize], p.positions[t[2] as usize]];
            let e1 = [b2[0] - a[0], b2[1] - a[1], b2[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cr = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            assert!(cr.iter().map(|x| x * x).sum::<f32>() > 1e-10);
        }
    }

    #[test]
    fn winding_faces_outward() {
        let mut m = Model::new("w", 1.0, [1, 1, 1]).unwrap();
        apply(&mut m, &[json!({ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [0, 0, 0], "color": "#ffffff" })]).unwrap();
        let b = bake(&m, Mode::Sheets, 1, Seams::Closed).unwrap();
        let p = &b.parts[0].solid;
        for (t, n) in p.indices.chunks(3).map(|t| (t, p.normals[t[0] as usize])) {
            let [a, b2, c] = [p.positions[t[0] as usize], p.positions[t[1] as usize], p.positions[t[2] as usize]];
            let e1 = [b2[0] - a[0], b2[1] - a[1], b2[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cr = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            assert!(cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2] > 0.0, "triangle {t:?} faces inward");
        }
    }
}
