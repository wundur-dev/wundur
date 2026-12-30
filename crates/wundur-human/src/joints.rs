//! Bones that help where limbs bend and turn. The body's own are few: skin held by two of them
//! goes thin between where a joint is bent far, and is wrung like a cloth where a hand or an arm
//! turns. Between them there are more here, which no animation has to know of: each is worked out
//! from the body's own in every pose. In a file they are bones like any other (`Helper_*`), and
//! each animation has their turns in it.
//!
//! At a shoulder, an elbow, a wrist, a hip, a knee and an ankle one is turned half as far as the
//! joint is bent, and has what lies in the middle of it. Along a forearm three share what the hand
//! turns, a shin's end goes with the foot, and along an upper arm and a thigh others hold back what
//! is by the trunk as the limb turns.

use wundur_render::glam::{Mat3, Quat, Vec3, Vec4};
use wundur_render::gltf::Prim;

use crate::hairdo::smooth;
use crate::swing::Bone;

/// The body's own bones that count here, of each side.
#[derive(Clone, Copy)]
struct Limb {
    /// What it hangs from, it, the next, and what comes after that.
    of: [usize; 4],
    /// What else lies round its root and moves much as what it hangs from.
    trunk: [usize; 3],
    arm: bool,
}

/// One of them: its name, the bone it hangs from, and the one whose place it has.
struct Helper {
    name: &'static str,
    parent: usize,
    by: usize,
    /// How far along that one it is.
    along: f32,
}

/// Of an arm, by place in [`Limb::of`]; then of a leg.
const ARM: [Helper; 8] = [
    Helper { name: "Shoulder", parent: 0, by: 1, along: 0.0 },
    Helper { name: "Arm_1", parent: 1, by: 1, along: 0.0 },
    Helper { name: "Arm_2", parent: 1, by: 1, along: 0.4 },
    Helper { name: "Elbow", parent: 1, by: 2, along: 0.0 },
    Helper { name: "Forearm_1", parent: 2, by: 2, along: 0.0 },
    Helper { name: "Forearm_2", parent: 2, by: 2, along: 0.5 },
    Helper { name: "Forearm_3", parent: 2, by: 2, along: 0.95 },
    Helper { name: "Wrist", parent: 2, by: 2, along: 1.0 },
];
const LEG: [Helper; 5] = [
    Helper { name: "Hip", parent: 0, by: 1, along: 0.0 },
    Helper { name: "Thigh", parent: 1, by: 1, along: 0.0 },
    Helper { name: "Knee", parent: 1, by: 2, along: 0.0 },
    Helper { name: "Shin", parent: 2, by: 2, along: 0.8 },
    Helper { name: "Ankle", parent: 2, by: 2, along: 1.0 },
];

/// A bone's place and turn in the world.
type At = (Vec3, Quat);

/// Those for a skeleton whose bones are found by these names (without `mixamorig:`).
pub(crate) struct Joints(Vec<Limb>);

impl Joints {
    pub fn new(find: impl Fn(&str) -> Option<usize>) -> Option<Joints> {
        let mut all = vec![];
        for side in ["Left", "Right"] {
            let own = |n: &str| find(&format!("{side}{n}"));
            all.push(Limb { of: [own("Shoulder")?, own("Arm")?, own("ForeArm")?, own("Hand")?], trunk: [find("Spine2")?, find("Spine1")?, find("Neck")?], arm: true });
            all.push(Limb { of: [find("Hips")?, own("UpLeg")?, own("Leg")?, own("Foot")?], trunk: [find("Spine")?, find("Spine1")?, find("Spine2")?], arm: false });
        }
        Some(Joints(all))
    }

    /// Of the body Wundur makes.
    pub fn own() -> &'static Joints {
        static OWN: std::sync::OnceLock<Joints> = std::sync::OnceLock::new();
        OWN.get_or_init(|| Joints::new(|n| crate::data::Body::get().joint(&format!("mixamorig:{n}"))).expect("the body has limbs"))
    }

    fn each(&self) -> impl Iterator<Item = (&Limb, &'static str, &'static [Helper])> {
        self.0.iter().enumerate().map(|(i, l)| (l, if i < 2 { "L" } else { "R" }, if l.arm { &ARM[..] } else { &LEG[..] }))
    }

    /// As bones, for a body that rests so.
    pub fn bones(&self, rest: &[At]) -> Vec<Bone> {
        self.each().flat_map(|(l, side, of)| of.iter().map(move |h| {
            let (a, b) = (rest[l.of[h.by]].0, rest[l.of[h.by + 1]].0);
            let dir = (b - a).normalize_or(Vec3::NEG_Y);
            let x = dir.cross(Vec3::Z).normalize_or(Vec3::X);
            Bone { name: format!("Helper_{}_{side}", h.name), parent: l.of[h.parent], at: a.lerp(b, h.along), end: b, turn: Quat::from_mat3(&Mat3::from_cols(x, dir, x.cross(dir))).normalize() }
        })).collect()
    }

    /// How far each is turned in the world from its rest, with the body's own in these places.
    pub fn turned(&self, rest: &[At], now: &[At]) -> Vec<Quat> {
        let mut all = Vec::with_capacity(26);
        for (l, _, _) in self.each() {
            let d = l.of.map(|j| (now[j].1 * rest[j].1.inverse()).normalize());
            let way = |k: usize| (rest[l.of[k + 1]].0 - rest[l.of[k]].0).normalize_or(Vec3::NEG_Y);
            // How each is bent on the one before it, and how far it is turned about its own length.
            let bent = |k: usize| {
                let on = (d[k - 1].inverse() * d[k]).normalize();
                let about = about(on, way(k));
                ((on * Quat::from_axis_angle(way(k), -about)).normalize(), about)
            };
            let half = |q: Quat| Quat::IDENTITY.slerp(if q.w < 0.0 { -q } else { q }, 0.5);
            let (root, turn) = bent(1);
            let (mid, over) = bent(2);
            all.push(d[0] * half(root));
            all.push(d[0] * root);
            if l.arm {
                all.push(d[0] * root * Quat::from_axis_angle(way(1), turn * 0.5));
            }
            all.push(d[1] * half(mid));
            // What the hand or the foot turns, and then how it is bent.
            let on = (d[2].inverse() * d[3]).normalize();
            let turn = about(on, way(2));
            if l.arm {
                // It begins at the elbow.
                all.extend([0.0, 0.5, 1.0].map(|k| d[1] * mid * Quat::from_axis_angle(way(2), (over + turn) * k)));
            } else {
                all.push(d[2] * Quat::from_axis_angle(way(2), turn));
            }
            all.push(d[2] * Quat::from_axis_angle(way(2), turn) * half((Quat::from_axis_angle(way(2), -turn) * on).normalize()));
        }
        all
    }

    /// How what holds the skin on the shoulders is to change: evened out, as there the body's own is
    /// held in steps, which stand out as an arm goes up, and then the shoulder's helper has its
    /// share. Clothes are changed as the skin under them, or it would come through. The first of the
    /// helpers is bone `first`.
    pub fn shoulders(&self, rest: &[At], first: usize, skin: &Prim) -> Shoulders {
        let (Some(normals), Some(joints), Some(weights)) = (&skin.normals, &skin.joints, &skin.weights) else { return Shoulders(vec![]) };
        let at = &skin.positions;
        let mut next = first;
        let own = self.each().map(|(l, _, of)| { next += of.len(); (l, next - of.len()) }).filter(|(l, _)| l.arm);
        Shoulders(own.map(|(l, own)| {
            let root = rest[l.of[1]].0;
            let long = root.distance(rest[l.of[2]].0);
            let far = long * 0.2;
            let near: Vec<usize> = (0..at.len()).filter(|i| at[*i].distance(root) < long * 0.75 + far).collect();
            let of = near.iter().map(|&i| {
                let was = held(&joints[i], weights[i]);
                let from = at[i] - root;
                let much = (1.0 - smooth(long * 0.45, long * 0.75, from.length())) * smooth(-0.2 * long, 0.1 * long, from.y);
                let mut by: Vec<(usize, f32)> = was.iter().map(|(b, w)| (*b, w * (1.0 - much))).collect();
                if much > 0.0 {
                    let near: Vec<(f32, usize)> = near.iter().map(|&j| (near_by(at[i], normals[i], at[j], normals[j], far), j)).filter(|x| x.0 > 0.0).collect();
                    let sum: f32 = near.iter().map(|x| x.0).sum();
                    for (k, j) in near {
                        held(&joints[j], weights[j]).into_iter().for_each(|(b, w)| add(&mut by, b, w * k * much / sum));
                    }
                }
                // Under an arm and behind it skin is drawn straight from the arm to the ribs as that
                // goes up or across: held by the helper too, a corner of it would stand out.
                let share = smooth(-0.25 * long, 0.1 * long, from.y) * smooth(-0.2 * long, 0.07 * long, from.z);
                between(&mut by, &[l.of[0], l.trunk[0], l.trunk[1], l.trunk[2]], l.of[1], own, share, false);
                was.into_iter().for_each(|(b, w)| add(&mut by, b, -w));
                (at[i], normals[i], by)
            }).collect();
            Shoulder { root, reach: long, of }
        }).collect())
    }

    /// Give them their share of what the body's own hold of `prim`, which rests so. The first of
    /// them is bone `first`. `shoulders`: from [`Joints::shoulders`].
    pub fn hold(&self, rest: &[At], first: usize, prim: &mut Prim, shoulders: &Shoulders) {
        let (Some(joints), Some(weights)) = (prim.joints.as_mut(), prim.weights.as_mut()) else { return };
        for (i, ((p, bones), weights)) in prim.positions.iter().zip(joints).zip(weights).enumerate() {
            let mut held = held(bones, *weights);
            if let Some(n) = &prim.normals {
                shoulders.change(*p, n[i], &mut held);
            }
            let mut next = first;
            let mut changed = false;
            for (l, _, of) in self.each() {
                let own = next;
                next += of.len();
                let has = |held: &[(usize, f32)], j: usize| held.iter().filter(|h| h.0 == j).map(|h| h.1).sum::<f32>();
                if has(&held, l.of[1]) + has(&held, l.of[2]) <= 0.0 {
                    continue;
                }
                changed = true;
                // A shoulder's has its share by now.
                if !l.arm {
                    between(&mut held, &[l.of[0], l.trunk[0], l.trunk[1], l.trunk[2]], l.of[1], own, 1.0, true);
                }
                between(&mut held, &[l.of[1]], l.of[2], own + if l.arm { 3 } else { 2 }, 1.0, true);
                between(&mut held, &[l.of[2]], l.of[3], own + of.len() - 1, 1.0, true);
                // How far along a bone it lies.
                let along = |k: usize| { let (a, b) = (rest[l.of[k]].0, rest[l.of[k + 1]].0 - rest[l.of[k]].0); ((*p - a).dot(b) / b.length_squared().max(1e-9)).clamp(0.0, 1.0) };
                let mut share = |from: usize, to: [(usize, f32); 3]| {
                    let had = has(&held, from);
                    if had > 0.0 {
                        held.retain(|h| h.0 != from);
                        held.extend(to.iter().filter(|t| t.1 > 0.0).map(|t| (t.0, t.1 * had)));
                    }
                };
                // Of three in a row, by how far from the first to the last.
                let row = |x: f32, of: [usize; 3]| [(of[0], (1.0 - 2.0 * x).max(0.0)), (of[1], 1.0 - (2.0 * x - 1.0).abs()), (of[2], (2.0 * x - 1.0).max(0.0))];
                if l.arm {
                    share(l.of[1], row(smooth(0.05, 0.8, along(1)), [own + 1, own + 2, l.of[1]]));
                    share(l.of[2], row(along(2), [own + 4, own + 5, own + 6]));
                } else {
                    let x = smooth(0.0, 0.8, along(1));
                    share(l.of[1], [(own + 1, 1.0 - x), (l.of[1], x), (0, 0.0)]);
                    let x = smooth(0.1, 0.95, along(2));
                    share(l.of[2], [(l.of[2], 1.0 - x), (own + 3, x), (0, 0.0)]);
                }
            }
            if !changed {
                continue;
            }
            held.sort_by(|a, b| b.1.total_cmp(&a.1));
            held.resize(4, (0, 0.0));
            let sum: f32 = held.iter().map(|h| h.1).sum();
            *bones = std::array::from_fn(|k| held[k].0 as u16);
            *weights = Vec4::from_array(std::array::from_fn(|k| held[k].1 / sum.max(1e-6)));
        }
    }
}

/// Bones, and how much of something each has.
type Share = Vec<(usize, f32)>;

/// What [`Joints::shoulders`] found: round each shoulder the skin's corners, the way each faces, and
/// how much more or less each bone is to hold it.
pub(crate) struct Shoulders(Vec<Shoulder>);

struct Shoulder {
    root: Vec3,
    reach: f32,
    of: Vec<(Vec3, Vec3, Share)>,
}

impl Shoulders {
    /// Change what holds a corner here as the skin there is changed.
    fn change(&self, at: Vec3, normal: Vec3, held: &mut Vec<(usize, f32)>) {
        for s in self.0.iter().filter(|s| s.root.distance(at) < s.reach) {
            let (mut by, mut sum) = (vec![], 0.0);
            for (p, n, of) in &s.of {
                let k = near_by(at, normal, *p, *n, s.reach * 0.35);
                if k > 0.0 {
                    // The nearest counts most by far: on the skin itself, its own.
                    let k = k / (at.distance_squared(*p) + 1e-6);
                    of.iter().for_each(|(b, w)| add(&mut by, *b, w * k));
                    sum += k;
                }
            }
            by.into_iter().for_each(|(b, w)| add(held, b, w / sum));
            held.retain(|h| h.1 > 1e-4);
        }
    }
}

/// What two hold between them the one there has: at a hinge all of it in the middle, and else half,
/// which goes over from one to the next more gently.
fn between(held: &mut Vec<(usize, f32)>, upper: &[usize], lower: usize, to: usize, much: f32, hinge: bool) {
    let has = |on: &dyn Fn(usize) -> bool| held.iter().filter(|h| on(h.0)).map(|h| h.1).sum::<f32>();
    let (a, b) = (has(&|j| upper.contains(&j)), has(&|j| j == lower));
    let less = if hinge { a.min(b) } else { a * b / (a + b).max(1e-6) } * much;
    if less > 0.0 {
        held.iter_mut().for_each(|h| if h.0 == lower { h.1 *= 1.0 - less / b } else if upper.contains(&h.0) { h.1 *= 1.0 - less / a });
        held.push((to, less * 2.0));
    }
}

/// How much two corners have to do with one another: less the farther apart, and nothing where
/// they face apart or are this far off.
fn near_by(a: Vec3, facing: Vec3, b: Vec3, other: Vec3, far: f32) -> f32 {
    (1.0 - a.distance_squared(b) / (far * far)).max(0.0).powi(2) * facing.dot(other).max(0.0)
}

fn add(to: &mut Vec<(usize, f32)>, bone: usize, by: f32) {
    match to.iter_mut().find(|t| t.0 == bone) {
        Some(t) => t.1 += by,
        None => to.push((bone, by)),
    }
}

/// The bones that hold a corner, and how much.
fn held(bones: &[u16; 4], weights: Vec4) -> Vec<(usize, f32)> {
    bones.iter().zip(weights.to_array()).filter(|x| x.1 > 0.0).map(|(b, w)| (*b as usize, w)).collect()
}

/// How far a turn is one about this way (radians, to either side).
fn about(q: Quat, way: Vec3) -> f32 {
    let along = q.xyz().dot(way);
    let a = 2.0 * along.atan2(q.w);
    if a > std::f32::consts::PI { a - std::f32::consts::TAU } else if a < -std::f32::consts::PI { a + std::f32::consts::TAU } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::node_of;
    use crate::{Clips, Human, Settings, Wear};

    fn both(s: Settings) -> [Human; 2] {
        [0.0, 1.0].map(|k| {
            let mut h = Human::new(s.with("natural_joints", k));
            h.dress(&Wear::default().with("hair", "base_bob"));
            h
        })
    }

    /// At rest nothing is moved by them, each corner is wholly held, and off again it is as it was.
    /// Unity's component names the same bones, in the order it works them out.
    #[test]
    fn unitys_component_knows_every_bone_that_helps() {
        for limb in [&ARM[..], &LEG[..]] {
            let names = limb.iter().map(|h| format!("\"{}\" + s", h.name)).collect::<Vec<_>>().join(", ");
            assert!(crate::export::UNITY_JOINTS.contains(&names), "{names}");
        }
    }

    #[test]
    fn at_rest_they_change_nothing() {
        let [plain, mut with] = both(Settings::default());
        let (a, b) = (plain.pose(None), with.pose(None));
        assert_eq!(with.model.nodes.len(), plain.model.nodes.len() + 26);
        assert!(a.pos.len() == b.pos.len() && a.pos.iter().zip(&b.pos).all(|(a, b)| a.distance(*b) < 1e-5));
        for p in &with.model.meshes[0].prims {
            assert!(p.weights.as_ref().unwrap().iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3 && w.min_element() >= 0.0));
            assert!(p.joints.as_ref().unwrap().iter().flatten().all(|j| node_of(*j as usize) < with.model.nodes.len()));
        }
        for k in [0.5, 0.0] {
            with.set(Settings::default().with("natural_joints", 1.0).with("height", k));
        }
        with.set(Settings::default());
        for (a, b) in plain.model.meshes[0].prims.iter().zip(&with.model.meshes[0].prims) {
            assert!(a.joints == b.joints && a.weights == b.weights);
        }
        assert_eq!(with.model.nodes.len(), plain.model.nodes.len());
    }

    /// A limb bent or turned far stays as thick as it is, nearer than without them.
    #[test]
    fn limbs_keep_their_thickness() {
        for s in [Settings::default(), Settings::default().with("masculine", 1.0).with("muscle", 0.9), Settings::default().with("weight", 1.0)] {
            let [plain, with] = both(s);
            // How much nearer a joint the skin round it comes, at most, as one bone is turned.
            let thin = |h: &Human, bone: &str, near: &str, q: Quat| {
                let (j, at) = (h.joint(bone).unwrap(), h.rest()[h.joint(near).unwrap()].at);
                let mut set = vec![None; node_of(h.rest().len())];
                let nd = &h.model.nodes[node_of(j)];
                set[node_of(j)] = Some((nd.translation, nd.rotation * q, Vec3::ONE));
                let (rest, now) = (h.pose(None), h.posed(&h.helped(set)));
                let to = now.world[node_of(h.joint(near).unwrap())].w_axis.truncate();
                let skin = h.model.meshes[0].prims[0].positions.len();
                (0..skin).filter(|i| rest.pos[*i].distance(at) < 0.09).map(|i| now.pos[i].distance(to) / rest.pos[i].distance(at)).fold(1.0f32, f32::min)
            };
            for (bone, near, q) in [
                ("mixamorig:LeftLeg", "mixamorig:LeftLeg", Quat::from_rotation_x(-1.9)),
                ("mixamorig:RightForeArm", "mixamorig:RightForeArm", Quat::from_rotation_x(1.9)),
                ("mixamorig:LeftHand", "mixamorig:LeftHand", Quat::from_rotation_y(1.5)),
                ("mixamorig:LeftHand", "mixamorig:LeftHand", Quat::from_rotation_x(1.3)),
                ("mixamorig:RightHand", "mixamorig:RightHand", Quat::from_rotation_x(-1.3)),
                ("mixamorig:LeftFoot", "mixamorig:LeftFoot", Quat::from_rotation_x(0.8)),
                ("mixamorig:RightFoot", "mixamorig:RightFoot", Quat::from_rotation_y(0.8)),
            ] {
                let (a, b) = (thin(&plain, bone, near, q), thin(&with, bone, near, q));
                assert!(b > a + 0.03, "{bone}: {b} after {a}");
            }
        }
    }

    /// Through every animation they go as smoothly as the limbs do: none is turned over.
    #[test]
    fn they_never_snap() {
        let [_, h] = both(Settings::default());
        let clips = Clips::built_in();
        let first = h.rest().len() + h.strands.len();
        let rest: Vec<At> = h.rest().iter().map(|r| (r.at, r.turn)).collect();
        std::thread::scope(|t| {
            for (n, (name, long)) in clips.list().into_iter().enumerate() {
                let (h, clips, rest) = (&h, &clips, &rest);
                t.spawn(move || {
                    let all: Vec<_> = (0..=(long * 60.0) as usize).map(|f| { let now = h.world(&clips.pose(h, n, f as f32 / 60.0)); (Joints::own().turned(rest, &now), now) }).collect();
                    for (f, w) in all.windows(2).enumerate() {
                        let limbs: Vec<f32> = Joints::own().each().flat_map(|(l, _, of)| { let most = l.of.map(|j| w[0].1[j].1.angle_between(w[1].1[j].1)).into_iter().fold(0.0, f32::max); of.iter().map(move |_| most) }).collect();
                        for (i, (a, b)) in w[0].0.iter().zip(&w[1].0).enumerate() {
                            let by = a.angle_between(*b);
                            assert!(by < 0.25 + 1.3 * limbs[i], "{name} at {f}: {} by {}, its limb by {}", h.helpers[i].name, by.to_degrees(), limbs[i].to_degrees());
                        }
                    }
                });
            }
        });
        assert_eq!(h.helpers.len() + first, h.model.skins[0].joints.len());
    }

    /// A file has them, moved by its animations, or none at all; the character stays as it is.
    #[test]
    fn a_file_has_them_or_not() {
        let [_, mut h] = both(Settings::default());
        let clips = Clips::built_in();
        let push = clips.list().iter().position(|c| c.0 == "Push").unwrap();
        let o = crate::export::Options { triangles: None, texture: 256, clips: vec![push], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true };
        let with = crate::export::model(&mut h, &clips, None, &o);
        let without = crate::export::model(&mut h, &clips, None, &crate::export::Options { helpers: false, ..o.clone() });
        let count = |m: &wundur_render::gltf::Model| m.nodes.iter().filter(|n| n.name.starts_with("Helper_")).count();
        assert_eq!((count(&with), count(&without), h.helpers.len()), (26, 0, 26));
        assert_eq!(with.skins[0].joints.len(), without.skins[0].joints.len() + 26);
        // In the file's own skeleton, which rests with its arms out, the skin goes where it does
        // here: as near as without them (it is held in between, so not quite).
        let [mut plain, _] = both(Settings::default());
        let far = |h: &Human, m: &wundur_render::gltf::Model| {
            let (here, there) = (h.posed(&h.helped(clips.pose(h, push, 0.5))), wundur_render::pose::pose(m, Some((0, 0.5))));
            here.pos.iter().zip(&there.pos).take(h.model.meshes[0].prims[0].positions.len()).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max)
        };
        let was = crate::export::model(&mut plain, &clips, None, &o);
        assert!(far(&h, &with) < far(&plain, &was) + 0.004, "{} after {}", far(&h, &with), far(&plain, &was));
    }
}
