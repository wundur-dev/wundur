//! What a face can do: single moves in words, whole faces made of them, and sounds.

use wundur_human::moods::{Own, plain};

use crate::Gnm;

/// What a face can do, in words: a label, the muscles that do it, of both sides, and how much of them is all
/// of it. GNM's brows and lids move less by themselves than people's do.
pub const MOVES: [(&str, &[&str], f32); 35] = [
    // As GNM's own sampler makes them (`tools/faces.py`): the whole face at once, most of all the mouth.
    ("Grin", &["whole_grin"], 1.0),
    ("Big smile", &["whole_smile"], 1.0),
    ("Mouth, glum", &["whole_glum"], 1.0),
    ("Mouth, sulking", &["whole_sulk"], 1.0),
    ("Snarl", &["whole_snarl"], 1.0),
    ("Sneer", &["whole_sneer"], 1.0),
    ("Gasp", &["whole_gasp"], 1.0),
    ("Gasp, rounder", &["whole_shock"], 1.0),
    ("Smile", &["lip_corner_puller_l", "lip_corner_puller_r"], 1.0),
    ("Smile, one side", &["lip_corner_puller_l"], 1.0),
    ("Dimples", &["dimpler_l", "dimpler_r"], 1.0),
    ("Mouth corners down", &["lip_corner_depressor_l", "lip_corner_depressor_r"], 1.0),
    ("Mouth open", &["jaw_drop"], 1.0),
    ("Lips parted", &["lower_lip_depressor_l", "lower_lip_depressor_r"], 1.0),
    ("Upper lip raised", &["upper_lip_raiser_l", "upper_lip_raiser_r"], 1.0),
    ("Kiss", &["lip_pucker_l", "lip_pucker_r"], 1.0),
    ("Lips forward", &["lip_funneler_lb", "lip_funneler_lt", "lip_funneler_rb", "lip_funneler_rt"], 1.0),
    ("Lips pressed", &["lip_pressor_l", "lip_pressor_r"], 1.0),
    ("Lips tightened", &["lip_tightener_l", "lip_tightener_r"], 1.0),
    ("Lips wide", &["lip_stretcher_l", "lip_stretcher_r"], 1.0),
    ("Chin up", &["chin_raiser_b", "chin_raiser_t"], 1.0),
    ("Jaw forward", &["jaw_thrust"], 1.0),
    ("Jaw to a side", &["jaw_sideways_left"], 1.0),
    ("Cheeks raised", &["cheek_raiser_l", "cheek_raiser_r"], 1.0),
    ("Cheeks puffed", &["cheek_puff_l", "cheek_puff_r"], 1.0),
    ("Nose wrinkled", &["nose_wrinkler_l", "nose_wrinkler_r"], 1.0),
    ("Inner brows up", &["inner_brow_raiser_l", "inner_brow_raiser_r"], 1.5),
    ("Outer brows up", &["outer_brow_raiser_l", "outer_brow_raiser_r"], 1.2),
    ("Brows down", &["brow_lowerer_l", "brow_lowerer_r"], 1.2),
    ("Eyes wide", &["upper_lid_raiser_l", "upper_lid_raiser_r"], 2.0),
    ("Lids tight", &["lid_tightener_l", "lid_tightener_r"], 1.0),
    ("Eyes shut", &["eyes_closed_l", "eyes_closed_r"], 1.0),
    ("Wink", &["eyes_closed_l"], 1.0),
    ("Tongue out", &["tongue_out"], 1.0),
    ("Tongue down", &["tongue_down"], 1.0),
];

type Made = &'static [(&'static str, f32)];

/// Whole faces, of those.
pub const FACES: [(&str, Made); 9] = [
    ("At rest", &[]),
    ("Happy", &[("Big smile", 1.0), ("Cheeks raised", 0.55), ("Outer brows up", 0.17)]),
    // Its lowered brows alone look tired: angry ones slant, down at the nose and up from there. They take the lids along
    // with them, which are held up against that, or they would be half shut.
    ("Glaring", &[("Brows down", 1.2), ("Inner brows up", -0.43), ("Outer brows up", 0.95), ("Eyes wide", 0.6), ("Lids tight", 0.3), ("Mouth, sulking", 0.5), ("Mouth corners down", 0.5), ("Jaw forward", 0.2)]),
    ("Angry", &[("Snarl", 0.85), ("Brows down", 0.95), ("Inner brows up", -0.43), ("Outer brows up", 0.95), ("Eyes wide", 0.9), ("Nose wrinkled", 0.1), ("Mouth open", 0.12)]),
    ("Sad", &[("Mouth, glum", 0.45), ("Inner brows up", 1.0), ("Brows down", 0.29), ("Chin up", 0.45), ("Mouth corners down", 0.25), ("Lids tight", 0.15)]),
    ("Shocked", &[("Gasp", 0.95), ("Mouth open", 0.2), ("Upper lip raised", 0.65), ("Inner brows up", 0.6), ("Outer brows up", 0.83), ("Eyes wide", 0.75), ("Tongue down", 0.3)]),
    ("Disgusted", &[("Sneer", 0.45), ("Nose wrinkled", 0.8), ("Upper lip raised", 0.3), ("Brows down", 0.45), ("Eyes wide", 0.2), ("Mouth corners down", 0.4)]),
    ("Doubtful", &[("Outer brows up", 0.5), ("Smile, one side", 0.4), ("Lips pressed", 0.4)]),
    ("Winking", &[("Wink", 1.0), ("Smile", 0.35), ("Smile, one side", 0.4), ("Cheeks raised", 0.3)]),
];

/// What the mouth's shapes for speech are made of, by the names files have them under
/// (`wundur_human::mouth::SOUNDS`).
const SOUNDS: [(&str, Made); 15] = [
    ("jawOpen", &[("jaw_drop", 1.0)]),
    ("viseme_PP", &[("lip_pressor_*", 0.45), ("lips_toward", 0.3)]),
    ("viseme_FF", &[("jaw_drop", 0.05), ("lip_suck_lb", 0.45), ("lip_suck_rb", 0.45), ("upper_lip_raiser_*", 0.25)]),
    ("viseme_TH", &[("jaw_drop", 0.14), ("upper_lip_raiser_*", 0.12), ("lower_lip_depressor_*", 0.12), ("tongue_out", 0.25)]),
    ("viseme_DD", &[("jaw_drop", 0.12), ("upper_lip_raiser_*", 0.12), ("lower_lip_depressor_*", 0.15)]),
    ("viseme_kk", &[("jaw_drop", 0.18), ("upper_lip_raiser_*", 0.15), ("lower_lip_depressor_*", 0.1)]),
    ("viseme_CH", &[("jaw_drop", 0.08), ("lip_pucker_*", 0.65)]),
    ("viseme_SS", &[("jaw_drop", 0.05), ("lip_stretcher_*", 0.3), ("lip_corner_puller_*", 0.18), ("upper_lip_raiser_*", 0.25), ("lower_lip_depressor_*", 0.3)]),
    ("viseme_nn", &[("jaw_drop", 0.12), ("upper_lip_raiser_*", 0.12), ("lower_lip_depressor_*", 0.1)]),
    ("viseme_RR", &[("jaw_drop", 0.12), ("lip_pucker_*", 0.4), ("upper_lip_raiser_*", 0.12)]),
    ("viseme_aa", &[("jaw_drop", 0.5), ("upper_lip_raiser_*", 0.12), ("lip_stretcher_*", 0.1)]),
    ("viseme_E", &[("jaw_drop", 0.3), ("lip_stretcher_*", 0.3), ("lip_corner_puller_*", 0.15), ("upper_lip_raiser_*", 0.15)]),
    ("viseme_I", &[("jaw_drop", 0.14), ("lip_corner_puller_*", 0.25), ("lip_stretcher_*", 0.3), ("upper_lip_raiser_*", 0.15), ("lower_lip_depressor_*", 0.15)]),
    ("viseme_O", &[("jaw_drop", 0.35), ("lip_pucker_*", 0.6)]),
    ("viseme_U", &[("jaw_drop", 0.1), ("lip_pucker_*", 0.9)]),
];

/// A small smile, the lips together: what a face can rest in.
const SMALL: Made = &[("lip_corner_puller_*", 0.45), ("cheek_raiser_*", 0.25), ("dimpler_*", 0.08)];

/// A whole face by its name.
pub fn face(name: &str) -> Option<Made> {
    FACES.iter().find(|f| plain(f.0) == plain(name)).map(|f| f.1)
}

/// One of [`MOVES`] as it is written there, however someone writes it.
pub fn a_move(name: &str) -> Option<&'static str> {
    MOVES.iter().map(|m| m.0).find(|m| plain(m) == plain(name))
}

/// Whether that is how they look with no face on.
fn rests(name: &str) -> bool {
    matches!(plain(name).as_str(), "rest" | "atrest")
}

/// Why that can't be the name of a face of one's own.
pub fn unfit(name: &str) -> Option<String> {
    if rests(name) { Some(format!("A face can't be called {}: that is how they look with none on.", name.trim())) } else { wundur_human::moods::unfit(name) }
}

/// Whether a face holds the lips so far apart that nobody can say p, b or m with it on.
pub fn parts_the_lips(moves: &[(&'static str, f32)]) -> bool {
    let gnm = Gnm::get();
    let [upper, lower] = gnm.lips();
    let up = |muscle: &str, point: usize| gnm.expression(muscle).into_iter().flatten().find(|r| usize::from(r.0) == point).map_or(0.0, |r| r.1.y);
    let does = Does { moves: moves.to_vec(), says: vec![("viseme_PP", 1.0)], ..Default::default() };
    gnm.points[upper].y - gnm.points[lower].y + does.muscles().iter().map(|(m, k)| (up(m, upper) - up(m, lower)) * k).sum::<f32>() > 0.0
}

/// How far a move goes in a face of one's own: the other way, and at most.
pub const FAR: [f32; 2] = [-1.0, 1.5];

/// The whole faces somebody has: everyone's ([`FACES`]), and those their file has, which are made of [`MOVES`] and of
/// everyone's faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Faces(Vec<(String, Mixed)>);

/// The moves a face of one's own is made of, and how much of each.
type Mixed = Vec<(&'static str, f32)>;

impl Faces {
    /// Those that a character's file has, and in words what in it is none.
    pub fn read(own: &Own) -> (Faces, Vec<String>) {
        let (mut faces, mut wrong): (Vec<(String, Mixed)>, Vec<String>) = (vec![], vec![]);
        for (name, of) in own {
            let name = name.trim();
            if let Some(why) = unfit(name) {
                wrong.push(why);
                continue;
            }
            let mut moves = Mixed::new();
            for (part, k) in of {
                let k = if k.is_finite() { k.clamp(FAR[0], FAR[1]) } else { 0.0 };
                let Some(all) = a_move(part).map(|m| vec![(m, 1.0)]).or_else(|| face(part).map(<[_]>::to_vec)) else {
                    wrong.push(format!("The face {name} can't have {part}: on Google's model a face is made of its own moves and faces."));
                    continue;
                };
                for (m, much) in all {
                    match moves.iter_mut().find(|x| x.0 == m) {
                        Some(x) => x.1 += much * k,
                        None => moves.push((m, much * k)),
                    }
                }
            }
            // Made only of what there isn't, it would be one that does nothing.
            if moves.is_empty() && !of.is_empty() {
                continue;
            }
            let name = FACES.iter().map(|f| f.0).find(|n| plain(n) == plain(name)).unwrap_or(name);
            faces.push((name.into(), moves));
        }
        (Faces(faces), wrong)
    }

    /// Those by name: everyone's first, but for the one at rest.
    pub fn ready(&self) -> Vec<&str> {
        let own = self.0.iter().map(|f| f.0.as_str()).filter(|n| face(n).is_none());
        FACES.iter().skip(1).map(|f| f.0).chain(own).collect()
    }

    /// The name of one of those as it is written here, however someone writes it.
    pub fn named(&self, name: &str) -> Option<&str> {
        self.ready().into_iter().find(|n| plain(n) == plain(name))
    }

    /// One of those as somebody asks for it, or none of them ("rest"), and how much of it where that is said: "Angry 0.7".
    pub fn asked(&self, face: &str) -> Result<(&str, f32), String> {
        let named = |n: &str| if rests(n) { Some(FACES[0].0) } else { self.named(n) };
        let some = || {
            let (name, much) = face.trim().rsplit_once(char::is_whitespace)?;
            Some((named(name)?, much.parse::<f32>().ok().filter(|k| (0.0..=1.0).contains(k))?))
        };
        named(face).map(|n| (n, 1.0)).or_else(some).ok_or_else(|| {
            let all: Vec<&str> = [FACES[0].0].into_iter().chain(self.ready()).collect();
            format!("no face \"{}\" on Google's model: name one, with how much of it from 0 to 1 after it if not all ({})", face.trim(), all.join(", "))
        })
    }

    /// Whether they have their own way to look so.
    pub fn is_own(&self, name: &str) -> bool {
        self.0.iter().any(|f| f.0 == name)
    }

    /// The moves one of those is made of.
    pub fn moves(&self, name: &str) -> Option<&[(&'static str, f32)]> {
        self.0.iter().find(|f| f.0 == name).map(|f| f.1.as_slice()).or_else(|| face(name))
    }
}

/// What somebody's face does, all at once. Our own model and GNM's have faces of their own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Does {
    /// So much of each of [`MOVES`], on GNM's.
    pub moves: Vec<(&'static str, f32)>,
    /// So much of each of our own's ([`wundur_human::moods`]), on that.
    pub looks: Vec<(&'static str, f32)>,
    /// So much of each of the mouth's shapes for speech.
    pub says: Vec<(&'static str, f32)>,
    /// How far the eyes are shut (0 to 1).
    pub shut: f32,
    /// Where they look: to their left, and up (-1 to 1).
    pub gaze: [f32; 2],
    /// How much of a small smile it rests in.
    pub smile: f32,
}

impl Does {
    /// The muscles that takes, and how much of each.
    pub fn muscles(&self) -> Vec<(&'static str, f32)> {
        let mut out: Vec<(&'static str, f32)> = vec![];
        let mut add = |m: &'static str, k: f32| if k != 0.0 {
            match out.iter_mut().find(|o| o.0 == m) {
                Some(o) => o.1 += k,
                None => out.push((m, k)),
            }
        };
        let all = |of: Made, k: f32, add: &mut dyn FnMut(&'static str, f32)| {
            for (m, much) in of {
                match m.strip_suffix('*') {
                    Some(m) => sides(m).into_iter().for_each(|m| add(m, much * k)),
                    None => add(m, much * k),
                }
            }
        };
        for (label, k) in &self.moves {
            if let Some((_, of, much)) = MOVES.iter().find(|m| m.0 == *label) {
                of.iter().for_each(|m| add(m, k * much));
            }
        }
        for (sound, k) in &self.says {
            if let Some((_, of)) = SOUNDS.iter().find(|s| s.0 == *sound) {
                all(of, *k, &mut add);
            }
        }
        // It gives way to anything else a face does, and rounded lips can't smile.
        let busy = self.moves.iter().filter(|m| !matches!(m.0, "Eyes shut" | "Wink")).map(|m| m.1.abs()).sum::<f32>().min(1.0);
        let round = self.says.iter().filter(|s| matches!(s.0, "viseme_U" | "viseme_O" | "viseme_CH" | "viseme_RR" | "viseme_PP" | "viseme_FF")).map(|s| s.1).sum::<f32>().min(1.0);
        all(SMALL, self.smile * (1.0 - busy) * (1.0 - 0.8 * round), &mut add);
        ["eyes_closed_l", "eyes_closed_r"].into_iter().for_each(|m| add(m, self.shut));
        // The lids go with where they look.
        let up = self.gaze[1];
        let look = if up < 0.0 { ["eyes_look_down_l", "eyes_look_down_r"] } else { ["eyes_look_up_l", "eyes_look_up_r"] };
        look.into_iter().for_each(|m| add(m, up.abs()));
        // Turned round, one is another muscle's work, and there is little to that: but the inner ends of brows go right
        // down in a fury, much further than those that lower a brow take them.
        let least = |m: &str| if m.starts_with("inner_brow_raiser") { -2.0 } else { -0.5 };
        out.into_iter().map(|(m, k)| (m, k.clamp(least(m), if m.starts_with("eyes_closed") { 1.0 } else { 2.0 }))).collect()
    }
}

/// A muscle of both sides, by the start of its name.
fn sides(m: &str) -> [&'static str; 2] {
    let of = |side: &str| {
        let name = format!("{m}{side}");
        *PAIRED.iter().find(|p| **p == name).unwrap_or_else(|| panic!("no muscle {name}"))
    };
    [of("l"), of("r")]
}

/// Those that whole sounds name for both sides at once.
const PAIRED: [&str; 18] = [
    "lip_pressor_l", "lip_pressor_r", "upper_lip_raiser_l", "upper_lip_raiser_r", "lower_lip_depressor_l", "lower_lip_depressor_r", "lip_pucker_l", "lip_pucker_r", "lip_stretcher_l", "lip_stretcher_r",
    "lip_corner_puller_l", "lip_corner_puller_r", "cheek_raiser_l", "cheek_raiser_r", "dimpler_l", "dimpler_r", "lid_tightener_l", "lid_tightener_r",
];

/// Every muscle anything here moves.
pub(crate) fn every() -> impl Iterator<Item = &'static str> {
    let of = MOVES.iter().flat_map(|m| m.1.iter().copied());
    of.chain(PAIRED).chain(["lips_toward", "lip_suck_lb", "lip_suck_rb", "eyes_look_down_l", "eyes_look_down_r", "eyes_look_up_l", "eyes_look_up_r"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_and_sound_is_made_of_what_there_is() {
        let gnm = Gnm::get();
        every().for_each(|m| assert!(gnm.expression(m).is_some_and(|r| !r.is_empty()), "{m}"));
        for (face, of) in &FACES {
            of.iter().for_each(|(m, _)| assert!(MOVES.iter().any(|x| x.0 == *m), "{face}: {m}"));
        }
        for (sound, _) in &wundur_human::mouth::SOUNDS {
            let does = Does { says: vec![(sound, 1.0)], ..Default::default() };
            assert!(!does.muscles().is_empty() && does.muscles().iter().all(|m| every().any(|e| e == m.0)), "{sound}");
        }
    }

    #[test]
    fn a_face_of_ones_own_is_made_of_moves_and_whole_faces() {
        let of = |all: &[(&str, &[(&str, f32)])]| Faces::read(&all.iter().map(|(n, of)| (n.to_string(), of.iter().map(|(p, k)| (p.to_string(), *k)).collect())).collect());
        let (faces, wrong) = of(&[
            ("Mood_Calm", &[("smile", 0.1), ("Lids tight", 0.2)]),
            ("Mood_Angry", &[("Glaring", 1.0)]),
            // Halfway between two, which share a move; and their own way to be sad.
            ("Uneasy", &[("Sad", 0.5), ("Shocked", 0.5)]),
            ("sad", &[("Mouth, glum", 5.0)]),
            // Of our own model's making, and a name that is a shape's.
            ("Sly", &[("browDown", 0.4), ("Smile, one side", 0.5)]),
            ("jawOpen", &[("Smile", 1.0)]),
        ]);
        assert_eq!(faces.moves("Mood_Calm").unwrap(), [("Lids tight", 0.2), ("Smile", 0.1)]);
        assert_eq!(faces.moves("Mood_Angry").unwrap(), face("Glaring").unwrap());
        let up = |n: &str| face(n).unwrap().iter().find(|m| m.0 == "Inner brows up").unwrap().1;
        assert!((faces.moves("Uneasy").unwrap().iter().find(|m| m.0 == "Inner brows up").unwrap().1 - (up("Sad") + up("Shocked")) / 2.0).abs() < 1e-6);
        assert_eq!(faces.moves("Sad").unwrap(), [("Mouth, glum", FAR[1])]);
        assert_eq!(faces.moves("Sly").unwrap(), [("Smile, one side", 0.5)]);
        assert!(wrong.len() == 2 && ["jawOpen", "browDown"].iter().all(|n| wrong.iter().any(|w| w.contains(n))), "{wrong:?}");
        assert_eq!(faces.ready(), ["Happy", "Glaring", "Angry", "Sad", "Shocked", "Disgusted", "Doubtful", "Winking", "Mood_Angry", "Mood_Calm", "Sly", "Uneasy"]);
        assert!(faces.named(" mood_calm") == Some("Mood_Calm") && faces.named("at rest").is_none() && faces.is_own("Sad") && !faces.is_own("Happy"));
        // One that is made of nothing Google's model has isn't there: everyone's own is, where it was to go in its place.
        let (faces, wrong) = of(&[("Angry", &[("browDown", 1.0)]), ("Sly", &[("mouthSmileLeft", 0.6)]), ("Blank", &[]), ("rest", &[("Smile", 1.0)])]);
        assert!(wrong.len() == 3 && !faces.is_own("Angry") && faces.moves("Angry") == face("Angry") && faces.named("Sly").is_none() && faces.moves("Blank") == Some(&[][..]), "{wrong:?}");
        assert!(faces.named("rest").is_none() && unfit("At rest").is_some() && unfit("jawOpen").is_some() && unfit("Smile").is_none());
    }

    #[test]
    fn a_face_is_asked_for_by_its_name_and_how_much_of_it() {
        let own = ["Mood_Calm", "Look 2"].map(|n| (n.to_string(), [("Smile".to_string(), 0.1)].into_iter().collect()));
        let (faces, _) = Faces::read(&own.into_iter().collect());
        for (asked, is) in [("angry 0.7", ("Angry", 0.7)), ("rest", ("At rest", 1.0)), (" Sad ", ("Sad", 1.0)), ("mood calm 0.5", ("Mood_Calm", 0.5)), ("look 2", ("Look 2", 1.0)), ("Look 2 0.5", ("Look 2", 0.5))] {
            assert_eq!(faces.asked(asked), Ok(is), "{asked}");
        }
        for wrong in ["Bored", "Sad 3", "", "0.5"] {
            let e = faces.asked(wrong).unwrap_err();
            assert!(e.contains("Doubtful") && e.contains("Look 2"), "{e}");
        }
    }

    #[test]
    fn a_small_smile_gives_way_to_what_else_a_face_does() {
        let of = |d: &Does, m: &str| d.muscles().iter().find(|x| x.0 == m).map_or(0.0, |x| x.1);
        let rests = Does { smile: 1.0, ..Default::default() };
        assert!(of(&rests, "lip_corner_puller_l") > 0.4);
        let angry = Does { moves: face("angry").unwrap().to_vec(), ..rests.clone() };
        assert_eq!(of(&angry, "lip_corner_puller_l"), 0.0);
        let blinks = Does { shut: 1.0, ..rests };
        assert!(of(&blinks, "lip_corner_puller_l") > 0.4 && of(&blinks, "eyes_closed_r") == 1.0);
    }
}
