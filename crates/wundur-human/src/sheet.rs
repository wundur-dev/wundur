//! How the skin's picture is laid out: twice as wide as it is high. On its left the body, where
//! MakeHuman has it; on its right the head alone, upright and with most of the room given to the
//! face, so that a line on a lid is some texels wide. The skin is still one mesh with one picture.

use std::collections::HashMap;
use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::data::Body;

/// How high the picture is, and how wide each half of it.
pub const N: usize = 2048;

/// A part of MakeHuman's layout and where it is on the head's half, from its top left. It is
/// turned a quarter: up on the head was to the left.
struct Patch {
    from: [Vec2; 2],
    to: [Vec2; 2],
    /// The face, wider in the middle.
    face: bool,
}

const PATCHES: [Patch; 4] = [
    Patch { from: [Vec2::new(0.6385, 0.18016), Vec2::new(0.9965, 0.8535)], to: [Vec2::new(0.004, 0.002), Vec2::new(0.996, 0.888)], face: true },
    // The mouth's inside, and the eyes' sockets.
    Patch { from: [Vec2::new(0.753, 0.859), Vec2::new(0.929, 0.993)], to: [Vec2::new(0.010, 0.894), Vec2::new(0.090, 0.996)], face: false },
    Patch { from: [Vec2::new(0.007, 0.362), Vec2::new(0.082, 0.458)], to: [Vec2::new(0.110, 0.894), Vec2::new(0.240, 0.996)], face: false },
    Patch { from: [Vec2::new(0.081, 0.362), Vec2::new(0.156, 0.458)], to: [Vec2::new(0.260, 0.894), Vec2::new(0.390, 0.996)], face: false },
];

/// How much of the head's width lies within a share of it from the middle, both 0 to 1: the
/// face gets more than it had, the ears a little more, and the back of the head, less.
fn wide() -> &'static [f32; 257] {
    static WIDE: OnceLock<[f32; 257]> = OnceLock::new();
    WIDE.get_or_init(|| {
        let mut out = [0.0; 257];
        for i in 0..256 {
            let t = ((i as f32 + 0.5) / 256.0 - 0.26) / 0.46;
            let t = t.clamp(0.0, 1.0);
            out[i + 1] = out[i] + 1.0 - 0.76 * t * t * (3.0 - 2.0 * t);
        }
        let all = out[256];
        out.map(|v| v / all)
    })
}

fn widened(t: f32) -> f32 {
    let x = (t.abs().min(1.0) * 256.0).min(255.999);
    let w = wide();
    (w[x as usize] + (w[x as usize + 1] - w[x as usize]) * x.fract()) * t.signum()
}

fn narrowed(t: f32) -> f32 {
    let (w, a) = (wide(), t.abs().min(1.0));
    let i = w.partition_point(|v| *v < a).clamp(1, 256);
    ((i - 1) as f32 + (a - w[i - 1]) / (w[i] - w[i - 1])) / 256.0 * t.signum()
}

impl Patch {
    /// From MakeHuman's layout to the head's half.
    fn lay(&self, uv: Vec2) -> Vec2 {
        let s = (uv - self.from[0]) / (self.from[1] - self.from[0]);
        let across = 1.0 - s.y;
        let across = if self.face { 0.5 + 0.5 * widened(across * 2.0 - 1.0) } else { across };
        self.to[0] + Vec2::new(across, s.x) * (self.to[1] - self.to[0])
    }

    /// And back.
    fn back(&self, at: Vec2) -> Vec2 {
        let s = (at - self.to[0]) / (self.to[1] - self.to[0]);
        let across = if self.face { 0.5 + 0.5 * narrowed(s.x * 2.0 - 1.0) } else { s.x };
        self.from[0] + Vec2::new(s.y, 1.0 - across) * (self.from[1] - self.from[0])
    }
}

/// Which patch each of the body's drawn vertices is on (None: the body's half).
fn patches() -> &'static [Option<u8>] {
    static ON: OnceLock<Vec<Option<u8>>> = OnceLock::new();
    ON.get_or_init(|| {
        let body = Body::get();
        let mut root: Vec<usize> = (0..body.verts.len()).collect();
        fn find(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        let skin = &body.parts[0];
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| find(&mut root, i as usize));
            root[t[1]] = t[0];
            let c = find(&mut root, t[2]);
            root[c] = t[0];
        }
        let mut span: HashMap<usize, [Vec2; 2]> = HashMap::new();
        let of: Vec<usize> = (0..root.len()).map(|i| find(&mut root, i)).collect();
        for (r, uv) in of.iter().zip(&body.uv) {
            let s = span.entry(*r).or_insert([Vec2::MAX, Vec2::MIN]);
            *s = [s[0].min(*uv), s[1].max(*uv)];
        }
        let on = |r: &usize| {
            let [lo, hi] = span[r];
            PATCHES.iter().position(|p| lo.cmpge(p.from[0]).all() && hi.cmple(p.from[1]).all()).map(|i| i as u8)
        };
        of.iter().map(on).collect()
    })
}

/// Where each of the body's drawn vertices is on the whole picture.
pub fn uv() -> &'static [Vec2] {
    static UV: OnceLock<Vec<Vec2>> = OnceLock::new();
    UV.get_or_init(|| {
        Body::get().uv.iter().zip(patches()).map(|(uv, on)| match on {
            Some(p) => (PATCHES[*p as usize].lay(*uv) + Vec2::X) * Vec2::new(0.5, 1.0),
            None => *uv * Vec2::new(0.5, 1.0),
        }).collect()
    })
}

/// Where each of the body's drawn vertices is on the head's half; far off it when it isn't.
pub fn head() -> &'static [Vec2] {
    static UV: OnceLock<Vec<Vec2>> = OnceLock::new();
    UV.get_or_init(|| Body::get().uv.iter().zip(patches()).map(|(uv, on)| on.map_or(Vec2::splat(-9.0), |p| PATCHES[p as usize].lay(*uv))).collect())
}

/// Whether a drawn vertex of the skin is on the head's half: all those of the face that lie between
/// the body's own are.
pub fn on_head(vert: usize) -> bool {
    vert >= crate::face::Face::get().own() || patches()[vert].is_some()
}

/// Whether a drawn vertex of the body's own is on the lining of the mouth.
pub fn in_mouth(vert: usize) -> bool {
    let body = Body::get();
    patches()[vert] == Some(1) && body.base[body.verts[vert] as usize].y > 6.0
}

/// The texels of the mouth's lining on a picture `n` high (as large as [`N`] or half that), and how
/// far in they are: 0 at the lips, 1 where next to no light gets.
pub fn throat(n: usize) -> &'static [(usize, f32)] {
    static AT: [OnceLock<Vec<(usize, f32)>>; 2] = [const { OnceLock::new() }; 2];
    AT[usize::from(n != N)].get_or_init(|| {
        let (body, at) = (Body::get(), head());
        let skin = &body.parts[0];
        // From the line on which the lips part, which goes back round the teeth to the corners.
        let line: Vec<Vec3> = (0..=12).map(|k| k as f32 / 12.0).map(|t| Vec3::new(0.25 * t, 6.6 + 0.01 * t, 1.47 - 0.075 * t * t)).collect();
        let deep = |i: usize| {
            let p = body.base[body.verts[i] as usize];
            let p = Vec3::new(p.x.abs(), p.y, p.z);
            crate::hairdo::smooth(0.0, 0.34, line.iter().map(|l| l.distance(p)).fold(f32::MAX, f32::min))
        };
        let mut out = HashMap::new();
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).filter(|t| t.iter().all(|i| in_mouth(*i))) {
            let d = t.map(deep);
            each(t.map(|i| at[i] * n as f32), n, |x, y, k| {
                out.insert(y * n * 2 + n + x, (0..3).map(|i| d[i] * k[i]).sum::<f32>().clamp(0.0, 1.0));
            });
        }
        out.into_iter().collect()
    })
}

/// The texels of a picture `n` high where skin should hardly shine, how far that goes, and how much
/// light is kept from them: where the lips lie against each other, which would shine as a line between
/// them, and on the upper lids, whose fold would as they open wide.
pub fn dull(n: usize) -> &'static [(usize, f32, f32)] {
    static AT: [OnceLock<Vec<(usize, f32, f32)>>; 2] = [const { OnceLock::new() }; 2];
    AT[usize::from(n != N)].get_or_init(|| {
        let (body, at) = (Body::get(), head());
        let skin = &body.parts[0];
        let place = |i: usize| body.base[body.verts[i] as usize];
        let near = |i: usize| {
            let p = place(i);
            patches()[i] == Some(0) && p.z > 0.8 && p.x.abs() < 0.6 && ((p.y - 6.604).abs() < 0.12 || (p.y - 7.35).abs() < 0.15)
        };
        let mut out = HashMap::new();
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).filter(|t| t.iter().all(|i| near(*i))) {
            each(t.map(|i| at[i] * n as f32), n, |x, y, k| {
                let p = (0..3).map(|c| place(t[c]) * k[c]).sum::<Vec3>();
                let lips = crate::hairdo::smooth(0.032, 0.012, (p.y - 6.604).abs()) * crate::hairdo::smooth(0.275, 0.235, p.x.abs());
                let lids = crate::hairdo::smooth(1.15, 0.7, Vec2::new((p.x.abs() - 0.315) / 0.23, (p.y - 7.355) / 0.085).length());
                if lips.max(lids) > 0.0 {
                    out.insert(y * n * 2 + n + x, (lips.max(0.75 * lids), 0.5 * lips));
                }
            });
        }
        out.into_iter().map(|(i, (rough, shut))| (i, rough, shut)).collect()
    })
}

/// Each texel of a triangle on a picture `n` high, and its shares of the corners.
fn each(p: [Vec2; 3], n: usize, mut to: impl FnMut(usize, usize, [f32; 3])) {
    let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
    if area.abs() < 1e-6 {
        return;
    }
    let (lo, hi) = (p[0].min(p[1]).min(p[2]).max(Vec2::ZERO), p[0].max(p[1]).max(p[2]));
    for y in lo.y as usize..=(hi.y as usize).min(n - 1) {
        for x in lo.x as usize..=(hi.x as usize).min(n - 1) {
            let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
            if k.iter().all(|k| *k >= -0.02) {
                to(x, y, k);
            }
        }
    }
}

/// Where a place in MakeHuman's layout is on the head's half (the face's piece of it).
pub fn to_head(uv: Vec2) -> Vec2 {
    PATCHES[0].lay(uv)
}

/// A texel of the head's half on the whole picture.
pub fn texel(i: usize) -> usize {
    i + N * (i / N + 1)
}

/// Where a texel's middle on the head's half was in MakeHuman's layout, 0 to 1.
pub fn from_head(x: usize, y: usize, n: usize) -> Option<Vec2> {
    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / n as f32;
    PATCHES.iter().find(|p| at.cmpge(p.to[0] - 0.002).all() && at.cmple(p.to[1] + 0.002).all()).map(|p| p.back(at))
}

/// A picture in MakeHuman's layout (RGBA, `n` wide) laid out as the skin's is, twice as wide.
/// `turned`: it is a normal map, whose ways turn with it. `none`: where nothing is.
pub fn lay_out(px: &[u8], n: usize, turned: bool, none: [u8; 4]) -> Vec<u8> {
    let mut out = vec![0u8; n * n * 8];
    // Nothing but each half's own pieces: what lay beside them was another's.
    let [body, head] = pieces();
    // Across, a place on the face depends on the column alone, and down on the row alone.
    let run = n.div_ceil(8);
    std::thread::scope(|s| {
        for (part, out) in out.chunks_mut(run * n * 8).enumerate() {
            s.spawn(move || {
                for (row, out) in out.chunks_mut(n * 8).enumerate() {
                    let y = part * run + row;
                    let (left, right) = out.split_at_mut(n * 4);
                    left.copy_from_slice(&px[y * n * 4..(y + 1) * n * 4]);
                    for (x, p) in left.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        if !body[y * G / n * G + x * G / n] {
                            *p = none;
                        }
                    }
                    let columns = columns(n);
                    for (x, p) in right.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let from = if y < (PATCHES[0].to[1].y * n as f32) as usize {
                            let down = ((y as f32 + 0.5) / n as f32 - PATCHES[0].to[0].y) / (PATCHES[0].to[1].y - PATCHES[0].to[0].y);
                            Some(Vec2::new(PATCHES[0].from[0].x + down * (PATCHES[0].from[1].x - PATCHES[0].from[0].x), columns[x]))
                        } else {
                            from_head(x, y, n)
                        };
                        let Some(from) = from.filter(|_| head[y * G / n * G + x * G / n]) else {
                            *p = none;
                            continue;
                        };
                        let q = (from * n as f32 - 0.5).clamp(Vec2::ZERO, Vec2::splat(n as f32 - 1.001));
                        let (i, f) = ((q.y as usize * n + q.x as usize) * 4, q.fract());
                        for (c, p) in p.iter_mut().enumerate() {
                            let at = |o: usize| px.get(i + o + c).copied().unwrap_or(0) as f32;
                            let v = (at(0) * (1.0 - f.x) + at(4) * f.x) * (1.0 - f.y) + (at(n * 4) * (1.0 - f.x) + at(n * 4 + 4) * f.x) * f.y;
                            *p = (v + 0.5) as u8;
                        }
                        if turned {
                            // What pointed up points right, and what pointed right, down.
                            (p[0], p[1]) = (p[1], 255 - p[0]);
                        }
                    }
                }
            });
        }
    });
    out
}

/// How finely [`pieces`] are known.
const G: usize = 512;

/// Where there is skin on either half, and a little way round it.
fn pieces() -> &'static [Vec<bool>; 2] {
    static ON: OnceLock<[Vec<bool>; 2]> = OnceLock::new();
    ON.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0;
        [false, true].map(|right| {
            let uv = if right { head() } else { &body.uv };
            let tris: Vec<u32> = run.iter().filter(|t| on_head(t[0] as usize) == right).flatten().copied().collect();
            crate::paint::spread(uv, &tris, &vec![1.0; uv.len()], G).into_iter().map(|v| v > 0.0).collect()
        })
    })
}

/// For each column of the head's half, how far down MakeHuman's layout it was.
fn columns(n: usize) -> &'static [f32] {
    static AT: OnceLock<[Vec<f32>; 2]> = OnceLock::new();
    let of = |n: usize| (0..n).map(|x| PATCHES[0].back(Vec2::new((x as f32 + 0.5) / n as f32, 0.1)).y).collect();
    &AT.get_or_init(|| [of(N), of(N / 2)])[(n != N) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_has_a_half_of_its_own_and_nothing_overlaps() {
        let (body, uv) = (Body::get(), uv());
        for (i, p) in uv.iter().enumerate().take(crate::face::Face::get().own()) {
            assert!(p.cmpge(Vec2::ZERO).all() && p.cmple(Vec2::ONE).all() && (p.x > 0.5) == on_head(i), "vertex {i} at {p}");
        }
        // Both ways are the same.
        for x in (61..N - 61).step_by(61) {
            let was = from_head(x, 700, N).unwrap();
            assert!((to_head(was) * N as f32 - Vec2::new(x as f32 + 0.5, 700.5)).length() < 0.05, "column {x}");
        }
        // No triangle is turned over, so nothing is mirrored and no two lie over each other.
        let skin = &body.parts[0];
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let area = |uv: &[Vec2]| { let p = t.map(|i| uv[i as usize]); (p[1] - p[0]).perp_dot(p[2] - p[0]) };
            let (was, is) = (area(&body.uv), area(uv));
            assert!(was.abs() < 1e-8 || was * is > 0.0, "{was} {is}");
        }
    }
}
