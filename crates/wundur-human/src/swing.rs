//! Bones for long hair, and how it swings: a few short chains under the head, each held by the
//! locks round it. In an animation they lag behind the head, hang down when it tips, and stay
//! off the chest and the back when it turns.
//!
//! In an exported file the chains are bones like any other (`Hair_*`), and each animation has
//! their turns in it, so nothing is needed to play them; an engine's own spring bones can drive
//! the same chains instead.

use wundur_render::glam::{Mat4, Quat, Vec3, Vec4};
use wundur_render::gltf::Node;
use wundur_render::pose::Trs;

use crate::body::{Human, node_of};
use crate::clips::Clips;
use crate::contact::{Fitted, World};
use crate::data::Body;
use crate::grown::BEHIND;
use crate::hairdo::{MIDDLE, smooth};
use crate::wear::Under;

/// How many bones a chain has.
const LONG: usize = 3;
/// The chains: what each is called, and how far round the head (degrees to their left) the hair
/// comes down that it holds.
const CHAINS: [(&str, f32); 6] = [("Hair_Front_L", 70.0), ("Hair_Side_L", 118.0), ("Hair_Back_L", 160.0), ("Hair_Back_R", -160.0), ("Hair_Side_R", -118.0), ("Hair_Front_R", -70.0)];
/// How far below the skull's middle they begin, in the packed body's lengths.
const TOP: f32 = 0.5;
/// The same for hair to the jaw: by the eyes, or little of it would move.
const TOP_SHORT: f32 = -0.05;

/// What holds long hair, worked out where it was grown.
#[derive(Default)]
pub(crate) struct Rig {
    /// Each place's bones and how much of it each has.
    pub held: Vec<([u16; 4], Vec4)>,
    /// Where each chain's joints and its end are: the middle of these places, by these shares.
    ends: Vec<[Vec<(usize, f32)>; LONG + 1]>,
}

/// How much of what comes down so far round the head is each of two chains'.
fn shared(az: f32) -> [(usize, f32); 2] {
    let (a, left) = (az.abs(), az >= 0.0);
    let of = |i: usize| if left { i } else { CHAINS.len() - 1 - i };
    if a < CHAINS[1].1 {
        // Before the shoulder or behind it: none is held by both.
        [(of((a > BEHIND) as usize), 1.0), (of(1), 0.0)]
    } else if a < CHAINS[2].1 {
        let k = (a - CHAINS[1].1) / (CHAINS[2].1 - CHAINS[1].1);
        [(of(1), 1.0 - k), (of(2), k)]
    } else {
        let k = (a - CHAINS[2].1) / (180.0 - CHAINS[2].1) * 0.5;
        [(of(2), 1.0 - k), (of(3), k)]
    }
}

impl Rig {
    /// For hair grown at these places, each coming down so far round the head.
    pub fn new(at: &[Vec3], comes: &[f32], short: bool) -> Rig {
        let top = if short { TOP_SHORT } else { TOP };
        let body = Body::get();
        let (head, first) = (body.joint("mixamorig:Head").expect("a head") as u16, body.joints.len());
        let low: Vec<f32> = (0..CHAINS.len()).map(|c| {
            let mut down: Vec<f32> = at.iter().zip(comes).filter(|x| shared(*x.1).iter().any(|s| s.0 == c && s.1 > 0.5)).map(|x| MIDDLE.y - x.0.y).filter(|d| *d > top).collect();
            down.sort_by(f32::total_cmp);
            down.get(down.len() * 9 / 10).copied().unwrap_or(top).max(top + 0.6)
        }).collect();
        let held = at.iter().zip(comes).map(|(p, az)| {
            let mut all: Vec<(u16, f32)> = vec![(head, 0.0)];
            for (c, much) in shared(*az) {
                // By the middles of the bones: over the first one's it is the head's.
                let u = ((MIDDLE.y - p.y - top) / (low[c] - top) * LONG as f32 + 0.5).clamp(0.0, LONG as f32);
                let (i, k) = ((u as usize).min(LONG - 1), smooth(0.0, 1.0, u - (u as usize).min(LONG - 1) as f32));
                for (b, w) in [(i, 1.0 - k), (i + 1, k)] {
                    if b == 0 {
                        all[0].1 += w * much;
                    } else {
                        all.push(((first + c * LONG + b - 1) as u16, w * much));
                    }
                }
            }
            all.sort_by(|a, b| b.1.total_cmp(&a.1));
            all.resize(4, (head, 0.0));
            (std::array::from_fn(|i| all[i].0), Vec4::from_array(std::array::from_fn(|i| all[i].1)))
        }).collect();
        let ends = (0..CHAINS.len()).map(|c| std::array::from_fn(|k| {
            let down = top + (low[c] - top) * k as f32 / LONG as f32;
            let mut of: Vec<(usize, f32)> = at.iter().zip(comes).enumerate().filter_map(|(i, (p, az))| {
                let much = shared(*az).iter().filter(|s| s.0 == c).map(|s| s.1).sum::<f32>();
                let w = much * (-((MIDDLE.y - p.y - down) / 0.18).powi(2)).exp();
                (w > 1e-3).then_some((i, w))
            }).collect();
            if of.is_empty() {
                // None there, where it is shaved: beside the head, for nothing to hold.
                let near = MIDDLE + Vec3::new(CHAINS[c].1.to_radians().sin(), -down, CHAINS[c].1.to_radians().cos());
                of = (0..at.len()).min_by(|a, b| at[*a].distance_squared(near).total_cmp(&at[*b].distance_squared(near))).map(|i| (i, 1.0)).into_iter().collect();
            }
            let all: f32 = of.iter().map(|x| x.1).sum();
            of.iter_mut().for_each(|x| x.1 /= all);
            of
        })).collect();
        Rig { held, ends }
    }

    /// The bones for that hair as it lies on a body now (`at`: where each of its places is).
    pub fn bones(&self, at: &[Vec3]) -> Vec<Bone> {
        let head = Body::get().joint("mixamorig:Head").expect("a head");
        let first = Body::get().joints.len();
        self.ends.iter().zip(CHAINS).enumerate().flat_map(|(c, (ends, (name, _)))| {
            let mut p: [Vec3; LONG + 1] = std::array::from_fn(|k| ends[k].iter().map(|(i, w)| at[*i] * *w).sum());
            // Where there is next to no hair they'd lie in one place, and a bone without a length
            // has no way to point.
            for k in 0..LONG {
                if p[k].distance(p[k + 1]) < 0.005 {
                    p[k + 1] = p[k] - Vec3::Y * 0.02;
                }
            }
            (0..LONG).map(move |k| {
                let dir = (p[k + 1] - p[k]).normalize_or(Vec3::NEG_Y);
                let x = dir.cross(Vec3::Z).normalize_or(Vec3::X);
                Bone { name: format!("{name}_{}", k + 1), parent: if k == 0 { head } else { first + c * LONG + k - 1 }, at: p[k], end: p[k + 1], turn: Quat::from_mat3(&wundur_render::glam::Mat3::from_cols(x, dir, x.cross(dir))).normalize() }
            })
        }).collect()
    }
}

/// One of them, at rest in the world.
#[derive(Clone, Debug)]
pub(crate) struct Bone {
    pub name: String,
    pub parent: usize,
    pub at: Vec3,
    pub end: Vec3,
    pub turn: Quat,
}

/// The turns of each of them on its parent, at each frame of a clip.
pub(crate) type Turns = Vec<Vec<Quat>>;

const FPS: f32 = 60.0;

/// The last clip they were worked out for.
#[derive(Default)]
pub(crate) struct Swung(std::sync::Mutex<Option<(u64, std::sync::Arc<Turns>)>>);

impl Human {
    /// Have the skeleton end in these bones, and no others of hair.
    pub(crate) fn hang(&mut self, bones: Vec<Bone>) {
        let own = self.rest().len();
        let m = &mut self.model;
        m.nodes.truncate(node_of(own));
        m.nodes.iter_mut().for_each(|n| n.children.retain(|c| *c < node_of(own)));
        m.skins[0].joints.truncate(own);
        m.skins[0].inverse_bind.truncate(own);
        for (i, b) in bones.iter().enumerate() {
            let (at, turn) = match b.parent.checked_sub(own) {
                Some(p) => (bones[p].at, bones[p].turn),
                None => (self.rest[b.parent].at, self.rest[b.parent].turn),
            };
            let node = node_of(own + i);
            m.nodes.push(Node { name: b.name.clone(), children: vec![], translation: turn.inverse() * (b.at - at), rotation: (turn.inverse() * b.turn).normalize(), scale: Vec3::ONE, matrix: None, mesh: None, skin: None, point: false });
            m.nodes[node_of(b.parent)].children.push(node);
            m.skins[0].joints.push(node);
            m.skins[0].inverse_bind.push(Mat4::from_rotation_translation(b.turn, b.at).inverse());
        }
        let first = node_of(own + bones.len());
        for (i, b) in self.helpers.iter().enumerate() {
            let (at, turn) = (self.rest[b.parent].at, self.rest[b.parent].turn);
            m.nodes.push(Node { name: b.name.clone(), children: vec![], translation: turn.inverse() * (b.at - at), rotation: (turn.inverse() * b.turn).normalize(), scale: Vec3::ONE, matrix: None, mesh: None, skin: None, point: false });
            m.nodes[node_of(b.parent)].children.push(first + i);
            m.skins[0].joints.push(first + i);
            m.skins[0].inverse_bind.push(Mat4::from_rotation_translation(b.turn, b.at).inverse());
        }
        self.strands = bones;
        self.swung = Swung::default();
    }

    /// The whole skeleton with the body's own joints so: the hair as it swings, and those that help.
    pub(crate) fn swinging(&self, set: Vec<Option<Trs>>, clips: &Clips, clip: usize, time: f32, fitted: Option<&Fitted>) -> Vec<Option<Trs>> {
        self.helped(self.swung(set, clips, clip, time, fitted))
    }

    /// With the bones that help turned as the body's own have it.
    pub(crate) fn helped(&self, mut set: Vec<Option<Trs>>) -> Vec<Option<Trs>> {
        if self.helpers.is_empty() || set.is_empty() {
            return set;
        }
        let now = self.world(&set);
        let rest: Vec<(Vec3, Quat)> = self.rest.iter().map(|r| (r.at, r.turn)).collect();
        let first = node_of(rest.len() + self.strands.len());
        set.resize(first, None);
        let turned = crate::joints::Joints::own().turned(&rest, &now);
        set.extend(self.helpers.iter().zip(turned).enumerate().map(|(i, (b, q))| Some((self.model.nodes[first + i].translation, (now[b.parent].1.inverse() * q * b.turn).normalize(), Vec3::ONE))));
        set
    }

    /// `set`, the body's joints in a moment of a clip, with the hair as it swings then.
    fn swung(&self, mut set: Vec<Option<Trs>>, clips: &Clips, clip: usize, time: f32, fitted: Option<&Fitted>) -> Vec<Option<Trs>> {
        if self.strands.is_empty() || set.is_empty() {
            return set;
        }
        let Some((_, long)) = clips.list().into_iter().nth(clip) else { return set };
        let turns = self.turns(clips, clip, long, fitted);
        let x = (time / long.max(1e-3)).clamp(0.0, 1.0) * (turns.len() - 1) as f32;
        let (i, k) = (x as usize, x.fract());
        let next = &turns[(i + 1).min(turns.len() - 1)];
        set.resize(node_of(self.rest().len()), None);
        for (b, (q, to)) in turns[i].iter().zip(next).enumerate() {
            set.push(Some((self.model.nodes[node_of(self.rest().len() + b)].translation, q.slerp(*to, k), Vec3::ONE)));
        }
        set
    }

    pub(crate) fn turns(&self, clips: &Clips, clip: usize, long: f32, fitted: Option<&Fitted>) -> std::sync::Arc<Turns> {
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            (clips.id(clip), long.to_bits(), fitted.map(Fitted::id)).hash(&mut h);
            h.finish()
        };
        let mut kept = self.swung.0.lock().unwrap();
        if let Some((_, t)) = kept.as_ref().filter(|k| k.0 == key) {
            return t.clone();
        }
        let n = (long * FPS).round().max(1.0) as usize + 1;
        let worlds: Vec<World> = crate::contact::all(n, |i| {
            let t = long * i as f32 / (n - 1) as f32;
            self.world(&match fitted { Some(f) => self.fitted(clips, clip, t, f), None => clips.pose(self, clip, t) })
        });
        let dt = long / (n - 1) as f32;
        let mut turns = self.swing(&worlds, dt);
        if !self.tail.is_empty() {
            turns.iter_mut().zip(self.wag(&worlds, dt)).for_each(|(a, b)| a.extend(b));
        }
        let made = std::sync::Arc::new(turns);
        *kept = Some((key, made.clone()));
        made
    }

    /// How a tail goes while the body does: held as it is at rest behind the hips, it lags behind
    /// them as they move, the more the nearer its end, sways a little by itself, and stays off
    /// the floor and behind the legs.
    fn wag(&self, worlds: &[World], dt: f32) -> Turns {
        let rest = self.rest();
        let own = rest.len();
        let hips = self.joint("mixamorig:Hips").expect("the body has hips");
        let loose = self.settings().of("tail_swing");
        let n = worlds.len();
        let loops = n > 16 && worlds[0].iter().zip(&worlds[n - 1]).all(|(a, b)| a.0.distance(b.0) < 0.03);
        let before = if loops { (2.5 / (dt * (n - 1) as f32)).ceil() as usize * (n - 1) } else { (0.8 / dt) as usize };
        let long = dt * (n - 1) as f32;
        // Whole sways in a clip, for it to come round.
        let sways = (long / 2.6).round().max(1.0);
        let wide = 0.11 * 2f32.powf(loose * 1.4);
        let base = self.strands.len() - self.tail.len();
        let floor = 0.02f32.min(self.tail.iter().map(|b| b.end.y).fold(f32::MAX, f32::min));
        let mut at: Vec<Vec3> = vec![];
        let mut speed = vec![Vec3::ZERO; self.tail.len()];
        let mut aimed: Vec<Vec3> = vec![];
        // Which way each lay a moment ago, on the hips.
        let mut lay: Vec<Vec3> = vec![];
        let mut out: Turns = vec![];
        for step in 0..before + n {
            let i = match step.checked_sub(before) { Some(i) => i, None if loops => step % (n - 1), None => 0 };
            let w = &worlds[i];
            let h = w[hips].1 * rest[hips].turn.inverse();
            // Upright, the way the hips face: a tail makes up for how they lean.
            let ahead = (h * Vec3::Z).with_y(0.0);
            let level = if ahead.length() > 0.2 { Quat::from_rotation_arc(Vec3::Z, ahead.normalize()) } else { h };
            // Tipped over, as in a roll, there is no upright: it goes as the hips do.
            let stands = smooth(0.2, 0.7, (h * Vec3::Y).y);
            let sway = (i as f32 / (n - 1).max(1) as f32 * sways * std::f32::consts::TAU, wide);
            let mut to = vec![Vec3::ZERO; self.tail.len()];
            let mut now = at.clone();
            now.resize(self.tail.len(), Vec3::ZERO);
            let mut frames: Vec<Quat> = vec![];
            let mut lies = vec![];
            for (k, b) in self.tail.iter().enumerate() {
                let share = k as f32 / self.tail.len() as f32;
                let from = if k == 0 { w[hips].0 + h * (b.at - rest[hips].at) } else { now[k - 1] };
                let way = b.end - b.at;
                let long = way.length();
                let turn = Quat::from_rotation_y(sway.1 * (0.4 + share) * (sway.0 - share * 2.6).sin());
                let aim = (h * turn * way).lerp(level * turn * way, (0.35 + 0.6 * share) * stands).normalize_or(Vec3::NEG_Y) * long;
                to[k] = from + aim;
                let mut p = to[k];
                let was = now[k];
                if !aimed.is_empty() {
                    let fast = (15.0 - 8.0 * share) / 1.6f32.powf(loose);
                    let along = (to[k] - aimed[k]) / dt;
                    let pull = (to[k] - now[k]) * fast * fast - (speed[k] - along * 0.75) * 2.0 * 0.6 * fast;
                    speed[k] += pull * dt;
                    p = now[k] + speed[k] * dt;
                }
                for _ in 0..3 {
                    p = from + (p - from).normalize_or(aim / long) * long;
                    p.y = p.y.max(floor);
                    // Behind the hips, no nearer than it rests.
                    let q = level.inverse() * (p - w[hips].0);
                    let least = (b.end.z - rest[hips].at.z).max(-0.12);
                    if q.z > least && q.x.abs() < 0.2 {
                        p += level * Vec3::Z * (least - q.z) * stands;
                    }
                }
                p = from + (p - from).normalize_or(aim / long) * long;
                // It bends only so far from how it is held.
                let (held, goes) = (aim / long, (p - from) / long);
                let bent = held.angle_between(goes);
                let most = 0.5 + 0.7 * share;
                let goes = if bent > most { Quat::from_axis_angle(held.cross(goes).normalize_or(Vec3::X), most) * held } else { goes };
                // Nor does it snap over from one moment to the next.
                let goes = match lay.get(k) {
                    Some(l) if (h * *l).angle_between(goes) > 0.2 => { let l = h * *l; Quat::from_axis_angle(l.cross(goes).normalize_or(Vec3::X), 0.2) * l }
                    _ => goes,
                };
                lies.push(h.inverse() * goes);
                p = from + goes * long;
                if !aimed.is_empty() {
                    speed[k] = (p - was) / dt;
                }
                now[k] = p;
                frames.push((Quat::from_rotation_arc((h * way).normalize_or(Vec3::NEG_Y), goes.normalize_or(Vec3::NEG_Y)) * h * b.turn).normalize());
            }
            (at, aimed, lay) = (now, to, lies);
            if step >= before {
                out.push(self.tail.iter().zip(&frames).map(|(b, q)| (b.parent.checked_sub(own + base).map_or(w[hips].1, |p| frames[p]).inverse() * *q).normalize()).collect());
            }
        }
        if loops {
            come_round(&mut out);
        }
        out
    }

    /// The shoulders, chest and back in each of these moments, in what is worn on them.
    fn shoulders(&self, worlds: &[World]) -> Vec<Under> {
        self.round_neck(worlds, 0.04, false)
    }

    /// The same up to so far over the neck's joint. `outside`: of clothes, only the side that
    /// faces away from the neck, so that what is inside a collar is brought out of it.
    fn round_neck(&self, worlds: &[World], up: f32, outside: bool) -> Vec<Under> {
        let rest = self.rest();
        let neck = rest[self.joint("mixamorig:Neck").expect("a joint of the body")].at;
        let (low, high, wide) = (neck.y - 0.4, neck.y + up, 0.26);
        // Each corner: where it rests, its way out, and what holds it.
        type Corner = (Vec3, Vec3, [u16; 4], Vec4);
        let mut tris: Vec<[Corner; 3]> = vec![];
        for (i, prim) in self.model.meshes[0].prims.iter().enumerate() {
            let slot = i.checked_sub(1).and_then(|i| self.slots().nth(i));
            if slot.is_some_and(|s| s == "hair" || crate::growths::is(s)) {
                continue;
            }
            let (Some(n), Some((j, w))) = (&prim.normals, self.held_by(i)) else { continue };
            // The face and the ears lie close under hair as it is: only clothes count so high up.
            let high = if outside && i == 0 { high.min(neck.y + 0.04) } else { high };
            let near = |p: Vec3| (low..high).contains(&p.y) && p.x.abs() < wide;
            let faces = |t: &[usize; 3]| !outside || i == 0 || { let (p, n) = (t.iter().map(|i| prim.positions[*i]).sum::<Vec3>() / 3.0, t.iter().map(|i| n[*i]).sum::<Vec3>()); n.dot((p - neck).with_y(0.0).normalize_or(Vec3::Z)) + n.y.max(0.0) > 0.0 };
            tris.extend(prim.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).filter(|t| t.iter().all(|i| near(prim.positions[*i])) && faces(t)).map(|t| t.map(|i| (prim.positions[i], n[i], j[i], w[i]))));
        }
        crate::contact::all(worlds.len(), |f| {
            let w = &worlds[f];
            let turned: Vec<Quat> = rest.iter().zip(w).map(|(r, w)| w.1 * r.turn.inverse()).collect();
            let posed = |(p, n, j, k): Corner| {
                let (mut at, mut out) = (Vec3::ZERO, Vec3::ZERO);
                for (j, k) in j.iter().zip(k.to_array()).filter(|x| x.1 > 0.0 && (*x.0 as usize) < rest.len()) {
                    let j = *j as usize;
                    at += (w[j].0 + turned[j] * (p - rest[j].at)) * k;
                    out += turned[j] * n * k;
                }
                (at, out.normalize_or(Vec3::Y))
            };
            let mut on = Under::default();
            on.add(tris.iter().map(|t| { let c = t.map(posed); (c.map(|c| c.0), c.map(|c| c.1)) }));
            on
        })
    }

    /// The air that meets them, metres a second: a clip goes on the spot, so how fast they'd go is
    /// how fast the foot on the ground slides the other way.
    fn air(&self, worlds: &[World], dt: f32) -> Vec3 {
        let feet = ["LeftToeBase", "RightToeBase"].map(|n| self.joint(&format!("mixamorig:{n}")).expect("a joint of the body"));
        let floor = self.rest()[feet[0]].at.y + 0.03;
        let slid: Vec<Vec3> = worlds.windows(2).filter_map(|w| {
            let on = if w[0][feet[0]].0.y < w[0][feet[1]].0.y { feet[0] } else { feet[1] };
            (w[0][on].0.y < floor && w[1][on].0.y < floor).then(|| ((w[1][on].0 - w[0][on].0) / dt).with_y(0.0))
        }).collect();
        if slid.len() * 8 < worlds.len() {
            return Vec3::ZERO;
        }
        (slid.iter().sum::<Vec3>() / slid.len() as f32).clamp_length_max(6.0)
    }

    /// How hair to the jaw goes with the head: each lock in one piece, bent a little from its root
    /// on, by what the head does alone: as it speeds up or slows down, tips over, and goes through
    /// the air. (Each part of it swinging by itself, it would wag like a finger.) `soft`: how much
    /// it gives.
    fn trail(&self, worlds: &[World], dt: f32, soft: f32) -> Turns {
        let rest = self.rest();
        let head = self.joint("mixamorig:Head").expect("a joint of the body");
        let strands = &self.strands[..self.strands.len() - self.tail.len()];
        let chains: Vec<&[Bone]> = strands.chunks(LONG).collect();
        let loose = 1.7f32.powf(self.settings().of("cut_swing"));
        let n = worlds.len();
        let loops = n > 16 && worlds[0].iter().zip(&worlds[n - 1]).all(|(a, b)| a.0.distance(b.0) < 0.03);
        let before = if loops { (2.5 / (dt * (n - 1) as f32)).ceil() as usize * (n - 1) } else { (0.8 / dt) as usize };
        let air = self.air(worlds, dt);
        // The middle of the head, which is what the hair is on.
        let middle = Vec3::new(0.0, strands.iter().map(|b| b.at.y).fold(f32::MIN, f32::max), rest[head].at.z);
        let turned = |i: usize| worlds[i][head].1 * rest[head].turn.inverse();
        let there = |i: usize| worlds[i][head].0 + turned(i) * (middle - rest[head].at);
        // What pulls at it in each moment, metres a second a second, as the head sees it, more than
        // when they stand still.
        const DOWN: Vec3 = Vec3::new(0.0, -9.8, 0.0);
        let pulls: Vec<Vec3> = (0..n).map(|i| {
            let (a, c) = if loops { ((i + n - 2) % (n - 1), (i + 1) % (n - 1)) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
            let speeds = if !loops && (i == 0 || i == n - 1) { Vec3::ZERO } else { (there(a) + there(c) - there(i) * 2.0) / (dt * dt) };
            turned(i).inverse() * (DOWN - speeds.clamp_length_max(25.0) + air * 0.8) - DOWN
        }).collect();
        let ways: Vec<Vec3> = chains.iter().map(|c| (c[LONG - 1].end - c[0].at).normalize_or(Vec3::NEG_Y)).collect();
        let fast = 11.0 / loose.sqrt();
        let (mut at, mut speed) = (vec![Vec3::ZERO; chains.len()], vec![Vec3::ZERO; chains.len()]);
        let mut out: Turns = vec![];
        for step in 0..before + n {
            let i = match step.checked_sub(before) { Some(i) => i, None if loops => step % (n - 1), None => 0 };
            let mut now = Vec::with_capacity(strands.len());
            for (c, chain) in chains.iter().enumerate() {
                let way = ways[c];
                let mut to = (pulls[i] - way * pulls[i].dot(way)) * 0.023 * soft * loose;
                // Not into the head.
                let inward = (middle - chain[LONG - 1].end).with_y(0.0).normalize_or(Vec3::ZERO);
                to -= inward * to.dot(inward).max(0.0) * 0.75;
                if step == 0 {
                    at[c] = to;
                }
                let pull = (to - at[c]) * fast * fast - speed[c] * 2.0 * 0.75 * fast;
                speed[c] += pull * dt;
                at[c] += speed[c] * dt;
                let far = at[c].length();
                let bent = 0.34 * (far / 0.34).tanh();
                let axis = way.cross(at[c]).normalize_or(Vec3::X);
                let h = turned(i);
                let mut parent = worlds[i][head].1;
                for (b, share) in chain.iter().zip([0.4, 0.75, 1.0]) {
                    let q = (h * Quat::from_axis_angle(axis, bent * share) * b.turn).normalize();
                    now.push((parent.inverse() * q).normalize());
                    parent = q;
                }
            }
            if step >= before {
                out.push(now);
            }
        }
        if loops {
            come_round(&mut out);
        }
        out
    }

    /// How hair to the jaw swings when it is asked to: each lock is thrown by what the head does as
    /// in [`Human::trail`], further, and its end follows its root a moment later; it lifts as the
    /// head drops. Where it would go into the face, the neck or a collar it slides over them.
    fn flow(&self, worlds: &[World], dt: f32) -> Turns {
        let rest = self.rest();
        let own = rest.len();
        let head = self.joint("mixamorig:Head").expect("a joint of the body");
        let strands = &self.strands[..self.strands.len() - self.tail.len()];
        let chains: Vec<&[Bone]> = strands.chunks(LONG).collect();
        let n = worlds.len();
        if chains.is_empty() {
            return vec![vec![]; n];
        }
        let much = self.settings().of("hair_swing");
        let loose = 1.7f32.powf(self.settings().of("cut_swing"));
        let loops = n > 16 && worlds[0].iter().zip(&worlds[n - 1]).all(|(a, b)| a.0.distance(b.0) < 0.03);
        let before = if loops { (2.5 / (dt * (n - 1) as f32)).ceil() as usize * (n - 1) } else { (0.8 / dt) as usize };
        let air = self.air(worlds, dt);
        let middle = Vec3::new(0.0, strands.iter().map(|b| b.at.y).fold(f32::MIN, f32::max), rest[head].at.z);
        let turned = |i: usize| worlds[i][head].1 * rest[head].turn.inverse();
        const DOWN: Vec3 = Vec3::new(0.0, -9.8, 0.0);
        let ways: Vec<Vec3> = chains.iter().map(|c| (c[LONG - 1].end - c[0].at).normalize_or(Vec3::NEG_Y)).collect();
        let outs: Vec<Vec3> = chains.iter().map(|c| (c[LONG - 1].end - middle).with_y(0.0).normalize_or(Vec3::Z)).collect();
        // Each lock's own place is what is thrown about: turning the head throws the front one way
        // and the back the other.
        let there = |i: usize, c: usize| worlds[i][head].0 + turned(i) * (chains[c][1].at - rest[head].at);
        let pulls: Vec<Vec<Vec3>> = (0..n).map(|i| {
            let (a, b) = if loops { ((i + n - 2) % (n - 1), (i + 1) % (n - 1)) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
            (0..chains.len()).map(|c| {
                let speeds = if !loops && (i == 0 || i == n - 1) { Vec3::ZERO } else { (there(a, c) + there(b, c) - there(i, c) * 2.0) / (dt * dt) };
                turned(i).inverse() * (DOWN - speeds.clamp_length_max(30.0) + air * 0.8) - DOWN
            }).collect()
        }).collect();
        // Whole sways of the little it does by itself in a clip, for it to come round.
        let sways = (dt * (n - 1) as f32 / 2.8).round().max(1.0);
        // How far each lock is thrown at its root and at its end, in each moment.
        let mut state = vec![[Vec3::ZERO; 4]; chains.len()];
        let mut thrown: Vec<Vec<[Vec3; LONG]>> = vec![];
        for step in 0..before + n {
            let i = match step.checked_sub(before) { Some(i) => i, None if loops => step % (n - 1), None => 0 };
            let mut now = vec![];
            for (c, s) in state.iter_mut().enumerate() {
                let (way, out) = (ways[c], outs[c]);
                let of = crate::hairdo::hash(c as u32, 77);
                let fast = 10.5 * (0.88 + 0.24 * of) / loose.sqrt();
                let pull = pulls[i][c];
                let mut to = (pull - way * pull.dot(way)) * 0.05;
                // Lighter as the head drops, it stands off; pressed down, it lies closer.
                to += out * (pull.y * 0.022).clamp(-0.08, 0.3);
                to -= out * to.dot(out).min(0.0) * 0.6;
                let around = way.cross(out);
                let phase = i as f32 / (n - 1).max(1) as f32 * sways * std::f32::consts::TAU + of * 5.0;
                to += (around * phase.sin() + out * 0.5 * (phase * 2.0 + 1.0).sin()) * 0.014;
                to *= much * loose;
                if step == 0 {
                    (s[0], s[2]) = (to, to);
                }
                s[1] += ((to - s[0]) * fast * fast - s[1] * 2.0 * 0.5 * fast) * dt;
                s[0] += s[1] * dt;
                let slow = fast * 1.25;
                s[3] += ((s[0] - s[2]) * slow * slow - s[3] * 2.0 * 0.55 * slow) * dt;
                s[2] += s[3] * dt;
                let most = |v: Vec3, most: f32| v.normalize_or(Vec3::ZERO) * most * (v.length() / most).tanh();
                now.push([most(s[0] * 0.4, 0.3), most(s[0].lerp(s[2], 0.5) * 0.8, 0.5), most(s[2] * 1.2, 0.7)]);
            }
            if step >= before {
                thrown.push(now);
            }
        }
        // Only what goes across a lock bends it.
        let bends = |way: Vec3, by: Vec3| { let across = way.cross(by); Quat::from_axis_angle(across.normalize_or(Vec3::X), across.length()) };
        // A few places on each lock, below where the head holds it: those that may meet something.
        let slot = 1 + self.slots().position(|s| s == "hair").expect("it has bones, so it is worn");
        let prim = &self.model.meshes[0].prims[slot];
        let (joints, weights) = (prim.joints.as_ref().expect("held"), prim.weights.as_ref().expect("held"));
        let mut on: Vec<Vec<usize>> = vec![vec![]; chains.len()];
        for v in 0..prim.positions.len() {
            let mut each = vec![0.0; chains.len()];
            joints[v].iter().zip(weights[v].to_array()).filter(|x| *x.0 as usize >= own).for_each(|(j, w)| if let Some(e) = each.get_mut((*j as usize - own) / LONG) { *e += w });
            if let Some(c) = (0..each.len()).max_by(|a, b| each[*a].total_cmp(&each[*b])).filter(|c| each[*c] > 0.5) {
                on[c].push(v);
            }
        }
        // What holds none, on a shaved side, keeps still.
        thrown.iter_mut().for_each(|t| t.iter_mut().zip(&on).filter(|x| x.1.is_empty()).for_each(|(t, _)| *t = [Vec3::ZERO; LONG]));
        on.iter_mut().for_each(|o| { let by = (o.len() / 260).max(1); *o = o.iter().copied().step_by(by).collect() });
        // Where a place is on the head, with the locks thrown so.
        let posed = |by: &[[Vec3; LONG]], v: usize| {
            let p = prim.positions[v];
            joints[v].iter().zip(weights[v].to_array()).filter(|x| x.1 > 0.0).map(|(j, w)| w * match (*j as usize).checked_sub(own) {
                Some(b) if b < strands.len() => {
                    let (c, k) = (b / LONG, b % LONG);
                    let mut at = chains[c][0].at;
                    for i in 0..k {
                        at += bends(ways[c], by[c][i]) * (chains[c][i + 1].at - chains[c][i].at);
                    }
                    at + bends(ways[c], by[c][k]) * (p - chains[c][k].at)
                }
                _ => p,
            }).sum::<Vec3>()
        };
        // Pushed aside, a lock gives the more the nearer its end.
        const GIVES: [f32; LONG] = [0.2, 0.65, 1.0];
        const UP: f32 = 0.13;
        // How far each may be moved out from the head, or in: radians at its end.
        const LEAST: f32 = -0.08;
        const EACH: f32 = 0.04;
        const WAYS: usize = 16;
        let still = &self.round_neck(&[rest.iter().map(|r| (r.at, r.turn)).collect()], UP, true)[0];
        // How deep each place rests; what is deeper rests inside, and stays there.
        let deep: Vec<Vec<Option<f32>>> = on.iter().map(|o| o.iter().map(|v| { let d = still.nearest(prim.positions[*v]).map_or(0.0, |n| n.2.min(0.0)); (d > -0.006).then_some(d - 0.0015) }).collect()).collect();
        // Every third moment is looked at: how much of each lock is in the clothes or the neck,
        // moved so far.
        let looked: Vec<usize> = (0..n).step_by(3).collect();
        let seen: Vec<World> = looked.iter().map(|i| worlds[*i].clone()).collect();
        let round = self.round_neck(&seen, UP, true);
        let within: Vec<Vec<[f32; WAYS]>> = crate::contact::all(looked.len(), |l| {
            let (i, mut all) = (looked[l], vec![[0.0; WAYS]; chains.len()]);
            let h = turned(i);
            for w in 0..WAYS {
                let by: Vec<[Vec3; LONG]> = (0..chains.len()).map(|c| std::array::from_fn(|k| thrown[i][c][k] + outs[c] * (LEAST + EACH * w as f32) * GIVES[k])).collect();
                for (c, all) in all.iter_mut().enumerate() {
                    let much = on[c].iter().zip(&deep[c]).filter(|(v, deep)| deep.is_some_and(|deep| {
                        // Just under the cloth, and not past its edge: over the neck of a coat or well
                        // inside it there is nothing to be moved out of.
                        round[l].nearest(worlds[i][head].0 + h * (posed(&by, **v) - rest[head].at)).is_some_and(|x| x.2 < deep && x.2 > -0.015 && x.0 * x.0 - x.2 * x.2 < 0.008 * 0.008)
                    })).count();
                    // Few show as much as many do: a single tip through a collar is seen.
                    all[w] = 4.0 * (much as f32 * 90.0 / on[c].len().max(1) as f32).sqrt();
                }
            }
            all
        });
        // The way through the clip that keeps each most out of them with the least moving about.
        let steps = looked.len();
        let times = if loops { 3 } else { 1 };
        let ways_out: Vec<Vec<f32>> = (0..chains.len()).map(|c| {
            let own = |w: usize| 4.0 * (LEAST + EACH * w as f32).abs();
            let mut cost: [f32; WAYS] = std::array::from_fn(own);
            let mut from: Vec<[usize; WAYS]> = vec![];
            for l in 0..steps * times {
                let was = cost;
                let mut best = [0; WAYS];
                for w in 0..WAYS {
                    // Held aside all the while isn't seen; going out and back by itself is.
                    let to = |a: usize| { let by = EACH * (a as f32 - w as f32); was[a] + 140.0 * by * by + 35.0 * by.abs() };
                    best[w] = (0..WAYS).min_by(|a, b| to(*a).total_cmp(&to(*b))).expect("there are some");
                    cost[w] = to(best[w]) + within[l % steps][c][w] + own(w);
                }
                from.push(best);
            }
            let mut w = (0..WAYS).min_by(|a, b| cost[*a].total_cmp(&cost[*b])).expect("there are some");
            let mut path = vec![0.0; from.len()];
            for l in (0..from.len()).rev() {
                path[l] = LEAST + EACH * w as f32;
                w = from[l][w];
            }
            path[steps * (times / 2)..steps * (times / 2 + 1)].to_vec()
        }).collect();
        let at = |i: i32| if loops { i.rem_euclid(n as i32 - 1) as usize } else { i.clamp(0, n as i32 - 1) as usize };
        let soft = |of: &[Vec<f32>]| (0..n as i32).map(|i| (0..chains.len()).map(|c| (-4..=4).map(|d| of[at(i + d)][c]).sum::<f32>() / 9.0).collect()).collect::<Vec<Vec<f32>>>();
        let pushed: Vec<Vec<f32>> = (0..n).map(|i| ways_out.iter().map(|p| { let (l, k) = (i / 3, (i % 3) as f32 / 3.0); p[l] + (p[(l + 1).min(steps - 1)] - p[l]) * k }).collect()).collect();
        let pushed = soft(&soft(&pushed));
        let mut out: Turns = (0..n).map(|i| {
            let h = turned(i);
            chains.iter().enumerate().flat_map(|(c, chain)| {
                let mut parent = worlds[i][head].1;
                chain.iter().enumerate().map(|(k, b)| {
                    let q = (h * bends(ways[c], thrown[i][c][k] + outs[c] * pushed[i][c] * GIVES[k]) * b.turn).normalize();
                    let on = (parent.inverse() * q).normalize();
                    parent = q;
                    on
                }).collect::<Vec<_>>()
            }).collect()
        }).collect();
        if loops {
            come_round(&mut out);
        }
        out
    }

    /// How the hair swings while the body goes through these moments, so long apart.
    fn swing(&self, worlds: &[World], dt: f32) -> Turns {
        // Locks to the jaw have a shape of their own.
        match self.hair().as_deref() {
            Some(id) if self.settings().of("hair_swing") > 0.0 && (id == crate::grown::SWEPT || id == "base_undercut" || id != "base_waves" && self.settings().of("cut_real") > 0.0 && self.settings().of("toon_hair") == 0.0) => return self.flow(worlds, dt),
            Some(crate::grown::SWEPT) => return self.trail(worlds, dt, 1.0),
            Some("base_waves") | None => {}
            _ if self.settings().of("cut_real") > 0.0 && self.settings().of("toon_hair") == 0.0 => return self.trail(worlds, dt, 1.4),
            _ => {}
        }
        let rest = self.rest();
        let own = rest.len();
        let strands = &self.strands[..self.strands.len() - self.tail.len()];
        let find = |n: &str| self.joint(&format!("mixamorig:{n}")).expect("a joint of the body");
        let (head, neck, chest) = (find("Head"), find("Neck"), find("Spine2"));
        let loose = 1.7f32.powf(self.settings().of("cut_swing"));
        // In one sheet it bends at the nape as far as the neck does, and lies along the back: held
        // straighter there, what is lower would stand up again.
        let sheet = self.settings().of("toon_hair") > 0.5;
        // Single strands bend over the collar as the neck does, where a drawn lock would fold.
        let strands_real = !sheet && self.settings().of("cut_real") > 0.0;
        // They lie on the shoulders as these are in each moment, about as far off as at rest.
        const LIES: [f32; 3] = [0.35, 0.7, 1.0];
        let on: Vec<Under> = if strands_real { self.shoulders(worlds) } else { vec![] };
        let off: Vec<[f32; 3]> = if strands_real {
            let still = self.shoulders(&[rest.iter().map(|r| (r.at, r.turn)).collect()]);
            strands.iter().map(|b| LIES.map(|k| still[0].nearest(b.at.lerp(b.end, k)).map_or(0.02, |n| n.2).clamp(0.008, 0.025))).collect()
        } else {
            vec![]
        };
        let n = worlds.len();
        let loops = n > 16 && worlds[0].iter().zip(&worlds[n - 1]).all(|(a, b)| a.0.distance(b.0) < 0.03);
        // It has swung for a while when a clip that goes round begins; else it hung still.
        let before = if loops { (2.5 / (dt * (n - 1) as f32)).ceil() as usize * (n - 1) } else { (0.8 / dt) as usize };
        let mut at: Vec<Vec3> = vec![];
        let mut speed = vec![Vec3::ZERO; strands.len()];
        let mut aimed: Vec<Vec3> = vec![];
        // Which way each lay a moment ago, on the head.
        let mut lay: Vec<Vec3> = vec![];
        let mut out: Turns = vec![];
        for step in 0..before + n {
            let now_at = match step.checked_sub(before) { Some(i) => i, None if loops => step % (n - 1), None => 0 };
            let w = &worlds[now_at];
            // How far each has turned from where it rests.
            let turned = |j: usize| w[j].1 * rest[j].turn.inverse();
            let (h, c) = (turned(head), turned(chest));
            // The same way round, but upright.
            let ahead = (h * Vec3::Z).with_y(0.0);
            let round = if ahead.length() > 0.2 { Quat::from_rotation_arc(Vec3::Z, ahead.normalize()) } else { h };
            let on_chest = |p: Vec3| c.inverse() * (p - w[chest].0) + rest[chest].at;
            let mut to = vec![Vec3::ZERO; strands.len()];
            let mut now = at.clone();
            now.resize(strands.len(), Vec3::ZERO);
            let mut frames: Vec<Quat> = vec![];
            let mut lies_now = vec![];
            for (i, b) in strands.iter().enumerate() {
                let k = i % LONG;
                let from = if k == 0 { w[head].0 + h * (b.at - rest[head].at) } else { now[i - 1] };
                let way = b.end - b.at;
                let long = way.length();
                // It hangs down however the head tips, the more the lower.
                let hangs = 0.45 + 0.2 * k as f32;
                let aim = (h * way).lerp(round * way, hangs).normalize_or(Vec3::NEG_Y) * long;
                to[i] = from + aim;
                let mut p = to[i];
                if !aimed.is_empty() {
                    // Drawn to there as by a spring, held back as it passes.
                    let fast = [18.0, 14.0, 11.0][k] / loose;
                    let along = (to[i] - aimed[i]) / dt;
                    let pull = (to[i] - now[i]) * fast * fast - (speed[i] - along) * 2.0 * 0.55 * fast;
                    speed[i] += pull * dt;
                    p = now[i] + speed[i] * dt;
                }
                let was = now[i];
                for _ in 0..if on.is_empty() { 2 } else { 5 } {
                    p = from + (p - from).normalize_or(aim / long) * long;
                    // Off the neck, no closer than it rests.
                    let line = (w[neck].0, w[head].0 - w[neck].0);
                    let t = ((p - line.0).dot(line.1) / line.1.length_squared()).clamp(-0.5, 1.0);
                    let axis = |a: Vec3, l: Vec3, p: Vec3| { let t = ((p - a).dot(l) / l.length_squared()).clamp(-0.5, 1.0); (p - a - l * t).length() };
                    let least = axis(rest[neck].at, rest[head].at - rest[neck].at, b.end).min(0.075);
                    let d = p - line.0 - line.1 * t;
                    if d.length() < least {
                        p += d.normalize_or(h * Vec3::Z) * (least - d.length());
                    }
                    // A sheet stays behind the neck: pushed out to its sides, it would part there.
                    if sheet && matches!(i / LONG, 2 | 3) {
                        let (a, l) = (rest[neck].at, rest[head].at - rest[neck].at);
                        let off = b.end - a - l * ((b.end - a).dot(l) / l.length_squared()).clamp(-0.5, 1.0);
                        let back = turned(neck) * Vec3::new(0.0, off.y, off.z).normalize_or(Vec3::NEG_Z);
                        let short = off.with_x(0.0).length().min(0.1) - (p - line.0 - line.1 * t).dot(back);
                        if short > 0.0 {
                            p += back * short;
                        }
                    }
                    // Before the chest or behind the back, as it rests, but for a little.
                    let q = on_chest(p);
                    let side = (b.end.z - rest[neck].at.z).signum();
                    let deep = ((b.end.z - 0.012 * side) - q.z) * side * ((rest[neck].at.y + 0.03 - q.y) / 0.06).clamp(0.0, 1.0);
                    if deep > 0.0 {
                        p += c * Vec3::Z * side * deep;
                    }
                    if let Some(on) = on.get(now_at) {
                        for (share, off) in LIES.iter().zip(off[i]) {
                            if let Some((_, out, there)) = on.nearest(from.lerp(p, *share)).filter(|x| x.2 < off) {
                                p += out * ((off - there) / share);
                            }
                        }
                    }
                }
                // It bends only so far from how it lies on the head, or its locks would turn inside out.
                let (lies, now_to) = ((h * way) / long, (p - from).normalize_or(aim / long));
                let (bent, most) = (lies.angle_between(now_to), (if sheet { [1.25, 1.4, 1.5] } else if strands_real { [1.0, 1.25, 1.4] } else { [0.6, 0.85, 1.05] })[k] * loose.sqrt());
                let to_way = if bent > most { Quat::from_axis_angle(lies.cross(now_to).normalize_or(Vec3::X), most) * lies } else { now_to };
                // Nor does it snap over from one moment to the next.
                let to_way = match lay.get(i) {
                    Some(l) if (h * *l).angle_between(to_way) > 0.2 => { let l = h * *l; Quat::from_axis_angle(l.cross(to_way).normalize_or(Vec3::X), 0.2) * l }
                    _ => to_way,
                };
                lies_now.push(h.inverse() * to_way);
                p = from + to_way * long;
                if !aimed.is_empty() {
                    speed[i] = (p - was) / dt;
                }
                now[i] = p;
                let q = (Quat::from_rotation_arc((h * way).normalize_or(Vec3::NEG_Y), (p - from).normalize_or(Vec3::NEG_Y)) * h * b.turn).normalize();
                frames.push(q);
            }
            (at, aimed, lay) = (now, to, lies_now);
            if step >= before {
                out.push(strands.iter().zip(&frames).map(|(b, q)| (b.parent.checked_sub(own).map_or(w[head].1, |p| frames[p]).inverse() * *q).normalize()).collect());
            }
        }
        if loops {
            come_round(&mut out);
        }
        out
    }
}

/// Have the end of a clip that goes round be its beginning.
fn come_round(out: &mut Turns) {
    let n = out.len();
    // The last little of what is left between its end and its beginning.
    let first: Vec<Quat> = out[0].clone();
    let last: Vec<Quat> = out[n - 1].clone();
    let run = (n / 4).max(1);
    for i in 0..=run {
        let k = smooth(0.0, 1.0, i as f32 / run as f32);
        for (b, q) in out[n - 1 - run + i].iter_mut().enumerate() {
            *q = (Quat::IDENTITY.slerp(first[b] * last[b].inverse(), k) * *q).normalize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Settings, Wear};

    fn waves(s: Settings) -> Human {
        let mut h = Human::new(s);
        h.dress(&Wear::default().with("hair", "base_waves"));
        h
    }

    fn named(clips: &Clips, name: &str) -> (usize, f32) {
        let list = clips.list();
        let i = list.iter().position(|c| c.0 == name).unwrap();
        (i, list[i].1)
    }

    /// Long hair has bones of its own, under the head, which leave it as it was grown; other hair
    /// has none, nor does a character who took it off.
    #[test]
    fn only_long_hair_has_bones() {
        let mut h = waves(Settings::default());
        let own = Body::get().joints.len();
        assert_eq!((h.strands.len(), h.model.nodes.len(), h.model.skins[0].inverse_bind.len()), (18, node_of(own + 18), own + 18));
        let i = 1 + h.slots().position(|s| s == "hair").unwrap();
        let prim = h.model.meshes[0].prims[i].clone();
        assert!(prim.weights.as_ref().unwrap().iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-4 && w.min_element() >= 0.0));
        assert!(prim.joints.as_ref().unwrap().iter().flatten().all(|j| (*j as usize) < own + 18));
        let part = &h.pose(None);
        assert!(prim.positions.iter().all(|p| part.pos.iter().any(|q| p.distance(*q) < 1e-4)));
        h.dress(&Wear::default().with("hair", "base_bob"));
        assert_eq!((h.strands.len(), h.model.nodes.len(), h.model.skins[0].joints.len()), (0, node_of(own), own));
        assert!(h.model.nodes.iter().all(|n| n.children.iter().all(|c| *c < node_of(own))));
    }

    /// Hair to the jaw goes with the steps and doesn't wag: next to still when they stand, a
    /// little in a walk, more in a run, and all of a lock the same way at once.
    #[test]
    fn short_locks_dont_wag() {
        for id in [crate::grown::SWEPT, "base_bob"] {
            let mut h = Human::new(Settings::default().with("cut_real", 1.0));
            h.dress(&Wear::default().with("hair", id));
            let clips = Clips::built_in();
            // How far the end of a front lock goes back and forth, degrees, and how often it turns.
            let sways = |name: &str| {
                let (clip, long) = named(&clips, name);
                let turns = h.turns(&clips, clip, long, None);
                let head = h.rest()[h.strands[0].parent].turn;
                let way = |t: &[Quat], k: usize| { let v = t[..=k].iter().fold(head, |q, t| q * *t) * Vec3::Y; v.z.atan2(-v.y).to_degrees() };
                let [root, end] = [0, LONG - 1].map(|k| turns.iter().map(|t| way(t, k)).collect::<Vec<f32>>());
                let span = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min);
                let apart = root.windows(2).zip(end.windows(2)).filter(|(a, b)| (a[1] - a[0]) * (b[1] - b[0]) < -1e-3).count();
                assert_eq!(apart, 0, "{id} {name}: its root goes one way and its end the other");
                (span(&end), end.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count())
            };
            let [idle, walk, jog] = ["Idle", "Walk", "Jog"].map(sways);
            assert!(idle.0 < 3.0 && walk.0 < 6.0 && walk.0 > 0.8 && jog.0 > walk.0 && jog.0 < 14.0, "{id}: {idle:?} {walk:?} {jog:?}");
            // Two steps, there and back for each, and a little over.
            assert!(walk.1 <= 8, "{id}: turns {} times in two steps", walk.1);
        }
    }

    /// Locks to the jaw trail and bounce, and never curl up: no part of one turns
    /// far from how it lies on the head. What meets them is as fast as they go.
    #[test]
    fn short_locks_keep_their_shape() {
        let mut h = Human::new(Settings::default().with("cut_real", 1.0).with("front_variety", 1.0).with("full_sides", 1.0));
        h.dress(&Wear::default().with("hair", crate::grown::SWEPT));
        let clips = Clips::built_in();
        assert_eq!(h.strands.len(), CHAINS.len() * LONG);
        for name in ["Walk", "Sprint", "Dance", "Shake the head", "Jump"] {
            let (clip, long) = named(&clips, name);
            for turns in h.turns(&clips, clip, long, None).iter() {
                for (c, chain) in h.strands.chunks(LONG).enumerate() {
                    let mut q = h.rest()[chain[0].parent].turn;
                    let head = q * h.rest()[chain[0].parent].turn.inverse();
                    for (k, b) in chain.iter().enumerate() {
                        q *= turns[c * LONG + k];
                        let bent = (q * Vec3::Y).angle_between(head * (b.end - b.at));
                        assert!(turns[c * LONG + k].is_finite() && bent < [0.2, 0.3, 0.4][k], "{name}: {} bends {bent}", b.name);
                    }
                }
            }
        }
        let worlds = |name: &str| { let (clip, long) = named(&clips, name); let n = (long * FPS) as usize; (0..=n).map(|i| h.world(&clips.pose(&h, clip, long * i as f32 / n as f32))).collect::<Vec<_>>() };
        let [still, walk, run] = ["Idle", "Walk", "Sprint"].map(|n| -h.air(&worlds(n), 1.0 / FPS).z);
        assert!(still.abs() < 0.2 && walk > 0.5 && run > walk + 2.0, "{still} {walk} {run}");
    }

    /// In every clip there is it swings without turning inside out, comes round where the clip
    /// does, and what lies on the back stays off the neck and the chest.
    #[test]
    fn it_swings_and_stays_whole() {
        let clips = Clips::built_in();
        let h = waves(Settings::default());
        let own = h.rest().len();
        let mut most = 0.0f32;
        for (i, (name, long)) in clips.list().iter().enumerate() {
            let turns = h.turns(&clips, i, *long, None);
            for frame in turns.iter() {
                for (b, q) in frame.iter().enumerate() {
                    assert!(q.is_finite() && q.is_normalized(), "{name}");
                    let bent = q.angle_between(h.model.nodes[node_of(own + b)].rotation);
                    assert!(bent < 2.0, "{name}: {} bent {bent}", h.strands[b].name);
                    most = most.max(bent);
                }
            }
            for (a, b) in turns.iter().zip(&turns[1..]) {
                let fast = a.iter().zip(b).map(|(a, b)| a.angle_between(*b)).fold(0.0, f32::max);
                assert!(fast < 0.5, "{name} jumps {fast}");
            }
            if name == "Walk" || name == "Jog" {
                let off = turns[0].iter().zip(&turns[turns.len() - 1]).map(|(a, b)| a.angle_between(*b)).fold(0.0, f32::max);
                assert!(off < 0.02, "{name} doesn't come round: {off}");
            }
        }
        assert!(most > 0.3, "it hardly moves: {most}");
    }

    /// Looser, it swings more.
    #[test]
    fn a_slider_says_how_much() {
        let clips = Clips::built_in();
        let (jog, long) = named(&clips, "Jog");
        let much = |v: f32| {
            let h = waves(Settings::default().with("cut_swing", v));
            let turns = h.turns(&clips, jog, long, None);
            (0..h.strands.len()).map(|b| turns.iter().map(|f| f[b].angle_between(turns[0][b])).fold(0.0, f32::max)).sum::<f32>()
        };
        let [stiff, usual, loose] = [-1.0, 0.0, 1.0].map(much);
        assert!(stiff < usual && usual < loose, "{stiff} {usual} {loose}");
    }

    /// Hair to the jaw swings too, shaved on one side or not, and none grows on the shaved side.
    #[test]
    fn a_side_cut_swings() {
        let clips = Clips::built_in();
        let mut h = Human::new(Settings::default().with("masculine", 0.0).with("cut_real", 1.0).with("cut_shave", -1.0).with("cut_sweep", 0.8));
        h.dress(&Wear::default().with("hair", "base_bob").with("top", "base_top"));
        let at = 1 + h.slots().position(|s| s == "hair").unwrap();
        let from: usize = h.model.meshes[0].prims[..at].iter().map(|p| p.positions.len()).sum();
        let hair = from..from + h.model.meshes[0].prims[at].positions.len();
        let rest = h.pose(None);
        // Above the ear on their right, the head is bare; on their left it isn't.
        let mid = h.rest()[h.joint("mixamorig:Head").unwrap()].at;
        let beside = |x: f32| hair.clone().filter(|i| { let p = rest.pos[*i]; p.x * x > 0.06 && p.y < mid.y + 0.09 && p.z.abs() < mid.z.abs() + 0.05 }).count();
        assert!(beside(1.0) > 100 && beside(-1.0) < 40, "{} {}", beside(1.0), beside(-1.0));
        let (clip, long) = named(&clips, "Sprint");
        let turns = h.turns(&clips, clip, long, None);
        assert!(turns.iter().flatten().all(|q| q.is_finite() && q.is_normalized()));
        assert!((1..turns.len()).any(|i| turns[0].iter().zip(&turns[i]).any(|(a, b)| a.angle_between(*b) > 0.02)));
        for f in 0..6 {
            let s = h.pose(Some((&clips, clip, long * f as f32 / 6.0)));
            assert!(hair.clone().all(|i| s.pos[i].is_finite()));
        }
    }

    /// Running bent forward, hair of single strands goes over the shoulders, not into the shirt.
    #[test]
    fn it_stays_out_of_the_shirt_in_a_run() {
        let clips = Clips::built_in();
        let mut h = Human::new(Settings::default().with("masculine", 0.0).with("cut_real", 1.0));
        h.dress(&Wear::default().with("hair", "base_waves").with("top", "base_top"));
        let slot = |n: &str| 1 + h.slots().position(|s| s == n).unwrap();
        let prims = &h.model.meshes[0].prims;
        let of = |i: usize| { let from = prims[..i].iter().map(|p| p.positions.len()).sum::<usize>(); from..from + prims[i].positions.len() };
        let (hair, top) = (of(slot("hair")), of(slot("top")));
        for (name, most) in [("Idle", 0.002), ("Jog", 0.015), ("Sprint", 0.015)] {
            let (clip, long) = named(&clips, name);
            let (mut inside, mut all) = (0, 0);
            for f in 0..8 {
                let s = h.pose(Some((&clips, clip, long * f as f32 / 8.0)));
                let mut on = Under::default();
                on.add(s.tris.iter().map(|t| t.map(|i| i as usize)).filter(|t| t.iter().all(|i| top.contains(i))).map(|t| (t.map(|i| s.pos[i]), t.map(|i| s.nrm[i]))));
                // A centimetre in or more.
                inside += hair.clone().filter_map(|i| on.nearest(s.pos[i])).filter(|n| n.2 < -0.01).count();
                all += hair.len();
            }
            assert!((inside as f32) < all as f32 * most, "{name}: {inside} of {all}");
        }
    }

    /// Asked to, hair to the jaw swings further, the undercut's solid locks too; it comes round
    /// where the clip does and doesn't jump, and set back it is as it was.
    #[test]
    fn short_hair_swings_when_asked() {
        let clips = Clips::built_in();
        let settings = |v: f32| Settings::default().with("masculine", 0.0).with("cut_real", 1.0).with("lock_separation", 0.3).with("full_sides", 1.0).with("front_variety", 1.0).with("hair_swing", v);
        for id in [crate::grown::SWEPT, "base_undercut"] {
            let mut h = Human::new(settings(0.0));
            h.dress(&Wear::default().with("hair", id).with("outer", "base_jacket"));
            assert_eq!(h.strands.len(), if id == "base_undercut" { 0 } else { 18 }, "{id}");
            let walk = |h: &Human| { let (clip, long) = named(&clips, "Walk"); h.turns(&clips, clip, long, None) };
            let much = |t: &Turns| (0..t[0].len()).map(|b| t.iter().map(|f| f[b].angle_between(t[0][b])).fold(0.0, f32::max)).sum::<f32>();
            let still = much(&walk(&h));
            h.set(settings(1.0));
            assert_eq!(h.strands.len(), 18, "{id}");
            let t = walk(&h);
            assert!(much(&t) > still * 1.5 + 0.1, "{id}: {} {still}", much(&t));
            assert!(t[0].iter().zip(&t[t.len() - 1]).all(|(a, b)| a.angle_between(*b) < 0.02), "{id} doesn't come round");
            for name in ["Walk", "Sprint", "Idle, relaxed", "Shake the head"] {
                let (clip, long) = named(&clips, name);
                let t = h.turns(&clips, clip, long, None);
                let fast = t.windows(2).flat_map(|w| w[0].iter().zip(&w[1]).map(|(a, b)| a.angle_between(*b)).collect::<Vec<_>>()).fold(0.0, f32::max);
                assert!(t.iter().flatten().all(|q| q.is_finite() && q.is_normalized()) && fast < 0.12, "{id} {name} jumps {fast}");
            }
            h.set(settings(0.0));
            assert_eq!(h.strands.len(), if id == "base_undercut" { 0 } else { 18 }, "{id}");
        }
    }

    /// A file for an engine has the bones, and their turns in each animation.
    #[test]
    fn a_file_has_its_bones() {
        let clips = Clips::built_in();
        let (walk, _) = named(&clips, "Walk");
        let mut h = waves(Settings::default());
        let o = crate::export::Options { triangles: None, texture: 256, clips: vec![walk], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true };
        let m = crate::export::model(&mut h, &clips, None, &o);
        let of: Vec<usize> = (0..m.nodes.len()).filter(|n| m.nodes[*n].name.starts_with("Hair_")).collect();
        assert_eq!(of.len(), 18);
        assert!(of.iter().all(|n| m.skins[0].joints.contains(n) && m.animations[0].channels.iter().any(|c| c.node == *n)));
        let moving = m.animations[0].channels.iter().filter(|c| of.contains(&c.node) && c.times.len() > 1).count();
        assert!(moving > 12, "{moving}");
    }
}
