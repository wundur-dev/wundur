//! A figure ready to pose: the model with its props grafted on, its limbs, and the pieces a
//! person can pick.
//!
//! Limbs are found from the hierarchy, whatever the nodes are called: a node off the body's
//! middle with one child, whose child has at most one more (a hand or a foot) and nothing
//! below that, is a two-bone limb (`arm-l > forearm-l`, `upper_arm_L > forearm_L > hand_L`,
//! `thigh_R > shin_R > foot_R`). High up it's an arm, low down a leg. The figure faces +Z, so
//! its right side is -X.

use std::path::Path;

use wundur_render::glam::{Mat4, Quat, Vec3};
use wundur_render::gltf::Model;
use wundur_render::pose::{Trs, pose_with};

use crate::doc::{Hand, Hold, Place, PoseDoc, Stance, r3, r4};
use crate::solve::{Pointing, arc, best_guess, fit_two, reach};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LimbKind {
    Arm,
    Leg,
}

#[derive(Clone, Debug)]
pub struct Limb {
    /// The upper bone's node name: how the file names the limb.
    pub id: String,
    pub kind: LimbKind,
    /// On the figure's right (-X).
    pub right: bool,
    pub upper: usize,
    pub lower: usize,
    /// The lower bone's pivot in the upper bone's frame (rest).
    pub a: Vec3,
    /// The hand (or foot) in the lower bone's frame: where it grips.
    pub b: Vec3,
    /// The hand's box in the lower bone's frame.
    pub hand_box: (Vec3, Vec3),
    /// The upper bone's box in its own frame.
    pub upper_box: (Vec3, Vec3),
}

impl Limb {
    pub fn reach(&self) -> f32 {
        self.a.length() + self.b.length()
    }

    /// "Right hand", "Left foot".
    pub fn hand_label(&self) -> String {
        format!("{} {}", if self.right { "Right" } else { "Left" }, if self.kind == LimbKind::Arm { "hand" } else { "foot" })
    }

    pub fn elbow_label(&self) -> String {
        format!("{} {}", if self.right { "Right" } else { "Left" }, if self.kind == LimbKind::Arm { "elbow" } else { "knee" })
    }
}

#[derive(Clone, Debug)]
pub struct PropRig {
    pub name: String,
    pub node: usize,
    /// Its named points (grip, support, muzzle...) in its own frame.
    pub points: Vec<(String, Vec3)>,
    pub bounds: (Vec3, Vec3),
    /// Along its length (toward the muzzle when it has one).
    pub axis: Vec3,
    /// The side its hold points are on (a rifle's magazine side).
    pub side: Vec3,
    pub scale: Vec3,
}

impl PropRig {
    pub fn point(&self, name: &str) -> Option<Vec3> {
        self.points.iter().find(|p| p.0 == name).map(|p| p.1)
    }

    /// The back end, on its middle line (a rifle's butt).
    pub fn butt(&self) -> Vec3 {
        let c = (self.bounds.0 + self.bounds.1) * 0.5;
        let lo = corners(self.bounds).iter().map(|p| p.dot(self.axis)).fold(f32::MAX, f32::min);
        c + self.axis * (lo - c.dot(self.axis))
    }

    pub fn label(&self) -> String {
        let mut c = self.name.replace(['-', '_'], " ");
        if let Some(f) = c.get(0..1) {
            c.replace_range(0..1, &f.to_uppercase());
        }
        c
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PieceKind {
    Prop(usize),
    Hand(usize),
    Elbow(usize),
    /// A node turned with a ring (the head).
    Joint(usize),
}

/// Something a person can pick: a box on a node (in the node's own frame).
#[derive(Clone, Debug)]
pub struct Piece {
    pub kind: PieceKind,
    pub node: usize,
    pub min: Vec3,
    pub max: Vec3,
    pub label: String,
}

/// What a limb is doing in a pose.
#[derive(Clone, Copy, Debug)]
pub struct LimbState {
    /// Where the hand was asked to go (none when relaxed).
    pub target: Option<Vec3>,
    pub hand: Vec3,
    pub elbow: Vec3,
    pub shoulder: Vec3,
    /// The hand gets there (false: out of reach, the arm straight toward it).
    pub reached: bool,
}

/// A stance worked out: each node's place, ready to draw.
pub struct Posed {
    pub set: Vec<Option<Trs>>,
    pub world: Vec<Mat4>,
    pub limbs: Vec<LimbState>,
}

pub struct Figure {
    pub model: Model,
    pub root: usize,
    pub parents: Vec<Option<usize>>,
    pub limbs: Vec<Limb>,
    pub props: Vec<PropRig>,
    pub head: Option<usize>,
    /// The figure without its props, at rest.
    pub min: Vec3,
    pub max: Vec3,
    /// The body's front and back (its root piece's box), z.
    pub front: f32,
    pub back: f32,
}

fn corners((lo, hi): (Vec3, Vec3)) -> [Vec3; 8] {
    std::array::from_fn(|i| Vec3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z }))
}

fn bounds_of(pts: impl Iterator<Item = Vec3>) -> Option<(Vec3, Vec3)> {
    let mut b: Option<(Vec3, Vec3)> = None;
    for p in pts {
        b = Some(match b {
            Some((lo, hi)) => (lo.min(p), hi.max(p)),
            None => (p, p),
        });
    }
    b
}

/// A node's own mesh's vertices, in its frame.
fn verts(m: &Model, node: usize) -> Vec<Vec3> {
    m.nodes[node].mesh.and_then(|i| m.meshes.get(i)).map(|mesh| mesh.prims.iter().flat_map(|p| p.positions.iter().copied()).collect()).unwrap_or_default()
}

fn children(m: &Model, node: usize) -> Vec<usize> {
    m.nodes[node].children.iter().copied().filter(|&c| c < m.nodes.len() && !m.nodes[c].point).collect()
}

fn rest(m: &Model, i: usize) -> Trs {
    let n = &m.nodes[i];
    match n.matrix {
        Some(mat) => {
            let (s, r, t) = mat.to_scale_rotation_translation();
            (t, r, s)
        }
        None => (n.translation, n.rotation, n.scale),
    }
}

/// The prop's node in its own model: the one its points hang on, else the first with a mesh.
fn prop_node(m: &Model, name: Option<&str>) -> Option<usize> {
    if let Some(n) = name {
        return m.node(n);
    }
    let parents = m.parents();
    let on = m.nodes.iter().enumerate().filter(|(_, n)| n.point).find_map(|(i, _)| parents[i]);
    on.or_else(|| m.nodes.iter().position(|n| n.mesh.is_some()))
}

impl Figure {
    /// The figure a pose file describes, its models read from beside it (`dir`).
    pub fn load(doc: &PoseDoc, dir: &Path) -> Result<Figure, String> {
        let model = wundur_render::gltf::load(&dir.join(&doc.model))?;
        let mut props = Vec::new();
        for p in &doc.props {
            let pm = wundur_render::gltf::load(&dir.join(&p.model))?;
            props.push((p.name.clone(), pm, p.node.clone()));
        }
        Figure::build(model, props.iter().map(|(n, m, node)| (n.as_str(), m, node.as_deref())))
    }

    /// From models in memory: the figure and its props (name, model, its node if not the usual).
    pub fn build<'a>(mut model: Model, props: impl Iterator<Item = (&'a str, &'a Model, Option<&'a str>)>) -> Result<Figure, String> {
        let root = *model.roots.first().ok_or("the model has no nodes")?;
        let rest_scene = pose_with(&model, None, &[]);
        let (min, max) = (rest_scene.min, rest_scene.max);
        let height = (max.y - min.y).max(1e-3);
        let centre_x = (min.x + max.x) * 0.5;
        let world = rest_scene.world.clone();

        // Limbs.
        let mut limbs = Vec::new();
        #[allow(clippy::needless_range_loop)]
        for upper in 0..model.nodes.len() {
            if upper == root || model.nodes[upper].point {
                continue;
            }
            let kids = children(&model, upper);
            if kids.len() != 1 {
                continue;
            }
            let lower = kids[0];
            let below = children(&model, lower);
            if below.len() > 1 || below.iter().any(|&c| !children(&model, c).is_empty()) {
                continue;
            }
            let at = world[upper].w_axis.truncate();
            if (at.x - centre_x).abs() < height * 0.04 {
                continue;
            }
            let (_, q_l0, _) = rest(&model, lower);
            let a = rest(&model, lower).0;
            if a.length() < 1e-5 {
                continue;
            }
            // The hand: the end node when there is one, else the far end of the lower bone's
            // mesh, carrying on the line of the upper bone.
            let dir = (q_l0.inverse() * a).normalize();
            let vs = verts(&model, lower);
            let (b, hand_box) = match below.first() {
                Some(&end) => {
                    let b = rest(&model, end).0;
                    let r = Vec3::splat(b.length().max(a.length()) * 0.18);
                    (b, (b - r, b + r))
                }
                None if !vs.is_empty() => {
                    let far = vs.iter().map(|v| v.dot(dir)).fold(f32::MIN, f32::max);
                    let tip: Vec<Vec3> = vs.iter().copied().filter(|v| v.dot(dir) > far * 0.8).collect();
                    let c = tip.iter().copied().sum::<Vec3>() / tip.len().max(1) as f32;
                    let hb = bounds_of(tip.iter().copied()).unwrap_or((c, c));
                    let pad = Vec3::splat(a.length() * 0.06);
                    (c, (hb.0 - pad, hb.1 + pad))
                }
                None => {
                    let b = dir * a.length() * 0.9;
                    let r = Vec3::splat(a.length() * 0.15);
                    (b, (b - r, b + r))
                }
            };
            if b.length() < 1e-5 {
                continue;
            }
            let ub = bounds_of(verts(&model, upper).into_iter()).unwrap_or_else(|| {
                let r = Vec3::splat(a.length() * 0.15);
                (a.min(Vec3::ZERO) - r, a.max(Vec3::ZERO) + r)
            });
            let kind = if at.y > min.y + height * 0.55 { LimbKind::Arm } else { LimbKind::Leg };
            limbs.push(Limb { id: model.nodes[upper].name.clone(), kind, right: at.x < centre_x, upper, lower, a, b, hand_box, upper_box: ub });
        }
        let head = model.nodes.iter().position(|n| n.name.to_lowercase().contains("head") && !n.point);
        let body = bounds_of(verts(&model, root).into_iter().map(|v| world[root].transform_point3(v))).unwrap_or((min, max));

        // Props, grafted on the root.
        let mut rigs = Vec::new();
        for (name, pm, node) in props {
            let n = prop_node(pm, node).ok_or(format!("the prop {name} has no pieces"))?;
            let pw = pose_with(pm, None, &[]).world;
            let inv = pw[n].inverse();
            // Everything under it, in its frame.
            let mut points = Vec::new();
            let mut pts = Vec::new();
            let mut stack = vec![n];
            while let Some(i) = stack.pop() {
                let rel = inv * pw[i];
                if pm.nodes[i].point {
                    points.push((pm.nodes[i].name.clone(), rel.w_axis.truncate()));
                }
                pts.extend(verts(pm, i).into_iter().map(|v| rel.transform_point3(v)));
                stack.extend(pm.nodes[i].children.iter().copied().filter(|&c| c < pm.nodes.len()));
            }
            let bounds = bounds_of(pts.into_iter()).unwrap_or((Vec3::splat(-0.05), Vec3::splat(0.05)));
            let size = bounds.1 - bounds.0;
            let mut axis = if size.x >= size.y && size.x >= size.z {
                Vec3::X
            } else if size.y >= size.z {
                Vec3::Y
            } else {
                Vec3::Z
            };
            let c = (bounds.0 + bounds.1) * 0.5;
            let toward_front = points.iter().find(|p| p.0 == "muzzle").map(|p| p.1).or_else(|| {
                let g = points.iter().find(|p| p.0 == "grip")?.1;
                let s = points.iter().find(|p| p.0 == "support")?.1;
                Some(c + (s - g))
            });
            if let Some(f) = toward_front
                && (f - c).dot(axis) < 0.0
            {
                axis = -axis;
            }
            let holds_mid = {
                let hs: Vec<Vec3> = points.iter().filter(|p| p.0 == "grip" || p.0 == "support").map(|p| p.1).collect();
                if hs.is_empty() { c } else { hs.iter().copied().sum::<Vec3>() / hs.len() as f32 }
            };
            let mut side = holds_mid - c;
            side -= axis * side.dot(axis);
            if side.length_squared() < 1e-8 {
                side = axis.any_orthonormal_vector();
            }
            let scale = rest(pm, n).2;
            // A root of its own: a stance places it in the model's frame, so it mustn't
            // inherit the figure's root (a voxel figure's root sits at the hips).
            let at = model.graft(pm, n, None);
            rigs.push(PropRig { name: name.to_string(), node: at, points, bounds, axis, side: side.normalize(), scale });
        }
        let parents = model.parents();
        Ok(Figure { model, root, parents, limbs, props: rigs, head, min, max, front: body.1.z, back: body.0.z })
    }

    pub fn height(&self) -> f32 {
        (self.max.y - self.min.y).max(1e-3)
    }

    /// About a voxel of a 46-voxel figure: the step guesses search in.
    pub fn unit(&self) -> f32 {
        self.height() / 46.0
    }

    pub fn centre(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn limb(&self, id: &str) -> Option<usize> {
        self.limbs.iter().position(|l| l.id == id)
    }

    pub fn prop(&self, name: &str) -> Option<usize> {
        self.props.iter().position(|p| p.name == name)
    }

    pub fn arms(&self) -> impl Iterator<Item = (usize, &Limb)> {
        self.limbs.iter().enumerate().filter(|(_, l)| l.kind == LimbKind::Arm)
    }

    /// The hand that takes a prop's grip: the right one (else any arm).
    pub fn main_arm(&self) -> Option<usize> {
        self.arms().find(|(_, l)| l.right).or_else(|| self.arms().next()).map(|(i, _)| i)
    }

    pub fn off_arm(&self) -> Option<usize> {
        let main = self.main_arm()?;
        self.arms().find(|(i, _)| *i != main).map(|(i, _)| i)
    }

    /// Every node's place in the world for `set` (unset nodes at rest).
    pub fn world(&self, set: &[Option<Trs>]) -> Vec<Mat4> {
        let n = self.model.nodes.len();
        let mut world = vec![Mat4::IDENTITY; n];
        let mut stack: Vec<(usize, Mat4)> = self.model.roots.iter().map(|&r| (r, Mat4::IDENTITY)).collect();
        let mut seen = vec![false; n];
        while let Some((i, parent)) = stack.pop() {
            if i >= n || seen[i] {
                continue;
            }
            seen[i] = true;
            let (t, r, s) = set.get(i).copied().flatten().unwrap_or_else(|| rest(&self.model, i));
            world[i] = parent * Mat4::from_scale_rotation_translation(s, r, t);
            for &c in &self.model.nodes[i].children {
                stack.push((c, world[i]));
            }
        }
        world
    }

    /// The prop's place in `stance`, or where it rests (at the origin, unturned).
    pub fn place(&self, stance: &Stance, prop: usize) -> Place {
        stance.props.get(&self.props[prop].name).cloned().unwrap_or(Place { at: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0] })
    }

    /// Where a hand is asked to go in `stance` (world), if it holds or is placed.
    pub fn target(&self, doc: &PoseDoc, stance: &Stance, limb: usize, world: &[Mat4]) -> Option<Vec3> {
        let l = &self.limbs[limb];
        match stance.hands.get(&l.id)? {
            Hand::Placed { at } => Some(Vec3::from(*at)),
            Hand::Prop => {
                let hold = doc.holds.get(&l.id)?;
                let p = self.prop(&hold.prop)?;
                Some(world[self.props[p].node].transform_point3(Vec3::from(hold.at)))
            }
        }
    }

    /// The direction an elbow bends by itself: back and a little in (knees: forward).
    pub fn default_pole(&self, limb: usize) -> Vec3 {
        let l = &self.limbs[limb];
        match l.kind {
            LimbKind::Arm => Vec3::new(if l.right { 0.2 } else { -0.2 }, -0.3, -1.0),
            LimbKind::Leg => Vec3::new(0.0, 0.0, 1.0),
        }
    }

    /// `stance` worked out: joints turned, props placed, holding arms reaching for their holds.
    pub fn pose(&self, doc: &PoseDoc, stance: &Stance) -> Posed {
        let n = self.model.nodes.len();
        let mut set: Vec<Option<Trs>> = vec![None; n];
        for (name, q) in &stance.joints {
            if let Some(i) = self.model.node(name) {
                let (t, _, s) = rest(&self.model, i);
                set[i] = Some((t, Quat::from_array(*q).normalize(), s));
            }
        }
        for (pi, p) in self.props.iter().enumerate() {
            let pl = self.place(stance, pi);
            set[p.node] = Some((Vec3::from(pl.at), Quat::from_array(pl.turn).normalize(), p.scale));
        }
        let mut world = self.world(&set);
        let mut states = Vec::with_capacity(self.limbs.len());
        for (li, l) in self.limbs.iter().enumerate() {
            let target = self.target(doc, stance, li, &world);
            let shoulder = world[l.upper].w_axis.truncate();
            if let Some(t) = target {
                let pole = stance.elbows.get(&l.id).map(|p| Vec3::from(*p) - shoulder).unwrap_or_else(|| self.default_pole(li));
                let (elbow, hand) = reach(shoulder, l.a.length(), l.b.length(), t, pole);
                let parent = self.parents[l.upper].map(|p| world[p]).unwrap_or(Mat4::IDENTITY);
                let (_, wp, _) = parent.to_scale_rotation_translation();
                let (tu, qu0, su) = set[l.upper].unwrap_or_else(|| rest(&self.model, l.upper));
                let wu0 = wp * qu0;
                let wu = arc(wu0 * l.a, elbow - shoulder) * wu0;
                let qu = (wp.inverse() * wu).normalize();
                let (tl, ql0, sl) = set[l.lower].unwrap_or_else(|| rest(&self.model, l.lower));
                let wl0 = wu * ql0;
                let wl = arc(wl0 * l.b, hand - elbow) * wl0;
                let ql = (wu.inverse() * wl).normalize();
                set[l.upper] = Some((tu, qu, su));
                set[l.lower] = Some((tl, ql, sl));
                world = self.world(&set);
            }
            let hand = world[l.lower].transform_point3(l.b);
            let elbow = world[l.lower].w_axis.truncate();
            let reached = target.is_none_or(|t| t.distance(shoulder) <= l.reach() + 1e-4);
            states.push(LimbState { target, hand, elbow, shoulder, reached });
        }
        Posed { set, world, limbs: states }
    }

    /// The pieces a person can pick in a stance: props, each arm's hand and elbow, the head.
    pub fn pieces(&self) -> Vec<Piece> {
        let mut out = Vec::new();
        for (i, p) in self.props.iter().enumerate() {
            out.push(Piece { kind: PieceKind::Prop(i), node: p.node, min: p.bounds.0, max: p.bounds.1, label: p.label() });
        }
        for (i, l) in self.arms() {
            out.push(Piece { kind: PieceKind::Hand(i), node: l.lower, min: l.hand_box.0, max: l.hand_box.1, label: l.hand_label() });
            out.push(Piece { kind: PieceKind::Elbow(i), node: l.upper, min: l.upper_box.0, max: l.upper_box.1, label: l.elbow_label() });
        }
        if let Some(h) = self.head
            && let Some((lo, hi)) = bounds_of(verts(&self.model, h).into_iter())
        {
            out.push(Piece { kind: PieceKind::Joint(h), node: h, min: lo, max: hi, label: "Head".into() });
        }
        out
    }

    /// Holds for a prop new to `doc`: the main hand on its grip, the other on its support
    /// (points by those names, else near its ends).
    pub fn default_holds(&self, doc: &mut PoseDoc, prop: usize) {
        let p = &self.props[prop];
        let c = (p.bounds.0 + p.bounds.1) * 0.5;
        let half = (p.bounds.1 - p.bounds.0).dot(p.axis.abs()) * 0.5;
        let grip = p.point("grip").unwrap_or(c - p.axis * half * 0.3);
        let support = p.point("support").unwrap_or(c + p.axis * half * 0.4);
        for (arm, at) in [(self.main_arm(), grip), (self.off_arm(), support)] {
            if let Some(a) = arm {
                doc.holds.insert(self.limbs[a].id.clone(), Hold { prop: p.name.clone(), at: r3(at.to_array()) });
            }
        }
    }

    /// Fit the prop to the hands: it moves so the two holding hands' holds land where those
    /// hands are now, its hold side down; then both hands take hold. `None` without two arms
    /// holding it in `doc`.
    pub fn fit_to_hands(&self, doc: &PoseDoc, stance: &Stance, prop: usize) -> Option<Stance> {
        let p = &self.props[prop];
        let (main, off) = (self.main_arm()?, self.off_arm()?);
        let posed = self.pose(doc, stance);
        let hold = |a: usize| doc.holds.get(&self.limbs[a].id).filter(|h| h.prop == p.name).map(|h| Vec3::from(h.at));
        let (ha, hb) = (hold(main)?, hold(off)?);
        let (ta, tb) = (posed.limbs[main].hand, posed.limbs[off].hand);
        let (at, q) = fit_two(ha, hb, ta, tb, p.side, Vec3::NEG_Y);
        let mut s = stance.clone();
        s.props.insert(p.name.clone(), Place { at: r3(at.to_array()), turn: r4(q.to_array()) });
        for a in [main, off] {
            s.hands.insert(self.limbs[a].id.clone(), Hand::Prop);
        }
        Some(s)
    }

    /// A best guess for a preset stance (`slung`, `ready`, `aiming`): where the prop goes by
    /// simple rules on this figure, slid to where the hands reach, and which hands hold it.
    pub fn guess(&self, doc: &PoseDoc, stance: &Stance, prop: usize, rule: &str) -> Option<Stance> {
        let p = &self.props[prop];
        let (main, off) = (self.main_arm()?, self.off_arm());
        let shoulder = self.pose(doc, &Stance::default()).limbs[main].shoulder;
        let c = self.centre();
        let h = self.height();
        let across = if self.limbs[main].right { 1.0 } else { -1.0 };
        let holds: Vec<(Vec3, Vec3, f32)> = [Some(main), off]
            .into_iter()
            .flatten()
            .filter_map(|a| {
                let hd = doc.holds.get(&self.limbs[a].id).filter(|hd| hd.prop == p.name)?;
                let sh = self.pose(doc, &Stance::default()).limbs[a].shoulder;
                Some((Vec3::from(hd.at), sh, self.limbs[a].reach() * 0.97))
            })
            .collect();
        let mut s = stance.clone();
        let (at, q, hands) = match rule {
            "aiming" => {
                let anchor_at = Vec3::new(shoulder.x + (c.x - shoulder.x) * 0.6, shoulder.y + h * 0.02, self.front);
                let (at, q) = best_guess(Pointing { axis: p.axis, side: p.side, dir: Vec3::Z, toward: Vec3::NEG_Y }, p.butt(), anchor_at, &holds, self.unit());
                (at, q, true)
            }
            "ready" => {
                let hip = self.limbs.iter().find(|l| l.kind == LimbKind::Leg && l.right == self.limbs[main].right).map(|l| self.pose(doc, &Stance::default()).world[l.upper].w_axis.truncate()).unwrap_or(Vec3::new(shoulder.x * 0.5, c.y, c.z));
                let anchor = holds.first().map(|hd| hd.0).unwrap_or(Vec3::ZERO);
                let anchor_at = Vec3::new(hip.x, hip.y + h * 0.08, self.front + h * 0.03);
                let dir = Vec3::new(0.79 * across, -0.24, 0.49);
                let (at, q) = best_guess(Pointing { axis: p.axis, side: p.side, dir, toward: Vec3::new(0.0, -1.0, 0.3) }, anchor, anchor_at, &holds, self.unit());
                (at, q, true)
            }
            "slung" => {
                let q = crate::solve::aim(p.axis, p.side, Vec3::new(-0.34 * across, 0.94, 0.0), Vec3::NEG_Z);
                let centre = (p.bounds.0 + p.bounds.1) * 0.5;
                let spot = Vec3::new(c.x, shoulder.y - h * 0.08, self.back - h * 0.03);
                (spot - q * centre, q, false)
            }
            _ => return None,
        };
        s.props.insert(p.name.clone(), Place { at: r3(at.to_array()), turn: r4(q.to_array()) });
        for a in [Some(main), off].into_iter().flatten() {
            let id = self.limbs[a].id.clone();
            s.elbows.remove(&id);
            if hands && doc.holds.get(&id).is_some_and(|hd| hd.prop == p.name) {
                s.hands.insert(id, Hand::Prop);
            } else if !hands {
                s.hands.remove(&id);
            }
        }
        Some(s)
    }

    /// The preset stances for a figure holding `prop`: Slung, Ready, Aiming, each a best guess.
    pub fn presets(&self, doc: &PoseDoc, prop: usize) -> Vec<Stance> {
        [("slung", "Slung"), ("ready", "Ready"), ("aiming", "Aiming")]
            .iter()
            .filter_map(|(name, label)| {
                let base = Stance { name: name.to_string(), label: label.to_string(), ..Default::default() };
                self.guess(doc, &base, prop, name)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny jointed figure written as a GLB: body, head, two arms with forearms, two legs
    /// with shins, each a box; and a rifle with grip, support and muzzle points.
    fn glb(nodes: serde_json::Value, boxes: &[(usize, [f32; 3], [f32; 3])]) -> Model {
        let mut bin: Vec<u8> = Vec::new();
        let mut accessors = Vec::new();
        let mut views = Vec::new();
        let mut meshes = Vec::new();
        let mut nodes = nodes;
        for (node, lo, hi) in boxes {
            let pts: Vec<[f32; 3]> = (0..8).map(|i| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]).collect();
            let off = bin.len();
            for p in &pts {
                for v in p {
                    bin.extend_from_slice(&v.to_le_bytes());
                }
            }
            views.push(serde_json::json!({ "buffer": 0, "byteOffset": off, "byteLength": 96 }));
            accessors.push(serde_json::json!({ "bufferView": views.len() - 1, "componentType": 5126, "count": 8, "type": "VEC3", "min": lo, "max": hi }));
            let pos = accessors.len() - 1;
            let idx: [u16; 36] = [0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5];
            let off = bin.len();
            for i in idx {
                bin.extend_from_slice(&i.to_le_bytes());
            }
            while !bin.len().is_multiple_of(4) {
                bin.push(0);
            }
            views.push(serde_json::json!({ "buffer": 0, "byteOffset": off, "byteLength": 72 }));
            accessors.push(serde_json::json!({ "bufferView": views.len() - 1, "componentType": 5123, "count": 36, "type": "SCALAR" }));
            meshes.push(serde_json::json!({ "primitives": [{ "attributes": { "POSITION": pos }, "indices": accessors.len() - 1 }] }));
            nodes[*node]["mesh"] = serde_json::json!(meshes.len() - 1);
        }
        let doc = serde_json::json!({ "asset": { "version": "2.0" }, "scenes": [{ "nodes": [0] }], "scene": 0, "nodes": nodes, "meshes": meshes, "accessors": accessors, "bufferViews": views, "buffers": [{ "byteLength": bin.len() }] });
        let mut json = serde_json::to_vec(&doc).unwrap();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&json);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("wundur-pose-{}-{}.glb", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::write(&path, out).unwrap();
        wundur_render::gltf::load(&path).unwrap()
    }

    pub(crate) fn trooper() -> (Model, Model) {
        // Metres, a 1 m figure facing +Z; arms hang down from the shoulders.
        let fig = glb(
            serde_json::json!([
                { "name": "body", "children": [1, 2, 4, 6, 8] },
                { "name": "head", "translation": [0, 0.7, 0] },
                { "name": "arm-l", "translation": [-0.2, 0.68, 0], "children": [3] },
                { "name": "forearm-l", "translation": [0, -0.16, 0] },
                { "name": "leg-l", "translation": [-0.08, 0.43, 0], "children": [5] },
                { "name": "shin-l", "translation": [0, -0.18, 0] },
                { "name": "arm-r", "translation": [0.2, 0.68, 0], "children": [7] },
                { "name": "forearm-r", "translation": [0, -0.16, 0] },
                { "name": "leg-r", "translation": [0.08, 0.43, 0], "children": [9] },
                { "name": "shin-r", "translation": [0, -0.18, 0] }
            ]),
            &[
                (0, [-0.15, 0.43, -0.09], [0.15, 0.7, 0.12]),
                (1, [-0.11, 0.0, -0.1], [0.11, 0.3, 0.12]),
                (2, [-0.04, -0.16, -0.05], [0.04, 0.02, 0.05]),
                (3, [-0.03, -0.22, -0.03], [0.03, 0.0, 0.03]),
                (4, [-0.05, -0.18, -0.05], [0.05, 0.0, 0.05]),
                (5, [-0.05, -0.25, -0.05], [0.05, 0.0, 0.1]),
                (6, [-0.04, -0.16, -0.05], [0.04, 0.02, 0.05]),
                (7, [-0.03, -0.22, -0.03], [0.03, 0.0, 0.03]),
                (8, [-0.05, -0.18, -0.05], [0.05, 0.0, 0.05]),
                (9, [-0.05, -0.25, -0.05], [0.05, 0.0, 0.1]),
            ],
        );
        let rifle = glb(
            serde_json::json!([
                { "name": "body", "children": [1] },
                { "name": "rifle", "translation": [0, 0.3, -0.02], "children": [2, 3, 4] },
                { "name": "grip", "translation": [0, -0.1, 0.07], "extras": { "point": true } },
                { "name": "muzzle", "translation": [0, 0.3, 0], "extras": { "point": true } },
                { "name": "support", "translation": [0, 0.11, 0.05], "extras": { "point": true } }
            ]),
            &[(1, [-0.03, -0.3, -0.05], [0.03, 0.3, 0.1])],
        );
        (fig, rifle)
    }

    fn figure() -> Figure {
        let (fig, rifle) = trooper();
        Figure::build(fig, [("rifle", &rifle, None)].into_iter()).unwrap()
    }

    #[test]
    fn finds_arms_legs_sides_and_hands() {
        let f = figure();
        let arms: Vec<_> = f.arms().map(|(_, l)| (l.id.as_str(), l.right)).collect();
        assert_eq!(arms, vec![("arm-l", true), ("arm-r", false)], "arm-l sits at -x: his right");
        assert_eq!(f.limbs.iter().filter(|l| l.kind == LimbKind::Leg).count(), 2);
        let l = &f.limbs[f.limb("arm-l").unwrap()];
        assert!(l.b.y < -0.15 && l.b.y > -0.23, "the hand near the forearm's end: {:?}", l.b);
        assert_eq!(f.head.map(|h| f.model.nodes[h].name.as_str()), Some("head"));
        let p = &f.props[0];
        assert_eq!(f.model.nodes[p.node].name, "rifle");
        assert!(p.axis.y > 0.9, "along the barrel toward the muzzle: {:?}", p.axis);
        assert!(p.side.z > 0.9, "the grip side: {:?}", p.side);
        assert!(p.butt().y < -0.29);
    }

    #[test]
    fn holding_hands_land_on_the_holds() {
        let f = figure();
        let mut doc = PoseDoc::new("t.glb");
        f.default_holds(&mut doc, 0);
        assert_eq!(doc.holds["arm-l"].at, [0.0, -0.1, 0.07], "main hand on the grip point");
        let presets = f.presets(&doc, 0);
        assert_eq!(presets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["slung", "ready", "aiming"]);
        for s in &presets[1..] {
            let posed = f.pose(&doc, s);
            for (li, st) in posed.limbs.iter().enumerate() {
                if let Some(t) = st.target {
                    assert!(st.reached, "{} reaches in {}", f.limbs[li].id, s.name);
                    assert!(st.hand.distance(t) < 1e-3, "{} on its hold in {}: {:?} vs {t:?}", f.limbs[li].id, s.name, st.hand);
                }
            }
        }
        let aim = &presets[2];
        let q = Quat::from_array(aim.props["rifle"].turn);
        assert!((q * f.props[0].axis).z > 0.99, "aiming forward");
        assert!(presets[0].hands.is_empty(), "slung: hands free");
    }

    #[test]
    fn a_root_above_the_floor_moves_nothing() {
        // As Wundur's voxel export writes a figure: the root part's pivot at the hips, its
        // children measured from there. The stances must land where they do on the trooper.
        let (_, rifle) = trooper();
        let fig = glb(
            serde_json::json!([
                { "name": "body", "translation": [0, 0.43, 0], "children": [1, 2, 4, 6, 8] },
                { "name": "head", "translation": [0, 0.27, 0] },
                { "name": "arm-l", "translation": [-0.2, 0.25, 0], "children": [3] },
                { "name": "forearm-l", "translation": [0, -0.16, 0] },
                { "name": "leg-l", "translation": [-0.08, 0.0, 0], "children": [5] },
                { "name": "shin-l", "translation": [0, -0.18, 0] },
                { "name": "arm-r", "translation": [0.2, 0.25, 0], "children": [7] },
                { "name": "forearm-r", "translation": [0, -0.16, 0] },
                { "name": "leg-r", "translation": [0.08, 0.0, 0], "children": [9] },
                { "name": "shin-r", "translation": [0, -0.18, 0] }
            ]),
            &[
                (0, [-0.15, 0.0, -0.09], [0.15, 0.27, 0.12]),
                (1, [-0.11, 0.0, -0.1], [0.11, 0.3, 0.12]),
                (2, [-0.04, -0.16, -0.05], [0.04, 0.02, 0.05]),
                (3, [-0.03, -0.22, -0.03], [0.03, 0.0, 0.03]),
                (4, [-0.05, -0.18, -0.05], [0.05, 0.0, 0.05]),
                (5, [-0.05, -0.25, -0.05], [0.05, 0.0, 0.1]),
                (6, [-0.04, -0.16, -0.05], [0.04, 0.02, 0.05]),
                (7, [-0.03, -0.22, -0.03], [0.03, 0.0, 0.03]),
                (8, [-0.05, -0.18, -0.05], [0.05, 0.0, 0.05]),
                (9, [-0.05, -0.25, -0.05], [0.05, 0.0, 0.1]),
            ],
        );
        let raised = Figure::build(fig, [("rifle", &rifle, None)].into_iter()).unwrap();
        let flat = figure();
        let mut doc = PoseDoc::new("t.glb");
        flat.default_holds(&mut doc, 0);
        for (a, b) in flat.presets(&doc, 0).iter().zip(raised.presets(&doc, 0).iter()) {
            let (pa, pb) = (flat.pose(&doc, a), raised.pose(&doc, b));
            let (wa, wb) = (pa.world[flat.props[0].node].w_axis.truncate(), pb.world[raised.props[0].node].w_axis.truncate());
            assert!(wa.distance(wb) < 0.02, "the rifle in {}: {wa:?} on the trooper, {wb:?} raised", a.name);
            for st in &pb.limbs {
                if let Some(t) = st.target {
                    assert!(st.reached && st.hand.distance(t) < 1e-3, "hands on the holds in {}", a.name);
                    assert!(t.y < 1.0, "below the top of a 1 m figure in {}: {t:?}", a.name);
                }
            }
        }
    }

    #[test]
    fn fit_to_hands_and_placed_hands() {
        let f = figure();
        let mut doc = PoseDoc::new("t.glb");
        f.default_holds(&mut doc, 0);
        let mut s = Stance { name: "x".into(), label: "X".into(), ..Default::default() };
        s.hands.insert("arm-l".into(), Hand::Placed { at: [-0.12, 0.5, 0.25] });
        s.hands.insert("arm-r".into(), Hand::Placed { at: [0.0, 0.52, 0.42] });
        let fitted = f.fit_to_hands(&doc, &s, 0).unwrap();
        assert_eq!(fitted.hands["arm-l"], Hand::Prop);
        let posed = f.pose(&doc, &fitted);
        let before = f.pose(&doc, &s);
        for (a, b) in posed.limbs.iter().zip(&before.limbs) {
            if a.target.is_some() {
                assert!(a.hand.distance(b.hand) < 0.05, "hands stay about where they were: {:?} {:?}", a.hand, b.hand);
            }
        }
        // A target out of reach: warned, the pose kept.
        let mut far = s.clone();
        far.hands.insert("arm-l".into(), Hand::Placed { at: [-0.2, 0.68, 2.0] });
        let p = f.pose(&doc, &far);
        assert!(!p.limbs[f.limb("arm-l").unwrap()].reached);
    }
}
