//! The clear layer over the eyes: tears on the white, a dome over the iris, which lies in a hollow
//! behind it, and the line of water along the lower lid. A mesh of its own, so that it is in a file
//! as it is here, and an engine's own light glints in it.

use wundur_render::glam::{Vec2, Vec3, Vec4};
use wundur_render::gltf::{Lit, Material, Prim};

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
const OFF: f32 = 0.00012;
const DOME: f32 = 0.21;
/// Where the white begins, from the middle of the iris (1 at its painted edge).
const RIM: f32 = 1.04;
const HIGH: f32 = 0.0008;
const THICK: f32 = 0.0004;

const EACH: usize = 1 + ROUND * OUT + ALONG * ACROSS;

/// How wet the eyes are: not where they are painted.
pub(crate) fn much(s: &crate::Settings) -> f32 {
    s.of("eye_wet") * (1.0 - s.of("toon_flat")) * (1.0 - s.of("painted")) * f32::from(!crate::toon::reshaped(s))
}

/// Where each of its corners is on a picture (it has none), and its triangles: always the same.
pub(crate) fn mesh() -> (Vec<Vec2>, Vec<u32>) {
    let mut tris = vec![];
    for eye in 0..2 {
        let from = eye * EACH;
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
    (vec![Vec2::ZERO; 2 * EACH], tris)
}

/// Clear, but for a breath of dark: an engine shows what glints on it only as far as it is there.
pub(crate) fn material(much: f32) -> Material {
    Material { name: SLOT.into(), lit: Lit::Clear, base: Vec4::new(0.01, 0.01, 0.01, 0.12 * much), roughness: 0.06, alpha: wundur_render::gltf::Alpha::Soft(0.995), ..Default::default() }
}

/// An eye as it is: the middle of its iris and how large that is, its ball, and the skin
/// round it.
pub(crate) struct Eye<'a> {
    pub middle: Vec3,
    pub iris: f32,
    pub ball: &'a [[Vec3; 3]],
    pub lids: &'a [[Vec3; 3]],
}

/// Lay it on the eyes (their left, then their right); `held`: what holds those.
pub(crate) fn lay(eyes: &[Option<Eye>; 2], much: f32, held: ([u16; 4], Vec4), prim: &mut Prim) {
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
        let low = low_lid(e, c, r);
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
    const STEP: f32 = 0.0002;
    let from = e.middle.y + e.iris * 0.9;
    let mut open = false;
    (0..(e.iris * 3.4 / STEP) as usize).map(|k| from - STEP * k as f32).find(|y| {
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
    use super::*;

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
}
