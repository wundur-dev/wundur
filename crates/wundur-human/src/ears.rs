//! Ears no person has: drawn out to a point, long, swept back, out to the sides or hanging, far
//! larger or smaller. Worked out on the ears the other sliders made, which they leave as they are
//! where they grow from the head.

use wundur_render::glam::{Quat, Vec2, Vec3};

use crate::Settings;
use crate::data::Body;
use crate::hairdo::smooth;

/// A place on an ear, by how it lies on the body as it was packed.
struct Place {
    at: usize,
    /// How many from the head it is, up to `FREE`, from where the ear moves as it is told.
    steps: usize,
    /// How far up its upper half, from the middle (0) to the top (1), and down the lobe.
    up: f32,
    lobe: f32,
    /// Those beside it, by where they are in this list; the head's are left out, and counted.
    near: Vec<usize>,
    still: usize,
}

const FREE: usize = 3;

/// Of each side: their left, then their right.
fn places() -> &'static [Vec<Place>; 2] {
    static OF: std::sync::OnceLock<[Vec<Place>; 2]> = std::sync::OnceLock::new();
    OF.get_or_init(|| {
        let b = Body::get();
        let skin = &b.parts[0];
        let mut beside = std::collections::BTreeMap::<usize, std::collections::BTreeSet<usize>>::new();
        for t in b.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| b.verts[i as usize] as usize);
            (0..3).for_each(|k| beside.entry(t[k]).or_default().extend([t[(k + 1) % 3], t[(k + 2) % 3]]));
        }
        [1.0f32, -1.0].map(|side| {
            // What stands out from the side of the head there, which leans in under the lobe.
            let at = |v: usize| b.base[v] * Vec3::new(side, 1.0, 1.0);
            let stands = |v: usize| {
                let p = at(v);
                p.x > 0.71 - 0.12 * (7.0 - p.y).max(0.0) && ((Vec2::new(p.z, p.y) - Vec2::new(0.475, 7.085)) / Vec2::new(0.22, 0.32)).length() < 1.0
            };
            // The head is all that can be reached without crossing it, so what is deep in an ear
            // is the ear's; and how many steps from the head each place is.
            let top = beside.keys().copied().max_by(|a, b_| b.base[*a].y.total_cmp(&b.base[*b_].y)).expect("a head");
            let mut steps = std::collections::HashMap::from([(top, 0usize)]);
            let mut edge = vec![top];
            while let Some(v) = edge.pop() {
                for n in beside[&v].iter().filter(|n| !stands(**n)) {
                    if steps.insert(*n, 0).is_none() {
                        edge.push(*n);
                    }
                }
            }
            for far in 1..=FREE {
                let next: Vec<usize> = steps.iter().filter(|s| *s.1 == far - 1).flat_map(|s| beside[s.0].iter().copied()).filter(|n| !steps.contains_key(n)).collect();
                next.into_iter().for_each(|n| { steps.insert(n, far); });
            }
            let mut ear: Vec<Place> = beside.keys().filter(|v| steps.get(v) != Some(&0) && at(**v).distance(Vec3::new(0.75, 7.085, 0.475)) < 0.5).map(|&v| {
                let p = at(v);
                Place { at: v, steps: steps.get(&v).copied().unwrap_or(FREE), up: ((p.y - 7.06) / 0.285).clamp(0.0, 1.0), lobe: smooth(7.02, 6.86, p.y), near: vec![], still: 0 }
            }).collect();
            let of: std::collections::HashMap<usize, usize> = ear.iter().enumerate().map(|(i, p)| (p.at, i)).collect();
            for p in &mut ear {
                p.near = beside[&p.at].iter().filter_map(|v| of.get(v).copied()).collect();
                p.still = beside[&p.at].len() - p.near.len();
            }
            ear
        })
    })
}

/// How far each place of the ears goes, `pos` being the body in any unit, upright.
pub(crate) fn shape(pos: &[Vec3], s: &Settings) -> Vec<(usize, Vec3)> {
    let [large, broad, point, long, back, side, lobe] = ["ear_large", "ear_broad", "ear_point", "ear_long", "ear_back", "ear_side", "ear_lobe"].map(|id| s.of(id));
    if [large, broad, point, long, back, side, lobe].iter().all(|v| *v == 0.0) {
        return vec![];
    }
    let mut all = vec![];
    for (ear, out) in places().iter().zip([Vec3::X, Vec3::NEG_X]) {
        let mean = |of: &dyn Fn(&Place) -> f32| {
            let (sum, k) = ear.iter().map(|p| (pos[p.at], of(p))).fold((Vec3::ZERO, 0.0), |a, (p, k)| (a.0 + p * k, a.1 + k));
            sum / k
        };
        // Its own line, from the middle to the top, and where it grows from the head.
        let low = mean(&|p| if p.up < 0.15 && p.lobe < 0.2 { 1.0 } else { 0.0 });
        let top = mean(&|p| if p.up > 0.85 { 1.0 } else { 0.0 });
        let root = mean(&|p| if p.steps == 1 { 1.0 } else { 0.0 });
        let high = low.distance(top) / 0.9;
        let own = (top - low).normalize();
        // What it leans to, and how far it does at its end.
        let lean = out * side * 2.2 + Vec3::NEG_Z * back * if back > 0.0 { 1.35 } else { 0.7 };
        let axis = own.cross(lean).normalize_or_zero();
        let turn = |up: f32| Quat::from_axis_angle(axis, lean.length() * smooth(0.0, 0.75, up));
        // Out to the side it turns on its line as well, so that it opens to the front and not
        // to the floor.
        let face = |up: f32| Quat::from_axis_angle(own, -out.x * 1.35 * (side * 1.5).min(1.0) * smooth(0.0, 0.6, up));
        // Longer the more the nearer the end; a point takes some length to be one.
        let more = if long > 0.0 { 2.6 * long } else { 0.5 * long } + 0.45 * point;
        const STEPS: usize = 24;
        let mut line = [low; STEPS + 1];
        for i in 0..STEPS {
            let up = (i as f32 + 0.5) / STEPS as f32;
            line[i + 1] = line[i] + turn(up) * own * high / STEPS as f32 * (1.0 + more * 2.0 * up);
        }
        let on = |up: f32| { let x = up * STEPS as f32; let i = (x as usize).min(STEPS - 1); line[i].lerp(line[i + 1], x - i as f32) };
        let first = all.len();
        for p in ear {
            let was = pos[p.at];
            let mut to = was;
            if p.up > 0.0 {
                let mut off = was - (low + own * high * p.up);
                // Narrower to its end, where a rounded one is as wide as it was.
                let left = 1.0 - point * 0.95 * p.up.powf(1.9);
                // A long one is a blade, not a needle.
                let wide = 1.0 + smooth(0.0, 0.5, p.up) * (0.3 * long.max(0.0) + if broad > 0.0 { 1.1 * broad } else { 0.55 * broad });
                off *= Vec3::new(1.0 - (1.0 - left) * 0.7, 1.0 - 0.6 * (1.0 - left), left * wide);
                to = on(p.up) + turn(p.up) * face(p.up) * off;
            }
            to.y -= high * p.lobe * if lobe > 0.0 { 0.6 * lobe } else { 0.35 * lobe };
            to.z += (was.z - low.z) * p.lobe * 0.8 * lobe.max(0.0);
            to += (to - root) * if large > 0.0 { 1.3 * large } else { 0.45 * large };
            all.push((p.at, to - was));
        }
        // Where it grows from the head, each place goes as far as those beside it do on average,
        // so that no skin is folded over there; then all but its end evens out a little, as
        // both sides of an ear go together.
        for round in 0..67 {
            let even = round >= 60;
            let to: Vec<(usize, Vec3)> = ear.iter().enumerate().filter(|x| even || x.1.steps < FREE).map(|(i, p)| {
                let sum: Vec3 = p.near.iter().map(|n| all[first + n].1).sum();
                (first + i, sum / (p.near.len() + p.still) as f32)
            }).collect();
            to.into_iter().for_each(|(i, by)| all[i].1 = if even { all[i].1.lerp(by, 0.6 * smooth(0.75, 0.2, ear[i - first].up)) } else { by });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, SLIDERS, Wear};

    fn ears() -> impl Iterator<Item = &'static crate::Slider> {
        SLIDERS.iter().filter(|s| s.group == "Ear shape")
    }

    /// Nothing asked for is nothing done; both sides are alike, and the rest of the head stays.
    #[test]
    fn only_the_ears_move_and_both_alike() {
        let d = Settings::default();
        assert!(shape(&Body::get().base, &d).is_empty());
        let usual = Human::new(d);
        let on = |v: usize| places().iter().any(|e| e.iter().any(|p| p.at == v));
        for s in ears() {
            for at in [s.min, s.max].into_iter().filter(|at| *at != s.usual) {
                let h = Human::new(d.with(s.id, at));
                let far = |x: f32| h.bare.iter().zip(&usual.bare).filter(|(p, _)| p.x * x > 0.0).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
                let (left, right) = (far(1.0), far(-1.0));
                assert!(left > 0.002 && (left - right).abs() < 0.002, "{} at {at}: {left} {right}", s.id);
                assert!(h.bare.iter().zip(&usual.bare).enumerate().all(|(v, (a, b))| a == b || on(v)), "{}", s.id);
            }
        }
    }

    /// Hair hangs as it would beside a person's ears, however long these are.
    #[test]
    fn hair_does_not_go_with_them() {
        let hair = |s: Settings| {
            let mut h = Human::new(s);
            h.dress(&Wear::default().with("hair", "bob01"));
            let i = h.slots().position(|s| s == "hair").unwrap();
            h.model.meshes[0].prims[crate::body::OWN + i].positions.clone()
        };
        let d = Settings::default();
        assert!(hair(d) == hair(d.with("ear_long", 1.0).with("ear_side", 0.7).with("ear_large", 1.0)));
    }
}
