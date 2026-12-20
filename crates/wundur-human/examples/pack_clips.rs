//! `cargo run -p wundur-human --release --example pack_clips -- <UAL1_Standard.glb> <out dir>`:
//! makes `clips.bin` (read by `src/clips.rs`) from the free part of Quaternius's Universal
//! Animation Library (CC0, https://quaternius.com/packs/universalanimationlibrary.html), and
//! three made here: a reach overhead from its idle, a relaxed idle, and upright sitting from
//! its sitting. Its hands are fists wherever nobody set them: those are let go (see `loose`).

use std::io::Write;
use std::path::Path;

use serde_json::json;
use wundur_render::glam::{Mat4, Quat, Vec3};
use wundur_render::gltf;
use wundur_render::pose::world_at;

const FPS: f32 = 30.0;

/// Its name there, and here.
const LIST: [(&str, &str); 43] = [
    ("Idle_Loop", "Idle"),
    ("Walk_Loop", "Walk"),
    ("Walk_Formal_Loop", "Walk, formal"),
    ("Jog_Fwd_Loop", "Jog"),
    ("Sprint_Loop", "Sprint"),
    ("Crouch_Idle_Loop", "Crouch"),
    ("Crouch_Fwd_Loop", "Crouch walk"),
    ("Sitting_Enter", "Sit down"),
    ("Sitting_Idle_Loop", "Sitting"),
    ("Sitting_Talking_Loop", "Sitting, talking"),
    ("Sitting_Exit", "Get up"),
    ("Interact", "Interact"),
    ("PickUp_Table", "Pick up"),
    ("Push_Loop", "Push"),
    ("Fixing_Kneeling", "Kneel and fix"),
    ("Idle_Talking_Loop", "Talking"),
    ("Dance_Loop", "Dance"),
    ("Jump_Start", "Jump"),
    ("Jump_Loop", "In the air"),
    ("Jump_Land", "Land"),
    ("Roll", "Roll"),
    ("Swim_Idle_Loop", "Tread water"),
    ("Swim_Fwd_Loop", "Swim"),
    ("Driving_Loop", "Drive"),
    ("Idle_Torch_Loop", "Hold a torch"),
    ("Punch_Jab", "Jab"),
    ("Punch_Cross", "Cross punch"),
    ("Hit_Chest", "Hit in the chest"),
    ("Hit_Head", "Hit in the head"),
    ("Death01", "Fall dead"),
    ("Sword_Idle", "Sword idle"),
    ("Sword_Attack", "Sword attack"),
    ("Pistol_Idle_Loop", "Pistol idle"),
    ("Pistol_Aim_Neutral", "Pistol aim"),
    ("Pistol_Aim_Up", "Pistol aim up"),
    ("Pistol_Aim_Down", "Pistol aim down"),
    ("Pistol_Shoot", "Pistol shoot"),
    ("Pistol_Reload", "Pistol reload"),
    ("Spell_Simple_Enter", "Spell start"),
    ("Spell_Simple_Idle_Loop", "Spell hold"),
    ("Spell_Simple_Shoot", "Spell cast"),
    ("Spell_Simple_Exit", "Spell end"),
    ("A_TPose", "T-pose"),
];

/// How far a middle finger is bent at most in a clip, all its joints together, in degrees: left
/// and right. None: as it was made.
fn loose(clip: &str) -> [Option<f32>; 2] {
    match clip {
        // Fists and grips that are meant, and fingers that say something.
        "Jab" | "Cross punch" | "Hit in the chest" | "Hit in the head" | "Drive" | "Push" | "Talking" | "Sitting, talking" | "T-pose" => [None; 2],
        c if c.starts_with("Pistol") || c.starts_with("Sword") => [None; 2],
        "Hold a torch" => [None, Some(60.0)],
        "Jog" => [Some(110.0); 2],
        "Sprint" => [Some(130.0); 2],
        "Interact" | "Pick up" | "Kneel and fix" => [Some(110.0); 2],
        c if c.starts_with("Spell") => [Some(100.0); 2],
        _ => [Some(60.0); 2],
    }
}

/// Whether a closed hand in a clip is to hit with.
fn fists(clip: &str) -> bool {
    matches!(clip, "Jab" | "Cross punch" | "Hit in the chest" | "Hit in the head")
}

/// Which way a thumb's bones point, of a left hand along X with its palm down: beside the index
/// finger as a hand hangs, and across closed fingers.
const HANGS: [Vec3; 3] = [Vec3::new(0.82, -0.3, 0.49), Vec3::new(0.92, -0.3, 0.25), Vec3::new(0.95, -0.3, -0.02)];
const FIST: [Vec3; 3] = [Vec3::new(0.62, -0.58, 0.53), Vec3::new(0.74, -0.56, -0.37), Vec3::new(0.25, 0.02, -0.97)];

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let m = gltf::load(Path::new(&args[1])).unwrap();
    let skin = &m.skins[0];
    // Every bone but the ends of fingers and toes, parents first.
    let mut parent = vec![None; m.nodes.len()];
    for (i, n) in m.nodes.iter().enumerate() {
        n.children.iter().for_each(|c| parent[*c] = Some(i));
    }
    let mut order: Vec<usize> = vec![];
    let mut stack = vec![skin.joints[0]];
    while let Some(i) = stack.pop() {
        if !m.nodes[i].name.contains("leaf") && skin.joints.contains(&i) {
            order.push(i);
            stack.extend(&m.nodes[i].children);
        }
    }
    let at = |n: usize| order.iter().position(|o| *o == n);
    let named = |n: &str| order.iter().position(|o| m.nodes[*o].name == n).unwrap_or_else(|| panic!("{n}"));
    let up: Vec<Option<usize>> = order.iter().map(|o| parent[*o].and_then(at)).collect();
    // Anything over the first bone stays as it is, in that bone.
    let locals = |world: &[Mat4]| -> Vec<Mat4> { order.iter().zip(&up).map(|(o, p)| p.map_or(world[*o], |p| world[order[p]].inverse() * world[*o])).collect() };
    let hips = named("pelvis");
    // Where the skin was bound.
    let bound: Vec<Mat4> = order.iter().map(|o| skin.inverse_bind[skin.joints.iter().position(|j| j == o).unwrap()].inverse()).collect();
    let facing: Vec<Quat> = bound.iter().map(|b| b.to_scale_rotation_translation().1).collect();
    // Bring a finger some of the way to where each of its bones is turned so in the hand.
    let shape = |l: &mut [Mat4], finger: &str, side: &str, turned: [Quat; 3], much: f32| {
        let mut above = facing[named(&format!("hand_{side}"))];
        for (j, q) in turned.into_iter().enumerate() {
            let i = named(&format!("{finger}_0{}_{side}", j + 1));
            let now = (q * facing[i]).normalize();
            let (_, was, at) = l[i].to_scale_rotation_translation();
            l[i] = Mat4::from_rotation_translation(was.slerp((above.inverse() * now).normalize(), much).normalize(), at);
            above = now;
        }
    };
    // A thumb's bones pointing these ways, on a hand that points along X with its palm down.
    let thumb = |side: &str, ways: [Vec3; 3]| -> [Quat; 3] {
        let at = [1, 2, 3].map(|j| bound[named(&format!("thumb_0{j}_{side}"))].w_axis.truncate());
        let was = [at[1] - at[0], at[2] - at[1], at[2] - at[1]];
        let out = if side == "l" { Vec3::ONE } else { Vec3::new(-1.0, 1.0, 1.0) };
        std::array::from_fn(|j| Quat::from_rotation_arc(was[j].normalize(), (ways[j] * out).normalize()))
    };
    let hands = |clip: &str, l: &mut [Mat4]| {
        for (side, most) in ["l", "r"].into_iter().zip(loose(clip)) {
            let bent = |l: &[Mat4], finger: &str| -> [(usize, Quat, Quat); 3] {
                [1, 2, 3].map(|j| {
                    let i = named(&format!("{finger}_0{j}_{side}"));
                    let flat = (facing[up[i].unwrap()].inverse() * facing[i]).normalize();
                    (i, flat, (flat.inverse() * l[i].to_scale_rotation_translation().1).normalize())
                })
            };
            let total = |b: &[(usize, Quat, Quat); 3]| b.iter().map(|q| q.2.angle_between(Quat::IDENTITY).to_degrees()).sum::<f32>();
            let closed = total(&bent(l, "middle"));
            if fists(clip) {
                // Closed on the palm, with the thumb across the outside.
                let much = smooth(150.0, 220.0, closed);
                let turn = |d: f32| Quat::from_rotation_z(if side == "l" { -d } else { d }.to_radians());
                for finger in ["index", "middle", "ring", "pinky"] {
                    shape(l, finger, side, [86.0, 180.0, 238.0].map(turn), much);
                }
                shape(l, "thumb", side, thumb(side, FIST), much);
            }
            let Some(most) = most else { continue };
            for (finger, k) in [("index", 0.8), ("middle", 1.0), ("ring", 1.1), ("pinky", 1.2)] {
                let b = bent(l, finger);
                let left = (most * k / total(&b).max(1.0)).min(1.0);
                for (i, flat, q) in b {
                    l[i] = Mat4::from_rotation_translation(flat * Quat::IDENTITY.slerp(q, left), l[i].w_axis.truncate());
                }
            }
            shape(l, "thumb", side, thumb(side, HANGS), smooth(60.0, 150.0, closed));
        }
    };
    let mut out: Vec<u8> = vec![];
    let mut clips = vec![];
    let mut put = |name: &str, frames: Vec<Vec<Mat4>>| {
        clips.push((name.to_string(), frames.len()));
        let mut last = vec![Quat::IDENTITY; order.len()];
        for mut f in frames {
            hands(name, &mut f);
            for (l, q) in f.iter().zip(&mut last) {
                let (_, mut r, _) = l.to_scale_rotation_translation();
                if r.dot(*q) < 0.0 {
                    r = -r;
                }
                *q = r;
                r.to_array().iter().for_each(|x| out.extend(((x * 32767.0).round() as i16).to_le_bytes()));
            }
            f[hips].w_axis.truncate().to_array().iter().for_each(|x| out.extend(((x * 10_000.0).round() as i16).to_le_bytes()));
        }
    };
    let sampled = |clip: &str| -> Vec<Vec<Mat4>> {
        let i = m.animations.iter().position(|a| a.name == clip).unwrap_or_else(|| panic!("{clip}"));
        (0..=(m.animations[i].duration * FPS).round() as usize).map(|f| locals(&world_at(&m, i, f as f32 / FPS))).collect()
    };
    let world = |l: &[Mat4]| {
        let mut w = vec![Mat4::IDENTITY; l.len()];
        (0..l.len()).for_each(|i| w[i] = up[i].map_or(Mat4::IDENTITY, |p| w[p]) * l[i]);
        w
    };
    let turn_of = |m: &Mat4| m.to_scale_rotation_translation().1;
    // Have a bone turned `q` in the world from where it was bound.
    let set = |l: &mut [Mat4], i: usize, q: Quat| {
        let w = world(l);
        l[i] = up[i].map_or(Mat4::IDENTITY, |p| w[p]).inverse() * Mat4::from_rotation_translation(q * turn_of(&bound[i]), w[i].w_axis.truncate());
    };
    // Turn a bone in the world by `q`.
    let turn = |l: &mut [Mat4], i: usize, q: Quat| {
        let w = world(l);
        let (_, r, p) = w[i].to_scale_rotation_translation();
        l[i] = up[i].map_or(Mat4::IDENTITY, |p| w[p]).inverse() * Mat4::from_rotation_translation(q * r, p);
    };
    // Bend a limb of two bones to put its end at `to`, its middle joint towards `pole`.
    let reach = |l: &mut [Mat4], [a, b, c]: [usize; 3], to: Vec3, pole: Vec3| {
        let at = |l: &[Mat4], i: usize| world(l)[i].w_axis.truncate();
        let (pa, pb, pc) = (at(l, a), at(l, b), at(l, c));
        let (one, two) = (pa.distance(pb), pb.distance(pc));
        let d = (to - pa).length().clamp(0.01, (one + two) * 0.9995);
        let along = (to - pa).normalize();
        let side = (pole - along * pole.dot(along)).normalize();
        let x = (one * one - two * two + d * d) / (2.0 * d);
        let mid = pa + along * x + side * (one * one - x * x).max(0.0).sqrt();
        turn(l, a, Quat::from_rotation_arc((pb - pa).normalize(), (mid - pa).normalize()));
        let (pb, pc) = (at(l, b), at(l, c));
        turn(l, b, Quat::from_rotation_arc((pc - pb).normalize(), (pa + along * d - pb).normalize()));
    };
    let limb = |s: &str, bones: [&str; 3]| bones.map(|b| named(&format!("{b}_{s}")));
    const SIDES: [(&str, f32); 2] = [("l", 1.0), ("r", -1.0)];
    // Once round in a clip that loops, and how often.
    let wave = |t: f32, times: f32, late: f32| ((t * times - late) * std::f32::consts::TAU).sin();

    // Standing as people wait: weight on both feet, arms hanging, breathing, and swaying a little.
    let relaxed = || -> Vec<Vec<Mat4>> {
        const LONG: usize = 240;
        (0..=LONG).map(|f| {
            let t = f as f32 / LONG as f32;
            let (sway, breath, drift) = (wave(t, 1.0, 0.0), wave(t, 2.0, 0.0), wave(t, 1.0, 0.3));
            let mut l: Vec<Mat4> = (0..order.len()).map(|i| up[i].map_or(Mat4::IDENTITY, |p| bound[p].inverse()) * bound[i]).collect();
            let x = |d: f32| Quat::from_rotation_x(d.to_radians());
            let y = |d: f32| Quat::from_rotation_y(d.to_radians());
            let z = |d: f32| Quat::from_rotation_z(d.to_radians());
            let hip = bound[hips].w_axis.truncate() + Vec3::new(sway * 0.009, -0.002, drift * 0.003);
            l[hips] = up[hips].map_or(Mat4::IDENTITY, |p| bound[p]).inverse() * Mat4::from_rotation_translation(z(-sway * 0.7) * y(drift * 0.8) * turn_of(&bound[hips]), hip);
            set(&mut l, named("spine_01"), z(-sway * 0.2) * y(drift * 0.6));
            set(&mut l, named("spine_02"), z(sway * 0.4) * y(drift * 0.3) * x(-breath * 0.4));
            set(&mut l, named("spine_03"), z(sway * 0.4) * x(-breath * 0.9));
            set(&mut l, named("neck_01"), z(sway * 0.3) * x(breath * 0.2));
            set(&mut l, named("Head"), y(wave(t, 1.0, 0.55) * 2.2) * x(1.0 + drift * 0.7));
            for (s, side) in SIDES {
                let foot = named(&format!("foot_{s}"));
                // Feet under the hips, a little out, and flat.
                let out = y(7.0 * side);
                let at = bound[foot].w_axis.truncate();
                let to = Vec3::new(bound[named(&format!("thigh_{s}"))].w_axis.x * 1.15, at.y, at.z);
                for b in ["thigh", "calf"] {
                    set(&mut l, named(&format!("{b}_{s}")), out);
                }
                reach(&mut l, limb(s, ["thigh", "calf", "foot"]), to, out * Vec3::Z);
                set(&mut l, foot, out);
                set(&mut l, named(&format!("ball_{s}")), out);
                // Arms hang from where they are, elbows a little bent, palms to the thighs.
                let collar = named(&format!("clavicle_{s}"));
                set(&mut l, collar, z((breath * 0.9 - 1.0) * side) * x(-breath * 0.3));
                let [arm, fore, hand] = limb(s, ["upperarm", "lowerarm", "hand"]);
                let tip = named(&format!("middle_01_{s}"));
                let swing = wave(t, 2.0, 0.12) * 0.006 + drift * 0.008;
                for (i, end, to) in [(arm, fore, Vec3::new(0.15 * side, -1.0, -0.06 + swing)), (fore, hand, Vec3::new(0.05 * side, -1.0, 0.2 + swing * 1.6)), (hand, tip, Vec3::new(0.0, -1.0, 0.16 + swing * 2.0))] {
                    let way = (bound[end].w_axis - bound[i].w_axis).truncate().normalize();
                    // Straight down first, so palms face in, then to where it points.
                    let down = Quat::from_rotation_arc(Vec3::X * side, Vec3::NEG_Y) * Quat::from_rotation_arc(way, Vec3::X * side);
                    set(&mut l, i, Quat::from_rotation_arc(Vec3::NEG_Y, to.normalize()) * y(-12.0 * side) * down);
                }
                let palm = world(&l)[hand].to_scale_rotation_translation().1 * turn_of(&bound[hand]).inverse();
                for (k, finger) in ["index", "middle", "ring", "pinky"].iter().enumerate() {
                    let mut curl = 0.0;
                    for (j, by) in [14.0, 20.0, 12.0].iter().enumerate() {
                        curl += by + k as f32 * 3.0;
                        set(&mut l, named(&format!("{finger}_0{}_{s}", j + 1)), palm * z(-curl * side));
                    }
                }
                shape(&mut l, "thumb", s, thumb(s, HANGS), 1.0);
            }
            l
        }).collect()
    };
    // Its sitting, with the back straight over the hips, the head level and the arms let in.
    let upright = || -> Vec<Vec<Mat4>> {
        let from = sampled("Sitting_Idle_Loop");
        let long = from.len();
        from.into_iter().enumerate().map(|(f, mut l)| {
            let t = f as f32 / (long - 1) as f32;
            let was = world(&l);
            // How it is turned from where it was bound, and how much of that stays.
            let moved = |i: usize| (turn_of(&was[i]) * turn_of(&bound[i]).inverse()).normalize();
            let keep = |i: usize, k: f32| Quat::IDENTITY.slerp(moved(i), k);
            let breath = Quat::from_rotation_x(-0.012 * wave(t, (long as f32 / FPS / 3.5).round().max(1.0), 0.0));
            set(&mut l, hips, keep(hips, 0.3));
            for (bone, k) in [("spine_01", 0.15), ("spine_02", 0.1), ("spine_03", 0.1), ("neck_01", 0.1), ("Head", 0.15)] {
                set(&mut l, named(bone), keep(named(bone), k) * if bone == "spine_03" { breath } else { Quat::IDENTITY });
            }
            for (s, _) in SIDES {
                // Legs and hands as they were.
                let leg = limb(s, ["thigh", "calf", "foot"]);
                let (knee, foot) = (was[leg[1]].w_axis - was[leg[0]].w_axis, was[leg[2]].w_axis.truncate());
                reach(&mut l, leg, foot, knee.truncate());
                set(&mut l, leg[2], moved(leg[2]));
                set(&mut l, named(&format!("clavicle_{s}")), keep(named(&format!("clavicle_{s}")), 0.2));
                let arm = limb(s, ["upperarm", "lowerarm", "hand"]);
                let hand = was[arm[2]].w_axis.truncate() - Vec3::Z * 0.07;
                let elbow = was[arm[1]].w_axis - (was[arm[0]].w_axis + was[arm[2]].w_axis) / 2.0;
                reach(&mut l, arm, hand, elbow.truncate());
                set(&mut l, arm[2], moved(arm[2]));
            }
            l
        }).collect()
    };
    for (from, to) in &LIST {
        put(to, sampled(from));
        match *to {
            "Idle" => put("Idle, relaxed", relaxed()),
            "Sitting" => put("Sitting, upright", upright()),
            // After what people do most: reaching for something overhead, with both hands.
            "Pick up" => {
                let idle = sampled("Idle_Loop");
                let long = idle.len();
                let reach = idle.into_iter().enumerate().map(|(f, mut l)| {
                    let t = f as f32 / (long - 1) as f32;
                    let w = smooth(0.04, 0.4, t) * (1.0 - smooth(0.62, 0.97, t));
                    turn(&mut l, named("spine_03"), Quat::from_rotation_x(-0.12 * w));
                    turn(&mut l, named("Head"), Quat::from_rotation_x(-0.38 * w));
                    for (s, side) in SIDES {
                        let [collar, arm, fore, hand, tip] = ["clavicle", "upperarm", "lowerarm", "hand", "middle_01"].map(|b| named(&format!("{b}_{s}")));
                        turn(&mut l, collar, Quat::from_rotation_z(0.3 * w * side));
                        let toward = |l: &mut Vec<Mat4>, i: usize, end: usize, high: f32, spread: f32, much: f32| {
                            let w = world(l);
                            let now = (w[end].w_axis - w[i].w_axis).truncate().normalize();
                            let angle = high.to_radians();
                            let aim = Vec3::new(spread * side, -angle.cos(), angle.sin()).normalize();
                            turn(l, i, Quat::from_rotation_arc(now, now.lerp(aim, much).normalize()));
                        };
                        let much = smooth(0.0, 0.3, w);
                        toward(&mut l, arm, fore, 165.0 * w, 0.22, much);
                        toward(&mut l, fore, hand, 178.0 * w.powf(0.8), 0.02, much);
                        toward(&mut l, hand, tip, 172.0 * w.powf(0.8), 0.0, much);
                    }
                    l
                });
                put("Reach up", reach.collect());
            }
            _ => {}
        }
    }
    let rest = locals(&{
        // Where the skin was bound.
        let mut w = vec![Mat4::IDENTITY; m.nodes.len()];
        skin.joints.iter().zip(&skin.inverse_bind).for_each(|(j, b)| w[*j] = b.inverse());
        w
    });
    let bones: Vec<_> = order.iter().zip(&up).zip(&rest).map(|((o, p), l)| {
        let (_, r, t) = l.to_scale_rotation_translation();
        (m.nodes[*o].name.clone(), *p, t.to_array(), r.to_array())
    }).collect();
    let bind: Vec<_> = order.iter().map(|o| skin.inverse_bind[skin.joints.iter().position(|j| j == o).unwrap()].to_cols_array()).collect();
    let head = serde_json::to_vec(&json!({ "fps": FPS, "bones": bones, "bind": bind, "hips": hips, "clips": clips })).unwrap();
    let mut raw = (head.len() as u32).to_le_bytes().to_vec();
    raw.extend(head);
    raw.extend(&out);
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    z.write_all(&raw).unwrap();
    let z = z.finish().unwrap();
    println!("{} clips, {} bones, {} bytes, {} packed", clips.len(), bones.len(), raw.len(), z.len());
    std::fs::write(Path::new(&args[2]).join("clips.bin"), z).unwrap();
}
