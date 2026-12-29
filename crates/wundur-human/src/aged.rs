//! What years do to a face: it thins and sinks where there was fat, and what is left hangs. The
//! packed body's old targets are of people about sixty with firm skin; this is the rest. The
//! wrinkles are apart ([`crate::creases`]).
//!
//! `natural_age` is how much of it comes with age by itself. The sliders of its group add to that
//! or take away at any age.

use std::sync::OnceLock;

use wundur_render::glam::Vec3;

use crate::Settings;
use crate::data::Body;
use crate::hairdo::smooth;
use crate::painting::drift;
use crate::sheet::{self, N};

/// How far someone is on the way from about forty to ninety, 0 to 1, when age is as it happens.
pub fn years(s: &Settings) -> f32 {
    s.of("natural_age") * ((s.of("age") - 38.0) / 52.0).clamp(0.0, 1.0).powf(1.15)
}

/// How much there is of one of [`HANGS`]: what comes with age, and what its slider says.
pub fn much(s: &Settings, id: &str) -> f32 {
    (years(s) + s.of(id)).clamp(0.0, 1.6)
}

/// Sliders that go along with age, and how far by ninety.
const ALONG: [(&str, f32); 21] = [
    ("upper_lip", -0.55), ("lower_lip", -0.5), ("upper_lip_height", -0.2), ("mouth_corners", -0.22), ("nose_length", 0.18), ("nose_tip", -0.28), ("nose_width", 0.12), ("ear_size", 0.45), ("ear_lobe", 0.35),
    ("lid_heavy", 0.42), ("eye_open", -0.1), ("eye_size", -0.12), ("brow_height", -0.15), ("neck_width", -0.3), ("arms", -0.25), ("forearms", -0.2), ("head_forward", 0.3), ("upper_back", -0.3), ("shoulder_roll", -0.2), ("height", -0.035), ("muscle", -0.12),
];

/// The settings with what age does to other sliders.
pub fn on(s: &Settings) -> Settings {
    let (old, gaunt) = (years(s), much(s, "gaunt"));
    let mut out = *s;
    if old > 0.0 {
        for (id, by) in ALONG {
            out.set(id, s.of(id) + by * old);
        }
    }
    if gaunt > 0.0 {
        // Someone heavy keeps a full face longer.
        let thin = 1.0 - 0.6 * smooth(0.6, 1.0, s.of("weight"));
        for (id, by) in [("cheeks", -0.3), ("cheek_hollow", -0.5), ("temple_width", -0.3)] {
            out.set(id, s.of(id) + by * gaunt * thin);
        }
    }
    out
}

/// How a place of the head moves with each, on the left (decimetres).
type Hang = [Vec3; HANGS.len()];

pub const HANGS: [&str; 5] = ["jowls", "eye_bags", "cheek_folds", "loose_neck", "gaunt"];

fn hung(p: Vec3) -> Hang {
    let q = Vec3::new(p.x.abs(), p.y, p.z);
    let spot = |c: [f32; 3], r: [f32; 3]| (-((q - Vec3::from(c)) / Vec3::from(r)).length_squared()).exp();
    let mut out = [Vec3::ZERO; HANGS.len()];
    let front = smooth(0.35, 0.75, q.z);
    // The cheek slides down over the jaw beside the chin, where it is held.
    out[0] = Vec3::new(0.026, -0.082, 0.03) * spot([0.41, 6.45, 1.12], [0.17, 0.17, 0.26])
        + Vec3::new(0.02, -0.045, 0.01) * spot([0.5, 6.7, 1.0], [0.16, 0.2, 0.25])
        + Vec3::new(-0.014, 0.012, -0.018) * spot([0.23, 6.281, 1.27], [0.085, 0.11, 0.16]);
    // A bag, and the hollow under it.
    let inner = smooth(0.1, 0.2, q.x);
    out[1] = (Vec3::new(0.004, -0.02, 0.055) * spot([0.3, 7.145, 1.42], [0.15, 0.05, 0.2]) + Vec3::new(0.0, 0.0, -0.05) * spot([0.29, 7.035, 1.38], [0.17, 0.042, 0.2])) * inner;
    // Along the line from the nose's wing past the mouth's corner: pulled in, and full beside it.
    let (a, b) = (Vec3::new(0.215, 6.89, 1.45), Vec3::new(0.35, 6.56, 1.33));
    let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    let off = q - a.lerp(b, t);
    // Outside is where the cheek is.
    let side = off.x * 0.925 + off.y * 0.38;
    let near = (-(off.length() / 0.17).powi(2)).exp() * front;
    out[2] = Vec3::new(0.0, 0.0, -0.028) * (-((side + 0.01) / 0.04).powi(2)).exp() * near + Vec3::new(0.004, -0.02, 0.036) * (-((side - 0.075) / 0.06).powi(2)).exp() * near
        + Vec3::new(0.0, 0.0, -0.025) * spot([0.3, 6.47, 1.34], [0.045, 0.1, 0.15]);
    // Skin that hangs from the chin to the throat, with two cords in it.
    let under = smooth(6.24, 6.1, q.y) * smooth(5.35, 5.75, q.y) * smooth(0.3, 0.62, q.z);
    let cord = |x: f32, w: f32| (-((q.x - x) / w).powi(2)).exp();
    out[3] = (Vec3::new(0.0, -0.05, 0.075) * cord(0.0, 0.16) * smooth(5.5, 6.0, q.y) + Vec3::new(0.0, 0.0, 0.045) * cord(0.15, 0.045) + Vec3::new(0.0, 0.0, -0.03) * cord(0.27, 0.07)) * under;
    // Sockets, temples, and under the cheekbones.
    out[4] = Vec3::new(0.0, 0.0, -0.03) * spot([0.22, 7.4, 1.4], [0.09, 0.06, 0.15]) + Vec3::new(-0.035, 0.0, -0.012) * spot([0.62, 7.6, 1.05], [0.15, 0.2, 0.25])
        + Vec3::new(-0.035, 0.0, -0.025) * spot([0.52, 6.83, 1.08], [0.14, 0.15, 0.22]);
    out
}

/// The head's places that move, with how. Eyes, teeth and what else is inside stay.
fn hangs() -> &'static [(usize, Hang)] {
    static OF: OnceLock<Vec<(usize, Hang)>> = OnceLock::new();
    OF.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let of: std::collections::BTreeSet<usize> = body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).collect();
        of.into_iter()
            .filter(|v| body.base[*v].y > 5.2)
            .map(|v| {
                let p = body.base[v];
                let side = Vec3::new(p.x.signum(), 1.0, 1.0);
                (v, hung(p).map(|d| d * side))
            })
            .filter(|x| x.1.iter().any(|d| d.length_squared() > 1e-8))
            .collect()
    })
}

/// Let the blended mesh (decimetres) hang by the settings.
pub(crate) fn shape(pos: &mut [Vec3], s: &Settings) {
    let by = HANGS.map(|id| much(s, id));
    if by == [0.0; HANGS.len()] {
        return;
    }
    for (v, d) in hangs() {
        pos[*v] += d.iter().zip(by).map(|(d, k)| *d * k).sum::<Vec3>();
    }
}

/// How spotted and how mottled old skin is at each texel of the skin's picture.
fn marks() -> &'static [[u8; 3]] {
    static AT: OnceLock<Vec<[u8; 3]>> = OnceLock::new();
    AT.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let run = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0;
        // Half as fine as the picture is enough.
        const H: usize = N / 2;
        let halves: Vec<Vec<[u8; 3]>> = [false, true].into_iter().map(|head| {
            let tris: Vec<u32> = run.iter().filter(|t| sheet::on_head(t[0] as usize) == head).flatten().copied().collect();
            let uv = if head { sheet::head() } else { &body.uv };
            let of = |k: usize| crate::paint::spread(uv, &tris, &body.verts.iter().map(|v| body.base[*v as usize][k]).collect::<Vec<_>>(), H);
            let (x, y, z) = (of(0), of(1), of(2));
            let mut out = vec![[0; 3]; H * H];
            std::thread::scope(|s| {
                for (part, out) in out.chunks_mut(H * H / 8).enumerate() {
                    let (x, y, z) = (&x, &y, &z);
                    s.spawn(move || {
                        for (i, o) in out.iter_mut().enumerate() {
                            let i = part * (H * H / 8) + i;
                            let p = Vec3::new(x[i], y[i], z[i]);
                            if p != Vec3::ZERO {
                                *o = marked(p, head).map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                            }
                        }
                    });
                }
            });
            out
        }).collect();
        (0..H).flat_map(|y| halves.iter().flat_map(move |h| h[y * H..(y + 1) * H].iter().copied())).collect()
    })
}

/// Another number out of one between 0 and 1.
fn chance_of(luck: f32) -> f32 {
    (luck * 37.0).fract()
}

/// Spots, dark patches and small broken veins at a place on the packed body.
fn marked(p: Vec3, head: bool) -> [f32; 3] {
    let n = |mm: f32, seed: u32| drift(p * (100.0 / mm), seed);
    let q = Vec3::new(p.x.abs(), p.y, p.z);
    // Where the sun gets: temples, the sides of the cheeks, the forehead's top, and the hands.
    let sun = if head {
        (smooth(0.38, 0.6, q.x) * smooth(6.5, 6.85, p.y) + 0.45 * smooth(7.6, 7.95, p.y) + 0.12).min(1.0) * smooth(-0.2, 0.3, p.z)
    } else {
        // And what an open collar leaves bare.
        let open = smooth(4.7, 5.2, p.y) * smooth(1.1, 0.5, q.x) * smooth(0.3, 0.7, p.z);
        0.05 + 0.95 * smooth(5.2, 6.3, q.x).max(0.55 * open)
    };
    // Spots of several sizes, their edges uneven, few of them large.
    let mut spot = 0.0f32;
    for (size, seed, most) in [(15.0, 71, 0.3), (8.0, 72, 0.33), (4.5, 73, 0.3)] {
        let round = p * (100.0 / size) + Vec3::new(n(5.0, seed + 10), n(5.0, seed + 11), n(5.0, seed + 12)) * 0.13;
        let (d, luck) = crate::natural::cell(round, seed);
        let r = 0.36 * smooth(1.0 - most * sun, 1.0, luck);
        if r > 0.03 {
            spot = spot.max(smooth(r * 1.12, r * 0.45, d) * (0.25 + 0.55 * chance_of(luck)) * (0.8 + 0.2 * n(2.0, 75)));
        }
    }
    let patch = smooth(-0.1, 0.55, 0.6 * n(24.0, 77) + 0.45 * n(9.0, 78)) * (0.35 + 0.65 * sun);
    let near = |c: [f32; 3], r: [f32; 3]| (-((q - Vec3::from(c)) / Vec3::from(r)).length_squared()).exp();
    let red = if head { near([0.42, 6.86, 1.3], [0.2, 0.2, 0.35]).max(near([0.1, 6.9, 1.6], [0.13, 0.13, 0.2])) } else { 0.0 };
    let vein = smooth(0.13, 0.02, (n(6.0, 80) + 0.4 * n(2.4, 81)).abs()) * smooth(0.0, 0.5, n(11.0, 82)) * red;
    [spot, patch, vein]
}

/// Lay it on the skin's picture, as much as `skin` has it at each texel.
pub(crate) fn color(px: &mut [u8], spots: f32, worn: f32, skin: impl Fn(usize) -> f32 + Sync) {
    let (marks, skin) = (marks(), &skin);
    let run = N * 2 * (N / 8);
    std::thread::scope(|s| {
        for (part, px) in px.chunks_mut(run * 4).enumerate() {
            s.spawn(move || {
                for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let i = part * run + i;
                    let k = skin(i);
                    if k <= 0.0 {
                        continue;
                    }
                    let (x, y) = (i % (N * 2), i / (N * 2));
                    let [spot, patch, vein] = marks[y / 2 * N + x / 2].map(|v| v as f32 / 255.0);
                    let (spot, patch, vein) = (spot * spots.min(1.4) * k, patch * worn.min(1.4) * k, vein * worn.min(1.4) * k);
                    let c = [p[0] as f32, p[1] as f32, p[2] as f32];
                    // Thin skin is paler and greyer, with less blood in it but where veins broke.
                    let grey = 0.3 * c[0] + 0.55 * c[1] + 0.15 * c[2];
                    let pale = 0.2 * worn.min(1.2) * k;
                    for (j, (s, (d, v))) in [0.3, 0.42, 0.5].into_iter().zip([(0.16, 0.05), (0.23, 0.26), (0.26, 0.22)]).enumerate() {
                        let to = c[j] + (grey * [1.06, 1.0, 0.92][j] - c[j]) * pale;
                        p[j] = (to * (1.0 - s * spot) * (1.0 - d * patch) * (1.0 - v * vein)).clamp(0.0, 255.0) as u8;
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_hangs_with_age_only_when_age_is_as_it_happens() {
        let far = |s: &Settings| {
            let mut pos = Body::get().base.clone();
            shape(&mut pos, s);
            pos.iter().zip(&Body::get().base).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max)
        };
        let s = Settings::default().with("age", 90.0);
        assert!(far(&s) == 0.0 && on(&s) == s);
        let (now, young) = (s.with("natural_age", 1.0), s.with("natural_age", 1.0).with("age", 30.0));
        assert!(far(&now) > 0.05 && far(&now) < 0.2, "{}", far(&now));
        assert!(far(&young) == 0.0 && on(&young) == young);
        // Its sliders work at any age, and take away.
        assert!(far(&young.with("jowls", 0.8)) > 0.03);
        assert_eq!(far(&HANGS.iter().fold(now, |s, id| s.with(id, -1.0))), 0.0);
        assert!(on(&now).of("upper_lip") < -0.3 && on(&now).of("ear_size") > 0.3);
    }
}
