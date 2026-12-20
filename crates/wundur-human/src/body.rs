//! The settings turned into a body: which targets apply and how strongly, the blended mesh,
//! its joints, and the model the renderer draws.

use std::collections::HashMap;

use wundur_render::glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Facts, Material, Mesh, Model, Node, Prim, Skin, TexRef, Texture};
use wundur_render::pose::{Scene, Trs, pose_with};

use crate::clips::Clips;
use crate::data::{Body, SKIN, TARGET_UNIT};
use crate::doc::Settings;

/// The mesh's decimetres to metres.
const SCALE: f32 = 0.1;

/// The macro settings (MakeHuman's 0 to 1 scales).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Macro {
    /// 0 female, 1 male.
    pub gender: f32,
    /// 0 newborn, 0.1875 ten, 0.5 twenty-five, 1 ninety.
    pub age: f32,
    pub muscle: f32,
    pub weight: f32,
}

/// MakeHuman's age scale for `years` (10 and up).
pub fn age_scale(years: f32) -> f32 {
    if years <= 25.0 { 0.1875 + (years - 10.0) / 15.0 * 0.3125 } else { 0.5 + (years - 25.0) / 65.0 * 0.5 }
}

/// A three-step scale as two shares: below the middle between the first two, above it the
/// last two.
fn steps(v: f32, mid_at: f32, names: [&str; 3], from: f32) -> [(&str, f32); 2] {
    if v < mid_at {
        let u = ((v - from) / (mid_at - from)).clamp(0.0, 1.0);
        [(names[0], 1.0 - u), (names[1], u)]
    } else {
        let u = ((v - mid_at) / (1.0 - mid_at)).clamp(0.0, 1.0);
        [(names[1], 1.0 - u), (names[2], u)]
    }
}

/// The macro targets for `m`, each with its strength.
pub fn macro_targets(m: &Macro) -> Vec<(String, f32)> {
    let ages = steps(m.age, 0.5, ["child", "young", "old"], 0.1875);
    let muscles = steps(m.muscle, 0.5, ["minmuscle", "averagemuscle", "maxmuscle"], 0.0);
    let weights = steps(m.weight, 0.5, ["minweight", "averageweight", "maxweight"], 0.0);
    let mut out = vec![];
    for (gender, g) in [("female", 1.0 - m.gender), ("male", m.gender)] {
        for (age, a) in ages {
            // The heritage mix: even, until it has sliders.
            for race in ["african", "asian", "caucasian"] {
                out.push((format!("{race}-{gender}-{age}"), g * a / 3.0));
            }
            for (muscle, mu) in muscles {
                for (weight, w) in weights {
                    out.push((format!("universal-{gender}-{age}-{muscle}-{weight}"), g * a * mu * w));
                }
            }
        }
    }
    out.retain(|t| t.1 > 1e-4);
    out
}

/// The settings as they can be used together, and the sliders held back for it. On an average
/// body every slider has its whole range; a narrow waist on a thin body, a large head on a
/// slight one or a small head on a heavy one add up to something that isn't a person.
pub fn limited(s: &Settings) -> (Settings, Vec<&'static str>) {
    let mut out = *s;
    let thin = (1.0 - 2.0 * s.weight).max(0.0);
    let bulk = s.weight + s.muscle - 1.0;
    if s.waist < 0.0 {
        out.waist *= 1.0 - thin * (0.75 + 0.25 * (1.0 - 2.0 * s.muscle).max(0.0));
    }
    out.head *= 1.0 - 0.5 * if s.head > 0.0 { (-bulk).max(0.0) } else { bulk.max(0.0) };
    let mut held = vec![];
    for (id, a, b) in [("waist", s.waist, out.waist), ("head", s.head, out.head)] {
        if (a - b).abs() > 0.1 {
            held.push(id);
        }
    }
    (out, held)
}

/// Every target the settings ask for, each with its strength.
pub fn targets(s: &Settings) -> Vec<(String, f32)> {
    let (s, _) = limited(s);
    let mut t = macro_targets(&Macro { gender: 0.0, age: age_scale(s.age), muscle: s.muscle, weight: s.weight });
    let mut pair = |name: &str, v: f32| {
        if v.abs() > 1e-4 {
            t.push((format!("{name}-{}", if v < 0.0 { "decr" } else { "incr" }), v.abs()));
        }
    };
    pair("measure-waist-circ", s.waist);
    for way in ["vert", "horiz", "depth"] {
        pair(&format!("head-scale-{way}"), s.head);
    }
    t
}

/// The mesh with `targets` applied, in its own units.
pub fn blend(body: &Body, targets: &[(String, f32)]) -> Vec<Vec3> {
    let mut pos = body.base.clone();
    for (name, w) in targets {
        let Some(rows) = body.targets.get(name) else {
            debug_assert!(false, "no target {name}");
            continue;
        };
        let k = w * TARGET_UNIT;
        for (i, d) in rows {
            pos[*i as usize] += Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32) * k;
        }
    }
    pos
}

/// A joint's place and turn in the rest pose: Y along the bone.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    pub at: Vec3,
    pub turn: Quat,
    /// Along the bone (a unit vector).
    pub dir: Vec3,
}

pub struct Human {
    body: &'static Body,
    /// Each position under the suit with its neighbours, to smooth it as cloth would lie.
    cloth: Vec<(usize, Vec<usize>)>,
    /// Each position where cloth lies flat, as shares of those around that patch.
    flat: Vec<(usize, Vec<(usize, f32)>)>,
    settings: Settings,
    /// Nodes: 0 the mesh, then each joint.
    pub model: Model,
    rest: Vec<Rest>,
}

/// A joint's node.
pub(crate) fn node_of(joint: usize) -> usize {
    joint + 1
}

impl Human {
    pub fn new(settings: Settings) -> Human {
        let body = Body::get();
        let plain = |name: &str, base: Vec4, roughness: f32| Material { name: name.into(), base, roughness, ..Default::default() };
        let skin_tex = TexRef { image: Some(0), tex_coord: 0, wrap: [33071; 2], nearest: false, mipmaps: true, transform: None, amount: 1.0 };
        let materials = vec![
            Material { base_tex: Some(skin_tex), ..plain("skin", Vec4::ONE, 0.62) },
            plain("eyes", Vec4::ONE, 0.25),
        ];
        debug_assert!(materials.iter().all(|m| m.alpha == Alpha::Opaque));
        let image = image::load_from_memory(SKIN).ok().map(|i| Texture::new(i.to_rgba8()));
        let n = body.verts.len();
        let by = |v: &u16| *v as usize;
        let colors = eye_colors(body);
        let prims = body
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                // Each part keeps its own run of the vertices.
                let run = &body.indices[p.start..p.start + p.len];
                let (lo, hi) = (run.iter().min().copied().unwrap_or(0), run.iter().max().map_or(0, |m| m + 1).min(n as u32));
                let verts = &body.verts[lo as usize..hi as usize];
                Prim {
                    positions: vec![Vec3::ZERO; verts.len()],
                    normals: Some(vec![Vec3::Y; verts.len()]),
                    uv0: Some(body.uv[lo as usize..hi as usize].to_vec()),
                    uv1: None,
                    colors: (p.name == "eyes").then(|| colors[lo as usize..hi as usize].to_vec()),
                    joints: Some(verts.iter().map(|v| body.bones[by(v)]).collect()),
                    weights: Some(verts.iter().map(|v| body.weights[by(v)]).collect()),
                    indices: run.iter().map(|i| i - lo).collect(),
                    material: Some(i),
                }
            })
            .collect();
        let node = |name: &str| Node { name: name.into(), children: vec![], translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE, matrix: None, mesh: None, skin: None, point: false };
        let mut nodes = vec![Node { mesh: Some(0), skin: Some(0), ..node("Body") }];
        nodes.extend(body.joints.iter().map(|j| node(&j.name)));
        let mut roots = vec![0];
        for (i, j) in body.joints.iter().enumerate() {
            match j.parent {
                Some(p) => nodes[node_of(p)].children.push(node_of(i)),
                None => roots.push(node_of(i)),
            }
        }
        let joints = (0..body.joints.len()).map(node_of).collect();
        let skins = vec![Skin { joints, inverse_bind: vec![Mat4::IDENTITY; body.joints.len()] }];
        let model = Model { nodes, roots, meshes: vec![Mesh { prims }], skins, materials, images: vec![image], animations: vec![], facts: Facts::default() };
        let mut h = Human { body, cloth: neighbours(body, &body.suit), flat: filled(&neighbours(body, &body.flat)), settings, model, rest: vec![] };
        h.reshape();
        h
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Take new settings; the mesh and joints follow. Whether anything changed.
    pub fn set(&mut self, settings: Settings) -> bool {
        if settings == self.settings {
            return false;
        }
        self.settings = settings;
        self.reshape();
        true
    }

    pub fn triangles(&self) -> usize {
        self.body.indices.len() / 3
    }

    pub fn joint(&self, name: &str) -> Option<usize> {
        self.body.joint(name)
    }

    pub fn joint_names(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.body.joints.iter().map(|j| j.name.as_str())
    }

    pub fn parent(&self, joint: usize) -> Option<usize> {
        self.body.joints[joint].parent
    }

    pub fn rest(&self) -> &[Rest] {
        &self.rest
    }

    fn reshape(&mut self) {
        let body = self.body;
        let mut pos = blend(body, &targets(&self.settings));
        let skin = &body.parts[0];
        let floor = body.indices[skin.start..skin.start + skin.len].iter().map(|&i| pos[body.verts[i as usize] as usize].y).fold(f32::MAX, f32::min);
        for p in &mut pos {
            *p = Vec3::new(p.x, p.y - floor, p.z) * SCALE;
        }
        // Over the suit, what cloth would bridge is smoothed away: in then out, so it keeps
        // its size.
        for (v, shares) in &self.flat {
            pos[*v] = shares.iter().map(|&(i, w)| pos[i] * w).sum();
        }
        let mut smooth = |of: &[(usize, Vec<usize>)], k: f32| {
            let moved: Vec<Vec3> = of.iter().map(|(v, near)| pos[*v] + (near.iter().map(|&i| pos[i]).sum::<Vec3>() / near.len() as f32 - pos[*v]) * k).collect();
            for ((v, _), p) in of.iter().zip(moved) {
                pos[*v] = p;
            }
        };
        [0.6, -0.62].repeat(6).into_iter().for_each(|k| smooth(&self.cloth, k));
        // Normals by position, so texture seams don't show.
        let prims = &mut self.model.meshes[0].prims;
        for (prim, part) in prims.iter_mut().zip(&body.parts) {
            let run = &body.indices[part.start..part.start + part.len];
            let lo = run.iter().min().copied().unwrap_or(0) as usize;
            let mut nrm = vec![Vec3::ZERO; pos.len()];
            for t in run.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| body.verts[i as usize] as usize);
                let x = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
                nrm[a] += x;
                nrm[b] += x;
                nrm[c] += x;
            }
            let normals = prim.normals.as_mut().unwrap();
            for (i, p) in prim.positions.iter_mut().enumerate() {
                let v = body.verts[lo + i] as usize;
                *p = pos[v];
                normals[i] = nrm[v].normalize_or(Vec3::Y);
            }
        }
        // Joints.
        let middle = |of: &[usize]| of.iter().map(|&i| pos[i]).sum::<Vec3>() / of.len().max(1) as f32;
        self.rest = body
            .joints
            .iter()
            .map(|j| {
                let (at, tail) = (middle(&j.head), middle(&j.tail));
                let dir = (tail - at).normalize_or(Vec3::Y);
                // The bone's Z as far forward as it can be (feet point forward: theirs is up).
                let toward = if j.name.contains("Foot") || j.name.contains("Toe") { Vec3::Y } else { Vec3::Z };
                let x = dir.cross(toward).normalize();
                Rest { at, turn: Quat::from_mat3(&Mat3::from_cols(x, dir, x.cross(dir))).normalize(), dir }
            })
            .collect();
        for (i, r) in self.rest.iter().enumerate() {
            let (at, turn) = match body.joints[i].parent.map(|p| self.rest[p]) {
                Some(p) => (p.turn.inverse() * (r.at - p.at), p.turn.inverse() * r.turn),
                None => (r.at, r.turn),
            };
            let nd = &mut self.model.nodes[node_of(i)];
            (nd.translation, nd.rotation) = (at, turn);
            self.model.skins[0].inverse_bind[i] = Mat4::from_rotation_translation(r.turn, r.at).inverse();
        }
    }

    /// Standing at rest, or `time` seconds into one of `clips`.
    pub fn pose(&self, clip: Option<(&Clips, usize, f32)>) -> Scene {
        let set: Vec<Option<Trs>> = clip.map(|(c, i, t)| c.pose(self, i, t)).unwrap_or_default();
        pose_with(&self.model, None, &set)
    }
}

/// `of` the skin's positions, each with those next to it.
fn neighbours(body: &Body, of: &[usize]) -> Vec<(usize, Vec<usize>)> {
    let mut near = vec![vec![]; body.base.len()];
    let skin = &body.parts[0];
    for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
        let t = t.map(|i| body.verts[i as usize] as usize);
        for i in 0..3 {
            near[t[i]].extend([t[(i + 1) % 3], t[(i + 2) % 3]]);
        }
    }
    let with = |v: &usize| {
        let mut n = near[*v].clone();
        n.sort();
        n.dedup();
        (*v, n)
    };
    of.iter().map(with).filter(|n| !n.1.is_empty()).collect()
}

/// Each position in a patch as shares of the positions round it, stretched across like cloth
/// (worked out once: the patch's own shape is never used).
fn filled(patch: &[(usize, Vec<usize>)]) -> Vec<(usize, Vec<(usize, f32)>)> {
    let at: HashMap<usize, usize> = patch.iter().enumerate().map(|(i, p)| (p.0, i)).collect();
    let mut rim: Vec<usize> = patch.iter().flat_map(|p| &p.1).copied().filter(|v| !at.contains_key(v)).collect();
    rim.sort();
    rim.dedup();
    let mut shares = vec![vec![1.0 / rim.len().max(1) as f32; rim.len()]; patch.len()];
    for _ in 0..600 {
        for (i, (_, near)) in patch.iter().enumerate() {
            let mut sum = vec![0.0; rim.len()];
            for n in near {
                match at.get(n) {
                    Some(&j) => sum.iter_mut().zip(&shares[j]).for_each(|(s, x)| *s += x),
                    None => sum[rim.binary_search(n).expect("on the rim")] += 1.0,
                }
            }
            sum.iter_mut().for_each(|s| *s /= near.len() as f32);
            shares[i] = sum;
        }
    }
    patch.iter().zip(shares).map(|(p, s)| (p.0, rim.iter().copied().zip(s).filter(|x| x.1 > 1e-5).collect())).collect()
}

/// The eyes' colours, by drawn vertex: white, with an iris and a pupil at the front.
fn eye_colors(body: &Body) -> Vec<Vec4> {
    let mut out = vec![Vec4::ONE; body.verts.len()];
    let Some(part) = body.parts.iter().find(|p| p.name == "eyes") else { return out };
    for side in [-1.0f32, 1.0] {
        let mine: Vec<usize> = body.indices[part.start..part.start + part.len].iter().map(|&i| i as usize).filter(|&i| body.base[body.verts[i] as usize].x * side > 0.0).collect();
        let at = |i: usize| body.base[body.verts[i] as usize];
        let (lo, hi) = mine.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), &i| (a.min(at(i)), b.max(at(i))));
        let mid = (lo + hi) * 0.5;
        for i in mine {
            let d = (at(i) - mid).normalize_or(Vec3::Z);
            let off = d.angle_between(Vec3::Z).to_degrees();
            out[i] = if off < 14.0 {
                Vec4::new(0.01, 0.01, 0.01, 1.0)
            } else if off < 34.0 {
                Vec4::new(0.09, 0.045, 0.02, 1.0)
            } else {
                Vec4::new(0.8, 0.78, 0.76, 1.0)
            };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::SLIDERS;

    #[test]
    fn strengths_add_up_and_every_target_is_there() {
        let body = Body::get();
        for age in [18.0, 25.0, 47.0, 90.0] {
            for m in [0.0, 0.3, 0.5, 1.0] {
                let t = macro_targets(&Macro { gender: 0.25, age: age_scale(age), muscle: m, weight: 1.0 - m });
                let sum = |p: &str| t.iter().filter(|x| x.0.starts_with(p) == (p == "universal")).map(|x| x.1).sum::<f32>();
                assert!((sum("universal") - 1.0).abs() < 2e-3);
                assert!(t.iter().all(|x| body.targets.contains_key(&x.0)), "{t:?}");
            }
        }
        assert!((age_scale(10.0) - 0.1875).abs() < 1e-6 && (age_scale(25.0) - 0.5).abs() < 1e-6 && (age_scale(90.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn at_every_extreme_it_stands_on_the_floor_whole_and_human_sized() {
        for n in 0..32u32 {
            let mut s = Settings::default();
            for (i, sl) in SLIDERS.iter().enumerate() {
                s.set(sl.id, if n >> i & 1 == 1 { sl.max } else { sl.min });
            }
            let scene = Human::new(s).pose(None);
            assert!(scene.pos.iter().all(|p| p.is_finite()));
            assert!(scene.min.y.abs() < 0.01 && (1.3..2.2).contains(&scene.max.y), "{s:?}: {} to {}", scene.min.y, scene.max.y);
        }
    }

    #[test]
    fn the_rest_pose_is_the_blended_mesh_and_joints_follow_the_shape() {
        let mut h = Human::new(Settings::default());
        let scene = h.pose(None);
        for (a, b) in scene.pos.iter().zip(h.model.meshes[0].prims.iter().flat_map(|p| &p.positions)) {
            assert!((*a - *b).length() < 1e-4);
        }
        assert_eq!(h.rest().len(), 52);
        let head = h.joint("mixamorig:Head").unwrap();
        let before = h.rest()[head].at;
        assert!(h.set(Settings { age: 90.0, ..Settings::default() }) && !h.set(*h.settings()));
        assert!((h.rest()[head].at - before).length() > 0.01);
        // Its left is +X.
        assert!(h.rest()[h.joint("mixamorig:LeftArm").unwrap()].at.x > 0.1);
    }

    #[test]
    fn sliders_hold_each_other_back_only_away_from_the_average() {
        let d = Settings::default();
        for (waist, head) in [(-1.0, 1.0), (1.0, -1.0)] {
            let s = Settings { waist, head, ..d };
            assert_eq!(limited(&s), (s, vec![]));
        }
        let (s, held) = limited(&Settings { weight: 0.0, muscle: 0.0, waist: -1.0, head: 1.0, ..d });
        assert_eq!(held, ["waist", "head"]);
        assert!(s.waist.abs() < 1e-6 && (s.head - 0.5).abs() < 1e-6);
        assert_eq!(limited(&Settings { weight: 1.0, muscle: 1.0, waist: 1.0, head: -1.0, ..d }).1, ["head"]);
    }

    #[test]
    fn a_slider_moves_what_it_names() {
        let width = |s: Settings, lo: f32, hi: f32| {
            let sc = Human::new(s).pose(None);
            let ys = |p: &&Vec3| (lo..hi).contains(&(p.y / sc.max.y)) && p.x.abs() < 0.25;
            sc.pos.iter().filter(ys).map(|p| p.x).fold(0.0, f32::max)
        };
        let d = Settings::default();
        assert!(width(Settings { waist: -1.0, ..d }, 0.60, 0.64) < width(Settings { waist: 1.0, ..d }, 0.60, 0.64));
        assert!(width(Settings { head: -1.0, ..d }, 0.92, 1.0) < width(Settings { head: 1.0, ..d }, 0.92, 1.0));
    }
}
