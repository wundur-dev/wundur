//! Ready faces: what all of a face does as a person smiles, is shocked or angry. Each is made of the
//! face's other shapes ([`crate::face::names`]) and is one of them, so a game can blend to it in one
//! step, or put its own together from the same parts.
//!
//! How a smile, a grin and a laugh go is from real people's (GNM's sampler of whole expressions): the
//! middle of the upper lip goes up nearly as far as the corners, the mouth gets wider more than it
//! bends, and the eyes stay open.

use std::collections::HashMap;
use std::sync::OnceLock;

/// A shape and how far it goes; `*` at its end is both sides of it.
type Part = (&'static str, f32);

/// The ready faces, by the name they have in a file.
#[rustfmt::skip]
pub const MOODS: [(&str, &[Part]); 6] = [
    ("Smile", &[("mouthSmile*", 0.9), ("eyeSquint*", 0.25), ("browDown*", 0.16), ("browOuterUp*", 0.1)]),
    ("Grin", &[("grin", 1.0), ("eyeSquint*", 0.32), ("cheekSquint*", 0.12), ("browDown*", 0.2), ("browOuterUp*", 0.15)]),
    ("Laugh", &[("laugh", 1.0), ("jawOpen", 0.42), ("eyeSquint*", 0.42), ("cheekSquint*", 0.2), ("browDown*", 0.24), ("browOuterUp*", 0.28)]),
    ("Shocked", &[("eyeWide*", 0.8), ("browInnerUp", 0.55), ("browOuterUp*", 0.9), ("jawOpen", 0.62), ("mouthPucker", 0.27), ("mouthFunnel", 0.1), ("mouthShrugLower", 0.6), ("mouthUpperUp*", 0.13)]),
    ("Angry", &[("browDown*", 1.0), ("browOuterUp*", 0.7), ("eyeSquint*", 0.27), ("noseSneer*", 0.3), ("mouthPress*", 0.5), ("mouthFrown*", 0.35), ("mouthShrugLower", 0.25), ("jawForward", 0.3)]),
    ("Furious", &[("browDown*", 1.0), ("browOuterUp*", 0.85), ("eyeSquint*", 0.22), ("noseSneer*", 0.85), ("mouthUpperUp*", 0.5), ("mouthLowerDown*", 0.33), ("mouthStretch*", 0.4), ("jawOpen", 0.05), ("cheekSquint*", 0.3)]),
];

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
