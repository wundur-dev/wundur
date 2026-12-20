//! `cargo run -p wundur-human --release --example pack_clips -- <UAL1_Standard.glb> <out dir>`:
//! makes `clips.bin` (read by `src/clips.rs`) from the free part of Quaternius's Universal
//! Animation Library (CC0, https://quaternius.com/packs/universalanimationlibrary.html), and a
//! reach overhead made here from its idle.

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
    let mut out: Vec<u8> = vec![];
    let mut clips = vec![];
    let mut put = |name: &str, frames: Vec<Vec<Mat4>>| {
        clips.push((name.to_string(), frames.len()));
        let mut last = vec![Quat::IDENTITY; order.len()];
        for f in frames {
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
    for (n, (from, to)) in LIST.iter().enumerate() {
        put(to, sampled(from));
        // After what people do most: reaching for something overhead, with both hands.
        if n + 1 == 13 {
            let idle = sampled("Idle_Loop");
            let long = idle.len();
            let reach = idle.into_iter().enumerate().map(|(f, mut l)| {
                let t = f as f32 / (long - 1) as f32;
                let w = smooth(0.04, 0.4, t) * (1.0 - smooth(0.62, 0.97, t));
                let world = |l: &[Mat4]| {
                    let mut w = vec![Mat4::IDENTITY; l.len()];
                    (0..l.len()).for_each(|i| w[i] = up[i].map_or(Mat4::IDENTITY, |p| w[p]) * l[i]);
                    w
                };
                // Turn a bone in the world by `q`.
                let turn = |l: &mut Vec<Mat4>, i: usize, q: Quat| {
                    let w = world(l);
                    let (_, r, p) = w[i].to_scale_rotation_translation();
                    l[i] = w[up[i].unwrap()].inverse() * Mat4::from_rotation_translation(q * r, p);
                };
                turn(&mut l, named("spine_03"), Quat::from_rotation_x(-0.12 * w));
                turn(&mut l, named("Head"), Quat::from_rotation_x(-0.38 * w));
                for (s, side) in [("l", 1.0f32), ("r", -1.0)] {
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
