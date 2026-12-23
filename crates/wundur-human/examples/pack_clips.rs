//! `cargo run -p wundur-human --release --example pack_clips -- <UAL1_Standard.glb> <out dir>`:
//! makes `clips.bin` (read by `src/clips.rs`) from the free part of Quaternius's Universal
//! Animation Library (CC0, https://quaternius.com/packs/universalanimationlibrary.html), and
//! `clips-2.bin` from that of its second part (UAL2_Standard.glb, CC0,
//! https://quaternius.com/packs/universalanimationlibrary2.html). The first also gets
//! three made here: a reach overhead from its idle, a relaxed idle, and upright sitting from
//! its sitting. Its lowest spine bone never turns, so its backs are unfolded (see `unfolds`). Its hands were drawn for a mannequin's and are fists
//! wherever nobody set them: free hands are let go, and those that hold something or hit are held
//! as people hold them (see `does`).

use std::io::Write;
use std::path::Path;

use serde_json::json;
use wundur_render::glam::{Mat4, Quat, Vec3};
use wundur_render::gltf;
use wundur_render::pose::world_at;

const FPS: f32 = 30.0;
const FINGERS: [&str; 4] = ["index", "middle", "ring", "pinky"];

/// How much of the bend from the hips to the chest the lowest two of the three spine bones have
/// taken by then.
const SPREAD: [f32; 2] = [0.36, 0.7];
/// How a clip is unfolded.
struct Unfold {
    /// How far the chest bends forward before the hips go with it, in radians.
    easy: f32,
    /// How much of the rest the hips take.
    hips: f32,
    /// How much of the way the chest would come forward by that the hips go back: of those on
    /// their feet or in the air. A knee on the floor stays there, and so does who sits.
    back: f32,
    /// Whether the hands stay where they are, on a thigh or a wheel, or go with the shoulders.
    hands_stay: bool,
}

fn unfolds(clip: &str) -> Unfold {
    match clip {
        // Their hips lean back under a chest that leans forward.
        "Punch_Jab" | "Punch_Cross" => Unfold { easy: 0.0, hips: 0.5, back: 0.8, hands_stay: false },
        "Sword_Idle" | "Sword_Attack" | "Crouch_Idle_Loop" | "Crouch_Fwd_Loop" | "Pistol_Aim_Down" | "Jump_Start" | "Jump_Loop" | "Jump_Land" => Unfold { easy: 0.35, hips: 0.6, back: 0.8, hands_stay: false },
        "Jog_Fwd_Loop" | "Sprint_Loop" | "Roll" | "Death01" | "Swim_Fwd_Loop" | "Swim_Idle_Loop" => Unfold { easy: 0.35, hips: 0.4, back: 0.0, hands_stay: false },
        c if c.starts_with("Pistol") => Unfold { easy: 0.35, hips: 0.4, back: 0.0, hands_stay: false },
        c if ["Sword_", "Shield_", "Melee_", "Zombie_", "NinjaJump_", "Slide_"].iter().any(|p| c.starts_with(p)) || matches!(c, "Hit_Knockback" | "LayToIdle" | "OverhandThrow" | "Idle_Shield_Break") => Unfold { easy: 0.35, hips: 0.4, back: 0.0, hands_stay: false },
        _ => Unfold { easy: 0.35, hips: 0.4, back: 0.0, hands_stay: true },
    }
}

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

/// And of its second part: more than one is one after the other.
const SECOND: [(&[&str], &str); 38] = [
    (&["Yes"], "Thumbs up"),
    (&["Idle_No_Loop"], "Shake the head"),
    (&["Idle_FoldArms_Loop"], "Arms folded"),
    (&["Idle_TalkingPhone_Loop"], "On the phone"),
    (&["Idle_Rail_Loop"], "Lean on a rail"),
    (&["Idle_Rail_Call"], "Lean on a rail, call"),
    (&["Idle_Lantern_Loop"], "Hold a lantern"),
    (&["Walk_Carry_Loop"], "Walk, carrying"),
    (&["Consume"], "Eat or drink"),
    (&["Chest_Open"], "Open a chest"),
    (&["Farm_Harvest"], "Harvest"),
    (&["Farm_PlantSeed"], "Plant a seed"),
    (&["Farm_Watering"], "Water plants"),
    (&["TreeChopping_Loop"], "Chop a tree"),
    (&["OverhandThrow"], "Throw"),
    (&["LayToIdle"], "Get up from the floor"),
    (&["ClimbUp_1m_RM"], "Climb up"),
    (&["NinjaJump_Start"], "Leap"),
    (&["NinjaJump_Idle_Loop"], "Leap, in the air"),
    (&["NinjaJump_Land"], "Leap, land"),
    (&["Slide_Start"], "Slide"),
    (&["Slide_Loop"], "Slide on"),
    (&["Slide_Exit"], "Slide end"),
    (&["Melee_Hook", "Melee_Hook_Rec"], "Hook punch"),
    (&["Hit_Knockback"], "Knocked down"),
    (&["Sword_Regular_A", "Sword_Regular_A_Rec"], "Sword cut"),
    (&["Sword_Regular_B", "Sword_Regular_B_Rec"], "Sword cut back"),
    (&["Sword_Regular_C"], "Sword heavy cut"),
    (&["Sword_Regular_Combo"], "Sword combo"),
    (&["Sword_Block"], "Sword block"),
    (&["Sword_Dash_RM"], "Sword dash"),
    (&["Idle_Shield_Loop"], "Shield idle"),
    (&["Shield_OneShot"], "Shield bash"),
    (&["Shield_Dash_RM"], "Shield dash"),
    (&["Idle_Shield_Break"], "Shield broken"),
    (&["Zombie_Idle_Loop"], "Zombie idle"),
    (&["Zombie_Walk_Fwd_Loop"], "Zombie walk"),
    (&["Zombie_Scratch"], "Zombie attack"),
];

/// How a hand is held: how far each finger's three bones are bent from flat, in degrees, index
/// to little; how far each leans to the thumb's side when straight (bent double, it leans the
/// other way); how far each is tipped to the little finger's side when bent, which closes the
/// gaps; and which way the thumb's bones point, of a left hand along X with its palm down and
/// its thumb at +Z.
struct Held {
    bent: [[f32; 3]; 4],
    lean: [f32; 4],
    gather: [f32; 4],
    thumb: [Vec3; 3],
}

/// To hit with: closed on the palm, the thumb across the middle of the fingers.
const FIST: Held = Held {
    bent: [[92.0, 190.0, 252.0], [94.0, 192.0, 254.0], [94.0, 192.0, 254.0], [92.0, 190.0, 252.0]],
    lean: [6.0, 1.0, -4.0, -8.0],
    gather: [12.0, 0.0, -5.0, -10.0],
    thumb: [Vec3::new(0.75, -0.53, 0.39), Vec3::new(0.60, -0.68, -0.42), Vec3::new(0.35, 0.08, -0.93)],
};
/// Round a handle: a sword's, a torch's, a steering wheel's rim.
const GRIP: Held = Held {
    bent: [[64.0, 146.0, 194.0], [70.0, 154.0, 204.0], [74.0, 158.0, 208.0], [76.0, 160.0, 210.0]],
    lean: [5.0, 1.0, -4.0, -8.0],
    gather: [11.0, 0.0, -5.0, -10.0],
    thumb: [Vec3::new(0.69, -0.62, 0.37), Vec3::new(0.51, -0.80, -0.32), Vec3::new(0.55, -0.08, -0.83)],
};
/// A pistol's, with the finger on the trigger.
const PISTOL: Held = Held {
    bent: [[28.0, 80.0, 106.0], [68.0, 152.0, 202.0], [72.0, 156.0, 206.0], [74.0, 158.0, 208.0]],
    lean: [2.0, 1.0, -4.0, -8.0],
    gather: [6.0, 0.0, -5.0, -10.0],
    thumb: [Vec3::new(0.72, -0.50, 0.48), Vec3::new(0.93, -0.35, 0.05), Vec3::new(0.97, -0.20, -0.10)],
};
/// The other hand, round the fingers of the one that holds the pistol.
const SUPPORT: Held = Held {
    bent: [[52.0, 102.0, 130.0], [56.0, 108.0, 136.0], [60.0, 112.0, 140.0], [64.0, 116.0, 144.0]],
    lean: [2.0, 0.0, -2.0, -4.0],
    gather: [13.0, 0.0, -7.0, -14.0],
    thumb: [Vec3::new(0.70, -0.40, 0.59), Vec3::new(0.90, -0.30, 0.30), Vec3::new(0.96, -0.20, 0.15)],
};
/// Against a wall.
const FLAT: Held = Held {
    bent: [[-4.0, 2.0, 5.0], [-5.0, 1.0, 4.0], [-4.0, 2.0, 5.0], [-3.0, 4.0, 8.0]],
    lean: [7.0, 1.0, -5.0, -13.0],
    gather: [0.0, 0.0, 0.0, 0.0],
    thumb: [Vec3::new(0.62, -0.20, 0.76), Vec3::new(0.74, -0.12, 0.66), Vec3::new(0.80, -0.06, 0.60)],
};
/// How far a free finger leans at most, to the thumb's side and to the other, in degrees.
const FAN: [[f32; 2]; 4] = [[16.0, 6.0], [6.0, 6.0], [4.0, 10.0], [4.0, 22.0]];
/// Which way a thumb's bones point beside the index finger as a hand hangs.
const HANGS: [Vec3; 3] = [Vec3::new(0.82, -0.3, 0.49), Vec3::new(0.92, -0.3, 0.25), Vec3::new(0.95, -0.3, -0.02)];

/// What a hand does in a clip.
enum Does {
    /// As it was made: it says something.
    AsMade,
    /// Free: a middle finger bends this far at most, all its joints together, in degrees, and
    /// the others go with it.
    Free(f32),
    /// Held so throughout.
    Holds(&'static Held),
    /// Held so while the hands are together, and free when they are apart.
    Together(&'static Held, f32),
}

/// What the left and the right hand do.
fn does(clip: &str) -> [Does; 2] {
    use Does::*;
    match clip {
        "Talking" | "Sitting, talking" | "T-pose" => [AsMade, AsMade],
        "Jab" | "Cross punch" => [Holds(&FIST), Holds(&FIST)],
        "Drive" => [Holds(&GRIP), Holds(&GRIP)],
        "Push" => [Holds(&FLAT), Holds(&FLAT)],
        "Hook punch" => [Holds(&FIST), Holds(&FIST)],
        "Chop a tree" => [Holds(&GRIP), Holds(&GRIP)],
        "Hold a lantern" | "Water plants" => [Free(60.0), Holds(&GRIP)],
        c if c.starts_with("Shield") => [Holds(&GRIP), Free(110.0)],
        c if c.starts_with("Zombie") || c == "On the phone" => [AsMade, AsMade],
        "Thumbs up" => [AsMade, Free(60.0)],
        "Eat or drink" => [Free(110.0), Free(60.0)],
        "Throw" => [Free(60.0), Free(150.0)],
        c if c.starts_with("Lean") || matches!(c, "Walk, carrying" | "Open a chest" | "Harvest" | "Plant a seed" | "Arms folded") => [Free(130.0), Free(130.0)],
        "Hold a torch" => [Holds(&GRIP), Free(60.0)],
        c if c.starts_with("Sword") => [Free(60.0), Holds(&GRIP)],
        c if c.starts_with("Pistol") => [Together(&SUPPORT, 80.0), Holds(&PISTOL)],
        "Jog" | "Interact" | "Pick up" | "Kneel and fix" | "Hit in the chest" | "Hit in the head" => [Free(110.0), Free(110.0)],
        "Sprint" => [Free(130.0), Free(130.0)],
        c if c.starts_with("Spell") => [Free(100.0), Free(100.0)],
        _ => [Free(60.0), Free(60.0)],
    }
}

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
    let world = |l: &[Mat4]| {
        let mut w = vec![Mat4::IDENTITY; l.len()];
        (0..l.len()).for_each(|i| w[i] = up[i].map_or(Mat4::IDENTITY, |p| w[p]) * l[i]);
        w
    };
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
    // Bring a whole hand some of the way to how it is held.
    let hold = |l: &mut [Mat4], side: &str, held: &Held, much: f32| {
        let out = if side == "l" { 1.0 } else { -1.0 };
        for (k, finger) in FINGERS.into_iter().enumerate() {
            let at = [1, 2, 3].map(|j| bound[named(&format!("{finger}_0{j}_{side}"))].w_axis.truncate());
            let was = [at[1] - at[0], at[2] - at[1], at[2] - at[1]];
            let lean = Quat::from_rotation_y((-held.lean[k] * out).to_radians());
            let gather = Quat::from_rotation_x(held.gather[k].to_radians());
            let turned = std::array::from_fn(|j| lean * gather * Quat::from_rotation_z((-held.bent[k][j] * out).to_radians()) * Quat::from_rotation_arc(was[j].normalize(), Vec3::X * out));
            shape(l, finger, side, turned, much);
        }
        shape(l, "thumb", side, thumb(side, held.thumb), much);
    };
    let hands = |clip: &str, l: &mut [Mat4]| {
        for (side, does) in ["l", "r"].into_iter().zip(does(clip)) {
            let (most, held) = match does {
                Does::AsMade => continue,
                Does::Holds(held) => {
                    hold(l, side, held, 1.0);
                    continue;
                }
                Does::Free(most) => (most, None),
                Does::Together(held, most) => (most, Some(held)),
            };
            let bent = |l: &[Mat4], finger: &str| -> [(usize, Quat, Quat); 3] {
                [1, 2, 3].map(|j| {
                    let i = named(&format!("{finger}_0{j}_{side}"));
                    let flat = (facing[up[i].unwrap()].inverse() * facing[i]).normalize();
                    (i, flat, (flat.inverse() * l[i].to_scale_rotation_translation().1).normalize())
                })
            };
            let total = |b: &[(usize, Quat, Quat); 3]| b.iter().map(|q| q.2.angle_between(Quat::IDENTITY).to_degrees()).sum::<f32>();
            let closed = total(&bent(l, "middle"));
            // The ring and little fingers bend no further than goes with the middle one.
            for (finger, k, more) in [("index", 0.8, f32::MAX), ("middle", 1.0, 0.0), ("ring", 1.1, 6.0), ("pinky", 1.2, 10.0)] {
                let b = bent(l, finger);
                let left = ((most * k).min(closed * k + more) / total(&b).max(1.0)).min(1.0);
                for (i, flat, q) in b {
                    l[i] = Mat4::from_rotation_translation(flat * Quat::IDENTITY.slerp(q, left), l[i].w_axis.truncate());
                }
            }
            // And they fan out no further than fingers do.
            let hand = facing[named(&format!("hand_{side}"))];
            for (finger, [to, from]) in FINGERS.into_iter().zip(FAN) {
                let [i, next] = [1, 2].map(|j| named(&format!("{finger}_0{j}_{side}")));
                let (_, r, at) = l[i].to_scale_rotation_translation();
                let q = hand * r * facing[i].inverse();
                let way = q * (bound[next].w_axis - bound[i].w_axis).truncate().normalize();
                let z = way.z.clamp(-from.to_radians().sin(), to.to_radians().sin());
                let near = (way.with_z(0.0).normalize() * (1.0 - z * z).sqrt()).with_z(z);
                l[i] = Mat4::from_rotation_translation((hand.inverse() * Quat::from_rotation_arc(way, near) * q * facing[i]).normalize(), at);
            }
            shape(l, "thumb", side, thumb(side, HANGS), smooth(60.0, 150.0, closed));
            if let Some(held) = held {
                let w = world(l);
                let apart = w[named("hand_l")].w_axis.distance(w[named("hand_r")].w_axis);
                hold(l, side, held, 1.0 - smooth(0.16, 0.26, apart));
            }
        }
    };
    // Some of its fingers snap from one pose to another between two frames: ease them over the
    // frames beside, round the end of a clip that loops.
    let fingers: Vec<usize> = (0..order.len()).filter(|i| ["thumb", "index", "middle", "ring", "pinky"].iter().any(|f| m.nodes[order[*i]].name.starts_with(f))).collect();
    let eased = |frames: Vec<Vec<Mat4>>| -> Vec<Vec<Mat4>> {
        let turn = |f: usize, i: usize| frames[f][i].to_scale_rotation_translation().1;
        let end = frames.len() as isize - 1;
        let loops = end > 0 && (0..order.len()).all(|i| turn(0, i).angle_between(turn(end as usize, i)) < 0.02);
        let mut out = frames.clone();
        for (f, l) in out.iter_mut().enumerate() {
            for &i in &fingers {
                let mid = turn(f, i);
                let sum = [(-2, 1.0), (-1, 4.0), (0, 6.0), (1, 4.0), (2, 1.0)].into_iter().fold(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), |sum, (by, w)| {
                    let at = f as isize + by;
                    let q = turn(if loops { at.rem_euclid(end) } else { at.clamp(0, end) } as usize, i);
                    sum + q * if q.dot(mid) < 0.0 { -w } else { w }
                });
                l[i] = Mat4::from_rotation_translation(sum.normalize(), l[i].w_axis.truncate());
            }
        }
        out
    };
    let turn_of = |m: &Mat4| m.to_scale_rotation_translation().1;
    let mut out: Vec<u8> = vec![];
    let mut clips = vec![];
    let mut put = |name: &str, frames: Vec<Vec<Mat4>>| {
        clips.push((name.to_string(), frames.len()));
        let mut last = vec![Quat::IDENTITY; order.len()];
        let mut frames = frames;
        frames.iter_mut().for_each(|f| hands(name, f));
        for f in eased(frames) {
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
    let made = |clip: &str| -> Vec<Vec<Mat4>> {
        let i = m.animations.iter().position(|a| a.name == clip).unwrap_or_else(|| panic!("{clip}"));
        (0..=(m.animations[i].duration * FPS).round() as usize).map(|f| locals(&world_at(&m, i, f as f32 / FPS))).collect()
    };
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
    const LEG: [&str; 3] = ["thigh", "calf", "foot"];
    const ARM: [&str; 3] = ["upperarm", "lowerarm", "hand"];
    const LIMBS: [(&str, [&str; 3]); 4] = [("l", LEG), ("r", LEG), ("l", ARM), ("r", ARM)];
    // The library never turns its lowest spine bone: the back is a board up to the waist and
    // folds there. Spread the bend from the hips to the chest over all three, the chest turned
    // as it was. Where that bend is deep the hips take some of it too, about the hip joints, as
    // people's do (in its punches they even lean back under a chest that leans forward). The legs
    // stay as they are, and the hands are put back where they were.
    let unfold = |l: &mut Vec<Mat4>, hinges: &[Vec3; 4], how: &Unfold| {
        let was = world(l);
        let moved = |i: usize| (turn_of(&was[i]) * turn_of(&bound[i]).inverse()).normalize();
        let [low, mid, chest] = ["spine_01", "spine_02", "spine_03"].map(named);
        let (hip, top) = (moved(hips), moved(chest));
        let q = (hip.inverse() * top).normalize();
        let bend = 2.0 * (q.x * q.w.signum()).atan2(q.w.abs());
        let tip = (bend - how.easy).max(0.0).powi(2) / ((bend - how.easy).max(0.0) + 0.2) * how.hips;
        let hip_now = hip * Quat::from_rotation_x(tip);
        let legs = SIDES.map(|(s, _)| named(&format!("thigh_{s}")));
        let pivot = (was[legs[0]].w_axis + was[legs[1]].w_axis).truncate() / 2.0;
        let by = hip_now * hip.inverse();
        l[hips] = up[hips].map_or(Mat4::IDENTITY, |p| was[p]).inverse()
            * Mat4::from_rotation_translation(by * turn_of(&was[hips]), pivot + by * (was[hips].w_axis.truncate() - pivot));
        for leg in legs {
            set(l, leg, moved(leg));
        }
        for (i, t) in [(low, SPREAD[0]), (mid, SPREAD[1]), (chest, 1.0)] {
            set(l, i, hip_now.slerp(top, t));
        }
        // The hips go back as they tip, or the chest would come forward.
        // Not up or down, and no further than the legs reach.
        let on = hip * Vec3::Z * (world(l)[chest].w_axis - was[chest].w_axis).truncate().dot(hip * Vec3::Z).max(0.0) * how.back * smooth(0.0, 0.25, tip);
        let on = on * SIDES.map(|(s, _)| {
            let [a, b, c] = limb(s, ["thigh", "calf", "foot"]).map(|i| was[i].w_axis.truncate());
            // Where the hip joint is before that, from the foot.
            let from = world(l)[named(&format!("thigh_{s}"))].w_axis.truncate() - c;
            let long = ((a.distance(b) + b.distance(c)) * 0.995).max(from.length());
            // |from - on k| = long
            let (x, y, z) = (on.length_squared().max(1e-9), from.dot(on), from.length_squared() - long * long);
            ((y + (y * y - x * z).max(0.0).sqrt()) / x).clamp(0.0, 1.0)
        }).into_iter().fold(1.0, f32::min);
        l[hips] = up[hips].map_or(Mat4::IDENTITY, |p| was[p]).inverse() * Mat4::from_translation(-on) * world(l)[hips];
        let limbs = LIMBS.map(|(s, bones)| limb(s, bones));
        for (part, hinge) in limbs.into_iter().zip(hinges).take(if how.hands_stay { 4 } else { 2 }) {
            let [a, b, c] = part.map(|i| was[i].w_axis.truncate());
            // One that is all but straight bends the way it does elsewhere in the clip.
            let usual = (c - a).normalize().cross(turn_of(&was[part[0]]) * *hinge);
            reach(l, part, c, b - (a + c) / 2.0 + usual * 0.03);
            set(l, part[2], moved(part[2]));
        }
    };
    let sampled = |clip: &str| -> Vec<Vec<Mat4>> {
        let mut frames = made(clip);
        // Which way each limb folds, on its upper bone.
        let hinges = LIMBS.map(|(s, bones)| {
            let part = limb(s, bones);
            frames.iter().map(|l| {
                let w = world(l);
                let [a, b, c] = part.map(|i| w[i].w_axis.truncate());
                turn_of(&w[part[0]]).inverse() * (b - a).normalize().cross((c - b).normalize())
            }).sum::<Vec3>().normalize_or_zero()
        });
        frames.iter_mut().for_each(|l| unfold(l, &hinges, &unfolds(clip)));
        frames
    };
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
    let first = m.animations.iter().any(|a| a.name == "Walk_Loop");
    for (from, to) in SECOND.iter().filter(|_| !first) {
        let mut frames: Vec<Vec<Mat4>> = vec![];
        for part in *from {
            let next = sampled(part);
            frames.extend(next.into_iter().skip(usize::from(!frames.is_empty())));
        }
        // Going up isn't at one speed: the hips carry it, and it ends up there. How far others
        // go is not kept: a game moves them.
        if *to == "Climb up" {
            let from = frames[0][0];
            for l in &mut frames {
                l[hips] = from.inverse() * l[0] * l[hips];
                l[0] = from;
            }
        }
        let far = (frames[frames.len() - 1][0].w_axis - frames[0][0].w_axis).truncate();
        if far.length() > 0.01 {
            println!("{to}: goes {far} in {:.2} s", (frames.len() - 1) as f32 / FPS);
        }
        put(to, frames);
    }
    for (from, to) in LIST.iter().filter(|_| first) {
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
    std::fs::write(Path::new(&args[2]).join(if first { "clips.bin" } else { "clips-2.bin" }), z).unwrap();
}
