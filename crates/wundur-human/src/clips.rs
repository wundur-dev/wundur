//! Animations made for another skeleton (a GLB with Mixamo bone names), played on a
//! [`Human`] of any shape.
//!
//! Skeletons agree on bone names but not on rest poses or bone axes, so a bone's own numbers
//! can't be copied. What is copied is how far each bone has turned in the world from its
//! rest pose, after lining up the limbs' rest directions. The hips' path is scaled by the
//! length of the legs. It's worked out for each frame as it is drawn, so it follows the shape.

use std::path::Path;

use wundur_render::glam::{Mat3, Mat4, Quat, Vec3};
use wundur_render::gltf::{self, Model};
use wundur_render::pose::{Trs, world_at};

use crate::body::{Human, node_of};
use crate::data::Body;

pub struct Clips {
    /// The skeleton and its animations; its meshes are dropped.
    model: Model,
    /// By our joint: theirs of the same name.
    bones: Vec<Option<Source>>,
    hips: usize,
    /// Their hips' height over their ankle in the rest pose, and the ankle's height.
    leg: f32,
    ankle: f32,
}

#[derive(Clone, Copy)]
struct Source {
    node: usize,
    inverse_bind: Mat4,
    at: Vec3,
    /// Our next joint of the same limb, and the direction to theirs in their rest pose.
    aim: Option<(usize, Vec3)>,
}

fn plain(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The joint a limb's bone points at: these are lined up between rest poses. Others (spine,
/// neck, shoulders, feet) sit differently in the body from rig to rig without the body
/// standing differently, so they aren't.
fn limb_end(name: &str) -> Option<String> {
    let n = plain(name);
    let (side, part) = if let Some(p) = n.strip_prefix("Left") { ("Left", p) } else { ("Right", n.strip_prefix("Right")?) };
    let to = match part {
        "Arm" => "ForeArm".to_string(),
        "ForeArm" => "Hand".into(),
        "Hand" => "HandMiddle1".into(),
        "UpLeg" => "Leg".into(),
        "Leg" => "Foot".into(),
        _ => {
            let (finger, k) = part.strip_prefix("Hand")?.split_at_checked(part.len() - 5)?;
            format!("Hand{finger}{}", k.parse::<u32>().ok().filter(|k| *k < 3)? + 1)
        }
    };
    Some(format!("{side}{to}"))
}

impl Clips {
    pub fn load(path: &Path) -> Result<Clips, String> {
        Clips::new(gltf::load(path)?)
    }

    pub fn new(mut model: Model) -> Result<Clips, String> {
        if model.animations.is_empty() {
            return Err("it has no animations".into());
        }
        model.meshes.clear();
        model.images.clear();
        let body = Body::get();
        // The skin with the most joints: others are often props or hair.
        let skin = model.skins.iter().max_by_key(|s| s.joints.len()).ok_or("it has no skeleton")?;
        let find = |name: &str| -> Option<Source> {
            let i = skin.joints.iter().position(|&n| plain(&model.nodes[n].name) == plain(name))?;
            let inverse_bind = skin.inverse_bind.get(i).copied().unwrap_or(Mat4::IDENTITY);
            Some(Source { node: skin.joints[i], inverse_bind, at: inverse_bind.inverse().w_axis.truncate(), aim: None })
        };
        let bones: Vec<Option<Source>> = body
            .joints
            .iter()
            .map(|j| {
                let mut s = find(&j.name)?;
                s.aim = limb_end(&j.name).and_then(|e| {
                    let ours = body.joints.iter().position(|j| plain(&j.name) == e)?;
                    Some((ours, (find(&e)?.at - s.at).try_normalize()?))
                });
                Some(s)
            })
            .collect();
        let need = |name: &str| find(name).ok_or_else(|| format!("its skeleton has no {name} bone (it needs Mixamo's bone names)"));
        let (hip, foot, head) = (need("Hips")?, need("LeftFoot")?, need("Head")?);
        need("LeftArm")?;
        need("RightUpLeg")?;
        if !(hip.at.y > foot.at.y && head.at.y > hip.at.y) {
            return Err("its skeleton isn't standing upright (Y up) in its rest pose".into());
        }
        let hips = body.joints.iter().position(|j| plain(&j.name) == "Hips").expect("the body has hips");
        Ok(Clips { bones, hips, leg: hip.at.y - foot.at.y, ankle: foot.at.y, model })
    }

    /// Each animation's name and length in seconds.
    pub fn list(&self) -> Vec<(String, f32)> {
        self.model.animations.iter().map(|a| (a.name.clone(), a.duration)).collect()
    }

    /// `human`'s joints `time` seconds into animation `clip`, for its model's nodes.
    pub(crate) fn pose(&self, human: &Human, clip: usize, time: f32) -> Vec<Option<Trs>> {
        let world = world_at(&self.model, clip, time);
        let rest = human.rest();
        let mut turns = vec![Quat::IDENTITY; rest.len()];
        let mut lined = vec![Quat::IDENTITY; rest.len()];
        let mut set = vec![None; rest.len() + 1];
        for (i, r) in rest.iter().enumerate() {
            let parent = human.parent(i);
            turns[i] = match &self.bones[i] {
                Some(s) => {
                    // From its rest pose to now, in the world.
                    let m = world[s.node] * s.inverse_bind;
                    let moved = turn_of(&m);
                    if let Some((end, dir)) = s.aim {
                        let above = parent.map_or(Quat::IDENTITY, |p| lined[p]);
                        lined[i] = Quat::from_rotation_arc((above * (rest[end].at - r.at)).normalize_or(dir), dir) * above;
                    }
                    moved * lined[i] * r.turn
                }
                // A bone they don't have stays as it is on its parent.
                None => parent.map_or(r.turn, |p| turns[p] * rest[p].turn.inverse() * r.turn),
            }
            .normalize();
            let nd = &human.model.nodes[node_of(i)];
            let at = if i == self.hips {
                let s = self.bones[i].as_ref().expect("checked when read");
                let now = (world[s.node] * s.inverse_bind).transform_point3(s.at);
                // Their units may differ (centimetres): the skin's scale says.
                let unit = (world[s.node] * s.inverse_bind).determinant().abs().cbrt().max(1e-9);
                let foot = human.joint("mixamorig:LeftFoot").map_or(0.0, |f| rest[f].at.y);
                let k = (r.at.y - foot) / (self.leg * unit);
                let home = Vec3::new(s.at.x * unit, self.ankle * unit, s.at.z * unit);
                Vec3::new(r.at.x, foot, r.at.z) + (now - home) * k
            } else {
                nd.translation
            };
            let turn = parent.map_or(turns[i], |p| turns[p].inverse() * turns[i]);
            set[node_of(i)] = Some((at, turn.normalize(), Vec3::ONE));
        }
        set
    }

    /// How far each limb's rest direction is from `human`'s, in degrees.
    pub fn rest_gaps(&self, human: &Human) -> Vec<(&'static str, f32)> {
        let rest = human.rest();
        let gap = |(i, (n, b)): (usize, (&'static str, &Option<Source>))| {
            let (end, dir) = b.as_ref()?.aim?;
            Some((n, dir.angle_between(rest[end].at - rest[i].at).to_degrees()))
        };
        human.joint_names().zip(&self.bones).enumerate().filter_map(gap).collect()
    }
}

fn turn_of(m: &Mat4) -> Quat {
    let m = Mat3::from_mat4(*m);
    let x = m.x_axis.normalize_or(Vec3::X);
    let y = (m.y_axis - x * x.dot(m.y_axis)).normalize_or(Vec3::Y);
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Settings;
    use wundur_render::gltf::{Animation, Channel, Interp, Path3};

    /// Another rig with our proportions but every bone's axes turned, standing in centimetres
    /// under a scaled root, whose left arm goes from its rest pose to straight up.
    fn other_rig(h: &Human) -> Model {
        let twist = Quat::from_euler(wundur_render::glam::EulerRot::XYZ, 0.7, -1.1, 2.0);
        let mut m = Human::new(*h.settings()).model;
        let rest = h.rest();
        let turn: Vec<Quat> = rest.iter().map(|r| r.turn * twist).collect();
        for (i, r) in rest.iter().enumerate() {
            let (at, q) = match h.parent(i) {
                Some(p) => (turn[p].inverse() * (r.at - rest[p].at) * 100.0, turn[p].inverse() * turn[i]),
                None => (r.at * 100.0, turn[i]),
            };
            (m.nodes[node_of(i)].translation, m.nodes[node_of(i)].rotation) = (at, q);
            m.skins[0].inverse_bind[i] = Mat4::from_rotation_translation(turn[i], r.at * 100.0).inverse();
        }
        let hips = node_of(h.joint("mixamorig:Hips").unwrap());
        let mut root = m.nodes[hips].clone();
        root.name = "Armature".into();
        root.children = vec![hips];
        (root.translation, root.rotation, root.scale) = (Vec3::ZERO, Quat::IDENTITY, Vec3::splat(0.01));
        m.nodes.push(root);
        m.roots = vec![m.nodes.len() - 1];
        let arm = h.joint("mixamorig:LeftArm").unwrap();
        let p = h.parent(arm).unwrap();
        let up = turn[p].inverse() * Quat::from_rotation_arc(rest[arm].dir, Vec3::Y) * turn[arm];
        let from = turn[p].inverse() * turn[arm];
        m.animations = vec![Animation {
            name: "Raise".into(),
            duration: 1.0,
            channels: vec![Channel { node: node_of(arm), path: Path3::Rotation, interp: Interp::Linear, times: vec![0.0, 1.0], values: [from.to_array(), up.to_array()].concat() }],
        }];
        m
    }

    #[test]
    fn a_clip_from_a_rig_with_other_axes_and_units_plays_the_same() {
        let h = Human::new(Settings::default());
        let clips = Clips::new(other_rig(&h)).unwrap();
        assert_eq!(clips.list(), [("Raise".to_string(), 1.0)]);
        // At its start it is the rest pose.
        let (rest, start) = (h.pose(None), h.pose(Some((&clips, 0, 0.0))));
        let far = rest.pos.iter().zip(&start.pos).map(|(a, b)| (*a - *b).length()).fold(0.0, f32::max);
        assert!(far < 1e-3, "{far} m off at rest");
        // At its end the left arm points up, and the right one hasn't moved.
        let end = h.pose(Some((&clips, 0, 1.0)));
        let at = |s: &wundur_render::pose::Scene, n: &str| s.world[node_of(h.joint(n).unwrap())].w_axis.truncate();
        let dir = (at(&end, "mixamorig:LeftForeArm") - at(&end, "mixamorig:LeftArm")).normalize();
        assert!(dir.dot(Vec3::Y) > 0.999, "{dir}");
        assert!((at(&end, "mixamorig:RightHand") - at(&rest, "mixamorig:RightHand")).length() < 1e-3);
    }

    #[test]
    fn on_another_shape_bones_keep_their_length_and_it_stays_on_the_floor() {
        let clips = Clips::new(other_rig(&Human::new(Settings::default()))).unwrap();
        let h = Human::new(Settings { age: 90.0, weight: 1.0, ..Settings::default() });
        let (rest, s) = (h.pose(None), h.pose(Some((&clips, 0, 0.5))));
        for i in 0..h.rest().len() {
            let Some(p) = h.parent(i) else { continue };
            let len = |s: &wundur_render::pose::Scene| (s.world[node_of(i)].w_axis - s.world[node_of(p)].w_axis).length();
            assert!((len(&rest) - len(&s)).abs() < 1e-4);
        }
        assert!(s.min.y.abs() < 0.03, "{}", s.min.y);
    }

    #[test]
    fn rigs_it_cannot_use_say_why() {
        let h = Human::new(Settings::default());
        let mut none = other_rig(&h);
        none.animations.clear();
        assert!(Clips::new(none).err().unwrap().contains("no animations"));
        let mut named = other_rig(&h);
        named.nodes.iter_mut().for_each(|n| n.name = "bone".into());
        assert!(Clips::new(named).err().unwrap().contains("Hips"));
    }

    #[test]
    fn limbs_point_at_their_next_joint() {
        assert_eq!(limb_end("mixamorig:LeftHandIndex1").as_deref(), Some("LeftHandIndex2"));
        assert_eq!(limb_end("mixamorig:RightHandThumb3"), None);
        assert_eq!(limb_end("RightUpLeg").as_deref(), Some("RightLeg"));
        assert_eq!(limb_end("mixamorig:Spine1"), None);
        assert_eq!(limb_end("mixamorig:LeftFoot"), None);
    }
}
