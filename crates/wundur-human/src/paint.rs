//! What makes a character look drawn: their shape painted into their pictures as an artist
//! would, ink where lines go, and a dark shell that shows as an outline.

use std::collections::HashMap;

use wundur_render::glam::{Vec2, Vec3};

/// Skin in shade goes warmer as it darkens, never grey and never red.
const SHADE: [f32; 3] = [0.68, 0.605, 0.49];
/// The same on cloth and hair.
const CLOTH_SHADE: [f32; 3] = [0.68, 0.56, 0.5];
const LIGHT: [f32; 3] = [1.1, 1.07, 1.02];
/// Not quite black, and warm.
pub const INK: [f32; 3] = [26.0, 20.0, 21.0];

/// How a shape would be shaded by hand, for each of `pos`: above zero where it stands out and
/// faces up, below in hollows and on undersides. Made of the shape alone, so it suits any light.
pub fn form(pos: &[Vec3], tris: &[[usize; 3]]) -> Vec<f32> {
    let mut near: Vec<Vec<usize>> = vec![vec![]; pos.len()];
    let mut nrm = vec![Vec3::ZERO; pos.len()];
    for t in tris {
        let x = (pos[t[1]] - pos[t[0]]).cross(pos[t[2]] - pos[t[0]]);
        for i in 0..3 {
            nrm[t[i]] += x;
            near[t[i]].extend([t[(i + 1) % 3], t[(i + 2) % 3]]);
        }
    }
    near.iter_mut().for_each(|n| {
        n.sort_unstable();
        n.dedup();
    });
    let around = |v: &[Vec3]| -> Vec<Vec3> { near.iter().zip(v).map(|(n, p)| if n.is_empty() { *p } else { (n.iter().map(|i| v[*i]).sum::<Vec3>() / n.len() as f32).lerp(*p, 0.3) }).collect() };
    let nrm: Vec<Vec3> = nrm.iter().map(|n| n.normalize_or_zero()).collect();
    // How far it stands out from itself smoothed, small shapes and large ones.
    let (mut smooth, mut out) = (pos.to_vec(), vec![0.0; pos.len()]);
    for (rounds, deep) in [(6, 0.0016), (34, 0.007)] {
        (0..rounds).for_each(|_| smooth = around(&smooth));
        for i in 0..pos.len() {
            out[i] += ((pos[i] - smooth[i]).dot(nrm[i]) / deep).clamp(-1.0, 1.0) * 0.5;
        }
    }
    let mut broad = nrm;
    (0..3).for_each(|_| broad = around(&broad));
    for (o, n) in out.iter_mut().zip(&broad) {
        *o += if n.y < 0.0 { n.y * 0.75 } else { n.y * 0.25 };
    }
    // Soft, as a brush is.
    for _ in 0..3 {
        out = near.iter().zip(&out).map(|(n, v)| if n.is_empty() { *v } else { v * 0.4 + 0.6 * n.iter().map(|i| out[*i]).sum::<f32>() / n.len() as f32 }).collect();
    }
    out.iter().map(|v| v.clamp(-1.0, 1.0)).collect()
}

/// A value for each vertex laid out as a picture `n` wide, its edges carried a little way over.
/// Nothing where no triangle is.
pub fn spread(uv: &[Vec2], indices: &[u32], values: &[f32], n: usize) -> Vec<f32> {
    let mut out = vec![f32::NAN; n * n];
    for t in indices.as_chunks::<3>().0 {
        let t = t.map(|i| i as usize);
        // A piece that tiles is drawn on its first tile.
        let base = ((uv[t[0]] + uv[t[1]] + uv[t[2]]) / 3.0).floor();
        let p = t.map(|i| (uv[i] - base) * n as f32);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        let last = n as f32 - 1.0;
        for y in lo.y.clamp(0.0, last) as usize..=hi.y.clamp(0.0, last) as usize {
            for x in lo.x.clamp(0.0, last) as usize..=hi.x.clamp(0.0, last) as usize {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
                if k.iter().all(|v| *v >= -0.001) {
                    out[y * n + x] = (0..3).map(|i| values[t[i]] * k[i]).sum();
                }
            }
        }
    }
    for _ in 0..4 {
        let was = out.clone();
        for y in 0..n {
            for x in 0..n {
                if was[y * n + x].is_nan() {
                    let next = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
                    let (sum, many) = next.iter().filter(|(x, y)| *x < n && *y < n).map(|(x, y)| was[y * n + x]).filter(|v| !v.is_nan()).fold((0.0, 0), |(s, c), v| (s + v, c + 1));
                    if many > 0 {
                        out[y * n + x] = sum / many as f32;
                    }
                }
            }
        }
    }
    out.iter_mut().filter(|v| v.is_nan()).for_each(|v| *v = 0.0);
    out
}

/// What [`form`] leaves of red, green and blue.
pub fn shaded(form: f32, amount: f32, skin: bool) -> [f32; 3] {
    let k = form.abs() * amount;
    std::array::from_fn(|c| 1.0 + (if form < 0.0 { if skin { SHADE[c] } else { CLOTH_SHADE[c] } } else { LIGHT[c] } - 1.0) * k)
}

/// The edges only one triangle has (hems, cuffs, collars): its two vertices, then the triangle's third.
pub fn hems(verts: &[usize], indices: &[u32]) -> Vec<[u32; 3]> {
    let mut edges: HashMap<(usize, usize), (usize, [u32; 3])> = HashMap::new();
    for t in indices.as_chunks::<3>().0 {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (x, y) = (verts[a as usize], verts[b as usize]);
            if x == y {
                continue;
            }
            edges.entry((x.min(y), x.max(y))).or_insert((0, [a, b, t[(i + 2) % 3]])).0 += 1;
        }
    }
    let mut out: Vec<_> = edges.into_values().filter(|e| e.0 == 1).map(|e| e.1).collect();
    out.sort_unstable();
    out
}

/// How much ink is on each texel of a picture `n` wide, for lines between two vertices,
/// each as many texels wide as it says.
pub fn lines(uv: &[Vec2], of: &[([u32; 2], f32)], n: usize) -> Vec<f32> {
    let mut out = vec![0f32; n * n];
    for ([a, b], wide) in of {
        let wide = *wide;
        let base = ((uv[*a as usize] + uv[*b as usize]) / 2.0).floor();
        let (a, b) = ((uv[*a as usize] - base) * n as f32, (uv[*b as usize] - base) * n as f32);
        let (lo, hi) = (a.min(b) - wide - 1.0, a.max(b) + wide + 1.0);
        let last = n as f32 - 1.0;
        for y in lo.y.clamp(0.0, last) as usize..=hi.y.clamp(0.0, last) as usize {
            for x in lo.x.clamp(0.0, last) as usize..=hi.x.clamp(0.0, last) as usize {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let k = ((q - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                let here = (wide - q.distance(a + (b - a) * k) + 0.5).clamp(0.0, 1.0);
                out[y * n + x] = out[y * n + x].max(here);
            }
        }
    }
    out
}

/// A picture with its grain brushed out and its edges kept: each texel becomes the mean of
/// those round it that are nearly its colour. `px`: RGBA, `n` wide.
pub fn brushed(px: &[u8], n: usize, reach: i32, like: f32) -> Vec<u8> {
    let mut from = px.to_vec();
    // How much a colour this far (squared) from it counts.
    let much: Vec<f32> = (0..=3 * 255 * 255).map(|far| (-(far as f32) / (like * like)).exp()).collect();
    for across in [true, false, true, false] {
        let mut out = from.clone();
        let run = n.div_ceil(12);
        std::thread::scope(|s| {
            for (part, out) in out.chunks_mut(run * n * 4).enumerate() {
                let (from, much) = (&from, &much);
                s.spawn(move || {
                    for (i, o) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let (x, y) = ((i % n) as i32, (part * run + i / n) as i32);
                        let at = |d: i32| {
                            let (x, y) = if across { (x + d, y) } else { (x, y + d) };
                            (y.clamp(0, n as i32 - 1) as usize * n + x.clamp(0, n as i32 - 1) as usize) * 4
                        };
                        let here = at(0);
                        let (mut sum, mut all) = ([0f32; 3], 0f32);
                        for d in -reach..=reach {
                            let j = at(d);
                            let far: i32 = (0..3).map(|c| (from[j + c] as i32 - from[here + c] as i32).pow(2)).sum();
                            let k = much[far as usize];
                            (0..3).for_each(|c| sum[c] += from[j + c] as f32 * k);
                            all += k;
                        }
                        (0..3).for_each(|c| o[c] = (sum[c] / all).round() as u8);
                    }
                });
            }
        });
        from = out;
    }
    from
}
