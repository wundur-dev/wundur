//! The settings turned into a body: which targets apply and how strongly, the blended mesh,
//! its joints, and the model the renderer draws.

use std::collections::HashMap;

use wundur_render::glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Facts, Material, Mesh, Model, Node, Prim, Shape, Skin, TexRef, Texture};
use wundur_render::pose::{Scene, Trs, pose_shaped};

use crate::sheet;
use crate::clips::Clips;
use crate::data::{Body, TARGET_UNIT};
use crate::doc::{Color, Cut, Finish, SLIDERS, Settings, Wear, is_under};
use crate::skin::{Look, Skins};
use crate::tailor::{Figure, Rim, Tuck};
use crate::under::Layer;
use crate::wear::{Piece, Under, pieces};

/// The mesh's decimetres to metres.
const SCALE: f32 = 0.1;

/// The whole-body settings (MakeHuman's 0 to 1 scales).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Macro {
    /// 0 newborn, 0.1875 ten, 0.5 twenty-five, 1 ninety.
    pub age: f32,
    pub muscle: f32,
    pub weight: f32,
    pub height: f32,
    pub proportions: f32,
    pub bust: f32,
    pub firmness: f32,
    /// 0 a woman's, 1 a man's.
    pub masculine: f32,
    /// Shares of African, Asian and Caucasian.
    pub heritage: [f32; 3],
    /// 0 muscle and weight as MakeHuman has them, 1 as [`natural`].
    pub natural: f32,
}

/// MakeHuman's age scale for `years` (10 and up).
pub fn age_scale(years: f32) -> f32 {
    if years <= 25.0 { 0.1875 + (years - 10.0) / 15.0 * 0.3125 } else { 0.5 + (years - 25.0) / 65.0 * 0.5 }
}

/// A three-step scale as two shares: below the middle between the first two, above it the
/// last two.
fn steps(v: f32, names: [&'static str; 3], from: f32) -> [(&'static str, f32); 2] {
    if v < 0.5 {
        let u = ((v - from) / (0.5 - from)).clamp(0.0, 1.0);
        [(names[0], 1.0 - u), (names[1], u)]
    } else {
        let u = ((v - 0.5) / 0.5).clamp(0.0, 1.0);
        [(names[1], 1.0 - u), (names[2], u)]
    }
}

const MUSCLES: [&str; 3] = ["minmuscle", "averagemuscle", "maxmuscle"];
const WEIGHTS: [&str; 3] = ["minweight", "averageweight", "maxweight"];

/// How much of each of MakeHuman's whole-body shapes, by muscle and then weight, somebody of so
/// much muscle and weight has. Its own scales do little but where two of them meet: all of the
/// weight on an average body is 5 litres and all of the muscle makes it smaller, where little
/// muscle with much weight is 40 to 50 litres, and much of both a body builder. So what a slider
/// goes to is made of those that have the shape: weight mostly fat with some muscle under it,
/// muscle a body builder's with little fat.
fn natural(muscle: f32, weight: f32, sex: &str) -> [[f32; 3]; 3] {
    let man = sex == "male";
    // At each of the nine places: how much of (muscle, weight).
    type Parts = &'static [(usize, usize, f32)];
    let places: [[Parts; 3]; 3] = [
        [&[(0, 0, 0.9)], &[(0, 1, 0.6), (0, 0, 0.15)], if man { &[(0, 2, 0.95)] } else { &[(0, 2, 1.0)] }],
        [&[(1, 0, 0.75), (0, 0, 0.15)], &[], if man { &[(0, 2, 0.65), (2, 2, 0.35)] } else { &[(0, 2, 0.85), (2, 2, 0.3)] }],
        [&[(2, 0, 0.6), (2, 2, 0.25)], if man { &[(2, 2, 0.6), (2, 1, 0.3)] } else { &[(2, 2, 0.45), (2, 1, 0.45)] }, if man { &[(2, 2, 1.0), (0, 2, 0.4)] } else { &[(2, 2, 1.0), (0, 2, 0.45)] }],
    ];
    let mut out = [[0.0; 3]; 3];
    let near = |v: f32| if v < 0.5 { [(0, 1.0 - v * 2.0), (1, v * 2.0)] } else { [(1, 2.0 - v * 2.0), (2, v * 2.0 - 1.0)] };
    for (m, a) in near(muscle) {
        for (w, b) in near(weight) {
            places[m][w].iter().for_each(|(i, j, k)| out[*i][*j] += a * b * k);
        }
    }
    out
}

/// The whole-body targets for `m`, each with its strength.
pub fn macro_targets(m: &Macro) -> Vec<(String, f32)> {
    let mut out = vec![];
    let heights = steps(m.height, ["minheight", "", "maxheight"], 0.0);
    let proportions = steps(m.proportions, ["uncommonproportions", "", "idealproportions"], 0.0);
    let cups = steps(m.bust, ["mincup", "averagecup", "maxcup"], 0.0);
    let firms = steps(m.firmness, ["minfirmness", "averagefirmness", "maxfirmness"], 0.0);
    for (age, a) in steps(m.age, ["child", "young", "old"], 0.1875) {
        for (sex, g) in [("female", 1.0 - m.masculine), ("male", m.masculine)] {
            let a = a * g;
            // None of a bust's own shape is left on a man.
            let bust = (1.0 - m.masculine / crate::skin::MAN).max(0.0);
            if a <= 1e-4 {
                continue;
            }
            for (race, r) in ["african", "asian", "caucasian"].iter().zip(m.heritage) {
                out.push((format!("{race}-{sex}-{age}"), a * r));
            }
            if m.natural > 0.0 {
                for (muscle, row) in MUSCLES.iter().zip(natural(m.muscle, m.weight, sex)) {
                    out.extend(WEIGHTS.iter().zip(row).map(|(weight, k)| (format!("universal-{sex}-{age}-{muscle}-{weight}"), a * k * m.natural)));
                }
            }
            for (muscle, mu) in steps(m.muscle, MUSCLES, 0.0) {
                for (weight, w) in steps(m.weight, WEIGHTS, 0.0) {
                    let (build, k) = (format!("{sex}-{age}-{muscle}-{weight}"), a * mu * w);
                    out.push((format!("universal-{build}"), k * (1.0 - m.natural)));
                    // The middle of these scales is the body as it is: no target.
                    out.extend(heights.iter().chain(&proportions).filter(|x| !x.0.is_empty()).map(|(n, x)| (format!("{build}-{n}"), k * x)));
                    for (cup, c) in cups {
                        for (firm, f) in firms.into_iter().filter(|_| sex == "female") {
                            if (cup, firm) != ("averagecup", "averagefirmness") {
                                out.push((format!("{build}-{cup}-{firm}"), k * c * f * bust));
                            }
                        }
                    }
                }
            }
        }
    }
    out.retain(|t| t.1 > 1e-4);
    out
}

/// The settings as they can be used together, and what was held back for it.
pub struct Limited {
    pub settings: Settings,
    /// Sliders stopped by what others are set to.
    pub held: Vec<&'static str>,
    /// Groups eased off as a whole: too many of their sliders are far from the middle.
    pub eased: Vec<&'static str>,
}

/// How far the body's sliders can go together: the root of their squares' sum. Any two at
/// their ends fit, or all of them about halfway; every one at its end isn't a person. The
/// face's go as far as it stays whole ([`crate::whole`]).
const ROOM: f32 = 1.6;

/// On an average body every slider has its whole range; a narrow waist on a thin body, a large
/// head on a slight one or a small head on a heavy one add up to something that isn't a
/// person, and so do long legs on a very tall one.
pub fn limited(s: &Settings) -> Limited {
    let s = &crate::aged::on(s);
    let mut out = crate::whole::whole(s);
    let faced = out;
    let mut eased: Vec<&'static str> = vec![];
    let far = |group: &str| SLIDERS.iter().filter(|x| x.group == group && !x.pos.is_empty()).map(|x| s.of(x.id).powi(2)).sum::<f32>().sqrt();
    for x in SLIDERS.iter().filter(|x| !x.pos.is_empty() && !crate::whole::of_face(x)) {
        let k = ROOM / far(x.group).max(1e-3);
        if k < 1.0 {
            out.set(x.id, s.of(x.id) * k);
            if eased.last() != Some(&x.group) {
                eased.push(x.group);
            }
        }
    }
    let before = out;
    let (weight, muscle, height) = (s.of("weight"), s.of("muscle"), 2.0 * s.of("height") - 1.0);
    let thin = (1.0 - 2.0 * weight).max(0.0);
    let bulk = weight + muscle - 1.0;
    let mut within = |id: &str, lo: f32, hi: f32| out.set(id, before.of(id).clamp(lo, hi));
    within("waist", -(1.0 - thin * (0.55 + 0.45 * (1.0 - 2.0 * muscle).max(0.0))), 1.0);
    within("head", -(1.0 - 0.5 * bulk.max(0.0)), 1.0 - 0.5 * (-bulk).max(0.0));
    within("legs", -(1.0 - 0.7 * (-height).max(0.0)), 1.0 - 0.7 * height.max(0.0));
    // A young adult is made no younger by the face or by being small: these are adults.
    let grown = ((s.of("age") - 18.0) / 7.0).clamp(0.0, 1.0);
    within("face_age", -grown, 1.0);
    within("height", 0.45 - 0.2 * grown, 1.0);
    // (Easing the body's off is said once, for all of them.)
    let held = SLIDERS.iter().map(|x| x.id).filter(|id| (before.of(id) - out.of(id)).abs() > 0.1 || (s.of(id) - faced.of(id)).abs() > 0.02).collect();
    Limited { settings: out, held, eased }
}

/// A slider's target as the names in the packed body: both sides' for one with `?-`.
pub fn sides(target: &str) -> Vec<String> {
    if target.contains("?-") { ["l-", "r-"].map(|s| target.replace("?-", s)).to_vec() } else { vec![target.to_string()] }
}

/// Every target for the settings as they can be used together, each with its strength.
pub fn targets(s: &Settings) -> Vec<(String, f32)> {
    asked(&limited(s).settings)
}

/// Every target the settings ask for, with no limit on how they add up.
pub fn asked(s: &Settings) -> Vec<(String, f32)> {
    let mut t = macro_targets(&Macro {
        age: age_scale(s.of("age")),
        muscle: s.of("muscle"),
        weight: s.of("weight"),
        height: s.of("height"),
        proportions: s.of("proportions"),
        bust: s.of("bust"),
        firmness: s.of("firmness"),
        masculine: s.of("masculine"),
        heritage: s.heritage(),
        natural: s.of("natural_build"),
    });
    let likeness = s.of("toon_likeness");
    for sl in &SLIDERS {
        let mut v = s.of(sl.id);
        if sl.id == "adams_apple" {
            v = (v + 0.5 * s.of("masculine")).clamp(0.0, 1.0);
        }
        if sl.id == "brow_ridge" {
            // All of it would be a shelf.
            v *= 0.35;
        }
        if likeness > 0.0 && matches!(sl.group, "Head and face" | "Face proportions") {
            // As a caricature has it: what is at its end already goes little further.
            v *= 1.0 + 0.8 * likeness * (1.0 - 0.65 * v.abs().min(1.0));
        }
        if v.abs() > 1e-4 {
            let names = if v > 0.0 { sl.pos } else { sl.neg };
            t.extend(names.iter().flat_map(|n| sides(n)).map(|n| (n.rsplit('/').next().unwrap().to_string(), v.abs())));
        }
    }
    // Bold features go on top of the face as it is set, whatever that is.
    let bold = s.of("bold");
    if bold > 0.0 {
        t.extend(BOLD.iter().flat_map(|(n, k)| sides(n).into_iter().map(move |n| (n, k * bold))));
    }
    t
}

/// What a drawn face has more of than a real one: eyes that read from afar, a small nose,
/// mouth and chin, and a clean jaw.
const BOLD: [(&str, f32); 11] = [
    ("?-eye-scale-incr", 1.0),
    ("?-eye-height2-incr", 0.35),
    ("chin-width-decr", 0.55),
    ("chin-bones-decr", 0.3),
    ("head-oval", 0.35),
    ("nose-scale-horiz-decr", 0.5),
    ("nose-scale-vert-decr", 0.3),
    ("mouth-scale-horiz-decr", 0.35),
    ("mouth-upperlip-volume-incr", 0.4),
    ("mouth-lowerlip-volume-incr", 0.35),
    ("neck-scale-horiz-decr", 0.3),
];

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

/// The body as the settings shape it (`used`: within their limits), in the mesh's decimetres.
fn shaped(body: &Body, settings: &Settings, used: &Settings) -> Vec<Vec3> {
    let mut pos = blend(body, &asked(used));
    crate::handles::push(&mut pos, used);
    // A cartoon's eyes are opened first: lids as heavy as someone's stay so.
    let heavy = used.of("lid_heavy") * (1.0 + 0.5 * used.of("toon_likeness"));
    let lids = |pos: &mut [Vec3]| crate::handles::lids(pos, heavy, used.of("lid_uneven"));
    if crate::toon::reshaped(used) {
        crate::toon::shape(&mut pos, used);
        lids(&mut pos);
    } else {
        lids(&mut pos);
        crate::toon::shape(&mut pos, used);
    }
    crate::aged::shape(&mut pos, used);
    crate::neck::shape(&mut pos, used);
    stand(body, settings, &mut pos);
    crate::whole::unfold(&mut pos);
    pos
}

/// Stand it on the floor, and go from the mesh's decimetres to metres.
fn on_floor(body: &Body, pos: &mut [Vec3]) {
    let skin = &body.parts[0];
    let floor = body.indices[skin.start..skin.start + skin.len].iter().map(|&i| pos[body.verts[i as usize] as usize].y).fold(f32::MAX, f32::min);
    for p in pos {
        *p = Vec3::new(p.x, p.y - floor, p.z) * SCALE;
    }
}

/// Lips that meet, but where tusks and fangs that push theirs out hold them apart, and room behind them
/// for teeth.
fn close_mouth(pos: &mut [Vec3], used: &Settings) {
    if used.of("tusk_lip") == 0.0 || !crate::growths::Growths::of(used).there()[2..4].contains(&true) {
        crate::face::seal(pos);
    }
    crate::face::make_room(pos);
}

/// Where the body's positions are in the shape of these settings (metres), with nothing on it: what
/// [`Human::places`] says, without making a human of it.
pub fn places_of(settings: &Settings) -> Vec<Vec3> {
    let body = Body::get();
    let used = limited(settings).settings;
    let mut pos = shaped(body, settings, &used);
    on_floor(body, &mut pos);
    crate::ears::shape(&pos, &used).iter().for_each(|(v, by)| pos[*v] += *by);
    crate::growths::lips(&mut pos, &used);
    close_mouth(&mut pos, &used);
    pos
}

/// How far everyone is brought upright from how the mesh was made (degrees): the chest, the
/// neck, and the shoulders back. It was made stooped, its neck 23 degrees forward, where those
/// animations are made on have it at about 11; what an animation adds to that is kept.
const CHEST: f32 = 7.0;
const NECK: f32 = 18.0;
const SHOULDERS: f32 = 8.0;
/// How far the collar bones go down, or up, with all of `shoulder_slope` (degrees).
const SLOPE: f32 = 14.0;

/// Hold the body as the posture sliders say, the face level throughout. The spine bends as one
/// curve, from the small of the back to the skull, and the shoulders ride on it. It is the rest
/// pose that changes, so clothes sit on it and every animation, made by anyone, starts from it.
pub(crate) fn stand(body: &Body, s: &Settings, pos: &mut [Vec3]) {
    // A cartoon shows how it stands from far off: a stoop is a hunch.
    let far = 1.0 + 1.6 * s.of("toon_posture");
    let (neck, glide, shoulders, back) = (s.of("neck_angle") * far, s.of("head_forward") * far * 0.025 / SCALE, s.of("shoulder_roll"), s.of("upper_back") * far);
    let find = |n: &str| body.joints.iter().position(|j| j.name.trim_start_matches("mixamorig:") == n).expect("the body has a spine");
    let spine = ["Spine", "Spine1", "Spine2", "Neck", "Head"].map(find);
    let at: Vec<Vec3> = body.joints.iter().map(|j| j.head.iter().map(|&i| pos[i]).sum::<Vec3>() / j.head.len().max(1) as f32).collect();
    // Along it, 0 to 4: one for each joint. How far it leans back there, between these.
    let chest = CHEST + back * 10.0 + neck * 4.0;
    let lean = [(0.0, 0.0), (1.0, chest * 0.4), (2.2, chest), (3.0, chest * 0.45 + (NECK + neck * 14.0) * 0.55), (3.5, NECK + neck * 14.0), (4.0, 0.0)];
    let leans = |t: f32| {
        let k = lean.windows(2).find(|w| t <= w[1].0).map_or(0.0, |w| {
            let f = ((t - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
            w[0].1 + (w[1].1 - w[0].1) * f * f * (3.0 - 2.0 * f)
        });
        Quat::from_rotation_x(-k.to_radians())
    };
    let was = |t: f32| {
        let k = (t.max(0.0) as usize).min(3);
        at[spine[k]].lerp(at[spine[k + 1]], (t - k as f32).clamp(0.0, 1.0))
    };
    const FINE: usize = 32;
    let mut curve = vec![at[spine[0]]];
    for i in 0..4 * FINE {
        let t = |i: usize| i as f32 / FINE as f32;
        curve.push(curve[i] + leans(t(i) + 0.5 / FINE as f32) * (was(t(i + 1)) - was(t(i))));
    }
    let now = |t: f32| {
        let x = (t * FINE as f32).clamp(0.0, (4 * FINE) as f32);
        let k = (x as usize).min(4 * FINE - 1);
        // The head glides from between the shoulders up, or the neck would step.
        let up = ((t - 2.2) / 1.8).clamp(0.0, 1.0);
        let up = up * up * (3.0 - 2.0 * up);
        curve[k].lerp(curve[k + 1], x - k as f32) + Vec3::Z * glide * up
    };
    // Where the spine carries something at `t` along it.
    let carry = |t: f32, p: Vec3| now(t) + leans(t) * (p - was(t));
    /// What a joint belongs to.
    #[derive(Clone, Copy)]
    enum Of {
        Still,
        Spine(usize),
        /// A shoulder, or what hangs from it: its arm.
        Side { shoulder: usize, arm: usize, hangs: bool },
    }
    let mut of: Vec<Of> = vec![];
    for (i, j) in body.joints.iter().enumerate() {
        let name = j.name.trim_start_matches("mixamorig:");
        let above = j.parent.map(|p| of[p]);
        of.push(match (spine.iter().position(|s| *s == i), above) {
            (Some(k), _) => Of::Spine(k),
            (None, Some(Of::Side { shoulder, arm, .. })) => Of::Side { shoulder, arm, hangs: true },
            (None, _) if name.ends_with("Shoulder") => Of::Side { shoulder: i, arm: find(&name.replace("Shoulder", "Arm")), hangs: false },
            // The head's end, the eyes.
            (None, Some(Of::Spine(4))) => Of::Spine(4),
            _ => Of::Still,
        });
    }
    const COLLAR: f32 = 2.6;
    let roll = (SHOULDERS + shoulders * 15.0).to_radians();
    // The collar bones as steep as they are; at none of it nothing is turned.
    let slope = (s.of("shoulder_slope") * SLOPE).to_radians();
    let collar = |side: f32| if slope == 0.0 { Quat::from_rotation_y(roll * side) } else { Quat::from_rotation_z(-slope * side) * Quat::from_rotation_y(roll * side) };
    let shoulder = |i: usize, p: Vec3| carry(COLLAR, at[i]) + leans(COLLAR) * collar(at[i].x.signum()) * (p - at[i]);
    for (i, p) in pos.iter_mut().enumerate() {
        let weights = || (0..4).map(|k| (body.bones[i][k] as usize, body.weights[i][k])).filter(|x| x.1 > 0.0);
        // How far up the spine it is: between its bones' parts of it, so it changes evenly.
        let (mut t, mut sum) = (0.0, 0.0);
        for (b, w) in weights() {
            if let Of::Spine(k) = of[b] {
                let here = if k == 4 {
                    4.0
                } else {
                    let d = at[spine[k + 1]] - at[spine[k]];
                    k as f32 + ((*p - at[spine[k]]).dot(d) / d.length_squared()).clamp(0.0, 1.0)
                };
                (t, sum) = (t + here * w, sum + w);
            }
        }
        let t = if sum > 0.0 { t / sum } else { 0.0 };
        let from = *p;
        *p = weights()
            .map(|(b, w)| {
                w * match of[b] {
                    Of::Still => from,
                    Of::Spine(_) => carry(t, from),
                    Of::Side { shoulder: s, hangs: false, .. } => shoulder(s, from),
                    // The arms hang as they did.
                    Of::Side { shoulder: s, arm, hangs: true } => shoulder(s, at[arm]) + from - at[arm],
                }
            })
            .sum();
    }
}

/// A joint's place and turn in the rest pose: Y along the bone.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    pub at: Vec3,
    pub turn: Quat,
    /// Along the bone (a unit vector).
    pub dir: Vec3,
}

/// What holds each corner of a part of the mesh.
pub type Held = (Vec<[u16; 4]>, Vec<Vec4>);

/// What its holes and ragged hems depend on.
fn tears(f: &Finish) -> [f32; 5] {
    if f.holes <= 0.0 && f.ragged <= 0.0 { [0.0; 5] } else { [f.ragged, f.holes, f.hole_size, f.hole_place, f.scatter] }
}

/// Whether hair has grey in it, in its picture.
fn hair_greys(s: &Settings) -> bool {
    ["hair_grey", "grey_temples", "grey_streak"].iter().any(|id| s.of(id) > 0.0)
}

/// With all of `toon_light`: how much of each colour shines by itself, and how much less of it
/// is lit.
const OWN_LIGHT: f32 = 1.3;
const LESS_LIT: f32 = 0.96;

/// A material's colour, apart from how evenly it is lit; and what each of base and emissive has
/// of that.
pub(crate) fn unlit(m: &Material) -> (Vec4, f32, f32) {
    let (all, own) = (m.base.truncate().element_sum(), m.emissive.element_sum());
    if own <= 0.0 {
        return (m.base, 1.0, 0.0);
    }
    let ratio = own / all.max(1e-6);
    let much = ratio / (OWN_LIGHT + LESS_LIT * ratio);
    let left = 1.0 - LESS_LIT * much;
    ((m.base.truncate() / left).extend(m.base.w), left, OWN_LIGHT * much)
}

/// What a garment Wundur makes is painted for.
#[derive(Clone, Copy, PartialEq)]
struct Finished {
    finish: Finish,
    color: Option<Color>,
    painted: f32,
    plain: f32,
    ink: f32,
    crease: f32,
    laid: u64,
    trims: crate::fabric::Trims,
}

pub struct Human {
    body: &'static Body,
    /// Each position under the suit with its neighbours, to smooth it as cloth would lie.
    cloth: Vec<(usize, Vec<usize>)>,
    /// Each position cloth smooths over, as shares of those around that patch.
    flat: Vec<(usize, Vec<(usize, f32)>)>,
    settings: Settings,
    /// What it wears, and each piece: the mesh's parts after the body's own.
    wear: Wear,
    pub(crate) worn: Vec<Piece>,
    /// The positions nobody sees under what is worn.
    pub(crate) hidden: Vec<bool>,
    /// Those of them the skin's edge is drawn at all the same, in under cloth: the position each goes towards for that,
    /// and how far of the way.
    ends: HashMap<usize, (usize, f32)>,
    /// The rim of a bottom with a top tucked into it, and how far that goes in.
    waist: Option<(Rim, f32)>,
    /// The positions before the suit smooths them: what is worn sits on these.
    pub(crate) bare: Vec<Vec3>,
    /// How far the ears are from where a person's would be ([`crate::ears`]).
    ears: Vec<(usize, Vec3)>,
    /// Nodes: 0 the mesh, then each joint.
    pub model: Model,
    /// Long hair's bones, after the body's, and how they last swung.
    pub(crate) strands: Vec<crate::swing::Bone>,
    pub(crate) swung: crate::swing::Swung,
    /// The bones that help the body's own ([`crate::joints`]), last of all, and what held each part
    /// of the mesh before they did.
    pub(crate) helpers: Vec<crate::swing::Bone>,
    plain: Vec<Option<Held>>,
    pub(crate) rest: Vec<Rest>,
    /// How far it has each of its face's shapes on as it is posed, which is no part of its settings:
    /// its lids shut, what it says, and how it looks. And those that are worked out for this face.
    face: [Vec<(&'static str, f32)>; 3],
    known: Vec<&'static str>,
    /// The ready faces there are for it.
    faces: crate::moods::Faces,
    /// How deep the skin goes in in a neckline (metres).
    dip: f32,
    skins: Option<Skins>,
    /// What is inked on it, and whether that has changed since it was painted.
    inks: crate::tattoo::Inks,
    inked: bool,
    /// The skin's relief and shine without the wounds on it, while there are any.
    unhurt: [Option<Texture>; 2],
    /// What is worn under the clothes, once it is known for this shape and these clothes.
    under: Option<[Option<Layer>; 2]>,
    /// What the skin was last painted from.
    painted: Option<Look>,
    /// The shade on it of the brows and the hair, and what they were then.
    cast: Option<(Vec<f32>, [Option<String>; 2], crate::painting::Cast)>,
    /// How far what is worn was made to look drawn: painted, and inked.
    drawn: Option<[f32; 20]>,
    /// The clothes as last cut and laid, and what for: a face can change without them.
    laid: Option<(u64, Vec<(usize, Prim)>)>,
    /// What each thing Wundur makes was last painted for.
    finished: Vec<Option<Finished>>,
    /// What the pictures of horns and a tail were drawn for.
    grown: Option<crate::growths::Drawn>,
    /// The hat, on the head as it is.
    pub(crate) hat: Option<crate::hats::Hat>,
    /// What is worn on the face, each with which of `worn` it is.
    pub(crate) gear: Vec<(usize, crate::gear::Gear)>,
    /// A tail's bones, as it hangs at rest.
    pub(crate) tail: Vec<crate::swing::Bone>,
    /// The eyes' picture, and the shape of the eyes and lids it was last shaded for.
    eyes: (image::RgbaImage, Vec<Vec3>, crate::eyes::Drawn),
    /// How its teeth are drawn in their picture.
    toothed: [f32; 5],
    /// How wet they were then.
    wetted: f32,
    /// The body's positions as another builder made them, instead of the settings' own shape.
    given: Option<Vec<Vec3>>,
    /// More is about to change: its shape is made once, after that.
    waits: bool,
}

/// The skin's pictures: its colour, its relief, and its openness and roughness. What is worn
/// comes after, two each: colour and relief.
pub(crate) const PICTURES: usize = 3;
/// And how many each thing worn has: colour, relief, and how rough it is.
const EACH: usize = 3;
/// Whether what is in a slot is cut or laid over the body and what else is worn.
fn is_laid(slot: &str) -> bool {
    crate::doc::is_clothes(slot) && !crate::doc::is_on_head(slot)
}

/// The body's own parts of the mesh: the skin. The eyes are worn.
pub(crate) const OWN: usize = 1;

/// A joint's node.
pub(crate) fn node_of(joint: usize) -> usize {
    joint + 1
}

/// Where heights on the [`usual`] body are measured from: a little over the crotch.
const LOW: f32 = 7.785;

/// Everyone's shape as it usually is, as it lies under cloth: each of the body's positions, in
/// decimetres up from [`LOW`].
pub(crate) fn usual() -> &'static [Vec3] {
    static USUAL: std::sync::OnceLock<Vec<Vec3>> = std::sync::OnceLock::new();
    USUAL.get_or_init(|| {
        let h = Human::new(Settings::default());
        let (body, mut at) = (h.body, vec![Vec3::ZERO; h.body.base.len()]);
        let skin = &body.parts[0];
        let run = &body.indices[skin.start..skin.start + skin.len];
        let lo = run.iter().min().copied().unwrap_or(0) as usize;
        h.model.meshes[0].prims[0].positions.iter().enumerate().take(crate::face::Face::get().own()).for_each(|(i, p)| at[body.verts[lo + i] as usize] = *p * 10.0 - Vec3::Y * LOW);
        at
    })
}

impl Human {
    pub fn new(settings: Settings) -> Human {
        let body = Body::get();
        let plain = |name: &str, base: Vec4, roughness: f32| Material { name: name.into(), base, roughness, ..Default::default() };
        let skin_tex = |image| TexRef { image: Some(image), tex_coord: 0, wrap: [33071; 2], nearest: false, mipmaps: true, transform: None, amount: 1.0 };
        let materials = vec![Material { base_tex: Some(skin_tex(0)), normal_tex: Some(skin_tex(1)), mr_tex: Some(skin_tex(2)), occlusion_tex: Some(skin_tex(2)), ..plain("skin", Vec4::ONE, 1.0) }];
        debug_assert!(materials.iter().all(|m| m.alpha == Alpha::Opaque));
        let n = body.verts.len();
        let by = |v: &u16| *v as usize;
        let prims = body
            .parts[..OWN]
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
                    uv0: Some(crate::sheet::uv()[lo as usize..hi as usize].to_vec()),
                    uv1: None,
                    colors: None,
                    joints: Some(verts.iter().map(|v| body.bones[by(v)]).collect()),
                    weights: Some(verts.iter().map(|v| body.weights[by(v)]).collect()),
                    indices: run.iter().map(|i| i - lo).collect(),
                    material: Some(i),
                    shapes: vec![],
                    told: vec![],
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
        let model = Model { nodes, roots, meshes: vec![Mesh { prims }], skins, materials, images: vec![None; PICTURES], animations: vec![], facts: Facts::default() };
        let mut h = Human { body, cloth: neighbours(body, &body.suit), flat: filled(body), settings, wear: Wear::none(), worn: vec![], hidden: vec![], ends: HashMap::new(), waist: None, bare: vec![], ears: vec![], model, rest: vec![], strands: vec![], swung: Default::default(), helpers: vec![], plain: vec![], dip: 0.0, face: Default::default(), known: vec![], faces: Default::default(), skins: None, inks: Default::default(), inked: false, unhurt: [None, None], under: None, painted: None, cast: None, drawn: None, laid: None, finished: vec![], grown: None, hat: None, gear: vec![], tail: vec![], eyes: Default::default(), wetted: 0.0, toothed: Default::default(), given: None, waits: false };
        h.put_on(&Wear::none());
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
        // The undercut in separate locks is another mesh, and with a varied front or full
        // sides others.
        let apart = |s: &Settings| (s.of("lock_separation") > 0.0, s.of("lock_separation") > 0.0 && s.of("front_variety") > 0.0, s.of("lock_separation") > 0.0 && s.of("full_sides") > 0.0);
        let there = |s: &Settings| crate::growths::Growths::of(s).there();
        let other = there(&settings) != there(&self.settings) || (crate::wet::much(&settings) > 0.0) != (crate::wet::much(&self.settings) > 0.0) || apart(&settings) != apart(&self.settings) && self.wears_undercut();
        // So is any the other way round, or with a streak elsewhere, and any that is grown, grown
        // another way.
        let grown = self.worn.iter().any(Piece::is_grown);
        let turned = |s: &Settings| { let to = crate::wear::Styled::of(s); (to.trim.mirror, to.grey.place(), grown.then_some(to.grown), to.swings) };
        let turned = turned(&settings) != turned(&self.settings);
        self.settings = settings;
        if other {
            self.worn.clear();
            self.put_on(&self.wear.clone());
        } else if turned && let Some(i) = self.worn.iter().position(|p| p.slot() == "hair") && let Some(p) = crate::wear::hair(&self.wear, &crate::wear::Styled::of(&self.settings)) {
            // Nothing is under hair or over it: the clothes stay as they lie.
            self.model.meshes[0].prims[OWN + i] = p.prim(OWN + i);
            self.model.images[PICTURES + EACH * i] = Some(p.picture());
            self.worn[i] = p;
            self.worn[i].show_all();
            self.drawn = None;
            self.reshape();
        } else {
            self.reshape();
        }
        true
    }

    /// Take settings and clothes and a body someone else shaped, all at once: where each of its
    /// positions is (metres, standing as this one does at rest). The settings say how its skin and
    /// hair look, and not its shape.
    pub fn take_shape(&mut self, settings: Settings, wear: &Wear, given: Vec<Vec3>) {
        debug_assert!(given.len() == self.body.base.len());
        if settings == self.settings && *wear == self.wear && self.given.as_ref() == Some(&given) {
            return;
        }
        // Each of these would shape it again.
        self.waits = true;
        self.dress(wear);
        self.set(settings);
        self.waits = false;
        self.given = Some(given);
        self.reshape();
    }

    /// Be shaped by the settings again after [`Human::take_shape`]: from the next change on.
    pub fn own_shape(&mut self) {
        self.given = None;
    }

    /// Draw this in place of the skin, held by these when nothing helps the body's bones; what was
    /// there comes back. The skin's own has to be there again before anything else is changed.
    pub fn swap_skin(&mut self, skin: Prim, held: Option<Held>) -> (Prim, Option<Held>) {
        let was = std::mem::replace(&mut self.model.meshes[0].prims[0], skin);
        (was, self.plain.get_mut(0).and_then(|p| std::mem::replace(p, held)))
    }

    /// What holds each corner of the skin when nothing helps the body's bones, if something does.
    pub fn held_plainly(&self) -> Option<&Held> {
        self.plain.first()?.as_ref()
    }

    /// Where the body's positions are (metres), before cloth smooths them.
    pub fn places(&self) -> &[Vec3] {
        &self.bare
    }

    /// The positions nobody sees under what is worn.
    pub fn unseen(&self) -> &[bool] {
        &self.hidden
    }

    /// Where the skin's edge is, in under cloth: each position it is drawn at that would be further in, with the one it
    /// goes towards and how far of the way.
    pub fn skin_ends(&self) -> &HashMap<usize, (usize, f32)> {
        &self.ends
    }

    /// What each part of the model is, by its slot: the skin first (""), then what is worn.
    pub fn parts(&self) -> Vec<&'static str> {
        std::iter::once("").chain(self.worn.iter().map(Piece::slot)).collect()
    }

    /// Where the hairs of its beard are now: nowhere without one, and where it is only painted.
    pub fn beard(&self) -> Vec<Vec3> {
        let grown = self.worn.iter().enumerate().filter(|p| p.1.slot() == "hair" && p.1.has_beard());
        grown.flat_map(|(k, p)| self.model.meshes[0].prims[OWN + k].positions.iter().enumerate().filter(|x| p.is_beard(x.0)).map(|x| *x.1)).collect()
    }

    /// Wear this (a new human wears nothing but the underwear in its skin).
    pub fn dress(&mut self, wear: &Wear) {
        if *wear != self.wear {
            self.put_on(wear);
        }
    }

    fn put_on(&mut self, wear: &Wear) {
        // Clothes in their own colours and in one chosen have different pictures, and eyes
        // have the colour in theirs.
        let ids = |w: &Wear| w.all().filter(|x| !is_under(x.slot)).map(|x| (x.color.filter(|_| x.slot == "eyes"), x.slot, x.id, x.color.is_some())).collect::<Vec<_>>();
        let same = !self.worn.is_empty() && ids(wear) == ids(&self.wear);
        self.wear = wear.clone();
        self.under = None;
        let own = OWN;
        if same {
            // Only colours, or how they sit: the pictures stay.
            let mut moved = false;
            for (p, w) in self.worn.iter_mut().zip(wear.all().filter(|w| !is_under(w.slot) && crate::wear::item(w.slot, &w.id).is_some())) {
                p.color = w.color;
                // A stiffer cloth falls otherwise.
                let falls = w.cut.is_some_and(|c| c.folds > -1.0) && p.finish.map(|f| f.material) != w.finish.map(|f| f.material);
                let torn = p.finish.map(|f| tears(&f)) != w.finish.map(|f| tears(&f));
                moved |= p.sits != w.fit || p.cut != w.cut || falls || torn;
                (p.sits, p.cut, p.finish) = (w.fit, w.cut, w.finish);
            }
            let trim = wear.get(crate::gear::EYEWEAR).and_then(|w| w.finish).and_then(|f| f.trim);
            self.worn.iter_mut().filter(|p| p.slot() == crate::gear::LENSES).for_each(|p| p.color = trim);
            if moved {
                self.cover();
            }
        } else {
            self.worn = pieces(wear, &crate::wear::Styled::of(&self.settings));
            self.drawn = None;
            self.finished = vec![None; self.worn.len()];
            self.grown = None;
            self.let_go();
            self.model.meshes[0].prims.truncate(own);
            self.model.images.truncate(PICTURES);
            for (i, p) in self.worn.iter().enumerate() {
                self.model.meshes[0].prims.push(p.prim(own + i));
                // Wundur's own are painted when they are to be drawn.
                let made = p.finish.is_none() && !crate::growths::is(p.slot()) && !matches!(p.slot(), crate::wet::SLOT | crate::gear::LENSES);
                self.model.images.extend(match p.slot() {
                    crate::wet::SLOT => [Some(crate::wet::picture(crate::wet::much(&self.settings))), None, Some(crate::wet::touch())],
                    slot => [made.then(|| p.picture()), made.then(|| p.relief()).flatten(), (slot == crate::mouth::SLOT).then(|| crate::mouth::touch(&crate::mouth::Teeth::of(&self.settings)))],
                });
                if p.slot() == "eyes" {
                    self.eyes = (p.eyes(), vec![], Default::default());
                }
            }
            self.toothed = crate::mouth::Teeth::of(&self.settings).drawn();
            self.cover();
        }
        self.model.materials.truncate(own);
        self.model.materials.extend(self.worn.iter().enumerate().map(|(i, p)| p.material(PICTURES + EACH * i)));
        self.soften();
        self.outline();
    }

    /// Leave out what is under something else, and lay everything on the body.
    fn cover(&mut self) {
        self.laid = None;
        let seen: Vec<Vec<u32>> = self.worn.iter().map(|p| p.seen(&self.worn)).collect();
        for ((p, prim), seen) in self.worn.iter_mut().zip(&mut self.model.meshes[0].prims[OWN..]).zip(seen) {
            prim.indices = seen.clone();
            p.shown = seen;
        }
        self.reshape();
    }

    /// Leave out the skin nobody sees: what is known to be under each piece, and for what was cut
    /// for this body, what it lies over well away from its edges.
    fn bare_skin(&mut self) {
        self.under = None;
        self.hidden = vec![false; self.body.base.len()];
        self.worn.iter().flat_map(|p| p.hides()).for_each(|v| self.hidden[v] = true);
        let out = self.ways_out();
        for (p, g) in self.worn.iter().filter_map(|p| Some((p, p.sewn.as_ref()?))) {
            let gaps = p.gaps();
            g.covers(&self.bare, &out, self.settings.of("natural_joints") > 0.0).into_iter().filter(|v| !gaps.at(self.bare[*v])).for_each(|v| self.hidden[v] = true);
        }
        if let Some((rim, deep)) = &self.waist {
            // Between a shirt and a waistband as close as the skin there is no room for that.
            let gaps: Vec<_> = self.worn.iter().filter(|p| p.is_torn()).map(Piece::gaps).collect();
            for (v, p) in self.bare.iter().enumerate().filter(|x| crate::tailor::on_arm(x.0) < 0.3) {
                let over = p.y - rim.at(*p);
                self.hidden[v] |= over > -deep - 0.02 && over < 0.035 && !gaps.iter().any(|g| g.at(*p));
            }
        }
        let hidden = self.hidden.clone();
        self.show_skin(&hidden);
        for (p, prim) in self.worn.iter().zip(&mut self.model.meshes[0].prims[OWN..]) {
            p.shave(&hidden, prim);
        }
        // Under a mask nobody sees the face; a beard may come out below it.
        let under: Vec<usize> = self.gear.iter().flat_map(|(_, g)| g.covers(&self.bare)).collect();
        if !under.is_empty() {
            under.into_iter().for_each(|v| self.hidden[v] = true);
            let hidden = self.hidden.clone();
            self.show_skin(&hidden);
        }
    }

    /// Which of the body's positions are at a corner of skin that is drawn.
    fn drawn_skin(&self) -> Vec<usize> {
        let body = self.body;
        let skin = &body.parts[0];
        let mut drawn = vec![false; body.base.len()];
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| body.verts[i as usize] as usize);
            if t.iter().any(|v| !self.hidden[*v]) {
                t.iter().for_each(|v| drawn[*v] = true);
            }
        }
        (0..drawn.len()).filter(|v| drawn[*v]).collect()
    }

    /// Skin ends a little way in under trousers that lie on it. Further in, one large triangle of
    /// it would lie straight across the fold cloth goes into where the hip bends. Each position
    /// that is drawn up to there, with the one it goes towards and how far of the way. Where joints
    /// bend as flesh does the same goes for what lies on the shoulders, in from its neck.
    fn end_skin(&mut self) -> std::collections::HashMap<usize, (usize, f32)> {
        const CLOSE: f32 = 0.012;
        let mut up = std::collections::HashMap::<usize, (usize, f32)>::new();
        // How far in from the edge it is to end, and how far in each is that lies deeper.
        let mut deep = std::collections::HashMap::<usize, (f32, f32)>::new();
        let shoulders = self.settings.of("natural_joints") > 0.0;
        let of = &self.body.joints[self.joint("mixamorig:LeftArm").unwrap_or(0)].head;
        let chest = of.iter().map(|v| self.bare[*v].y).sum::<f32>() / of.len().max(1) as f32 - 0.08;
        for (p, g) in self.worn.iter().filter_map(|p| Some((p, p.sewn.as_ref()?))) {
            let bottom = p.slot() == "bottom";
            if !bottom && !shoulders {
                continue;
            }
            let into = if bottom { 0.01 } else { 0.06 };
            let gaps = p.gaps();
            let on = |v: usize| bottom || self.bare[v].y > chest && crate::tailor::on_arm(v) < 0.7;
            for s in g.sinks(&self.bare, &self.drawn_skin(), shoulders) {
                if s.edge > into + if bottom { 0.0 } else { 3.0 * s.far } && s.far < CLOSE && on(s.v) && g.ends_skin(self.bare[s.v]) && !gaps.at(self.bare[s.v]) {
                    deep.insert(s.v, (into, s.edge));
                }
            }
        }
        if deep.is_empty() {
            return up;
        }
        deep.keys().for_each(|v| self.hidden[*v] = true);
        let body = self.body;
        let skin = &body.parts[0];
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| body.verts[i as usize] as usize);
            for (v, n) in t.iter().flat_map(|v| t.iter().map(move |n| (*v, *n))).filter(|(_, n)| !self.hidden[*n]) {
                let Some((into, edge)) = deep.get(&v) else { continue };
                let k = ((edge - into) / self.bare[v].distance(self.bare[n]).max(1e-6)).min(0.9);
                // The shortest way there.
                if up.get(&v).is_none_or(|was| (k, was.0) > (was.1, n)) {
                    up.insert(v, (n, k));
                }
            }
        }
        let hidden = self.hidden.clone();
        self.show_skin(&hidden);
        up
    }

    /// Skin that is drawn under cloth cut for it, near an edge: how each of the body's positions
    /// there moves, and how it is held.
    fn under_cloth(&self, up: &std::collections::HashMap<usize, (usize, f32)>) -> std::collections::HashMap<usize, (Vec3, crate::tailor::Sunk)> {
        let mut sunk = std::collections::HashMap::<usize, (Vec3, crate::tailor::Sunk)>::new();
        if self.worn.iter().all(|p| p.sewn.is_none()) {
            return sunk;
        }
        let mut at = self.bare.clone();
        up.iter().for_each(|(v, (n, k))| at[*v] = self.bare[*v].lerp(self.bare[*n], *k));
        let of = self.drawn_skin();
        let soon = self.settings.of("natural_joints") > 0.0;
        let all: Vec<_> = std::thread::scope(|s| {
            let parts: Vec<_> = self.worn.iter().filter_map(|p| p.sewn.as_ref()).map(|g| s.spawn(|| g.sinks(&at, &of, soon))).collect();
            parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let out = self.ways_out();
        for s in all {
            // Under two, it is the nearer that it could come through first.
            if sunk.get(&s.v).is_none_or(|was| s.far < was.1.far) {
                sunk.insert(s.v, (-out[s.v] * s.by, s));
            }
        }
        sunk
    }

    /// Draw the skin but for the triangles whose corners are all `hidden`.
    fn show_skin(&mut self, hidden: &[bool]) {
        self.model.meshes[0].prims[0].indices = crate::face::Face::get().drawn(hidden);
    }

    /// Painted things show less of their weave.
    fn soften(&mut self) {
        let real = (1.0 - self.settings.of("toon_flat")) * (1.0 - self.settings.of("painted"));
        let deep = (self.settings.of("skin_deep") * real * 255.0).round() as u8;
        self.model.materials[0].lit = if deep > 0 { wundur_render::gltf::Lit::Deep(deep) } else if self.settings.of("skin_natural") * real > 0.0 { wundur_render::gltf::Lit::Skin } else { Default::default() };
        // Then shadows fall on the eyes too, and the layer over them has all that glints.
        let wet = crate::wet::much(&self.settings);
        self.model.materials[OWN..].iter_mut().zip(&self.worn).filter(|x| x.1.slot() == "eyes").for_each(|(m, _)| m.lit = if wet > 0.0 { wundur_render::gltf::Lit::Eye } else { Default::default() });
        let left = 1.0 - 0.85 * self.settings.of("painted");
        let dull = self.settings.of("painted");
        let plain = self.settings.of("toon_cloth");
        for (m, p) in self.model.materials[OWN..].iter_mut().zip(&self.worn).filter(|x| !matches!(x.1.slot(), "eyes" | crate::mouth::SLOT)) {
            (m.base, m.alpha) = p.now();
            let left = if crate::doc::is_clothes(p.slot()) { left * (1.0 - 0.9 * plain) } else { left };
            if matches!(p.slot(), crate::wet::SLOT | crate::gear::LENSES) {
                continue;
            }
            m.roughness = if p.finish.is_some() { p.roughness() } else { p.roughness() * (1.0 - dull) + 0.95 * dull };
            if p.slot() == "lashes" {
                m.metallic = p.sheenless(dull);
            }
            if let Some(t) = &mut m.normal_tex {
                t.amount = left;
            }
        }
        self.even_out();
    }

    /// Part of each colour is there whatever the light is: the more, the flatter it looks.
    fn even_out(&mut self) {
        let much = self.settings.of("toon_light");
        let things = OWN + self.worn.len();
        for (i, m) in self.model.materials.iter_mut().take(things).enumerate() {
            let slot = i.checked_sub(OWN).map(|i| self.worn[i].slot());
            if slot == Some(crate::mouth::SLOT) || slot == Some(crate::wet::SLOT) || slot == Some(crate::gear::LENSES) {
                continue;
            }
            // What has no colour of its own to go back to.
            if slot.is_none_or(|s| s == "eyes") {
                m.base = Vec4::ONE;
            }
            (m.emissive, m.emissive_tex) = if much > 0.0 { (m.base.truncate() * OWN_LIGHT * much, m.base_tex.clone()) } else { (Vec3::ZERO, None) };
            m.base = (m.base.truncate() * (1.0 - LESS_LIT * much)).extend(m.base.w);
        }
    }

    /// The outline: each thing again, a little larger and inside out, so that only its far
    /// side shows, past its edge. Eyes, brows and lashes have none.
    fn outline(&mut self) {
        let light = self.hair_light();
        let wide = self.settings.of("outline") * 0.004;
        let things = OWN + self.worn.len();
        let prims = &mut self.model.meshes[0].prims;
        prims.truncate(things);
        self.model.materials.truncate(things);
        if wide <= 0.0 {
            return;
        }
        // A cartoon's sockets are drawn with their lids alone: the line would come through the
        // small folds round large eyes.
        let sockets: Vec<(Vec3, f32)> = if crate::toon::reshaped(&self.settings) {
            self.worn.iter().zip(&prims[OWN..]).filter(|x| x.0.slot() == "eyes").flat_map(|(_, p)| [1.0f32, -1.0].map(|x| {
                let of: Vec<Vec3> = p.positions.iter().copied().filter(|p| p.x * x > 0.0).collect();
                let mid = of.iter().sum::<Vec3>() / of.len().max(1) as f32;
                (mid, of.iter().map(|p| p.distance(mid)).fold(0.0, f32::max))
            })).collect()
        } else {
            vec![]
        };
        let ink = crate::paint::INK.map(|c| (c / 255.0).powf(2.2));
        let ink = Material { name: "outline".into(), base: Vec4::new(ink[0], ink[1], ink[2], 1.0), roughness: 1.0, unlit: true, ..Default::default() };
        self.model.materials.push(ink.clone());
        let of: Vec<usize> = (0..OWN).chain((OWN..things).filter(|i| !unlined(self.worn[i - OWN].slot()))).collect();
        for i in of {
            // On pale hair a line round every strand is black dashes all over it.
            let pale = i >= OWN && self.worn[i - OWN].slot() == "hair" && self.worn[i - OWN].is_grown() && light > 0.4;
            if pale || i >= OWN && self.worn[i - OWN].toned() > 0.0 {
                // One line round all of it, behind it: drawn a little way to every side.
                let singles = self.worn[i - OWN].singles();
                let mut p = prims[i].clone();
                p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| !singles.iter().any(|s| s.contains(&(t[0] as usize)))).flatten().copied().collect();
                let line = if pale { self.settings.of("cut_line").max(0.7) } else { self.settings.of("cut_line") };
                if line <= 0.0 {
                    p.indices.clear();
                }
                p.material = Some(self.model.materials.len());
                let of = self.model.materials[i].base_tex.clone();
                self.model.materials.push(Material { base_tex: of, alpha: Alpha::Mask(0.5), lit: wundur_render::gltf::Lit::Line, metallic: wide * 1.5 * line, ..ink.clone() });
                prims.push(p);
                continue;
            }
            let mut p = prims[i].clone();
            let normals = p.normals.take().unwrap();
            let way = |at: &[Vec3], t: &[u32; 3]| { let [a, b, c] = t.map(|i| at[i as usize]); (b - a).cross(c - a) };
            let was = p.positions.clone();
            let solids = i.checked_sub(OWN).and_then(|i| self.worn[i].solids());
            if let Some(solids) = &solids {
                // Hair on cards has its line behind each of them, a little wider: round its strands, not
                // round the card.
                let solid = |i: u32| solids.iter().any(|s| s.contains(&(i as usize)));
                let mut cards = Prim { normals: Some(normals.clone()), material: Some(self.model.materials.len()), ..p.clone() };
                cards.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().any(|i| solid(*i))).flatten().copied().collect();
                let mut seen = vec![false; cards.positions.len()];
                cards.indices.iter().for_each(|i| seen[*i as usize] = true);
                for a in (0..seen.len().saturating_sub(1)).filter(|a| seen[*a] && seen[*a + 1]).step_by(2).collect::<Vec<_>>() {
                    let across = (cards.positions[a + 1] - cards.positions[a]).normalize_or_zero() * wide;
                    cards.positions[a] -= across + normals[a] * wide;
                    cards.positions[a + 1] += across - normals[a + 1] * wide;
                }
                p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| solid(*i))).flatten().copied().collect();
                p.material = cards.material;
                let of = self.model.materials[i].base_tex.clone();
                self.model.materials.push(Material { base_tex: of, alpha: Alpha::Mask(0.5), ..ink.clone() });
                prims.push(cards);
            }
            let own = |p: Vec3| if i > 0 { 1.0 } else { sockets.iter().map(|(at, r)| crate::hairdo::smooth(1.5, 2.1, p.distance(*at) / r.max(1e-6))).fold(1.0, f32::min) };
            let thin = if i == 0 { crate::mouth::line(&crate::face::Face::get().at) } else { vec![] };
            p.positions.iter_mut().zip(&normals).enumerate().for_each(|(k, (p, n))| *p += *n * wide * own(*p) * thin.get(k).unwrap_or(&1.0));
            p.normals = Some(normals.iter().map(|n| -*n).collect());
            if i == 0 {
                let at = &crate::face::Face::get().at;
                p.colors = Some(crate::mouth::behind(at).into_iter().map(|far| Vec4::new(1.0, 1.0, 1.0, 1.0 + far)).collect());
                // None in the mouth, whose lining lies close under the skin beside the nose.
                let inside = crate::mouth::inside();
                p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|v| inside[at[*v as usize]])).flatten().copied().collect();
            }
            // In a tight corner some turn over as they grow, and would show as dark flecks.
            let grown = &p.positions;
            p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| way(&was, t).dot(way(grown, t)) > 0.0).flat_map(|t| [t[0], t[2], t[1]]).collect();
            if i >= OWN && self.worn[i - OWN].is_torn() && let Some(of) = self.model.materials.get(i).filter(|_| self.model.materials.len() > things).map(|m| m.base_tex.clone()) {
                // None round what is torn away.
                p.material = Some(self.model.materials.len());
                self.model.materials.push(Material { base_tex: of, alpha: Alpha::Mask(0.5), ..ink.clone() });
            } else if solids.is_none() {
                p.uv0 = None;
                p.material = Some(things);
            }
            prims.push(p);
        }
    }

    /// The wrinkle a ray meets on the skin as it is drawn, or passes close to.
    pub fn crease_under(&self, scene: &Scene, eye: Vec3, dir: Vec3) -> Option<usize> {
        let (prim, creases) = (&self.model.meshes[0].prims[0], crate::creases::Creases::of(&self.settings)?);
        let uv = prim.uv0.as_ref()?;
        let mut best: Option<(f32, Vec2)> = None;
        for t in prim.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| scene.pos[i as usize]);
            let (u, v) = (b - a, c - a);
            let h = dir.cross(v);
            let det = u.dot(h);
            if det <= 1e-12 {
                continue;
            }
            let s = eye - a;
            let k = s.dot(h) / det;
            let q = s.cross(u);
            let l = dir.dot(q) / det;
            let far = v.dot(q) / det;
            if k >= 0.0 && l >= 0.0 && k + l <= 1.0 && far > 0.0 && best.is_none_or(|b| far < b.0) {
                let [a, b, c] = t.map(|i| uv[i as usize]);
                best = Some((far, a + (b - a) * k + (c - a) * l));
            }
        }
        creases.nearest(best?.1)
    }

    /// Where the middle of a wrinkle is on the skin as it is drawn, while there is one.
    pub fn crease_at(&self, scene: &Scene, line: usize) -> Option<Vec3> {
        let prim = &self.model.meshes[0].prims[0];
        let (uv, at) = (prim.uv0.as_ref()?, crate::creases::Creases::of(&self.settings)?.middle(line)?);
        prim.indices.as_chunks::<3>().0.iter().find_map(|t| {
            let p = t.map(|i| uv[i as usize]);
            let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - at).perp_dot(p[(k + 2) % 3] - at) / area);
            (area.abs() > 1e-12 && k.iter().all(|k| *k >= 0.0)).then(|| (0..3).map(|i| scene.pos[t[i] as usize] * k[i]).sum())
        })
    }

    /// How light their hair is, 0 to 1, with what of it is grey.
    fn hair_light(&self) -> f32 {
        let c = self.wear.get("hair").and_then(|h| h.color).map_or([74, 48, 33], |c| c.0);
        let own = (0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32) / 255.0;
        own + (own.max(0.66) - own) * self.settings.of("hair_grey")
    }

    pub(crate) fn wears_grown(&self) -> bool {
        self.worn.iter().any(Piece::is_grown)
    }

    pub(crate) fn wears_undercut(&self) -> bool {
        self.worn.iter().any(Piece::is_undercut)
    }

    /// How many of the mesh's parts are the outline's: those after everything else.
    pub(crate) fn things(&self) -> usize {
        OWN + self.worn.len()
    }

    /// What the clothes are cut and laid for: the body up to the jaw, and themselves.
    fn cut_for(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        // Nothing worn as clothes reaches higher, on the packed body.
        const HIGH: f32 = 7.2;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.bare.iter().zip(&self.body.base).filter(|x| x.1.y < HIGH).for_each(|(p, _)| p.to_array().map(f32::to_bits).hash(&mut h));
        let plain = self.settings.of("toon_cloth");
        if plain > 0.0 {
            plain.to_bits().hash(&mut h);
        }
        for p in self.worn.iter().filter(|p| is_laid(p.slot())) {
            (p.slot(), p.shown.len(), format!("{:?} {:?} {:?}", p.sits, p.cut, p.finish.map(|f| f.material))).hash(&mut h);
            // What is under a torn jacket is seen.
            if p.slot() == "outer" && let Some(f) = p.finish.filter(|_| p.is_torn()) {
                tears(&f).map(f32::to_bits).hash(&mut h);
            }
        }
        h.finish()
    }

    fn fit(&mut self) {
        let own = OWN;
        self.let_go();
        let plain = self.settings.of("toon_cloth");
        let cut_for = self.cut_for();
        let kept = self.laid.take().filter(|l| l.0 == cut_for);
        // What lies on the skin first, then tops over that.
        let mut under = Under::default();
        if kept.is_none() && self.worn.iter().any(|p| is_laid(p.slot())) {
            let skin = &self.body.parts[0];
            let mut nrm = vec![Vec3::ZERO; self.bare.len()];
            for t in self.body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
                let t = t.map(|i| self.body.verts[i as usize] as usize);
                let x = (self.bare[t[1]] - self.bare[t[0]]).cross(self.bare[t[2]] - self.bare[t[0]]);
                t.iter().for_each(|v| nrm[*v] += x);
            }
            nrm.iter_mut().for_each(|n| *n = n.normalize_or_zero());
            under.add(self.body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| self.body.verts[i as usize] as usize)).map(|t| (t.map(|v| self.bare[v]), t.map(|v| nrm[v]))));
        }
        // Hair lies as it would on a person's ears: it doesn't go with long ones.
        let mut head = std::borrow::Cow::Borrowed(&self.bare);
        if !self.ears.is_empty() {
            let head = head.to_mut();
            self.ears.iter().for_each(|(v, by)| head[*v] -= *by);
        }
        let styled = crate::wear::Styled::of(&self.settings);
        for p in &mut self.worn {
            if p.style(&styled) {
                self.eyes = (p.eyes(), vec![], Default::default());
            }
        }
        let mut figure = None;
        if kept.is_none() && self.worn.iter().any(|p| p.cut.is_some() && is_laid(p.slot())) {
            figure = Some(Figure::new(&self.bare, self.ways_out()));
        }
        let mut order: Vec<usize> = (0..self.worn.len()).collect();
        order.sort_by_key(|i| match self.worn[*i].slot() { "shoes" => -1, "top" => 1, "outer" => 2, _ => 0 });
        // Trousers and shoes: which is over the other, and the shoes' outside.
        let shoes = self.worn.iter().position(|p| p.slot() == "shoes");
        let bottom = self.worn.iter().position(|p| matches!(p.slot(), "bottom" | "whole"));
        let into = match (shoes, bottom) {
            (Some(s), Some(b)) if !self.worn[b].is_skirt() => Some(match self.worn[b].cut {
                Some(c) => c.boots,
                None => self.worn[s].over(&self.worn[b], self.bare.len()),
            }),
            _ => None,
        };
        let (mut boot, mut in_legs) = (None, None);
        // A shirt is drawn in under a jacket that is closer than it.
        let over = self.worn.iter().find(|p| p.slot() == "outer").and_then(|p| p.cut);
        // Those that aren't yet in what the next is cut over.
        let mut left: Vec<(usize, bool, bool)> = vec![];
        let tucked = self.tucked();
        let mut tuck = None;
        order.retain(|i| kept.is_none() || !is_laid(self.worn[*i].slot()));
        for i in order {
            if self.worn[i].slot() == "outer" {
                for (i, shaped, surfaced) in left.drain(..) {
                    let (tris, n, prim) = self.surface_of(i);
                    if !shaped {
                        figure.as_mut().unwrap().add(tris, &prim.positions, prim.joints.as_ref().unwrap(), prim.weights.as_ref().unwrap());
                    }
                    if !surfaced {
                        under.add(tris.iter().map(|t| t.map(|i| i as usize)).map(|t| (t.map(|i| prim.positions[i]), t.map(|i| n[i]))));
                    }
                }
            }
            let (p, prim) = (&mut self.worn[i], &mut self.model.meshes[0].prims[own + i]);
            prim.indices.clone_from(&p.shown);
            if crate::doc::is_on_head(p.slot()) || p.slot() == crate::gear::LENSES {
                // Put on last of all: `put_hat`, `put_gear`.
                continue;
            }
            let inner = over.filter(|_| matches!(p.slot(), "top" | "whole"));
            if let Some(cut) = p.cut {
                let f = figure.as_mut().unwrap();
                p.cut = Some(Cut { folds: cut.folds - (cut.folds + 1.0) * plain, ..cut });
                if let Some(Cut { fit, sleeve, .. }) = inner {
                    // Nor does it turn up inside a sleeve.
                    let cuff = cut.cuff && cut.sleeve > sleeve - 0.2;
                    p.cut = Some(Cut { folds: cut.folds - (cut.folds + 1.0) * plain, fit: cut.fit.min(-0.25 + fit * if fit < 0.0 { 0.6 } else { 0.85 }), cuff, ..cut });
                }
                p.sew(f, &under, tucked, tuck.as_ref().filter(|_| p.slot() == "top"), prim);
                p.cut = Some(cut);
                // Trousers over boots are cut round them, whatever is tucked; not those that go in.
                let round = if p.slot() == "shoes" { into != Some(true) } else { !tucked && p.slot() != "outer" };
                if round {
                    f.add(prim.indices.as_chunks::<3>().0.split_at(p.sewn.as_ref().unwrap().outer).0, &prim.positions, prim.joints.as_ref().unwrap(), prim.weights.as_ref().unwrap());
                }
            } else if crate::growths::is(p.slot()) || matches!(p.slot(), crate::wet::SLOT | crate::gear::LENSES | crate::mouth::SLOT) {
                // Laid once the rest is: `reshape`, `shade_eyes`, `put_gear`; the teeth below.
            } else {
                let sits = p.sits;
                if let Some(over) = inner {
                    p.sits.loose = sits.loose.min(-0.4 + over.fit * 0.4);
                }
                p.fit(if p.slot() == "hair" { &head } else { &self.bare }, SCALE, &under, prim);
                p.sits = sits;
            }
            if p.slot() == "shoes" && into.is_some() {
                let n = prim.normals.as_ref().unwrap();
                // Its outside: what is folded in faces the other way.
                let outer = p.sewn.as_ref().map_or(prim.indices.len() / 3, |g| g.outer);
                let tris = prim.indices.as_chunks::<3>().0[..outer].iter().map(|t| t.map(|i| i as usize)).map(|t| (t.map(|i| prim.positions[i]), t.map(|i| n[i])));
                let mut of = Under::default();
                if into == Some(true) {
                    of.add(tris);
                } else {
                    // Trousers over them are cut round them.
                    under.add(tris);
                }
                boot = Some((i, of));
            }
            if matches!(p.slot(), "bottom" | "whole") && let Some((s, of)) = &boot {
                if into == Some(true) {
                    // In the boots, out of sight.
                    let tris = prim.indices.clone();
                    of.press(&mut prim.positions, &tris, 0.002);
                } else {
                    // Over them: what of them still comes through goes in.
                    let n = prim.normals.as_ref().unwrap();
                    let mut legs = Under::default();
                    let outer = p.sewn.as_ref().map_or(prim.indices.len() / 3, |g| g.outer);
                    legs.add(prim.indices.as_chunks::<3>().0[..outer].iter().map(|t| t.map(|i| i as usize)).map(|t| (t.map(|i| prim.positions[i]), t.map(|i| n[i]))));
                    in_legs = Some((*s, legs));
                }
            }
            if over.is_some() && matches!(p.slot(), "top" | "bottom" | "whole") {
                left.push((i, p.cut.is_some() && !tucked, p.slot() == "bottom" && !tucked));
            }
            if p.slot() == "bottom" {
                let n = prim.normals.as_ref().unwrap();
                let outer = p.sewn.as_ref().map_or(prim.indices.len() / 3, |g| g.outer);
                let into = if tucked { &mut tuck.insert(Tuck::default()).into } else { &mut under };
                into.add(prim.indices.as_chunks::<3>().0[..outer].iter().map(|t| t.map(|i| i as usize)).map(|t| (t.map(|i| prim.positions[i]), t.map(|i| n[i]))));
                if let Some(t) = &mut tuck {
                    t.rim = Rim::of(prim.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| prim.positions[i as usize])));
                    t.deep = if p.sewn.is_some() { 0.04 } else { 0.02 };
                }
            }
            if p.slot() == crate::mouth::SLOT {
                let head = self.body.joint("mixamorig:Head").expect("a head") as u16;
                crate::mouth::seat(self.body, &self.bare, head, &crate::mouth::Teeth::of(&self.settings), prim);
            }
            if p.slot() == "eyes" {
                // Lids nearly shut are flatter than the eyes: those go back a little.
                let shut = (-self.settings.of("eye_open")).max(0.0);
                prim.positions.iter_mut().for_each(|q| q.z -= shut * 0.0016);
            }
        }
        if let Some((_, prims)) = kept {
            prims.iter().for_each(|(i, p)| self.model.meshes[0].prims[own + i].clone_from(p));
            self.drape_hair();
            self.put_hat();
            self.put_gear();
            self.laid = Some((cut_for, prims));
            return;
        }
        if let Some((s, legs)) = in_legs {
            let shoe = &mut self.model.meshes[0].prims[own + s];
            let tris = shoe.indices.clone();
            // Well in, to stay in as the foot bends.
            legs.press(&mut shoe.positions, &tris, 0.006);
        }
        if let (Some(s), Some(b), Some(inside)) = (shoes, bottom, into) {
            let [shoe, legs] = self.model.meshes[0].prims.get_disjoint_mut([own + s, own + b]).expect("shoes and trousers apart");
            follow(legs, shoe, inside);
        }
        self.waist = tuck.map(|t| (t.rim, t.deep));
        self.leave_out();
        self.drape_hair();
        self.put_hat();
        self.put_gear();
        self.laid = Some((cut_for, self.worn.iter().zip(&self.model.meshes[0].prims[own..]).enumerate().filter(|x| is_laid(x.1.0.slot())).map(|(i, (_, p))| (i, p.clone())).collect()));
    }

    /// The hat goes on, and the hair in under it.
    fn put_hat(&mut self) {
        self.hat = None;
        let Some((i, cut)) = self.worn.iter().position(|p| p.slot() == crate::hats::SLOT).and_then(|i| Some((i, self.worn[i].cut?))) else { return };
        let mut head = self.bare.clone();
        self.ears.iter().for_each(|(v, by)| head[*v] -= *by);
        let Some(hat) = crate::hats::Hat::new(self.worn[i].id(), &cut, &head) else { return };
        hat.lay(&mut self.model.meshes[0].prims[OWN + i]);
        self.worn[i].shape(&self.model.meshes[0].prims[OWN + i]);
        if let Some(k) = self.worn.iter().position(|p| p.slot() == "hair") {
            hat.press(&mut self.model.meshes[0].prims[OWN + k]);
        }
        hat.press_ears(&mut self.bare);
        self.hat = Some(hat);
    }

    /// What is worn on the face goes on, over a hat if it is pushed up that far, and hair goes round it.
    fn put_gear(&mut self) {
        self.gear.clear();
        let on: Vec<(usize, crate::doc::Cut)> = self.worn.iter().enumerate().filter(|p| matches!(p.1.slot(), crate::gear::MASK | crate::gear::EYEWEAR)).filter_map(|(i, p)| Some((i, p.cut?))).collect();
        if on.is_empty() {
            return;
        }
        let mut head = self.bare.clone();
        self.ears.iter().for_each(|(v, by)| head[*v] -= *by);
        let made: Vec<_> = {
            let prims = &self.model.meshes[0].prims[OWN..];
            let of = |slot: &str| self.worn.iter().position(|p| p.slot() == slot).map(|i| &prims[i]);
            let cloth: Vec<&Prim> = ["top", "whole", "outer"].iter().filter_map(|s| of(s)).collect();
            let hat = of(crate::hats::SLOT);
            on.iter().filter_map(|(i, cut)| Some((*i, crate::gear::Gear::new(self.worn[*i].id(), cut, &head, hat, of("hair"), &cloth)?))).collect()
        };
        let hair = self.worn.iter().position(|p| p.slot() == "hair");
        for (i, g) in &made {
            g.lay(&mut self.model.meshes[0].prims[OWN + i]);
            if let Some(hat) = self.hat.as_ref().filter(|_| self.worn[*i].id() == "base_eyepatch") {
                hat.hide(&mut self.model.meshes[0].prims[OWN + i]);
            }
            self.worn[*i].shape(&self.model.meshes[0].prims[OWN + i]);
            if self.worn[*i].slot() == crate::gear::EYEWEAR && let Some(k) = self.worn.iter().position(|p| p.slot() == crate::gear::LENSES) {
                self.worn[k].cut = self.worn[*i].cut;
                self.worn[k].color = self.worn[*i].finish.and_then(|f| f.trim);
                g.glaze(&mut self.model.meshes[0].prims[OWN + k]);
            }
            if let Some(k) = hair {
                let p = &self.worn[k];
                g.press(&mut self.model.meshes[0].prims[OWN + k], &|v| p.is_beard(v));
            }
        }
        self.gear = made;
    }

    /// Long hair in one sheet lies over what is worn.
    fn drape_hair(&mut self) {
        let Some(i) = self.worn.iter().position(|p| p.slot() == "hair" && p.is_grown()) else { return };
        let (before, rest) = self.model.meshes[0].prims.split_at_mut(OWN + i);
        let (hair, after) = rest.split_first_mut().expect("its mesh");
        // The skin's mesh is laid later: a shirt or a dress there always is over it.
        let over: Vec<&Prim> = self.worn.iter().enumerate().filter(|x| matches!(x.1.slot(), "top" | "whole" | "outer" | "under_top")).map(|(k, _)| if k < i { &before[OWN + k] } else { &after[k - i - 1] }).collect();
        let (locks, kind) = self.worn[i].hanging();
        if !locks.is_empty() {
            let body = self.body;
            let part = &body.parts[0];
            let tris: Vec<[usize; 3]> = body.indices[part.start..part.start + part.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().all(|v| {
                // Hair goes over the ears, and isn't held off by them.
                (1.0..7.6).contains(&body.base[*v].y) && !crate::groom::in_ear(&body.base[*v])
            })).collect();
            let mut n = vec![Vec3::ZERO; self.bare.len()];
            for t in &tris {
                let x = (self.bare[t[1]] - self.bare[t[0]]).cross(self.bare[t[2]] - self.bare[t[0]]);
                t.iter().for_each(|v| n[*v] += x);
            }
            let mut on = crate::wear::Under::default();
            let skin = tris.iter().map(|t| (t.map(|v| self.bare[v]), t.map(|v| n[v].normalize_or_zero())));
            let worn = over.iter().flat_map(|p| {
                let n = p.normals.as_ref().expect("clothes have normals");
                p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).map(move |t| (t.map(|i| p.positions[i]), t.map(|i| n[i])))
            });
            on.add(skin.chain(worn));
            let joint = &body.joints[body.joint("mixamorig:Head").expect("a head")];
            let middle = |of: &[usize]| of.iter().map(|v| self.bare[*v]).sum::<Vec3>() / of.len().max(1) as f32;
            let (low, high) = (middle(&joint.head), middle(&joint.tail));
            // From the ears down.
            let tall = high.y - low.y;
            crate::settle::settle(hair, &locks, &on, (low.y + 0.42 * tall, low.y + 0.12 * tall), low.lerp(high, 0.45), kind);
            return;
        }
        if !self.worn[i].is_sheet() {
            return;
        }
        // The jaw, the ears and the neck.
        // Long ears come through it.
        let (body, mut bare) = (self.body, self.bare.clone());
        self.ears.iter().for_each(|(v, by)| bare[*v] -= *by);
        let part = &body.parts[0];
        let mut skin = Under::default();
        skin.add(body.indices[part.start..part.start + part.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().all(|v| body.base[*v].y > 5.95)).map(|t| (t.map(|v| bare[v]), [Vec3::Y; 3])));
        let head = &body.joints[body.joint("mixamorig:Head").expect("a head")].head;
        let middle = head.iter().map(|v| bare[*v].z).sum::<f32>() / head.len().max(1) as f32;
        self.worn[i].drape_over(&over, (middle, &skin), hair);
    }

    /// The outside of something worn: its triangles, the ways out at its corners, and itself.
    fn surface_of(&self, i: usize) -> (&[[u32; 3]], &[Vec3], &Prim) {
        let prim = &self.model.meshes[0].prims[OWN + i];
        let outer = self.worn[i].sewn.as_ref().map_or(prim.indices.len() / 3, |g| g.outer);
        (&prim.indices.as_chunks::<3>().0[..outer], prim.normals.as_ref().unwrap(), prim)
    }

    /// What they wear on body and feet as it lies at rest: each of its triangles, facing the way it does.
    pub fn cloth(&self) -> Vec<[Vec3; 3]> {
        let laid = self.worn.iter().zip(&self.model.meshes[0].prims[OWN..]).filter(|x| matches!(x.0.slot(), "top" | "bottom" | "whole" | "outer" | "shoes"));
        laid.flat_map(|(_, p)| {
            let n = p.normals.as_ref().unwrap();
            p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|v| v as usize)).map(|t| {
                let [a, b, c] = t.map(|v| p.positions[v]);
                if (b - a).cross(c - a).dot(n[t[0]] + n[t[1]] + n[t[2]]) < 0.0 { [a, c, b] } else { [a, b, c] }
            })
        }).collect()
    }

    /// What is well under a jacket isn't drawn, so it can't come through.
    fn leave_out(&mut self) {
        let Some((p, g, cut)) = self.worn.iter().find(|p| p.slot() == "outer").and_then(|p| Some((p, p.sewn.as_ref()?, p.cut?))) else { return };
        let gaps = p.gaps();
        let low = g.at.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        // One sees a way in at the neck, the sleeves and an open front, and none up its hem.
        let deep = |p: Vec3, arm: f32| if arm > 0.2 || p.y > g.pit - 0.03 || cut.open && p.z > 0.0 && p.x.abs() < if p.y < low + 0.05 { 0.075 } else { 0.13 } { 0.03 } else { -0.004 };
        for (_, prim) in self.worn.iter().zip(&mut self.model.meshes[0].prims[OWN..]).filter(|x| matches!(x.0.slot(), "top" | "bottom" | "whole")) {
            let part: Vec<[f32; 4]> = prim.joints.as_ref().unwrap().iter().zip(prim.weights.as_ref().unwrap()).map(|(b, w)| crate::tailor::held_by(b, *w)).collect();
            let mut gone = vec![false; part.len()];
            g.covers_of(&prim.positions, prim.normals.as_ref().unwrap(), &part, deep, true).into_iter().for_each(|v| gone[v] = true);
            // Its hem is level.
            prim.positions.iter().zip(&part).zip(&mut gone).for_each(|((p, k), gone)| *gone |= deep(*p, k[0]) < 0.0 && p.y > low + 0.012);
            prim.positions.iter().zip(&mut gone).for_each(|(p, gone)| *gone &= !gaps.at(*p));
            prim.indices = prim.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|v| gone[*v as usize])).flatten().copied().collect();
            // And what still stands out through it goes in under it.
            g.press_in(&mut prim.positions, &part, &prim.indices.clone());
        }
    }

    /// Whether its top is tucked into its bottom: only one Wundur cuts can be.
    pub(crate) fn tucked(&self) -> bool {
        self.worn.iter().any(|p| p.slot() == "top" && p.cut.is_some_and(|c| c.tucked)) && self.worn.iter().any(|p| p.slot() == "bottom")
    }

    /// The way out of the skin at each position (none where there is no skin).
    fn ways_out(&self) -> Vec<Vec3> {
        let skin = &self.body.parts[0];
        let mut out = vec![Vec3::ZERO; self.bare.len()];
        for t in self.body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let t = t.map(|i| self.body.verts[i as usize] as usize);
            let x = (self.bare[t[1]] - self.bare[t[0]]).cross(self.bare[t[2]] - self.bare[t[0]]);
            t.iter().for_each(|v| out[*v] += x);
        }
        out.iter_mut().for_each(|n| *n = n.normalize_or_zero());
        out
    }

    /// Whether it is seen as a mannequin: where it is one, and would stand in its underwear.
    fn is_mannequin(&self) -> bool {
        let man = self.settings.of("masculine") >= crate::skin::MAN;
        let on = |slot: &str| self.wear.get(slot).is_some_and(|w| w.cut.is_some()) || self.worn.iter().any(|p| p.slot() == slot);
        let bare = |over: &str, under: &str| ![over, "whole", under].into_iter().any(on);
        self.settings.is_mannequin() && (bare("bottom", "under_bottom") || !man && bare("top", "under_top"))
    }

    /// What is painted on the skin, above and below: what is worn under the clothes; else nothing
    /// while clothes hide the skin there, and where they don't, a plain cover. Nobody is ever
    /// undressed.
    fn find_under(&self) -> [Option<Layer>; 2] {
        let man = self.settings.of("masculine") >= crate::skin::MAN;
        std::array::from_fn(|half| {
            if let Some(w) = self.wear.get(["under_top", "under_bottom"][half])
                && let Some(cut) = w.cut
            {
                return Some(Layer::of(half, &cut, w.color));
            }
            if man && half == 0 {
                return None;
            }
            let over: Vec<usize> = (0..self.worn.len()).filter(|i| self.worn[*i].slot() == ["top", "bottom"][half] || self.worn[*i].slot() == "whole").collect();
            if half == 1 && over.iter().any(|i| self.worn[*i].is_skirt()) {
                // One may see up it, and not down a low waist.
                return Some(Layer { long: -1.0, ..crate::under::cover(half, true, man) });
            }
            if over.is_empty() {
                // A mannequin has nothing to cover.
                return (!self.is_mannequin()).then(|| crate::under::cover(half, true, man));
            }
            if over.iter().any(|i| self.worn[*i].is_torn()) {
                // Through a hole.
                return Some(crate::under::cover(half, true, man));
            }
            // What isn't known to be under it may still not be seen.
            let open: Vec<usize> = crate::under::core()[half].iter().copied().filter(|v| !self.hidden[*v]).collect();
            if open.is_empty() {
                return None;
            }
            let (lo, hi) = open.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(self.bare[*v]), hi.max(self.bare[*v])));
            let cloth: Vec<[Vec3; 3]> = over
                .iter()
                .map(|i| &self.model.meshes[0].prims[OWN + i])
                .flat_map(|p| p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| p.positions[i as usize])))
                .filter(|t| t.iter().copied().reduce(Vec3::max).unwrap().cmpgt(lo - 0.15).all() && t.iter().copied().reduce(Vec3::min).unwrap().cmplt(hi + 0.15).all())
                .collect();
            let out = self.ways_out();
            open.iter().any(|v| crate::tailor::bared(&cloth, self.bare[*v], out[*v])).then(|| crate::under::cover(half, false, man))
        })
    }

    pub(crate) fn under(&mut self) -> [Option<Layer>; 2] {
        if self.under.is_none() {
            self.under = Some(self.find_under());
        }
        self.under.unwrap()
    }

    /// Have these tattoos, pictures of them being found from `dir`. What can't be drawn, and why.
    pub fn tattoo(&mut self, all: &[crate::Tattoo], dir: &std::path::Path) -> Vec<String> {
        let (changed, wrong) = self.inks.set(all, dir);
        self.inked |= changed;
        wrong
    }

    pub fn tattoos(&self) -> &[crate::Tattoo] {
        self.inks.all()
    }

    /// Make ready what painting such a character takes, while it is shaped and dressed: on
    /// another thread, which this doesn't wait for.
    pub fn warm(settings: Settings, wear: &Wear) {
        let undercut = wear.get("hair").is_some_and(|h| crate::wear::item("hair", &h.id).is_some_and(|i| i.is_undercut()));
        std::thread::spawn(move || {
            let look = Look::of(&settings, [None; 2]);
            std::thread::scope(|s| {
                s.spawn(|| crate::skin::Packed::warm(&look));
                if undercut {
                    s.spawn(|| crate::hairdo::warm(crate::hairdo::Shape::of(&settings)));
                }
                if look.much.iter().any(|k| *k > 0.0) {
                    s.spawn(crate::painting::warm);
                }
            });
        });
    }

    /// Have all of the skin's pictures made anew when it is next painted: somebody drew on them.
    pub fn unpaint(&mut self) {
        (self.painted, self.unhurt) = (None, [None, None]);
    }

    /// Paint the skin for the settings: before drawing it. Nothing is done when it hasn't
    /// changed.
    pub fn paint(&mut self) {
        let under = self.under();
        let mut want = Look::of(&self.settings, under);
        want.mannequin = self.is_mannequin();
        want.crease = self.dip / DEEPEST;
        want.crease_up = if self.dip > 0.0 { self.settings.of("neckline_height") } else { 0.0 };
        want.scalp = self.wear.get("hair").filter(|h| crate::wear::item("hair", &h.id).is_some_and(|i| i.is_undercut() || i.id == crate::grown::SWEPT)).map(|h| (crate::hairdo::shadowed(h.color.map_or([74, 48, 33], |c| c.0), self.settings.of("scalp_dark")), self.settings.of("stubble"), crate::hairdo::Shape { strands: h.id == crate::grown::SWEPT, ..crate::hairdo::Shape::of(&self.settings) }));
        want.roots = self.wear.get("hair").and_then(|h| Some((h.color, crate::wear::item("hair", &h.id).filter(|i| i.is_grown() && i.id != crate::grown::SWEPT)?))).map(|(c, i)| crate::hairdo::Roots::of(&i.id, c.map_or([74, 48, 33], |c| c.0), &self.settings));
        // A beard is the hair's colour, or the brows' on a shaved head.
        let hair = ["hair", "brows"].iter().find_map(|s| self.wear.get(s)).and_then(|w| w.color).map_or([74, 48, 33], |c| c.0);
        let grey = self.settings.of("hair_grey");
        let hair = if grey > 0.0 { std::array::from_fn(|i| (hair[i] as f32 + ([172.0, 170.0, 166.0][i] - hair[i] as f32) * grey) as u8) } else { hair };
        want.beard = crate::beard::Beard::of(&self.settings, hair).map(|b| b.on_skin());
        // Where the brows and the hair are now.
        let id = |slot: &str| self.wear.get(slot).map(|w| w.id.clone());
        let (from, ids) = (crate::painting::cast_by(&self.settings), [id("brows"), id("hair")]);
        let moved = crate::painting::casts(&want.much) && self.cast.as_ref().is_none_or(|c| c.0 != from || c.1 != ids);
        if moved || self.cast.is_none() {
            let hair = self.worn.iter().find(|p| p.slot() == "hair").filter(|_| moved).map(Piece::at_first);
let cast = crate::painting::Cast::new(&self.settings, ids[0].as_deref().filter(|_| moved), hair.as_deref());
            self.cast = Some((if moved { from } else { vec![] }, ids, cast));
        }
        if moved || self.inked || self.painted != Some(want) {
            let skins = self.skins.get_or_insert_with(Skins::read);
            skins.lay(&want);
            let was = self.painted;
            let mut px = skins.lay_out(&want);
            if want.natural > 0.0 {
                crate::natural::color(&mut px, want.natural, |i| skins.skin(&want, i));
            }
            if want.spots > 0.0 || want.worn > 0.0 {
                crate::aged::color(&mut px, want.spots, want.worn, |i| skins.skin(&want, i));
            }
            let pressed = want.creases.map(|c| c.press());
            if !self.inks.all().is_empty() {
                self.inks.paint(&mut px, &|i| skins.bare(i));
            }
            self.inked = false;
            skins.by_hand(&want, &mut px, &self.cast.as_ref().unwrap().2);
            if let Some(p) = &pressed {
                p.color(&mut px, self.settings.of("painted"), |i| skins.skin(&want, i));
            }
            if let Some(b) = want.beard {
                b.paint(&mut px, |i| skins.skin(&want, i));
            }
            if want.crease > 0.0 {
                shade_crease(&mut px, want.crease, want.crease_up);
            }
            if want.ink > 0.0 {
                lash_line(self.body, &mut px, want.ink);
            }
            if let Some((color, dark, shape)) = want.scalp {
                crate::hairdo::paint_scalp(&mut px, color, dark, shape);
            }
            if let Some(r) = &want.roots {
                crate::hairdo::paint_roots(&mut px, r);
            }
            self.model.images[0] = Some(crate::skin::picture(px));
            // Wounds are pressed into what the skin itself is, which is kept while there are any.
            let felt = self.inks.is_felt();
            for (i, same) in [(1, was.is_some_and(|w| w.same_relief(&want))), (2, was.is_some_and(|w| w.same_cover(&want)))] {
                let own = &mut self.unhurt[i - 1];
                if same && !felt && own.is_none() {
                    continue;
                }
                let whole = match own.take().filter(|_| same) {
                    Some(t) => t,
                    None if same => self.model.images[i].take().expect("it was painted"),
                    None => {
                        let own = if i == 1 { skins.relief(&want) } else { skins.touch(&want) };
                        match &pressed {
                            None => own,
                            Some(p) => {
                                let (w, h, mut px) = own.levels[0].clone();
                                let skin = |i| skins.skin(&want, i);
                                if i == 1 { p.relief(&mut px, skin) } else { p.shade(&mut px, w as usize, skin) }
                                Texture::new(image::RgbaImage::from_raw(w, h, px).expect("as large as it was"))
                            }
                        }
                    }
                };
                if felt {
                    let (w, h, mut px) = whole.levels[0].clone();
                    if i == 1 { self.inks.press(&mut px) } else { self.inks.shine(&mut px, w as usize) }
                    *own = Some(whole);
                    self.model.images[i] = Some(Texture::new(image::RgbaImage::from_raw(w, h, px).expect("as large as it was")));
                } else {
                    self.model.images[i] = Some(whole);
                }
            }
            self.painted = Some(want);
        }
        let drawn = (self.settings.of("painted_clothes"), self.settings.of("ink"));
        let (plain_cloth, plain_hair) = (0.85 * self.settings.of("toon_cloth"), 0.7 * self.settings.of("toon_hair"));
        // Lit evenly, hair has no light of its own drawn on it. Grey streaks stay.
        let plain_grown = if hair_greys(&self.settings) { 0.0 } else { 0.75 * self.settings.of("toon_light") };
        // Lashes run together into the line painted there.
        let lashes = (self.settings.of("paint_lash") * self.settings.of("paint_all") * 1.4).max(self.settings.of("toon_lashes") * (1.2 + self.settings.of("masculine"))).min(1.0);
        let strands = self.worn.iter().map(|p| p.strands).fold(0.0, f32::max);
        let soft = self.settings.of("brow_soft");
        let variety = self.worn.iter().map(|p| p.styled.hair.variety + 2.0 * p.styled.hair.sides).fold(0.0, f32::max);
        // Grey hair has its colour in its picture.
        let hair = crate::wear::Styled::of(&self.settings);
        let (g, worn) = (hair.grey, self.wear.get("hair"));
        let grey = if worn.is_some() && g.is_any() { [g.all, g.temples, g.streak, 1.0 + g.side, g.width, 1.0 + worn.as_ref().and_then(|w| w.color).map_or(-0.5, |c| u32::from_be_bytes([0, c.0[0], c.0[1], c.0[2]]) as f32)] } else { [0.0; 6] };
        let now = [drawn.0, drawn.1, lashes, strands, soft, variety, if worn.is_some() { hair.fine } else { 0.0 }, grey[0], grey[1], grey[2], grey[3], grey[4], grey[5], self.settings.of("brow_hairs"), if soft > 0.0 { self.settings.of("brow_taper") } else { 0.0 }, if worn.is_some() { hair.ink[0] } else { 0.0 }, if worn.is_some() && hair.ink[0] > 0.0 { hair.ink[1] } else { 0.0 }, plain_cloth, plain_hair, plain_grown];
        if self.drawn != Some(now) && (self.drawn.is_some() || now != [0.0; 20]) {
            let prims = &self.model.meshes[0].prims;
            let made: Vec<(usize, Texture)> = std::thread::scope(|s| {
                let all: Vec<_> = self.worn.iter().enumerate().filter(|p| !matches!(p.1.slot(), "eyes" | crate::mouth::SLOT | crate::wet::SLOT | crate::gear::LENSES | crate::growths::HORNS | crate::growths::TAIL) && p.1.finish.is_none()).map(|(i, p)| s.spawn(move || {
                    // Hair that is grown has fewer strands to begin with, and grey keeps its streaks.
                    let much = match p.slot() { "hair" if p.is_grown() => plain_grown, "hair" if !g.is_any() => plain_hair, s if crate::doc::is_clothes(s) => plain_cloth, _ => 0.0 };
                    (i, p.finer(p.plainer(p.drawn(p.picture(), &prims[OWN + i], drawn.0, if p.slot() == "lashes" { drawn.1.max(lashes) } else { drawn.1 }, lashes), much)))
                })).collect();
                all.into_iter().map(|t| t.join().unwrap()).collect()
            });
            made.into_iter().for_each(|(i, t)| self.model.images[PICTURES + EACH * i] = Some(t));
        }
        self.drawn = Some(now);
        self.finish(drawn);
        self.shade_eyes();
        let teeth = crate::mouth::Teeth::of(&self.settings);
        if teeth.drawn() != self.toothed && let Some(i) = self.worn.iter().position(|p| p.slot() == crate::mouth::SLOT) {
            self.toothed = teeth.drawn();
            self.model.images[PICTURES + EACH * i] = Some(crate::mouth::picture(&teeth));
            self.model.images[PICTURES + EACH * i + 2] = Some(crate::mouth::touch(&teeth));
        }
        self.draw_growths(drawn);
    }

    /// The pictures of horns, tusks and a tail, when they are to look otherwise.
    fn draw_growths(&mut self, (painted, ink): (f32, f32)) {
        if !self.worn.iter().any(|p| crate::growths::is(p.slot())) {
            return;
        }
        // A tail is as the skin is, where nothing is on it.
        let n = sheet::N;
        let px = &self.model.images[0].as_ref().expect("skin is painted first").levels[0];
        let (wide, at) = (px.0 as usize, (n * 38 / 100, n * 17 / 100));
        let mut skin = Vec3::ZERO;
        for y in at.1 - 12..at.1 + 12 {
            for x in at.0 - 12..at.0 + 12 {
                let i = (y * wide + x) * 4;
                skin += Vec3::new(px.2[i] as f32, px.2[i + 1] as f32, px.2[i + 2] as f32) / (255.0 * 24.0 * 24.0);
            }
        }
        let now = crate::growths::Drawn { of: crate::growths::Growths::of(&self.settings), skin, look: [painted, ink] };
        if self.grown == Some(now) {
            return;
        }
        self.grown = Some(now);
        for (i, p) in self.worn.iter().enumerate().filter(|x| crate::growths::is(x.1.slot())) {
            let [color, relief] = crate::growths::pictures(p.slot(), &now.of, skin, painted, ink);
            (self.model.images[PICTURES + EACH * i], self.model.images[PICTURES + EACH * i + 1]) = (Some(color), Some(relief));
        }
    }

    /// Paint the clothes Wundur makes, those that changed.
    fn finish(&mut self, (painted, ink): (f32, f32)) {
        let crease = self.settings.of("crease_ink");
        let plain = self.settings.of("toon_cloth");
        let prims = &self.model.meshes[0].prims;
        let made: Vec<_> = std::thread::scope(|s| {
            let finished = &self.finished;
            let all: Vec<_> = (self.worn.iter().enumerate())
                .filter_map(|(i, p)| {
                    let mut f = p.finish?;
                    f.texture *= 1.0 - plain;
                    if crate::doc::is_on_head(p.slot()) {
                        let id = p.id();
                        let hat: &dyn crate::hats::Made = if p.slot() == crate::hats::SLOT { self.hat.as_ref()? } else { &self.gear.iter().find(|g| g.0 == i)?.1 };
                        let want = Finished { finish: f, color: p.color, painted, plain, ink, crease: 0.0, laid: crate::hats::Made::laid(hat) ^ self.inks.on_worn(), trims: p.trims() };
                        let inks = &self.inks;
                        return (finished[i] != Some(want)).then(|| s.spawn(move || {
                            let [mut color, relief, rough] = crate::hats::pictures(hat, &f, p.color.unwrap_or_else(|| if crate::hats::is_hat(id) { crate::hats::usual_color(id) } else { crate::gear::usual_color(id) }), &inks.for_worn(), painted);
                            if painted > 0.0 || ink > 0.0 {
                                color = p.drawn(color, &prims[OWN + i], painted * (1.0 - plain), ink, 0.0);
                            }
                            (i, want, color, Some(relief), rough)
                        }));
                    }
                    let want = Finished { finish: f, color: p.color, painted, plain, ink, crease, laid: p.laid(&f, painted > 0.0 || ink > 0.0 || crease > 0.0), trims: p.trims() };
                    let was = finished[i];
                    (was != Some(want)).then(|| {
                        s.spawn(move || {
                            let new = was.is_none_or(|w| (w.finish.material, w.finish.seams, w.finish.texture, w.trims) != (f.material, f.seams, f.texture, want.trims) || w.laid != want.laid && p.is_drawn_on());
                            let ([mut color, rough], relief) = p.finished(&f, painted, new);
                            if painted > 0.0 || ink > 0.0 {
                                // Flat cloth has no shade in its hollows.
                                color = p.drawn(color, &prims[OWN + i], painted * (1.0 - plain), ink, 0.0);
                            }
                            color = p.creased(color, crease);
                            (i, want, color, relief, rough)
                        })
                    })
                })
                .collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        for (i, want, color, relief, rough) in made {
            let at = PICTURES + EACH * i;
            self.finished[i] = Some(want);
            self.model.images[at] = Some(color);
            self.model.images[at + 2] = Some(rough);
            if relief.is_some() {
                self.model.images[at + 1] = relief;
            }
        }
    }

    /// The lids shade the eyes: under the upper one. Worked out again when
    /// their shape changes, or what is drawn on them.
    fn shade_eyes(&mut self) {
        let Some(i) = self.worn.iter().position(|p| p.slot() == "eyes") else { return };
        let body = self.body;
        // The skin round the eyes: the same triangles in every shape.
        static LIDS: std::sync::OnceLock<Vec<[usize; 3]>> = std::sync::OnceLock::new();
        let lids = LIDS.get_or_init(|| {
            let part = |k: usize| body.indices[body.parts[k].start..body.parts[k].start + body.parts[k].len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize));
            let balls: Vec<Vec3> = part(1).flatten().map(|v| body.base[v]).collect();
            part(0).filter(|t| balls.iter().any(|b| b.distance_squared(body.base[t[0]]) < 0.12f32.powi(2))).collect()
        });
        let prim = &self.model.meshes[0].prims[OWN + i];
        let shape: Vec<Vec3> = prim.positions.iter().copied().chain(lids.iter().flatten().map(|v| self.bare[*v])).collect();
        let drawn = crate::eyes::Drawn::of(&self.settings);
        let wet = self.worn.iter().position(|p| p.slot() == crate::wet::SLOT);
        let water = crate::wet::much(&self.settings);
        // Laid anew, it isn't anywhere yet.
        let dry = wet.is_some_and(|w| self.model.meshes[0].prims[OWN + w].positions.iter().all(|p| *p == Vec3::ZERO)) || wet.is_some() && self.wetted != water;
        if shape == self.eyes.1 && drawn == self.eyes.2 && !dry {
            return;
        }
        let tris: Vec<([Vec3; 3], Vec3)> = lids.iter().map(|t| t.map(|v| self.bare[v])).map(|t| (t, (t[0] + t[1] + t[2]) / 3.0)).collect();
        let mut img = self.eyes.0.clone();
        let (w, h) = img.dimensions();
        let uv = self.worn[i].uv();
        // The lids' shade goes with the lids (`wet`), or the eyes have it painted on: dry ones, and those under
        // other lids than the body's own.
        let painted = wet.is_none() || self.given.is_some();
        // Each eye has a square of the picture, its iris in the middle.
        let iris = self.worn[i].iris();
        let eyes = [0.5f32, 1.5].map(|m| {
            let place = |x: f32, y: f32| {
                let q = Vec2::new(x, y) * h as f32;
                prim.indices.as_chunks::<3>().0.iter().find_map(|t| {
                    let p = t.map(|i| uv[i as usize] * Vec2::new(w as f32, h as f32));
                    let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
                    let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
                    (area.abs() > 1e-6 && k.iter().all(|k| *k >= -1e-3)).then(|| (0..3).map(|i| prim.positions[t[i] as usize] * k[i]).sum::<Vec3>())
                })
            };
            let (middle, edge) = (place(m, 0.5)?, place(m, 0.5 + iris)?);
            let mut eye = crate::eyes::Eye { middle, iris: middle.distance(edge), lid: None, shade: None };
            let near = |p: &Vec3| p.x * middle.x > 0.0;
            let ball: Vec<Vec3> = prim.positions.iter().copied().filter(near).collect();
            let lids: Vec<[Vec3; 3]> = tris.iter().filter(|t| near(&t.1)).map(|t| t.0).collect();
            if painted {
                let tris: Vec<[Vec3; 3]> = prim.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| prim.positions[i as usize])).filter(|t| near(&t[0])).collect();
                let lid = crate::eyes::Lid::new(&ball, middle, eye.iris, &lids, true);
                eye.shade = Some(crate::eyes::Shade::new(&eye, lid, &tris, &lids));
            }
            eye.lid = Some(crate::eyes::Lid::new(&ball, middle, eye.iris, &lids, false));
            Some(eye)
        });
        let plain = drawn == Default::default();
        let water = wet.map(|w| {
            let side = eyes.each_ref().map(|e| e.as_ref().map_or(0.0, |e| e.middle.x));
            let balls: [Vec<[Vec3; 3]>; 2] = std::array::from_fn(|k| prim.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| prim.positions[i as usize])).filter(|t| t[0].x * side[k] > 0.0).collect());
            let round: [Vec<[Vec3; 3]>; 2] = std::array::from_fn(|k| tris.iter().filter(|t| t.1.x * side[k] > 0.0).map(|t| t.0).collect());
            let of = std::array::from_fn(|k| eyes[k].as_ref().map(|e| crate::wet::Eye { middle: e.middle, iris: e.iris, ball: &balls[k], lids: &round[k] }));
            let mut to = self.model.meshes[0].prims[OWN + w].clone();
            crate::wet::lay(&of, water, !painted, (prim.joints.as_ref().unwrap()[0], prim.weights.as_ref().unwrap()[0]), &mut to);
            (w, to)
        });
        for t in prim.indices.as_chunks::<3>().0 {
            let p = t.map(|i| uv[i as usize] * Vec2::new(w as f32, h as f32));
            let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let (lo, hi) = (p[0].min(p[1]).min(p[2]).max(Vec2::ZERO), p[0].max(p[1]).max(p[2]));
            for y in lo.y as u32..=(hi.y as u32).min(h - 1) {
                for x in lo.x as u32..=(hi.x as u32).min(w - 1) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
                    // The edge a texel is on belongs to one side of it.
                    if k.iter().zip([0, 1, 2]).all(|(v, e)| *v > 0.0 || *v == 0.0 && t[(e + 1) % 3] < t[(e + 2) % 3]) {
                        let from = self.eyes.0.get_pixel(x, y).0;
                        let eye = eyes[(x / h) as usize & 1].as_ref();
                        let at = (0..3).map(|i| prim.positions[t[i] as usize] * k[i]).sum::<Vec3>();
                        let open = eye.map_or(0.87, |e| e.light(at));
                        // What is left is warm: it came through the lid.
                        let left = [0.34, 0.24, 0.22].map(|l| l + (1.0 - l) * (open * 1.15).min(1.0));
                        let eye = eye.filter(|_| !plain);
                        let mut c = [0, 1, 2].map(|c| from[c] as f32);
                        if let Some(eye) = eye {
                            let out = (q / h as f32 - Vec2::new((x / h) as f32 + 0.5, 0.5)).length() / iris;
                            c = drawn.iris(c, at, out, eye);
                        }
                        c = [0, 1, 2].map(|i| c[i] * left[i]);
                        if let Some(eye) = eye {
                            c = drawn.over(c, at, eye);
                        }
                        img.put_pixel(x, y, image::Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255]));
                    }
                }
            }
        }
        self.model.images[PICTURES + EACH * i] = Some(Texture::new(img));
        (self.eyes.1, self.eyes.2) = (shape, drawn);
        let much = crate::wet::much(&self.settings);
        if let Some((w, to)) = water {
            self.model.meshes[0].prims[OWN + w] = to;
            if self.wetted != much {
                self.model.images[PICTURES + EACH * w] = Some(crate::wet::picture(much));
            }
            // How it goes with a face is worked out from where it lies: for those that are known, again.
            if !self.known.is_empty() {
                self.known.clear();
                self.model.meshes[0].prims.iter_mut().for_each(|p| p.shapes.clear());
                let on: Vec<&'static str> = self.face.iter().flatten().map(|f| f.0).collect();
                self.learn(&on);
            }
        }
        self.wetted = much;
    }

    #[cfg(test)]
    pub(crate) fn sewn(&self) -> impl Iterator<Item = &crate::tailor::Garment> {
        self.worn.iter().filter_map(|p| p.sewn.as_ref())
    }

    /// Which hair they wear.
    pub(crate) fn hair(&self) -> Option<String> {
        self.wear.get("hair").map(|h| h.id)
    }

    /// What is worn, in the order it is drawn.
    pub(crate) fn slots(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.worn.iter().map(Piece::slot)
    }

    /// Where each of [`crate::HANDLES`] is as they stand, on their left and on their right (the
    /// same for one on the middle), and which way the skin faces there.
    pub fn handles(&self) -> Vec<[(Vec3, Vec3); 2]> {
        static AT: std::sync::OnceLock<Vec<[usize; 2]>> = std::sync::OnceLock::new();
        let at = AT.get_or_init(|| {
            let skin = &self.body.parts[0];
            let drawn: std::collections::BTreeMap<u16, usize> = self.body.indices[skin.start..skin.start + skin.len].iter().map(|i| (self.body.verts[*i as usize], *i as usize)).collect();
            crate::handles::places().iter().map(|p| p.map(|v| drawn[&(v as u16)])).collect()
        });
        let skin = &self.model.meshes[0].prims[0];
        let normals = skin.normals.as_ref().expect("the skin has normals");
        at.iter().map(|p| p.map(|i| (self.bare[self.body.verts[i] as usize], normals[i]))).collect()
    }

    /// The skin where hair grows, as it stands: which way it is from the skull's middle on the
    /// body as it was made, where it is now, and the way out.
    pub fn scalp(&self) -> Vec<(Vec3, Vec3, Vec3)> {
        static AT: std::sync::OnceLock<Vec<(usize, Vec3)>> = std::sync::OnceLock::new();
        let at = AT.get_or_init(|| {
            let skin = &self.body.parts[0];
            let drawn: std::collections::BTreeMap<u16, usize> = self.body.indices[skin.start..skin.start + skin.len].iter().map(|i| (self.body.verts[*i as usize], *i as usize)).collect();
            drawn.into_iter().filter_map(|(v, i)| {
                let p = self.body.base[usize::from(v)];
                let (az, el) = crate::hairdo::round(p);
                // Not the ears, nor what is inside the head.
                (p.y > 6.6 && el > crate::grown::first(az) - 4.0 && crate::hairdo::Skull::get().off(p).abs() < 0.12).then(|| (i, (p - crate::hairdo::MIDDLE).normalize_or_zero()))
            }).collect()
        });
        let normals = self.model.meshes[0].prims[0].normals.as_ref().expect("the skin has normals");
        at.iter().map(|(i, way)| (*way, self.bare[self.body.verts[*i] as usize], normals[*i])).collect()
    }

    /// The pupils, their left and their right, as they stand.
    pub fn pupils(&self) -> [Vec3; 2] {
        crate::likeness::pupils(&self.bare, SCALE)
    }

    /// From the floor to the top of the head, standing (metres).
    pub fn height(&self) -> f32 {
        self.model.meshes[0].prims[0].positions.iter().map(|p| p.y).fold(0.0, f32::max)
    }

    pub fn triangles(&self) -> usize {
        self.model.meshes[0].prims[..self.things()].iter().map(|p| p.indices.len() / 3).sum()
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

    /// The skin as it stands: each point's place, the way out, and the bones it moves with; and
    /// beside them how thick the clothes over each are.
    #[allow(clippy::type_complexity)]
    pub(crate) fn surface(&self) -> (Vec<(Vec3, Vec3, [u16; 4], [f32; 4])>, Vec<f32>) {
        let body = self.body;
        let skin = &body.parts[0];
        let tris = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize));
        let mut out = vec![Vec3::ZERO; self.bare.len()];
        for t in tris {
            let x = (self.bare[t[1]] - self.bare[t[0]]).cross(self.bare[t[2]] - self.bare[t[0]]);
            t.iter().for_each(|v| out[*v] += x);
        }
        let of: Vec<usize> = (0..out.len()).filter(|v| out[*v] != Vec3::ZERO).collect();
        let points: Vec<_> = of.iter().map(|v| (self.bare[*v], out[*v].normalize_or(Vec3::Y), body.bones[*v], body.weights[*v].to_array())).collect();
        // A grid of them, for the nearest to each bit of cloth.
        const CELL: f32 = 0.03;
        let (lo, hi) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
        let size = ((hi - lo) / CELL).as_ivec3() + 1;
        let cell = |p: Vec3| ((p - lo) / CELL).floor().as_ivec3();
        let mut cells = vec![vec![]; (size.x * size.y * size.z) as usize];
        points.iter().enumerate().for_each(|(i, p)| { let c = cell(p.0); cells[((c.y * size.z + c.z) * size.x + c.x) as usize].push(i); });
        let clothes: Vec<_> = self.worn.iter().zip(&self.model.meshes[0].prims[OWN..]).filter(|x| crate::doc::is_clothes(x.0.slot())).map(|x| x.1).collect();
        let over = |prim: &Prim| {
            let mut thick = vec![0f32; points.len()];
            let at = |t: &[u32; 3]| t.map(|i| prim.positions[i as usize]);
            crate::wear::all_over(prim.indices.as_chunks::<3>().0.iter().map(|t| (at(t), [Vec3::Y; 3])), |p, _| {
                let c = cell(p);
                let mut best = (f32::MAX, 0);
                for y in (c.y - 1).max(0)..(c.y + 2).min(size.y) {
                    for z in (c.z - 1).max(0)..(c.z + 2).min(size.z) {
                        for x in (c.x - 1).max(0)..(c.x + 2).min(size.x) {
                            for i in &cells[((y * size.z + z) * size.x + x) as usize] {
                                let d = points[*i].0.distance_squared(p);
                                if d < best.0 {
                                    best = (d, *i);
                                }
                            }
                        }
                    }
                }
                if best.0 < f32::MAX {
                    let i = best.1;
                    thick[i] = thick[i].max((p - points[i].0).dot(points[i].1)).min(0.05);
                }
            });
            thick
        };
        let mut thick = vec![0f32; points.len()];
        std::thread::scope(|s| {
            let parts: Vec<_> = clothes.iter().map(|p| s.spawn(|| over(p))).collect();
            parts.into_iter().for_each(|t| thick.iter_mut().zip(t.join().unwrap()).for_each(|(a, b)| *a = a.max(b)));
        });
        (points, thick)
    }

    fn reshape(&mut self) {
        if self.waits {
            return;
        }
        let body = self.body;
        self.known.clear();
        self.model.meshes[0].prims.iter_mut().for_each(|p| p.shapes.clear());
        let used = limited(&self.settings).settings;
        let mut pos = match &self.given {
            Some(given) => given.iter().map(|g| *g / SCALE).collect(),
            None => shaped(body, &self.settings, &used),
        };
        let skin = &body.parts[0];
        on_floor(body, &mut pos);
        if self.worn.iter().any(|p| p.slot() == "top" && p.cut.is_some_and(|c| c.drape > -1.0)) {
            // A shirt that rests on the chest spans its small forms, as cloth does; the skin,
            // out of sight there, goes with it.
            let mut small = vec![false; pos.len()];
            crate::under::core()[0].iter().for_each(|v| small[*v] = true);
            let near: Vec<&(usize, Vec<usize>)> = self.cloth.iter().filter(|n| small[n.0]).collect();
            for _ in 0..80 {
                for (v, n) in &near {
                    pos[*v] = n.iter().map(|i| pos[*i]).sum::<Vec3>() / n.len() as f32;
                }
            }
        }
        self.ears = crate::ears::shape(&pos, &used);
        self.ears.iter().for_each(|(v, by)| pos[*v] += *by);
        crate::growths::lips(&mut pos, &used);
        close_mouth(&mut pos, &used);
        self.bare.clone_from(&pos);
        self.fit();
        if let Some(hat) = &self.hat {
            hat.press_ears(&mut pos);
        }
        self.bare_skin();
        let up = self.end_skin();
        let sunk = self.under_cloth(&up);
        self.ends.clone_from(&up);
        // It stands on its soles.
        let own = OWN;
        let soles = self.worn.iter().zip(&self.model.meshes[0].prims[own..]).filter(|x| x.0.slot() == "shoes");
        let under = soles.flat_map(|x| &x.1.positions).map(|p| p.y).fold(0.0, f32::min);
        if under < 0.0 {
            // (The water on the eyes is laid where they end up, and only when they change.)
            let worn = self.model.meshes[0].prims[own..].iter_mut().zip(&self.worn).filter(|x| x.1.slot() != crate::wet::SLOT).flat_map(|x| &mut x.0.positions);
            pos.iter_mut().chain(&mut self.bare).chain(worn).for_each(|p| p.y -= under);
        }
        // Over the suit, what cloth would bridge is smoothed away: in then out, so it keeps
        // its size.
        for (v, shares) in &self.flat {
            pos[*v] = shares.iter().map(|&(i, w)| pos[i] * w).sum();
        }
        let smooth = |pos: &mut [Vec3], of: &[(usize, Vec<usize>)], k: f32| {
            let moved: Vec<Vec3> = of.iter().map(|(v, near)| pos[*v] + (near.iter().map(|&i| pos[i]).sum::<Vec3>() / near.len() as f32 - pos[*v]) * k).collect();
            for ((v, _), p) in of.iter().zip(moved) {
                pos[*v] = p;
            }
        };
        [0.6, -0.62].repeat(6).into_iter().for_each(|k| smooth(&mut pos, &self.cloth, k));
        if self.is_mannequin() {
            // What is there is spanned from its edge, then lies as the rest does.
            let of: HashMap<usize, (usize, f32)> = crate::under::plainer().iter().map(|p| (p.0, (p.1, p.2))).collect();
            let near: Vec<&(usize, Vec<usize>)> = self.cloth.iter().filter(|n| of.contains_key(&n.0)).collect();
            let mut flat = pos.clone();
            for _ in 0..250 {
                for (v, n) in &near {
                    flat[*v] = n.iter().map(|i| flat[*i]).sum::<Vec3>() / n.len() as f32;
                }
            }
            let mut across = [(Vec3::MAX, Vec3::MIN); 3];
            for (v, _) in &near {
                let a = &mut across[of[v].0];
                *a = (a.0.min(flat[*v]), a.1.max(flat[*v]));
            }
            for (v, _) in &near {
                let (part, k) = of[v];
                let (lo, hi) = across[part];
                let from = ((flat[*v] - (lo + hi) * 0.5) / ((hi - lo) * 0.5).max(Vec3::splat(1e-4))).truncate().length_squared();
                pos[*v] = pos[*v].lerp(flat[*v], k) + Vec3::Z * crate::under::ROUND[part] * (1.0 - from).max(0.0).powi(2);
            }
            [0.6, -0.62].repeat(10).into_iter().for_each(|k| smooth(&mut pos, &self.cloth, k));
        }
        // Clothes lie as they were fitted; the skin goes in behind them.
        let dipped = self.neckline(&pos);
        self.dip = dipped.iter().map(|d| d.1).fold(0.0, f32::max);
        if self.dip > 0.0 {
            // Skin left out because cloth lies on it is seen past the cloth's edge once it goes in.
            let mut hidden = self.hidden.clone();
            dipped.iter().filter(|d| d.1 > 0.001).for_each(|d| hidden[d.0] = false);
            self.show_skin(&hidden);
        }
        dipped.iter().for_each(|(v, by)| pos[*v].z -= by);
        // Normals by position, so texture seams don't show. (What lies between the body's own corners
        // comes last of all.)
        let face = crate::face::Face::get();
        face.bare(&mut self.model.meshes[0].prims[0]);
        let prims = &mut self.model.meshes[0].prims;
        for (prim, part) in prims.iter_mut().zip(&body.parts[..OWN]) {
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
        // Skin under cloth, once it is known which way it faces: past the cloth's edge it is lit
        // as it was.
        let run = &body.indices[skin.start..skin.start + skin.len];
        let lo = run.iter().min().copied().unwrap_or(0) as usize;
        let prim = &mut self.model.meshes[0].prims[0];
        let (bones, weights) = (prim.joints.as_mut().unwrap(), prim.weights.as_mut().unwrap());
        let (uv, own) = (prim.uv0.as_mut().unwrap(), &crate::sheet::uv()[lo..]);
        let n = uv.len();
        uv.copy_from_slice(&own[..n]);
        if !up.is_empty() {
            // Its picture goes along, or it would slide on the skin that is seen.
            for t in run.as_chunks::<3>().0 {
                let t = t.map(|i| (i as usize - lo, body.verts[i as usize] as usize));
                for (i, v) in t {
                    if let Some((n, k)) = up.get(&v) && let Some((j, _)) = t.iter().find(|x| x.1 == *n) {
                        uv[i] = own[i].lerp(own[*j], *k);
                    }
                }
            }
        }
        for (i, p) in prim.positions.iter_mut().enumerate() {
            let v = body.verts[lo + i] as usize;
            (bones[i], weights[i]) = (body.bones[v], body.weights[v]);
            if let Some((n, k)) = up.get(&v) {
                *p = p.lerp(pos[*n], *k);
                let to: Vec<(u16, f32)> = body.bones[*n].into_iter().zip(body.weights[*n].to_array()).collect();
                lean(&mut bones[i], &mut weights[i], &to, *k);
            }
            if let Some((into, s)) = sunk.get(&v) {
                *p += *into;
                lean(&mut bones[i], &mut weights[i], &s.held, s.much);
            }
        }
        // Horns and a tail, on the skin as it is.
        let mut hair = self.worn.iter().zip(&self.model.meshes[0].prims[OWN..]).find_map(|(p, prim)| p.strung(prim)).unwrap_or_default();
        self.tail.clear();
        let growths = crate::growths::Growths::of(&self.settings);
        for (p, prim) in self.worn.iter().zip(&mut self.model.meshes[0].prims[OWN..]).filter(|x| crate::growths::is(x.0.slot())) {
            self.tail.extend(crate::growths::lay(p.slot(), &growths, &pos, body.joints.len() + hair.len(), prim));
        }
        hair.extend(self.tail.iter().cloned());
        even_light(&mut self.model.meshes[0].prims[0], self.settings.of("soft_face"));
        face.fill(&mut self.model.meshes[0].prims[0]);
        // Joints: where they are without that.
        dipped.iter().for_each(|(v, by)| pos[*v].z += by);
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
        self.help(hair.len());
        self.soften();
        self.outline();
        self.hang(hair);
    }

    /// Have the bones between the body's own hold what they do, if it is to have them: they come
    /// after `hair` others.
    fn help(&mut self, hair: usize) {
        self.helpers.clear();
        if self.settings.of("natural_joints") <= 0.0 {
            return;
        }
        let rest: Vec<(Vec3, Quat)> = self.rest.iter().map(|r| (r.at, r.turn)).collect();
        let joints = crate::joints::Joints::own();
        self.helpers = joints.bones(&rest);
        let (first, things) = (rest.len() + hair, self.things());
        let shoulders = joints.shoulders(&rest, first, &self.model.meshes[0].prims[0]);
        self.plain = self.model.meshes[0].prims[..things].iter_mut().map(|p| {
            let was = p.joints.clone().zip(p.weights.clone());
            joints.hold(&rest, first, p, &shoulders);
            was
        }).collect();
    }

    /// Everything held by the body's own bones alone again.
    fn let_go(&mut self) {
        for (p, was) in self.model.meshes[0].prims.iter_mut().zip(std::mem::take(&mut self.plain)) {
            if let Some((joints, weights)) = was.filter(|w| w.0.len() == p.positions.len()) {
                (p.joints, p.weights) = (Some(joints), Some(weights));
            }
        }
    }

    /// What of the body's own bones holds each corner of a part of the mesh.
    pub(crate) fn held_by(&self, part: usize) -> Option<(&[[u16; 4]], &[Vec4])> {
        let p = &self.model.meshes[0].prims[part];
        match self.plain.get(part).and_then(Option::as_ref) {
            Some((j, w)) => Some((j, w)),
            None => Some((p.joints.as_ref()?, p.weights.as_ref()?)),
        }
    }

    /// How far the skin goes in between the breasts, where a top would otherwise show it flat:
    /// each position, in metres. It only goes in, so nothing comes through the clothes; as deep
    /// as the bust stands out, and less in loose clothes, which hold nothing.
    fn neckline(&self, pos: &[Vec3]) -> Vec<(usize, f32)> {
        let much = self.settings.of("neckline_shape");
        let Some(top) = self.worn.iter().find(|p| matches!(p.slot(), "top" | "whole")).filter(|_| much > 0.0) else { return vec![] };
        let loose = top.cut.map_or(top.sits.loose, |c| c.fit).max(0.0);
        let (mut bust, mut above) = ((0.0, 0.0), (0.0, 0.0));
        let near = dips();
        for v in near {
            let p = self.body.base[*v];
            let add = |to: &mut (f32, f32)| *to = (to.0 + pos[*v].z, to.1 + 1.0);
            if (0.6..1.1).contains(&p.x.abs()) && (3.6..4.0).contains(&p.y) {
                add(&mut bust);
            } else if p.x.abs() < 0.6 && (4.8..5.0).contains(&p.y) {
                add(&mut above);
            }
        }
        let out = (bust.0 / bust.1 - above.0 / above.1 - FLAT).max(0.0);
        let deep = (0.004 + out * DEEP).min(DEEPEST) * much * (1.0 - 0.5 * loose);
        let up = self.settings.of("neckline_height");
        near.iter().map(|v| (*v, dip(self.body.base[*v], up) * deep)).filter(|d| d.1 > 0.0).collect()
    }

    /// Pose it with its eyes this far shut (0 to 1), until told otherwise. Its resting face, and
    /// what is written of it, stay as they are.
    pub fn shut_eyes(&mut self, much: f32) {
        self.wear_face(0, &[(crate::blink::NAME, much)]);
    }

    /// Pose it with its mouth in these of [`mouth::SOUNDS`](crate::mouth::SOUNDS), each that far
    /// (0 to 1), until told otherwise.
    pub fn say(&mut self, sounds: &[(&'static str, f32)]) {
        self.wear_face(1, sounds);
    }

    /// Pose it with these of its face's shapes ([`face::names`](crate::face::names)), each that far (0
    /// to 1), until told otherwise. What it says is added to it.
    pub fn express(&mut self, face: &[(&'static str, f32)]) {
        self.wear_face(2, face);
    }

    /// Give it faces of its own ([`CharacterDoc::faces`](crate::CharacterDoc::faces)), in place of those it
    /// had. What in them can't be is told in words.
    pub fn own_faces(&mut self, own: &crate::moods::Own) -> Vec<String> {
        let (faces, wrong) = crate::moods::Faces::read(own);
        if faces != self.faces {
            let old = std::mem::replace(&mut self.faces, faces);
            let other = |n: &str| old.parts(n) != self.faces.parts(n);
            // Those it is another way are worked out again.
            self.known.retain(|n| !other(n));
            self.model.meshes[0].prims.iter_mut().for_each(|p| p.shapes.retain(|s| !other(&s.name)));
            self.face[2].retain(|f| self.faces.named(f.0).is_some());
            let on: Vec<&'static str> = self.face[2].iter().map(|f| f.0).collect();
            self.learn(&on);
        }
        wrong
    }

    /// The ready faces there are for it: everyone's, and its own.
    pub fn faces(&self) -> &crate::moods::Faces {
        &self.faces
    }

    fn wear_face(&mut self, part: usize, on: &[(&'static str, f32)]) {
        self.face[part] = on.iter().map(|(n, k)| (*n, k.clamp(0.0, 1.0))).filter(|f| f.1 > 0.0).collect();
        let names: Vec<&'static str> = self.face[part].iter().map(|f| f.0).collect();
        self.learn(&names);
    }

    /// All the shapes its face has on, each once.
    pub(crate) fn face_on(&self) -> Vec<(&'static str, f32)> {
        let mut on: Vec<(&'static str, f32)> = vec![];
        for (n, k) in self.face.iter().flatten() {
            match on.iter_mut().find(|o| o.0 == *n) {
                Some(o) => o.1 = (o.1 + k).min(1.0),
                None => on.push((n, *k)),
            }
        }
        // Lids that are part of the way down already are shut at that much less.
        let mut left = on.iter().fold([1.0f32; 2], |[l, r], (n, k)| { let s = self.faces.shut(n); [l - s[0] * k, r - s[1] * k] }).map(|k| k.max(0.0));
        for (name, sides) in [("eyeBlinkLeft", 0..1), ("eyeBlinkRight", 1..2), (crate::blink::NAME, 0..2)] {
            if let Some(o) = on.iter_mut().find(|o| o.0 == name) {
                o.1 = left[sides.clone()].iter().copied().fold(o.1, f32::min);
                left[sides].iter_mut().for_each(|k| *k -= o.1);
            }
        }
        on
    }

    /// Work out the shapes its skin, its teeth and its tongue have as it speaks.
    #[cfg(test)]
    pub(crate) fn learn_speech(&mut self) {
        self.learn(&crate::mouth::SOUNDS.map(|s| s.0));
    }

    /// Work out the shape its skin and lashes have with the eyes shut.
    #[cfg(test)]
    pub(crate) fn learn_blink(&mut self) {
        self.learn(&[crate::blink::NAME]);
    }

    /// Work out these of its face's shapes for the face as it is: of the skin, of what lies on it and
    /// of what is behind it. Those that are known already stay as they are.
    pub(crate) fn learn(&mut self, names: &[&'static str]) {
        let names: Vec<&'static str> = names.iter().copied().filter(|n| !self.known.contains(n)).collect();
        if names.is_empty() {
            return;
        }
        self.known.extend(&names);
        let (body, face, things) = (self.body, crate::face::Face::get(), self.things());
        let ready = self.faces.clone();
        let places = &face.at[..];
        let find = |slot: &str| self.worn.iter().position(|p| p.slot() == slot).map(|i| OWN + i);
        let prims = &self.model.meshes[0].prims;
        let rest = prims[0].normals.clone().expect("the skin has normals");
        let (mut at, mut out) = (face.spread(&self.bare), vec![Vec3::Y; face.base.len()]);
        places.iter().zip(&prims[0].positions).for_each(|(v, p)| at[*v] = *p);
        places.iter().zip(&rest).for_each(|(v, n)| out[*v] = *n);
        // The eyeballs, their left's and right's.
        let eyes: Vec<[Vec3; 3]> = match find("eyes").map(|i| &prims[i]) {
            Some(e) => e.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| e.positions[i as usize])).collect(),
            None => body.indices[body.parts[1].start..body.parts[1].start + body.parts[1].len].as_chunks::<3>().0.iter().map(|t| t.map(|i| self.bare[body.verts[i as usize] as usize])).collect(),
        };
        let corners: Vec<Vec3> = eyes.iter().flatten().copied().collect();
        let balls = [1.0, -1.0].map(|side| crate::face::Ball::of(&corners, side));
        let two = [1.0, -1.0].map(|side| eyes.iter().filter(|t| t[0].x * side > 0.0).copied().collect::<Vec<_>>());
        let lids = crate::blink::Lids::new(&at, &face.head, &eyes);
        let blink = lids.as_ref().map_or_else(|| vec![Vec3::ZERO; at.len()], |l| l.by());

        // Those of the lids shut, both or one of them; and ready faces, whose lids may be part of the way.
        let (shut, muscles): (Vec<&'static str>, Vec<&'static str>) = names.iter().partition(|n| crate::face::shuts(n));
        let far = |name: &str| if crate::face::shuts(name) { [f32::from(name != "eyeBlinkRight"), f32::from(name != "eyeBlinkLeft")] } else { ready.shut(name) };
        let mut faces: Vec<Shape> = vec![];
        let mut lashes: Vec<Shape> = vec![];
        let mut shades: Vec<Shape> = vec![];
        let lash = find("lashes");
        if let Some(lids) = lids.as_ref().filter(|_| names.iter().any(|n| far(n) != [0.0; 2])) {
            let (skin, l) = lids.shut(&prims[0], places, lash.map(|i| &prims[i]));
            let of = |s: &Shape, p: &Prim, name: &str| {
                let far = far(name);
                let part = |all: &[Vec3]| all.iter().zip(&p.positions).map(|(d, p)| *d * far[usize::from(p.x < 0.0)]).collect::<Vec<_>>();
                Shape { name: name.into(), positions: part(&s.positions), normals: s.normals.as_deref().map(part) }
            };
            faces.extend(shut.iter().map(|n| of(&skin, &prims[0], n)));
            let some = || names.iter().filter(|n| far(n) != [0.0; 2]);
            if let (Some(i), Some(l)) = (lash, &l) {
                lashes.extend(some().map(|n| of(l, &prims[i], n)));
            }
            // And of their shade on the eyes.
            if let Some(i) = find(crate::wet::SLOT) {
                let mut positions = vec![Vec3::ZERO; prims[i].positions.len()];
                crate::wet::shade().for_each(|(v, _, upper)| positions[v] = lids.shade(prims[i].positions[v], upper));
                let s = Shape { name: crate::blink::NAME.into(), positions, normals: None };
                shades = some().map(|n| of(&s, &prims[i], n)).collect();
            }
        }

        // And of the muscles.
        let like = crate::face::Like::of(&self.bare);
        let still = crate::face::Still::skin(at.clone(), &out);
        let lid = |d: &mut Vec3, (b, p): (&Vec3, &Vec3), far: [f32; 2], k: f32| *d += *b * far[usize::from(p.x < 0.0)] * k;
        let moves: Vec<Vec<Vec3>> = std::thread::scope(|s| {
            let all: Vec<_> = muscles.iter().map(|name| {
                let (like, at, blink, two, balls, ready) = (&like, &at, &blink, &two, &balls, &ready);
                s.spawn(move || {
                    let (mut by, shut) = (crate::face::moved(name, ready.parts(name), like), ready.shut(name));
                    by.iter_mut().zip(blink.iter().zip(at)).for_each(|(d, b)| lid(d, b, shut, 1.0));
                    crate::face::off_the_eyes(at, &mut by, (blink, shut), two, balls, crate::face::looks(name));
                    by
                })
            }).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        // What of it isn't the lids' own way: lashes and shade have theirs for that.
        let besides: Vec<Vec<Vec3>> = muscles.iter().zip(&moves).map(|(name, by)| {
            let (mut by, shut) = (by.clone(), ready.shut(name));
            by.iter_mut().zip(blink.iter().zip(&at)).for_each(|(d, b)| lid(d, b, shut, -1.0));
            by
        }).collect();
        faces.extend(std::thread::scope(|s| {
            let all: Vec<_> = muscles.iter().zip(&moves).map(|(name, by)| {
                let (still, rest) = (&still, &rest);
                s.spawn(move || Shape { name: name.to_string(), positions: places.iter().map(|v| by[*v]).collect(), normals: Some(still.turned(by, places.iter().copied(), rest)) })
            }).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
        }));

        // What goes with the skin: brows, lashes, a beard, the water at the lower lids.
        let mut with: Vec<(usize, Vec<Shape>)> = vec![];
        let goes = |on: &[Option<([usize; 3], Vec3)>], moves: &[Vec<Vec3>]| -> Vec<Shape> {
            muscles.iter().zip(moves).filter_map(|(name, by)| {
                let positions: Vec<Vec3> = on.iter().map(|o| o.map_or(Vec3::ZERO, |(t, k)| by[t[0]] * k.x + by[t[1]] * k.y + by[t[2]] * k.z)).collect();
                positions.iter().any(|d| d.length_squared() > 1e-9).then(|| Shape { name: name.to_string(), positions, normals: None })
            }).collect()
        };
        for (i, p) in self.worn.iter().enumerate().map(|(i, p)| (OWN + i, p)).filter(|_| !muscles.is_empty()) {
            match p.slot() {
                "brows" => with.push((i, goes(&crate::face::beside(&p.on_packed(), 0.3), &moves))),
                "hair" if p.has_beard() => {
                    let roots = p.beard_roots();
                    let some: Vec<Vec3> = roots.iter().flatten().copied().collect();
                    let mut on = crate::face::beside(&some, 0.1).into_iter();
                    with.push((i, goes(&roots.iter().map(|r| r.and_then(|_| on.next().flatten())).collect::<Vec<_>>(), &moves)));
                }
                "lashes" => if let Some(lids) = &lids {
                    lashes.extend(goes(&lids.beside(&prims[i].positions, None), &besides));
                },
                crate::wet::SLOT => if let Some(lids) = &lids {
                    let line = crate::wet::at_the_lid();
                    let mut on = vec![None; prims[i].positions.len()];
                    let some: Vec<Vec3> = line.iter().map(|v| prims[i].positions[*v]).collect();
                    line.iter().zip(lids.beside(&some, Some(false))).for_each(|(v, o)| on[*v] = o);
                    let mut shapes = goes(&on, &besides);
                    // The shade goes as the lids' edges do, along the eye.
                    let on: Vec<_> = crate::wet::shade().map(|(_, edge, upper)| [(true, upper), (false, 1.0 - upper)].map(|(u, k)| lids.beside(&[prims[i].positions[edge]], Some(u))[0].filter(|_| k > 0.0).map(|(t, s)| (t, s * k)))).collect();
                    let put = |p: Vec3| { let k = usize::from(p.x < 0.0); balls[k].as_ref().map_or(p, |b| crate::wet::on_the_eye(&two[k], b, p).0) };
                    for (name, by) in muscles.iter().zip(&besides) {
                        let far: Vec<Vec3> = on.iter().map(|o| o.iter().flatten().map(|(t, k)| by[t[0]] * k.x + by[t[1]] * k.y + by[t[2]] * k.z).sum()).collect();
                        if far.iter().all(|d| d.length_squared() < 1e-9) {
                            continue;
                        }
                        let k = shapes.iter().position(|s| s.name == *name).unwrap_or_else(|| {
                            shapes.push(Shape { name: name.to_string(), positions: vec![Vec3::ZERO; prims[i].positions.len()], normals: None });
                            shapes.len() - 1
                        });
                        crate::wet::shade().zip(&far).for_each(|((v, ..), d)| {
                            let p = prims[i].positions[v];
                            shapes[k].positions[v] = put(p + *d) - put(p);
                        });
                    }
                    with.push((i, shapes));
                },
                _ => {}
            }
        }
        // The eyes turn, and the dome over each with it.
        for name in &muscles {
            let Some((side, by)) = crate::face::looks(name) else { continue };
            let Some(ball) = balls[usize::from(side < 0.0)] else { continue };
            for i in [find("eyes"), find(crate::wet::SLOT)].into_iter().flatten() {
                let p = &prims[i];
                let stays = if self.worn[i - OWN].slot() == crate::wet::SLOT { crate::wet::stays() } else { vec![] };
                let on = |v: usize| p.positions[v].x * side > 0.0 && stays.binary_search(&v).is_err();
                let turned = Shape {
                    name: name.to_string(),
                    positions: p.positions.iter().enumerate().map(|(v, q)| if on(v) { ball.turned(*q, by) - *q } else { Vec3::ZERO }).collect(),
                    normals: p.normals.as_ref().map(|n| n.iter().enumerate().map(|(v, n)| if on(v) { by * *n - *n } else { Vec3::ZERO }).collect()),
                };
                match with.iter_mut().find(|w| w.0 == i).and_then(|w| w.1.iter_mut().find(|s| s.name == *name)) {
                    // The water at its lid goes with that all the same.
                    Some(s) => {
                        s.positions.iter_mut().zip(&turned.positions).for_each(|(a, b)| *a += *b);
                        s.normals = turned.normals;
                    }
                    None => with.push((i, vec![turned])),
                }
            }
        }
        if let Some(i) = find(crate::growths::HORNS) {
            let growths = crate::growths::Growths::of(&self.settings);
            let shapes: Vec<Shape> = muscles.iter().zip(&moves).filter_map(|(name, by)| {
                let positions = crate::growths::spoken(&growths, &self.bare, &by[..self.bare.len()]);
                positions.iter().any(|d| d.length_squared() > 1e-9).then(|| Shape { name: name.to_string(), normals: Some(vec![Vec3::ZERO; positions.len()]), positions })
            }).collect();
            // Their outline goes with them.
            let before = self.worn[..i - OWN].iter().filter(|p| !unlined(p.slot())).count();
            if things + OWN + before < prims.len() {
                with.push((things + OWN + before, shapes.clone()));
            }
            with.push((i, shapes));
        }
        if let Some(i) = find(crate::mouth::SLOT) {
            with.push((i, crate::mouth::within(body, &self.bare, &prims[i], &like, &muscles, &ready)));
        }
        with.extend(lash.map(|i| (i, lashes)));
        with.extend(find(crate::wet::SLOT).map(|i| (i, shades)));
        if prims.len() > things {
            // The skin's outline, the first after everything else: what of the line would come out in
            // the wrong places goes back onto the skin.
            let hidden = crate::mouth::unlined(places, &rest);
            let wide = self.settings.of("outline") * 0.004;
            let line = crate::mouth::line(places);
            let back: Vec<Vec3> = hidden.iter().zip(&rest).zip(&line).map(|((k, n), l)| -*n * wide * *l * *k).collect();
            // As far as each parts the lips: many are on at once, and go together no further than that.
            let parts: Vec<f32> = muscles.iter().zip(&moves).map(|(name, by)| crate::mouth::parted(body, &self.bare, by).max(crate::mouth::raises(name, ready.parts(name)))).collect();
            let folded = crate::mouth::folded(places);
            with.push((things, faces.iter().cloned().map(|mut f| {
                let much = muscles.iter().position(|n| *n == f.name).map_or(0.0, |i| parts[i]);
                // The line stays as far off it whichever way the skin turns.
                f.positions.iter_mut().zip(f.normals.iter().flatten()).zip(&line).for_each(|((p, n), l)| *p += *n * wide * *l);
                f.positions.iter_mut().zip(&back).filter(|_| much > 0.0).for_each(|(p, b)| *p += *b * much);
                let folds = crate::mouth::folds(&f.name, ready.parts(&f.name));
                f.positions.iter_mut().zip(&folded).zip(&rest).zip(&line).filter(|_| folds != [0.0; 3]).for_each(|(((p, k), n), l)| *p -= *n * wide * *l * k.iter().zip(folds).map(|(k, f)| k * f).sum::<f32>());
                f
            }).collect()));
        }
        with.push((0, faces));

        let order = ready.names();
        let prims = &mut self.model.meshes[0].prims;
        for (i, shapes) in with {
            let all = &mut prims[i].shapes;
            all.extend(shapes);
            all.sort_by_key(|s| order.iter().position(|n| *n == s.name));
            // What two things do to it in one shape is one.
            all.dedup_by(|b, a| {
                let same = a.name == b.name;
                if same {
                    let sum = |a: &mut [Vec3], b: &[Vec3]| a.iter_mut().zip(b).for_each(|(a, b)| *a += *b);
                    sum(&mut a.positions, &b.positions);
                    match (&mut a.normals, b.normals.take()) {
                        (Some(a), Some(b)) => sum(a, &b),
                        (none, b) => *none = none.take().or(b),
                    }
                }
                same
            });
        }
    }

    /// Its model's triangles with these nodes placed by hand, and the face it has on.
    pub(crate) fn posed(&self, set: &[Option<Trs>]) -> Scene {
        pose_shaped(&self.model, None, set, &self.face_on())
    }

    /// Standing at rest, or `time` seconds into one of `clips`.
    pub fn pose(&self, clip: Option<(&Clips, usize, f32)>) -> Scene {
        let set: Vec<Option<Trs>> = clip.map(|(c, i, t)| self.swinging(c.pose(self, i, t), c, i, t, None)).unwrap_or_default();
        self.posed(&set)
    }

    /// `time` seconds into one of `clips`, with these joints turned further in the world, and all
    /// that hangs from them: to look to a side, or to nod.
    pub fn pose_turned(&self, (clips, clip, time): (&Clips, usize, f32), by: &[(usize, Quat)]) -> Scene {
        let mut set = clips.pose(self, clip, time);
        for (joint, turn) in by {
            let above = self.parent(*joint).map_or(Quat::IDENTITY, |p| self.world(&set)[p].1);
            if let Some(Some(at)) = set.get_mut(node_of(*joint)) {
                at.1 = (above.inverse() * *turn * above * at.1).normalize();
            }
        }
        self.posed(&self.swinging(set, clips, clip, time, None))
    }
}

/// Whether what is worn there has no outline.
fn unlined(slot: &str) -> bool {
    matches!(slot, "eyes" | "brows" | "lashes" | crate::mouth::SLOT | crate::wet::SLOT | crate::gear::LENSES)
}

/// A dark line where the lashes grow, drawn on the skin.
fn lash_line(body: &Body, px: &mut [u8], ink: f32) {
    static LINE: std::sync::OnceLock<Vec<(u32, f32)>> = std::sync::OnceLock::new();
    let line = LINE.get_or_init(|| {
        let lashes = Piece::new(crate::wear::item("lashes", "eyelashes01").expect("the usual lashes"), None, Default::default());
        let (at, lines) = lashes.roots(body);
        let at: Vec<Vec2> = at.into_iter().map(sheet::to_head).collect();
        let lines: Vec<_> = lines.into_iter().map(|l| (l, sheet::N as f32 / 255.0)).collect();
        crate::paint::lines(&at, &lines, sheet::N).into_iter().enumerate().filter(|x| x.1 > 0.0).map(|(i, k)| (sheet::texel(i) as u32, k)).collect()
    });
    let px = px.as_chunks_mut::<4>().0;
    for (i, k) in line {
        let p = &mut px[*i as usize];
        (0..3).for_each(|c| p[c] = (p[c] as f32 + (crate::paint::INK[c] - p[c] as f32) * k * ink * 0.9) as u8);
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

/// Each of `body.flat`'s positions as shares of those round the patch, carrying the curve
/// there across it as cloth would (a thin plate: the bend, not only the height, meets at the
/// edge). Worked out once: the patch's own shape is never used.
fn filled(body: &Body) -> Vec<(usize, Vec<(usize, f32)>)> {
    let at: HashMap<usize, usize> = body.flat.iter().enumerate().map(|(i, v)| (*v, i)).collect();
    // How strongly each position is tied to those next to it, and its area: from the
    // triangles' shapes (cotangents), as the mesh is far denser in places.
    let mut ties: HashMap<usize, HashMap<usize, f64>> = HashMap::new();
    let mut area: HashMap<usize, f64> = HashMap::new();
    let skin = &body.parts[0];
    for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
        let t = t.map(|i| body.verts[i as usize] as usize);
        for i in 0..3 {
            let (v, a, b) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
            let (x, y) = (body.base[a] - body.base[v], body.base[b] - body.base[v]);
            let twice = x.cross(y).length().max(1e-9);
            let k = (x.dot(y) / twice) as f64 * 0.5;
            *ties.entry(a).or_default().entry(b).or_insert(0.0) += k;
            *ties.entry(b).or_default().entry(a).or_insert(0.0) += k;
            *area.entry(v).or_insert(0.0) += twice as f64 / 6.0;
        }
    }
    // The bend at `v`, as shares of it and those next to it.
    let bend = |v: usize| {
        let (next, size) = (&ties[&v], area[&v]);
        next.iter().map(move |(&n, k)| (n, k / size)).chain([(v, -next.values().sum::<f64>() / size)])
    };
    let n = body.flat.len();
    let mut round: Vec<usize> = vec![];
    // One row for each position: its bend's own bend is nothing.
    let rows: Vec<HashMap<usize, f64>> = body
        .flat
        .iter()
        .map(|&v| {
            let mut row = HashMap::new();
            for (a, x) in bend(v) {
                bend(a).for_each(|(b, y)| *row.entry(b).or_insert(0.0) += x * y);
            }
            round.extend(row.keys().filter(|k| !at.contains_key(k)));
            row
        })
        .collect();
    round.sort();
    round.dedup();
    let width = n + round.len();
    let mut m: Vec<Vec<f64>> = rows
        .iter()
        .map(|row| {
            let mut out = vec![0.0; width];
            for (v, x) in row {
                match at.get(v) {
                    Some(&j) => out[j] = *x,
                    None => out[n + round.binary_search(v).expect("round the patch")] = -x,
                }
            }
            out
        })
        .collect();
    for i in 0..n {
        let best = (i..n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs())).unwrap();
        m.swap(i, best);
        let pivot = m[i].clone();
        for (_, row) in m.iter_mut().enumerate().filter(|(j, _)| *j != i) {
            let k = row[i] / pivot[i];
            if k != 0.0 {
                row[i..].iter_mut().zip(&pivot[i..]).for_each(|(a, b)| *a -= k * b);
            }
        }
    }
    (0..n).map(|i| (body.flat[i], round.iter().enumerate().map(|(k, v)| (*v, (m[i][n + k] / m[i][i]) as f32)).filter(|x| x.1.abs() > 1e-5).collect())).collect()
}

/// Have what these bones hold be held `much` as `to` is.
pub(crate) fn lean(bones: &mut [u16; 4], weights: &mut Vec4, to: &[(u16, f32)], much: f32) {
    let mut held: Vec<(u16, f32)> = vec![];
    let own = bones.iter().zip(weights.to_array()).map(|(b, w)| (*b, w * (1.0 - much)));
    for (j, w) in own.chain(to.iter().map(|(b, w)| (*b, w * much))) {
        match held.iter_mut().find(|h| h.0 == j) {
            Some(h) => h.1 += w,
            None => held.push((j, w)),
        }
    }
    held.sort_by(|a, b| b.1.total_cmp(&a.1));
    held.resize(4, (0, 0.0));
    let sum: f32 = held.iter().map(|h| h.1).sum();
    *bones = std::array::from_fn(|k| held[k].0);
    *weights = Vec4::from_array(std::array::from_fn(|k| held[k].1 / sum.max(1e-6)));
}

/// What of trousers is in shoes, or lies over their tops, goes with them as the foot bends,
/// and less so going up: else a boot's front comes out through the cloth, or the cloth out
/// through the boot.
fn follow(legs: &mut Prim, shoe: &Prim, inside: bool) {
    let (Some(sj), Some(sw)) = (shoe.joints.as_ref(), shoe.weights.as_ref()) else { return };
    let (Some(lj), Some(lw)) = (legs.joints.as_mut(), legs.weights.as_mut()) else { return };
    let fade = |lo: f32, hi: f32, x: f32| { let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0); 1.0 - t * t * (3.0 - 2.0 * t) };
    for side in [1.0f32, -1.0] {
        let of: Vec<usize> = (0..shoe.positions.len()).filter(|v| shoe.positions[*v].x * side > 0.0).collect();
        let Some(top) = of.iter().map(|v| shoe.positions[*v].y).reduce(f32::max) else { continue };
        for (v, p) in legs.positions.iter().enumerate().filter(|x| x.1.x * side > 0.0 && x.1.y < top + 0.05) {
            let (far, q) = of.iter().map(|q| (shoe.positions[*q].distance_squared(*p), *q)).fold((f32::MAX, 0), |a, b| if b.0 < a.0 { b } else { a });
            let much = if inside { fade(top - 0.02, top + 0.02, p.y) } else { fade(top - 0.015, top + 0.04, p.y) * fade(0.02, 0.05, far.sqrt()) };
            if much <= 0.0 {
                continue;
            }
            let to: Vec<(u16, f32)> = sj[q].into_iter().zip(sw[q].to_array()).collect();
            lean(&mut lj[v], &mut lw[v], &to, much);
        }
    }
}

/// The furthest it goes in (metres).
const DEEPEST: f32 = 0.034;
/// How deep the skin goes in between the breasts, for how far they stand out.
const DEEP: f32 = 1.9;
/// How far a chest without any stands out from below the neck, as it slopes (metres).
const FLAT: f32 = 0.043;

/// How far the shape in a neckline goes up and down by its slider, on the packed body (0.1 m).
fn moved(up: f32) -> f32 {
    up * if up > 0.0 { 0.35 } else { 0.5 }
}

/// The front of the chest: each of its positions.
fn dips() -> &'static [usize] {
    static DIPS: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();
    DIPS.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let on: std::collections::BTreeSet<usize> = body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).collect();
        on.into_iter().filter(|v| { let p = body.base[*v]; p.z > 0.6 && p.x.abs() < 1.2 && (2.9..5.4).contains(&p.y) }).collect()
    })
}

/// How far a place there goes in in a neckline, from none to 1, with the shape moved `up` (-1 to
/// 1). Narrow between the breasts, wider and fading out above them.
fn dip(p: Vec3, up: f32) -> f32 {
    use crate::hairdo::smooth;
    let y = p.y - moved(up);
    let wide = 0.17 + 0.05 * smooth(4.0, 4.9, y);
    // A crease, not a dent: steepest at the middle.
    let across = (-(p.x.abs() / wide).powf(1.25)).exp();
    // It ends below where it always does: only how high it begins is moved.
    let k = across * smooth(3.0, 3.5, p.y) * ((5.05 - y) / 0.95).clamp(0.0, 1.0).powf(1.2);
    if k < 0.005 { 0.0 } else { k }
}

/// Where little light gets in between the breasts: in the crease itself, which light from all
/// round leaves as bright as the rest. Darker and warmer by `much`, in the skin's picture.
fn shade_crease(px: &mut [u8], much: f32, up: f32) {
    use crate::hairdo::smooth;
    // Each texel that may be, and where it is.
    static AT: std::sync::OnceLock<Vec<(u32, Vec3)>> = std::sync::OnceLock::new();
    let at = AT.get_or_init(|| {
        let body = Body::get();
        let (skin, n) = (&body.parts[0], sheet::N);
        let mut out = std::collections::BTreeMap::new();
        for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
            let p = t.map(|i| body.base[body.verts[i as usize] as usize]);
            if !p.iter().any(|p| p.x.abs() < 0.6 && p.z > 0.6 && (2.9..5.45).contains(&p.y)) {
                continue;
            }
            let uv = t.map(|i| body.uv[i as usize] * n as f32);
            let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let (lo, hi) = (uv[0].min(uv[1]).min(uv[2]).max(Vec2::ZERO), uv[0].max(uv[1]).max(uv[2]));
            for y in lo.y as usize..=(hi.y as usize).min(n - 1) {
                for x in lo.x as usize..=(hi.x as usize).min(n - 1) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w = [0, 1, 2].map(|k| (uv[(k + 1) % 3] - q).perp_dot(uv[(k + 2) % 3] - q) / area);
                    let p = p[0] * w[0] + p[1] * w[1] + p[2] * w[2];
                    if w.iter().all(|w| *w >= -1e-4) && p.z >= 0.6 && p.x.abs() < 0.45 {
                        out.insert((y * n * 2 + x) as u32, p);
                    }
                }
            }
        }
        out.into_iter().collect()
    });
    let px = px.as_chunks_mut::<4>().0;
    for (i, at) in at {
        let y = at.y - moved(up);
        let wide = 0.075 + 0.05 * smooth(3.9, 4.8, y);
        let k = (-(at.x.abs() / wide).powf(1.4)).exp() * (4.95 - y).clamp(0.0, 1.0) * smooth(3.0, 3.4, at.y);
        if k <= 0.01 {
            continue;
        }
        let p = &mut px[*i as usize];
        [0.4, 0.5, 0.52].iter().enumerate().for_each(|(c, dark)| p[c] = (p[c] as f32 * (1.0 - dark * k * much)) as u8);
    }
}

/// How much of an ear a place of the packed body is.
pub fn ear(p: Vec3) -> f32 {
    use crate::hairdo::smooth;
    smooth(0.66, 0.74, p.x.abs()) * smooth(6.6, 6.72, p.y) * smooth(7.55, 7.42, p.y) * smooth(-0.3, -0.18, p.z) * smooth(0.92, 0.8, p.z)
}

/// How far the light on the head is evened out at a place of the packed body: over the cheeks,
/// the jaw, the skull and the neck; not the eyes, the nose, the lips, the chin or the ears.
fn evened(p: Vec3) -> f32 {
    use crate::hairdo::smooth;
    let features = smooth(0.62, 0.5, p.x.abs()) * smooth(0.95, 1.2, p.z) * smooth(5.95, 6.15, p.y) * smooth(7.75, 7.6, p.y);
    smooth(5.5, 6.0, p.y) * (1.0 - ear(p)) * (1.0 - features)
}

/// The skin of the head takes the light as if small dents weren't there, by `much`: only which
/// way it faces is changed, not its shape. Drawn faces are lit like that: a shaped jaw or temple
/// has no smudges then.
fn even_light(prim: &mut Prim, much: f32) {
    /// How often each takes on some of what is round it.
    const TIMES: usize = 40;
    struct Head {
        /// Those that change, and those next to them with how much they count.
        near: Vec<(usize, Vec<(usize, f32)>)>,
        /// The skin's corners there: which place each is at, and how far it changes.
        corners: Vec<(usize, usize, f32)>,
    }
    static HEAD: std::sync::OnceLock<Head> = std::sync::OnceLock::new();
    if much <= 0.0 {
        return;
    }
    let head = HEAD.get_or_init(|| {
        let body = Body::get();
        let part = &body.parts[0];
        let run = &body.indices[part.start..part.start + part.len];
        let (lo, last) = run.iter().fold((usize::MAX, 0), |(a, b), i| (a.min(*i as usize), b.max(*i as usize)));
        let share: Vec<f32> = body.base.iter().map(|p| evened(*p)).collect();
        let mut near = std::collections::BTreeMap::<usize, std::collections::BTreeSet<usize>>::new();
        for t in run.as_chunks::<3>().0 {
            let t = t.map(|i| body.verts[i as usize] as usize);
            for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)] {
                if share[t[a]] > 0.0 && share[t[b]] > 0.0 {
                    near.entry(t[a]).or_default().insert(t[b]);
                }
            }
        }
        Head {
            near: near.into_iter().map(|(v, by)| (v, by.into_iter().map(|b| (b, share[b])).collect())).collect(),
            corners: (lo..=last).map(|i| (i - lo, body.verts[i] as usize)).map(|(i, v)| (i, v, share[v])).filter(|c| c.2 > 0.0).collect(),
        }
    });
    let normals = prim.normals.as_mut().expect("the skin has normals");
    let mut now = vec![Vec3::ZERO; Body::get().base.len()];
    head.corners.iter().for_each(|(i, v, _)| now[*v] = normals[*i]);
    for _ in 0..TIMES {
        let to: Vec<Vec3> = head.near.iter().map(|(v, by)| {
            let (sum, all) = by.iter().fold((Vec3::ZERO, 0.0), |(sum, all), (b, k)| (sum + now[*b] * *k, all + k));
            now[*v].lerp(sum / all, 0.6).normalize_or(now[*v])
        }).collect();
        head.near.iter().zip(to).for_each(|((v, _), to)| now[*v] = to);
    }
    for (i, v, share) in &head.corners {
        normals[*i] = normals[*i].lerp(now[*v], much * share).normalize_or(normals[*i]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings picked by a fixed sequence, each slider at an end or somewhere between.
    fn mixed(seed: u32) -> Settings {
        let mut x = seed.wrapping_mul(2654435761) | 1;
        SLIDERS.iter().fold(Settings::default(), |s, sl| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let u = match x % 4 {
                0 => 0.0,
                1 => 1.0,
                _ => (x >> 8) as f32 / (u32::MAX >> 8) as f32,
            };
            s.with(sl.id, sl.min + u * (sl.max - sl.min))
        })
    }

    #[test]
    fn strengths_add_up_and_every_target_is_there() {
        let body = Body::get();
        for n in 0..200 {
            let t = targets(&mixed(n));
            let sum = |p: &str| t.iter().filter(|x| x.0.starts_with(p)).map(|x| x.1).sum::<f32>();
            // With a natural build it is more where there is more of somebody.
            assert!(sum("universal") < 1.5 && t.iter().all(|x| x.1.is_finite()));
            let plain = targets(&mixed(n).with("natural_build", 0.0));
            assert!((plain.iter().filter(|x| x.0.starts_with("universal")).map(|x| x.1).sum::<f32>() - 1.0).abs() < 4e-3);
            assert!((["african", "asian", "caucasian"].map(sum).iter().sum::<f32>() - 1.0).abs() < 4e-3);
            assert!(t.iter().all(|x| body.targets.contains_key(&x.0)), "{t:?}");
        }
        for sl in &SLIDERS {
            for n in sl.pos.iter().chain(sl.neg).flat_map(|n| sides(n)) {
                assert!(body.targets.contains_key(n.rsplit('/').next().unwrap()), "{n}");
            }
        }
        assert!((age_scale(10.0) - 0.1875).abs() < 1e-6 && (age_scale(25.0) - 0.5).abs() < 1e-6 && (age_scale(90.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn however_the_sliders_are_set_it_stands_on_the_floor_whole_and_human_sized() {
        for n in 0..64 {
            let s = mixed(n);
            let scene = Human::new(s).pose(None);
            assert!(scene.pos.iter().all(|p| p.is_finite()));
            // The smallest and the tallest, with what `toon` does to their heads and legs.
            assert!(scene.min.y.abs() < 0.01, "{s:?}: {}", scene.min.y);
            // Horns and a tail held high go over that.
            let bare = ["horn_long", "horn_middle", "tail_long"].iter().fold(s, |s, id| s.with(id, 0.0));
            let top = Human::new(bare).pose(None).max.y;
            assert!((1.0..3.0).contains(&top), "{s:?}: {top}");
        }
    }

    /// The lids' shade is on the eyes, and goes as they open.
    #[test]
    fn lids_open_and_shade_the_eyes() {
        let seen = |at: f32| {
            let mut h = Human::new(Settings::default().with("eye_open", at));
            h.paint();
            // Up from the pupil to the rim of each iris: the lids' edge is there.
            let (w, _, px) = &h.model.images[PICTURES].as_ref().unwrap().levels[0];
            (40..80).flat_map(|up| [256, 768].map(|x| px[((256 - up) * *w as usize + x) * 4] as f64)).sum::<f64>() / 80.0
        };
        let (usual, wide) = (seen(0.0), seen(1.0));
        assert!(usual < 0.9 * wide && wide > 40.0, "{usual} {wide}");
    }

    /// Only what an engine's own material can draw: colour, normal, occlusion and roughness.
    #[test]
    fn every_material_has_its_maps() {
        let mut h = Human::new(Settings::default());
        h.dress(&Wear::default().with("top", "mindfront_lusekofta"));
        h.paint();
        let skin = &h.model.materials[0];
        assert!(skin.base_tex.is_some() && skin.normal_tex.is_some() && skin.mr_tex.is_some() && skin.occlusion_tex.is_some());
        for m in &h.model.materials {
            for t in [&m.base_tex, &m.normal_tex, &m.mr_tex, &m.occlusion_tex].into_iter().flatten() {
                assert!(h.model.images[t.image.unwrap()].is_some(), "{}", m.name);
            }
        }
        assert!(h.model.materials.iter().filter(|m| m.normal_tex.is_some()).count() == 3);
        assert_eq!(h.model.materials.len(), h.model.meshes[0].prims.len());
    }

    /// Ink in hair and on creases only darkens, a little of it, whichever hair it is; and it comes
    /// off again.
    #[test]
    fn ink_strokes_are_a_small_part_of_hair_and_collars() {
        std::thread::scope(|t| for id in ["base_undercut", "base_bob", "culturalibre_hair_17"] {
            t.spawn(move || {
                let jacket: Wear = serde_json::from_str(r#"{"outer":{"id":"base_jacket","collar":true,"open":true}}"#).unwrap();
                let mut h = Human::new(Settings::default());
                h.dress(&jacket.with("hair", id));
                let at: Vec<usize> = ["hair", "outer"].iter().map(|s| PICTURES + EACH * h.slots().position(|x| x == *s).unwrap()).collect();
                let mut look = |s: Settings| { h.set(s); h.paint(); at.iter().map(|i| h.model.images[*i].as_ref().unwrap().levels[0].2.clone()).collect::<Vec<_>>() };
                let plain = look(Settings::default());
                let inked = look(Settings::default().with("hair_ink", 1.0).with("crease_ink", 1.0));
                for (what, (a, b)) in ["hair", "outer"].iter().zip(plain.iter().zip(&inked)) {
                    assert!(a.iter().zip(b).all(|(a, b)| b <= a), "{id}: lighter {what}");
                    let share = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).filter(|(a, b)| a[0] as i32 - b[0] as i32 > 8).count() as f32 / (a.len() / 4) as f32;
                    assert!((0.0002..0.2).contains(&share), "{id}: {share} of the {what}");
                }
                let bold = look(Settings::default().with("hair_ink", 1.0).with("hair_ink_width", 1.0));
                assert!(bold[0] != inked[0] && bold[1] == plain[1]);
                assert!(look(Settings::default()) == plain, "{id}: and off again");
            });
        });
    }

    /// Drawn: the pictures are painted over, and a dark shell is round everything but the eyes,
    /// their hair and the mouth; undone, nothing of it is left.
    #[test]
    fn a_drawn_look_is_in_the_pictures_and_the_outline_and_comes_off_again() {
        let wear = Wear::default().with("top", "joepal_crude_t-shirt_female");
        let made = |h: &mut Human| {
            h.paint();
            h.model.images.iter().flatten().map(|t| t.levels[0].2.clone()).collect::<Vec<_>>()
        };
        let mut h = Human::new(Settings::default());
        h.dress(&wear);
        let (plain, parts, count) = (made(&mut h), h.model.meshes[0].prims.len(), h.triangles());
        let (_, comic) = crate::STYLES[2];
        h.set(Settings::default().styled(comic));
        let drawn = made(&mut h);
        assert!(plain.iter().zip(&drawn).filter(|(a, b)| a != b).count() >= 4);
        let prims = &h.model.meshes[0].prims;
        assert_eq!((prims.len(), h.model.materials.len(), h.triangles()), (parts * 2 - 4, parts + 1, count));
        assert!(prims[parts..].iter().all(|p| p.material == Some(parts)));
        h.set(Settings::default());
        assert!(made(&mut h) == plain);
        assert_eq!(h.model.meshes[0].prims.len(), parts);
    }

    /// Each of what makes a cartoon plainer shows in the pictures, the light or the hair, and all
    /// of it is gone again without it.
    #[test]
    fn a_cartoon_is_drawn_plainer_and_comes_off_again() {
        let d = Settings::default().with("masculine", 1.0).with("beard", 0.5).with("freckles", 0.6);
        let all = |h: &mut Human| {
            h.paint();
            let m = &h.model;
            (m.images.iter().flatten().map(|t| t.levels[0].2.clone()).collect::<Vec<_>>(), m.materials.iter().map(|m| (m.base, m.emissive)).collect::<Vec<_>>(), m.meshes[0].prims.iter().map(|p| p.positions.clone()).collect::<Vec<_>>())
        };
        let mut h = Human::new(d);
        h.dress(&Wear::default().with("hair", "base_crop").with("top", "base_top").with("bottom", "base_bottom").with("brows", "base_brows"));
        let was = all(&mut h);
        for id in ["toon_hair", "toon_flat", "toon_cloth", "toon_stubble", "toon_light", "toon_lashes"] {
            h.set(d.with(id, 1.0));
            assert!(all(&mut h) != was, "{id}");
            h.set(d);
            assert!(all(&mut h) == was, "{id} stays");
        }
        // The skin of someone with freckles and a beard is a few colours at most.
        let colours = |h: &mut Human| {
            h.paint();
            let px = h.model.images[0].as_ref().unwrap().levels[0].2.as_chunks::<4>().0;
            let n = crate::sheet::N;
            let (x, y) = (n * 38 / 100, n * 17 / 100);
            (y - 24..y + 24).flat_map(|y| (x - 24..x + 24).map(move |x| (y, x))).map(|(y, x)| px[y * 2 * n + x]).collect::<std::collections::HashSet<_>>().len()
        };
        let before = colours(&mut h);
        h.set(d.with("toon_flat", 1.0).with("freckles", 0.0));
        assert!(colours(&mut h) * 4 < before);
    }

    #[test]
    fn every_slider_changes_the_body_or_the_skin() {
        let d = Settings::default();
        let usual = Human::new(d).pose(None).pos;
        // What is Google's changes its people (`wundur-gnm`), and nobody of ours.
        for sl in SLIDERS.iter().filter(|s| s.group != crate::GOOGLES) {
            for at in [sl.min, sl.max] {
                let s = d.with(sl.id, at);
                if matches!(sl.id, "painted" | "painted_clothes" | "ink" | "crease_ink" | "outline" | "natural_joints") || sl.group == "Painted face" {
                    // These are in the pictures and the outline, and one shows as it moves (`joints`).
                    continue;
                }
                // (A woman has none to lose.)
                if sl.id == "adams_apple" && at < 0.0 {
                    continue;
                }
                if matches!(sl.group, "Facial hair" | "Body hair") {
                    // Painted, and the beard's own once there is one.
                    let on = if sl.id == "beard" { d } else { d.with("beard", 0.5) };
                    let look = |s: Settings| crate::beard::Beard::of(&s, [74, 48, 33]);
                    assert!(at == sl.usual || look(on.with(sl.id, at)) != look(on), "{} at {at}", sl.id);
                    continue;
                }
                if sl.id == "skin_deep" {
                    // How light goes into it, not what is painted on it.
                    let lit = |s: Settings| { let mut h = Human::new(s); h.paint(); h.model.materials[0].lit };
                    assert!(at == sl.usual || lit(s) != lit(d), "{} at {at}", sl.id);
                    continue;
                }
                if matches!(sl.group, "Skin details" | "Skin colour") {
                    // At an age, with freckles and of some colour, for those that are about them.
                    let on = d.with("age", 60.0).with("freckles", 0.5).with("skin_color", if sl.id == "skin_color" { 0.0 } else { 0.5 });
                    assert!(at == sl.usual || Look::of(&on.with(sl.id, at), [None; 2]) != Look::of(&on, [None; 2]), "{} at {at}", sl.id);
                    continue;
                }
                if at == sl.usual {
                    continue;
                }
                if sl.group == "Ageing" || crate::neck::IDS.contains(&sl.id) || crate::creases::GROUPS.iter().any(|g| sl.id.starts_with(&format!("{}_lines_", g.id))) {
                    // What years do, on someone who has some: to the shape, or on the skin.
                    let on = d.with("age", 70.0).with("natural_age", if sl.id == "natural_age" { 0.0 } else { 1.0 });
                    let shaped = |s: Settings| { let mut p = Body::get().base.clone(); crate::aged::shape(&mut p, &s); crate::neck::shape(&mut p, &s); p };
                    assert!(shaped(on.with(sl.id, at)) != shaped(on) || Look::of(&on.with(sl.id, at), [None; 2]) != Look::of(&on, [None; 2]), "{} at {at}", sl.id);
                    continue;
                }
                if sl.group == "Teeth" {
                    // On teeth of which some are missing, crooked and of gold, for the slider that says which.
                    let on = if sl.id == "teeth_which" { d.with("teeth_crooked", 0.5) } else { d };
                    let teeth = |s: Settings| { let h = Human::new(s); let i = OWN + h.slots().position(|s| s == crate::mouth::SLOT).unwrap(); (h.model.meshes[0].prims[i].positions.clone(), crate::mouth::Teeth::of(&s).drawn()) };
                    assert!(teeth(on.with(sl.id, at)) != teeth(on), "{} at {at}", sl.id);
                    continue;
                }
                if matches!(sl.group, "Hair shape" | "Horns" | "Tusks and fangs" | "Tail") {
                    // Tried on the hair it is for, and once there is one: `grown`, `growths`.
                    continue;
                }
                if matches!(sl.id, "toon_posture" | "toon_likeness" | "toon_lines" | "toon_lid" | "toon_hair" | "toon_flat" | "toon_cloth" | "toon_stubble" | "toon_light") {
                    // What it is drawn like, not how it is (`a_cartoon_is_drawn_plainer_and_comes_off_again`),
                    // and more of a posture there is none of (`posture_moves...`).
                    continue;
                }
                if matches!(sl.group, "Brows" | "Eyes" | "Hair position" | "Hair cut and colour" | "Undercut") || matches!(sl.id, "iris" | "toon_iris" | "toon_lashes" | "toon_brows") {
                    // These are in what is worn, and what is painted under it.
                    let on = |s: Settings| {
                        let mut h = Human::new(s);
                        h.dress(&Wear::default().with("hair", "base_undercut").with("brows", "base_brows").with("eyes", "brown"));
                        h
                    };
                    let worn = |h: &Human| h.model.meshes[0].prims[OWN..].iter().flat_map(|p| p.positions.clone()).collect::<Vec<Vec3>>();
                    let pictures = |h: &mut Human| { h.paint(); h.model.images.iter().flatten().map(|t| t.levels[0].2.clone()).collect::<Vec<_>>() };
                    // The front varies in separate locks only, the sides are fuller, and it is cut;
                    // a streak has a place once there is one.
                    let apart = |s: Settings| match sl.id {
                        "front_variety" | "full_sides" | "hair_length" => s.with("lock_separation", 0.5),
                        "eye_light_size" | "eye_light_side" => s.with("eye_light", 0.8),
                        "grey_streak_side" | "grey_streak_width" => s.with("grey_streak", 0.8),
                        "grey_narrow" => s.with("grey_temples", 0.8),
                        "grey_salt" => s.with("hair_grey", 0.5),
                        "hair_ink_width" => s.with("hair_ink", 0.8),
                        _ => s,
                    };
                    let (mut to, mut was) = (on(apart(s)), on(apart(d)));
                    assert!(worn(&to) != worn(&was) || pictures(&mut to) != pictures(&mut was), "{} at {at}", sl.id);
                    continue;
                }
                let far = Human::new(s).pose(None).pos.iter().zip(&usual).map(|(a, b)| (*a - *b).length()).fold(0.0, f32::max);
                // A natural build is another only away from the middle of muscle and weight.
                let s = if sl.id == "natural_build" { s.with("weight", 0.9) } else { s };
                let far = if sl.id == "natural_build" { Human::new(s).pose(None).pos.iter().zip(&Human::new(d.with("weight", 0.9)).pose(None).pos).map(|(a, b)| a.distance(*b)).fold(0.002 * (at == 0.0) as u8 as f32, f32::max) } else { far };
                // Abs are in the skin's relief, not its shape, and soft light only in which way it
                // faces; a neckline's shape is there under a top.
                assert!(far > 0.001 || matches!(sl.id, "tone" | "skin_warmth" | "abs" | "definition" | "skin_even" | "soft_face" | "neckline_shape" | "neckline_height"), "{} at {at} moves {far}", sl.id);
            }
        }
    }

    /// At none of it, `masculine` leaves every target as it was, and all of it leaves none of a
    /// woman's; in between their shares add up, and a man has no bust, whatever its slider says.
    #[test]
    fn a_man_is_a_man_and_a_woman_stays_as_she_was() {
        let t = |s: Settings| targets(&s);
        let d = Settings::default().with("bust", 1.0).with("muscle", 0.8).with("weight", 0.7).with("age", 22.0);
        let has = |t: &[(String, f32)], w: &str| t.iter().filter(|x| x.0.split('-').any(|p| p == w)).map(|x| x.1).sum::<f32>();
        assert!(has(&t(d), "male") == 0.0 && has(&t(d), "female") > 1.0);
        let man = d.with("masculine", 1.0);
        assert!(has(&t(man), "female") == 0.0 && has(&t(man), "male") > 1.0);
        let flat = Human::new(man.with("bust", 0.0)).pose(None).pos;
        assert!(Human::new(man).pose(None).pos.iter().zip(&flat).all(|(a, b)| a.distance(*b) < 1e-5));
        let tall = |s: Settings| Human::new(s).height();
        let usual = Settings::default();
        assert!((0.08..0.22).contains(&(tall(usual.with("masculine", 1.0)) - tall(usual))), "{} {}", tall(usual), tall(usual.with("masculine", 1.0)));
    }

    /// Only a man's chest may be bare, and only he goes without anything there; below, everyone
    /// has something on.
    #[test]
    fn only_a_mans_chest_is_bare() {
        for (much, bare) in [(0.0, false), (0.4, false), (0.79, false), (0.8, true), (1.0, true)] {
            for bust in [0.5, 1.0] {
                let u = Human::new(Settings::default().with("masculine", much).with("bust", bust)).under();
                assert_eq!((u[0].is_none(), u[1].is_none()), (bare, false), "{much} {bust}");
            }
        }
        // What a woman has under the clothes, a man can wear too.
        let mut h = Human::new(Settings::default().with("masculine", 1.0));
        h.dress(&serde_json::from_str(r#"{"under_top":{"id":"base_under_top","sleeve":0}}"#).unwrap());
        assert!(h.under()[0].is_some_and(|u| u.sleeve == 0.0));
    }

    /// A beard is painted where it grows, the more of it the more is dark, and none of the
    /// sliders for its shape do anything without one.
    #[test]
    fn a_beard_is_painted_where_it_grows() {
        let picture = |s: Settings| {
            let mut h = Human::new(s);
            h.paint();
            h.model.images[0].as_ref().unwrap().levels[0].2.clone()
        };
        let man = Settings::default().with("masculine", 1.0);
        let shaved = picture(man);
        assert!(shaved == picture(man.with("beard_chin", 0.3).with("beard_line", 1.0).with("beard_dots", 1.0)));
        let changed = |s: Settings| picture(s).as_chunks::<4>().0.iter().zip(shaved.as_chunks::<4>().0).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c]) as u64).sum::<u64>()).sum::<u64>();
        let much = [0.1, 0.4, 0.7, 1.0].map(|k| changed(man.with("beard", k)));
        assert!(much[0] > 0 && much.is_sorted(), "{much:?}");
        let [lip, chin] = ["beard_chin", "beard_moustache"].map(|off| changed(man.with("beard", 0.7).with("beard_sides", 0.0).with(off, 0.0)));
        assert!(lip > 0 && chin > lip && much[2] > chin, "{lip} {chin}");
    }

    /// Soft light changes which way the skin of the jaw faces, and nothing of its shape, nor the
    /// nose; dents in the light on the jaw are less deep, and neighbours still face alike.
    #[test]
    fn soft_light_evens_the_jaw_and_leaves_the_shape() {
        let with = |k: f32| Human::new(Settings::default().with("jaw_taper", 0.5).with("jaw", -0.5).with("soft_face", k)).model.meshes[0].prims[0].clone();
        let (was, soft) = (with(0.0), with(1.0));
        assert!(was.positions == soft.positions && was.indices == soft.indices);
        let face = crate::face::Face::get();
        let at = |i: usize| face.base[face.at[i]];
        let turned = |i: usize| was.normals.as_ref().unwrap()[i].distance(soft.normals.as_ref().unwrap()[i]);
        let all = 0..was.positions.len();
        assert!(all.clone().filter(|i| at(*i).distance(Vec3::new(0.6, 6.65, 0.7)) < 0.25).map(turned).fold(0.0, f32::max) > 0.05);
        assert!(all.clone().filter(|i| { let p = at(*i); p.y < 5.4 || (p.x.abs() < 0.2 && p.z > 1.6 && (6.6..7.4).contains(&p.y)) }).all(|i| turned(i) == 0.0));
        // Across each side of the head's triangles, how much it turns.
        let bends = |p: &Prim| p.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| evened(at(*i as usize)) > 0.99)).map(|t| { let n = p.normals.as_ref().unwrap(); n[t[0] as usize].distance(n[t[1] as usize]) }).sum::<f32>();
        assert!(bends(&soft) < bends(&was) * 0.85, "{} from {}", bends(&soft), bends(&was));
    }

    /// In a low neckline the skin only goes in, between the breasts alone, and the clothes and
    /// the bones stay as they are; without a top, nothing changes.
    #[test]
    fn a_neckline_has_shape_and_the_clothes_stay() {
        let face = crate::face::Face::get();
        let of = |bust: f32, k: f32, wear: &Wear| {
            let mut h = Human::new(Settings::default().with("bust", bust).with("neckline_shape", k));
            h.dress(wear);
            h
        };
        let deepest = |bust: f32, wear: &Wear| {
            let (was, h) = (of(bust, 0.0, wear), of(bust, 1.0, wear));
            let [a, b] = [&was, &h].map(|h| &h.model.meshes[0].prims);
            assert!(a[OWN..].iter().zip(&b[OWN..]).all(|(a, b)| a.positions == b.positions && a.indices == b.indices));
            assert!(was.rest.iter().zip(&h.rest).all(|(a, b)| a.at.distance(b.at) < 1e-6));
            let mut most = 0.0f32;
            for (i, (p, q)) in a[0].positions.iter().zip(&b[0].positions).enumerate() {
                let (at, by) = (face.base[face.at[i]], p.z - q.z);
                assert!(p.x == q.x && p.y == q.y && by >= 0.0, "{at} goes out");
                assert!(by == 0.0 || (at.x.abs() < 0.95 && (3.0..5.05).contains(&at.y) && at.z > 0.6), "{at} moves");
                most = most.max(by);
            }
            most
        };
        let low = Wear::default().with("top", "punkduck_lace_up_blouse");
        let [small, usual, full] = [0.0, 0.5, 1.0].map(|b| deepest(b, &low));
        assert!(small < usual * 0.5 && usual < full && full <= DEEPEST + 1e-6 && usual > 0.01, "{small} {usual} {full}");
        assert_eq!(deepest(0.5, &Wear::none()), 0.0);
        // Moved, it begins higher or lower, and goes no deeper.
        let begins = |up: f32| {
            let of = |k: f32| { let mut h = Human::new(Settings::default().with("bust", 1.0).with("neckline_shape", k).with("neckline_height", up)); h.dress(&low); h };
            let (was, h) = (of(0.0), of(1.0));
            let [a, b] = [&was, &h].map(|h| &h.model.meshes[0].prims[0].positions);
            let by: Vec<(f32, f32)> = a.iter().zip(b).enumerate().map(|(i, (p, q))| (face.base[face.at[i]].y, p.z - q.z)).collect();
            assert!(by.iter().all(|d| (0.0..=DEEPEST + 1e-6).contains(&d.1)));
            by.iter().filter(|d| d.1 > 0.004).map(|d| d.0).fold(0.0, f32::max)
        };
        let [down, usual, up] = [-1.0, 0.0, 1.0].map(begins);
        assert!(down < usual - 0.25 && up > usual + 0.15, "{down} {usual} {up}");
        // Skin that goes in is all there, for whoever looks past the cloth's edge.
        let dress = Wear::default().with("whole", "toigo_cut_out_dress");
        let h = of(0.8, 1.0, &dress);
        let was = of(0.8, 0.0, &dress);
        let drawn: std::collections::HashSet<usize> = h.model.meshes[0].prims[0].indices.iter().map(|i| face.at[*i as usize]).collect();
        let mut bared = 0;
        for (i, (p, q)) in was.model.meshes[0].prims[0].positions.iter().zip(&h.model.meshes[0].prims[0].positions).enumerate() {
            if p.z - q.z > 0.0011 {
                assert!(drawn.contains(&face.at[i]), "{} is left out", face.base[face.at[i]]);
                bared += 1;
            }
        }
        assert!(bared > 50, "{bared}");
        // And it is darker in the crease alone, in its picture.
        let colour = |mut h: Human| { h.paint(); h.model.images[0].as_ref().unwrap().levels[0].clone() };
        let ((w, _, a), (_, _, b)) = (colour(was), colour(h));
        let darker: Vec<usize> = a.chunks(4).zip(b.chunks(4)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect();
        assert!(darker.len() > 300 && darker.iter().all(|i| i % (w as usize) < w as usize / 2 && a[i * 4] >= b[i * 4]), "{}", darker.len());
    }

    /// Defined abs are in the skin's relief on the belly, and nowhere else; painted, in its
    /// colour too.
    #[test]
    fn abs_are_on_the_belly_alone() {
        let mut h = Human::new(Settings::default());
        let mut at = |s: Settings| {
            h.set(s);
            h.paint();
            h.model.images[..2].iter().map(|t| t.as_ref().unwrap().levels[0].clone()).collect::<Vec<_>>()
        };
        let d = Settings::default();
        let (flat, defined) = (at(d), at(d.with("abs", 1.0)));
        let (w, _, _) = flat[1];
        let changed: Vec<usize> = flat[1].2.chunks(4).zip(defined[1].2.chunks(4)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect();
        assert!(changed.len() > 2000, "{} texels of relief changed", changed.len());
        assert_eq!(flat[0].2, defined[0].2, "a lit skin's colour stays");
        // Where on the body those are.
        let body = Body::get();
        let uv = sheet::uv();
        let near = |i: usize| {
            // The picture is twice as wide as it is high.
            let p = Vec2::new((i % w as usize) as f32 + 0.5, (i / w as usize) as f32 + 0.5) / Vec2::new(w as f32, w as f32 / 2.0);
            let v = (0..body.verts.len()).filter(|v| sheet::on_head(*v) == (p.x >= 0.5)).min_by(|a, b| uv[*a].distance_squared(p).total_cmp(&uv[*b].distance_squared(p))).unwrap();
            crate::painting::stood()[body.verts[v] as usize]
        };
        for i in changed.iter().step_by(changed.len() / 40) {
            let p = near(*i);
            assert!(p.z > 1.0 && p.x.abs() < 1.8 && (-0.2..4.2).contains(&p.y), "relief changed at {p}");
        }
        let painted = at(d.with("painted", 1.0).with("abs", 1.0));
        assert_ne!(painted[0].2, at(d.with("painted", 1.0))[0].2, "painted abs are in its colour");
    }

    #[test]
    fn the_skin_follows_heritage_and_tone_and_the_underwear_does_not() {
        let mut h = Human::new(Settings::default());
        let mut at = |s: Settings| {
            h.set(s);
            h.paint();
            let (w, hi, px) = &h.model.images[0].as_ref().unwrap().levels[3];
            let of = |u: f32, v: f32| px[((v * *hi as f32) as usize * *w as usize + (u * *w as f32) as usize) * 4] as i32;
            // A cheek, and the front of the shorts: from the body itself.
            let b = Body::get();
            let uv = |x: f32, y: f32| {
                let near = |i: &usize| (b.base[b.verts[*i] as usize] - Vec3::new(x, y, 2.0)).length();
                sheet::uv()[(0..b.verts.len()).filter(|i| b.parts[0].len > 0 && b.base[b.verts[*i] as usize].z > 0.3).min_by(|a, c| near(a).total_cmp(&near(c))).unwrap()]
            };
            let (cheek, shorts) = (uv(0.35, 6.9), uv(0.3, 0.0));
            (of(cheek.x, cheek.y), of(shorts.x, shorts.y))
        };
        let d = Settings::default();
        let (dark, usual, light) = (at(d.with("tone", 0.6)), at(d), at(d.with("tone", 1.3)));
        assert!(dark.0 + 10 < usual.0 && usual.0 < light.0, "{dark:?} {usual:?} {light:?}");
        assert!((dark.1 - light.1).abs() < 6, "{dark:?} {light:?}");
        let only = |id: &str| ["african", "asian", "caucasian"].iter().fold(d, |s, x| s.with(x, if *x == id { 1.0 } else { 0.0 }));
        assert!(at(only("african")).0 + 10 < at(only("caucasian")).0);
    }

    #[test]
    fn posture_moves_the_bones_and_the_skin_and_keeps_the_face_level() {
        let of = |id: &str, v: f32| Human::new(Settings::default().with(id, v));
        let at = |h: &Human, n: &str| h.rest()[h.joint(&format!("mixamorig:{n}")).unwrap()].at;
        // How far the neck leans forward, in degrees.
        let lean = |h: &Human| { let d = at(h, "Head") - at(h, "Neck"); d.z.atan2(d.y).to_degrees() };
        let usual = of("neck_angle", 0.0);
        assert!((8.0..14.0).contains(&lean(&usual)), "{}", lean(&usual));
        assert!(lean(&of("neck_angle", 1.0)) < 3.0 && lean(&of("neck_angle", -1.0)) > 20.0);
        let ahead = |h: &Human, n: &str| at(h, n).z - at(h, "Hips").z;
        let moved = |id: &str, v: f32, n: &str| ahead(&of(id, v), n) - ahead(&usual, n);
        assert!(moved("head_forward", 1.0, "Head") > 0.018 && moved("head_forward", 1.0, "Neck") < 0.013);
        assert!(moved("shoulder_roll", 1.0, "LeftArm") < -0.01 && moved("shoulder_roll", -1.0, "RightArm") > 0.01);
        assert!(moved("shoulder_roll", 1.0, "Head").abs() < 1e-3);
        assert!(moved("upper_back", 1.0, "Neck") < -0.01 && moved("upper_back", -1.0, "Neck") > 0.01);
        // The face goes with the head and isn't turned: the nose stays as high and as far out of it.
        let nose = |h: &Human| {
            let skin = &h.model.meshes[0].prims[0].positions;
            let head = at(h, "Head");
            skin.iter().filter(|p| p.y > head.y).map(|p| *p - head).max_by(|a, b| a.z.total_cmp(&b.z)).unwrap()
        };
        for (id, v) in [("neck_angle", 1.0), ("neck_angle", -1.0), ("head_forward", 1.0), ("upper_back", -1.0)] {
            let d = nose(&of(id, v)) - nose(&usual);
            assert!(d.length() < 0.004, "{id} {v}: {d}");
        }
        // A cartoon's stoop is more of one, and nothing where there is none.
        let stoop = |k: f32| Human::new(Settings::default().with("upper_back", -1.0).with("head_forward", 1.0).with("toon_posture", k));
        assert!(ahead(&stoop(1.0), "Head") > ahead(&stoop(0.0), "Head") + 0.03);
        assert!(of("toon_posture", 1.0).bare == usual.bare);
        // Only under the jaw.
        let full = of("under_chin", 1.0);
        let most = |h: &Human| h.model.meshes[0].prims[0].positions.iter().zip(&usual.model.meshes[0].prims[0].positions).map(|(a, b)| (a.distance(*b), *b)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let (far, there) = most(&full);
        assert!(far > 0.008 && (there.y - at(&usual, "Head").y).abs() < 0.08, "{far} {there}");
    }

    #[test]
    fn the_shares_of_a_patch_add_up_to_one() {
        let f = filled(Body::get());
        assert!(f.len() > 100 && f.iter().all(|(_, s)| (s.iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-3));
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
        assert!(h.set(Settings::default().with("age", 90.0)) && !h.set(*h.settings()));
        assert!((h.rest()[head].at - before).length() > 0.01);
        // Its left is +X.
        assert!(h.rest()[h.joint("mixamorig:LeftArm").unwrap()].at.x > 0.1);
    }

    #[test]
    fn sliders_hold_each_other_back_only_away_from_the_average() {
        let d = Settings::default();
        let held = |s: &Settings| limited(s).held;
        // Alone every slider has its whole range.
        for sl in &SLIDERS {
            for v in [sl.min, sl.max] {
                let s = d.with(sl.id, v);
                // (A gaunt face has hollow cheeks too.)
                assert!(limited(&s).settings == crate::aged::on(&s) && held(&s).is_empty(), "{} {v}", sl.id);
            }
        }
        let s = d.with("waist", -1.0).with("hips", 1.0).with("head", 1.0);
        assert_eq!(limited(&s).settings, s);
        let l = limited(&d.with("weight", 0.0).with("muscle", 0.0).with("waist", -1.0).with("head", 1.0));
        assert_eq!(l.held, ["waist", "head"]);
        assert!(l.settings.of("waist").abs() < 1e-6 && (l.settings.of("head") - 0.5).abs() < 1e-6);
        assert_eq!(held(&d.with("weight", 1.0).with("muscle", 1.0).with("waist", 1.0).with("head", -1.0)), ["head"]);
        assert_eq!(held(&d.with("height", 0.85).with("legs", 1.0)), ["legs"]);
        assert_eq!(held(&d.with("age", 18.0).with("face_age", -1.0)), ["face_age"]);
        assert_eq!(held(&d.with("age", 18.0).with("height", 0.25)), ["height"]);
    }

    #[test]
    fn a_group_is_eased_off_when_many_of_its_sliders_are_far_out() {
        let all = |v: f32| SLIDERS.iter().filter(|s| s.group == "Body shape" && !s.pos.is_empty()).fold(Settings::default(), |s, x| s.with(x.id, v));
        assert!(limited(&all(0.4)).eased.is_empty());
        let l = limited(&all(1.0));
        assert_eq!((l.eased, l.held.len()), (vec!["Body shape"], 0));
        assert!((0.3..0.6).contains(&l.settings.of("hips")), "{}", l.settings.of("hips"));
    }

    #[test]
    fn a_slider_moves_what_it_names() {
        let width = |s: Settings, lo: f32, hi: f32| {
            let sc = Human::new(s).pose(None);
            let ys = |p: &&Vec3| (lo..hi).contains(&(p.y / sc.max.y)) && p.x.abs() < 0.25;
            sc.pos.iter().filter(ys).map(|p| p.x).fold(0.0, f32::max)
        };
        let d = Settings::default();
        assert!(width(d.with("waist", -1.0), 0.60, 0.64) < width(d.with("waist", 1.0), 0.60, 0.64));
        assert!(width(d.with("head", -1.0), 0.92, 1.0) < width(d.with("head", 1.0), 0.92, 1.0));
    }

    /// However wide the skull and wherever the hair is put, it is no further into the skin
    /// than it was made.
    #[test]
    fn hair_stays_out_of_the_skin() {
        let deep = |id: &str, s: &Settings| -> Vec<f32> {
            let mut h = Human::new(*s);
            h.dress(&Wear::default().with("hair", id));
            let skin = crate::hairdo::skin_of(&h.bare, 1.0);
            let hair = &h.model.meshes[0].prims[OWN + h.worn.iter().position(|p| p.slot() == "hair").unwrap()];
            hair.indices.as_chunks::<3>().0.iter().map(|t| skin.nearest(t.iter().map(|i| hair.positions[*i as usize]).sum::<Vec3>() / 3.0).map_or(1.0, |n| n.2)).collect()
        };
        for id in ["long01", "short02", "base_undercut", "base_crop", "base_side_part", "base_bob"] {
            let made = deep(id, &Settings::default());
            for s in [Settings::default().with("skull_width", 1.0).with("temple_width", 1.0), Settings::default().with("hair_up", -1.0), Settings::default().with("hair_forward", 1.0).with("hair_size", -1.0)] {
                let now = deep(id, &s);
                // Of what was made outside; what was made inside nobody sees.
                let sunk = made.iter().zip(&now).filter(|(was, now)| **was > 0.001 && **now < -0.0015).count();
                assert!(sunk * 100 < now.len(), "{id}: {sunk} of {}", now.len());
            }
        }
    }

    /// Hair made slimmer, smaller or lower stays in one piece on the skull: none of it is drawn
    /// out to shreds, and it still covers the scalp.
    #[test]
    fn slimmer_hair_lies_on_the_skull() {
        let sides = |id: &str, s: Settings| -> Vec<f32> {
            let mut h = Human::new(s);
            h.dress(&Wear::default().with("hair", id));
            let hair = &h.model.meshes[0].prims[OWN + h.worn.iter().position(|p| p.slot() == "hair").unwrap()];
            hair.indices.as_chunks::<3>().0.iter().flat_map(|t| [(0, 1), (1, 2), (2, 0)].map(|(a, b)| hair.positions[t[a] as usize].distance(hair.positions[t[b] as usize]))).collect()
        };
        let d = Settings::default();
        let slim = d.with("hair_left", -1.0).with("hair_right", -1.0);
        for id in ["elvs_braid_bun", "elvs_50s_updo", "short02", "bob01", "base_undercut", "base_crop", "base_side_part", "base_bob"] {
            let made = sides(id, d);
            for s in [slim, d.with("hair_size", -1.0), slim.with("hair_up", -0.35).with("hair_size", -0.25)] {
                let torn = made.iter().zip(sides(id, s)).filter(|(was, now)| *now > **was * 2.0 + 0.004).count();
                assert!(torn * 200 < made.len(), "{id}: {torn} of {}", made.len());
            }
        }
    }
}

