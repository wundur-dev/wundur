//! The `.character.json` file: what the sliders say, so a character can be opened again.
//!
//! ```json
//! { "format": "wundur-character", "version": 1,
//!   "settings": { "age": 25, "weight": 0.5, "waist": -0.2 },
//!   "wear": { "hair": { "id": "bob01", "color": "#3b2a20" }, "lashes": null },
//!   "clips": "walks.glb",
//!   "motion": { "Sitting": { "touch": { "left hand": null }, "move": { "right hand": [0, 0.02, 0] } } } }
//! ```
//!
//! - A setting left out has its usual value; one out of range is brought into it.
//! - `settings.shape`: how far handles on the face were moved by hand ([`crate::handles`]).
//! - `settings.combed`: strokes of a comb or gel over the scalp ([`crate::comb`]).
//! - `wear`: what is worn in each slot; `null` for nothing, left out for the usual.
//! - `clips`: a GLB whose animations it plays, relative to this file (or absolute).
//! - `motion`: by clip, only what differs from how it is fitted to the body by itself
//!   ([`crate::contact`]). Rules, never poses: another shape is worked out again.
//! - What this version doesn't know beside `settings` is kept when the file is saved.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::contact::{ClipRules, Motion};
use crate::comb::{Combed, Stroke};
use crate::tattoo::Tattoo;
use crate::handles::HANDLES;

pub const FORMAT: &str = "wundur-character";
pub const VERSION: u32 = 1;

/// A setting a person drags.
pub struct Slider {
    pub id: &'static str,
    pub label: &'static str,
    /// Sliders of one group are next to each other.
    pub group: &'static str,
    pub min: f32,
    pub max: f32,
    pub usual: f32,
    /// The MakeHuman targets it applies above zero, and below. `?-` stands for both sides.
    /// None: `body::targets` works out what it does.
    pub pos: &'static [&'static str],
    pub neg: &'static [&'static str],
}

impl Slider {
    /// Whether somebody on Google's model has it, or somebody on our own. (Which of the two they are on is
    /// nothing to be dragged.)
    pub fn is_for(&self, googles: bool) -> bool {
        match self.group {
            GOOGLES => googles && self.id != "gnm",
            TEETH => !googles || ["teeth_size", "teeth_upper", "teeth_lower"].contains(&self.id),
            _ => true,
        }
    }
}

const fn scale(group: &'static str, id: &'static str, label: &'static str, min: f32, max: f32, usual: f32) -> Slider {
    Slider { id, label, group, min, max, usual, pos: &[], neg: &[] }
}

const fn moves(group: &'static str, id: &'static str, label: &'static str, pos: &'static [&'static str], neg: &'static [&'static str]) -> Slider {
    Slider { id, label, group, min: -1.0, max: 1.0, usual: 0.0, pos, neg }
}

const COUNT: usize = 419;

/// The group of what only somebody on Google's model has. They have a maker of their own: none of it is in
/// ours, nor in the files it writes.
pub const GOOGLES: &str = "Google's model";

/// The group of how teeth are. Somebody on Google's model has its own: only how large they are and how much of
/// them shows is asked of those.
pub const TEETH: &str = "Teeth";

#[rustfmt::skip]
pub static SLIDERS: [Slider; COUNT] = [
    // Build
    scale("Build", "age", "Age", 18.0, 90.0, 25.0),
    scale("Build", "height", "Height", 0.25, 0.85, 0.5),
    scale("Build", "muscle", "Muscle", 0.0, 1.0, 0.5),
    scale("Build", "weight", "Weight", 0.0, 1.0, 0.5),
    scale("Build", "proportions", "Ideal proportions", 0.0, 1.0, 0.5),
    scale("Build", "bust", "Bust", 0.0, 1.0, 0.5),
    scale("Build", "firmness", "Bust firmness", 0.0, 1.0, 0.5),
    // Body shape
    moves("Body shape", "waist", "Waist", &["torso/measure-waist-circ-incr"], &["torso/measure-waist-circ-decr"]),
    moves("Body shape", "hips", "Hips", &["torso/measure-hips-circ-incr"], &["torso/measure-hips-circ-decr"]),
    moves("Body shape", "shoulders", "Shoulder width", &["torso/measure-shoulder-dist-incr"], &["torso/measure-shoulder-dist-decr"]),
    moves("Body shape", "back", "V-shaped back", &["torso/torso-vshape-incr"], &["torso/torso-vshape-decr"]),
    moves("Body shape", "seat", "Seat", &["buttocks/buttocks-volume-incr"], &["buttocks/buttocks-volume-decr"]),
    moves("Body shape", "thighs", "Thigh muscle", &["legs/?-upperleg-muscle-incr"], &["legs/?-upperleg-muscle-decr"]),
    moves("Body shape", "calves", "Calf muscle", &["legs/?-lowerleg-muscle-incr"], &["legs/?-lowerleg-muscle-decr"]),
    moves("Body shape", "legs", "Leg length", &["legs/measure-upperleg-height-incr", "legs/measure-lowerleg-height-incr"], &["legs/measure-upperleg-height-decr", "legs/measure-lowerleg-height-decr"]),
    moves("Body shape", "arms", "Arm muscle", &["arms/?-upperarm-muscle-incr"], &["arms/?-upperarm-muscle-decr"]),
    moves("Body shape", "forearms", "Forearm muscle", &["arms/?-lowerarm-muscle-incr"], &["arms/?-lowerarm-muscle-decr"]),
    moves("Body shape", "deltoids", "Shoulder muscle", &["arms/?-upperarm-shoulder-muscle-incr"], &["arms/?-upperarm-shoulder-muscle-decr"]),
    moves("Body shape", "neck_length", "Neck length", &["neck/neck-scale-vert-incr"], &["neck/neck-scale-vert-decr"]),
    moves("Body shape", "neck_width", "Neck thickness", &["neck/neck-scale-horiz-incr", "neck/neck-scale-depth-incr"], &["neck/neck-scale-horiz-decr", "neck/neck-scale-depth-decr"]),
    // How they hold themselves, standing and in every animation (`body::stand`).
    scale("Body shape", "neck_angle", "Neck sloped / upright", -1.0, 1.0, 0.0),
    scale("Body shape", "head_forward", "Head back / forward", -1.0, 1.0, 0.0),
    scale("Body shape", "shoulder_roll", "Shoulders rolled / back", -1.0, 1.0, 0.0),
    scale("Body shape", "upper_back", "Upper back round / straight", -1.0, 1.0, 0.0),
    moves("Body shape", "under_chin", "Under the chin", &["neck/neck-double-incr"], &["neck/neck-double-decr"]),
    // Head and face
    moves("Head and face", "head", "Head size", &["head/head-scale-vert-incr", "head/head-scale-horiz-incr", "head/head-scale-depth-incr"], &["head/head-scale-vert-decr", "head/head-scale-horiz-decr", "head/head-scale-depth-decr"]),
    moves("Head and face", "face_age", "Face age", &["head/head-age-incr"], &["head/head-age-decr"]),
    moves("Head and face", "oval", "Square to oval", &["head/head-oval"], &["head/head-square"]),
    moves("Head and face", "round", "Long to round", &["head/head-round"], &["head/head-rectangular"]),
    moves("Head and face", "eye_size", "Eye size", &["eyes/?-eye-scale-incr"], &["eyes/?-eye-scale-decr"]),
    moves("Head and face", "eye_open", "Eye openness", &["eyes/?-eye-height2-incr", "eyes/?-eye-height3-incr"], &["eyes/?-eye-height1-decr", "eyes/?-eye-height2-decr", "eyes/?-eye-height2-decr", "eyes/?-eye-height3-decr"]),
    // (Two ids say the other corner, and stay as files have them: `eye_tilt` moves the inner one, `eye_inner` the outer one.)
    moves("Head and face", "eye_tilt", "Inner eye corner", &["eyes/?-eye-corner2-up"], &["eyes/?-eye-corner2-down"]),
    moves("Head and face", "brow_angle", "Brow angle", &["eyebrows/eyebrows-angle-up"], &["eyebrows/eyebrows-angle-down"]),
    moves("Head and face", "brow_height", "Brow height", &["eyebrows/eyebrows-trans-up"], &["eyebrows/eyebrows-trans-down"]),
    moves("Head and face", "nose_width", "Nose width", &["nose/nose-scale-horiz-incr"], &["nose/nose-scale-horiz-decr"]),
    moves("Head and face", "nose_length", "Nose length", &["nose/nose-scale-vert-incr"], &["nose/nose-scale-vert-decr"]),
    moves("Head and face", "nose_tip", "Nose tip", &["nose/nose-point-up"], &["nose/nose-point-down"]),
    moves("Head and face", "upper_lip", "Upper lip", &["mouth/mouth-upperlip-volume-incr"], &["mouth/mouth-upperlip-volume-decr"]),
    moves("Head and face", "lower_lip", "Lower lip", &["mouth/mouth-lowerlip-volume-incr"], &["mouth/mouth-lowerlip-volume-decr"]),
    moves("Head and face", "mouth_width", "Mouth width", &["mouth/mouth-scale-horiz-incr"], &["mouth/mouth-scale-horiz-decr"]),
    moves("Head and face", "mouth_corners", "Mouth corners", &["mouth/mouth-angles-up"], &["mouth/mouth-angles-down"]),
    moves("Head and face", "chin_width", "Chin width", &["chin/chin-width-incr"], &["chin/chin-width-decr"]),
    moves("Head and face", "jaw", "Jaw bone", &["chin/chin-bones-incr"], &["chin/chin-bones-decr"]),
    moves("Head and face", "chin_forward", "Chin forward", &["chin/chin-prominent-incr"], &["chin/chin-prominent-decr"]),
    moves("Head and face", "cheeks", "Cheek fullness", &["cheek/?-cheek-volume-incr"], &["cheek/?-cheek-volume-decr"]),
    moves("Head and face", "cheekbones", "Cheekbones", &["cheek/?-cheek-bones-incr"], &["cheek/?-cheek-bones-decr"]),
    // Where the features sit in it, and how wide it is round them: head size apart.
    moves("Face proportions", "eye_spacing", "Eye spacing", &["eyes/?-eye-trans-out"], &["eyes/?-eye-trans-in"]),
    moves("Face proportions", "eye_height", "Eye height", &["eyes/?-eye-trans-up"], &["eyes/?-eye-trans-down"]),
    moves("Face proportions", "eye_width", "Eye width", &["eyes/?-eye-push1-out", "eyes/?-eye-push2-out"], &["eyes/?-eye-push1-in", "eyes/?-eye-push2-in"]),
    moves("Face proportions", "temple_width", "Temple width", &["face/face-temple-incr"], &["face/face-temple-decr"]),
    moves("Face proportions", "cheek_width", "Cheek width", &["face/face-cheek-incr"], &["face/face-cheek-decr"]),
    moves("Face proportions", "jaw_taper", "Jaw tapered", &["face/face-taper-incr"], &["face/face-taper-decr"]),
    moves("Face proportions", "nose_height", "Nose height", &["nose/nose-trans-up"], &["nose/nose-trans-down"]),
    moves("Face proportions", "nose_mouth", "Nose to mouth", &["face/face-philtrum-incr"], &["face/face-philtrum-decr"]),
    moves("Face proportions", "mouth_height", "Mouth height", &["mouth/mouth-trans-up"], &["mouth/mouth-trans-down"]),
    moves("Face proportions", "chin_length", "Chin length", &["chin/chin-height-incr"], &["chin/chin-height-decr"]),
    moves("Face proportions", "ear_size", "Ear size", &["ears/?-ear-scale-incr"], &["ears/?-ear-scale-decr"]),
    moves("Face proportions", "ear_height", "Ear height", &["ears/?-ear-trans-up"], &["ears/?-ear-trans-down"]),
    // More of the face's own shape, part by part.
    moves("Face proportions", "head_width", "Head width", &["head/head-scale-horiz-incr"], &["head/head-scale-horiz-decr"]),
    moves("Face proportions", "head_height", "Head height", &["head/head-scale-vert-incr"], &["head/head-scale-vert-decr"]),
    moves("Face proportions", "skull_width", "Skull width", &["face/face-skull-incr"], &["face/face-skull-decr"]),
    moves("Face proportions", "forehead_height", "Forehead height", &["forehead/forehead-scale-vert-incr"], &["forehead/forehead-scale-vert-decr"]),
    moves("Face proportions", "forehead_forward", "Forehead forward", &["forehead/forehead-trans-forward"], &["forehead/forehead-trans-backward"]),
    moves("Face proportions", "jaw_width", "Jaw corner width", &["face/face-jaw-incr"], &["face/face-jaw-decr"]),
    moves("Face proportions", "jaw_drop", "Jaw corners low", &["chin/chin-jaw-drop-incr"], &["chin/chin-jaw-drop-decr"]),
    moves("Face proportions", "chin_point", "Chin pointed", &["face/face-point-incr"], &["face/face-point-decr"]),
    moves("Face proportions", "chin_cleft", "Chin cleft", &["chin/chin-cleft-incr"], &["chin/chin-cleft-decr"]),
    moves("Face proportions", "cheek_hollow", "Cheeks filled", &["cheek/?-cheek-inner-incr"], &["cheek/?-cheek-inner-decr"]),
    moves("Face proportions", "cheek_height", "Cheek height", &["cheek/?-cheek-trans-up"], &["cheek/?-cheek-trans-down"]),
    moves("Face proportions", "eye_inner", "Outer eye corner", &["eyes/?-eye-corner1-up"], &["eyes/?-eye-corner1-down"]),
    moves("Face proportions", "eye_fold", "Eyelid fold", &["eyes/?-eye-eyefold-up"], &["eyes/?-eye-eyefold-down"]),
    moves("Face proportions", "nose_bridge", "Nose bridge high", &["nose/nose-greek-incr"], &["nose/nose-greek-decr"]),
    moves("Face proportions", "nose_bridge_width", "Nose bridge width", &["nose/nose-width1-incr"], &["nose/nose-width1-decr"]),
    moves("Face proportions", "nose_tip_width", "Nose tip width", &["nose/nose-point-width-incr"], &["nose/nose-point-width-decr"]),
    moves("Face proportions", "nostrils", "Nostril flare", &["nose/nose-flaring-incr"], &["nose/nose-flaring-decr"]),
    moves("Face proportions", "nose_forward", "Nose forward", &["nose/nose-scale-depth-incr"], &["nose/nose-scale-depth-decr"]),
    moves("Face proportions", "upper_lip_height", "Upper lip height", &["mouth/mouth-upperlip-height-incr"], &["mouth/mouth-upperlip-height-decr"]),
    moves("Face proportions", "lower_lip_height", "Lower lip height", &["mouth/mouth-lowerlip-height-incr"], &["mouth/mouth-lowerlip-height-decr"]),
    moves("Face proportions", "cupids_bow", "Cupid's bow", &["mouth/mouth-cupidsbow-incr"], &["mouth/mouth-cupidsbow-decr"]),
    moves("Face proportions", "mouth_forward", "Mouth forward", &["mouth/mouth-trans-forward"], &["mouth/mouth-trans-backward"]),
    moves("Face proportions", "ear_out", "Ears flat / out", &["ears/?-ear-wing-incr"], &["ears/?-ear-wing-decr"]),
    scale("Face proportions", "iris", "Iris size", -1.0, 1.0, 0.0),
    scale("Face proportions", "lid_heavy", "Upper lids lighter / heavier", -1.0, 1.0, 0.0),
    // Where brows and hair sit, whichever are worn (`brows`, `hairdo`).
    scale("Brows", "brow_lift", "Brows down / up", -1.0, 1.0, 0.0),
    scale("Brows", "brow_apart", "Brows apart", -1.0, 1.0, 0.0),
    scale("Brows", "brow_thick", "Brow thickness", -1.0, 1.0, 0.0),
    scale("Brows", "brow_long", "Brow length", -1.0, 1.0, 0.0),
    scale("Brows", "brow_inner", "Inner ends raised", -1.0, 1.0, 0.0),
    scale("Brows", "brow_outer", "Outer ends down", -1.0, 1.0, 0.0),
    scale("Brows", "brow_arch", "Brows arched", -1.0, 1.0, 0.0),
    scale("Brows", "brow_soft", "Inner ends soft", 0.0, 1.0, 0.0),
    scale("Hair position", "hair_up", "Hair down / up", -1.0, 1.0, 0.0),
    scale("Hair position", "hair_forward", "Hair forward", -1.0, 1.0, 0.0),
    scale("Hair position", "hair_turn", "Hair turned", -1.0, 1.0, 0.0),
    scale("Hair position", "hair_lean", "Hair tilted", -1.0, 1.0, 0.0),
    scale("Hair position", "hair_size", "Hair size", -1.0, 1.0, 0.0),
    scale("Hair position", "hair_left", "Fuller on their left", -1.0, 1.0, 0.0),
    scale("Hair position", "hair_right", "Fuller on their right", -1.0, 1.0, 0.0),
    scale("Hair position", "hair_crown", "Crown height", -1.0, 1.0, 0.0),
    // Any hair, as a barber would (`barber`).
    scale("Hair cut and colour", "hair_mirror", "Other way round (from half on)", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "hair_length", "Shorter", -1.0, 0.0, 0.0),
    scale("Hair cut and colour", "hair_front", "Front close to the face / out", -1.0, 1.0, 0.0),
    scale("Hair cut and colour", "hair_strands", "Finer strands", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "hair_grey", "Grey", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "grey_temples", "Grey at the temples", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "grey_narrow", "Grey sides / temples only", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "grey_salt", "Grey even / by strand", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "grey_streak", "Grey streak", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "grey_streak_side", "Streak on their right / left", -1.0, 1.0, 0.4),
    scale("Hair cut and colour", "grey_streak_width", "Streak width", 0.0, 1.0, 0.3),
    // Hair Wundur makes (`hairdo`).
    scale("Undercut", "hairline", "Hairline height", -1.0, 1.0, 0.0),
    scale("Undercut", "sweep", "Front lock across", 0.0, 1.0, 0.0),
    scale("Undercut", "lock_tip", "Lock tip down", -1.0, 1.0, 0.0),
    scale("Undercut", "lock_separation", "Locks apart", 0.0, 1.0, 0.0),
    scale("Undercut", "front_variety", "Front varied (locks apart)", 0.0, 1.0, 0.0),
    scale("Undercut", "full_sides", "Sides and back full (locks apart)", 0.0, 1.0, 0.0),
    scale("Undercut", "end_flick", "Ends in / out", -1.0, 1.0, 0.0),
    scale("Undercut", "strands", "Strands light / dark", 0.0, 1.0, 0.0),
    scale("Undercut", "stubble_reach", "Stubble forward", -1.0, 1.0, 0.0),
    scale("Undercut", "stubble_fade", "Stubble edge soft", 0.0, 1.0, 0.0),
    scale("Undercut", "stubble", "Stubble darkness", 0.0, 1.0, 0.6),
    scale("Undercut", "stubble_dots", "Stubble dotted", 0.0, 1.0, 0.0),
    // On the skin under any hair that is painted there, not only an undercut's.
    scale("Undercut", "scalp_dark", "Scalp in the hair's colour / its shadow", 0.0, 1.0, 0.0),
    // Heritage and skin
    scale("Heritage and skin", "african", "African", 0.0, 1.0, 0.5),
    scale("Heritage and skin", "asian", "Asian", 0.0, 1.0, 0.5),
    scale("Heritage and skin", "caucasian", "Caucasian", 0.0, 1.0, 0.5),
    scale("Heritage and skin", "tone", "Skin tone", 0.55, 1.35, 1.0),
    scale("Heritage and skin", "skin_warmth", "Skin pink / golden", -1.0, 1.0, 0.0),
    // Skin details
    scale("Skin details", "wrinkles", "Wrinkles", -1.0, 1.0, 0.0),
    scale("Skin details", "freckles", "Freckles", 0.0, 1.0, 0.0),
    scale("Skin details", "freckle_shade", "Freckle darkness", 0.0, 1.0, 0.5),
    scale("Skin details", "moles", "Moles", 0.0, 1.0, 0.0),
    scale("Skin details", "blush", "Blush", 0.0, 1.0, 0.0),
    scale("Skin details", "tired", "Tired eyes", 0.0, 1.0, 0.0),
    // Skin painted by hand (`painting`): each part of it as strong as its slider.
    scale("Painted face", "paint_all", "All of the painting", 0.0, 1.0, 1.0),
    scale("Painted face", "paint_lids", "Upper lids darker", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_crease", "Lid crease line", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_lash", "Lash line", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_under_eye", "Under the eyes", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_nose_light", "Light on the nose", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_nose_shade", "Shade beside the nose", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_nostrils", "Nostrils and wings", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_lips", "Lip colour", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_upper_lip", "Upper lip darker", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_lip_light", "Light on the lips", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_lip_line", "Line between the lips", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_lip_shadow", "Shadow under the lip", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_rosy", "Rosy cheeks, nose and ears", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_golden", "Golden forehead and chin", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_brow_shade", "Shade under the brows", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_hair_shade", "Shade under the hair", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_cheek_shade", "Shade below the cheekbones", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_jaw_shade", "Shade under the jaw", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_brush", "Brush variation", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_body", "Hands, neck and chest", 0.0, 1.0, 0.0),
    // Style
    scale("Style", "painted", "Painted skin", 0.0, 1.0, 0.0),
    scale("Style", "painted_clothes", "Painted clothes and hair", 0.0, 1.0, 0.0),
    scale("Style", "ink", "Ink", 0.0, 1.0, 0.0),
    scale("Style", "outline", "Outline", 0.0, 1.0, 0.0),
    scale("Style", "bold", "Bold features", 0.0, 1.0, 0.0),
    // Added later, kept last: what is laid out by the order of these stays as it was.
    scale("Body shape", "abs", "Ab definition", 0.0, 1.0, 0.0),
    scale("Style", "soft_face", "Light on the face soft", 0.0, 1.0, 0.0),
    scale("Build", "neckline_shape", "Shape in a low neckline", 0.0, 1.0, 0.0),
    // From a woman's body, face and skin to a man's, and all between.
    scale("Build", "masculine", "Feminine / masculine", 0.0, 1.0, 0.0),
    moves("Chest, back and belly", "chest_muscle", "Chest muscle", &["torso/torso-muscle-pectoral-incr"], &["torso/torso-muscle-pectoral-decr"]),
    moves("Chest, back and belly", "lats", "Back muscle", &["torso/torso-muscle-dorsi-incr"], &["torso/torso-muscle-dorsi-decr"]),
    moves("Chest, back and belly", "belly", "Belly flat / round", &["stomach/stomach-tone-decr"], &["stomach/stomach-tone-incr"]),
    moves("Chest, back and belly", "chest_depth", "Chest depth", &["torso/torso-scale-depth-incr"], &["torso/torso-scale-depth-decr"]),
    moves("Hands and feet", "hand_size", "Hand size", &["hands/?-hand-scale-incr"], &["hands/?-hand-scale-decr"]),
    moves("Hands and feet", "foot_size", "Foot size", &["feet/?-foot-scale-incr"], &["feet/?-foot-scale-decr"]),
    // (A man has half of it: `body::asked`.)
    moves("Throat", "adams_apple", "Adam's apple", &["face/face-apple-incr"], &[]),
    moves("Face proportions", "brow_ridge", "Brow ridge", &["eyebrows/eyebrows-trans-forward"], &["eyebrows/eyebrows-trans-backward"]),
    moves("Face proportions", "nose_hump", "Nose hump", &["nose/nose-hump-incr"], &["nose/nose-hump-decr"]),
    // A beard painted on the skin, from a shadow to short hair (`beard`).
    scale("Facial hair", "beard", "Shadow / stubble / short beard", 0.0, 1.0, 0.0),
    // Only where its hairs are single strands (`cut_real`).
    scale("Facial hair", "beard_length", "Short / long beard", 0.0, 1.0, 0.0),
    scale("Facial hair", "beard_moustache", "Moustache", 0.0, 1.0, 1.0),
    scale("Facial hair", "beard_chin", "Chin", 0.0, 1.0, 1.0),
    scale("Facial hair", "beard_sides", "Jaw and sideburns", 0.0, 1.0, 1.0),
    scale("Facial hair", "beard_neck", "Down the neck", 0.0, 1.0, 0.15),
    scale("Facial hair", "beard_line", "Cheek line low / high", -1.0, 1.0, 0.0),
    scale("Facial hair", "beard_edge", "Edge grown / trimmed", 0.0, 1.0, 0.3),
    scale("Facial hair", "beard_shade", "Darker / lighter than the hair", -1.0, 1.0, 0.0),
    scale("Facial hair", "beard_dots", "Dotted, as drawn", 0.0, 1.0, 0.0),
    scale("Body hair", "chest_hair", "Chest hair", 0.0, 1.0, 0.0),
    scale("Body hair", "limb_hair", "Arm and leg hair", 0.0, 1.0, 0.0),
    // Hair that is grown (`grown`): a crop, a side part, a bob, and all between.
    scale("Hair shape", "cut_length", "Length short / long", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_volume", "Volume flat / full", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_part", "Parting to their right / left", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_fringe", "Fringe down to the brows", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_lift", "Front lifted", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_fade", "Sides and back faded", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_wave", "Straight (long hair) / wavy", -1.0, 1.0, 0.0),
    // What kind of hair it is: how it falls, whatever the cut (`groom`).
    scale("Hair shape", "cut_curl", "Straight / tight curls", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_coarse", "Fine / coarse", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_frizz", "Smooth / frizzy", 0.0, 1.0, 0.0),
    // Of short hair; `cut_length` and `cut_volume` make it smaller or larger.
    scale("Hair shape", "cut_round", "Short hair lies as it is cut / stands out in one round shape", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_ends", "Ends turned in / out", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_uneven", "Ends uneven", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_tufts", "Smooth / pointed tufts", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_sides", "Sides shorter / longer", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_locks", "Locks fewer / more", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_strands", "Strands plain / light and dark", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_real", "Drawn shapes / single strands", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_before", "Behind / over the shoulders", 0.0, 1.0, 0.0),
    // Only where its hairs are single strands: cut to stubble up to the crown on one side, and all
    // that is left goes over to the other.
    scale("Hair shape", "cut_shave", "Their right / left side shaved", -1.0, 1.0, 0.0),
    scale("Hair shape", "cut_bind", "Loose strands / gathered locks", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_twist", "Locks smooth / twisted, as dreads", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_sweep", "Beside / over the face", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_across", "Fringe off / across the forehead", 0.0, 1.0, 0.0),
    // Of what hangs; `cut_fringe` makes it longer or shorter.
    scale("Hair shape", "cut_bangs", "No fringe / a full one, cut over the brows", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_gel", "Dry / slick with gel", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_spikes", "Spiky all over", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_spike_size", "Spikes many and small / few and big", -1.0, 1.0, 0.0),
    // How many triangles it takes: about 3,000, 10,000 at a half and 30,000.
    scale("Hair shape", "cut_detail", "Light / close-up", 0.0, 1.0, 0.0),
    // With ink or paint: made as finely as that, and lit in a few painted tones; and one line of ink
    // round all of it.
    scale("Hair shape", "cut_toned", "Drawn plainly / in many strips, in painted tones", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_line", "No ink / one line around the hair", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_strays", "Neat / loose single hairs", 0.0, 1.0, 0.0),
    scale("Hair shape", "cut_tones", "One color / many tones", 0.0, 1.0, 0.5),
    // How the painting is done, and what is drawn on it.
    scale("Painted face", "paint_crisp", "Painted shadows soft / crisp", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_patches", "Patches of skin colour", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_marks", "Small drawn marks", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_lines", "Drawn ink lines", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_hatch", "Hatching in the shade", 0.0, 1.0, 0.0),
    scale("Painted face", "paint_pattern", "Which patches and marks", 0.0, 1.0, 0.0),
    scale("Skin details", "pores", "Pores", 0.0, 1.0, 0.0),
    scale("Skin details", "skin_natural", "Natural skin: pores, blotches, blood", 0.0, 1.0, 0.0),
    scale("Build", "neckline_height", "Neckline shape lower / higher", -1.0, 1.0, 0.0),
    // What is drawn on the eyes (`eyes`), and the brows as strokes.
    scale("Eyes", "eye_ring", "Dark ring round the iris", 0.0, 1.0, 0.0),
    scale("Eyes", "iris_light", "Light low in the iris", 0.0, 1.0, 0.0),
    scale("Eyes", "lid_shadow", "Shadow of the upper lid", 0.0, 1.0, 0.0),
    scale("Eyes", "eye_light", "Catchlight", 0.0, 1.0, 0.0),
    scale("Eyes", "eye_light_size", "Catchlight small / large", -1.0, 1.0, 0.0),
    scale("Eyes", "eye_light_side", "Catchlight to their right / left", -1.0, 1.0, 0.7),
    scale("Brows", "brow_hairs", "Drawn as hair strokes", 0.0, 1.0, 0.0),
    scale("Brows", "brow_taper", "Ends thinner", 0.0, 1.0, 0.0),
    // Ink inside the hair, along its strands, and on clothes where they crease.
    scale("Hair cut and colour", "hair_ink", "Ink strokes", 0.0, 1.0, 0.0),
    scale("Hair cut and colour", "hair_ink_width", "Ink strokes fine / bold", -1.0, 1.0, 0.0),
    scale("Style", "crease_ink", "Ink creases on collars and fronts", 0.0, 1.0, 0.0),
    // How its bones swing (`swing`).
    scale("Hair shape", "cut_swing", "Long hair swings stiff / loose", -1.0, 1.0, 0.0),
    // For hair to the jaw: its locks trail, bounce and slide over the collar.
    scale("Hair shape", "hair_swing", "Short hair hangs still / swings freely", 0.0, 1.0, 0.0),
    // Shapes no person has (`toon`).
    scale("Stylized", "stylized", "Stylized", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_head", "Head small / large", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_eyes", "Eyes small / large", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_nose", "Nose large / small", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_jaw", "Jaw broad / tapered", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_neck", "Neck thick / slim", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_hands", "Hands and feet small / large", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_figure", "Figure plain / pronounced", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_legs", "Legs short / long", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_smooth", "Fewer, smoother planes", 0.0, 1.0, 0.0),
    // Undressed, a mannequin instead of underwear ([`Settings::is_mannequin`]).
    scale("Build", "mannequin", "Mannequin when undressed (from half on)", 0.0, 1.0, 0.0),
    // Ears no person has (`ears`).
    scale("Ear shape", "ear_large", "Ears tiny / huge", -1.0, 1.0, 0.0),
    scale("Ear shape", "ear_broad", "Upper half narrow / broad", -1.0, 1.0, 0.0),
    scale("Ear shape", "ear_point", "Pointed", 0.0, 1.0, 0.0),
    scale("Ear shape", "ear_long", "Upper half short / long", -1.0, 1.0, 0.0),
    scale("Ear shape", "ear_back", "Swept forward / back", -1.0, 1.0, 0.0),
    scale("Ear shape", "ear_side", "Out to the sides, then hanging", 0.0, 1.0, 0.0),
    scale("Ear shape", "ear_lobe", "Lobes none / long", -1.0, 1.0, 0.0),
    // Skin of any colour (`tint`).
    scale("Skin colour", "skin_color", "Another colour, how much", 0.0, 1.0, 0.0),
    scale("Skin colour", "skin_hue", "Which: red 0, green 120, blue 240", 0.0, 360.0, 120.0),
    scale("Skin colour", "skin_vivid", "That colour greyish / vivid", 0.0, 1.0, 0.35),
    scale("Skin colour", "skin_light", "Skin near black / near white", -1.0, 1.0, 0.0),
    scale("Skin colour", "drained", "Drained of blood", 0.0, 1.0, 0.0),
    scale("Eyes", "eye_cloudy", "Cloudy iris and pupil", 0.0, 1.0, 0.0),
    scale("Eyes", "eye_yellow", "Yellowed whites", 0.0, 1.0, 0.0),
    scale("Eyes", "eye_bloodshot", "Bloodshot whites", 0.0, 1.0, 0.0),
    // What no person grows (`growths`).
    scale("Horns", "horn_long", "Two horns, how long", 0.0, 1.0, 0.0),
    scale("Horns", "horn_middle", "One horn in the middle, how long", 0.0, 1.0, 0.0),
    scale("Horns", "horn_thick", "Horns thin / thick", -1.0, 1.0, 0.0),
    scale("Horns", "horn_curl", "Curled forward / back round", -1.0, 1.0, 0.15),
    scale("Horns", "horn_side", "Together / out to the sides", -1.0, 1.0, 0.0),
    scale("Horns", "horn_rise", "Bent down / up", -1.0, 1.0, 0.0),
    scale("Horns", "horn_place", "On the forehead / further back", -1.0, 1.0, 0.0),
    scale("Horns", "horn_apart", "Close / far apart", -1.0, 1.0, 0.0),
    scale("Horns", "horn_ridges", "Ridges", 0.0, 1.0, 0.5),
    scale("Horns", "horn_blunt", "Blunt ends", 0.0, 1.0, 0.0),
    scale("Horns", "horn_light", "Horns black / bone", 0.0, 1.0, 0.3),
    scale("Horns", "horn_hue", "Horns' hue", 0.0, 360.0, 32.0),
    scale("Horns", "horn_vivid", "Horns' colour greyish / vivid", 0.0, 1.0, 0.3),
    scale("Horns", "horn_tip", "Tips pale / dark", -1.0, 1.0, 0.5),
    scale("Tusks and fangs", "tusk_long", "Tusks from below, how long", 0.0, 1.0, 0.0),
    scale("Tusks and fangs", "fang_long", "Fangs from above, how long", 0.0, 1.0, 0.0),
    scale("Tusks and fangs", "tusk_thick", "Thin / thick", -1.0, 1.0, 0.0),
    scale("Tusks and fangs", "tusk_curve", "Curved out / in", -1.0, 1.0, 0.0),
    scale("Tusks and fangs", "tusk_side", "Leaning in / out", -1.0, 1.0, 0.0),
    scale("Tusks and fangs", "tusk_apart", "Close / far apart", -1.0, 1.0, 0.0),
    scale("Tusks and fangs", "tusk_stain", "Old and yellow", 0.0, 1.0, 0.2),
    scale("Tail", "tail_long", "Tail, how long", 0.0, 1.0, 0.0),
    scale("Tail", "tail_thick", "Tail thin / thick", -1.0, 1.0, 0.0),
    scale("Tail", "tail_taper", "As wide all along / to a point", 0.0, 1.0, 0.8),
    scale("Tail", "tail_lift", "Hanging / held up", -1.0, 1.0, 0.0),
    scale("Tail", "tail_curl", "End turned down / rolled up", -1.0, 1.0, 0.0),
    scale("Tail", "tail_side", "Swept to their right / left", -1.0, 1.0, 0.0),
    scale("Tail", "tail_fur", "Fur", 0.0, 1.0, 0.0),
    scale("Tail", "tail_tuft", "Tuft at the end", 0.0, 1.0, 0.0),
    scale("Tail", "tail_spade", "Arrow at the end", 0.0, 1.0, 0.0),
    scale("Tail", "tail_spikes", "Spikes along it", 0.0, 1.0, 0.0),
    scale("Tail", "tail_stripes", "Rings of darker colour", 0.0, 1.0, 0.0),
    scale("Tail", "tail_color", "The skin's colour / its own", 0.0, 1.0, 0.0),
    scale("Tail", "tail_hue", "Its own hue", 0.0, 360.0, 28.0),
    scale("Tail", "tail_vivid", "Its own colour greyish / vivid", 0.0, 1.0, 0.4),
    scale("Tail", "tail_light", "Its own colour dark / light", 0.0, 1.0, 0.35),
    scale("Tail", "tail_swing", "Stiff / swinging", -1.0, 1.0, 0.0),
    // What a cartoon leaves out, and what it has more of (`toon`, `skin`, `grown`).
    scale("Stylized", "toon_face", "Face below the eyes long / short", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_corner", "Face round / with corners", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_plain", "Nose without wings and nostrils, plain lips", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_mouth", "Mouth wide / small", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_round", "Eyes narrowed / tall and round", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_iris", "Irises small in the white / larger still", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_lashes", "Thick line on the upper lids, plain on a man, no lower lashes", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_brows", "Brows thick, and lifted off the eyes", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_hair", "Hair in fewer, bigger shapes", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_shoulders", "Shoulders narrow / broad", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_build", "Lanky / chunky", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_taper", "Limbs as wide all along / tapered", -1.0, 1.0, 0.0),
    scale("Stylized", "toon_flat", "Skin in one flat colour", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_cloth", "Clothes without grain and small folds", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_stubble", "Stubble as one flat patch", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_light", "Lit evenly, in flat colour", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_posture", "Posture, whatever it is, exaggerated", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_proportions", "Head, hands and feet larger still, legs shorter", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_likeness", "What sets this one apart, exaggerated", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_lines", "Age in a few bold lines", 0.0, 1.0, 0.0),
    scale("Stylized", "toon_lid", "Plain line on the upper lids", 0.0, 1.0, 0.0),
    // What nobody has quite alike on both sides.
    scale("Face proportions", "lid_uneven", "Upper lid lower on their right / left", -1.0, 1.0, 0.0),
    scale("Face proportions", "mouth_crooked", "Mouth lower on their right / left", -1.0, 1.0, 0.0),
    scale("Tusks and fangs", "tusk_lip", "Lips pushed out round their roots", 0.0, 1.0, 0.6),
    scale("Tusks and fangs", "tusk_worn", "Sharp / worn tips", -1.0, 1.0, 0.0),
    scale("Tusks and fangs", "tusk_uneven", "One unlike the other", 0.0, 1.0, 0.35),
    // Light in the eyes as in real ones: `wet`.
    scale("Eyes", "eye_wet", "Wet: a clear layer over a deep iris", 0.0, 1.0, 0.0),
    // Of the skeleton, not the shape (`joints`): on in what is made new.
    scale("Build", "natural_joints", "Joints bend as before / as flesh does", 0.0, 1.0, 0.0),
    // What muscle and weight add up to (`body::natural`): on in what is made new.
    scale("Build", "natural_build", "Muscle and weight show little / as on real people", 0.0, 1.0, 0.0),
    scale("Body shape", "shoulder_slope", "Shoulders held high / sloping", -1.0, 1.0, 0.0),
    scale("Body shape", "definition", "Muscles smooth / defined", 0.0, 1.0, 0.0),
    // What is under the skin there (`neck`): new characters have some. Years add to it.
    scale("Body shape", "collarbones", "Collarbones hidden / standing out", -1.0, 1.0, 0.0),
    scale("Body shape", "neck_cords", "Neck smooth / its muscles standing out", -1.0, 1.0, 0.0),
    scale("Body shape", "neck_hollows", "Hollows at the throat filled / deep", -1.0, 1.0, 0.0),
    scale("Skin details", "skin_even", "Legs, knees and feet red or pale / as the rest", 0.0, 1.0, 0.0),
    // The teeth, seen as a mouth opens (`mouth`).
    scale("Teeth", "teeth_size", "Small / large teeth", -1.0, 1.0, 0.0),
    scale("Teeth", "teeth_upper", "Upper teeth show less / more", -1.0, 1.0, 0.0),
    scale("Teeth", "teeth_lower", "Lower teeth show less / more", -1.0, 1.0, 0.0),
    scale("Teeth", "teeth_plain", "Teeth one by one / as one clean band", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_yellow", "Teeth white / yellow", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_gap", "Front teeth together / a gap between", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_apart", "Teeth close / spaced out", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_crooked", "Teeth straight / crooked", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_eye", "Eye teeth blunt / long and sharp", -1.0, 1.0, 0.0),
    scale("Teeth", "teeth_worn", "Teeth whole / worn down", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_missing", "Teeth all there / many missing", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_bite", "Underbite / overbite", -1.0, 1.0, 0.0),
    scale("Teeth", "teeth_gold", "Teeth of gold: none / all", 0.0, 1.0, 0.0),
    scale("Teeth", "teeth_which", "Which are crooked, missing, gold", 0.0, 100.0, 0.0),
    scale("Teeth", "gums_dark", "Gums pink / brown", 0.0, 1.0, 0.0),
    scale("Skin details", "skin_deep", "Light stays on the skin / goes into it", 0.0, 1.0, 0.0),
    // What years do to a face (`aged`): on in what is made new. The rest add to it or take away.
    scale("Ageing", "natural_age", "Age is one old picture / as it happens", 0.0, 1.0, 0.0),
    scale("Ageing", "jowls", "Jaw firm / jowls", -1.0, 1.0, 0.0),
    scale("Ageing", "eye_bags", "Under the eyes flat / bags", -1.0, 1.0, 0.0),
    scale("Ageing", "cheek_folds", "Cheeks firm / folded by the nose", -1.0, 1.0, 0.0),
    scale("Ageing", "loose_neck", "Neck firm / loose", -1.0, 1.0, 0.0),
    scale("Ageing", "gaunt", "Face full / gaunt", -1.0, 1.0, 0.0),
    scale("Ageing", "age_spots", "Skin clear / age spots", -1.0, 1.0, 0.0),
    scale("Ageing", "worn_skin", "Skin fresh / thin and worn", -1.0, 1.0, 0.0),
    scale("Ageing", "line_pattern", "Which wrinkles", 0.0, 100.0, 0.0),
    // Every wrinkle is a line of its own (`creases`).
    scale("Forehead lines", "forehead_lines_depth", "Forehead depth", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_width", "Forehead width", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_length", "Forehead length", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_many", "Forehead number", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_apart", "Forehead spacing", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_wavy", "Forehead waviness", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_broken", "Forehead gaps", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_height", "Forehead height", -1.0, 1.0, 0.0),
    scale("Forehead lines", "forehead_lines_arch", "Forehead arch", -1.0, 1.0, 0.0),
    scale("Frown lines", "frown_lines_depth", "Frown depth", -1.0, 1.0, 0.0),
    scale("Frown lines", "frown_lines_width", "Frown width", -1.0, 1.0, 0.0),
    scale("Frown lines", "frown_lines_length", "Frown length", -1.0, 1.0, 0.0),
    scale("Frown lines", "frown_lines_many", "Frown number", -1.0, 1.0, 0.0),
    scale("Frown lines", "frown_lines_apart", "Frown spacing", -1.0, 1.0, 0.0),
    scale("Crow's feet", "crow_lines_depth", "Crow's feet depth", -1.0, 1.0, 0.0),
    scale("Crow's feet", "crow_lines_width", "Crow's feet width", -1.0, 1.0, 0.0),
    scale("Crow's feet", "crow_lines_length", "Crow's feet length", -1.0, 1.0, 0.0),
    scale("Crow's feet", "crow_lines_many", "Crow's feet number", -1.0, 1.0, 0.0),
    scale("Crow's feet", "crow_lines_apart", "Crow's feet spacing", -1.0, 1.0, 0.0),
    scale("Crow's feet", "crow_lines_wavy", "Crow's feet waviness", -1.0, 1.0, 0.0),
    scale("Crow's feet", "crow_lines_broken", "Crow's feet gaps", -1.0, 1.0, 0.0),
    scale("Lines under the eyes", "under_eye_lines_depth", "Under-eye depth", -1.0, 1.0, 0.0),
    scale("Lines under the eyes", "under_eye_lines_width", "Under-eye width", -1.0, 1.0, 0.0),
    scale("Lines under the eyes", "under_eye_lines_length", "Under-eye length", -1.0, 1.0, 0.0),
    scale("Lines under the eyes", "under_eye_lines_many", "Under-eye number", -1.0, 1.0, 0.0),
    scale("Lines under the eyes", "under_eye_lines_apart", "Under-eye spacing", -1.0, 1.0, 0.0),
    scale("Lines under the eyes", "under_eye_lines_wavy", "Under-eye waviness", -1.0, 1.0, 0.0),
    scale("Lines under the eyes", "under_eye_lines_broken", "Under-eye gaps", -1.0, 1.0, 0.0),
    scale("Nose to mouth lines", "fold_lines_depth", "Fold depth", -1.0, 1.0, 0.0),
    scale("Nose to mouth lines", "fold_lines_width", "Fold width", -1.0, 1.0, 0.0),
    scale("Nose to mouth lines", "fold_lines_length", "Fold length", -1.0, 1.0, 0.0),
    scale("Mouth corner lines", "mouth_lines_depth", "Mouth corner depth", -1.0, 1.0, 0.0),
    scale("Mouth corner lines", "mouth_lines_width", "Mouth corner width", -1.0, 1.0, 0.0),
    scale("Mouth corner lines", "mouth_lines_length", "Mouth corner length", -1.0, 1.0, 0.0),
    scale("Lip lines", "lip_lines_depth", "Lip line depth", -1.0, 1.0, 0.0),
    scale("Lip lines", "lip_lines_width", "Lip line width", -1.0, 1.0, 0.0),
    scale("Lip lines", "lip_lines_length", "Lip line length", -1.0, 1.0, 0.0),
    scale("Lip lines", "lip_lines_many", "Lip line number", -1.0, 1.0, 0.0),
    scale("Lip lines", "lip_lines_apart", "Lip line spacing", -1.0, 1.0, 0.0),
    scale("Lip lines", "lip_lines_wavy", "Lip line waviness", -1.0, 1.0, 0.0),
    scale("Lip lines", "lip_lines_broken", "Lip line gaps", -1.0, 1.0, 0.0),
    scale("Neck lines", "neck_lines_depth", "Neck line depth", -1.0, 1.0, 0.0),
    scale("Neck lines", "neck_lines_width", "Neck line width", -1.0, 1.0, 0.0),
    scale("Neck lines", "neck_lines_length", "Neck line length", -1.0, 1.0, 0.0),
    scale("Neck lines", "neck_lines_many", "Neck line number", -1.0, 1.0, 0.0),
    scale("Neck lines", "neck_lines_apart", "Neck line spacing", -1.0, 1.0, 0.0),
    scale("Neck lines", "neck_lines_wavy", "Neck line waviness", -1.0, 1.0, 0.0),
    scale("Neck lines", "neck_lines_broken", "Neck line gaps", -1.0, 1.0, 0.0),
    // Drawn with the body and face of Google's GNM instead of ours, by `wundur-gnm`: whether, and how.
    scale("Google's model", "gnm", "Wundur's model / Google's", 0.0, 1.0, 0.0),
    scale("Google's model", "gnm_face", "Face of a real person / all their own", 0.0, 1.0, 0.45),
    scale("Google's model", "gnm_body", "Body of a real person / all their own", 0.0, 1.0, 1.0),
    scale("Google's model", "gnm_real", "Drawn / real", 0.0, 1.0, 0.0),
    scale("Google's model", "gnm_jaw", "Jaw soft / defined", 0.0, 1.0, 0.6),
    scale("Google's model", "gnm_line", "Line along the jaw", 0.0, 1.0, 0.0),
    scale("Google's model", "gnm_smile", "At rest / a small smile", 0.0, 1.0, 0.0),
    scale("Undercut", "stubble_ear", "Stubble in front of the ear", 0.0, 1.0, 0.0),
];

pub fn slider(id: &str) -> Option<&'static Slider> {
    SLIDERS.iter().find(|s| s.id == id)
}

/// Every slider's value, in `SLIDERS`' order, and how far each of [`HANDLES`] was moved (out, up
/// and forward, millimetres). In a file, an object by slider id, and the handles in its `shape`.
/// Then how the hair was styled by hand: a list of strokes in its `combed`. Last, what was changed
/// on single wrinkles, in its `creases`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings([f32; COUNT], [[f32; 3]; crate::handles::COUNT], Combed, crate::creases::Edits);

impl Default for Settings {
    fn default() -> Self {
        Settings(std::array::from_fn(|i| SLIDERS[i].usual), [[0.0; 3]; crate::handles::COUNT], Combed::default(), crate::creases::Edits::default())
    }
}

impl Settings {
    /// The slider called `id` (there must be one).
    pub fn of(&self, id: &str) -> f32 {
        self.get(id).unwrap_or_else(|| panic!("no slider {id}"))
    }

    pub fn get(&self, id: &str) -> Option<f32> {
        SLIDERS.iter().position(|s| s.id == id).map(|i| self.0[i])
    }

    /// Set a slider, within its range. Whether there is one called `id`.
    pub fn set(&mut self, id: &str, value: f32) -> bool {
        let Some(i) = SLIDERS.iter().position(|s| s.id == id) else { return false };
        let s = &SLIDERS[i];
        self.0[i] = if value.is_finite() { value.clamp(s.min, s.max) } else { s.usual };
        true
    }

    pub fn with(mut self, id: &str, value: f32) -> Settings {
        let known = self.set(id, value);
        debug_assert!(known, "no slider {id}");
        self
    }

    /// How far each handle was moved, in `HANDLES`' order (out, up, forward: millimetres).
    pub fn shape(&self) -> &[[f32; 3]; crate::handles::COUNT] {
        &self.1
    }

    /// Move a handle to so far from where the sliders have it. Whether there is one called `id`.
    pub fn put(&mut self, id: &str, to: [f32; 3]) -> bool {
        let Some(i) = crate::handles::find(id) else { return false };
        let far = crate::handles::FAR;
        self.1[i] = to.map(|v| if v.is_finite() { (v.clamp(-far, far) * 100.0).round() / 100.0 } else { 0.0 });
        if !HANDLES[i].paired() {
            self.1[i][0] = 0.0;
        }
        true
    }

    /// What was changed on single wrinkles.
    pub fn creases(&self) -> &crate::creases::Edits {
        &self.3
    }

    pub fn creases_mut(&mut self) -> &mut crate::creases::Edits {
        &mut self.3
    }

    /// How the hair was styled by hand.
    pub fn combed(&self) -> Combed {
        self.2
    }

    pub fn comb(mut self, to: Combed) -> Settings {
        self.2 = to;
        self
    }

    /// With no handle moved.
    pub fn unshaped(mut self) -> Settings {
        self.1 = [[0.0; 3]; crate::handles::COUNT];
        self
    }

    /// The shares of African, Asian and Caucasian, adding up to one (even when all are zero).
    pub fn heritage(&self) -> [f32; 3] {
        let of = ["african", "asian", "caucasian"].map(|id| self.of(id));
        let sum: f32 = of.iter().sum();
        if sum < 1e-3 { [1.0 / 3.0; 3] } else { of.map(|x| x / sum) }
    }

    /// Whether they are drawn with Google's body and face (`wundur-gnm`) instead of ours.
    pub fn is_googles(&self) -> bool {
        self.of("gnm") >= 0.5
    }

    /// These on the model `was` is on, as much like a real person as that one and as real.
    pub fn on_model_of(mut self, was: &Settings) -> Settings {
        for s in SLIDERS.iter().filter(|s| s.group == GOOGLES) {
            self.set(s.id, was.of(s.id));
        }
        self
    }

    /// Whether it is a shop's mannequin where it would be in its underwear.
    pub fn is_mannequin(&self) -> bool {
        self.of("mannequin") >= 0.5
    }

    /// How lined the skin is, 0 to 1: it comes with age, and the slider adds or takes away.
    pub fn lined(&self) -> f32 {
        // Where wrinkles are lines of their own, less is left of the picture: how fine skin crumples.
        (((self.of("age") - 35.0) / 45.0).clamp(0.0, 1.0) + self.of("wrinkles")).clamp(0.0, 1.0) * (1.0 - 0.45 * self.of("natural_age"))
    }
}

impl Serialize for Settings {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let shape: BTreeMap<&str, [f32; 3]> = HANDLES.iter().zip(self.1).filter(|h| h.1 != [0.0; 3]).map(|(h, d)| (h.id, d)).collect();
        let mut map = to.serialize_map(None)?;
        // What is Google's is only in the files of those who have its body.
        for (s, v) in SLIDERS.iter().zip(&self.0).filter(|x| self.is_googles() || !x.0.id.starts_with("gnm")) {
            map.serialize_entry(s.id, v)?;
        }
        if !shape.is_empty() {
            map.serialize_entry("shape", &shape)?;
        }
        if !self.2.is_none() {
            map.serialize_entry("combed", self.2.strokes())?;
        }
        if !self.3.is_none() {
            map.serialize_entry("creases", &self.3.told())?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let mut out = Settings::default();
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Set {
            To(f32),
            Shape(BTreeMap<String, [f32; 3]>),
            Creases(BTreeMap<String, BTreeMap<String, f32>>),
            Combed(Vec<Stroke>),
        }
        let all = BTreeMap::<String, Set>::deserialize(from)?;
        // One slider was for both once.
        if let (Some(Set::To(v)), None) = (all.get("painted"), all.get("painted_clothes")) {
            out.set("painted_clothes", *v);
        }
        for (id, v) in all {
            match v {
                Set::To(v) => {
                    out.set(&id, v);
                }
                Set::Shape(of) => of.iter().filter(|_| id == "shape").for_each(|(id, to)| {
                    out.put(id, *to);
                }),
                Set::Creases(of) => of.iter().filter(|_| id == "creases").for_each(|(line, to)| {
                    to.iter().for_each(|(what, v)| {
                        out.3.set(line, what, *v);
                    });
                }),
                Set::Combed(of) => {
                    if id == "combed" {
                        out.2 = Combed::of(&of);
                    }
                }
            }
        }
        Ok(out)
    }
}

/// Red, green and blue as they look on screen. In a file, `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 3]);

impl Color {
    pub fn parse(s: &str) -> Option<Color> {
        let hex = s.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let n = u32::from_str_radix(hex, 16).ok()?;
        Some(Color([(n >> 16) as u8, (n >> 8) as u8, n as u8]))
    }

    fn darker(self, k: f32) -> Color {
        Color(self.0.map(|c| (c as f32 * k).round() as u8))
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let s = String::deserialize(from)?;
        Color::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("\"{s}\" isn't a colour like #3b2a20")))
    }
}

/// Where something is worn: its id, its label, and what is there unless the file says ("" for
/// nothing).
pub const SLOTS: [(&str, &str, &str); 14] = [
    ("eyes", "Eyes", "brown"),
    ("brows", "Brows", "eyebrow001"),
    ("lashes", "Lashes", "eyelashes01"),
    ("hair", "Hair", "ponytail01"),
    ("under_top", "Under top", ""),
    ("under_bottom", "Under bottom", ""),
    ("top", "Top", ""),
    ("bottom", "Bottom", ""),
    ("outer", "Jacket", ""),
    ("whole", "Whole body", ""),
    ("shoes", "Shoes", ""),
    ("hat", "Hat", ""),
    ("mask", "Mask", ""),
    ("eyewear", "Eyewear", ""),
];

/// Whether a slot is for clothes: those come in colours of their own.
pub fn is_clothes(slot: &str) -> bool {
    matches!(slot, "top" | "bottom" | "outer" | "whole" | "shoes") || is_on_head(slot) || is_under(slot)
}

/// Whether a slot is for what is worn on the head ([`crate::hats`], [`crate::gear`]): it is laid there, over
/// nothing else, and art goes on it.
pub fn is_on_head(slot: &str) -> bool {
    matches!(slot, "hat" | "mask" | "eyewear")
}

/// Whether a slot is for what goes under the clothes, which is painted on the skin ([`crate::under`]).
pub fn is_under(slot: &str) -> bool {
    matches!(slot, "under_top" | "under_bottom")
}

/// Whether how something sits there can be changed ([`Fit`]).
pub fn has_fit(slot: &str) -> bool {
    matches!(slot, "top" | "bottom" | "outer" | "whole") || is_under(slot)
}

/// Looks to start from: each a name, and the sliders of the group "Style" in their order.
pub const STYLES: [(&str, [f32; 5]); 4] = [("Realistic", [0.0; 5]), ("Soft", [0.35, 0.35, 0.3, 0.15, 0.3]), ("Comic", [0.6, 0.6, 0.6, 0.3, 0.6]), ("Bold comic", [1.0, 1.0, 1.0, 0.5, 1.0])];

impl Settings {
    /// The same person in another of [`STYLES`].
    pub fn styled(mut self, style: [f32; 5]) -> Settings {
        for (s, v) in SLIDERS.iter().filter(|s| s.group == "Style").zip(style) {
            self.set(s.id, v);
        }
        self
    }
}

/// Whether what goes in a slot comes in colours of its own: one chosen is laid over them.
pub fn own_colors(slot: &str) -> bool {
    slot == "eyes" || is_clothes(slot)
}

/// How clothes sit, each from -1 to 1, with 0 as they come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fit {
    /// Closer to the body, or further off it.
    #[serde(skip_serializing_if = "none")]
    pub loose: f32,
    /// A shorter or longer hem.
    #[serde(skip_serializing_if = "none")]
    pub length: f32,
    /// Lower or higher on the body.
    #[serde(skip_serializing_if = "none")]
    pub raise: f32,
}

fn none(x: &f32) -> bool {
    *x == 0.0
}

impl Fit {
    pub const NAMES: [&str; 3] = ["loose", "length", "raise"];

    pub fn get(&self, name: &str) -> Option<f32> {
        Some(match name {
            "loose" => self.loose,
            "length" => self.length,
            "raise" => self.raise,
            _ => return None,
        })
    }

    /// Whether there is such a thing to set.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        let at = match name {
            "loose" => &mut self.loose,
            "length" => &mut self.length,
            "raise" => &mut self.raise,
            _ => return false,
        };
        *at = if value.is_finite() { value.clamp(-1.0, 1.0) } else { 0.0 };
        true
    }

    fn within(mut self) -> Fit {
        for n in Fit::NAMES {
            self.set(n, self.get(n).unwrap());
        }
        self
    }
}

/// The opening of a top Wundur cuts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Neck {
    #[default]
    Crew,
    Scoop,
    V,
    High,
}

impl Neck {
    pub const ALL: [(&str, &str, Neck); 4] = [("crew", "Crew", Neck::Crew), ("scoop", "Scoop", Neck::Scoop), ("v", "V", Neck::V), ("high", "High", Neck::High)];

    pub fn parse(name: &str) -> Option<Neck> {
        Neck::ALL.iter().find(|n| n.0.eq_ignore_ascii_case(name.trim())).map(|n| n.2)
    }

    /// Its name in a file.
    pub fn name(self) -> &'static str {
        Neck::ALL.iter().find(|n| n.2 == self).map_or("crew", |n| n.0)
    }
}

/// What runs down the front of something Wundur cuts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Front {
    #[default]
    Plain,
    Zip,
    Buttons,
}

impl Front {
    pub const ALL: [(&str, &str, Front); 3] = [("plain", "Plain", Front::Plain), ("zip", "Zip", Front::Zip), ("buttons", "Buttons", Front::Buttons)];

    pub fn parse(name: &str) -> Option<Front> {
        Front::ALL.iter().find(|n| n.0.eq_ignore_ascii_case(name.trim())).map(|n| n.2)
    }

    /// Its name in a file.
    pub fn name(self) -> &'static str {
        Front::ALL.iter().find(|n| n.2 == self).map_or("plain", |n| n.0)
    }
}

/// How clothes are to be that Wundur cuts itself ([`crate::tailor`], [`crate::under`]), each from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cut {
    /// Tight, regular, baggy.
    pub fit: f32,
    /// Where it ends: tops from the ribs over the hips to the thighs, bottoms from shorts to
    /// the ankle.
    pub length: f32,
    /// From none to the wrist.
    pub sleeve: f32,
    pub neck: Neck,
    /// How high bottoms go: low on the hips to over the waist.
    pub rise: f32,
    /// How wide legs end: tapered, straight, wide; a skirt from a pencil's to a full one.
    pub leg: f32,
    /// Of a dress: how far it is drawn in at the waist.
    pub waist: f32,
    /// Of a skirt: -1, no pleats, to 1, deep ones.
    pub pleats: f32,
    /// Of a skirt: its hem longer in front, level, longer behind.
    pub dip: f32,
    /// Of a skirt: -1, no slit up its left side, to 1, up to the hip.
    pub slit: f32,
    /// Of what goes under the clothes: small to full.
    pub size: f32,
    /// How much it falls into folds: -1, smooth as it is cut, to 1.
    pub folds: f32,
    /// How it hangs: -1, straight down from what stands out, with the same room all round; to 1,
    /// resting on the shoulders, the chest and the seat and falling in between them.
    pub drape: f32,
    /// Where its folds are: -1, bunched wherever a limb bends, over a waistband and a shoe; to 1,
    /// run down from what stands out, and broken only where it is worn so.
    pub flow: f32,
    /// Of boots: how thick the sole is, thin to chunky.
    pub sole: f32,
    /// Of boots: the toe, round to square.
    pub toe: f32,
    /// Of a hat ([`crate::hats`]): how high its crown is.
    pub crown: f32,
    /// How wide its brim, its peak or its turn-up is.
    pub brim: f32,
    /// How far that is curled: flat to rolled up at the sides, or a peak bent over.
    pub curl: f32,
    /// How far its crown narrows upward.
    pub taper: f32,
    /// How deep it is pinched and creased.
    pub pinch: f32,
    /// How much of it hangs over.
    pub slouch: f32,
    /// How it is worn: down over the brow to pushed back, to their left or right, and turned
    /// round the head (1: back to front).
    pub tilt: f32,
    pub lean: f32,
    pub turn: f32,
    /// Of glasses ([`crate::gear`]): square to round lenses, how thick their frame is, and how dark the glass.
    pub round: f32,
    pub thick: f32,
    pub tint: f32,
    /// Of a mask: it hangs from one ear.
    pub hang: bool,
    /// On the other side than usual.
    pub swap: bool,
    /// A valve to breathe out by.
    pub valve: bool,
    /// A frame of metal.
    pub metal: bool,
    /// A ribbon or a cord round it.
    pub band: bool,
    /// A bobble on top.
    pub pom: bool,
    /// Its button and its eyelets.
    pub button: bool,
    /// A collar that folds over the neckline.
    pub collar: bool,
    /// Sleeves end in a cuff, and legs are turned up.
    pub cuff: bool,
    /// A top goes inside the bottom, when there is one, and is as long as that needs.
    pub tucked: bool,
    /// Trousers go into boots, not over them.
    pub boots: bool,
    /// Pockets where there usually are some, and large ones on the legs.
    pub pockets: bool,
    pub cargo: bool,
    /// Of boots: they lace up.
    pub laces: bool,
    /// A jacket worn open.
    pub open: bool,
    /// A hood, lying down the back.
    pub hood: bool,
    pub front: Front,
}

impl Cut {
    /// As it is cut unless the file says.
    pub fn usual(id: &str) -> Option<Cut> {
        match id {
            "base_top" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, sleeve: -0.32, ..Default::default() }),
            "base_bottom" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, length: 1.0, ..Default::default() }),
            "base_skirt" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, pleats: -1.0, slit: -1.0, rise: 0.5, ..Default::default() }),
            "base_dress" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, pleats: -1.0, slit: -1.0, sleeve: -0.32, neck: Neck::Scoop, ..Default::default() }),
            "base_jacket" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, sleeve: 1.0, collar: true, cuff: true, open: true, front: Front::Zip, ..Default::default() }),
            "base_overshirt" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, sleeve: 1.0, collar: true, cuff: true, open: true, front: Front::Buttons, ..Default::default() }),
            "base_hoodie" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, sleeve: 1.0, hood: true, cuff: true, open: true, front: Front::Zip, ..Default::default() }),
            "base_under_top" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, length: -0.75, sleeve: -1.0, ..Default::default() }),
            "base_under_bottom" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, size: -0.5, ..Default::default() }),
            "base_boots" => Some(Cut { folds: -1.0, drape: -1.0, flow: -1.0, length: -0.4, sole: 0.3, ..Default::default() }),
            "base_cap" | "base_bucket" => Some(Cut { button: true, ..Default::default() }),
            "base_beanie" => Some(Cut { cuff: true, slouch: -1.0, ..Default::default() }),
            "base_fedora" | "base_cowboy" | "base_top_hat" => Some(Cut { band: true, ..Default::default() }),
            "base_beret" | "base_mask" | "base_cup_mask" | "base_bandana" | "base_eyepatch" => Some(Cut::default()),
            "base_glasses" => Some(Cut { tint: -1.0, thick: -0.3, ..Default::default() }),
            "base_sunglasses" => Some(Cut { tint: 0.75, taper: 0.4, round: -0.2, size: 0.3, ..Default::default() }),
            "base_goggles" => Some(Cut { tint: -0.1, round: 0.8, metal: true, ..Default::default() }),
            _ => None,
        }
    }

    /// What can be set from -1 to 1: its name in the file, and in words.
    pub fn controls(id: &str) -> &'static [(&'static str, &'static str)] {
        match id {
            "base_top" | "base_jacket" | "base_overshirt" | "base_hoodie" => &[("fit", "Tight / baggy"), ("length", "Short / long"), ("sleeve", "Sleeves"), ("drape", "Hangs straight / rests on the body"), ("folds", "Smooth / folded"), ("flow", "Folds bunch up / run down")],
            "base_bottom" => &[("fit", "Tight / baggy"), ("length", "Shorts / long"), ("rise", "Low / high waist"), ("leg", "Tapered / wide legs"), ("drape", "Hangs straight / rests on the body"), ("folds", "Smooth / folded"), ("flow", "Folds bunch up / run down")],
            "base_skirt" => &[("fit", "Tight / loose"), ("length", "Mini / to the ankle"), ("rise", "Low / high waist"), ("leg", "Pencil / full skirt"), ("pleats", "No / deep pleats"), ("dip", "Hem longer in front / behind"), ("slit", "No / high slit"), ("folds", "Smooth / folded")],
            "base_dress" => &[("fit", "Tight / loose"), ("length", "Mini / to the ankle"), ("sleeve", "Sleeves"), ("waist", "Straight / drawn-in waist"), ("rise", "Low / high waist"), ("leg", "Pencil / full skirt"), ("pleats", "No / deep pleats"), ("dip", "Hem longer in front / behind"), ("slit", "No / high slit"), ("folds", "Smooth / folded"), ("flow", "Folds bunch up / run down")],
            "base_under_top" => &[("size", "Small / full"), ("length", "Short / long"), ("sleeve", "Straps / sleeves")],
            "base_under_bottom" => &[("size", "Small / full"), ("rise", "Low / high waist")],
            "base_boots" => &[("fit", "Tight / roomy"), ("length", "Low / high shaft"), ("sole", "Thin / chunky sole"), ("toe", "Round / square toe")],
            "base_cap" => &[("fit", "Close / roomy"), ("rise", "Sits low / high"), ("tilt", "Over the brow / pushed back"), ("lean", "Leans right / left"), ("turn", "Turned round the head"), ("crown", "Low / high crown"), ("brim", "Short / long peak"), ("curl", "Flat / curved peak")],
            "base_beanie" => &[("fit", "Close / roomy"), ("rise", "Sits low / high"), ("tilt", "Over the brow / pushed back"), ("lean", "Leans right / left"), ("turn", "Turned round the head"), ("crown", "Shallow / tall"), ("slouch", "Close / slouched"), ("brim", "Narrow / wide turn-up")],
            "base_fedora" | "base_cowboy" => &[("fit", "Close / roomy"), ("rise", "Sits low / high"), ("tilt", "Over the brow / pushed back"), ("lean", "Leans right / left"), ("turn", "Turned round the head"), ("crown", "Low / high crown"), ("taper", "Straight / narrow crown"), ("pinch", "Smooth / deeply creased"), ("brim", "Narrow / wide brim"), ("curl", "Sides down / rolled up"), ("dip", "Brim up / down in front")],
            "base_top_hat" => &[("fit", "Close / roomy"), ("rise", "Sits low / high"), ("tilt", "Over the brow / pushed back"), ("lean", "Leans right / left"), ("turn", "Turned round the head"), ("crown", "Low / high crown"), ("taper", "Flared / narrow crown"), ("brim", "Narrow / wide brim"), ("curl", "Sides down / rolled up"), ("dip", "Brim up / down in front")],
            "base_bucket" => &[("fit", "Close / roomy"), ("rise", "Sits low / high"), ("tilt", "Over the brow / pushed back"), ("lean", "Leans right / left"), ("turn", "Turned round the head"), ("crown", "Low / high crown"), ("taper", "Straight / narrow crown"), ("brim", "Narrow / wide brim"), ("curl", "Brim hangs / stands out")],
            "base_beret" => &[("fit", "Close / roomy"), ("rise", "Sits low / high"), ("tilt", "Over the brow / pushed back"), ("lean", "Leans right / left"), ("turn", "Turned round the head"), ("size", "Small / large"), ("slouch", "Firm / soft")],
            "base_mask" => &[("rise", "Under the chin / high on the nose"), ("fit", "Taut / loose"), ("size", "Small / large"), ("lean", "Crooked, right / left")],
            "base_cup_mask" => &[("rise", "Under the chin / high on the nose"), ("fit", "Taut / loose"), ("size", "Small / large"), ("crown", "Flat / pointed"), ("lean", "Crooked, right / left")],
            "base_bandana" => &[("rise", "Round the neck / high on the nose"), ("fit", "Taut / loose"), ("length", "Short / long")],
            "base_glasses" | "base_sunglasses" => &[("rise", "Down the nose / up on the head"), ("size", "Small / large"), ("round", "Square / round"), ("taper", "Even / teardrop"), ("lean", "Drooping / cat-eye"), ("thick", "Thin / thick frame"), ("tint", "Clear / dark lenses")],
            "base_goggles" => &[("rise", "Down the nose / up on the head"), ("size", "Small / large"), ("round", "Square / round"), ("thick", "Thin / thick rims"), ("tint", "Clear / dark lenses")],
            "base_eyepatch" => &[("rise", "Over the eye / flipped up"), ("size", "Small / large"), ("round", "Square / round")],
            _ => &[],
        }
    }

    /// What it has or hasn't: its name in the file, and in words.
    pub fn switches(id: &str) -> &'static [(&'static str, &'static str)] {
        match id {
            "base_top" => &[("collar", "Collar"), ("cuff", "Cuffs"), ("tucked", "Tucked in"), ("pockets", "Chest pocket")],
            "base_bottom" => &[("cuff", "Turned up"), ("boots", "Into boots"), ("pockets", "Pockets"), ("cargo", "Cargo pockets")],
            "base_skirt" => &[("pockets", "Pockets")],
            "base_dress" => &[("collar", "Collar"), ("cuff", "Cuffs")],
            "base_jacket" => &[("open", "Open"), ("collar", "Collar"), ("cuff", "Ribbed cuffs and hem"), ("pockets", "Pockets")],
            "base_overshirt" => &[("open", "Open"), ("collar", "Collar"), ("cuff", "Cuffs"), ("pockets", "Pockets")],
            "base_under_bottom" => &[("cuff", "Waistband in another shade")],
            "base_hoodie" => &[("open", "Open"), ("hood", "Hood"), ("cuff", "Ribbed cuffs and hem"), ("pockets", "Pockets")],
            "base_boots" => &[("laces", "Laces, toe cap and stitching")],
            "base_cap" => &[("button", "Button and eyelets")],
            "base_bucket" => &[("button", "Eyelets")],
            "base_beanie" => &[("cuff", "Turned up"), ("pom", "Bobble")],
            "base_fedora" | "base_cowboy" | "base_top_hat" => &[("band", "Band")],
            "base_mask" => &[("hang", "Hangs from one ear"), ("swap", "From the other ear")],
            "base_cup_mask" => &[("hang", "Hangs from one ear"), ("swap", "From the other ear"), ("valve", "Valve")],
            "base_glasses" | "base_sunglasses" | "base_goggles" => &[("metal", "Metal frame")],
            "base_eyepatch" => &[("swap", "Over the other eye")],
            _ => &[],
        }
    }

    /// Whether it has a [`Front`] to choose.
    pub fn has_front(id: &str) -> bool {
        matches!(id, "base_top" | "base_dress") || Cut::is_outer(id)
    }

    /// Whether it has a [`Neck`] to choose.
    pub fn has_neck(id: &str) -> bool {
        matches!(id, "base_top" | "base_dress")
    }

    /// Whether it hangs round both legs together.
    pub fn is_skirt(id: &str) -> bool {
        matches!(id, "base_skirt" | "base_dress")
    }

    pub(crate) fn is_outer(id: &str) -> bool {
        matches!(id, "base_jacket" | "base_overshirt" | "base_hoodie")
    }

    /// Whether it falls in folds.
    pub fn folds(id: &str) -> bool {
        Cut::controls(id).iter().any(|c| c.0 == "folds")
    }

    /// Whether its cuffs are ribbed, and its hem with them.
    pub(crate) fn is_ribbed(&self, id: &str) -> bool {
        self.cuff && matches!(id, "base_jacket" | "base_hoodie")
    }

    pub fn has(&self, name: &str) -> bool {
        match name {
            "open" => self.open,
            "hood" => self.hood,
            "pockets" => self.pockets,
            "cargo" => self.cargo,
            "laces" => self.laces,
            "band" => self.band,
            "hang" => self.hang,
            "swap" => self.swap,
            "valve" => self.valve,
            "metal" => self.metal,
            "pom" => self.pom,
            "button" => self.button,
            "collar" => self.collar,
            "cuff" => self.cuff,
            "tucked" => self.tucked,
            "boots" => self.boots,
            _ => false,
        }
    }

    pub fn switch(&mut self, name: &str, on: bool) -> bool {
        match name {
            "collar" => self.collar = on,
            "cuff" => self.cuff = on,
            "tucked" => self.tucked = on,
            "boots" => self.boots = on,
            "open" => self.open = on,
            "hood" => self.hood = on,
            "pockets" => self.pockets = on,
            "cargo" => self.cargo = on,
            "laces" => self.laces = on,
            "band" => self.band = on,
            "hang" => self.hang = on,
            "swap" => self.swap = on,
            "valve" => self.valve = on,
            "metal" => self.metal = on,
            "pom" => self.pom = on,
            "button" => self.button = on,
            _ => return false,
        }
        true
    }

    pub fn get(&self, name: &str) -> Option<f32> {
        Some(match name {
            "fit" => self.fit,
            "length" => self.length,
            "sleeve" => self.sleeve,
            "rise" => self.rise,
            "leg" => self.leg,
            "size" => self.size,
            "folds" => self.folds,
            "drape" => self.drape,
            "flow" => self.flow,
            "sole" => self.sole,
            "toe" => self.toe,
            "waist" => self.waist,
            "pleats" => self.pleats,
            "dip" => self.dip,
            "slit" => self.slit,
            "crown" => self.crown,
            "round" => self.round,
            "thick" => self.thick,
            "tint" => self.tint,
            "brim" => self.brim,
            "curl" => self.curl,
            "taper" => self.taper,
            "pinch" => self.pinch,
            "slouch" => self.slouch,
            "tilt" => self.tilt,
            "lean" => self.lean,
            "turn" => self.turn,
            _ => return None,
        })
    }

    pub fn set(&mut self, name: &str, value: f32) -> bool {
        let at = match name {
            "fit" => &mut self.fit,
            "length" => &mut self.length,
            "sleeve" => &mut self.sleeve,
            "rise" => &mut self.rise,
            "leg" => &mut self.leg,
            "size" => &mut self.size,
            "folds" => &mut self.folds,
            "drape" => &mut self.drape,
            "flow" => &mut self.flow,
            "sole" => &mut self.sole,
            "toe" => &mut self.toe,
            "waist" => &mut self.waist,
            "pleats" => &mut self.pleats,
            "dip" => &mut self.dip,
            "slit" => &mut self.slit,
            "crown" => &mut self.crown,
            "round" => &mut self.round,
            "thick" => &mut self.thick,
            "tint" => &mut self.tint,
            "brim" => &mut self.brim,
            "curl" => &mut self.curl,
            "taper" => &mut self.taper,
            "pinch" => &mut self.pinch,
            "slouch" => &mut self.slouch,
            "tilt" => &mut self.tilt,
            "lean" => &mut self.lean,
            "turn" => &mut self.turn,
            _ => return false,
        };
        if value.is_finite() {
            *at = value.clamp(-1.0, 1.0);
        }
        true
    }
}

/// What Wundur's own clothes are made of ([`crate::fabric`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fabric {
    #[default]
    Cotton,
    Denim,
    Knit,
    Leather,
    Canvas,
    Shell,
    Felt,
    Straw,
}

impl Fabric {
    pub const ALL: [(&str, &str, Fabric); 8] = [("cotton", "Cotton", Fabric::Cotton), ("denim", "Denim", Fabric::Denim), ("knit", "Knit", Fabric::Knit), ("leather", "Leather", Fabric::Leather), ("canvas", "Canvas", Fabric::Canvas), ("shell", "Shell", Fabric::Shell), ("felt", "Felt", Fabric::Felt), ("straw", "Straw", Fabric::Straw)];

    pub fn parse(name: &str) -> Option<Fabric> {
        Fabric::ALL.iter().find(|n| n.0.eq_ignore_ascii_case(name.trim())).map(|n| n.2)
    }

    /// Its name in a file.
    pub fn name(self) -> &'static str {
        Fabric::ALL.iter().find(|n| n.2 == self).map_or("cotton", |n| n.0)
    }
}

/// What is printed or woven into them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pattern {
    #[default]
    Solid,
    Stripes,
    Pinstripes,
    Plaid,
    Camo,
    /// Sleeves and neckband, or a band down the outside of each leg.
    TwoTone,
}

impl Pattern {
    pub const ALL: [(&str, &str, Pattern); 6] = [("solid", "Solid", Pattern::Solid), ("stripes", "Stripes", Pattern::Stripes), ("pinstripes", "Pinstripes", Pattern::Pinstripes), ("plaid", "Plaid", Pattern::Plaid), ("camo", "Camo", Pattern::Camo), ("two-tone", "Two-tone", Pattern::TwoTone)];

    pub fn parse(name: &str) -> Option<Pattern> {
        let name = name.trim().replace([' ', '_'], "-");
        Pattern::ALL.iter().find(|n| n.0.eq_ignore_ascii_case(&name)).map(|n| n.2)
    }

    /// Its name in a file.
    pub fn name(self) -> &'static str {
        Pattern::ALL.iter().find(|n| n.2 == self).map_or("solid", |n| n.0)
    }
}

/// The surface of what Wundur cuts, under and over its colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Finish {
    pub material: Fabric,
    pub pattern: Pattern,
    /// The pattern's other colour. None: one that stands out from the first.
    pub second: Option<Color>,
    /// Of a hat: its band's colour, or its peak's, its turn-up's and its bobble's.
    pub trim: Option<Color>,
    /// From -1, a small pattern, to 1, a large one.
    pub scale: f32,
    /// New at 0 to worn out at 1: faded where it rubs, grimy at the hems.
    pub worn: f32,
    /// How much its seams, hems and stitching show, 0 to 1.
    pub seams: f32,
    /// How strongly its cloth shows, 0 to 1: a deeper weave, and a colour that isn't quite even.
    pub texture: f32,
    /// Duller (-1) or shinier (1) than what it is made of usually is.
    pub shine: f32,
    /// How much of it is stained, 0 to 1, and with what (None: mud).
    pub stain: f32,
    pub stain_color: Option<Color>,
    /// From -1, drops and splashes, to 1, soaked.
    pub stain_size: f32,
    /// From -1, at the bottom of it, to 1, at the top; 0 is all over.
    pub stain_place: f32,
    /// Dried in at 0 to wet at 1.
    pub stain_wet: f32,
    /// How far up its hems are torn, 0 to 1.
    pub ragged: f32,
    /// How many holes there are, 0 to 1, how large, and where, as with stains.
    pub holes: f32,
    pub hole_size: f32,
    pub hole_place: f32,
    /// Another number has stains and tears in other places.
    pub scatter: f32,
}

impl Worn {
    /// Its colour: the one chosen, or what it is without.
    pub fn shade(&self) -> Color {
        let m = self.finish.unwrap_or_default().material;
        self.color.unwrap_or_else(|| if crate::hats::is_hat(&self.id) { crate::hats::usual_color(&self.id) } else if crate::gear::is_gear(&self.id) { crate::gear::usual_color(&self.id) } else { crate::fabric::usual_color(m, self.slot) })
    }

    /// What its second colour, `trim` in a file, is of: a hat's band or peak, a mask's binding, lenses.
    pub fn trim_name(&self) -> Option<&'static str> {
        Some(match self.id.as_str() {
            "base_cap" => "Peak",
            "base_beanie" => "Turn-up and bobble",
            "base_fedora" | "base_cowboy" | "base_top_hat" => "Band",
            "base_bucket" => return None,
            "base_beret" | "base_eyepatch" => "Binding",
            "base_mask" => "Binding and cords",
            "base_cup_mask" => "Cords and valve",
            id if crate::gear::has_lenses(id) => "Lenses",
            _ => return None,
        })
    }

    /// Whether it is of cloth at all, to choose which and to have a pattern: glasses aren't.
    pub fn has_cloth(&self) -> bool {
        !matches!(self.id.as_str(), "base_glasses" | "base_sunglasses")
    }

    /// Whether a pattern shows on it.
    pub fn has_pattern(&self) -> bool {
        self.has_cloth() && self.id != "base_goggles"
    }
}

impl Finish {
    /// What it is made of unless the file says.
    pub fn usual(id: &str) -> Finish {
        let material = match id {
            "base_jacket" => Fabric::Shell,
            "base_boots" | "base_goggles" | "base_eyepatch" => Fabric::Leather,
            "base_beanie" => Fabric::Knit,
            "base_fedora" | "base_cowboy" | "base_beret" | "base_top_hat" => Fabric::Felt,
            "base_overshirt" => Fabric::Canvas,
            _ => Fabric::Cotton,
        };
        Finish { material, ..Default::default() }
    }

    /// Its numbers: name in the file, in words, and the least.
    pub const NUMBERS: [(&str, &str, f32); 14] = [("seams", "Seams and stitching", 0.0), ("texture", "Fabric texture", 0.0), ("shine", "Dull / shining", -1.0), ("pattern_scale", "Pattern size", -1.0), ("worn", "New / worn", 0.0),
        ("stain", "Stains", 0.0), ("stain_size", "Stain size", -1.0), ("stain_place", "Stains low / high", -1.0), ("stain_wet", "Dry / wet", 0.0), ("ragged", "Ragged hems", 0.0), ("holes", "Holes", 0.0), ("hole_size", "Hole size", -1.0), ("hole_place", "Holes low / high", -1.0), ("scatter", "Rearrange stains and tears", 0.0)];

    pub fn get(&self, name: &str) -> Option<f32> {
        match name {
            "pattern_scale" => Some(self.scale),
            "worn" => Some(self.worn),
            "seams" => Some(self.seams),
            "texture" => Some(self.texture),
            "shine" => Some(self.shine),
            "stain" => Some(self.stain),
            "stain_size" => Some(self.stain_size),
            "stain_place" => Some(self.stain_place),
            "stain_wet" => Some(self.stain_wet),
            "ragged" => Some(self.ragged),
            "holes" => Some(self.holes),
            "hole_size" => Some(self.hole_size),
            "hole_place" => Some(self.hole_place),
            "scatter" => Some(self.scatter),
            _ => None,
        }
    }

    /// Whether there is such a thing to set.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        let value = if value.is_finite() { value } else { 0.0 };
        match name {
            "pattern_scale" => self.scale = value.clamp(-1.0, 1.0),
            "worn" => self.worn = value.clamp(0.0, 1.0),
            "seams" => self.seams = value.clamp(0.0, 1.0),
            "texture" => self.texture = value.clamp(0.0, 1.0),
            "shine" => self.shine = value.clamp(-1.0, 1.0),
            "stain" => self.stain = value.clamp(0.0, 1.0),
            "stain_size" => self.stain_size = value.clamp(-1.0, 1.0),
            "stain_place" => self.stain_place = value.clamp(-1.0, 1.0),
            "stain_wet" => self.stain_wet = value.clamp(0.0, 1.0),
            "ragged" => self.ragged = value.clamp(0.0, 1.0),
            "holes" => self.holes = value.clamp(0.0, 1.0),
            "hole_size" => self.hole_size = value.clamp(-1.0, 1.0),
            "hole_place" => self.hole_place = value.clamp(-1.0, 1.0),
            "scatter" => self.scatter = value.clamp(0.0, 1.0),
            _ => return false,
        }
        true
    }
}

/// In a file: how clothes sit, or for those Wundur cuts, how tight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Sits {
    Cut(f32),
    Fit(Fit),
}

impl Default for Sits {
    fn default() -> Self {
        Sits::Fit(Fit::default())
    }
}

impl Sits {
    fn usual(&self) -> bool {
        *self == Sits::default()
    }

    fn fit(&self) -> Fit {
        match self {
            Sits::Fit(f) => f.within(),
            Sits::Cut(_) => Fit::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Put {
    id: String,
    /// None: the slot's usual one, or for clothes and eyes as they were made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<Color>,
    #[serde(default, skip_serializing_if = "Sits::usual")]
    fit: Sits,
    // The rest of a `Cut`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    length: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sleeve: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    neck: Option<Neck>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rise: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    leg: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folds: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drape: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flow: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sole: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    toe: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    waist: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pleats: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dip: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slit: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crown: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brim: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    curl: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    taper: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinch: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slouch: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tilt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lean: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    round: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thick: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tint: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hang: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    swap: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    valve: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    metal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    band: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pom: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    button: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cuff: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tucked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    boots: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hood: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    front: Option<Front>,
    // A `Finish`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    material: Option<Fabric>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pattern: Option<Pattern>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pattern_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trim: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pattern_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    worn: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seams: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    texture: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shine: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stain: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stain_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stain_size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stain_place: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stain_wet: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ragged: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    holes: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hole_size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hole_place: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scatter: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pockets: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cargo: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    laces: Option<bool>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl Put {
    /// Newly put on, what Wundur cuts is as people wear it: it follows the body, falls in folds,
    /// and its seams, pockets and cloth are to be seen. It is written down, so that what was
    /// saved without them stays as it was.
    fn sewn(mut self) -> Put {
        // Fit, how it rests on the body, how much it folds, and where.
        let mut hangs = |fit: f32, drape: f32, folds: f32, flow: f32| {
            self.fit = Sits::Cut(fit);
            (self.drape, self.folds, self.flow) = (Some(drape), Some(folds), Some(flow));
        };
        match self.id.as_str() {
            "base_top" => {
                hangs(-0.2, 0.6, 0.0, 1.0);
                (self.length, self.sleeve) = (Some(0.2), Some(-0.42));
            }
            "base_bottom" => {
                hangs(-0.4, 0.6, 0.0, 1.0);
                self.leg = Some(-0.35);
            }
            "base_overshirt" => hangs(-0.2, 0.3, 0.0, 1.0),
            // Ribs draw them in, and they gather over those.
            id if Cut::is_outer(id) => hangs(-0.2, 0.3, 0.0, 0.0),
            "base_dress" => (self.folds, self.flow) = (Some(0.0), Some(1.0)),
            "base_boots" => (self.sole, self.laces, self.shine) = (Some(-0.4), Some(true), Some(-0.4)),
            id if Cut::folds(id) => self.folds = Some(0.0),
            id if crate::hats::is_hat(id) || crate::gear::is_gear(id) => (self.seams, self.texture) = (Some(1.0), Some(0.3)),
            _ => {}
        }
        if Cut::folds(&self.id) {
            (self.seams, self.texture) = (Some(1.0), Some(0.4));
            // A shirt's is a choice.
            self.pockets = (self.id != "base_top").then_some(true);
        }
        self
    }

    fn finish(&self) -> Finish {
        let mut f = Finish { material: self.material.unwrap_or(Finish::usual(&self.id).material), pattern: self.pattern.unwrap_or_default(), second: self.pattern_color, trim: self.trim, stain_color: self.stain_color, ..Default::default() };
        f.set("pattern_scale", self.pattern_scale.unwrap_or(0.0));
        f.set("worn", self.worn.unwrap_or(0.0));
        f.set("seams", self.seams.unwrap_or(0.0));
        f.set("texture", self.texture.unwrap_or(0.0));
        f.set("shine", self.shine.unwrap_or(0.0));
        for (name, v) in [("stain", self.stain), ("stain_size", self.stain_size), ("stain_place", self.stain_place), ("stain_wet", self.stain_wet), ("ragged", self.ragged), ("holes", self.holes), ("hole_size", self.hole_size), ("hole_place", self.hole_place), ("scatter", self.scatter)] {
            f.set(name, v.unwrap_or(0.0));
        }
        f
    }

    fn cut(&self) -> Option<Cut> {
        let mut c = Cut::usual(&self.id)?;
        if let Sits::Cut(fit) = self.fit {
            c.set("fit", fit);
        }
        for (name, v) in [("length", self.length), ("sleeve", self.sleeve), ("rise", self.rise), ("leg", self.leg), ("size", self.size), ("folds", self.folds), ("drape", self.drape), ("flow", self.flow), ("sole", self.sole), ("toe", self.toe), ("waist", self.waist), ("pleats", self.pleats), ("dip", self.dip), ("slit", self.slit), ("crown", self.crown), ("brim", self.brim), ("curl", self.curl), ("taper", self.taper), ("pinch", self.pinch), ("slouch", self.slouch), ("tilt", self.tilt), ("lean", self.lean), ("turn", self.turn), ("round", self.round), ("thick", self.thick), ("tint", self.tint)] {
            if let Some(v) = v {
                c.set(name, v);
            }
        }
        c.neck = self.neck.unwrap_or(c.neck);
        for (name, on) in [("collar", self.collar), ("cuff", self.cuff), ("tucked", self.tucked), ("boots", self.boots), ("open", self.open), ("hood", self.hood), ("pockets", self.pockets), ("cargo", self.cargo), ("laces", self.laces), ("band", self.band), ("pom", self.pom), ("button", self.button), ("hang", self.hang), ("swap", self.swap), ("valve", self.valve), ("metal", self.metal)] {
            // Only what there is on this.
            if let Some(on) = on.filter(|_| Cut::switches(&self.id).iter().any(|s| s.0 == name)) {
                c.switch(name, on);
            }
        }
        if let Some(front) = self.front.filter(|_| Cut::has_front(&self.id)) {
            c.front = front;
        }
        Some(c)
    }
}

/// What is worn, by slot. Slots this version doesn't know are kept.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Wear(BTreeMap<String, Option<Put>>);

#[derive(Clone, Debug, PartialEq)]
pub struct Worn {
    pub slot: &'static str,
    pub id: String,
    /// None: as it was made (clothes and eyes only).
    pub color: Option<Color>,
    pub fit: Fit,
    /// For what Wundur cuts itself.
    pub cut: Option<Cut>,
    /// For what Wundur cuts itself, but not what is painted on the skin.
    pub finish: Option<Finish>,
}

impl Wear {
    /// Nothing in any slot.
    pub fn none() -> Wear {
        Wear(SLOTS.iter().map(|s| (s.0.to_string(), None)).collect())
    }

    fn is_usual(&self) -> bool {
        self.0.is_empty()
    }

    /// What is in a slot, with its colour. Something for the whole body leaves no room for a
    /// top or a bottom, whatever the file says.
    pub fn get(&self, slot: &str) -> Option<Worn> {
        let (slot, _, usual) = SLOTS.into_iter().find(|s| s.0 == slot)?;
        if matches!(slot, "top" | "bottom") && self.0.get("whole").is_some_and(|p| p.is_some()) {
            return None;
        }
        let cut = self.0.get(slot).and_then(|p| p.as_ref()?.cut());
        let (id, color, fit) = match self.0.get(slot) {
            None if usual.is_empty() => return None,
            None => (usual.to_string(), None, Fit::default()),
            // Nobody is without eyes.
            Some(None) if slot == "eyes" => (usual.to_string(), None, Fit::default()),
            Some(p) => p.as_ref().map(|p| (p.id.clone(), p.color, if has_fit(slot) { p.fit.fit() } else { Fit::default() }))?,
        };
        let finish = cut.filter(|_| !is_under(slot)).and_then(|_| Some(self.0.get(slot)?.as_ref()?.finish()));
        Some(Worn { slot, id, color: color.or_else(|| (!own_colors(slot)).then(|| self.usual_color(slot))), fit, cut, finish })
    }

    /// Brows go with the hair, even when it is off.
    fn usual_color(&self, slot: &str) -> Color {
        match slot {
            "brows" => self.0.get("hair").and_then(|p| p.as_ref()?.color).unwrap_or_else(|| self.usual_color("hair")).darker(0.75),
            "lashes" => Color([24, 18, 16]),
            _ => Color([74, 48, 33]),
        }
    }

    /// Everything worn, in `SLOTS`' order.
    pub fn all(&self) -> impl Iterator<Item = Worn> + '_ {
        SLOTS.iter().filter_map(|s| self.get(s.0))
    }

    /// Put `id` in a slot (None: nothing). Hair, brows and lashes take the colour that was
    /// there; clothes come as they were made. Something for the whole body takes the place of a
    /// top and a bottom, and they of it.
    pub fn put(&mut self, slot: &str, id: Option<&str>) {
        if own_colors(slot) && id.is_none() {
            self.0.remove(slot);
            return;
        }
        match slot {
            "whole" => ["top", "bottom"].iter().for_each(|s| drop(self.0.remove(*s))),
            "top" | "bottom" => drop(self.0.remove("whole")),
            _ => {}
        }
        let color = if own_colors(slot) { None } else { self.0.get(slot).and_then(|p| p.as_ref()?.color) };
        self.0.insert(slot.into(), id.map(|id| Put { id: id.into(), color, ..Default::default() }.sewn()));
    }

    /// What is in a slot goes back to what `from` has there, colour, fit and all. A top, a
    /// bottom and something for the whole body take each other's place, so they go back
    /// together.
    pub fn restore(&mut self, slot: &str, from: &Wear) {
        let slots: &[&str] = if matches!(slot, "top" | "bottom" | "whole") { &["top", "bottom", "whole"] } else { &[slot] };
        for s in slots {
            match from.0.get(*s) {
                Some(p) => drop(self.0.insert(s.to_string(), p.clone())),
                None => drop(self.0.remove(*s)),
            }
        }
    }

    pub fn with(mut self, slot: &str, id: &str) -> Wear {
        self.put(slot, Some(id));
        self
    }

    /// Have the clothes in a slot sit another way.
    pub fn refit(&mut self, slot: &str, fit: Fit) {
        if let Some(Some(p)) = self.0.get_mut(slot).filter(|_| has_fit(slot)) {
            p.fit = Sits::Fit(fit.within());
        }
    }

    /// Have what Wundur cut in a slot cut another way.
    pub fn recut(&mut self, slot: &str, cut: Cut) {
        let Some(Some(p)) = self.0.get_mut(slot) else { return };
        let Some(usual) = Cut::usual(&p.id) else { return };
        let of = |name: &str| cut.get(name).filter(|v| Some(*v) != usual.get(name));
        p.fit = of("fit").map_or(Sits::default(), Sits::Cut);
        (p.length, p.sleeve, p.rise, p.leg, p.size, p.folds, p.sole, p.toe) = (of("length"), of("sleeve"), of("rise"), of("leg"), of("size"), of("folds"), of("sole"), of("toe"));
        (p.waist, p.pleats, p.dip, p.slit, p.drape, p.flow) = (of("waist"), of("pleats"), of("dip"), of("slit"), of("drape"), of("flow"));
        (p.crown, p.brim, p.curl, p.taper, p.pinch, p.slouch, p.tilt, p.lean, p.turn) = (of("crown"), of("brim"), of("curl"), of("taper"), of("pinch"), of("slouch"), of("tilt"), of("lean"), of("turn"));
        p.neck = Some(cut.neck).filter(|n| *n != usual.neck);
        let has = |name: &str| Cut::switches(&p.id).iter().any(|s| s.0 == name && cut.has(name) != usual.has(name)).then(|| cut.has(name));
        (p.collar, p.cuff, p.tucked, p.boots, p.open, p.hood, p.pockets, p.cargo, p.laces) = (has("collar"), has("cuff"), has("tucked"), has("boots"), has("open"), has("hood"), has("pockets"), has("cargo"), has("laces"));
        (p.band, p.pom, p.button) = (has("band"), has("pom"), has("button"));
        (p.round, p.thick, p.tint) = (of("round"), of("thick"), of("tint"));
        (p.hang, p.swap, p.valve, p.metal) = (has("hang"), has("swap"), has("valve"), has("metal"));
        p.front = Some(cut.front).filter(|f| *f != usual.front && Cut::has_front(&p.id));
    }

    /// Whether the top is in the bottom: that takes one to be in.
    pub fn tucked(&self) -> bool {
        self.get("top").and_then(|w| w.cut).is_some_and(|c| c.tucked) && self.get("bottom").is_some()
    }

    /// Make what Wundur cut in a slot of something else.
    pub fn refinish(&mut self, slot: &str, finish: Finish) {
        if self.get(slot).is_none_or(|w| w.finish.is_none()) {
            return;
        }
        let Some(Some(p)) = self.0.get_mut(slot) else { return };
        p.material = Some(finish.material).filter(|m| *m != Finish::usual(&p.id).material);
        p.pattern = Some(finish.pattern).filter(|m| *m != Pattern::default());
        (p.pattern_color, p.stain_color, p.trim) = (finish.second, finish.stain_color, finish.trim);
        let set = |v: f32| Some(v).filter(|v| *v != 0.0);
        (p.pattern_scale, p.worn, p.seams, p.texture) = (set(finish.scale), set(finish.worn), set(finish.seams), set(finish.texture));
        p.shine = set(finish.shine);
        (p.stain, p.stain_size, p.stain_place, p.stain_wet) = (set(finish.stain), set(finish.stain_size), set(finish.stain_place), set(finish.stain_wet));
        (p.ragged, p.holes, p.hole_size, p.hole_place, p.scatter) = (set(finish.ragged), set(finish.holes), set(finish.hole_size), set(finish.hole_place), set(finish.scatter));
    }

    /// How what is in a slot sits, whoever cut it: each control's name, its words and its value.
    pub fn sits(&self, slot: &str) -> Vec<(&'static str, &'static str, f32)> {
        // Shoes only when Wundur cut them.
        let Some(w) = self.get(slot).filter(|w| has_fit(w.slot) || w.cut.is_some()) else { return vec![] };
        match w.cut {
            Some(c) => {
                let cut = Cut::controls(&w.id).iter().map(|(n, label)| (*n, *label, c.get(n).unwrap_or(0.0)));
                cut.chain(w.finish.iter().flat_map(|f| Finish::NUMBERS.map(|(n, label, _)| (n, label, f.get(n).unwrap_or(0.0))))).collect()
            }
            None => Fit::NAMES.iter().zip(["Tight / loose", "Short / long", "Lower / higher"]).map(|(n, label)| (*n, label, w.fit.get(n).unwrap_or(0.0))).collect(),
        }
    }

    /// Set one of those. False when what is there has no such control.
    pub fn sit(&mut self, slot: &str, name: &str, value: f32) -> bool {
        if !self.sits(slot).iter().any(|s| s.0 == name) {
            return false;
        }
        let Some(mut w) = self.get(slot) else { return false };
        if let Some(f) = &mut w.finish
            && f.set(name, value)
        {
            self.refinish(slot, *f);
            return true;
        }
        match &mut w.cut {
            Some(c) => {
                c.set(name, value);
                self.recut(slot, *c);
            }
            None => {
                w.fit.set(name, value);
                self.refit(slot, w.fit);
            }
        }
        true
    }

    /// Give what is in a slot another colour (None: the one it comes in).
    pub fn paint(&mut self, slot: &str, color: Option<Color>) {
        let Some(worn) = self.get(slot) else { return };
        if let Some(p) = self.0.entry(slot.into()).or_insert_with(|| Some(Put { id: worn.id, ..Default::default() })) {
            p.color = color;
        }
    }
}

/// A picture of the face it is made to look like: its file, from the character file's folder or
/// in full, and what is marked on it, in its pixels ([`crate::likeness`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub file: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: crate::likeness::Marks,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharacterDoc {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default, skip_serializing_if = "Wear::is_usual")]
    pub wear: Wear,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clips: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub motion: Motion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    /// Those later in it go over those before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tattoos: Vec<Tattoo>,
    /// Faces it can make besides everyone's, and those it makes in its own way ([`crate::moods`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub faces: crate::moods::Own,
    /// The type they were made from, if any.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<crate::kinds::Typed>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for CharacterDoc {
    fn default() -> Self {
        // What a file doesn't say is as it always was; what is made new has what came since.
        CharacterDoc { format: FORMAT.into(), version: VERSION, settings: crate::bodies::fresh(), wear: Wear::default(), clips: None, motion: Motion::new(), picture: None, tattoos: vec![], faces: Default::default(), kind: None, other: Map::new() }
    }
}

impl CharacterDoc {
    /// An empty file is a new character.
    pub fn parse(text: &str) -> Result<CharacterDoc, String> {
        if text.trim().is_empty() {
            return Ok(CharacterDoc::default());
        }
        let d: CharacterDoc = serde_json::from_str(text).map_err(|e| format!("it isn't a character file: {e}"))?;
        if d.format != FORMAT {
            return Err(format!("it isn't a character file (its format is \"{}\")", d.format));
        }
        if d.version > VERSION {
            return Err("it was made by a newer Wundur".into());
        }
        Ok(d)
    }

    pub fn read(path: &Path) -> Result<CharacterDoc, String> {
        CharacterDoc::parse(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text + "\n").map_err(|e| e.to_string())
    }

    /// Change what is decided about one clip; nothing decided leaves nothing in the file.
    pub fn motion_of(&mut self, clip: &str, change: impl FnOnce(&mut ClipRules)) {
        let rules = self.motion.entry(clip.into()).or_default();
        change(rules);
        if rules.is_empty() {
            self.motion.remove(clip);
        }
    }

    /// It for a file in another folder: the files it names, given from the folder it was in
    /// (`from`), are found from there too.
    pub fn moved(&self, from: &Path, to: &Path) -> CharacterDoc {
        let mut d = self.clone();
        if from == to {
            return d;
        }
        let images = d.tattoos.iter_mut().filter_map(|t| match &mut t.art { crate::tattoo::Art::Image(f) => Some(f), _ => None });
        for f in d.clips.iter_mut().chain(d.picture.iter_mut().map(|p| &mut p.file)).chain(images) {
            let full = from.join(&*f);
            *f = full.strip_prefix(to).unwrap_or(&full).to_string_lossy().into_owned();
        }
        d
    }

    /// Where the picture it is matched to is, for a character file in `dir`.
    pub fn picture_path(&self, dir: &Path) -> Option<PathBuf> {
        self.picture.as_ref().map(|p| dir.join(&p.file))
    }

    /// Where its clips are, for a character file in `dir`.
    pub fn clips_path(&self, dir: &Path) -> Option<PathBuf> {
        self.clips.as_ref().map(|c| dir.join(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_to_another_folder_it_still_finds_its_files() {
        let art = |f: &str| CharacterDoc::parse(&format!(r#"{{"format":"wundur-character","version":1,"clips":"walk.glb","picture":{{"file":"/pics/a.png"}},"tattoos":[{{"image":"{f}","place":"chest"}}]}}"#)).unwrap();
        let d = art("out/rose.png");
        assert!(d.moved(Path::new("/p"), Path::new("/p")) == d);
        let to = d.moved(Path::new("/p"), Path::new("/p/out"));
        assert_eq!((to.clips.as_deref(), to.picture.as_ref().unwrap().file.as_str()), (Some("/p/walk.glb"), "/pics/a.png"));
        assert!(to.tattoos == art("rose.png").tattoos);
    }

    #[test]
    fn a_file_comes_back_as_it_was_with_what_it_does_not_know() {
        let mut d = CharacterDoc::parse(r#"{"format":"wundur-character","version":1,"settings":{"age":40},"mood":"calm"}"#).unwrap();
        assert_eq!((d.settings.of("age"), d.settings.of("weight")), (40.0, 0.5));
        assert!(d.settings.set("waist", -0.25) && !d.settings.set("wings", 1.0));
        let again = CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(again, d);
        assert_eq!(again.other["mood"], "calm");
        // Handles, only those moved.
        assert!(!serde_json::to_string(&d).unwrap().contains(r#""shape""#));
        // The picture it is matched to, with its marks.
        let mut matched = d.clone();
        matched.picture = Some(Picture { file: "ref.png".into(), marks: [("chin".to_string(), [10.0, 20.5])].into() });
        let text = serde_json::to_string(&matched).unwrap();
        assert_eq!(CharacterDoc::parse(&text).unwrap(), matched);
        assert_eq!(matched.picture_path(Path::new("/a")).unwrap(), Path::new("/a/ref.png"));
        assert!(!serde_json::to_string(&d).unwrap().contains("picture"));
        let mut by_hand = d.clone();
        assert!(by_hand.settings.put("chin", [5.0, -2.5, 99.0]) && !by_hand.settings.put("wing", [0.0; 3]));
        let text = serde_json::to_string(&by_hand).unwrap();
        assert!(text.contains(r#""shape":{"chin":[0.0,-2.5,25.0]}"#), "{text}");
        assert_eq!(CharacterDoc::parse(&text).unwrap(), by_hand);
        // What was decided about an animation, in words; nothing decided isn't written.
        assert!(!serde_json::to_string(&d).unwrap().contains("motion"));
        d.motion_of("Sitting", |r| {
            r.touch.insert("left hand".into(), None);
            r.set_moved("right hand", [0.0, 0.0204, 0.0]);
        });
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains(r#""motion":{"Sitting":{"touch":{"left hand":null},"move":{"right hand":[0.0,0.02,0.0]}}}"#), "{text}");
        assert_eq!(CharacterDoc::parse(&text).unwrap(), d);
        d.motion_of("Sitting", |r| *r = Default::default());
        assert_eq!(d, again);
    }

    #[test]
    fn what_is_worn_comes_back_and_brows_go_with_the_hair() {
        let parse = |wear: &str| CharacterDoc::parse(&format!(r#"{{"format":"wundur-character","version":1,"wear":{wear}}}"#));
        let usual = CharacterDoc::default().wear;
        assert_eq!(usual.all().map(|w| w.id).collect::<Vec<_>>(), [SLOTS[0].2, SLOTS[1].2, SLOTS[2].2, SLOTS[3].2]);
        let mut d = parse(r##"{"hair":{"id":"braid01","color":"#C08040"},"lashes":null,"hat":{"id":"cap"}}"##).unwrap();
        assert_eq!(d.wear.get("hair").unwrap().color, Some(Color([0xc0, 0x80, 0x40])));
        assert_eq!(d.wear.get("brows").unwrap().color, Some(Color([144, 96, 48])));
        assert!(d.wear.get("lashes").is_none());
        // The colour stays with the slot; a colour alone keeps the usual item.
        d.wear.put("hair", Some("bob02"));
        assert_eq!(d.wear.get("hair").unwrap().color, Some(Color([0xc0, 0x80, 0x40])));
        let mut w = Wear::default();
        w.paint("brows", Some(Color([1, 2, 3])));
        assert_eq!((w.get("brows").unwrap().id.as_str(), w.get("brows").unwrap().color), ("eyebrow001", Some(Color([1, 2, 3]))));
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains(r##""color":"#c08040""##) && text.contains(r#""hat":{"id":"cap"}"#) && text.contains(r#""lashes":null"#), "{text}");
        assert_eq!(CharacterDoc::parse(&text).unwrap(), d);
        assert!(parse(r#"{"hair":{"id":"a","color":"red"}}"#).unwrap_err().contains("red"));
    }

    #[test]
    fn what_wundur_cuts_keeps_how_it_is_cut() {
        let text = r#"{"format":"wundur-character","version":1,"wear":{"top":{"id":"base_top","fit":0.4,"sleeve":-1.0,"neck":"scoop","pocket":true}}}"#;
        let mut d = CharacterDoc::parse(text).unwrap();
        let usual = Cut::usual("base_top").unwrap();
        assert_eq!(d.wear.get("top").unwrap().cut, Some(Cut { fit: 0.4, sleeve: -1.0, neck: Neck::Scoop, ..usual }));
        assert_eq!(CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap(), d);
        // Set, and kept only where it isn't as usual; what isn't known stays.
        assert!(d.wear.sit("top", "length", 3.0) && d.wear.sit("top", "sleeve", usual.sleeve) && !d.wear.sit("top", "leg", 1.0));
        let text = serde_json::to_string(&d.wear).unwrap();
        assert!(text.contains(r#""length":1.0"#) && !text.contains("sleeve") && text.contains("pocket"), "{text}");
        // Others have their own fit, and no cut.
        let mut w = Wear::default().with("top", "elvs_crude_t-shirt_male");
        assert!(w.sit("top", "loose", -0.5) && !w.sit("top", "sleeve", 0.5) && w.get("top").unwrap().cut.is_none());
        assert_eq!(w.get("top").unwrap().fit.loose, -0.5);
    }

    #[test]
    fn what_wundur_cuts_keeps_its_collar_cuffs_and_tuck() {
        let text = r#"{"format":"wundur-character","version":1,"wear":{"top":{"id":"base_top","collar":true,"tucked":true,"cuff":false},"bottom":{"id":"base_bottom","cuff":true,"collar":true}}}"#;
        let mut d = CharacterDoc::parse(text).unwrap();
        let usual = |id: &str| Cut::usual(id).unwrap();
        assert_eq!(d.wear.get("top").unwrap().cut, Some(Cut { collar: true, tucked: true, ..usual("base_top") }));
        // Trousers have no collar, whatever the file says.
        assert_eq!(d.wear.get("bottom").unwrap().cut, Some(Cut { cuff: true, ..usual("base_bottom") }));
        assert!(d.wear.tucked());
        assert_eq!(CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap(), d);
        // Off is as usual, and isn't written.
        d.wear.recut("top", Cut { cuff: true, ..usual("base_top") });
        let text = serde_json::to_string(&d.wear.0["top"]).unwrap();
        assert!(text.contains(r#""cuff":true"#) && !text.contains("collar") && !text.contains("tucked"), "{text}");
        // Into nothing there is no tucking.
        let mut w = Wear::default().with("top", "base_top");
        w.recut("top", Cut { tucked: true, ..usual("base_top") });
        assert!(!w.tucked() && w.with("bottom", "base_bottom").tucked());
    }

    #[test]
    fn stains_and_tears_are_kept_and_nothing_is_written_without_them() {
        let text = r##"{"format":"wundur-character","version":1,"wear":{"top":{"id":"base_top","stain":0.5,"stain_color":"#4a120e","stain_place":-3.0,"holes":0.25}}}"##;
        let mut d = CharacterDoc::parse(text).unwrap();
        let f = d.wear.get("top").unwrap().finish.unwrap();
        assert_eq!((f.stain, f.stain_color, f.stain_place, f.holes, f.ragged), (0.5, Some(Color([0x4a, 0x12, 0x0e])), -1.0, 0.25, 0.0));
        for (i, (name, _, least)) in Finish::NUMBERS.into_iter().enumerate() {
            let v = 0.1 + i as f32 * 0.05;
            assert!(d.wear.sit("top", name, v) && d.wear.get("top").unwrap().finish.unwrap().get(name) == Some(v), "{name}");
            let mut f = Finish::default();
            assert!(f.set(name, -9.0) && f.get(name) == Some(least), "{name}");
        }
        assert_eq!(CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap(), d);
        d.wear.refinish("top", Finish::default());
        let text = serde_json::to_string(&d.wear).unwrap();
        assert!(!["stain", "ragged", "hole", "scatter"].iter().any(|n| text.contains(n)), "{text}");
    }

    #[test]
    fn boots_keep_their_cut_and_trousers_go_into_them() {
        // New ones lace up, and what was saved without laces has none.
        let new = Wear::default().with("shoes", "base_boots").with("top", "base_top");
        let (shoes, top) = (new.get("shoes").unwrap(), new.get("top").unwrap());
        assert!(shoes.cut.unwrap().laces && shoes.finish.unwrap().shine < 0.0 && top.cut.unwrap().flow == 1.0);
        let same: Wear = serde_json::from_str(&serde_json::to_string(&new).unwrap()).unwrap();
        assert_eq!(same, new);
        let text = r##"{"format":"wundur-character","version":1,"wear":{"shoes":{"id":"base_boots","sole":0.8,"toe":-0.5,"pattern_color":"#a06a3a"},"bottom":{"id":"base_bottom","boots":true}}}"##;
        let mut d = CharacterDoc::parse(text).unwrap();
        let boots = d.wear.get("shoes").unwrap();
        assert_eq!(boots.cut, Some(Cut { sole: 0.8, toe: -0.5, ..Cut::usual("base_boots").unwrap() }));
        assert_eq!(boots.finish.unwrap().material, Fabric::Leather);
        assert!(d.wear.get("bottom").unwrap().cut.unwrap().boots);
        assert_eq!(CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap(), d);
        // Shoes Wundur cuts have sliders; others none.
        assert!(d.wear.sits("shoes").iter().any(|s| s.0 == "sole") && d.wear.sit("shoes", "length", 1.0));
        assert!(serde_json::to_string(&d.wear).unwrap().contains(r#""length":1.0"#));
        assert!(Wear::default().with("shoes", "shoes01").sits("shoes").is_empty());
    }

    #[test]
    fn a_slot_goes_back_without_touching_the_others() {
        let saved = Wear::default().with("top", "base_top").with("bottom", "base_bottom").with("outer", "base_hoodie");
        let mut w = saved.clone().with("whole", "male_worksuit01");
        let usual = Cut::usual("base_hoodie").unwrap();
        w.recut("outer", Cut { open: false, ..usual });
        w.put("hair", Some("base_undercut"));
        let mut back = w.clone();
        // The whole body gives way to the top and bottom it replaced; the jacket stays as it is.
        back.restore("top", &saved);
        assert!(back.get("whole").is_none() && back.get("top").is_some() && back.get("bottom").is_some());
        assert_eq!(back.get("outer"), w.get("outer"));
        back.restore("outer", &saved);
        assert_eq!(back.get("outer"), saved.get("outer"));
        assert_eq!(back.get("hair").unwrap().id, "base_undercut");
        back.restore("hair", &saved);
        assert_eq!(back, saved);
    }

    #[test]
    fn a_jacket_is_as_usual_until_told() {
        let mut w = Wear::default().with("whole", "male_worksuit01").with("outer", "base_hoodie");
        // It goes over anything.
        assert!(w.get("whole").is_some());
        let usual = Cut::usual("base_hoodie").unwrap();
        assert!(usual.hood && usual.open && usual.front == Front::Zip && w.get("outer").unwrap().cut == Some(Cut { fit: -0.2, folds: 0.0, drape: 0.3, flow: 0.0, pockets: true, ..usual }));
        // Newly put on it has folds, seams and pockets, which are written down: without them it
        // is as it was before there were any.
        assert_eq!(serde_json::to_value(&w.0["outer"]).unwrap(), serde_json::json!({ "id": "base_hoodie", "fit": -0.2f32, "folds": 0.0, "drape": 0.3f32, "flow": 0.0, "pockets": true, "seams": 1.0, "texture": 0.4f32 }));
        let old: Wear = serde_json::from_str(r#"{"outer":{"id":"base_hoodie"}}"#).unwrap();
        assert!(old.get("outer").unwrap().cut == Some(usual) && old.get("outer").unwrap().finish == Some(Finish::usual("base_hoodie")));
        w = Wear(old.0.into_iter().chain(w.0.into_iter().filter(|x| x.0 != "outer")).collect());
        w.recut("outer", Cut { open: false, front: Front::Plain, ..usual });
        assert_eq!(serde_json::to_string(&w.0["outer"]).unwrap(), r#"{"id":"base_hoodie","open":false,"front":"plain"}"#);
        assert_eq!(w.get("outer").unwrap().cut, Some(Cut { open: false, front: Front::Plain, ..usual }));
        // Each comes in a cloth of its own.
        w.put("outer", Some("base_jacket"));
        assert_eq!(w.get("outer").unwrap().finish.unwrap().material, Fabric::Shell);
        w.refinish("outer", Finish::default());
        assert!(serde_json::to_string(&w.0["outer"]).unwrap().contains(r#""material":"cotton""#) && w.get("outer").unwrap().finish == Some(Finish::default()));
        assert!(Front::ALL.iter().all(|x| Front::parse(x.0) == Some(x.2) && x.2.name() == x.0));
    }

    #[test]
    fn what_wundur_cuts_keeps_what_it_is_made_of() {
        let text = r##"{"format":"wundur-character","version":1,"wear":{"top":{"id":"base_top","material":"knit","pattern":"two-tone","pattern_color":"#102030","worn":3.0}}}"##;
        let mut d = CharacterDoc::parse(text).unwrap();
        let f = Finish { material: Fabric::Knit, pattern: Pattern::TwoTone, second: Some(Color([16, 32, 48])), worn: 1.0, ..Default::default() };
        assert_eq!(d.wear.get("top").unwrap().finish, Some(f));
        d.wear.refinish("top", Finish { scale: -0.5, worn: 0.25, material: Fabric::Cotton, ..f });
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains(r##""pattern":"two-tone","pattern_color":"#102030","pattern_scale":-0.5,"worn":0.25"##) && !text.contains("material"), "{text}");
        assert_eq!(CharacterDoc::parse(&text).unwrap(), d);
        // Only clothes Wundur cuts.
        let mut w = Wear::default().with("top", "elvs_crude_t-shirt_male").with("under_top", "base_under_top");
        let was = w.clone();
        ["top", "under_top", "shoes"].iter().for_each(|s| w.refinish(s, f));
        assert!(w == was && w.all().all(|x| x.finish.is_none()));
        assert!(Fabric::ALL.iter().all(|x| Fabric::parse(x.0) == Some(x.2) && x.2.name() == x.0) && Pattern::ALL.iter().all(|x| Pattern::parse(x.0) == Some(x.2) && x.2.name() == x.0));
        assert_eq!(Pattern::parse("Two tone"), Some(Pattern::TwoTone));
    }

    #[test]
    fn whole_body_clothes_and_tops_and_bottoms_take_each_others_place() {
        let worn = |w: &Wear| w.all().filter(|x| is_clothes(x.slot)).map(|x| (x.slot, x.id, x.color)).collect::<Vec<_>>();
        let mut w = Wear::default();
        assert!(worn(&w).is_empty());
        w.put("top", Some("shirt"));
        w.paint("top", Some(Color([9, 9, 9])));
        w.put("bottom", Some("jeans"));
        w.put("shoes", Some("boots"));
        assert_eq!(worn(&w), [("top", "shirt".into(), Some(Color([9, 9, 9]))), ("bottom", "jeans".into(), None), ("shoes", "boots".into(), None)]);
        // Another top comes in its own colours.
        w.put("top", Some("sweater"));
        assert_eq!(w.get("top").unwrap().color, None);
        w.put("whole", Some("dress"));
        assert_eq!(worn(&w).iter().map(|x| x.0).collect::<Vec<_>>(), ["whole", "shoes"]);
        w.put("bottom", Some("jeans"));
        assert_eq!(worn(&w).iter().map(|x| x.0).collect::<Vec<_>>(), ["bottom", "shoes"]);
        w.put("bottom", None);
        w.put("shoes", None);
        assert!(w.is_usual());
        // A file with both: the whole-body one is worn.
        let d = CharacterDoc::parse(r#"{"format":"wundur-character","version":1,"wear":{"top":{"id":"shirt"},"whole":{"id":"dress"}}}"#).unwrap();
        assert_eq!(worn(&d.wear).len(), 1);
    }

    #[test]
    fn heritage_is_shares_of_one() {
        let d = Settings::default();
        assert!(d.heritage().iter().all(|x| (x - 1.0 / 3.0).abs() < 1e-6));
        assert_eq!(d.with("african", 1.0).with("asian", 1.0).with("caucasian", 0.0).heritage(), [0.5, 0.5, 0.0]);
        assert!(d.with("african", 0.0).with("asian", 0.0).with("caucasian", 0.0).heritage().iter().all(|x| *x > 0.3));
    }

    #[test]
    fn out_of_range_settings_are_brought_in_and_other_files_refused() {
        let d = CharacterDoc::parse(r#"{"format":"wundur-character","version":1,"settings":{"age":4,"waist":-9,"head":7}}"#).unwrap();
        assert_eq!((d.settings.of("age"), d.settings.of("waist"), d.settings.of("head")), (18.0, -1.0, 1.0));
        assert_eq!(CharacterDoc::parse(" \n").unwrap(), CharacterDoc::default());
        assert!(CharacterDoc::parse(r#"{"format":"wundur-pose","version":1}"#).is_err());
        assert!(CharacterDoc::parse(r#"{"format":"wundur-character","version":2}"#).unwrap_err().contains("newer"));
        assert!(CharacterDoc::parse("{").is_err());
    }
}
