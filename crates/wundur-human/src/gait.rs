//! Steps made calmer: a clip that walks or runs, gone through again with its feet going less far
//! and less high, and its legs bent to where they are then. A foot that stands on the floor in the
//! clip stands on it after, for all of it goes the same share of the way.
//!
//! It is done on the clip's own skeleton as it is read, so it fits any body as the clip did.

use wundur_render::glam::{Quat, Vec3};
use wundur_render::gltf::{Animation, Model, Path3};

/// How a clip's steps are to be, next to how they were.
pub(crate) struct Steps {
    pub clip: &'static str,
    /// What it is called as it was: that stays there too.
    pub before: Option<&'static str>,
    /// How long it takes, seconds.
    pub takes: f32,
    /// How far the feet go, how high, and how far the hips go up and down: shares of what they did.
    pub far: f32,
    pub high: f32,
    pub bob: f32,
    /// How much of how the feet tip is left, and how much further behind the hips they go, metres.
    pub tip: f32,
    pub behind: f32,
    /// How much of what the hips, the back and the arms do is left.
    pub sway: f32,
    /// How far the back comes up from how it leans, and the head from how it hangs then,
    /// degrees.
    pub upright: f32,
    pub head: f32,
    /// How far the elbows come in to the sides, degrees.
    pub elbows: f32,
}

/// Those that come with Wundur and are done so.
pub(crate) const STEPS: [Steps; 9] = [
    Steps { clip: "Walk", before: Some("Walk, high knees"), takes: 1.03, far: 1.05, high: 0.3, bob: 0.75, tip: 0.8, behind: 0.02, sway: 0.9, upright: 0.0, head: 12.0, elbows: 0.0 },
    Steps { clip: "Walk, formal", before: None, takes: 1.03, far: 1.05, high: 0.3, bob: 0.75, tip: 0.8, behind: 0.02, sway: 1.0, upright: 0.0, head: 10.0, elbows: 0.0 },
    Steps { clip: "Jog", before: Some("Jog, high knees"), takes: 0.72, far: 0.57, high: 0.6, bob: 0.36, tip: 0.75, behind: 0.12, sway: 0.75, upright: 7.0, head: 8.0, elbows: 16.0 },
    Steps { clip: "Sprint", before: Some("Sprint, bounding"), takes: 0.55, far: 0.95, high: 0.9, bob: 0.38, tip: 0.9, behind: 0.06, sway: 0.85, upright: 14.0, head: 6.0, elbows: 6.0 },
    Steps { clip: "Walk, carrying", before: Some("Walk, carrying a lot"), takes: 1.6, far: 1.0, high: 0.6, bob: 0.45, tip: 1.0, behind: 0.0, sway: 1.0, upright: -9.0, head: -9.0, elbows: 0.0 },
    // These only look where they go.
    Steps { clip: "Crouch walk", before: None, takes: 2.0, far: 1.0, high: 1.0, bob: 1.0, tip: 1.0, behind: 0.0, sway: 1.0, upright: 6.0, head: 24.0, elbows: 0.0 },
    Steps { clip: "Zombie walk", before: None, takes: 1.33, far: 1.0, high: 1.0, bob: 1.0, tip: 1.0, behind: 0.0, sway: 1.0, upright: 8.0, head: 30.0, elbows: 0.0 },
    Steps { clip: "Zombie idle", before: None, takes: 1.33, far: 1.0, high: 1.0, bob: 1.0, tip: 1.0, behind: 0.0, sway: 1.0, upright: 8.0, head: 30.0, elbows: 0.0 },
    Steps { clip: "Zombie attack", before: None, takes: 1.8, far: 1.0, high: 1.0, bob: 1.0, tip: 1.0, behind: 0.0, sway: 1.0, upright: 8.0, head: 30.0, elbows: 0.0 },
];

/// The least there is between the shin and the foot, degrees, from the knee to the ball of it.
const ANKLE: f32 = 93.0;

/// How far under where it rests the ball of a foot goes at most, metres: some clips press it into
/// the floor.
const DEEP: f32 = 0.012;

type At = Vec<(Vec3, Quat)>;

/// `of` as `steps` says, on its skeleton.
pub(crate) fn calmer(model: &Model, of: &Animation, steps: &Steps, find: impl Fn(&str) -> Option<usize>) -> Option<Animation> {
    let nodes = &model.nodes;
    let mut parent = vec![None; nodes.len()];
    nodes.iter().enumerate().for_each(|(i, n)| n.children.iter().for_each(|c| parent[*c] = Some(i)));
    // Parents before children.
    let mut order: Vec<usize> = (0..nodes.len()).filter(|i| parent[*i].is_none()).collect();
    let mut k = 0;
    while k < order.len() {
        order.extend(&nodes[order[k]].children);
        k += 1;
    }
    let turns: Vec<Option<usize>> = (0..nodes.len()).map(|n| of.channels.iter().position(|c| c.node == n && c.path == Path3::Rotation)).collect();
    let hips = find("Hips")?;
    let moves = of.channels.iter().position(|c| c.node == hips && c.path == Path3::Translation)?;
    let frames = of.channels[moves].times.len();
    let quat = |c: usize, f: usize| Quat::from_slice(&of.channels[c].values[f * 4..f * 4 + 4]).normalize();
    let world = |own: &[(Vec3, Quat)]| {
        let mut w: At = vec![(Vec3::ZERO, Quat::IDENTITY); nodes.len()];
        for &n in &order {
            let (at, turn) = parent[n].map_or((Vec3::ZERO, Quat::IDENTITY), |p| w[p]);
            w[n] = (at + turn * own[n].0, (turn * own[n].1).normalize());
        }
        w
    };
    let still: At = nodes.iter().map(|n| (n.translation, n.rotation)).collect();
    let rest = world(&still);
    let was: Vec<At> = (0..frames).map(|f| (0..nodes.len()).map(|n| {
        let at = if n == hips { Vec3::from_slice(&of.channels[moves].values[f * 3..f * 3 + 3]) } else { nodes[n].translation };
        (at, turns[n].map_or(nodes[n].rotation, |c| quat(c, f)))
    }).collect()).collect();
    let before: Vec<At> = was.iter().map(|o| world(o)).collect();
    // The last frame of one that goes round is its first.
    let whole = (frames - 1).max(1);
    let legs = [["LeftUpLeg", "LeftLeg", "LeftFoot", "LeftToeBase"], ["RightUpLeg", "RightLeg", "RightFoot", "RightToeBase"]].map(|l| l.map(&find));
    let legs: Vec<[usize; 4]> = legs.into_iter().filter_map(|[a, b, c, d]| Some([a?, b?, c?, d?])).collect();
    // What sways less: each towards how it is on the whole.
    let calm: Vec<(usize, Quat)> = ["Hips", "Spine", "Spine1", "Spine2", "LeftShoulder", "RightShoulder", "LeftArm", "RightArm"].iter().filter_map(|n| find(n)).map(|n| {
        let first = was[0][n].1;
        let sum = was[..whole].iter().map(|o| if o[n].1.dot(first) < 0.0 { -o[n].1 } else { o[n].1 }).fold(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), |a, b| a + b);
        (n, sum.normalize())
    }).collect();
    let mean = |g: &dyn Fn(&At) -> Vec3| before[..whole].iter().map(g).sum::<Vec3>() / whole as f32;
    let (seat, above) = (mean(&|w| w[hips].0), [find("Neck"), find("Head")]);
    // Where the ball of each foot goes, from under the hips.
    let balls: Vec<Vec<(Vec3, Quat)>> = legs.iter().map(|l| before.iter().map(|w| {
        let p = w[l[3]].0;
        let floor = rest[l[3]].0.y;
        let turn = w[l[2]].1 * rest[l[2]].1.inverse();
        let to = Vec3::new(p.x, floor + if p.y > floor { (p.y - floor) * steps.high } else { (p.y - floor).max(-DEEP) }, seat.z + (p.z - seat.z) * steps.far - steps.behind);
        (to, Quat::IDENTITY.slerp(turn, steps.tip))
    }).collect()).collect();
    let ankle = |l: &[usize; 4], b: &(Vec3, Quat)| b.0 - b.1 * (rest[l[3]].0 - rest[l[2]].0);
    // The body as it sways now, its hips where they were but for how high.
    let mut own = was.clone();
    for o in &mut own {
        calm.iter().for_each(|(n, m)| o[*n].1 = m.slerp(if o[*n].1.dot(*m) < 0.0 { -o[*n].1 } else { o[*n].1 }, steps.sway));
    }
    let into = parent[hips].map_or((Vec3::ZERO, Quat::IDENTITY), |p| rest[p]);
    let place = |o: &mut At, to: Vec3| o[hips].0 = into.1.inverse() * (to - into.0);
    let high = |f: usize, down: f32| { let p = before[f][hips].0; Vec3::new(p.x, seat.y + (p.y - seat.y) * steps.bob - down, seat.z + (p.z - seat.z) * steps.far.min(1.0)) };
    // As high as they can be with no leg pulled straighter than in the clip.
    let long = |l: &[usize; 4]| rest[l[0]].0.distance(rest[l[1]].0) + rest[l[1]].0.distance(rest[l[2]].0);
    let straight = before.iter().flat_map(|w| legs.iter().map(|l| w[l[0]].0.distance(w[l[2]].0) / long(l)).collect::<Vec<_>>()).fold(0.0, f32::max).min(0.985);
    let mut down = -0.12;
    // They don't go down for it, or the knees would stay bent: a heel comes up instead.
    while down < 0.008 {
        let most = (0..frames).flat_map(|f| {
            let mut o = own[f].clone();
            place(&mut o, high(f, down));
            let w = world(&o);
            legs.iter().zip(&balls).map(|(l, b)| w[l[0]].0.distance(ankle(l, &b[f])) / long(l)).collect::<Vec<_>>()
        }).fold(0.0, f32::max);
        if most <= straight {
            break;
        }
        down += 0.004;
    }
    for (f, o) in own.iter_mut().enumerate() {
        place(o, high(f, down));
        let up = |o: &mut At, of: &[Option<usize>], by: f32| {
            let of: Vec<usize> = of.iter().copied().flatten().collect();
            for n in &of {
                let w = world(o);
                let on = parent[*n].map_or(Quat::IDENTITY, |p| w[p].1);
                let up = Quat::from_rotation_x(-(by / of.len() as f32).to_radians());
                o[*n].1 = (on.inverse() * up * on * o[*n].1).normalize();
            }
        };
        if steps.upright != 0.0 {
            up(o, &["Spine", "Spine1", "Spine2"].map(&find), steps.upright);
        }
        let w = world(o);
        for (l, b) in legs.iter().zip(&balls) {
            let [thigh, knee, foot, _] = *l;
            let from = w[thigh].0;
            let (a, c) = (rest[thigh].0.distance(rest[knee].0), rest[knee].0.distance(rest[foot].0));
            // Out of reach, the foot tips further over its ball, behind.
            let mut foot_at = b[f];
            for _ in 0..60 {
                if from.distance(ankle(l, &foot_at)) <= (a + c) * straight || foot_at.0.z > from.z {
                    break;
                }
                foot_at.1 = Quat::from_rotation_x(0.015) * foot_at.1;
            }
            let to = ankle(l, &foot_at);
            let way = to - from;
            let d = way.length().clamp((a - c).abs() + 1e-3, (a + c) * 0.999);
            let way = way.normalize_or(Vec3::NEG_Y);
            // The knee goes out the way it did.
            let old = &before[f];
            let line = (old[foot].0 - old[thigh].0).normalize_or(Vec3::NEG_Y);
            let out = old[knee].0 - old[thigh].0;
            let out = Quat::from_rotation_arc(line, way) * (out - line * out.dot(line));
            // Next to straight it has no way of its own: forward.
            let out = out.normalize_or(Vec3::Z).lerp(Vec3::Z, (1.0 - out.length() / (0.12 * a)).clamp(0.0, 0.8));
            let out = (out - way * out.dot(way)).normalize_or(Vec3::Z);
            let along = (a * a + d * d - c * c) / (2.0 * d);
            let at = from + way * along + out * (a * a - along * along).max(0.0).sqrt();
            let turn = |was: Vec3, is: Vec3, q: Quat| (Quat::from_rotation_arc(was.normalize_or(Vec3::NEG_Y), is.normalize_or(Vec3::NEG_Y)) * q).normalize();
            let thigh_now = turn(old[knee].0 - old[thigh].0, at - from, old[thigh].1);
            let shin_now = turn(old[foot].0 - old[knee].0, from + way * d - at, old[knee].1);
            // An ankle bends up only so far: past that the toes come down, as they do in the air.
            let toes = foot_at.1 * (rest[l[3]].0 - rest[foot].0);
            let shin = at - (from + way * d);
            let bent = shin.angle_between(toes).to_degrees();
            let open = ANKLE + 3.0 * ((bent - ANKLE) / 3.0).exp().ln_1p() - bent;
            let down = Quat::from_axis_angle(shin.cross(toes).normalize_or(Vec3::X), open.max(0.0).to_radians());
            let foot_now = (down * foot_at.1 * rest[foot].1).normalize();
            let above = parent[thigh].map_or(Quat::IDENTITY, |p| w[p].1);
            o[thigh].1 = (above.inverse() * thigh_now).normalize();
            o[knee].1 = (thigh_now.inverse() * shin_now).normalize();
            o[foot].1 = (shin_now.inverse() * foot_now).normalize();
        }
        // Each upper arm turns in about the way the body faces.
        for (n, side) in [("LeftArm", -1.0f32), ("RightArm", 1.0)].into_iter().filter_map(|(n, s)| Some((find(n)?, s))) {
            let on = parent[n].map_or(Quat::IDENTITY, |p| w[p].1);
            let inward = Quat::from_rotation_z(side * steps.elbows.to_radians());
            o[n].1 = (on.inverse() * inward * on * o[n].1).normalize();
        }
        // The neck and the head share it, about the body's own side to side: a head that hangs comes
        // up as far as level at most.
        let face = above[1].map_or(Vec3::Z, |n| w[n].1 * rest[n].1.inverse() * Vec3::Z);
        let hangs = (-face.y).atan2(face.z.max(0.0)).to_degrees();
        let lift = if steps.head > 0.0 { steps.head.min(hangs.max(0.0)) } else { steps.head };
        for n in above.into_iter().flatten() {
            let on = parent[n].map_or(Quat::IDENTITY, |p| w[p].1);
            let up = Quat::from_rotation_x(-(lift * 0.5).to_radians());
            o[n].1 = (on.inverse() * up * on * o[n].1).normalize();
        }
    }
    let mut out = of.clone();
    let rate = steps.takes / of.duration.max(1e-3);
    out.duration = steps.takes;
    out.channels.iter_mut().for_each(|c| c.times.iter_mut().for_each(|t| *t *= rate));
    for (f, o) in own.iter().enumerate() {
        for (n, c) in turns.iter().enumerate().filter_map(|(n, c)| Some((n, (*c)?))) {
            out.channels[c].values[f * 4..f * 4 + 4].copy_from_slice(&o[n].1.to_array());
        }
        out.channels[moves].values[f * 3..f * 3 + 3].copy_from_slice(&o[hips].0.to_array());
    }
    // One way round from each to the next.
    for c in turns.iter().flatten() {
        let v = &mut out.channels[*c].values;
        for f in 1..frames {
            let same = (0..4).map(|k| v[f * 4 + k] * v[f * 4 - 4 + k]).sum::<f32>();
            if same < 0.0 {
                (0..4).for_each(|k| v[f * 4 + k] = -v[f * 4 + k]);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::Clips;
    use crate::{Human, Settings};

    fn named(clips: &Clips, name: &str) -> usize {
        clips.list().iter().position(|c| c.0 == name).unwrap_or_else(|| panic!("{name}"))
    }

    fn bodies() -> [Human; 3] {
        [Settings::default(), Settings::default().with("height", 0.9).with("gender", 1.0), Settings::default().with("height", 0.1).with("weight", 1.0)].map(Human::new)
    }

    #[test]
    fn a_walk_and_a_jog_lift_the_knees_as_people_do() {
        let clips = Clips::built_in();
        for h in bodies() {
            let most = |clip: &str, k: usize| h.gait(&clips, named(&clips, clip), 48).iter().map(|m| m[k]).fold(f32::MIN, f32::max);
            for (clip, thigh, knee) in [("Walk", 25.0..42.0, 55.0..75.0), ("Walk, formal", 25.0..42.0, 55.0..75.0), ("Jog", 38.0..50.0, 85.0..112.0)] {
                assert!(thigh.contains(&most(clip, 0)), "{clip}: thigh {}", most(clip, 0));
                assert!(knee.contains(&most(clip, 1)), "{clip}: knee {}", most(clip, 1));
                assert!(most(clip, 3) < 12.0, "{clip}: head {}", most(clip, 3));
            }
            // A sprint pushes off far behind, and neither it nor a load bounces.
            let g = |clip: &str| h.gait(&clips, named(&clips, clip), 48);
            let bob = |clip: &str| { let g = g(clip); g.iter().map(|m| m[4]).fold(f32::MIN, f32::max) - g.iter().map(|m| m[4]).fold(f32::MAX, f32::min) };
            assert!((55.0..80.0).contains(&most("Sprint", 0)) && (30.0..50.0).contains(&-g("Sprint").iter().map(|m| m[0]).fold(f32::MAX, f32::min)));
            assert!(bob("Sprint") < 0.09 && bob("Sprint, bounding") > 0.13 && bob("Walk, carrying") < 0.08, "{} {}", bob("Sprint"), bob("Walk, carrying"));
            // They look where they go.
            for clip in ["Sprint", "Walk, carrying", "Crouch walk", "Zombie idle", "Zombie walk"] {
                let looks = g(clip).iter().map(|m| m[3]).sum::<f32>() / 48.0;
                assert!(looks.abs() < 22.0, "{clip}: {looks} down");
            }
            // As they were, they are still there.
            assert!(most("Walk, high knees", 0) > most("Walk", 0) + 6.0 && most("Jog, high knees", 0) > 65.0);
        }
    }

    #[test]
    fn they_come_round_and_keep_out_of_the_floor() {
        let clips = Clips::built_in();
        for h in bodies() {
            let joint = |n: &str| h.joint(&format!("mixamorig:{n}")).unwrap();
            let (toes, legs) = (["LeftToeBase", "RightToeBase"].map(joint), ["LeftLeg", "RightLeg", "LeftFoot", "RightFoot"].map(joint));
            for s in &STEPS {
                let i = named(&clips, s.clip);
                let long = clips.list()[i].1;
                assert!((long - s.takes).abs() < 0.02, "{}: {long}", s.clip);
                // As it is shown and written: with its feet put on the floor for this body.
                let fitted = h.fit_clip(&clips, i, None);
                let at = |t: f32| h.world(&h.fitted(&clips, i, t, &fitted));
                let gap = at(0.0).iter().zip(&at(long)).map(|(a, b)| a.0.distance(b.0)).fold(0.0, f32::max);
                assert!(gap < 0.02, "{} jumps {gap} where it comes round", s.clip);
                let mut last = at(0.0);
                for k in 1..=120 {
                    let now = at(long * k as f32 / 120.0);
                    for j in toes {
                        let under = h.rest()[j].at.y - now[j].0.y;
                        // Between two frames as it pushes off, a sprinter's goes a little deeper.
                        assert!(under < if s.clip == "Sprint" { 0.035 } else { 0.025 }, "{}: a toe is {under} under the floor", s.clip);
                    }
                    for j in legs {
                        let fast = now[j].0.distance(last[j].0) / (long / 120.0);
                        assert!(fast < if s.clip == "Sprint" { 24.0 } else { 12.0 }, "{}: a leg jumps, {fast} m/s", s.clip);
                    }
                    last = now;
                }
            }
        }
    }
}
