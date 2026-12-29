//! What lies under the skin between the jaw and the chest: the collarbones, the two muscles that
//! run from behind the ears down to them, the windpipe, and the hollows between. The packed body
//! has none of it and is a smooth bag there. Its rows of points happen to follow the collarbones,
//! so the broad of it is moved in the mesh; the edges are in the relief, and the hollows are
//! darker, as light doesn't get into them.
//!
//! Places are on the body as it stands ([`crate::painting::stood`]), in decimetres.

use std::sync::OnceLock;

use wundur_render::glam::Vec3;

use crate::Settings;
use crate::data::Body;
use crate::hairdo::smooth;

pub const IDS: [&str; 3] = ["collarbones", "neck_cords", "neck_hollows"];

/// How much of each there is on somebody: what its slider says and what years add, less under fat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Neck(pub [f32; 3]);

impl Neck {
    pub fn of(s: &Settings) -> Neck {
        let (old, weight) = (crate::aged::years(s), s.of("weight"));
        let lean = 1.2 - 0.95 * smooth(0.35, 1.0, weight);
        let strong = 0.25 * smooth(0.5, 1.0, s.of("muscle"));
        let add = [0.6 * old, 0.45 * old, 0.75 * old];
        Neck(std::array::from_fn(|i| {
            let own = s.of(IDS[i]);
            ((own + add[i]) * lean * if i == 1 { 1.0 + strong } else { 1.0 }).clamp(0.0, 1.5)
        }))
    }

    pub fn is_any(&self) -> bool {
        self.0 != [0.0; 3]
    }
}

/// How far `p` is from a line through places, and how far along it that is (0 to 1).
fn from_line(p: Vec3, line: &[Vec3]) -> (f32, f32) {
    let whole: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (mut best, mut before) = ((f32::MAX, 0.0), 0.0);
    for w in line.windows(2) {
        let d = w[1] - w[0];
        let t = ((p - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
        let far = p.distance(w[0] + d * t);
        if far < best.0 {
            best = (far, (before + d.length() * t) / whole);
        }
        before += d.length();
    }
    best
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// From the breastbone out to the shoulder: forward, then back.
const COLLARBONE: [Vec3; 6] = [v(0.12, 5.465, 1.13), v(0.36, 5.44, 1.10), v(0.67, 5.425, 0.96), v(0.9, 5.45, 0.79), v(1.12, 5.48, 0.7), v(1.36, 5.5, 0.64)];
/// From behind the ear to the breastbone, and its other end on the collarbone.
const CORD: [Vec3; 6] = [v(0.52, 6.66, 0.48), v(0.46, 6.35, 0.55), v(0.43, 6.05, 0.62), v(0.36, 5.8, 0.8), v(0.24, 5.63, 0.94), v(0.12, 5.5, 1.1)];
const BRANCH: [Vec3; 3] = [v(0.4, 5.92, 0.72), v(0.41, 5.7, 0.86), v(0.37, 5.5, 1.02)];
/// The front edge of the one from the neck to the shoulder.
const EDGE: [Vec3; 3] = [v(0.47, 6.0, 0.42), v(0.6, 5.75, 0.52), v(0.95, 5.58, 0.5)];
const OVER: [Vec3; 3] = [v(0.47, 5.55, 0.92), v(0.62, 5.54, 0.81), v(0.84, 5.54, 0.68)];
const BEHIND: [Vec3; 2] = [v(0.49, 5.9, 0.56), v(0.56, 5.66, 0.7)];
const UNDER: [Vec3; 2] = [v(0.66, 5.27, 1.15), v(1.12, 5.33, 0.92)];

/// How far a place stands out, in millimetres: by the bones, the cords, and (less than none) the
/// hollows. `broad` is what a mesh with a point every centimetre and a half can have of it.
fn high(p: Vec3, broad: bool) -> [f32; 3] {
    if !(4.9..6.8).contains(&p.y) || p.x.abs() > 1.7 || p.z < 0.2 {
        return [0.0; 3];
    }
    let q = p.with_x(p.x.abs());
    let near = |line: &[Vec3], wide: f32| {
        let (far, t) = from_line(q, line);
        ((-(far / wide).powi(2)).exp(), t)
    };
    let spot = |c: Vec3, r: Vec3| (-((q - c) / r).length_squared()).exp();
    let w = if broad { 1.35 } else { 1.0 };
    // The bone is thickest at the breastbone and flat at the shoulder.
    let (bone, t) = near(&COLLARBONE, 0.078 * w);
    let bones = bone * (7.0 - 3.0 * smooth(0.55, 1.0, t)) * smooth(1.42, 1.25, q.x) + 2.5 * spot(v(0.14, 5.46, 1.13), v(0.08, 0.07, 0.12));
    // The upper ribs, from the breastbone out and down.
    let front = smooth(1.0, 1.2, p.z) * smooth(0.14, 0.3, q.x) * smooth(1.0, 0.6, q.x);
    let ribs = if broad { 0.0 } else { front * smooth(4.95, 5.05, p.y) * smooth(5.36, 5.24, p.y) * 0.55 * ((p.y + 0.12 * q.x - 5.24) * std::f32::consts::TAU / 0.2).cos() };
    let bones = bones + ribs;
    let (cord, t) = near(&CORD, (0.075 - 0.02 * smooth(0.6, 1.0, from_line(q, &CORD).1)) * w);
    let (branch, b) = near(&BRANCH, 0.07 * w);
    let cord = cord * 6.5 * smooth(0.05, 0.4, t);
    let branch = branch * 3.6 * smooth(0.0, 0.5, b);
    let pipe = 2.0 * (-(q.x / 0.12).powi(2)).exp() * smooth(5.62, 5.75, p.y) * smooth(6.12, 5.95, p.y) * smooth(0.6, 0.8, p.z);
    let edge = 2.0 * near(&EDGE, 0.09 * w).0;
    let cords = cord.max(branch) + pipe + edge;
    let hollows = -14.0 * near(&OVER, 0.1 * w).0 - 6.0 * near(&BEHIND, 0.09 * w).0 - 5.0 * near(&UNDER, 0.13 * w).0
        - 12.0 * spot(v(0.0, 5.56, 1.03), v(0.095, 0.085, 0.16)) - 4.0 * spot(v(0.265, 5.55, 1.02), v(0.05, 0.075, 0.12))
        // Beside the windpipe.
        - 3.0 * spot(v(0.17, 5.85, 0.89), v(0.055, 0.16, 0.12));
    [bones, cords, hollows]
}

/// The mesh's places that move, and how, a millimetre of each (decimetres).
fn moved() -> &'static [(usize, [Vec3; 3])] {
    static OF: OnceLock<Vec<(usize, [Vec3; 3])>> = OnceLock::new();
    OF.get_or_init(|| {
        let (body, stood) = (Body::get(), crate::painting::stood());
        let skin = &body.parts[0];
        let tris: Vec<[usize; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).collect();
        // Which way is out: on the packed body, as that is what is moved.
        let out = crate::blink::normals(&body.base, &tris);
        let of: std::collections::BTreeSet<usize> = tris.iter().flatten().copied().collect();
        of.into_iter().map(|i| (i, high(stood[i], true).map(|mm| out[i] * mm * 0.01))).filter(|x| x.1.iter().any(|d| d.length() > 5e-4)).collect()
    })
}

/// Shape the blended mesh (decimetres) by the settings.
pub(crate) fn shape(pos: &mut [Vec3], s: &Settings) {
    let much = Neck::of(s);
    if much.is_any() {
        for (i, d) in moved() {
            pos[*i] += d.iter().zip(much.0).map(|(d, k)| *d * k).sum::<Vec3>();
        }
    }
}

/// Hundredths of a millimetre, for each texel of the skin's picture.
pub(crate) type Fine = [i16; 3];

pub(crate) fn fine(p: Vec3) -> Fine {
    high(p, false).map(|mm| (mm * 100.0).round() as i16)
}

impl Neck {
    /// How far a texel stands out, in millimetres.
    pub(crate) fn at(&self, f: &Fine) -> f32 {
        f.iter().zip(self.0).map(|(h, k)| *h as f32 * 0.01 * k).sum()
    }

    /// How much of the light a texel is out of: 0 to 1.
    pub(crate) fn dark(&self, f: &Fine) -> f32 {
        (-self.at(f) / 12.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_neck_has_bones_and_cords_only_when_asked_and_less_under_fat() {
        let far = |s: &Settings| {
            let mut pos = Body::get().base.clone();
            shape(&mut pos, s);
            pos.iter().zip(&Body::get().base).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max)
        };
        let d = Settings::default();
        assert_eq!(far(&d), 0.0);
        for id in IDS {
            let (some, much, heavy) = (far(&d.with(id, 0.4)), far(&d.with(id, 1.0)), far(&d.with(id, 1.0).with("weight", 1.0)));
            assert!(0.004 < some && some < much && much < 0.2 && heavy < 0.4 * much, "{id}: {some} {much} {heavy}");
        }
        // Years bring it by themselves, and a slider takes it away again.
        let old = d.with("natural_age", 1.0).with("age", 90.0);
        assert!(Neck::of(&old).0.iter().all(|k| *k > 0.4), "{:?}", Neck::of(&old));
        assert!(!Neck::of(&IDS.iter().fold(old, |s, id| s.with(id, -1.0))).is_any());
    }

    #[test]
    fn both_sides_are_alike_and_the_bones_are_over_the_hollows() {
        let much = Neck([1.0; 3]);
        for p in [v(0.67, 5.43, 0.96), v(0.62, 5.54, 0.81), v(0.3, 5.7, 0.9)] {
            assert_eq!(fine(p), fine(p.with_x(-p.x)));
        }
        assert!(much.at(&fine(v(0.67, 5.425, 0.96))) > 3.0 && much.at(&fine(v(0.62, 5.54, 0.81))) < -3.0 && much.at(&fine(v(0.0, 5.56, 1.03))) < -4.0);
        assert_eq!(fine(v(0.3, 4.0, 1.7)), [0; 3]);
    }
}
