//! Ready faces: what all of a face does as a person smiles, is shocked or cries. Each is made of the
//! face's other shapes ([`crate::face::names`]) and is one of them, so a game can blend to it in one
//! step, or put its own together from the same parts. A character can have more of its own, and its own
//! way to have one of these ([`Own`]).
//!
//! How a smile, a grin and a laugh go is from real people's (GNM's sampler of whole expressions): the
//! middle of the upper lip goes up nearly as far as the corners, the mouth gets wider more than it
//! bends, and the eyes stay open.
//!
//! Some have the lids part of the way down ([`Faces::shut`]). Who has one of those on is shut already at
//! that much less than a whole blink.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::blink::NAME;

/// A shape and how far it goes; `*` at its end is both sides of it.
pub type Part = (&'static str, f32);

/// Faces of a character's own by their names, each with how far it goes in which of a face's shapes
/// ([`PARTS`]): both sides of one, for a name without its side.
pub type Own = BTreeMap<String, Made>;

/// What such a face is made of.
pub type Made = BTreeMap<String, f32>;

/// The furthest a face of one's own goes in one of its parts: 1 is as far as people do.
pub const FAR: f32 = 1.5;

/// Some of what a face is made of: ARKit's names, without the side for what there is one of each side;
/// what a control is called, and in more words.
pub type Group = &'static [(&'static str, &'static str, &'static str)];

/// What a face is made of, in groups. With ARKit's two whole ones of real people's, of which
/// the grin and the laugh are.
#[rustfmt::skip]
pub const PARTS: [(&str, Group); 5] = [
    ("Brows", &[("browInnerUp", "Inner brows up", "the inner ends of the brows raised, as in worry"), ("browOuterUp", "Outer brows up", "the outer ends raised"), ("browDown", "Brows down", "drawn down and together, as in anger")]),
    ("Eyes", &[("eyeBlink", "Lids shut", "the lids shut"), ("eyeWide", "Eyes wide", "the lids wide open"), ("eyeSquint", "Eyes narrowed", "narrowed from below"), ("eyeLookUp", "Look up", "the eye turned up"), ("eyeLookDown", "Look down", "turned down"), ("eyeLookIn", "Look in", "turned to the nose"), ("eyeLookOut", "Look out", "turned away from the nose")]),
    ("Cheeks and nose", &[("cheekSquint", "Cheeks raised", "the cheeks raised, as in a real smile"), ("cheekPuff", "Cheeks puffed", "blown out"), ("noseSneer", "Nose wrinkled", "wrinkled, the upper lip a little up with it")]),
    ("Mouth", &[("mouthSmile", "Smile", "the corners up and back"), ("grin", "Grin", "a whole smile that shows the teeth"), ("laugh", "Laugh", "the lips of a whole laugh; it needs jawOpen with it"), ("mouthFrown", "Corners down", "the corners down"), ("mouthDimple", "Corners back", "the corners straight back"), ("mouthStretch", "Corners out", "the corners out and down, as in fear"), ("mouthUpperUp", "Upper lip up", "the upper lip raised off the teeth"), ("mouthLowerDown", "Lower lip down", "the lower lip lowered off the teeth"), ("mouthPress", "Lips pressed", "the lips pressed together"), ("mouthRollUpper", "Upper lip in", "the upper lip rolled in over the teeth"), ("mouthRollLower", "Lower lip in", "the lower lip rolled in over the teeth"), ("mouthShrugUpper", "Upper lip out", "the upper lip pushed up and out"), ("mouthShrugLower", "Lower lip up", "the chin pushes the lower lip up, as in a pout"), ("mouthPucker", "Lips pursed", "as for a kiss or an oo"), ("mouthFunnel", "Lips funnelled", "turned out, as for an oh"), ("mouthLeft", "Mouth to left", "the whole mouth to their left"), ("mouthRight", "Mouth to right", "to their right"), ("mouthClose", "Lips together", "the lips meet over an open jaw")]),
    ("Jaw and tongue", &[("jawOpen", "Jaw open", "the jaw down"), ("jawForward", "Jaw forward", "pushed forward"), ("jawLeft", "Jaw to left", "to their left"), ("jawRight", "Jaw to right", "to their right"), ("tongueOut", "Tongue out", "the tongue out over the lower lip")]),
];

/// The ready faces, by the name they have in a file.
#[rustfmt::skip]
pub const MOODS: [(&str, &[Part]); 19] = [
    ("Smile", &[("mouthSmile*", 0.9), ("eyeSquint*", 0.25), ("browDown*", 0.16), ("browOuterUp*", 0.1)]),
    ("Grin", &[("grin", 1.0), ("eyeSquint*", 0.32), ("cheekSquint*", 0.12), ("browDown*", 0.2), ("browOuterUp*", 0.15)]),
    ("Laugh", &[("laugh", 1.0), ("jawOpen", 0.42), ("eyeSquint*", 0.42), ("cheekSquint*", 0.2), ("browDown*", 0.24), ("browOuterUp*", 0.28)]),
    ("Smirk", &[("mouthSmileLeft", 0.75), ("mouthDimpleLeft", 0.3), ("mouthLeft", 0.12), ("eyeSquint*", 0.18), ("browOuterUpLeft", 0.35), ("browDownRight", 0.2)]),
    ("Wink", &[("eyeBlinkLeft", 1.0), ("cheekSquintLeft", 0.45), ("mouthSmileLeft", 0.85), ("mouthSmileRight", 0.45), ("browDownLeft", 0.3), ("browOuterUpRight", 0.35)]),
    ("Surprised", &[("browInnerUp", 0.5), ("browOuterUp*", 0.75), ("eyeWide*", 0.5), ("jawOpen", 0.26), ("mouthPucker", 0.3), ("mouthShrugLower", 0.6)]),
    ("Shocked", &[("eyeWide*", 0.88), ("browInnerUp", 0.55), ("browOuterUp*", 0.9), ("jawOpen", 0.72), ("mouthPucker", 0.85), ("mouthRollLower", 0.35), ("mouthShrugLower", 0.9), ("mouthUpperUp*", 0.3)]),
    ("Afraid", &[("browInnerUp", 0.95), ("browDown*", 0.35), ("browOuterUp*", 0.15), ("eyeWide*", 0.8), ("mouthStretch*", 0.55), ("jawOpen", 0.18), ("mouthLowerDown*", 0.35), ("mouthFrown*", 0.2)]),
    ("Worried", &[("browInnerUp", 0.85), ("browDown*", 0.25), ("eyeSquint*", 0.1), ("mouthFrown*", 0.3), ("mouthPress*", 0.35), ("mouthShrugLower", 0.25)]),
    ("Sad", &[("browInnerUp", 0.8), ("browDown*", 0.15), (NAME, 0.18), ("mouthFrown*", 0.55), ("mouthShrugLower", 0.45)]),
    ("Crying", &[("browInnerUp", 1.0), ("browDown*", 0.35), (NAME, 0.5), ("eyeSquint*", 0.35), ("cheekSquint*", 0.4), ("mouthFrown*", 0.6), ("mouthStretch*", 0.3), ("jawOpen", 0.12), ("mouthUpperUp*", 0.15), ("mouthLowerDown*", 0.2), ("mouthShrugLower", 0.3)]),
    ("Hurt", &[(NAME, 0.75), ("eyeSquint*", 0.5), ("cheekSquint*", 0.5), ("browDown*", 0.85), ("browInnerUp", 0.35), ("noseSneer*", 0.6), ("mouthUpperUp*", 0.45), ("mouthStretch*", 0.5), ("mouthLowerDown*", 0.4), ("jawOpen", 0.04)]),
    ("Angry", &[("browDown*", 1.0), ("browOuterUp*", 0.38), ("eyeSquint*", 0.27), ("noseSneer*", 0.3), ("mouthPress*", 0.5), ("mouthFrown*", 0.35), ("mouthShrugLower", 0.25), ("jawForward", 0.3)]),
    ("Furious", &[("browDown*", 1.0), ("browOuterUp*", 0.48), ("eyeSquint*", 0.22), ("noseSneer*", 0.85), ("mouthUpperUp*", 0.5), ("mouthLowerDown*", 0.33), ("mouthStretch*", 0.4), ("jawOpen", 0.05), ("cheekSquint*", 0.3)]),
    ("Shouting", &[("jawOpen", 0.66), ("browDown*", 0.95), ("browOuterUp*", 0.3), ("eyeWide*", 0.15), ("noseSneer*", 0.5), ("mouthUpperUp*", 0.45), ("mouthStretch*", 0.3), ("mouthShrugLower", 0.2)]),
    ("Disgusted", &[("noseSneer*", 0.9), ("mouthUpperUp*", 0.6), ("browDown*", 0.9), ("eyeSquint*", 0.27), ("cheekSquint*", 0.4), ("mouthFrown*", 0.3), ("mouthShrugLower", 0.3), ("mouthLowerDown*", 0.15)]),
    ("Doubtful", &[("browDownRight", 0.75), ("browOuterUpLeft", 0.8), ("eyeSquint*", 0.25), ("mouthPress*", 0.3), ("mouthFrown*", 0.15), ("mouthLeft", 0.25), ("mouthShrugLower", 0.3)]),
    ("Determined", &[("browDown*", 0.6), ("browOuterUp*", 0.15), ("eyeSquint*", 0.3), ("mouthPress*", 0.6), ("jawForward", 0.2), ("mouthShrugLower", 0.2)]),
    ("Tired", &[(NAME, 0.42), ("browInnerUp", 0.25), ("mouthFrown*", 0.15), ("jawOpen", 0.04)]),
];

/// How long [`alive`] goes on until it starts over (seconds).
pub const WHILE: f32 = 13.0;

/// Somebody who stands there blinks and looks about: the shapes that are on `t` seconds into it.
pub fn alive(t: f32) -> Vec<Part> {
    use crate::hairdo::smooth;
    /// When the lids go down: once twice in a row, as people do.
    const BLINKS: [f32; 5] = [1.1, 4.2, 4.58, 7.72, 11.0];
    /// Where the eyes go (to their left, and up), from when to when. Many a glance starts with a blink.
    const GLANCES: [(f32, f32, [f32; 2]); 4] = [(2.4, 4.26, [0.3, -0.06]), (6.0, 7.78, [-0.36, 0.0]), (9.0, 9.9, [0.14, 0.2]), (9.9, 11.06, [-0.1, -0.16])];
    let t = t.rem_euclid(WHILE);
    let shut = BLINKS.iter().map(|b| smooth(0.0, 0.07, t - b) * smooth(0.27, 0.1, t - b)).fold(0.0, f32::max);
    let [aside, up] = GLANCES.iter().fold([0.0f32; 2], |[x, y], (from, to, [a, b])| { let k = smooth(0.0, 0.06, t - from) * smooth(0.06, 0.0, t - to); [x + a * k, y + b * k] });
    let look = |k: f32, names: [&'static str; 2]| names.map(|n| (n, k));
    let mut on = vec![(NAME, shut)];
    on.extend(look(aside.max(0.0), ["eyeLookOutLeft", "eyeLookInRight"]));
    on.extend(look((-aside).max(0.0), ["eyeLookInLeft", "eyeLookOutRight"]));
    on.extend(look(up.max(0.0), ["eyeLookUpLeft", "eyeLookUpRight"]));
    on.extend(look((-up).max(0.0), ["eyeLookDownLeft", "eyeLookDownRight"]));
    on.retain(|o| o.1 > 0.0);
    on
}

/// What one of everyone's ready faces is made of, each side by its own name.
fn parts(name: &str) -> Option<&'static [Part]> {
    static ALL: OnceLock<HashMap<&'static str, Vec<Part>>> = OnceLock::new();
    ALL.get_or_init(|| {
        MOODS.iter().map(|(id, of)| {
            let each = |(n, k): &Part| match n.strip_suffix('*') {
                Some(n) => ["Left", "Right"].map(|side| (crate::face::own(&format!("{n}{side}")), *k)).to_vec(),
                None => vec![(*n, *k)],
            };
            (*id, of.iter().flat_map(each).collect())
        }).collect()
    }).get(name).map(Vec::as_slice)
}

/// A name as people may write it, only its letters and figures.
pub fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// The shapes that a part of a face is, by its name however it is written: one, or one for each side.
pub fn part(name: &str) -> Option<Vec<&'static str>> {
    let name = plain(name);
    if matches!(name.as_str(), "blink" | "eyeblink") {
        return Some(vec![NAME]);
    }
    let shape = |n: &str| crate::face::arkit().find(|a| plain(a) == n);
    if let Some(one) = shape(&name) {
        return Some(vec![one]);
    }
    if let (Some(left), Some(right)) = (shape(&format!("{name}left")), shape(&format!("{name}right"))) {
        return Some(vec![left, right]);
    }
    PARTS.iter().flat_map(|g| g.1).find(|p| plain(p.0) == name).map(|p| vec![p.0])
}

/// The lids' two sides, for the one name of both.
const LIDS: [&str; 2] = ["eyeBlinkLeft", "eyeBlinkRight"];

/// Each side of what a face is made of by its own name; what is no part of a face is left out.
fn sides(of: &Made) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for (s, k) in of.iter().filter_map(|(p, k)| Some((part(p)?, *k))).flat_map(|(all, k)| all.into_iter().map(move |s| (s, k))) {
        for s in if s == NAME { LIDS.to_vec() } else { vec![s] } {
            match out.iter_mut().find(|x| x.0 == s) {
                Some(x) => x.1 += k,
                None => out.push((s, k)),
            }
        }
    }
    out
}

/// And as it is written: one name for both sides where they go as far.
fn joined(parts: &[Part]) -> Made {
    let all: Vec<Part> = parts.iter().flat_map(|(n, k)| if *n == NAME { LIDS.map(|n| (n, *k)).to_vec() } else { vec![(*n, *k)] }).collect();
    let much = |n: &str| all.iter().filter(|p| p.0 == n).map(|p| p.1).sum::<f32>();
    all.iter().filter(|p| much(p.0) > 0.0).map(|(n, _)| {
        let (k, one) = (much(n), n.strip_suffix("Left").or(n.strip_suffix("Right")));
        let both = one.filter(|one| part(one).is_some() && ["Left", "Right"].iter().all(|s| much(&format!("{one}{s}")) == k));
        (both.unwrap_or(n).to_string(), k)
    }).collect()
}

/// Have one part of a face go that far, however it is written: both sides of it, for a name without its
/// side. False: there is no such part.
pub fn put(of: &mut Made, name: &str, much: f32) -> bool {
    let Some(which) = part(name) else { return false };
    let mut all = sides(of);
    for s in if which == [NAME] { LIDS.to_vec() } else { which } {
        match all.iter_mut().find(|x| x.0 == s) {
            Some(x) => x.1 = much,
            None => all.push((s, much)),
        }
    }
    *of = joined(&all);
    true
}

/// How far a face goes in one part, to its left and to its right: the same, where that has no sides.
pub fn much(of: &Made, name: &str) -> [f32; 2] {
    let all = sides(of);
    let on = |s: &str| all.iter().find(|x| x.0 == s).map_or(0.0, |x| x.1);
    match part(name).unwrap_or_default()[..] {
        [NAME] => LIDS.map(on),
        [one] => [on(one); 2],
        [left, right] => [on(left), on(right)],
        _ => [0.0; 2],
    }
}

/// The same face to talk with: brows, eyes and cheeks as they are, and the mouth free for the sounds, which
/// go on top of it. Nothing is left of what holds the lips apart, and little of what the sounds do as well;
/// whole lips of a grin or a laugh are a smile's instead.
pub fn to_talk_with(of: &Made) -> Made {
    const NONE: [&str; 8] = ["jawOpen", "mouthUpperUp", "mouthLowerDown", "mouthFunnel", "mouthClose", "tongueOut", "grin", "laugh"];
    const LITTLE: [&str; 6] = ["mouthStretch", "mouthPucker", "mouthRollUpper", "mouthRollLower", "mouthShrugUpper", "mouthShrugLower"];
    let far = |n: &str| much(of, n)[0];
    let smile = 0.5 * (far("grin") + far("laugh"));
    let of = sides(of).into_iter().map(|(n, k)| {
        let one = n.strip_suffix("Left").or(n.strip_suffix("Right")).unwrap_or(n);
        (n, k * if NONE.contains(&one) { 0.0 } else if LITTLE.contains(&one) { 0.3 } else if one == "noseSneer" { 0.7 } else { 1.0 })
    });
    joined(&of.chain(["mouthSmileLeft", "mouthSmileRight"].map(|n| (n, smile))).collect::<Vec<_>>())
}

/// Whether a face holds the lips so far apart that nobody can say p, b or m with it on.
pub fn parts_the_lips(of: &Made) -> bool {
    let far = |n: &str| much(of, n).into_iter().fold(0.0, f32::max);
    ["jawOpen", "mouthUpperUp", "mouthLowerDown", "mouthFunnel", "tongueOut"].map(far).iter().sum::<f32>() + 0.5 * (far("grin") + far("laugh")) > 0.15
}

/// Why that can't be the name of a face of one's own.
pub fn unfit(name: &str) -> Option<String> {
    let name = name.trim();
    if plain(name).is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
        return Some(format!("\"{name}\" can't be a face's name: it needs letters, and 40 are enough."));
    }
    let shape = crate::face::named(name).is_some_and(|n| !MOODS.iter().any(|m| m.0 == n));
    shape.then(|| format!("A face can't be called {name}: that is one of the shapes faces are made of."))
}

/// Give somebody a face of their own, or their own way to have a ready one; for None that is taken away
/// again.
pub fn own(all: &mut Own, name: &str, to: Option<Made>) {
    let name = name.trim();
    all.retain(|n, _| plain(n) != plain(name));
    if let Some(to) = to {
        all.insert(MOODS.iter().map(|m| m.0).find(|n| plain(n) == plain(name)).unwrap_or(name).to_string(), to);
    }
}

/// A name that is there from now on: as many are kept as characters have faces of their own.
fn kept(name: &str) -> &'static str {
    static ALL: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    let all = all.get_or_insert_default();
    all.get(name).copied().unwrap_or_else(|| {
        let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
        all.insert(name);
        name
    })
}

/// The ready faces somebody has: everyone's, and those of their own, which are there in place of one of
/// everyone's by the same name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Faces(Vec<(&'static str, Vec<Part>)>);

impl Faces {
    /// Those that a character's file has, and in words what in it is none.
    pub fn read(own: &Own) -> (Faces, Vec<String>) {
        let (mut faces, mut wrong) = (vec![], vec![]);
        for (name, of) in own {
            let name = name.trim();
            if let Some(why) = unfit(name) {
                wrong.push(why);
                continue;
            }
            let mut parts: Vec<Part> = vec![];
            for (p, k) in of {
                match part(p) {
                    Some(shapes) => shapes.into_iter().for_each(|s| {
                        let k = if k.is_finite() { k.clamp(0.0, FAR) } else { 0.0 };
                        match parts.iter_mut().find(|x| x.0 == s) {
                            Some(x) => x.1 = (x.1 + k).min(FAR),
                            None if k > 0.0 => parts.push((s, k)),
                            None => {}
                        }
                    }),
                    None => wrong.push(format!("The face {name} can't have {p}: there is no such part of a face.")),
                }
            }
            faces.push((crate::face::named(name).unwrap_or_else(|| kept(name)), parts));
        }
        (Faces(faces), wrong)
    }

    /// Those by name: everyone's first, as [`MOODS`] has them.
    pub fn ready(&self) -> Vec<&'static str> {
        let own = self.0.iter().map(|f| f.0).filter(|n| !MOODS.iter().any(|m| m.0 == *n));
        MOODS.iter().map(|m| m.0).chain(own).collect()
    }

    /// Every shape their face has, in the order they are in a file.
    pub fn names(&self) -> Vec<&'static str> {
        crate::face::names().filter(|n| parts(n).is_none()).chain(self.ready()).collect()
    }

    /// The name of one of those as it is written here, however someone writes it.
    pub fn named(&self, name: &str) -> Option<&'static str> {
        let own = plain(name);
        self.0.iter().map(|f| f.0).find(|n| plain(n) == own).or_else(|| crate::face::named(name))
    }

    /// Whether they have their own way to look so.
    pub fn is_own(&self, name: &str) -> bool {
        self.0.iter().any(|f| f.0 == name)
    }

    /// What a ready face is made of, each side by its own name; nothing for a name that isn't one.
    pub fn parts(&self, name: &str) -> Option<&[Part]> {
        self.0.iter().find(|f| f.0 == name).map(|f| f.1.as_slice()).or_else(|| parts(name))
    }

    /// The same as a file has it: one name for both sides where they are alike.
    pub fn written(&self, name: &str) -> Made {
        joined(self.parts(name).unwrap_or_default())
    }

    /// How far a ready face has its left eye's lids shut, and its right's: none for a name that isn't one.
    pub fn shut(&self, name: &str) -> [f32; 2] {
        self.parts(name).into_iter().flatten().fold([0.0f32; 2], |[l, r], (n, k)| match *n {
            NAME => [l + k, r + k],
            "eyeBlinkLeft" => [l + k, r],
            "eyeBlinkRight" => [l, r + k],
            _ => [l, r],
        }).map(|k| k.min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings};
    use wundur_render::glam::Vec3;

    /// On any face the lids lie on the eyes and not in them, however far a ready face has them down, and
    /// also as they shut from there.
    #[test]
    fn half_shut_lids_stay_on_the_eyes() {
        let d = Settings::default();
        for (i, s) in [
            d,
            d.with("masculine", 1.0).with("lid_heavy", 1.0).with("age", 60.0),
            d.with("asian", 1.0).with("eye_fold", 1.0).with("eye_tilt", -1.0),
            d.with("eye_size", 1.0).with("eye_open", 1.0),
            crate::kinds::tests::cartoon("film", d),
        ].into_iter().enumerate() {
            let mut h = Human::new(s);
            h.learn(&MOODS.map(|m| m.0));
            h.learn(&[NAME]);
            let prims = &h.model.meshes[0].prims;
            let (skin, eyes) = (&prims[0], &prims[1 + h.slots().position(|s| s == "eyes").unwrap()]);
            let shape = |name: &str| &skin.shapes.iter().find(|s| s.name == name).unwrap().positions;
            let blink = shape(NAME);
            for side in [1.0, -1.0] {
                let tris: Vec<[Vec3; 3]> = eyes.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| eyes.positions[i as usize])).filter(|t| t[0].x * side > 0.0).collect();
                let corners: Vec<Vec3> = tris.iter().flatten().copied().collect();
                let ball = crate::face::Ball::of(&corners, side).unwrap();
                let off = |p: Vec3| p.distance(ball.mid) - crate::blink::surface(&tris, ball.mid, (p - ball.mid).normalize());
                // The middles of the skin's triangles before it.
                let near: Vec<[usize; 3]> = skin.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).filter(|t| {
                    let p = t.iter().map(|i| skin.positions[*i]).sum::<Vec3>() / 3.0;
                    p.z > ball.mid.z + 0.3 * ball.wide.z && ((p - ball.mid) / ball.wide).length() < 1.4 && off(p) > 0.0002
                }).collect();
                assert!(near.len() > 200, "{i}: {}", near.len());
                for (name, _) in MOODS {
                    let (by, down) = (shape(name), Faces::default().shut(name)[usize::from(side < 0.0)]);
                    for (k, rest) in [(0.5, 0.0), (1.0, 0.0), (1.0, 1.0 - down)] {
                        let deep = near.iter().map(|t| off(t.iter().map(|v| skin.positions[*v] + by[*v] * k + blink[*v] * rest).sum::<Vec3>() / 3.0)).fold(f32::MAX, f32::min);
                        assert!(deep > if rest > 0.0 { -0.0005 } else { -0.00025 }, "{name} on {i}, {k} and {rest} of a blink: {deep}");
                    }
                }
            }
        }
    }

    /// A character's own faces are there with everyone's, or in place of one of them; what can't be one is
    /// told, and the rest is there all the same.
    #[test]
    fn a_face_of_ones_own() {
        let own: Own = serde_json::from_str(r#"{ "Sly": { "mouth smile left": 0.6, "browDown": 0.4, "tail": 1 }, "angry": { "jawOpen": 2, "Blink": 0.3 }, "jawOpen": {}, "?": {} }"#).unwrap();
        let (faces, wrong) = Faces::read(&own);
        assert!(wrong.len() == 3 && wrong[0].contains('?') && wrong[1].contains("tail") && wrong[2].contains("jawOpen"), "{wrong:?}");
        assert_eq!(faces.parts("Sly"), Some(&[("browDownLeft", 0.4), ("browDownRight", 0.4), ("mouthSmileLeft", 0.6)][..]));
        assert_eq!(faces.parts("Angry"), Some(&[(NAME, 0.3), ("jawOpen", FAR)][..]));
        let names = faces.names();
        assert!(names.len() == crate::face::names().count() + 1 && names.last() == Some(&"Sly") && faces.named("sLY") == Some("Sly") && faces.is_own("Angry") && !faces.is_own("Sad"));
        assert!(faces.shut("Angry") == [0.3; 2] && Faces::default().shut("Angry") == [0.0; 2]);
        let mut h = Human::new(Settings::default());
        let shape = |h: &Human, name: &str| h.model.meshes[0].prims[0].shapes.iter().find(|s| s.name == name).map(|s| s.positions.clone());
        h.express(&[("Angry", 1.0), ("Sad", 0.5)]);
        let (angry, sad) = (shape(&h, "Angry").unwrap(), shape(&h, "Sad").unwrap());
        assert_eq!(h.own_faces(&own), wrong);
        assert!(shape(&h, "Angry").unwrap() != angry && shape(&h, "Sad").unwrap() == sad);
        h.express(&[("Sly", 1.0)]);
        assert!(shape(&h, "Sly").is_some());
        // Taken away again, nobody makes it any more, and the other is everyone's again.
        h.own_faces(&Own::new());
        assert!(h.face_on().is_empty() && shape(&h, "Sly").is_none());
        h.express(&[("Angry", 1.0)]);
        assert!(shape(&h, "Angry").unwrap() == angry);
    }

    /// A face is changed part by part, both sides in one or each by itself, and taken away again.
    #[test]
    fn a_face_is_changed_a_part_at_a_time() {
        let all = Faces::default();
        for (name, _) in MOODS {
            // As it is written it is the same face.
            let (same, wrong) = Faces::read(&Own::from([(name.to_string(), all.written(name))]));
            let of = |f: &Faces| { let mut p = sides(&joined(f.parts(name).unwrap())); p.sort_by(|a, b| a.0.cmp(b.0)); p };
            assert!(wrong.is_empty() && of(&same) == of(&all) && same.shut(name) == all.shut(name), "{name}");
        }
        let mut sad = all.written("Sad");
        assert!(sad["eyeBlink"] == 0.18 && sad["mouthFrown"] == 0.55 && !sad.contains_key(NAME));
        assert!(put(&mut sad, "mouth frown left", 0.2) && !put(&mut sad, "tail", 1.0));
        assert!(much(&sad, "mouthFrown") == [0.2, 0.55] && sad["mouthFrownLeft"] == 0.2 && sad["mouthFrownRight"] == 0.55 && !sad.contains_key("mouthFrown"));
        assert!(put(&mut sad, "mouthFrown", 0.7) && put(&mut sad, "Blink", 0.0) && put(&mut sad, "jawOpen", 0.1));
        assert!(sad["mouthFrown"] == 0.7 && !sad.contains_key("mouthFrownLeft") && !sad.contains_key("eyeBlink") && much(&sad, "jawOpen") == [0.1; 2]);
        let mut mine = Own::default();
        own(&mut mine, " sad", Some(sad.clone()));
        own(&mut mine, "Sly", Some(Made::from([("grin".into(), 0.3)])));
        assert!(mine.keys().eq(["Sad", "Sly"]) && unfit("Sly").is_none() && unfit("Sad").is_none() && unfit("jaw open").is_some() && unfit(" ").is_some());
        own(&mut mine, "SLY", None);
        assert!(mine == Own::from([("Sad".into(), sad)]));
    }

    /// Somebody who looks about ends as they began, blinks all the way, and looks one way at a time.
    #[test]
    fn who_stands_there_blinks_and_looks_about() {
        assert!(alive(0.0).is_empty() && alive(WHILE).is_empty() && alive(WHILE - 0.01).is_empty());
        let all: Vec<Vec<Part>> = (0..1300).map(|i| alive(i as f32 * 0.01)).collect();
        assert!(all.iter().flatten().all(|(n, k)| *k <= 1.0 && (*n == NAME || *k < 0.4) && crate::face::named(n) == Some(*n)));
        assert!(all.iter().flatten().filter(|p| p.0 == NAME && p.1 > 0.99).count() >= 5);
        assert!(all.iter().all(|on| on.iter().filter(|p| p.0.starts_with("eyeLookOut")).count() <= 1));
    }

    /// Every part people can choose is one, by the name it is chosen by, and no shape is left out.
    #[test]
    fn what_faces_are_made_of_is_all_there() {
        let all: Vec<&str> = PARTS.iter().flat_map(|g| g.1).flat_map(|p| part(p.0).unwrap()).collect();
        assert!(crate::face::arkit().filter(|n| !n.starts_with("eyeBlink")).all(|n| all.contains(&n)));
        assert!(all.len() == 52 - 2 + 1 + 2 && part("eye blink right") == Some(vec!["eyeBlinkRight"]) && part("viseme_aa").is_none());
        for (name, _) in MOODS {
            assert!(parts(name).unwrap().iter().all(|p| all.contains(&p.0) || p.0.starts_with("eyeBlink")), "{name}");
        }
    }

    /// Lids that a ready face has part of the way down go only the rest of it in a blink.
    #[test]
    fn a_blink_goes_the_rest_of_the_way() {
        let mut h = Human::new(Settings::default());
        let mut on = |face: &[(&'static str, f32)]| { h.express(face); h.face_on().into_iter().collect::<HashMap<_, _>>() };
        let shut = |n: &str| Faces::default().shut(n);
        let hurt = shut("Hurt")[0];
        assert!(hurt > 0.5 && shut("Smile") == [0.0; 2] && shut("Wink") == [1.0, 0.0] && shut("jawOpen") == [0.0; 2]);
        assert_eq!(on(&[("Hurt", 1.0), (NAME, 1.0)])[NAME], 1.0 - hurt);
        assert_eq!(on(&[("Hurt", 0.5), (NAME, 0.2)])[NAME], 0.2);
        assert_eq!(on(&[("Smile", 1.0), (NAME, 1.0)])[NAME], 1.0);
        assert_eq!(on(&[("Wink", 1.0), ("eyeBlinkRight", 1.0), ("eyeBlinkLeft", 1.0)]), HashMap::from([("Wink", 1.0), ("eyeBlinkRight", 1.0), ("eyeBlinkLeft", 0.0)]));
        // One name twice doesn't shut an eye twice.
        assert_eq!(on(&[("eyeBlinkLeft", 0.7), (NAME, 1.0)])[NAME], 1.0 - 0.7);
    }
}
