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

const COUNT: usize = 60;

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
    // Skin details
    scale("Skin details", "wrinkles", "Wrinkles", -1.0, 1.0, 0.0),
    scale("Skin details", "freckles", "Freckles", 0.0, 1.0, 0.0),
    scale("Skin details", "freckle_shade", "Freckle darkness", 0.0, 1.0, 0.5),
    scale("Skin details", "moles", "Moles", 0.0, 1.0, 0.0),
    scale("Skin details", "blush", "Blush", 0.0, 1.0, 0.0),
    scale("Skin details", "tired", "Tired eyes", 0.0, 1.0, 0.0),
    // Style
    scale("Style", "painted", "Painted", 0.0, 1.0, 0.0),
    scale("Style", "ink", "Ink", 0.0, 1.0, 0.0),
    scale("Style", "outline", "Outline", 0.0, 1.0, 0.0),
    scale("Style", "bold", "Bold features", 0.0, 1.0, 0.0),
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

    /// How lined the skin is, 0 to 1: it comes with age, and the slider adds or takes away.
    pub fn lined(&self) -> f32 {
        (((self.of("age") - 35.0) / 45.0).clamp(0.0, 1.0) + self.of("wrinkles")).clamp(0.0, 1.0)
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
pub const SLOTS: [(&str, &str, &str); 11] = [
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
];

/// Whether a slot is for clothes: those come in colours of their own.
pub fn is_clothes(slot: &str) -> bool {
    matches!(slot, "top" | "bottom" | "outer" | "whole" | "shoes") || is_under(slot)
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
pub const STYLES: [(&str, [f32; 4]); 4] = [("Realistic", [0.0; 4]), ("Soft", [0.35, 0.3, 0.15, 0.3]), ("Comic", [0.6, 0.6, 0.3, 0.6]), ("Bold comic", [1.0, 1.0, 0.5, 1.0])];

impl Settings {
    /// The same person in another of [`STYLES`].
    pub fn styled(mut self, style: [f32; 4]) -> Settings {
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
    /// How wide legs end: tapered, straight, wide.
    pub leg: f32,
    /// Of what goes under the clothes: small to full.
    pub size: f32,
    /// A collar that folds over the neckline.
    pub collar: bool,
    /// Sleeves end in a cuff, and legs are turned up.
    pub cuff: bool,
    /// A top goes inside the bottom, when there is one, and is as long as that needs.
    pub tucked: bool,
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
            "base_top" => Some(Cut { sleeve: -0.32, ..Default::default() }),
            "base_bottom" => Some(Cut { length: 1.0, ..Default::default() }),
            "base_jacket" => Some(Cut { sleeve: 1.0, collar: true, cuff: true, open: true, front: Front::Zip, ..Default::default() }),
            "base_overshirt" => Some(Cut { sleeve: 1.0, collar: true, cuff: true, open: true, front: Front::Buttons, ..Default::default() }),
            "base_hoodie" => Some(Cut { sleeve: 1.0, hood: true, cuff: true, open: true, front: Front::Zip, ..Default::default() }),
            "base_under_top" => Some(Cut { length: -0.75, ..Default::default() }),
            "base_under_bottom" => Some(Cut { size: -0.5, ..Default::default() }),
            _ => None,
        }
    }

    /// What can be set from -1 to 1: its name in the file, and in words.
    pub fn controls(id: &str) -> &'static [(&'static str, &'static str)] {
        match id {
            "base_top" | "base_jacket" | "base_overshirt" | "base_hoodie" => &[("fit", "Tight / baggy"), ("length", "Short / long"), ("sleeve", "Sleeves")],
            "base_bottom" => &[("fit", "Tight / baggy"), ("length", "Shorts / long"), ("rise", "Low / high waist"), ("leg", "Tapered / wide legs")],
            "base_under_top" => &[("size", "Small / full"), ("length", "Short / long")],
            "base_under_bottom" => &[("size", "Small / full"), ("rise", "Low / high waist")],
            _ => &[],
        }
    }

    /// What it has or hasn't: its name in the file, and in words.
    pub fn switches(id: &str) -> &'static [(&'static str, &'static str)] {
        match id {
            "base_top" => &[("collar", "Collar"), ("cuff", "Cuffs"), ("tucked", "Tucked in")],
            "base_bottom" => &[("cuff", "Turned up")],
            "base_jacket" => &[("open", "Open"), ("collar", "Collar"), ("cuff", "Ribbed cuffs and hem")],
            "base_overshirt" => &[("open", "Open"), ("collar", "Collar"), ("cuff", "Cuffs")],
            "base_hoodie" => &[("open", "Open"), ("hood", "Hood"), ("cuff", "Ribbed cuffs and hem")],
            _ => &[],
        }
    }

    /// Whether it has a [`Front`] to choose.
    pub fn has_front(id: &str) -> bool {
        id == "base_top" || Cut::is_outer(id)
    }

    pub(crate) fn is_outer(id: &str) -> bool {
        matches!(id, "base_jacket" | "base_overshirt" | "base_hoodie")
    }

    /// Whether its cuffs are ribbed, and its hem with them.
    pub(crate) fn is_ribbed(&self, id: &str) -> bool {
        self.cuff && matches!(id, "base_jacket" | "base_hoodie")
    }

    pub fn has(&self, name: &str) -> bool {
        match name {
            "open" => self.open,
            "hood" => self.hood,
            "collar" => self.collar,
            "cuff" => self.cuff,
            "tucked" => self.tucked,
            _ => false,
        }
    }

    pub fn switch(&mut self, name: &str, on: bool) -> bool {
        match name {
            "collar" => self.collar = on,
            "cuff" => self.cuff = on,
            "tucked" => self.tucked = on,
            "open" => self.open = on,
            "hood" => self.hood = on,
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
}

impl Fabric {
    pub const ALL: [(&str, &str, Fabric); 6] = [("cotton", "Cotton", Fabric::Cotton), ("denim", "Denim", Fabric::Denim), ("knit", "Knit", Fabric::Knit), ("leather", "Leather", Fabric::Leather), ("canvas", "Canvas", Fabric::Canvas), ("shell", "Shell", Fabric::Shell)];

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
    /// From -1, a small pattern, to 1, a large one.
    pub scale: f32,
    /// New at 0 to worn out at 1: faded where it rubs, grimy at the hems.
    pub worn: f32,
}

impl Finish {
    /// What it is made of unless the file says.
    pub fn usual(id: &str) -> Finish {
        let material = match id {
            "base_jacket" => Fabric::Shell,
            "base_overshirt" => Fabric::Canvas,
            _ => Fabric::Cotton,
        };
        Finish { material, ..Default::default() }
    }

    /// Its numbers: name in the file, in words, and the least.
    pub const NUMBERS: [(&str, &str, f32); 2] = [("pattern_scale", "Pattern size", -1.0), ("worn", "New / worn", 0.0)];

    pub fn get(&self, name: &str) -> Option<f32> {
        match name {
            "pattern_scale" => Some(self.scale),
            "worn" => Some(self.worn),
            _ => None,
        }
    }

    /// Whether there is such a thing to set.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        let value = if value.is_finite() { value } else { 0.0 };
        match name {
            "pattern_scale" => self.scale = value.clamp(-1.0, 1.0),
            "worn" => self.worn = value.clamp(0.0, 1.0),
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
    collar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cuff: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tucked: Option<bool>,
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
    pattern_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    worn: Option<f32>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl Put {
    fn finish(&self) -> Finish {
        let mut f = Finish { material: self.material.unwrap_or(Finish::usual(&self.id).material), pattern: self.pattern.unwrap_or_default(), second: self.pattern_color, ..Default::default() };
        f.set("pattern_scale", self.pattern_scale.unwrap_or(0.0));
        f.set("worn", self.worn.unwrap_or(0.0));
        f
    }

    fn cut(&self) -> Option<Cut> {
        let mut c = Cut::usual(&self.id)?;
        if let Sits::Cut(fit) = self.fit {
            c.set("fit", fit);
        }
        for (name, v) in [("length", self.length), ("sleeve", self.sleeve), ("rise", self.rise), ("leg", self.leg), ("size", self.size)] {
            if let Some(v) = v {
                c.set(name, v);
            }
        }
        c.neck = self.neck.unwrap_or_default();
        for (name, on) in [("collar", self.collar), ("cuff", self.cuff), ("tucked", self.tucked), ("open", self.open), ("hood", self.hood)] {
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
        self.0.insert(slot.into(), id.map(|id| Put { id: id.into(), color, ..Default::default() }));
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
        (p.length, p.sleeve, p.rise, p.leg, p.size) = (of("length"), of("sleeve"), of("rise"), of("leg"), of("size"));
        p.neck = Some(cut.neck).filter(|n| *n != usual.neck);
        let has = |name: &str| Cut::switches(&p.id).iter().any(|s| s.0 == name && cut.has(name) != usual.has(name)).then(|| cut.has(name));
        (p.collar, p.cuff, p.tucked, p.open, p.hood) = (has("collar"), has("cuff"), has("tucked"), has("open"), has("hood"));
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
        p.pattern_color = finish.second;
        (p.pattern_scale, p.worn) = (Some(finish.scale).filter(|v| *v != 0.0), Some(finish.worn).filter(|v| *v != 0.0));
    }

    /// How what is in a slot sits, whoever cut it: each control's name, its words and its value.
    pub fn sits(&self, slot: &str) -> Vec<(&'static str, &'static str, f32)> {
        let Some(w) = self.get(slot).filter(|w| has_fit(w.slot)) else { return vec![] };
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
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for CharacterDoc {
    fn default() -> Self {
        CharacterDoc { format: FORMAT.into(), version: VERSION, settings: Settings::default(), wear: Wear::default(), clips: None, motion: Motion::new(), other: Map::new() }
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
        let mut d = CharacterDoc::parse(r#"{"format":"wundur-character","version":1,"settings":{"age":40},"mood":"calm"}"#).unwrap();
        assert_eq!((d.settings.of("age"), d.settings.of("weight")), (40.0, 0.5));
        assert!(d.settings.set("waist", -0.25) && !d.settings.set("wings", 1.0));
        let again = CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(again, d);
        assert_eq!(again.other["mood"], "calm");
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
        assert!(usual.hood && usual.open && usual.front == Front::Zip && w.get("outer").unwrap().cut == Some(usual));
        assert_eq!(serde_json::to_string(&w.0["outer"]).unwrap(), r#"{"id":"base_hoodie"}"#);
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
        let f = Finish { material: Fabric::Knit, pattern: Pattern::TwoTone, second: Some(Color([16, 32, 48])), scale: 0.0, worn: 1.0 };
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
