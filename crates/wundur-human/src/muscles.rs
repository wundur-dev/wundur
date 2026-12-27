//! What stands out under the skin: bones where there is little over them, and muscles where there
//! is little fat. The mesh is too coarse for either, so both are in the skin's relief, by where
//! a place is on the body ([`crate::painting::stood`]).

use wundur_render::glam::{Vec2, Vec3};

use crate::doc::Settings;
use crate::hairdo::smooth;

/// How deep the deepest of it is, in texels: some millimetres.
pub const DEEP: f32 = 8.0;

/// How much of each shows on somebody: bones, muscles, the chest's muscles, and abs over what
/// their own slider says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shows {
    pub bones: f32,
    pub muscles: f32,
    pub chest: f32,
    pub abs: f32,
}

impl Shows {
    pub fn of(s: &Settings) -> Shows {
        let (own, natural) = (s.of("definition"), s.of("natural_build"));
        let (muscle, weight, man) = (s.of("muscle"), s.of("weight"), s.of("masculine"));
        // Fat hides it, on a woman sooner.
        let lean = smooth(0.95, 0.35, weight + 0.08 * (1.0 - man));
        let strong = smooth(0.3, 1.0, muscle);
        let muscles = (own + natural * lean * (0.12 + 0.75 * strong)).clamp(0.0, 1.0);
        let old = 1.0 - 0.5 * smooth(50.0, 85.0, s.of("age"));
        Shows {
            bones: (0.5 * own + natural * (0.85 * smooth(0.95, 0.1, weight)) * (1.0 - 0.35 * strong)).clamp(0.0, 1.0),
            muscles: muscles * old,
            // A bust is over it.
            chest: muscles * old * smooth(0.35, 0.8, man),
            abs: (natural * smooth(0.55, 1.0, muscle) * smooth(0.75, 0.3, weight) * 0.7 * old).clamp(0.0, 1.0),
        }
    }
}

/// How near `p` is to a line of so much width: 1 on it, 0 well off it.
fn near(p: Vec2, a: Vec2, b: Vec2, wide: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    // Its ends run out.
    (-(p.distance(a.lerp(b, t)) / wide).powi(2)).exp() * (0.25 + 0.75 * (4.0 * t * (1.0 - t)).sqrt())
}

/// A rounded swelling.
fn dome(p: Vec2, at: Vec2, radii: Vec2) -> f32 {
    let q = ((p - at) / radii).length_squared();
    if q >= 1.0 { 0.0 } else { (1.0 - q).powi(2) }
}

/// Up from an edge: 0 before it, high just behind it, and falling off over `long`.
fn edge(d: f32, sharp: f32, long: f32) -> f32 {
    smooth(-sharp, sharp, d) * (-(d.max(0.0) / long).powi(2)).exp()
}

/// Where a limb's bone is.
struct Limb {
    from: Vec3,
    to: Vec3,
}

const UPPER_ARM: Limb = Limb { from: Vec3::new(1.53, 4.96, 0.58), to: Vec3::new(3.10, 3.24, 0.56) };
const THIGH: Limb = Limb { from: Vec3::new(0.94, 0.49, 0.80), to: Vec3::new(1.34, -3.19, 1.11) };
const SHIN: Limb = Limb { from: Vec3::new(1.34, -3.19, 1.11), to: Vec3::new(1.63, -6.96, 0.93) };

impl Limb {
    /// How far along it `p` is (0 to 1), and what is left across it.
    fn along(&self, p: Vec3) -> (f32, Vec3) {
        let d = self.to - self.from;
        let t = (p - self.from).dot(d) / d.length_squared();
        (t, p - self.from - d * t)
    }
}

/// Bones: collarbones, the spine, shoulder blades, hips, kneecaps and shins.
pub fn bones(p: Vec3) -> f32 {
    let q = Vec2::new(p.x.abs(), p.y);
    let v = Vec2::new;
    let mut h = 0.0;
    if p.y > -0.4 && q.x < 1.7 {
        let front = smooth(0.75, 1.1, p.z);
        let back = 1.0 - smooth(0.45, 0.8, p.z);
        if p.y > 4.2 {
            let front = smooth(0.35, 0.7, p.z);
            let bone = near(q, v(0.14, 5.3), v(1.4, 5.5), 0.085);
            // Hollow over it and, less, under it.
            let over = near(q, v(0.3, 5.52), v(1.1, 5.72), 0.12);
            let under = near(q, v(0.5, 5.12), v(1.3, 5.26), 0.14);
            let notch = dome(q, v(0.0, 5.38), v(0.14, 0.16));
            h += front * (1.5 * bone - 0.8 * over - 0.55 * under - 0.8 * notch);
        }
        // The spine's furrow, and the two cords beside it.
        let long = smooth(0.75, 1.3, p.y) * smooth(5.3, 4.5, p.y);
        h += back * long * (-0.6 * (-(q.x / 0.11).powi(2)).exp() + 0.25 * smooth(2.9, 2.0, p.y) * (-((q.x - 0.3) / 0.15).powi(2)).exp());
        // A shoulder blade's inner edge and its corner.
        let blade = near(q, v(0.6, 4.7), v(0.8, 3.6), 0.17);
        let inside = near(q, v(0.45, 4.6), v(0.58, 3.7), 0.13);
        h += back * (0.5 * blade - 0.35 * inside);
        h -= back * 0.45 * dome(q, v(0.42, 1.05), v(0.16, 0.18));
        // The front of a hip.
        h += front * smooth(1.0, 1.2, p.z) * 0.45 * near(q, v(1.38, 1.2), v(1.05, 0.65), 0.12);
    }
    if p.y < -2.4 {
        let front = smooth(1.15, 1.35, p.z);
        h += front * (0.65 * dome(q, v(1.31, -3.08), v(0.27, 0.32)) - 0.3 * near(q, v(1.0, -2.9), v(1.05, -3.3), 0.1) - 0.3 * near(q, v(1.62, -2.85), v(1.63, -3.3), 0.1) + 0.3 * dome(q, v(1.36, -3.62), v(0.13, 0.16)));
        h += smooth(0.95, 1.15, p.z) * 0.3 * near(q, v(1.38, -3.8), v(1.55, -6.4), 0.09);
    }
    h
}

/// Muscles, but for the chest's: shoulders, arms, back, thighs and calves.
pub fn muscles(p: Vec3) -> f32 {
    let q = Vec2::new(p.x.abs(), p.y);
    let v = Vec2::new;
    let m = Vec3::new(q.x, p.y, p.z);
    let mut h = 0.0;
    // The arm: how far along, and which way round it: 0 in front, 90 the outside, 180 behind.
    let (t, off) = UPPER_ARM.along(m);
    if q.x > 1.35 && t > -0.35 && t < 1.05 && off.length() < 1.0 {
        let round = off.dot(Vec3::new(0.739, 0.674, 0.0)).atan2(off.z).to_degrees();
        let on = smooth(1.35, 1.65, q.x) * smooth(1.05, 0.9, t);
        let turn = |a: f32| ((round - a + 540.0).rem_euclid(360.0) - 180.0) / 60.0;
        // The shoulder's, down to a point on the outside.
        let ends = 0.02 + 0.5 * (-(turn(80.0) / 1.05).powi(2)).exp();
        let outside = smooth(1.75, 1.0, turn(80.0).abs());
        h += on * outside * (0.7 * edge((ends - t) * 1.7, 0.16, 0.8) - 0.2 * (-((t - ends) * 1.7 / 0.16).powi(2)).exp());
        // In front and behind, with a furrow between them on both sides.
        let along = |a: f32, b: f32| smooth(a - 0.18, a + 0.1, t) * smooth(b + 0.1, b - 0.12, t);
        h += on * 0.6 * along(0.35, 0.85) * (1.0 - (turn(5.0) / 0.85).powi(2)).max(0.0);
        h += on * 0.5 * along(0.25, 0.7) * (1.0 - (turn(195.0) / 0.95).powi(2)).max(0.0);
        for a in [75.0, -80.0] {
            h -= on * 0.4 * along(0.45, 0.88) * (-(turn(a) / 0.22).powi(2)).exp();
        }
    }
    if p.y > 0.4 && q.x < 1.75 {
        let back = 1.0 - smooth(0.4, 0.75, p.z);
        let side = smooth(0.95, 1.2, q.x);
        // The wide ones of the back, from the small of it to the armpits, and that over the
        // shoulder blades to the neck.
        let line = |a: Vec2, b: Vec2| (b - a).normalize().perp_dot(q - a);
        let lat = line(v(1.35, 2.75), v(0.2, 1.55));
        h += back * smooth(4.2, 3.6, p.y) * 0.5 * edge(-lat, 0.12, 0.9);
        let trap = line(v(0.05, 2.9), v(1.05, 4.75));
        h += back * smooth(2.8, 3.3, p.y) * smooth(5.0, 4.3, p.y) * 0.4 * edge(trap, 0.17, 0.5);
        h -= back * 0.35 * near(q, v(0.8, 3.75), v(1.4, 4.35), 0.11);
        // Fingers on the ribs under the arm.
        let ribs = smooth(0.5, 0.8, p.z) * smooth(1.75, 1.4, p.z) * side * smooth(2.3, 2.6, p.y) * smooth(3.7, 3.45, p.y);
        h += ribs * 0.2 * ((p.y + 0.55 * (p.z - 1.1)) * std::f32::consts::TAU / 0.36).sin();
    }
    if (-3.2..0.2).contains(&p.y) && m.x > 0.2 {
        let (t, off) = THIGH.along(m);
        let front = smooth(1.15, 1.45, p.z - 0.3 * t);
        let on = smooth(0.05, 0.25, t);
        // Down the middle, the two over the knee, the inner one lower and rounder.
        let x = off.x;
        h += front * on * 0.5 * smooth(0.86, 0.66, t) * (-(x / 0.24).powi(2)).exp();
        h += front * 0.75 * dome(v(x, p.y), v(-0.36, -2.55), v(0.3, 0.55));
        h += front * 0.55 * dome(v(x, p.y), v(0.4, -2.05), v(0.26, 0.95));
        h -= front * on * smooth(0.9, 0.75, t) * 0.25 * ((-((x - 0.23) / 0.07).powi(2)).exp() + (-((x + 0.21) / 0.07).powi(2)).exp());
        // Behind: two cords to the sides of the knee.
        let back = 1.0 - smooth(0.7, 1.0, p.z);
        h += back * smooth(0.3, 0.5, t) * smooth(1.0, 0.86, t) * (0.4 * ((-((x - 0.24) / 0.17).powi(2)).exp() + (-((x + 0.24) / 0.17).powi(2)).exp()) - 0.35 * (-(x / 0.1).powi(2)).exp());
        // Along the outside, a flat band.
        h -= smooth(0.35, 0.5, x) * smooth(0.25, 0.4, t) * smooth(0.95, 0.8, t) * 0.3 * (-((p.z - 1.0) / 0.13).powi(2)).exp();
    }
    if (-7.0..-3.1).contains(&p.y) {
        let (t, off) = SHIN.along(m);
        let back = 1.0 - smooth(0.7, 0.95, p.z);
        // The calf's two halves end in a step, the inner one lower.
        let ends = if off.x < 0.0 { 0.53 } else { 0.47 };
        let half = (-((off.x.abs() - 0.24) / 0.2).powi(2)).exp();
        h += back * smooth(0.04, 0.2, t) * (0.75 * half * edge((ends - t) * 3.8, 0.13, 1.1) - 0.3 * smooth(0.55, 0.45, t) * (-(off.x / 0.08).powi(2)).exp());
        // Outside the shin.
        h += smooth(0.95, 1.15, p.z) * 0.35 * dome(v(off.x, t), v(0.22, 0.32), v(0.2, 0.3));
    }
    h
}

/// The chest's: a plate from the breastbone to the armpit, with an edge below.
pub fn chest(p: Vec3) -> f32 {
    let front = smooth(1.0, 1.35, p.z);
    let x = p.x.abs();
    if front <= 0.0 || !(3.0..5.6).contains(&p.y) || x > 1.7 {
        return 0.0;
    }
    // Its lower edge: from the breastbone out and up to the arm.
    let (mid, out) = ((1.0 - x / 0.5).max(0.0), (x - 0.7).max(0.0));
    let low = 3.52 + 0.26 * mid * mid + 0.9 * out.powf(1.6);
    let steep = 1.44 * out.powf(0.6);
    let d = (p.y - low) / (1.0 + steep * steep).sqrt();
    let plate = edge(d, 0.13, 0.75) * smooth(0.02, 0.22, x) * smooth(1.65, 1.35, x);
    let bone = (-(x / 0.075).powi(2)).exp() * smooth(3.5, 3.8, p.y) * smooth(5.3, 4.9, p.y);
    front * (0.85 * plate - 0.35 * bone - 0.15 * smooth(1.6, 1.2, x) * (-((d + 0.12) / 0.12).powi(2)).exp())
}
