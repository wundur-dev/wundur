//! The `.character.json` file: what the sliders say, so a character can be opened again.
//!
//! ```json
//! { "format": "wundur-character", "version": 1,
//!   "settings": { "age": 25, "weight": 0.5, "waist": -0.2 },
//!   "clips": "walks.glb" }
//! ```
//!
//! - A setting left out has its usual value; one out of range is brought into it.
//! - `clips`: a GLB whose animations it plays, relative to this file (or absolute).
//! - What this version doesn't know beside `settings` is kept when the file is saved.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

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

const fn scale(group: &'static str, id: &'static str, label: &'static str, min: f32, max: f32, usual: f32) -> Slider {
    Slider { id, label, group, min, max, usual, pos: &[], neg: &[] }
}

const fn moves(group: &'static str, id: &'static str, label: &'static str, pos: &'static [&'static str], neg: &'static [&'static str]) -> Slider {
    Slider { id, label, group, min: -1.0, max: 1.0, usual: 0.0, pos, neg }
}

const COUNT: usize = 44;

#[rustfmt::skip]
pub const SLIDERS: [Slider; COUNT] = [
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
    moves("Body shape", "deltoids", "Shoulder muscle", &["arms/?-upperarm-shoulder-muscle-incr"], &["arms/?-upperarm-shoulder-muscle-decr"]),
    moves("Body shape", "neck_length", "Neck length", &["neck/neck-scale-vert-incr"], &["neck/neck-scale-vert-decr"]),
    moves("Body shape", "neck_width", "Neck thickness", &["neck/neck-scale-horiz-incr", "neck/neck-scale-depth-incr"], &["neck/neck-scale-horiz-decr", "neck/neck-scale-depth-decr"]),
    // Head and face
    moves("Head and face", "head", "Head size", &["head/head-scale-vert-incr", "head/head-scale-horiz-incr", "head/head-scale-depth-incr"], &["head/head-scale-vert-decr", "head/head-scale-horiz-decr", "head/head-scale-depth-decr"]),
    moves("Head and face", "face_age", "Face age", &["head/head-age-incr"], &["head/head-age-decr"]),
    moves("Head and face", "oval", "Square to oval", &["head/head-oval"], &["head/head-square"]),
    moves("Head and face", "round", "Long to round", &["head/head-round"], &["head/head-rectangular"]),
    moves("Head and face", "eye_size", "Eye size", &["eyes/?-eye-scale-incr"], &["eyes/?-eye-scale-decr"]),
    moves("Head and face", "eye_open", "Eye openness", &["eyes/?-eye-height2-incr"], &["eyes/?-eye-height2-decr"]),
    moves("Head and face", "eye_tilt", "Outer eye corner", &["eyes/?-eye-corner2-up"], &["eyes/?-eye-corner2-down"]),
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
    // Heritage and skin
    scale("Heritage and skin", "african", "African", 0.0, 1.0, 0.5),
    scale("Heritage and skin", "asian", "Asian", 0.0, 1.0, 0.5),
    scale("Heritage and skin", "caucasian", "Caucasian", 0.0, 1.0, 0.5),
    scale("Heritage and skin", "tone", "Skin tone", 0.55, 1.35, 1.0),
];

pub fn slider(id: &str) -> Option<&'static Slider> {
    SLIDERS.iter().find(|s| s.id == id)
}

/// Every slider's value, in `SLIDERS`' order. In a file, an object by slider id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings([f32; COUNT]);

impl Default for Settings {
    fn default() -> Self {
        Settings(std::array::from_fn(|i| SLIDERS[i].usual))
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

    /// The shares of African, Asian and Caucasian, adding up to one (even when all are zero).
    pub fn heritage(&self) -> [f32; 3] {
        let of = ["african", "asian", "caucasian"].map(|id| self.of(id));
        let sum: f32 = of.iter().sum();
        if sum < 1e-3 { [1.0 / 3.0; 3] } else { of.map(|x| x / sum) }
    }
}

impl Serialize for Settings {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(SLIDERS.iter().zip(&self.0).map(|(s, v)| (s.id, v)))
    }
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let mut out = Settings::default();
        for (id, v) in BTreeMap::<String, f32>::deserialize(from)? {
            out.set(&id, v);
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharacterDoc {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clips: Option<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for CharacterDoc {
    fn default() -> Self {
        CharacterDoc { format: FORMAT.into(), version: VERSION, settings: Settings::default(), clips: None, other: Map::new() }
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

    /// Where its clips are, for a character file in `dir`.
    pub fn clips_path(&self, dir: &Path) -> Option<PathBuf> {
        self.clips.as_ref().map(|c| dir.join(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_back_as_it_was_with_what_it_does_not_know() {
        let mut d = CharacterDoc::parse(r#"{"format":"wundur-character","version":1,"settings":{"age":40},"hair":"braid"}"#).unwrap();
        assert_eq!((d.settings.of("age"), d.settings.of("weight")), (40.0, 0.5));
        assert!(d.settings.set("waist", -0.25) && !d.settings.set("wings", 1.0));
        let again = CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(again, d);
        assert_eq!(again.other["hair"], "braid");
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
