//! Animations made for another skeleton (a GLB with Mixamo bone names), played on a
//! [`Human`] of any shape.
//!
//! Skeletons agree on bone names but not on rest poses or bone axes, so a bone's own numbers
//! can't be copied. What is copied is how far each bone has turned in the world from its
//! rest pose, after lining up the limbs' rest directions. The hips' path is scaled by the
//! length of the legs. It's worked out for each frame as it is drawn, so it follows the shape.
//!
//! Some come with Wundur (`data/clips.bin` and `clips-2.bin`, made by `examples/pack_clips.rs`):
//! Quaternius's Universal Animation Library and its second part, CC0, and a few made here.

use std::io::Read;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use wundur_render::glam::{Mat3, Mat4, Quat, Vec3};
use wundur_render::gltf::{self, Animation, Channel, Facts, Interp, Model, Node, Path3, Skin};
use wundur_render::pose::{Trs, world_at};

use crate::body::{Human, node_of};
use crate::data::Body;

static BUILT_IN: [&[u8]; 2] = [include_bytes!("../data/clips.bin"), include_bytes!("../data/clips-2.bin")];

/// Who made the animations that come with Wundur.
pub const BUILT_IN_BY: &str = "Universal Animation Library by Quaternius, https://quaternius.com/packs/universalanimationlibrary.html and universalanimationlibrary2.html, CC0";

/// How fast those that go somewhere go, in metres a second on their own skeleton: from the
/// same library's files in which they do (these stay in place).
const MOVES: [(&str, f32); 22] = [
    ("Walk", 1.33),
    ("Walk, formal", 1.33),
    ("Jog", 3.93),
    ("Walk, high knees", 0.97),
    ("Jog, high knees", 5.36),
    ("Sprint", 9.5),
    ("Sprint, bounding", 8.25),
    ("Crouch walk", 0.75),
    ("Push", 0.3),
    ("Roll", 3.4),
    ("Swim", 2.18),
    ("Sword attack", 0.98),
    ("Fall dead", 0.27),
    // Of the second part: from its feet, which walk in place, and from how far its root goes.
    ("Walk, carrying", 0.78),
    ("Walk, carrying a lot", 0.62),
    ("Zombie walk", 0.93),
    ("Sword cut", 0.81),
    ("Sword cut back", 0.2),
    ("Sword heavy cut", 0.78),
    ("Sword combo", 0.78),
    ("Sword dash", 2.36),
    ("Shield dash", 0.91),
];

/// Animations: a file's, then those that come with Wundur.
#[derive(Clone)]
pub struct Clips(Vec<Arc<Set>>);

/// One skeleton's animations.
struct Set {
    /// The skeleton and its animations; its meshes are dropped.
    model: Model,
    /// By our joint: theirs of the same name.
    bones: Vec<Option<Source>>,
    hips: usize,
    /// Their hips' height over their ankle in the rest pose, and the ankle's height.
    leg: f32,
    ankle: f32,
    /// The middle of their hip joints in the rest pose, and ours.
    seat: Vec3,
    legs: [usize; 2],
}

#[derive(Clone, Copy)]
struct Source {
    node: usize,
    inverse_bind: Mat4,
    at: Vec3,
    /// Our next joint of the same limb (none: the end of a finger, along its own bone), and the
    /// direction to theirs in their rest pose.
    aim: Option<(Option<usize>, Vec3)>,
    /// The end of a finger nothing says the direction of: lined up as the bone before it is.
    follows: bool,
}

/// A bone's name as Mixamo has it, without its prefix. Unreal's names are understood too.
fn plain(name: &str) -> String {
    let n = name.rsplit(':').next().unwrap_or(name);
    let whole = match n {
        "pelvis" => "Hips",
        "spine_01" => "Spine",
        "spine_02" => "Spine1",
        "spine_03" => "Spine2",
        "neck_01" => "Neck",
        "head" => "Head",
        _ => "",
    };
    if !whole.is_empty() {
        return whole.into();
    }
    let Some((part, side)) = n.strip_suffix("_l").map(|p| (p, "Left")).or_else(|| n.strip_suffix("_r").map(|p| (p, "Right"))) else { return n.into() };
    let to = match part {
        "clavicle" => "Shoulder".to_string(),
        "upperarm" => "Arm".into(),
        "lowerarm" => "ForeArm".into(),
        "hand" => "Hand".into(),
        "thigh" => "UpLeg".into(),
        "calf" => "Leg".into(),
        "foot" => "Foot".into(),
        "ball" => "ToeBase".into(),
        _ => {
            let finger = [("thumb", "Thumb"), ("index", "Index"), ("middle", "Middle"), ("ring", "Ring"), ("pinky", "Pinky")].into_iter().find_map(|(f, to)| Some((to, part.strip_prefix(f)?.strip_prefix("_0")?)));
            match finger.filter(|(_, k)| matches!(*k, "1" | "2" | "3")) {
                Some((f, k)) => format!("Hand{f}{k}"),
                None => return n.into(),
            }
        }
    };
    format!("{side}{to}")
}

/// For the last bone of a finger or thumb: the one before it, and its end if they have one.
fn finger_end(name: &str) -> Option<[String; 2]> {
    let n = plain(name);
    let finger = n.strip_suffix('3').filter(|f| f.contains("Hand"))?;
    Some([format!("{finger}2"), format!("{finger}4")])
}

/// The joint a limb's bone points at: these are lined up between rest poses. Others (spine,
/// neck, shoulders, feet) sit differently in the body from rig to rig without the body
/// standing differently, so they aren't.
fn limb_end(name: &str) -> Option<String> {
    let n = plain(name);
    let n = n.as_str();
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
    /// Those of a file, and those that come with Wundur.
    pub fn load(path: &Path) -> Result<Clips, String> {
        Clips::new(gltf::load(path)?)
    }

    pub fn new(model: Model) -> Result<Clips, String> {
        Ok(Clips([vec![Arc::new(Set::new(model)?)], Clips::built_in().0].concat()))
    }

    /// Those that come with Wundur.
    pub fn built_in() -> Clips {
        static READ: OnceLock<[Arc<Set>; 2]> = OnceLock::new();
        Clips(READ.get_or_init(|| BUILT_IN.map(|b| Arc::new(Set::new(come_round(calmer(unpack(b)))).expect("the packed animations")))).to_vec())
    }

    /// Each animation's name and length in seconds.
    pub fn list(&self) -> Vec<(String, f32)> {
        self.0.iter().flat_map(|s| s.model.animations.iter().map(|a| (a.name.clone(), a.duration))).collect()
    }

    fn find(&self, mut clip: usize) -> Option<(&Set, usize)> {
        self.0.iter().find_map(|s| {
            let n = s.model.animations.len();
            if clip < n {
                return Some((&**s, clip));
            }
            clip -= n;
            None
        })
    }

    /// Tells one of them from any other there is.
    pub(crate) fn id(&self, clip: usize) -> (usize, usize) {
        self.find(clip).map_or((0, clip), |(s, i)| (std::ptr::from_ref(s) as usize, i))
    }

    /// `human`'s joints `time` seconds into animation `clip`, for its model's nodes.
    pub(crate) fn pose(&self, human: &Human, clip: usize, time: f32) -> Vec<Option<Trs>> {
        self.find(clip).map(|(s, i)| s.pose(human, i, time)).unwrap_or_default()
    }

    /// How fast `human` goes over the ground in an animation, in metres a second, for a game to
    /// move it by: what its maker says ([`MOVES`]), as long as these legs are, or else what its
    /// feet say. None for one that goes nowhere.
    pub fn speed(&self, human: &Human, clip: usize) -> Option<f32> {
        let (set, i) = self.find(clip)?;
        let here = self.set_of(clip)?;
        if !Clips::built_in().0.iter().any(|s| Arc::ptr_eq(s, here)) {
            return self.by_feet(human, clip);
        }
        let made = MOVES.iter().find(|m| m.0 == set.model.animations[i].name)?.1;
        let at = |n: &str| human.joint(n).map_or(0.0, |j| human.rest()[j].at.y);
        Some(made * (at("mixamorig:Hips") - at("mixamorig:LeftFoot")) / set.leg)
    }

    fn set_of(&self, mut clip: usize) -> Option<&Arc<Set>> {
        self.0.iter().find(|s| {
            let n = s.model.animations.len();
            let here = clip < n;
            clip = clip.wrapping_sub(n);
            here
        })
    }

    /// The same from the feet on the floor, which an animation that stays in place slides back,
    /// and from how far one that doesn't carries it.
    fn by_feet(&self, human: &Human, clip: usize) -> Option<f32> {
        const FPS: f32 = 60.0;
        let long = self.list().get(clip)?.1;
        let frames = (long * FPS) as usize;
        if frames < 10 {
            return None;
        }
        let feet = ["LeftFoot", "LeftToeBase", "RightFoot", "RightToeBase"].map(|n| human.joint(&format!("mixamorig:{n}")).expect("the body has feet"));
        let hips = human.joint("mixamorig:Hips")?;
        let at: Vec<([Vec3; 4], Vec3)> = (0..=frames)
            .map(|f| {
                let world = human.world(&self.pose(human, clip, f as f32 / FPS));
                (feet.map(|j| world[j].0), world[hips].0)
            })
            .collect();
        let high = |f: usize, k: usize| at[f].0[k].y - human.rest()[feet[k]].at.y;
        // The part of a foot that bears it is the lowest for its height at rest.
        let slides: Vec<Vec3> = (1..at.len())
            .filter_map(|f| {
                let k = (0..4).min_by(|a, b| high(f, *a).total_cmp(&high(f, *b)))?;
                (high(f, k) < 0.025 && high(f - 1, k) < 0.025).then(|| (at[f - 1].0[k] - at[f].0[k]).with_y(0.0) * FPS)
            })
            .collect();
        let way = slides.iter().sum::<Vec3>().normalize_or_zero();
        // Feet coming down and leaving are slower than the ground: not those.
        let mut along: Vec<f32> = slides.iter().map(|v| v.dot(way)).collect();
        along.sort_by(f32::total_cmp);
        let slid = along.get(along.len() * 7 / 10).copied().unwrap_or(0.0);
        // Shuffling about goes both ways.
        let slid = if slides.iter().sum::<Vec3>().length() < 0.45 * slides.iter().map(|v| v.length()).sum::<f32>() { 0.0 } else { slid };
        let carried = (at[at.len() - 1].1 - at[0].1).with_y(0.0).length() / long;
        Some(slid + carried).filter(|s| *s > 0.25)
    }

    /// How far each limb's rest direction is from `human`'s in the first file, in degrees.
    pub fn rest_gaps(&self, human: &Human) -> Vec<(&'static str, f32)> {
        self.0[0].rest_gaps(human)
    }
}

/// The packed animations as the model they came from: a JSON head (its length first), then
/// each clip's turns (four shorts a bone) and hips (three shorts, tenths of a millimetre) by
/// frame, all in one zlib stream.
fn unpack(packed: &[u8]) -> Model {
    let mut raw = vec![];
    flate2::read::ZlibDecoder::new(packed).read_to_end(&mut raw).expect("the packed animations");
    let len = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    /// Its name, what it hangs from, and where and how it is at rest.
    type Bone = (String, Option<usize>, [f32; 3], [f32; 4]);
    #[derive(serde::Deserialize)]
    struct Head {
        fps: f32,
        bones: Vec<Bone>,
        bind: Vec<[f32; 16]>,
        hips: usize,
        clips: Vec<(String, usize)>,
    }
    let h: Head = serde_json::from_slice(&raw[4..4 + len]).expect("the packed animations' head");
    let mut shorts = raw[4 + len..].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b) as f32);
    let nodes = h.bones.iter().enumerate().map(|(i, (name, _, t, r))| Node {
        name: name.clone(),
        children: h.bones.iter().enumerate().filter(|(_, b)| b.1 == Some(i)).map(|(k, _)| k).collect(),
        translation: Vec3::from_array(*t),
        rotation: Quat::from_array(*r).normalize(),
        scale: Vec3::ONE,
        matrix: None,
        mesh: None,
        skin: None,
        point: false,
    });
    let nodes: Vec<Node> = nodes.collect();
    let animations = h
        .clips
        .iter()
        .map(|(name, frames)| {
            let times: Vec<f32> = (0..*frames).map(|f| f as f32 / h.fps).collect();
            let (mut turns, mut hips) = (vec![vec![]; nodes.len()], vec![]);
            for _ in 0..*frames {
                turns.iter_mut().for_each(|t| t.extend(shorts.by_ref().take(4).map(|x| x / 32767.0)));
                hips.extend(shorts.by_ref().take(3).map(|x| x / 10_000.0));
            }
            let channel = |node, path, values| Channel { node, path, interp: Interp::Linear, times: times.clone(), values };
            let mut channels: Vec<Channel> = turns.into_iter().enumerate().map(|(i, v)| channel(i, Path3::Rotation, v)).collect();
            channels.push(channel(h.hips, Path3::Translation, hips));
            Animation { name: name.clone(), duration: times.last().copied().unwrap_or(0.0), channels }
        })
        .collect();
    let skin = Skin { joints: (0..nodes.len()).collect(), inverse_bind: h.bind.iter().map(Mat4::from_cols_array).collect() };
    let roots = h.bones.iter().enumerate().filter(|b| b.1.1.is_none()).map(|b| b.0).collect();
    Model { nodes, roots, meshes: vec![], skins: vec![skin], materials: vec![], images: vec![], animations, facts: Facts::default() }
}

/// Those of them whose steps are made calmer ([`crate::gait`]), and what they were at the end.
fn calmer(mut model: Model) -> Model {
    for steps in &crate::gait::STEPS {
        let Some(i) = model.animations.iter().position(|a| a.name == steps.clip) else { continue };
        let find = |name: &str| model.nodes.iter().position(|n| plain(&n.name) == name);
        let Some(to) = crate::gait::calmer(&model, &model.animations[i], steps, find) else { continue };
        let was = std::mem::replace(&mut model.animations[i], to);
        if let Some(name) = steps.before {
            model.animations.push(Animation { name: name.into(), ..was });
        }
    }
    model
}

/// Those that end nearly as they start end just so: played over and over, who stands still would twitch
/// a little each time round.
fn come_round(mut model: Model) -> Model {
    let turn = |c: &Channel, k: usize| Quat::from_slice(&c.values[4 * k..]);
    let place = |c: &Channel, k: usize| Vec3::from_slice(&c.values[3 * k..]);
    for a in &mut model.animations {
        let nearly = a.channels.iter().all(|c| {
            let last = c.times.len() - 1;
            match c.path {
                Path3::Rotation => turn(c, 0).angle_between(turn(c, last)) < 0.1,
                Path3::Translation => place(c, 0).distance(place(c, last)) < 0.03,
                _ => false,
            }
        });
        if !nearly {
            continue;
        }
        // Over its last part.
        let (long, over) = (a.duration, (a.duration / 3.0).min(0.8));
        for c in &mut a.channels {
            let last = c.times.len() - 1;
            let (turns, moves) = match c.path {
                Path3::Rotation => ((turn(c, last).inverse() * turn(c, 0)).normalize(), Vec3::ZERO),
                _ => (Quat::IDENTITY, place(c, 0) - place(c, last)),
            };
            for k in 0..=last {
                let much = crate::hairdo::smooth(long - over, long, c.times[k]);
                match c.path {
                    Path3::Rotation => (turn(c, k) * Quat::IDENTITY.slerp(turns, much)).normalize().write_to_slice(&mut c.values[4 * k..]),
                    _ => (place(c, k) + moves * much).write_to_slice(&mut c.values[3 * k..]),
                }
            }
        }
    }
    model
}

impl Set {
    fn new(mut model: Model) -> Result<Set, String> {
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
            Some(Source { node: skin.joints[i], inverse_bind, at: inverse_bind.inverse().w_axis.truncate(), aim: None, follows: false })
        };
        let bones: Vec<Option<Source>> = body
            .joints
            .iter()
            .map(|j| {
                let mut s = find(&j.name)?;
                s.aim = if let Some([before, end]) = finger_end(&j.name) {
                    // Without its end, a finger that is straight that far goes on so. Left as it
                    // is, it would keep the turn of the whole arm between the rest poses.
                    let way = find(&end).map(|e| e.at - s.at).or_else(|| {
                        let (mid, first) = (find(&before)?.at, find(&before.replace('2', "1"))?.at);
                        Some(s.at - mid).filter(|d| d.angle_between(mid - first) < 0.1)
                    });
                    s.follows = true;
                    way.and_then(Vec3::try_normalize).map(|d| (None, d))
                } else {
                    limb_end(&j.name).and_then(|e| {
                        let ours = body.joints.iter().position(|j| plain(&j.name) == e)?;
                        Some((Some(ours), (find(&e)?.at - s.at).try_normalize()?))
                    })
                };
                Some(s)
            })
            .collect();
        let need = |name: &str| find(name).ok_or_else(|| format!("its skeleton has no {name} bone (it needs Mixamo's bone names, or Unreal's)"));
        let (hip, foot, head) = (need("Hips")?, need("LeftFoot")?, need("Head")?);
        need("LeftArm")?;
        let seat = (need("LeftUpLeg")?.at + need("RightUpLeg")?.at) / 2.0;
        if !(hip.at.y > foot.at.y && head.at.y > hip.at.y) {
            return Err("its skeleton isn't standing upright (Y up) in its rest pose".into());
        }
        let hips = body.joints.iter().position(|j| plain(&j.name) == "Hips").expect("the body has hips");
        let legs = ["LeftUpLeg", "RightUpLeg"].map(|n| body.joints.iter().position(|j| plain(&j.name) == n).expect("the body has legs"));
        Ok(Set { seat, legs, bones, hips, leg: hip.at.y - foot.at.y, ankle: foot.at.y, model })
    }

    fn pose(&self, human: &Human, clip: usize, time: f32) -> Vec<Option<Trs>> {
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
                    if s.follows && let Some(p) = parent {
                        lined[i] = lined[p];
                    }
                    if let Some((end, dir)) = s.aim {
                        let above = parent.map_or(Quat::IDENTITY, |p| lined[p]);
                        lined[i] = Quat::from_rotation_arc((above * end.map_or(r.dir, |e| rest[e].at - r.at)).normalize_or(dir), dir) * above;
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
                let now = (world[s.node] * s.inverse_bind).transform_point3(self.seat);
                // Their units may differ (centimetres): the skin's scale says.
                let unit = (world[s.node] * s.inverse_bind).determinant().abs().cbrt().max(1e-9);
                let foot = human.joint("mixamorig:LeftFoot").map_or(0.0, |f| rest[f].at.y);
                // By the middle of the hip joints, not by the bone, which starts anywhere above
                // them: however the hips tip, the legs hang from where theirs do.
                let legs = self.legs.map(|l| rest[l].at);
                let seat = (legs[0] + legs[1]) / 2.0;
                let k = (seat.y - foot) / ((self.seat.y - self.ankle) * unit);
                let home = Vec3::new(self.seat.x * unit, self.ankle * unit, self.seat.z * unit);
                let to = Vec3::new(seat.x, foot, seat.z) + (now - home) * k;
                to + turns[i] * r.turn.inverse() * (r.at - seat)
            } else {
                nd.translation
            };
            let turn = parent.map_or(turns[i], |p| turns[p].inverse() * turns[i]);
            set[node_of(i)] = Some((at, turn.normalize(), Vec3::ONE));
        }
        set
    }

    fn rest_gaps(&self, human: &Human) -> Vec<(&'static str, f32)> {
        let rest = human.rest();
        let gap = |(i, (n, b)): (usize, (&'static str, &Option<Source>))| {
            let (end, dir) = b.as_ref()?.aim?;
            Some((n, dir.angle_between(end.map_or(rest[i].dir, |e| rest[e].at - rest[i].at)).to_degrees()))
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
        assert_eq!(clips.list()[0], ("Raise".to_string(), 1.0));
        assert!(clips.list().len() > 30);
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
        let h = Human::new(Settings::default().with("age", 90.0).with("weight", 1.0));
        let (rest, s) = (h.pose(None), h.pose(Some((&clips, 0, 0.5))));
        for i in 0..h.rest().len() {
            let Some(p) = h.parent(i) else { continue };
            let len = |s: &wundur_render::pose::Scene| (s.world[node_of(i)].w_axis - s.world[node_of(p)].w_axis).length();
            assert!((len(&rest) - len(&s)).abs() < 1e-4);
        }
        assert!(s.min.y.abs() < 0.03, "{}", s.min.y);
    }

    #[test]
    fn speeds_are_those_of_the_feet_on_the_floor() {
        let clips = Clips::built_in();
        let h = Human::new(Settings::default());
        let of = |n: &str| clips.list().iter().position(|c| c.0 == n).unwrap_or_else(|| panic!("{n}"));
        assert!(MOVES.iter().all(|m| clips.speed(&h, of(m.0)).is_some()));
        for n in ["Walk", "Walk, formal", "Jog", "Sprint", "Crouch walk", "Walk, carrying", "Zombie walk"] {
            let (said, seen) = (clips.speed(&h, of(n)).unwrap(), clips.by_feet(&h, of(n)).unwrap_or_else(|| panic!("{n}: its feet stay nowhere")));
            assert!((seen / said - 1.0).abs() < 0.2, "{n}: {said} {seen}");
        }
        for n in ["Idle", "Idle, relaxed", "Sitting", "Sitting, upright", "Talking", "Dance"] {
            assert!(clips.speed(&h, of(n)).is_none() && clips.by_feet(&h, of(n)).is_none(), "{n}");
        }
        // Longer legs go further with each step.
        let tall = Human::new(Settings::default().with("height", 0.85));
        assert!(clips.speed(&tall, of("Walk")) > clips.speed(&h, of("Walk")));
    }

    #[test]
    fn names_are_each_of_one_and_climbing_goes_up() {
        let clips = Clips::built_in();
        let list = clips.list();
        let names: std::collections::BTreeSet<_> = list.iter().map(|c| &c.0).collect();
        assert_eq!(names.len(), list.len());
        let h = Human::new(Settings::default());
        let n = list.iter().position(|c| c.0 == "Climb up").unwrap();
        let hips = h.joint("mixamorig:Hips").unwrap();
        let up = h.world(&clips.pose(&h, n, list[n].1))[hips].0 - h.world(&clips.pose(&h, n, 0.0))[hips].0;
        assert!((0.8..1.2).contains(&up.y) && up.z > 1.0, "{up}");
    }

    /// Who does one over and over doesn't twitch where it starts again.
    #[test]
    fn those_that_come_round_do_so_exactly() {
        let h = Human::new(Settings::default());
        // How far the body is from where it started, in millimetres.
        let gap = |clips: &Clips, i: usize| {
            let ends = [0.0, clips.list()[i].1].map(|t| h.world(&clips.pose(&h, i, t)));
            ends[0].iter().zip(&ends[1]).map(|(a, b)| a.0.distance(b.0) * 1000.0).fold(0.0, f32::max)
        };
        let clips = Clips::built_in();
        let of = |n: &str| clips.list().iter().position(|c| c.0 == n).unwrap_or_else(|| panic!("{n}"));
        for n in ["Idle", "Walk, formal", "Jog", "Sprint", "Sword cut", "Zombie idle"] {
            assert!(gap(&clips, of(n)) < 0.1, "{n}: {}", gap(&clips, of(n)));
        }
        // One that goes from here to there is left as it is.
        assert!(gap(&clips, of("Sit down")) > 400.0 && gap(&clips, of("Fall dead")) > 1600.0);
    }

    #[test]
    fn those_made_here_stand_and_sit_upright_and_come_round() {
        let clips = Clips::built_in();
        let h = Human::new(Settings::default());
        for n in ["Idle, relaxed", "Sitting, upright"] {
            let i = clips.list().iter().position(|c| c.0 == n).unwrap();
            let long = clips.list()[i].1;
            let at = |s: &wundur_render::pose::Scene, j: &str| s.world[node_of(h.joint(&format!("mixamorig:{j}")).unwrap())].w_axis.truncate();
            let (first, last) = (h.pose(Some((&clips, i, 0.0))), h.pose(Some((&clips, i, long))));
            let gap = first.pos.iter().zip(&last.pos).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(gap < 0.01, "{n}: {gap}");
            for k in 0..8 {
                let s = h.pose(Some((&clips, i, long * k as f32 / 8.0)));
                let d = at(&s, "Head") - at(&s, "Hips");
                assert!(d.z.abs() < d.y * 0.1, "{n} leans: {d}");
                if n == "Idle, relaxed" {
                    for j in ["LeftFoot", "RightFoot", "LeftToeBase", "RightToeBase"] {
                        assert!(at(&s, j).distance(at(&first, j)) < 0.006, "{j} slides");
                    }
                }
            }
        }
    }

    /// The whole back bends, from the hips to the chest: no joint of it takes most of a bend, and
    /// hips don't lean back under a punch.
    #[test]
    fn backs_bend_along_their_whole_length() {
        let clips = Clips::built_in();
        let h = Human::new(Settings::default());
        let back = ["Hips", "Spine", "Spine1", "Spine2"].map(|n| h.joint(&format!("mixamorig:{n}")).unwrap());
        for (n, (clip, long)) in clips.list().into_iter().enumerate() {
            for f in 0..=(long * 10.0) as usize {
                let world = h.world(&clips.pose(&h, n, f as f32 / 10.0));
                let turned = back.map(|i| (world[i].1 * h.rest()[i].turn.inverse()).normalize());
                let all = turned[0].angle_between(turned[3]).to_degrees();
                for k in 0..3 {
                    let here = turned[k].angle_between(turned[k + 1]).to_degrees();
                    assert!(here < all * 0.4 + 2.0 && here < 32.0, "{clip} at {f}: {here} of {all} degrees at joint {k}");
                }
                if clip == "Jab" || clip == "Cross punch" {
                    let tipped = (turned[0] * Vec3::Y).dot((turned[0] * Vec3::Z).with_y(0.0).normalize()).asin().to_degrees();
                    assert!(tipped > -9.0, "{clip} at {f}: hips lean back {tipped}");
                }
            }
        }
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

    /// Each finger is bent as it is in the animation, its last joint too; and hands are flat,
    /// loose or closed where they should be.
    #[test]
    fn fingers_bend_as_they_do_in_the_animation() {
        assert_eq!(finger_end("mixamorig:RightHandThumb3"), Some(["RightHandThumb2".into(), "RightHandThumb4".into()]));
        assert_eq!(finger_end("mixamorig:LeftHandIndex2"), None);
        let clips = Clips::built_in();
        let set = &clips.0[0];
        for s in [Settings::default(), Settings::default().with("weight", 1.0).with("age", 80.0).with("upper_back", 1.0)] {
            let h = Human::new(s);
            for (clip, (least, most)) in [("T-pose", (0.0, 3.0)), ("Idle, relaxed", (30.0, 80.0)), ("Idle", (30.0, 80.0)), ("Walk", (30.0, 80.0)), ("Jab", (220.0, 290.0)), ("Drive", (180.0, 240.0)), ("Push", (0.0, 25.0)), ("Pistol aim", (110.0, 240.0))] {
                let n = clips.list().iter().position(|c| c.0 == clip).unwrap();
                let t = clips.list()[n].1 * 0.4;
                let (ours, theirs) = (h.world(&clips.pose(&h, n, t)), world_at(&set.model, n, t));
                for side in ["Left", "Right"] {
                    for finger in ["Thumb", "Index", "Middle", "Ring", "Pinky"] {
                        let j = [1, 2, 3].map(|k| h.joint(&format!("mixamorig:{side}Hand{finger}{k}")).unwrap());
                        let ways = j.map(|i| ours[i].1 * h.rest()[i].turn.inverse() * h.rest()[i].dir);
                        // Their rest is straight, so how a bone has turned is where it points.
                        let was = j.map(|i| set.bones[i].unwrap()).map(|s| turn_of(&(theirs[s.node] * s.inverse_bind)) * set.bones[j[2]].unwrap().aim.unwrap().1);
                        let last = |w: [Vec3; 3]| w[1].angle_between(w[2]).to_degrees();
                        assert!((last(ways) - last(was)).abs() < 8.0, "{clip} {side} {finger}: {} for {}", last(ways), last(was));
                        if finger == "Middle" {
                            let hand = h.joint(&format!("mixamorig:{side}Hand")).unwrap();
                            let along = (ours[j[0]].0 - ours[hand].0).normalize();
                            let all = along.angle_between(ways[0]) + ways[0].angle_between(ways[1]) + ways[1].angle_between(ways[2]);
                            assert!((least..most + 8.0).contains(&all.to_degrees()), "{clip} {side}: {}", all.to_degrees());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hands_mirror_each_other() {
        let h = Human::new(Settings::default().with("weight", 0.8).with("upper_back", 0.6));
        for finger in ["", "Thumb1", "Thumb2", "Thumb3", "Index1", "Index2", "Index3", "Middle1", "Middle2", "Middle3", "Ring1", "Ring2", "Ring3", "Pinky1", "Pinky2", "Pinky3"] {
            let [l, r] = ["Left", "Right"].map(|side| h.rest()[h.joint(&format!("mixamorig:{side}Hand{finger}")).unwrap()].at);
            let off = l.distance(r * Vec3::new(-1.0, 1.0, 1.0));
            assert!(off < 0.001, "Hand{finger}: {:.1} mm", off * 1000.0);
        }
    }

    #[test]
    fn fingers_never_snap() {
        let clips = Clips::built_in();
        let h = Human::new(Settings::default());
        let fingers: Vec<usize> = h.joint_names().enumerate().filter(|(_, n)| n.contains("Hand") && n.ends_with(['1', '2', '3'])).map(|(i, _)| i).collect();
        assert_eq!(fingers.len(), 30);
        for (n, (clip, long)) in clips.list().into_iter().enumerate() {
            let at = |f: usize| {
                let p = clips.pose(&h, n, f as f32 / 30.0);
                fingers.iter().map(|i| p[node_of(*i)].unwrap().1).collect::<Vec<_>>()
            };
            let mut last = at(0);
            for f in 1..(long * 30.0).round() as usize {
                let now = at(f);
                let most = last.iter().zip(&now).map(|(a, b)| a.angle_between(*b).to_degrees()).fold(0.0, f32::max);
                assert!(most < 22.0, "{clip}: {most} degrees at frame {f}");
                last = now;
            }
        }
    }
}
