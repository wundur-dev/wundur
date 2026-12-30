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
pub type Own = BTreeMap<String, BTreeMap<String, f32>>;

/// The furthest a face of one's own goes in one of its parts: 1 is as far as people do.
pub const FAR: f32 = 1.5;

/// What a face is made of, in groups: ARKit's names, without the side for what there is one of each
/// side, and in words. With them two whole ones of real people's, of which the grin and the laugh are.
#[rustfmt::skip]
pub const PARTS: [(&str, &[(&str, &str)]); 5] = [
    ("Brows", &[("browInnerUp", "Inner brows up"), ("browOuterUp", "Outer brows up"), ("browDown", "Brows down")]),
    ("Eyes", &[("eyeBlink", "Lids shut"), ("eyeWide", "Eyes wide open"), ("eyeSquint", "Eyes narrowed"), ("eyeLookUp", "Look up"), ("eyeLookDown", "Look down"), ("eyeLookIn", "Look towards the nose"), ("eyeLookOut", "Look away from the nose")]),
    ("Cheeks and nose", &[("cheekSquint", "Cheeks raised"), ("cheekPuff", "Cheeks blown out"), ("noseSneer", "Nose wrinkled")]),
    ("Mouth", &[("mouthSmile", "Smile"), ("grin", "Grin, teeth showing"), ("laugh", "Laugh, mouth open"), ("mouthFrown", "Corners down"), ("mouthDimple", "Corners back"), ("mouthStretch", "Corners out"), ("mouthUpperUp", "Upper lip raised"), ("mouthLowerDown", "Lower lip lowered"), ("mouthPress", "Lips pressed together"), ("mouthRollUpper", "Upper lip rolled in"), ("mouthRollLower", "Lower lip rolled in"), ("mouthShrugUpper", "Upper lip pushed up"), ("mouthShrugLower", "Lower lip pushed up"), ("mouthPucker", "Lips as for a kiss"), ("mouthFunnel", "Lips turned out"), ("mouthLeft", "Mouth to their left"), ("mouthRight", "Mouth to their right"), ("mouthClose", "Lips meet over an open jaw")]),
    ("Jaw and tongue", &[("jawOpen", "Jaw open"), ("jawForward", "Jaw forward"), ("jawLeft", "Jaw to their left"), ("jawRight", "Jaw to their right"), ("tongueOut", "Tongue out")]),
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
    ("Shocked", &[("eyeWide*", 0.8), ("browInnerUp", 0.55), ("browOuterUp*", 0.9), ("jawOpen", 0.62), ("mouthPucker", 0.27), ("mouthFunnel", 0.1), ("mouthShrugLower", 0.6), ("mouthUpperUp*", 0.13)]),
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
fn plain(name: &str) -> String {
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
            let known = crate::face::named(name);
            let ready = known.is_some_and(|n| MOODS.iter().any(|m| m.0 == n));
            if plain(name).is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
                wrong.push(format!("\"{name}\" can't be a face's name: it needs letters, and 40 are enough."));
                continue;
            }
            if known.is_some() && !ready {
                wrong.push(format!("A face can't be called {name}: that is one of the shapes faces are made of."));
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
            faces.push((known.unwrap_or_else(|| kept(name)), parts));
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
