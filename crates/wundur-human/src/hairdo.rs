//! Hair Wundur makes itself, rather than packs: thick locks laid over the packed body's head
//! as tubes, and what is painted on the scalp under them. Made once, for the packed body; it is
//! fitted to every other head as hair that was packed is ([`crate::wear`]).
//!
//! The packed body's lengths (decimetres) throughout, as it is kept in.

use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::data::Body;
use crate::wear::Under;

/// The middle of the skull.
const MIDDLE: Vec3 = Vec3::new(0.0, 7.55, 0.55);

/// Hair Wundur makes.
pub(crate) struct Made {
    /// Each place on it.
    pub at: Vec<Vec3>,
    /// Each drawn vertex's place, and where it is on the picture.
    pub verts: Vec<usize>,
    pub uv: Vec<Vec2>,
    pub indices: Vec<u32>,
}

/// A lock: the line it follows (the packed body's lengths), and how thick it is (centimetres).
struct Lock {
    path: Vec<Vec3>,
    thick: f32,
}

/// Rings along a lock, and corners round each.
const ALONG: usize = 72;
const ROUND: usize = 16;

/// A place over the scalp: round the head from the front towards its left (degrees), up from
/// level with the skull's middle, and how far off the scalp (centimetres) the lock's middle is.
fn over(skull: &[[Vec3; 3]], az: f32, el: f32, lift: f32) -> Vec3 {
    let d = way(az, el);
    MIDDLE + d * (reach(skull, d) + lift * 0.1)
}

/// A place beside the head that far round it, as far out as the skull is level with its
/// middle and `lift` past that, at a height.
fn beside(skull: &[[Vec3; 3]], az: f32, lift: f32, y: f32) -> Vec3 {
    let d = way(az, 0.0);
    let p = MIDDLE + d * (reach(skull, d) + lift * 0.1);
    Vec3::new(p.x, y, p.z)
}

/// The undercut's locks. Each but the fringe starts at the shaved edge on her right, rises,
/// rolls diagonally over the crown, piled up there, and falls down her left side in an S, its
/// end curling in towards the jaw. The fringe crosses her left brow and goes back along the
/// temple and cheek to the chin.
fn undercut_locks(skull: &[[Vec3; 3]]) -> Vec<Lock> {
    // Where each starts on the edge, where it crosses the crown and how high up, where round
    // the head it falls, how high its end is, how far off the scalp it is at the crown, and how
    // thick it is.
    const MAIN: [(f32, f32, f32, f32, f32, f32, f32); 9] = [
        (-34.0, -2.0, 40.0, 50.0, 6.3, 2.6, 3.0),
        (-52.0, 12.0, 52.0, 67.0, 6.36, 3.6, 3.0),
        (-70.0, 28.0, 62.0, 84.0, 6.29, 4.4, 3.0),
        (-88.0, 44.0, 74.0, 100.0, 6.4, 5.0, 3.0),
        (-106.0, 70.0, 76.0, 115.0, 6.32, 4.8, 3.0),
        (-124.0, 100.0, 66.0, 126.0, 6.44, 4.4, 3.0),
        (-142.0, 155.0, 36.0, 134.0, 6.4, 3.4, 3.0),
        (-160.0, 176.0, 16.0, 144.0, 6.5, 2.8, 2.8),
        (-178.0, -172.0, -6.0, 154.0, 6.56, 2.0, 2.6),
    ];
    let mut locks: Vec<Lock> = MAIN
        .iter()
        .map(|&(edge, crown, high, fall, end, lift, thick)| {
            let at = between(&EDGE, edge);
            // Between ways from the skull's middle, straight over the head.
            let toward = |a: Vec3, b: Vec3, k: f32| a.lerp(b, k).normalize();
            let at_way = |d: Vec3, lift: f32| MIDDLE + d * (reach(skull, d) + lift * 0.1);
            let (root, top, side) = (way(edge, at + 2.0), way(crown, high), way(fall, 4.0));
            let path = vec![
                at_way(root, thick * 0.1),
                at_way(toward(root, top, 0.4), lift * 0.55),
                at_way(top, lift * 0.75),
                at_way(toward(top, side, 0.5), lift * 0.65),
                at_way(side, 2.4),
                beside(skull, fall + 10.0, 3.4, 7.08),
                beside(skull, fall - 5.0, 1.5, 6.76),
                beside(skull, fall + 7.0, 3.0, end + 0.18),
                // Curled in, towards the jaw.
                beside(skull, fall - 6.0, 1.2, end),
            ];
            Lock { path, thick }
        })
        .collect();
    locks.push(Lock {
        path: vec![over(skull, -16.0, 35.0, 0.3), over(skull, -6.0, 37.0, 1.4), Vec3::new(0.1, 7.84, 1.64), Vec3::new(0.38, 7.69, 1.62), Vec3::new(0.68, 7.47, 1.28), Vec3::new(0.84, 7.05, 1.0), Vec3::new(0.8, 6.62, 0.98), Vec3::new(0.64, 6.32, 1.06)],
        thick: 2.6,
    });
    locks
}

/// The undercut, made once.
pub(crate) fn undercut() -> &'static Made {
    static MADE: OnceLock<Made> = OnceLock::new();
    MADE.get_or_init(|| make(&undercut_locks(&skull())))
}

/// The skin's triangles at and round the head, in metres, each with its corners' ways out.
fn head() -> (Vec<[Vec3; 3]>, Vec<[Vec3; 3]>) {
    let body = Body::get();
    let skin = &body.parts[0];
    let tris: Vec<[usize; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).collect();
    let mut n = vec![Vec3::ZERO; body.base.len()];
    for t in &tris {
        let [a, b, c] = t.map(|v| body.base[v]);
        t.iter().for_each(|v| n[*v] += (b - a).cross(c - a));
    }
    tris.iter().filter(|t| t.iter().all(|v| body.base[*v].y > 5.2)).map(|t| (t.map(|v| body.base[v] * 0.1), t.map(|v| n[v].normalize_or_zero()))).unzip()
}

/// The skin's triangles that move with the head alone.
fn skull() -> Vec<[Vec3; 3]> {
    let body = Body::get();
    let h = body.joint("mixamorig:Head").expect("a head") as u16;
    let on_head = |v: usize| body.bones[v].iter().zip(body.weights[v].to_array()).filter(|x| *x.0 == h).map(|x| x.1).sum::<f32>() > 0.5;
    let skin = &body.parts[0];
    body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().all(|v| on_head(*v))).map(|t| t.map(|v| body.base[v])).collect()
}

/// The way from the skull's middle to a place on the scalp.
fn way(az: f32, el: f32) -> Vec3 {
    let (az, el) = (az.to_radians(), el.to_radians());
    Vec3::new(el.cos() * az.sin(), el.sin(), el.cos() * az.cos())
}

/// How far the scalp is from the skull's middle, that way: where it last leaves the skin.
fn reach(skull: &[[Vec3; 3]], d: Vec3) -> f32 {
    let mut far = 0.6f32;
    for [a, b, c] in skull {
        let (e1, e2) = (*b - *a, *c - *a);
        let p = d.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = MIDDLE - *a;
        let u = s.dot(p) / det;
        let q = s.cross(e1);
        let v = d.dot(q) / det;
        if u < 0.0 || v < 0.0 || u + v > 1.0 {
            continue;
        }
        far = far.max(e2.dot(q) / det);
    }
    far
}

/// Through each point, a curve (centripetal Catmull-Rom, which never loops where the points
/// are unevenly far apart), as `n` points as far apart.
fn curve(pts: &[Vec3], n: usize) -> Vec<Vec3> {
    let last = pts.len() as isize - 1;
    let at = |i: isize| match i {
        -1 => pts[0] * 2.0 - pts[1],
        i if i > last => pts[last as usize] * 2.0 - pts[last as usize - 1],
        i => pts[i as usize],
    };
    let mut fine = vec![];
    for i in 0..last {
        let p = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        let mut k = [0.0f32; 4];
        (1..4).for_each(|j| k[j] = k[j - 1] + p[j].distance(p[j - 1]).sqrt().max(1e-3));
        let mix = |a: Vec3, b: Vec3, ta: f32, tb: f32, t: f32| a * ((tb - t) / (tb - ta)) + b * ((t - ta) / (tb - ta));
        for s in 0..16 {
            let t = k[1] + (k[2] - k[1]) * s as f32 / 16.0;
            let (a1, a2, a3) = (mix(p[0], p[1], k[0], k[1], t), mix(p[1], p[2], k[1], k[2], t), mix(p[2], p[3], k[2], k[3], t));
            let (b1, b2) = (mix(a1, a2, k[0], k[2], t), mix(a2, a3, k[1], k[3], t));
            fine.push(mix(b1, b2, k[1], k[2], t));
        }
    }
    fine.push(*pts.last().unwrap());
    let mut run = vec![0.0f32];
    fine.windows(2).for_each(|w| run.push(run.last().unwrap() + w[0].distance(w[1])));
    let len = *run.last().unwrap();
    let mut j = 0;
    (0..n)
        .map(|i| {
            let s = len * i as f32 / (n - 1) as f32;
            while j + 2 < run.len() && run[j + 1] < s {
                j += 1;
            }
            let k = ((s - run[j]) / (run[j + 1] - run[j]).max(1e-6)).clamp(0.0, 1.0);
            fine[j].lerp(fine[j + 1], k)
        })
        .collect()
}

/// How thick a lock is along it, from its root (0) to its end (1): already thick where it
/// leaves the edge, so it overhangs it, then one rounded taper.
fn taper(t: f32) -> f32 {
    let grow = (t / 0.35).clamp(0.0, 1.0);
    let end = ((1.0 - t) / 0.45).clamp(0.0, 1.0);
    (0.7 + 0.3 * grow * (2.0 - grow)) * (0.18 + 0.82 * end.powf(0.8))
}

fn make(locks: &[Lock]) -> Made {
    let (tris, ways) = head();
    let mut skin = Under::default();
    skin.add(tris.iter().copied().zip(ways.iter().copied()));
    let mut made = Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] };
    for (n, lock) in locks.iter().enumerate() {
        let r = lock.thick * 0.05;
        let mut line = curve(&lock.path, ALONG);
        // Out of the skin, and smooth.
        for _ in 0..6 {
            for (i, p) in line.iter_mut().enumerate() {
                let t = i as f32 / (ALONG - 1) as f32;
                if t < 0.06 {
                    continue;
                }
                let off = (r * taper(t) + 0.03) * 0.1;
                if let Some(d) = skin.push_close(*p * 0.1, off, 0.08) {
                    *p += d * 10.0;
                }
            }
            let was = line.clone();
            for i in 1..ALONG - 1 {
                line[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25;
            }
        }
        let first = made.at.len();
        let (mut out, mut along) = (Vec3::ZERO, Vec3::NEG_Y);
        let wind = n as f32 * 1.7;
        for (i, p) in line.iter().enumerate() {
            let t = i as f32 / (ALONG - 1) as f32;
            along = (line[(i + 1).min(ALONG - 1)] - line[i.saturating_sub(1)]).normalize_or(along);
            // Away from the head: the picture's light side faces out.
            let from = (*p - MIDDLE).reject_from(along).normalize_or(Vec3::Z);
            out = if i == 0 { from } else { (out.reject_from(along).normalize_or(from) * 0.6 + from * 0.4).normalize() };
            let side = along.cross(out);
            let k = taper(t) * r;
            for j in 0..ROUND {
                let a = j as f32 / ROUND as f32 * std::f32::consts::TAU;
                // Round, with three strands that twist round it a little, as a rope's.
                let rope = 1.0 + 0.07 * (3.0 * a - t * 11.0 + wind).cos();
                made.at.push(*p + (side * a.cos() + out * a.sin()) * k * rope);
            }
        }
        // Its root closed, and its end rounded off.
        let (root, tip) = (made.at.len(), made.at.len() + 1);
        made.at.extend([line[0], line[ALONG - 1] + along * r * taper(1.0) * 0.9]);
        let start = made.verts.len() as u32;
        for i in 0..ALONG {
            for j in 0..=ROUND {
                made.verts.push(first + i * ROUND + j % ROUND);
                made.uv.push(Vec2::new(j as f32 / ROUND as f32, i as f32 / (ALONG - 1) as f32));
            }
        }
        let v = |i: usize, j: usize| start + (i * (ROUND + 1) + j) as u32;
        for i in 0..ALONG - 1 {
            for j in 0..ROUND {
                made.indices.extend([v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j), v(i + 1, j + 1), v(i, j + 1)]);
            }
        }
        let ends = made.verts.len() as u32;
        made.verts.extend([root, tip]);
        made.uv.extend([Vec2::new(0.75, 0.0), Vec2::new(0.25, 1.0)]);
        for j in 0..ROUND {
            made.indices.extend([ends, v(0, j), v(0, j + 1), ends + 1, v(ALONG - 1, j + 1), v(ALONG - 1, j)]);
        }
    }
    made
}

/// The locks' picture: dark where a lock turns under, towards the head and the next lock, a
/// soft light along the side that faces out, darker at the roots. The colour is laid over it.
pub(crate) fn picture() -> image::RgbaImage {
    const N: u32 = 512;
    image::RgbaImage::from_fn(N, N, |x, y| {
        let (u, v) = ((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
        let facing = (std::f32::consts::TAU * u).sin() * 0.5 + 0.5;
        let light = (1.0 - ((u - 0.25).abs() / 0.12).min(1.0)).powi(2);
        let root = 0.65 + 0.35 * (v / 0.15).clamp(0.0, 1.0);
        let l = ((45.0 + 120.0 * facing.powf(0.8) + 35.0 * light) * root).min(255.0) as u8;
        image::Rgba([l, l, l, 255])
    })
}

/// How the locks' surface stands: only the strands that twist round them.
pub(crate) fn relief() -> Vec<f32> {
    const N: usize = 512;
    (0..N * N)
        .map(|i| {
            let (u, v) = ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
            ((std::f32::consts::TAU * (3.0 * u - v * 11.0 / std::f32::consts::TAU)).cos() * 0.5 + 0.5) * 0.35
        })
        .collect()
}

/// What the scalp is, at a place on the packed body.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Scalp {
    Bare,
    /// Shaved to stubble: how thick it is, from none where the hair stops growing to all of it
    /// at the edge of the locks.
    Shaved(f32),
    /// Under the locks: as thick, and how far it has run together into the locks' dark.
    Covered(f32, f32),
}

/// Between heights for each way round the head (degrees), a line through them.
fn between(line: &[(f32, f32)], az: f32) -> f32 {
    let i = line.iter().position(|p| p.0 > az).unwrap_or(line.len() - 1).max(1);
    let (a, b) = (line[i - 1], line[i]);
    a.1 + (b.1 - a.1) * ((az - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// The shaved edge, round the head from past the middle of the back: from the temple, high
/// over the ear, down to the back of the neck.
const EDGE: [(f32, f32); 9] = [(-195.0, -58.0), (-184.0, -40.0), (-168.0, -20.0), (-150.0, 0.0), (-120.0, 16.0), (-90.0, 22.0), (-60.0, 27.0), (-30.0, 31.0), (-14.0, 34.0)];

/// Where hair grows, and where it is shaved: right of the line from the temple over the ear to
/// the nape.
pub(crate) fn scalp(p: Vec3) -> Scalp {
    let d = p - MIDDLE;
    let (az, el) = (d.x.atan2(d.z).to_degrees(), d.y.atan2(d.x.hypot(d.z)).to_degrees());
    // The lowest the hair grows, round the head from the back on the right.
    const LINE: [(f32, f32); 15] = [(-180.0, -56.0), (-150.0, -50.0), (-115.0, -34.0), (-100.0, -12.0), (-80.0, -12.0), (-68.0, -26.0), (-60.0, 6.0), (-48.0, 16.0), (-30.0, 30.0), (0.0, 33.0), (30.0, 30.0), (48.0, 16.0), (60.0, 6.0), (68.0, -26.0), (180.0, -56.0)];
    const LEFT: [(f32, f32); 5] = [(80.0, -12.0), (100.0, -12.0), (115.0, -34.0), (150.0, -50.0), (180.0, -56.0)];
    let low = if az > 68.0 { between(&LEFT, az.max(80.0)) } else { between(&LINE, az) };
    // Not the face below the brow, nor the ears.
    let ear = p.x.abs() > 0.74 && (6.75..7.45).contains(&p.y) && (-0.15..0.8).contains(&p.z);
    if el < low || ear || (d.z > 0.55 && p.y < 7.9) {
        return Scalp::Bare;
    }
    // The shaved edge, from the temple, high over the ear, down to the nape.
    // It fades in from where the hair stops, and on into the dark under the locks: no line
    // anywhere but where the locks are.
    let grown = ((el - low) / 16.0).clamp(0.0, 1.0);
    let grown = grown * grown * (3.0 - 2.0 * grown);
    // The shaved side reaches a little past the middle of the back, low down.
    let az = if az > 165.0 { az - 360.0 } else { az };
    if az < -14.0 {
        let edge = between(&EDGE, az);
        if el < edge {
            return Scalp::Shaved(grown);
        }
        let deep = ((el - edge - 4.0) / 14.0).clamp(0.0, 1.0);
        return Scalp::Covered(grown, deep * deep);
    }
    Scalp::Covered(grown, grown * grown)
}

/// Stubble and the dark under the locks painted on the skin's picture, in the hair's colour.
pub(crate) fn paint_scalp(skin: wundur_render::gltf::Texture, color: [u8; 3]) -> wundur_render::gltf::Texture {
    let (w, h, mut px) = skin.levels.into_iter().next().unwrap();
    let marks = marks(w as usize);
    for (i, (p, m)) in px.as_chunks_mut::<4>().0.iter_mut().zip(marks).enumerate() {
        let k = match m {
            Scalp::Bare | Scalp::Shaved(0.0) | Scalp::Covered(0.0, _) => continue,
            Scalp::Shaved(g) | Scalp::Covered(g, _) => {
                // Fine dark dots that get closer, the skin between them shadowed: the
                // stubble. Under the locks it runs together.
                let (x, y) = ((i % w as usize) as u32, (i / w as usize) as u32);
                let deep = if let Scalp::Covered(_, d) = m { *d } else { 0.0 };
                let dot = hash(x, y) < 0.2 + 0.4 * g + 0.3 * deep;
                let stubble = g * 0.42 + if dot { g.sqrt() * 0.32 } else { 0.0 };
                stubble + (0.9 - stubble) * deep
            }
        };
        (0..3).for_each(|c| p[c] = (p[c] as f32 + (color[c] as f32 - p[c] as f32) * k) as u8);
    }
    wundur_render::gltf::Texture::new(image::RgbaImage::from_raw(w, h, px).unwrap())
}

/// For each of the skin's picture's pixels `n` wide, what scalp it is: worked out by where it is
/// on the body, so the edge is as sharp as the picture.
fn marks(n: usize) -> &'static [Scalp] {
    static MARKS: OnceLock<(usize, Vec<Scalp>)> = OnceLock::new();
    let made = MARKS.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = &body.indices[skin.start..skin.start + skin.len];
        // Only the head's.
        let head: Vec<u32> = run.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| body.base[body.verts[*i as usize] as usize].y > 6.3)).flatten().copied().collect();
        let of = |k: usize| crate::paint::spread(&body.uv, &head, &body.verts.iter().map(|v| body.base[*v as usize][k]).collect::<Vec<_>>(), n);
        let (x, y, z) = (of(0), of(1), of(2));
        (n, (0..n * n).map(|i| if x[i].is_nan() { Scalp::Bare } else { scalp(Vec3::new(x[i], y[i], z[i])) }).collect())
    });
    assert_eq!(made.0, n, "the skin's picture is always one size");
    &made.1
}

fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings, Wear};

    /// The undercut is solid, moves with the head alone, stays out of the skin, and has its
    /// shaved side painted on the scalp.
    #[test]
    fn the_undercut_is_solid_moves_with_the_head_and_is_shaved_on_the_right() {
        let mut h = Human::new(Settings::default());
        h.dress(&Wear::default().with("hair", "base_undercut"));
        let at = 1 + h.slots().position(|s| s == "hair").unwrap();
        let prim = &h.model.meshes[0].prims[at];
        let material = &h.model.materials[prim.material.unwrap()];
        assert!(material.alpha == wundur_render::gltf::Alpha::Opaque);
        let body = Body::get();
        let head = body.joint("mixamorig:Head").unwrap() as u16;
        assert!(prim.joints.as_ref().unwrap().iter().zip(prim.weights.as_ref().unwrap()).all(|(j, w)| j[0] == head && w.x > 0.99));
        // Out of the head: past where its skin is, each way from the skull's middle.
        let skull = skull();
        let middle = MIDDLE * 0.1;
        let inside = prim.positions.iter().filter(|p| p.y > middle.y + 0.02).filter(|p| reach(&skull, (**p - middle).normalize() * 1.0) * 0.1 > (**p - middle).length() + 0.002).count();
        assert!(inside < prim.positions.len() / 50, "{inside} of {} inside the head", prim.positions.len());
        // Right shaved, left and top not.
        assert!(matches!(scalp(Vec3::new(-0.72, 7.4, 0.3)), Scalp::Shaved(g) if g > 0.5));
        assert!(matches!(scalp(Vec3::new(0.72, 7.6, 0.3)), Scalp::Covered(..)));
        assert!(matches!(scalp(Vec3::new(0.0, 8.45, 0.6)), Scalp::Covered(..)));
        assert_eq!(scalp(Vec3::new(0.3, 7.4, 1.4)), Scalp::Bare);
        h.paint();
        assert!(h.model.images[0].is_some());
    }
}
