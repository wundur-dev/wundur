//! The clear layer over the eyes: tears on the white, a dome over the iris, which lies in a hollow
//! behind it, the line of water along the lower lid, and the shade the lids throw on it all. A mesh of
//! its own, so that it is in a file as it is here, and an engine's own light glints in it.

use wundur_render::glam::{Vec2, Vec3, Vec4};
use wundur_render::gltf::{Lit, Material, Prim, TexRef, Texture};

use crate::hairdo::smooth;

pub(crate) const SLOT: &str = "eye_water";
/// What its mesh is called in a file.
pub(crate) const LABEL: &str = "Eye water";

/// Round each eye, out from its middle, and along each lid.
const ROUND: usize = 32;
const OUT: usize = 14;
const ALONG: usize = 36;
/// Across the line of water: from the lid up onto the eye.
const ACROSS: usize = 5;
/// How far off the eye it lies, how high and thick the water at the lid is (metres), and how high the
/// dome is, as a share of how wide.
const OFF: f32 = 0.00025;
const DOME: f32 = 0.21;
/// Where the white begins, from the middle of the iris (1 at its painted edge).
const RIM: f32 = 1.04;
const HIGH: f32 = 0.0008;
const THICK: f32 = 0.0004;

/// The shade of each lid: along it from corner to corner, and in from it, from behind its edge
/// (metres). It lies so far off the eye, closest under the lid, and goes in by so much of the iris.
const LONG: usize = 15;
const IN: [f32; 4] = [0.0, 0.18, 0.52, 1.0];
const OVER: [f32; 4] = [0.00015, 0.0003, 0.0003, 0.0003];
const BEHIND: f32 = 0.0009;
const DEEP: [f32; 2] = [0.7, 0.4];
/// How dark it is at the upper lid (under half, so that nothing takes it for solid), and beside that in
/// the corners and at the lower.
const DARK: f32 = 0.47;
const CORNER: f32 = 0.85;
const LOWER: f32 = 0.45;
const SHADE: usize = 2 * LONG * IN.len();

const EACH: usize = SHADE + 1 + ROUND * OUT + ALONG * ACROSS;

/// How wet the eyes are: not where they are painted.
pub(crate) fn much(s: &crate::Settings) -> f32 {
    s.of("eye_wet") * (1.0 - s.of("toon_flat")) * (1.0 - s.of("painted")) * f32::from(!crate::toon::reshaped(s))
}

/// Where each of its corners is on its picture, and its triangles: always the same. The shade is drawn
/// first: what glints on the water glints over it.
pub(crate) fn mesh() -> (Vec<Vec2>, Vec<u32>) {
    let mut tris = vec![];
    let mut uv = vec![Vec2::new(0.5, 0.8); 2 * EACH];
    for part in 0..4 {
        let (eye, lid) = (part / 2, part % 2);
        let at = |i: usize, j: usize| eye * EACH + (lid * LONG + i) * IN.len() + j;
        for i in 0..LONG {
            for (j, d) in IN.iter().enumerate() {
                uv[at(i, j)] = Vec2::new((lid as f32 + i as f32 / (LONG - 1) as f32) * 0.5, d * 0.5);
                if i + 1 < LONG && j + 1 < IN.len() {
                    tris.extend([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i, j), at(i + 1, j + 1), at(i + 1, j)].map(|v| v as u32));
                }
            }
        }
    }
    for eye in 0..2 {
        let from = eye * EACH + SHADE;
        let at = |ring: usize, k: usize| (from + 1 + ring * ROUND + k % ROUND) as u32;
        for k in 0..ROUND {
            tris.extend([from as u32, at(0, k), at(0, k + 1)]);
            for ring in 0..OUT - 1 {
                tris.extend([at(ring, k), at(ring + 1, k), at(ring + 1, k + 1), at(ring, k), at(ring + 1, k + 1), at(ring, k + 1)]);
            }
        }
        let at = |i: usize, j: usize| (from + 1 + ROUND * OUT + i * ACROSS + j) as u32;
        for i in 0..ALONG - 1 {
            for j in 0..ACROSS - 1 {
                tris.extend([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
            }
        }
    }
    (uv, tris)
}

/// Which of its corners are the water at the lower lids, in order.
pub(crate) fn at_the_lid() -> Vec<usize> {
    (0..2).flat_map(|eye| eye * EACH + SHADE + 1 + ROUND * OUT..(eye + 1) * EACH).collect()
}

/// Which of them don't turn with the eyes, in order: those, and the shade.
pub(crate) fn stays() -> Vec<usize> {
    (0..2).flat_map(|eye| (eye * EACH..eye * EACH + SHADE).chain(eye * EACH + SHADE + 1 + ROUND * OUT..(eye + 1) * EACH)).collect()
}

/// The shade's corners, in order; which one is at the lid's edge in each one's column, and how far it
/// goes with the upper lid: not at all with the lower, and half where they meet.
pub(crate) fn shade() -> impl Iterator<Item = (usize, usize, f32)> {
    (0..2).flat_map(|eye| (0..SHADE).map(move |v| {
        let column = v / IN.len();
        let upper = if matches!(column % LONG, 0 | 14) { 0.5 } else { f32::from(column < LONG) };
        (eye * EACH + v, eye * EACH + column * IN.len() + 1, upper)
    }))
}

/// The shade above: along the upper lid, then back along the lower, fading out in from them. Below it
/// the water: clear but for a breath of dark, as an engine shows what glints on it only as far as it is
/// there.
pub(crate) fn picture(much: f32) -> Texture {
    const N: u32 = 64;
    Texture::new(image::RgbaImage::from_fn(N, N, |x, y| {
        let (round, far) = ((x as f32 + 0.5) / N as f32 * 2.0, (y as f32 + 0.5) / N as f32 * 2.0);
        if far > 1.25 {
            return image::Rgba([25, 25, 25, (0.12 * much * 255.0).round() as u8]);
        }
        let k = (1.0 - (far - IN[1]) / (1.0 - IN[1])).clamp(0.0, 1.0).powf(1.5);
        let mid = (round.fract() * std::f32::consts::PI).sin().powf(0.7);
        let lid = CORNER + (if round < 1.0 { 1.0 } else { LOWER } - CORNER) * mid;
        // Warm: what light there is came through the lid.
        image::Rgba([30, 6, 3, (DARK * k * lid * 255.0).round() as u8])
    }))
}

/// How rough it is (green): the water isn't, nothing glints in the shade.
pub(crate) fn touch() -> Texture {
    Texture::new(image::RgbaImage::from_fn(4, 64, |_, y| image::Rgba([255, if y < 38 { 255 } else { 15 }, 0, 255])))
}

/// `image`: its picture; how rough it is is two after it.
pub(crate) fn material(image: usize) -> Material {
    let tex = |image: usize| Some(TexRef { image: Some(image), tex_coord: 0, wrap: [33071; 2], nearest: false, mipmaps: true, transform: None, amount: 1.0 });
    Material { name: SLOT.into(), lit: Lit::Clear, base: Vec4::ONE, base_tex: tex(image), mr_tex: tex(image + 2), roughness: 1.0, alpha: wundur_render::gltf::Alpha::Soft(0.995), ..Default::default() }
}

/// An eye as it is: the middle of its iris and how large that is, its ball, and the skin
/// round it.
pub(crate) struct Eye<'a> {
    pub middle: Vec3,
    pub iris: f32,
    pub ball: &'a [[Vec3; 3]],
    pub lids: &'a [[Vec3; 3]],
}

/// Lay it on the eyes (their left, then their right); `held`: what holds those; `shade`: whether the lids'
/// is in it.
pub(crate) fn lay(eyes: &[Option<Eye>; 2], much: f32, shade: bool, held: ([u16; 4], Vec4), prim: &mut Prim) {
    let (mut at, mut out) = (vec![Vec3::ZERO; 2 * EACH], vec![Vec3::Z; 2 * EACH]);
    for (k, eye) in eyes.iter().enumerate() {
        let Some(e) = eye else { continue };
        let (at, out) = (&mut at[k * EACH..(k + 1) * EACH], &mut out[k * EACH..(k + 1) * EACH]);
        let (lo, hi) = e.ball.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |r, p| (r.0.min(*p), r.1.max(*p)));
        let (c, r) = ((lo + hi) * 0.5, (hi.x - lo.x) * 0.5);
        let rim = e.iris * RIM;
        // How high the white is round the iris; a dome that goes on from it as it slopes there.
        let ring: Vec<f32> = (0..ROUND).filter_map(|k| e.front(e.middle.truncate() + Vec2::from_angle(k as f32 / ROUND as f32 * std::f32::consts::TAU) * rim)).collect();
        let level = ring.iter().sum::<f32>() / ring.len().max(1) as f32;
        let high = |q: Vec2| {
            let k = (q - e.middle.truncate()).length() / rim;
            let dome = level + DOME * rim * much * (1.0 - k * k);
            let z = if k < 1.0 { dome } else { e.front(q).unwrap_or(c.z) };
            // Without a step where they meet.
            let z = if (1.0..1.25).contains(&k) { z.max(dome) } else { z };
            Vec3::new(q.x, q.y, z + OFF)
        };
        let facing = |q: Vec2| {
            let d = q - e.middle.truncate();
            let ball = Vec3::new(q.x - c.x, q.y - c.y, (r * r - (q - c.truncate()).length_squared()).max(0.0).sqrt()).normalize_or(Vec3::Z);
            let dome = (d * 2.0 * DOME * much.max(0.5) / rim).extend(1.0).normalize();
            dome.lerp(ball, smooth(0.94, 1.12, d.length() / rim)).normalize_or(Vec3::Z)
        };
        let low = low_lid(e, c, r);
        let corners: Vec<Vec3> = e.ball.iter().flatten().copied().collect();
        if let (true, Some(ends), Some(ball)) = (shade, low, crate::face::Ball::of(&corners, c.x)) {
            for (v, (p, n)) in shaded(e, &ball, ends).into_iter().enumerate() {
                (at[v], out[v]) = (p, n);
            }
        }
        let (at, out) = (&mut at[SHADE..], &mut out[SHADE..]);
        let mid = e.middle.truncate();
        (at[0], out[0]) = (high(mid), facing(mid));
        for ring in 0..OUT {
            // Closer together over the iris, where it curves most.
            let t = (ring + 1) as f32 / OUT as f32;
            for k in 0..ROUND {
                let way = Vec2::from_angle(k as f32 / ROUND as f32 * std::f32::consts::TAU);
                // To where the ball turns away from the front.
                let far = { let d = mid - c.truncate(); let b = d.dot(way); -b + (b * b - d.length_squared() + (0.86 * r).powi(2)).max(0.0).sqrt() };
                let q = mid + way * if t < 0.6 { rim * t / 0.6 } else { rim + (far - rim) * (t - 0.6) / 0.4 };
                (at[1 + ring * ROUND + k], out[1 + ring * ROUND + k]) = (high(q), facing(q));
            }
        }
        // The water stands against the lower lid.
        let line = &mut at[1 + ROUND * OUT..];
        let turned = &mut out[1 + ROUND * OUT..];
        for i in 0..ALONG {
            let (Some((a, b)), t) = (low, i as f32 / (ALONG - 1) as f32) else { continue };
            let x = a.0 + (b.0 - a.0) * t;
            // None in the corners.
            let full = smooth(0.0, 0.16, t) * smooth(1.0, 0.84, t) * (0.72 + 0.2 * (t * 23.0 + k as f32).sin() + 0.08 * (t * 61.0).sin()) * much;
            let foot = edge_at(e, x).unwrap_or(a.1 + (b.1 - a.1) * t);
            for j in 0..ACROSS {
                let s = j as f32 / (ACROSS - 1) as f32;
                let q = Vec2::new(x, foot - 0.0003 + (HIGH * full + 0.0003) * s);
                // Hollow, as water at a wall is: thick at the lid, thin where it ends.
                let p = high(q) + Vec3::Z * THICK * full * (1.0 - s).powi(2);
                line[i * ACROSS + j] = p;
                turned[i * ACROSS + j] = (Vec3::Z * 0.75 + Vec3::Y * (1.15 * (1.0 - s))).normalize() * full + facing(q) * (1.0 - full);
            }
        }
        turned.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Z));
        smooth_line(line);
    }
    let n = at.len();
    (prim.positions, prim.normals, prim.joints, prim.weights) = (at, Some(out), Some(vec![held.0; n]), Some(vec![held.1; n]));
}

/// Where the lids' shade is, and which way it faces, from corner to corner of the eye (`ends`): along
/// the upper lid, then back along the lower.
fn shaded(e: &Eye, ball: &crate::face::Ball, ends: ((f32, f32), (f32, f32))) -> Vec<(Vec3, Vec3)> {
    let (a, b) = ends;
    let last = (LONG - 1) as f32;
    // Closer together in the corners.
    let across: Vec<f32> = (0..LONG).map(|i| a.0 + (b.0 - a.0) * 0.5 * (1.0 - (i as f32 / last * std::f32::consts::PI).cos())).collect();
    let level = |of: fn(&Eye, f32) -> Option<f32>| {
        let corner = |x: f32| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0);
        let mut y: Vec<f32> = across.iter().enumerate().map(|(i, x)| if i == 0 || i == LONG - 1 { corner(*x) } else { of(e, *x).unwrap_or(corner(*x)) }).collect();
        for _ in 0..2 {
            let was = y.clone();
            (1..LONG - 1).for_each(|i| y[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
        }
        y
    };
    let (upper, lower) = (level(edge_over), level(edge_at));
    let room = (0.9 * e.iris).min(0.4 * (b.0 - a.0));
    (0..2 * LONG).flat_map(|n| {
        let (lid, i) = (n / LONG, if n < LONG { n } else { 2 * LONG - 1 - n });
        let from = Vec2::new(across[i], [&upper, &lower][lid][i]);
        // In towards the middle of the eye, from the corners along it.
        let to = Vec2::new(from.x.clamp(a.0 + room, b.0 - room), lower[i] + (upper[i] - lower[i]) * 0.4);
        let middle = 1.0 - (2.0 * i as f32 / last - 1.0).abs().powi(4);
        let deep = (e.iris * (DEEP[0] + (DEEP[lid] - DEEP[0]) * middle)).min(1.1 * from.distance(to));
        let way = (to - from).normalize_or(Vec2::NEG_Y);
        std::array::from_fn::<_, { IN.len() }, _>(|j| {
            let q = from + way * if j == 0 { -BEHIND } else { deep * (IN[j] - IN[1]) / (1.0 - IN[1]) };
            let (p, out) = on_the_eye(e.ball, ball, q.extend(e.front(q).unwrap_or(ball.mid.z)));
            (p + out * OVER[j], out)
        })
    }).collect()
}

/// The place on an eye (its triangles, and what it is as a ball) out from where `p` is, and the way it
/// faces there.
pub(crate) fn on_the_eye(tris: &[[Vec3; 3]], ball: &crate::face::Ball, p: Vec3) -> (Vec3, Vec3) {
    let way = (p - ball.mid).normalize_or(Vec3::Z);
    (ball.mid + way * ball.reach(tris, way), way)
}

/// The water's edge is level: each of its places goes to between those beside it.
fn smooth_line(line: &mut [Vec3]) {
    for _ in 0..4 {
        let was = line.to_vec();
        for i in 1..ALONG - 1 {
            for j in 0..ACROSS {
                line[i * ACROSS + j] = was[i * ACROSS + j] * 0.5 + (was[(i - 1) * ACROSS + j] + was[(i + 1) * ACROSS + j]) * 0.25;
            }
        }
    }
}

/// How far forward the nearest of `tris` is at `q`, seen from the front.
fn front(tris: &[[Vec3; 3]], q: Vec2) -> Option<f32> {
    tris.iter().filter_map(|t| {
        let p = t.map(Vec3::truncate);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
        (area.abs() > 1e-12 && k.iter().all(|k| *k >= -1e-4)).then(|| t[0].z * k[0] + t[1].z * k[1] + t[2].z * k[2])
    }).reduce(f32::max)
}

impl Eye<'_> {
    fn front(&self, q: Vec2) -> Option<f32> {
        front(self.ball, q)
    }

    fn covered(&self, q: Vec2) -> bool {
        match (self.front(q), front(self.lids, q)) {
            (Some(eye), Some(skin)) => skin > eye - 1e-4,
            // Past the ball there is no eye to see.
            (eye, _) => eye.is_none(),
        }
    }
}

/// How high the lower lid's edge is at `x`: down from the open eye.
fn edge_at(e: &Eye, x: f32) -> Option<f32> {
    edge(e, x, e.middle.y + e.iris * 0.9, -0.0002)
}

/// How high the upper lid's is: up from it.
fn edge_over(e: &Eye, x: f32) -> Option<f32> {
    edge(e, x, e.middle.y - e.iris * 1.3, 0.0002)
}

/// The first place that is covered after the open eye, from a height on by steps.
fn edge(e: &Eye, x: f32, from: f32, step: f32) -> Option<f32> {
    let mut open = false;
    (0..(e.iris * 3.4 / step.abs()) as usize).map(|k| from + step * k as f32).find(|y| {
        let shut = e.covered(Vec2::new(x, *y));
        open |= !shut;
        open && shut
    })
}

/// Its two ends: the corners of the eye, across and up.
fn low_lid(e: &Eye, c: Vec3, r: f32) -> Option<((f32, f32), (f32, f32))> {
    let all: Vec<(f32, f32)> = (0..=60).map(|i| c.x + r * (i as f32 / 30.0 - 1.0)).filter_map(|x| Some((x, edge_at(e, x)?))).collect();
    // The run the iris is in.
    let mid = all.iter().position(|p| p.0 >= e.middle.x)?;
    let step = r / 30.0 * 1.5;
    let a = (1..=mid).rev().take_while(|i| all[*i].0 - all[*i - 1].0 < step).last().map_or(mid, |i| i - 1);
    let b = (mid..all.len() - 1).take_while(|i| all[*i + 1].0 - all[*i].0 < step).last().map_or(mid, |i| i + 1);
    (b > a).then(|| (all[a], all[b]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_stays_on_the_eyes_when_only_the_rest_of_the_body_changes() {
        let doc = crate::people::person("Walter").unwrap().instead_of(&crate::CharacterDoc::default());
        let mut h = crate::Human::new(doc.settings);
        h.dress(&doc.wear);
        h.paint();
        let top = |h: &crate::Human, slot: &str| {
            let i = h.model.materials.iter().position(|m| m.name == slot).unwrap_or_else(|| panic!("no {slot} in {:?}", h.model.materials.iter().map(|m| &m.name).collect::<Vec<_>>()));
            h.model.meshes[0].prims.iter().find(|p| p.material == Some(i)).unwrap().positions.iter().map(|p| p.y).fold(f32::MIN, f32::max)
        };
        let far = top(&h, "eye_water") - top(&h, "blue");
        for arms in [0.1, 0.2, 0.3, 0.4] {
            h.set(doc.settings.with("arms", arms));
            h.paint();
        }
        let now = top(&h, "eye_water") - top(&h, "blue");
        assert!((now - far).abs() < 1e-4, "{far} to {now}");
    }

    #[test]
    fn it_goes_with_a_face_put_on_before_it_was_laid() {
        let doc = crate::people::person("Nora").unwrap().instead_of(&crate::CharacterDoc::default());
        let made = |first: bool| {
            let mut h = crate::Human::new(doc.settings.with("eye_wet", 1.0));
            h.dress(&doc.wear);
            if first {
                h.paint();
            }
            h.express(&[("Smile", 1.0), ("eyeLookOutLeft", 0.5)]);
            h.paint();
            let i = h.model.materials.iter().position(|m| m.name == super::SLOT).unwrap();
            h.model.meshes[0].prims.iter().find(|p| p.material == Some(i)).unwrap().shapes.clone()
        };
        let [after, before] = [true, false].map(made);
        assert_eq!(after.len(), 2);
        for (a, b) in after.iter().zip(&before) {
            let most = a.positions.iter().map(|d| d.length()).fold(0.0, f32::max);
            assert!(a.name == b.name && (0.0005..0.012).contains(&most), "{}: {most}", a.name);
            assert!(a.positions.iter().zip(&b.positions).all(|(a, b)| a.distance(*b) < 1e-6), "{}", a.name);
        }
    }
}
