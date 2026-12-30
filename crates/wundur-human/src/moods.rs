//! Ready faces: what all of a face does as a person smiles, is shocked or cries. Each is made of the
//! face's other shapes ([`crate::face::names`]) and is one of them, so a game can blend to it in one
//! step, or put its own together from the same parts.
//!
//! How a smile, a grin and a laugh go is from real people's (GNM's sampler of whole expressions): the
//! middle of the upper lip goes up nearly as far as the corners, the mouth gets wider more than it
//! bends, and the eyes stay open.
//!
//! Some have the lids part of the way down ([`shut`]). Who has one of those on is shut already at that
//! much less than a whole blink.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::blink::NAME;

/// A shape and how far it goes; `*` at its end is both sides of it.
type Part = (&'static str, f32);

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

/// How far a ready face has its left eye's lids shut, and its right's: none for a name that isn't one.
pub fn shut(name: &str) -> [f32; 2] {
    parts(name).into_iter().flatten().fold([0.0; 2], |[l, r], (n, k)| match *n {
        NAME => [l + k, r + k],
        "eyeBlinkLeft" => [l + k, r],
        "eyeBlinkRight" => [l, r + k],
        _ => [l, r],
    })
}

/// What a ready face is made of, each side by its own name; nothing for a name that isn't one.
pub(crate) fn parts(name: &str) -> Option<&'static [Part]> {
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
                    let (by, down) = (shape(name), shut(name)[usize::from(side < 0.0)]);
                    for (k, rest) in [(0.5, 0.0), (1.0, 0.0), (1.0, 1.0 - down)] {
                        let deep = near.iter().map(|t| off(t.iter().map(|v| skin.positions[*v] + by[*v] * k + blink[*v] * rest).sum::<Vec3>() / 3.0)).fold(f32::MAX, f32::min);
                        assert!(deep > if rest > 0.0 { -0.0005 } else { -0.00025 }, "{name} on {i}, {k} and {rest} of a blink: {deep}");
                    }
                }
            }
        }
    }

    /// Lids that a ready face has part of the way down go only the rest of it in a blink.
    #[test]
    fn a_blink_goes_the_rest_of_the_way() {
        let mut h = Human::new(Settings::default());
        let mut on = |face: &[(&'static str, f32)]| { h.express(face); h.face_on().into_iter().collect::<HashMap<_, _>>() };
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
