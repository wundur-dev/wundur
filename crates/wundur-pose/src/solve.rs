//! The maths: two-bone reach, fitting a held object to two hands, and pointing an object.
//! Ported from the Fort Ruckus pose editor (`soldier-anim.js` `reach`, `hold-fit.js`), made
//! independent of any one rig: bones are given by their rest directions, not assumed to hang
//! down.

use wundur_render::glam::{Mat3, Quat, Vec3};

/// Where an elbow (or knee) goes and where the hand (or foot) ends up when a two-bone limb
/// from `shoulder` reaches for `target`: bones `upper` and `lower` long, the elbow bending
/// toward `pole` (a direction from the shoulder). The hand stops short of a target out of reach.
pub fn reach(shoulder: Vec3, upper: f32, lower: f32, target: Vec3, pole: Vec3) -> (Vec3, Vec3) {
    let d = target - shoulder;
    let len = d.length();
    let u = if len > 1e-6 { d / len } else { Vec3::NEG_Y };
    let dist = len.clamp((upper - lower).abs() + 1e-4, upper + lower - 1e-4);
    let mut p = pole - u * pole.dot(u);
    if p.length_squared() < 1e-10 {
        p = u.any_orthonormal_vector();
    }
    let p = p.normalize();
    let along = (upper * upper - lower * lower + dist * dist) / (2.0 * dist);
    let elbow = shoulder + u * along + p * (upper * upper - along * along).max(0.0).sqrt();
    (elbow, shoulder + u * dist)
}

/// The shortest turn taking direction `from` to `to`.
pub fn arc(from: Vec3, to: Vec3) -> Quat {
    let (a, b) = (from.normalize_or_zero(), to.normalize_or_zero());
    if a == Vec3::ZERO || b == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(a, b)
}

/// The turn that takes an object's own `axis` to `dir`, with its own `side` as near `toward`
/// as it can go.
pub fn aim(axis: Vec3, side: Vec3, dir: Vec3, toward: Vec3) -> Quat {
    let basis = |a: Vec3, s: Vec3| -> Mat3 {
        let a = a.normalize_or(Vec3::Y);
        let mut s = s - a * s.dot(a);
        if s.length_squared() < 1e-8 {
            s = a.any_orthonormal_vector();
        }
        let s = s.normalize();
        Mat3::from_cols(a, s, a.cross(s))
    };
    let own = basis(axis, side);
    let want = basis(dir, toward);
    Quat::from_mat3(&(want * own.transpose())).normalize()
}

/// Place an object so its two hold points `a` and `b` (its own frame) land on `ta` and `tb`:
/// the line between the holds along the line between the targets, centred between them, with
/// its own `side` turned as near `toward` as it can go. Returns (where its pivot goes, its turn).
pub fn fit_two(a: Vec3, b: Vec3, ta: Vec3, tb: Vec3, side: Vec3, toward: Vec3) -> (Vec3, Quat) {
    let q = aim(b - a, side, tb - ta, toward);
    let at = (ta + tb) * 0.5 - q * ((a + b) * 0.5);
    (at, q)
}

/// Which way an object points: its own `axis` along `dir`, its own `side` toward `toward`.
#[derive(Clone, Copy, Debug)]
pub struct Pointing {
    pub axis: Vec3,
    pub side: Vec3,
    pub dir: Vec3,
    pub toward: Vec3,
}

/// A best guess from a rule: the object pointed along `dir` (side toward `toward`), its point
/// `anchor` (own frame) near `anchor_at`, then moved to where each hand can reach its hold
/// (`holds`: hold point, shoulder, reach), staying as near the rule's spot as it can. Sliding
/// along its length is cheap, moving off its line costs more. `unit` is a step (about a voxel).
pub fn best_guess(p: Pointing, anchor: Vec3, anchor_at: Vec3, holds: &[(Vec3, Vec3, f32)], unit: f32) -> (Vec3, Quat) {
    let Pointing { axis, side, dir, toward } = p;
    let q = aim(axis, side, dir, toward);
    let along = dir.normalize_or(Vec3::Z);
    let u = (q * side).normalize_or(Vec3::Y);
    let v = along.cross(u);
    let at0 = anchor_at - q * anchor;
    let mut best = (f32::MAX, at0);
    for si in -32..=24 {
        let s = si as f32 * 0.5;
        for i in -5..=5 {
            for j in -5..=5 {
                let at = at0 + (along * s + u * i as f32 + v * j as f32) * unit;
                let mut cost = 0.002 * s * s + 0.02 * (i * i + j * j) as f32;
                for &(hold, shoulder, reach) in holds {
                    let over = ((q * hold + at).distance(shoulder) - reach) / unit;
                    if over > 0.0 {
                        cost += 4.0 * over * over;
                    }
                }
                if cost < best.0 {
                    best = (cost, at);
                }
            }
        }
    }
    (best.1, q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_lands_the_hand_and_keeps_bone_lengths() {
        let s = Vec3::new(0.0, 1.0, 0.0);
        let t = Vec3::new(0.1, 0.8, 0.25);
        let (e, h) = reach(s, 0.2, 0.2, t, Vec3::new(0.0, -0.3, -1.0));
        assert!(h.distance(t) < 1e-4);
        assert!((e.distance(s) - 0.2).abs() < 1e-4 && (e.distance(h) - 0.2).abs() < 1e-4);
        assert!(e.z < h.z, "the elbow bends back, toward the pole");
        let (_, short) = reach(s, 0.2, 0.2, Vec3::new(0.0, 1.0, 1.0), Vec3::NEG_Z);
        assert!((short.distance(s) - 0.4).abs() < 1e-3, "out of reach: the arm straight toward it");
    }

    #[test]
    fn fit_two_puts_the_holds_on_the_hands_with_the_side_down() {
        let (a, b) = (Vec3::new(0.0, -0.1, 0.07), Vec3::new(0.0, 0.11, 0.05));
        let (ta, tb) = (Vec3::new(-0.1, 0.6, 0.2), Vec3::new(0.0, 0.62, 0.41));
        let (at, q) = fit_two(a, b, ta, tb, Vec3::Z, Vec3::NEG_Y);
        let (pa, pb) = (q * a + at, q * b + at);
        let gap_before = a.distance(b) - ta.distance(tb);
        assert!((pa.distance(ta) - gap_before.abs() * 0.5).abs() < 1e-3);
        assert!(((pb - pa).normalize() - (tb - ta).normalize()).length() < 1e-4);
        assert!((q * Vec3::Z).y < 0.0, "magazine down");
    }

    #[test]
    fn best_guess_slides_to_where_hands_reach() {
        let holds = [(Vec3::new(0.0, -0.1, 0.0), Vec3::new(-0.2, 0.7, 0.0), 0.3)];
        let (at, q) = best_guess(Pointing { axis: Vec3::Y, side: Vec3::Z, dir: Vec3::Z, toward: Vec3::NEG_Y }, Vec3::new(0.0, -0.3, 0.0), Vec3::new(-0.1, 0.7, 0.35), &holds, 0.02);
        let hold = q * holds[0].0 + at;
        assert!(hold.distance(holds[0].1) <= 0.3 + 0.03, "{hold:?}");
        assert!(((q * Vec3::Y) - Vec3::Z).length() < 1e-4, "pointing forward");
    }
}
