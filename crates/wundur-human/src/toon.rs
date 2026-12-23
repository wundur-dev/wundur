//! Shapes no person has, for cartoon and strongly stylized characters: worked out on the body as
//! its other sliders made it, so whoever it is stays who they are. Each has a slider, and
//! `stylized` moves all of them together in measure.

use wundur_render::glam::Vec3;

use crate::Settings;
use crate::data::Body;
use crate::handles;
use crate::hairdo::smooth;

/// What all of `stylized` has of each.
const TOGETHER: [(&str, f32); 9] = [
    ("toon_head", 0.7), ("toon_eyes", 0.75), ("toon_nose", 0.7), ("toon_jaw", 0.6), ("toon_neck", 0.55),
    ("toon_hands", 0.45), ("toon_figure", 0.6), ("toon_legs", 0.4), ("toon_smooth", 0.9),
];

fn much(s: &Settings, id: &str) -> f32 {
    let of = TOGETHER.iter().find(|t| t.0 == id).expect("one of them").1;
    (s.of(id) + of * s.of("stylized")).clamp(-1.0, 1.35)
}

/// What is known of the packed mesh, once.
struct Parts {
    /// How much each place is the head's, the neck's, and either hand's or foot's (left, right).
    head: Vec<f32>,
    neck: Vec<f32>,
    ends: [[Vec<f32>; 2]; 2],
    /// Not an arm's.
    trunk: Vec<f32>,
    balls: [Vec<usize>; 2],
    /// The skin's places with those beside them, and how far each may be smoothed: not where
    /// lids, lips, nostrils and ears are.
    near: Vec<(usize, Vec<usize>, f32)>,
    /// The head's triangles.
    face: Vec<[usize; 3]>,
}

impl Parts {
    fn get() -> &'static Parts {
        static OF: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
        OF.get_or_init(|| {
            let b = Body::get();
            let under = |root: &str| -> Vec<bool> {
                let mut of = vec![false; b.joints.len()];
                for (i, j) in b.joints.iter().enumerate() {
                    of[i] = j.name.ends_with(root) || j.parent.is_some_and(|p| of[p]);
                }
                of
            };
            let share = |of: &[bool]| -> Vec<f32> { (0..b.base.len()).map(|v| (0..4).filter(|k| of[b.bones[v][*k] as usize]).map(|k| b.weights[v][k]).sum::<f32>()).collect() };
            let head = share(&under(":Head"));
            let above = share(&under(":Neck"));
            let arms = [share(&under(":LeftShoulder")), share(&under(":RightShoulder"))];
            let eyes = &b.parts[1];
            let of: std::collections::BTreeSet<usize> = b.indices[eyes.start..eyes.start + eyes.len].iter().map(|i| b.verts[*i as usize] as usize).collect();
            let skin = &b.parts[0];
            let mut near = std::collections::BTreeMap::<usize, std::collections::BTreeSet<usize>>::new();
            let mut face = Vec::new();
            for t in b.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
                let t = t.map(|i| b.verts[i as usize] as usize);
                if t.iter().any(|v| head[*v] > 0.5) {
                    face.push(t);
                }
                (0..3).for_each(|k| near.entry(t[k]).or_default().extend([t[(k + 1) % 3], t[(k + 2) % 3]]));
            }
            // The features stay sharp.
            let keep: Vec<(Vec3, f32)> = [("lid_top", 0.3), ("eye_inner", 0.22), ("eye_outer", 0.24), ("mouth_line", 0.3), ("mouth_corner", 0.24), ("nose_base", 0.3), ("nose_side", 0.22), ("nose_tip", 0.22), ("ear_side", 0.45), ("ear_top", 0.35), ("ear_bottom", 0.3)]
                .iter().flat_map(|(id, r)| handles::places()[handles::find(id).unwrap()].map(|v| (b.base[v], *r))).collect();
            let hands = [share(&under(":LeftHand")), share(&under(":RightHand"))];
            let feet = [share(&under(":LeftFoot")), share(&under(":RightFoot"))];
            let near = near.into_iter().map(|(v, n)| {
                let p = b.base[v];
                let free = keep.iter().map(|(c, r)| smooth(r * 0.75, r * 1.5, p.distance(*c))).fold(1.0, f32::min);
                let end = hands.iter().chain(&feet).map(|h| h[v]).fold(0.0, f32::max);
                (v, n.into_iter().collect(), free * (1.0 - end) * if p.y > 5.8 { 1.0 } else { 0.55 })
            }).collect();
            Parts {
                neck: above.iter().zip(&head).map(|(a, h)| (a - h).max(0.0)).collect(),
                head,
                trunk: arms[0].iter().zip(&arms[1]).map(|(a, b)| 1.0 - (a + b).min(1.0)).collect(),
                ends: [hands, feet],
                balls: [true, false].map(|left| of.iter().copied().filter(|v| (b.base[*v].x > 0.0) == left).collect()),
                near,
                face,
            }
        })
    }
}

/// Shape the blended mesh (decimetres), before it is stood upright.
pub(crate) fn shape(pos: &mut [Vec3], s: &Settings) {
    let [head, eyes, nose, jaw, neck, hands, figure, legs, soft] = TOGETHER.map(|t| much(s, t.0));
    if [head, eyes, nose, jaw, neck, hands, figure, legs, soft].iter().all(|v| *v == 0.0) {
        return;
    }
    let (body, of) = (Body::get(), Parts::get());
    let joint = |pos: &[Vec3], name: &str| { let j = &body.joints[body.joint(&format!("mixamorig:{name}")).expect("a joint")]; j.head.iter().map(|v| pos[*v]).sum::<Vec3>() / j.head.len() as f32 };
    let on = |pos: &[Vec3], id: &str| { let [l, r] = handles::places()[handles::find(id).unwrap()]; (pos[l] + pos[r]) * 0.5 };

    // Fewer, larger planes.
    if soft > 0.0 {
        for round in 0..(soft * 14.0).round() as usize * 2 {
            // In then out, so nothing shrinks.
            let k = if round % 2 == 0 { 0.55 } else { -0.5 };
            let to: Vec<Vec3> = of.near.iter().map(|(v, n, free)| (n.iter().map(|i| pos[*i]).sum::<Vec3>() / n.len() as f32 - pos[*v]) * k * *free).collect();
            of.near.iter().zip(to).for_each(|((v, ..), d)| pos[*v] += d);
        }
    }

    // The jaw in from the cheeks down, and the chin up a little; the cheeks full.
    if jaw != 0.0 {
        let (eye, chin) = (on(pos, "eye_outer").y, on(pos, "chin").y);
        let deep = joint(pos, "Head").z;
        for (v, p) in pos.iter_mut().enumerate().filter(|x| of.head[x.0] > 0.0) {
            let t = (eye - p.y) / (eye - chin);
            let ahead = smooth(-0.1, 0.5, p.z - deep) * of.head[v];
            let full = 0.1 * (-((t - 0.32) / 0.28).powi(2)).exp();
            p.x *= 1.0 + jaw * (full - 0.3 * smooth(0.3, 1.0, t)) * ahead;
            p.y += jaw * 0.1 * (eye - chin) * smooth(0.45, 1.0, t) * ahead;
        }
    }

    // The nose smaller, in to the face, with the lip under it left where it is.
    if nose != 0.0 {
        let (bridge, base, side) = (on(pos, "nose_bridge"), on(pos, "nose_base"), on(pos, "nose_side"));
        let lip = (base.y - on(pos, "mouth_line").y).max(0.1);
        let wide = pos[handles::places()[handles::find("nose_side").unwrap()][0]].x.abs();
        let long = (bridge.y - base.y).max(0.1);
        for (p, _) in pos.iter_mut().zip(&of.head).filter(|x| *x.1 > 0.5) {
            let up =(p.y - base.y) / long;
            let w = smooth(-0.55 * lip / long, 0.05, up) * smooth(1.05, 0.45, up) * smooth(wide * 2.3, wide * 0.9, p.x.abs()) * smooth(side.z - 0.3, side.z - 0.05, p.z);
            p.x *= 1.0 - 0.24 * nose * w;
            p.y -= (p.y - base.y).max(0.0) * 0.16 * nose * w;
            p.z -= (p.z - side.z).max(0.0) * 0.4 * nose * w;
        }
    }

    // The eyes larger, with the lids and brows round them. Each grows from its front, so it
    // goes back into the head and doesn't stand out of it.
    if eyes != 0.0 {
        let middles = [0, 1].map(|i| {
            let b = &of.balls[i];
            let mid = b.iter().map(|v| pos[*v]).sum::<Vec3>() / b.len() as f32;
            (mid.with_z(b.iter().map(|v| pos[*v].z).fold(f32::MIN, f32::max) - 0.04), b.iter().map(|v| (pos[*v].x - mid.x).abs()).fold(0.0, f32::max))
        });
        let balls: std::collections::HashSet<usize> = of.balls.iter().flatten().copied().collect();
        let grow = 0.34 * eyes;
        let wing = pos[handles::places()[handles::find("nose_side").unwrap()][0]].x.abs();
        // How far each place goes; the lids open a little more than the ball grows.
        let go: Vec<(usize, Vec3, f32)> = pos.iter().enumerate().filter(|x| of.head[x.0] > 0.5).filter_map(|(v, p)| {
            let (c, r) = middles[usize::from(p.x < 0.0)];
            let d = *p - c;
            // There is more room over the eye than beside or under it.
            let far = d.x.hypot(if d.y > 0.0 { d.y * 0.7 } else { d.y });
            // Out a little, so the inner corners keep off the nose.
            let out = Vec3::X * c.x.signum() * r * 0.25 * eyes;
            if balls.contains(&v) {
                return Some((v, d * grow + out, 1.0));
            }
            let w = smooth(3.8 * r, 1.25 * r, far) * smooth(c.z - 5.0 * r, c.z - 2.0 * r, p.z) * smooth(0.0, c.x.abs() - r * 1.2, p.x.abs())
                // Not the nose's wings.
                * (1.0 - smooth(c.y - r, c.y - 1.8 * r, p.y) * smooth(wing * 1.9, wing * 1.1, p.x.abs()));
            (w > 0.0).then(|| (v, (d * Vec3::new(1.0, 1.18, 1.0) * grow + out) * w, smooth(2.1 * r, 1.3 * r, far)))
        }).collect();
        // The lids go with the ball; the skin round them slides along the face, a step at a
        // time, so that brows, temples and cheeks keep their form.
        const STEPS: usize = 6;
        for _ in 0..STEPS {
            let mut normals = vec![Vec3::ZERO; pos.len()];
            for t in &of.face {
                let n = (pos[t[1]] - pos[t[0]]).cross(pos[t[2]] - pos[t[0]]);
                t.iter().for_each(|v| normals[*v] += n);
            }
            for (v, by, with) in &go {
                let n = normals[*v].normalize_or_zero();
                pos[*v] += (*by - n * by.dot(n) * (1.0 - with)) / STEPS as f32;
            }
        }
        // What bunched up on the way evens out.
        let loose: std::collections::HashMap<usize, f32> = go.iter().map(|(v, by, with)| (*v, (1.0 - with) * (by.length() * 25.0).min(1.0))).collect();
        for _ in 0..4 {
            let to: Vec<(usize, Vec3)> = of.near.iter().filter_map(|(v, n, free)| loose.get(v).map(|k| (*v, (n.iter().map(|i| pos[*i]).sum::<Vec3>() / n.len() as f32 - pos[*v]) * 0.5 * *k * *free))).collect();
            to.iter().for_each(|(v, d)| pos[*v] += *d);
        }
    }

    // The neck slimmer, about its own line; then the head larger on it.
    let (low, high) = (joint(pos, "Neck"), joint(pos, "Head"));
    for (v, p) in pos.iter_mut().enumerate() {
        let (h, n) = (of.head[v], of.neck[v]);
        if h + n == 0.0 {
            continue;
        }
        if neck != 0.0 && n > 0.0 {
            let t = ((p.y - low.y) / (high.y - low.y)).clamp(0.0, 1.4);
            let mid = low.lerp(high, t);
            let by = 1.0 - 0.3 * neck * n * smooth(0.0, 0.5, t);
            (p.x, p.z) = (mid.x + (p.x - mid.x) * by, mid.z + (p.z - mid.z) * by);
        }
        if head != 0.0 {
            let from = Vec3::new(0.0, high.y, high.z + 0.1);
            *p += (*p - from) * 0.33 * head * h;
        }
    }

    // Hands and feet.
    if hands != 0.0 {
        for (kind, names) in [["LeftHand", "RightHand"], ["LeftFoot", "RightFoot"]].iter().enumerate() {
            for (side, name) in names.iter().enumerate() {
                let at = joint(pos, name);
                pos.iter_mut().zip(&of.ends[kind][side]).filter(|x| *x.1 > 0.0).for_each(|(p, w)| *p += (*p - at) * 0.36 * hands * *w);
            }
        }
    }

    // What the figure has, more of it: narrow places narrower, wide ones wider.
    if figure != 0.0 {
        let (hip, top) = (joint(pos, "Hips").y - 0.6, low.y - 0.6);
        const ROWS: usize = 40;
        let row = |y: f32| (y - hip) / (top - hip) * (ROWS - 1) as f32;
        let mut wide = [0f32; ROWS];
        for (v, ..) in of.near.iter().filter(|x| of.trunk[x.0] > 0.95) {
            let r = row(pos[*v].y).round();
            if (0.0..ROWS as f32).contains(&r) {
                wide[r as usize] = wide[r as usize].max(pos[*v].x.abs());
            }
        }
        for _ in 0..4 {
            let was = wide;
            (0..ROWS).for_each(|i| wide[i] = (was[i.saturating_sub(1)] + was[i] * 2.0 + was[(i + 1).min(ROWS - 1)]) / 4.0);
        }
        let mean = wide.iter().sum::<f32>() / ROWS as f32;
        for (v, p) in pos.iter_mut().enumerate().filter(|x| of.trunk[x.0] > 0.0) {
            let r = row(p.y);
            if !(0.0..(ROWS - 1) as f32).contains(&r) {
                continue;
            }
            let w = wide[r as usize] + (wide[r as usize + 1] - wide[r as usize]) * r.fract();
            let ends = smooth(0.0, 6.0, r) * smooth(ROWS as f32 - 1.0, ROWS as f32 - 9.0, r);
            let by = 1.0 + figure * 1.1 * (w / mean - 1.0).clamp(-0.3, 0.2) * ends * of.trunk[v];
            p.x *= by;
            p.z *= 1.0 + (by - 1.0) * 0.55;
        }
    }

    // The legs longer or shorter, from the hips down.
    if legs != 0.0 {
        let top = (joint(pos, "LeftUpLeg").y + joint(pos, "RightUpLeg").y) * 0.5;
        // Hands hang beside them, and are no longer.
        for (v, p) in pos.iter_mut().enumerate().filter(|x| x.1.y < top) {
            p.y += (p.y - top) * 0.16 * legs * of.trunk[v];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Human;

    fn shaped(s: Settings) -> Vec<Vec3> {
        let mut pos = Body::get().base.clone();
        shape(&mut pos, &s);
        pos
    }

    /// Nothing asked for is nothing done; the rest is in measure, with both sides alike.
    #[test]
    fn it_does_nothing_until_asked_and_stays_even() {
        let d = Settings::default();
        let base = &Body::get().base;
        assert!(shaped(d) == *base);
        let far = |s: Settings| shaped(s).iter().zip(base).map(|(a, b)| a.distance(*b)).sum::<f32>();
        let by = [0.25, 0.5, 0.75, 1.0].map(|k| far(d.with("stylized", k)));
        assert!(by.is_sorted_by(|a, b| a < b) && by[0] > 0.0, "{by:?}");
        for s in [d.with("stylized", 1.0), TOGETHER.iter().fold(d, |s, t| s.with(t.0, 1.0)), TOGETHER.iter().fold(d, |s, t| s.with(t.0, -1.0))] {
            let pos = shaped(s);
            assert!(pos.iter().all(|p| p.is_finite()));
            for (id, _) in [("eye_outer", 0), ("nose_side", 0), ("mouth_corner", 0), ("ear_top", 0)] {
                let [l, r] = handles::places()[handles::find(id).unwrap()];
                assert!((pos[l] - pos[r] * Vec3::new(-1.0, 1.0, 1.0)).length() < 0.03, "{id}");
            }
        }
    }

    /// The face is never folded over: hardly a triangle is turned far from how it was.
    #[test]
    fn faces_do_not_fold() {
        let of = Parts::get();
        let d = Settings::default();
        for man in [0.0, 1.0] {
            let usual = Human::new(d.with("masculine", man));
            for s in [d.with("stylized", 1.0), d.with("toon_eyes", 1.0), d.with("toon_eyes", -1.0), d.with("toon_jaw", 1.0), d.with("toon_nose", 1.0)] {
                let h = Human::new(s.with("masculine", man));
                let faces = |h: &Human| -> Vec<Vec3> { of.face.iter().map(|t| (h.bare[t[1]] - h.bare[t[0]]).cross(h.bare[t[2]] - h.bare[t[0]]).normalize_or_zero()).collect() };
                let over = faces(&h).iter().zip(faces(&usual)).filter(|(a, b)| a.dot(*b) < -0.2).count();
                assert!(over * 400 < of.face.len(), "{over} of {}", of.face.len());
            }
        }
    }

    /// Whoever it is, the head is larger and the legs longer, and the feet stand on the floor.
    #[test]
    fn the_whole_figure_goes_with_it() {
        for man in [0.0, 1.0] {
            let d = Settings::default().with("masculine", man);
            let size = |s: Settings| {
                let h = Human::new(s);
                let (e, b) = (h.pupils(), &h.bare);
                (e[0].distance(e[1]), b.iter().map(|p| p.y).fold(f32::MIN, f32::max))
            };
            let (was, is) = (size(d), size(d.with("stylized", 1.0)));
            assert!(is.0 > was.0 * 1.15 && is.1 > was.1 * 1.03, "{was:?} {is:?}");
        }
    }
}
