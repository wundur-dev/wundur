//! The face shaped by hand: handles on it that go where they are put, the skin between them
//! following smoothly. It goes on top of the sliders, whatever they say, and is a character's
//! own: a match to a picture uses it for what no slider reaches.
//!
//! A handle's offset is out from the middle of the face, up, and forward; those off the middle
//! are on both sides. Moving one leaves every other where it is.

use std::sync::OnceLock;

use wundur_render::glam::Vec3;

use crate::Settings;
use crate::data::Body;

pub struct Handle {
    pub id: &'static str,
    pub label: &'static str,
    /// Where about it is on the packed body, on the left: it is at the skin's nearest place.
    near: [f32; 3],
}

impl Handle {
    pub fn paired(&self) -> bool {
        self.near[0] > 0.0
    }
}

const fn handle(id: &'static str, label: &'static str, near: [f32; 3]) -> Handle {
    Handle { id, label, near }
}

pub const COUNT: usize = 27;

#[rustfmt::skip]
pub const HANDLES: [Handle; COUNT] = [
    handle("forehead", "Forehead", [0.0, 7.95, 1.45]),
    handle("skull", "Side of the skull", [0.78, 7.85, 0.55]),
    handle("temple", "Temple", [0.66, 7.60, 1.00]),
    handle("brow", "Brow bone", [0.33, 7.50, 1.42]),
    handle("eye_inner", "Inner eye corner", [0.185, 7.267, 1.375]),
    handle("eye_outer", "Outer eye corner", [0.439, 7.287, 1.351]),
    handle("lid_top", "Upper lid", [0.311, 7.332, 1.411]),
    handle("lid_bottom", "Lower lid", [0.311, 7.24, 1.405]),
    handle("nose_bridge", "Nose bridge", [0.0, 7.25, 1.50]),
    handle("nose_tip", "Nose tip", [0.0, 6.909, 1.681]),
    handle("nose_side", "Side of the nose", [0.164, 6.861, 1.485]),
    handle("nose_base", "Under the nose", [0.0, 6.744, 1.50]),
    handle("cheekbone", "Cheekbone", [0.52, 7.02, 1.22]),
    handle("cheek", "Side of the face", [0.708, 7.30, 0.73]),
    handle("cheek_low", "Cheek", [0.67, 6.95, 0.75]),
    handle("lip_top", "Upper lip", [0.0, 6.671, 1.601]),
    handle("mouth_line", "Mouth", [0.0, 6.601, 1.54]),
    handle("lip_bottom", "Lower lip", [0.0, 6.489, 1.556]),
    handle("mouth_corner", "Mouth corner", [0.267, 6.609, 1.415]),
    handle("jaw", "Jaw corner", [0.62, 6.72, 0.82]),
    handle("jaw_low", "Jaw line", [0.53, 6.56, 0.92]),
    handle("chin_side", "Side of the chin", [0.37, 6.33, 1.13]),
    handle("chin", "Chin", [0.0, 6.177, 1.403]),
    handle("ear_top", "Top of the ear", [0.822, 7.347, 0.483]),
    handle("ear_side", "Edge of the ear", [0.88, 7.24, 0.38]),
    handle("ear_bottom", "Ear lobe", [0.73, 6.82, 0.58]),
    handle("crown", "Top of the head", [0.0, 8.478, 0.316]),
];

/// The furthest a handle goes, each way (millimetres).
pub const FAR: f32 = 25.0;

/// How far round a handle the skin goes along with it (decimetres).
const REACH: f32 = 0.46;

pub fn find(id: &str) -> Option<usize> {
    HANDLES.iter().position(|h| h.id == id)
}

/// Each handle's place on the skin, on their left, and on their right for those on both sides.
pub(crate) fn places() -> &'static [[usize; 2]; COUNT] {
    static AT: OnceLock<[[usize; 2]; COUNT]> = OnceLock::new();
    AT.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let of: std::collections::BTreeSet<usize> = body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).filter(|v| body.base[*v].y > 5.8).collect();
        let nearest = |p: Vec3| *of.iter().min_by(|a, b| body.base[**a].distance_squared(p).total_cmp(&body.base[**b].distance_squared(p))).unwrap();
        std::array::from_fn(|i| {
            let left = nearest(Vec3::from(HANDLES[i].near));
            [left, nearest(body.base[left] * Vec3::new(-1.0, 1.0, 1.0))]
        })
    })
}

/// How a place this far from a handle goes along with it: smooth, and none past its reach.
fn kernel(d: f32) -> f32 {
    let r = (d / REACH).min(1.0);
    (1.0 - r).powi(4) * (4.0 * r + 1.0)
}

/// For each place of the head, how it follows each handle: how much on its own side, and how
/// much of the other side's.
fn follows() -> &'static [(usize, [[f32; 2]; COUNT])] {
    static OF: OnceLock<Vec<(usize, [[f32; 2]; COUNT])>> = OnceLock::new();
    OF.get_or_init(|| {
        let body = Body::get();
        let base = &body.base;
        // Every handle, both sides of those there are two of.
        let all: Vec<(usize, usize)> = (0..COUNT).flat_map(|i| (0..if HANDLES[i].paired() { 2 } else { 1 }).map(move |s| (i, s))).collect();
        let at: Vec<Vec3> = all.iter().map(|(i, s)| base[places()[*i][*s]]).collect();
        let n = all.len();
        // The kernel between the handles, turned round, so that each goes just where it is put.
        let mut m: Vec<Vec<f64>> = (0..n).map(|i| (0..2 * n).map(|j| if j < n { kernel(at[i].distance(at[j])) as f64 } else { f64::from(j - n == i) }).collect()).collect();
        for i in 0..n {
            let most = (i..n).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).unwrap();
            m.swap(i, most);
            let d = m[i][i];
            m[i].iter_mut().for_each(|x| *x /= d);
            let row = m[i].clone();
            for (k, r) in m.iter_mut().enumerate().filter(|r| r.0 != i) {
                let _ = k;
                let by = r[i];
                r.iter_mut().zip(&row).for_each(|(x, y)| *x -= by * y);
            }
        }
        let share = |p: Vec3| {
            let k: Vec<f64> = at.iter().map(|a| kernel(a.distance(p)) as f64).collect();
            let mut out = [[0f32; 2]; COUNT];
            for (j, (i, s)) in all.iter().enumerate() {
                out[*i][*s] = (0..n).map(|r| k[r] * m[r][n + j]).sum::<f64>() as f32;
            }
            out
        };
        // The eyes go whole, not bent: as their middles do.
        let eyes = &body.parts[1];
        let balls: std::collections::BTreeSet<usize> = body.indices[eyes.start..eyes.start + eyes.len].iter().map(|i| body.verts[*i as usize] as usize).collect();
        let middle = |left: bool| {
            let of: Vec<Vec3> = balls.iter().map(|v| base[*v]).filter(|p| (p.x > 0.0) == left).collect();
            let c = of.iter().sum::<Vec3>() / of.len() as f32;
            share(Vec3::new(c.x, c.y, c.z + 0.1))
        };
        let whole = [middle(true), middle(false)];
        (0..base.len())
            .filter(|v| at.iter().any(|a| a.distance_squared(base[*v]) < REACH * REACH))
            .map(|v| (v, if balls.contains(&v) { whole[usize::from(base[v].x < 0.0)] } else { share(base[v]) }))
            .collect()
    })
}

/// Shape the blended mesh (decimetres) by the handles set.
pub(crate) fn push(pos: &mut [Vec3], s: &Settings) {
    let set: Vec<(usize, Vec3)> = (0..COUNT).map(|i| (i, Vec3::from(s.shape()[i]) * 0.01)).filter(|h| h.1 != Vec3::ZERO).collect();
    if set.is_empty() {
        return;
    }
    const OTHER: Vec3 = Vec3::new(-1.0, 1.0, 1.0);
    for (v, by) in follows() {
        pos[*v] += set.iter().map(|(i, d)| *d * by[*i][0] + *d * OTHER * by[*i][1]).sum::<Vec3>();
    }
}

/// Lower the upper lids over the eyes, or raise them, by the slider for it: a share of how far
/// the eyes are open, between corners and over pupils that stay where they are.
pub(crate) fn lids(pos: &mut [Vec3], heavy: f32, uneven: f32) {
    if heavy == 0.0 && uneven == 0.0 {
        return;
    }
    let (top, low) = (find("lid_top").expect("the upper lid"), find("lid_bottom").expect("the lower lid"));
    let body = Body::get();
    let eyes = &body.parts[1];
    let balls: std::collections::BTreeSet<usize> = body.indices[eyes.start..eyes.start + eyes.len].iter().map(|i| body.verts[*i as usize] as usize).collect();
    let was = balls.iter().map(|v| pos[*v]).collect::<Vec<_>>();
    let ball = |left: bool| {
        let of: Vec<Vec3> = was.iter().copied().filter(|p| (p.x > 0.0) == left).collect();
        let (lo, hi) = of.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let c = (lo + hi) * 0.5;
        (c, of.iter().map(|p| p.distance(c)).fold(0.0, f32::max))
    };
    let balls_at = [ball(true), ball(false)];
    let down: [f32; 2] = std::array::from_fn(|side| {
        let open = pos[places()[top][side]].y - pos[places()[low][side]].y;
        // The one side lower than it was: the other stays.
        let heavy = (heavy + if side == 0 { uneven.max(0.0) } else { (-uneven).max(0.0) }).min(1.7);
        -open.max(0.0) * heavy * if heavy > 0.0 { 0.42 } else { 0.3 }
    });
    for (v, by) in follows().iter().filter(|x| !balls.contains(&x.0)) {
        // Nothing under the eyes goes with them.
        let above = crate::hairdo::smooth(7.24, 7.29, body.base[*v].y);
        let d = (by[top][0] * down[0] + by[top][1] * down[1]) * above;
        if d.abs() < 1e-5 {
            continue;
        }
        // Along the eye, whose front bulges out, and never into it.
        let (c, r) = balls_at[usize::from(body.base[*v].x < 0.0)];
        let far = pos[*v].distance(c);
        pos[*v].y += d;
        if far < r * 1.35 && pos[*v].z > c.z {
            pos[*v] = c + (pos[*v] - c).normalize_or(Vec3::Z) * far;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upper lids come down and go up, and nothing else of the eyes moves.
    #[test]
    fn lids_move_between_corners_that_stay() {
        let base = &Body::get().base;
        for heavy in [1.0, 0.4, -1.0] {
            let mut pos = base.clone();
            lids(&mut pos, heavy, 0.0);
            let by = |id: &str| { let [l, r] = places()[find(id).unwrap()]; [pos[l] - base[l], pos[r] - base[r]] };
            assert!(by("lid_top").iter().all(|d| d.y * heavy < -0.008 * heavy.abs()), "{:?}", by("lid_top"));
            for id in ["eye_inner", "eye_outer", "lid_bottom", "brow"] {
                assert!(by(id).iter().all(|d| d.length() < 0.002), "{id}: {:?}", by(id));
            }
            assert_eq!(crate::likeness::pupils(&pos, 1.0), crate::likeness::pupils(base, 1.0));
        }
        let mut pos = base.clone();
        lids(&mut pos, 0.0, 0.0);
        assert!(pos == *base);
    }

    #[test]
    fn a_slider_called_after_a_corner_of_the_eye_moves_that_one() {
        let was = crate::body::places_of(&Settings::default());
        for (corner, other) in [("eye_inner", "eye_outer"), ("eye_outer", "eye_inner")] {
            let label = HANDLES[find(corner).unwrap()].label;
            let slider = crate::SLIDERS.iter().find(|s| s.label == label).unwrap().id;
            for to in [-1.0, 1.0] {
                let now = crate::body::places_of(&Settings::default().with(slider, to));
                let up = |id: &str| places()[find(id).unwrap()].map(|i| (now[i].y - was[i].y) * to * 1000.0);
                assert!(up(corner).iter().all(|y| *y > 1.5) && up(other).iter().all(|y| y.abs() < 0.5), "{label} at {to} moves it by {:.1?} mm, the other one by {:.1?}", up(corner), up(other));
            }
        }
    }

    #[test]
    fn a_handle_goes_where_it_is_put_and_the_others_stay() {
        let base = &Body::get().base;
        let mut ids = std::collections::HashSet::new();
        for (i, h) in HANDLES.iter().enumerate() {
            let [l, r] = places()[i];
            assert!(ids.insert(l), "{} is where another is", h.id);
            assert!(base[l].distance(Vec3::from(h.near)) < 0.07, "{} is {} from its place", h.id, base[l].distance(Vec3::from(h.near)));
            assert_eq!(h.paired(), l != r, "{}", h.id);
        }
        for (i, h) in HANDLES.iter().enumerate() {
            let mut s = Settings::default();
            let to = [if h.paired() { 3.0 } else { 0.0 }, 2.0, -1.0];
            assert!(s.put(h.id, to));
            let mut pos = base.clone();
            push(&mut pos, &s);
            for (j, o) in HANDLES.iter().enumerate() {
                let by = pos[places()[j][0]] - base[places()[j][0]];
                let want = if i == j { Vec3::from(to) * 0.01 } else { Vec3::ZERO };
                assert!(by.distance(want) < 1e-3, "{} moves {} by {by}", h.id, o.id);
            }
            let r = places()[i][1];
            assert!((pos[r] - base[r]).distance(Vec3::new(-to[0], to[1], to[2]) * 0.01) < 1e-3);
            // Nothing overshoots, and the body stays.
            let most = pos.iter().zip(base).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(most < 0.06, "{} pushes {most}", h.id);
            assert!(pos.iter().zip(base).filter(|p| p.1.y < 5.3).all(|(a, b)| a == b));
        }
    }
}
