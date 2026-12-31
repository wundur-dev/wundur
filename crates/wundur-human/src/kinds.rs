//! Types of character (human, elf, orc, demon) and styles to draw them in, for the builder's
//! simple view.
//!
//! A type is nothing but places for sliders, and which of them matter most for it: whoever is
//! made from one can be changed in every way anyone else can. The character's file keeps what
//! the type set and what was there before ([`Typed`]), so there can be more or less of it later,
//! or another, and what was moved by hand stays where it was put. One of the person's own is a
//! file beside the characters (`troll.type.json`).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::doc::{CharacterDoc, Color, SLIDERS, Settings, slider};
use crate::world_look::{WorldLook, is_style};

/// What the name of a type's file ends in.
pub const ENDS: &str = ".type.json";
const FORMAT: &str = "wundur-type";

/// A type that comes with Wundur.
pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    /// Where it puts sliders.
    pub sets: &'static [(&'static str, f32)],
    /// The sliders that matter most for it, in the order they are shown.
    pub shows: &'static [&'static str],
    /// How much those of it differ ([`CharacterDoc::another`]), where that is more than people do:
    /// a slider, and places for it. Another one has it somewhere between two that follow each
    /// other; a hue, near one of them, as what lies between two colours is a third.
    pub varies: &'static [(&'static str, &'static [f32])],
}

/// Shown whatever the type.
pub const ALWAYS: [&str; 6] = ["masculine", "age", "height", "muscle", "weight", "tone"];

/// The first is nobody's type: it sets nothing.
pub const KINDS: [Kind; 5] = [
    Kind {
        id: "human",
        name: "Human",
        sets: &[],
        shows: &["skin_warmth", "oval", "jaw", "cheekbones", "eye_size", "eye_inner", "nose_width", "nose_length", "mouth_width", "lower_lip", "ear_size", "natural_age", "wrinkles", "freckles", "beard"],
        varies: &[],
    },
    Kind {
        id: "elf",
        name: "Elf",
        sets: &[
            ("ear_point", 1.0), ("ear_long", 0.8), ("ear_large", 0.25), ("ear_back", 0.4), ("ear_side", 0.3), ("ear_lobe", -0.6),
            ("cheekbones", 0.8), ("cheek_width", -0.3), ("jaw_taper", 0.7), ("chin_point", 0.6), ("eye_size", 0.4), ("eye_tilt", 0.8), ("nose_width", -0.35), ("brow_outer", -0.4),
            ("wrinkles", -0.8), ("skin_light", 0.15), ("weight", 0.36), ("neck_length", 0.25), ("legs", 0.25),
        ],
        shows: &["ear_point", "ear_long", "ear_back", "ear_side", "eye_size", "eye_tilt", "cheekbones", "jaw_taper", "chin_point", "neck_length", "legs", "skin_light", "skin_color", "skin_hue", "wrinkles"],
        varies: &[],
    },
    Kind {
        id: "orc",
        name: "Orc",
        sets: &[
            ("tusk_long", 0.32), ("tusk_thick", 0.6), ("tusk_stain", 0.5),
            ("ear_point", 0.9), ("ear_long", 0.3), ("ear_side", 0.4), ("ear_back", 0.2), ("ear_broad", 0.7), ("ear_large", 0.25),
            ("jaw_width", 0.9), ("brow_ridge", 1.0), ("brow_angle", -0.7), ("nose_width", 0.6), ("mouth_width", 0.45), ("lower_lip", 0.4), ("cheeks", -0.3), ("wrinkles", 0.35),
            ("toon_jaw", -0.7), ("toon_neck", -0.8), ("toon_nose", -0.5), ("toon_hands", 0.7), ("toon_eyes", -0.4), ("toon_head", -0.2),
            ("muscle", 0.95), ("weight", 0.62), ("shoulders", 0.9), ("deltoids", 0.8), ("arms", 0.7),
            ("skin_color", 0.9), ("skin_hue", 95.0), ("skin_vivid", 0.45), ("skin_light", -0.4), ("eye_yellow", 0.7),
        ],
        shows: &["tusk_long", "tusk_thick", "horn_long", "ear_point", "ear_large", "jaw_width", "brow_ridge", "nose_width", "shoulders", "arms", "skin_hue", "skin_color", "skin_vivid", "skin_light", "wrinkles"],
        varies: &[],
    },
    Kind {
        id: "demon",
        name: "Demon",
        sets: &[
            ("horn_long", 0.55), ("horn_curl", 0.35), ("horn_side", 0.1), ("horn_light", 0.08),
            ("tail_long", 0.75), ("tail_spade", 1.0), ("tail_thick", -0.4), ("tail_lift", 0.1), ("tail_curl", 0.4),
            ("fang_long", 0.35), ("ear_point", 0.85), ("ear_long", 0.2), ("ear_back", 0.3),
            ("cheekbones", 0.6), ("cheek_hollow", -0.5), ("brow_ridge", 0.4), ("brow_angle", -0.5), ("chin_point", 0.4), ("eye_tilt", 0.3),
            ("skin_color", 1.0), ("skin_hue", 5.0), ("skin_vivid", 0.8), ("skin_light", -0.6), ("eye_yellow", 0.7),
        ],
        shows: &["horn_long", "horn_curl", "horn_side", "horn_thick", "horn_light", "fang_long", "tail_long", "tail_spade", "ear_point", "cheekbones", "brow_ridge", "skin_hue", "skin_color", "skin_vivid", "skin_light"],
        varies: &[],
    },
    // Somebody who was a person: nothing here but general sliders far out. Torn clothes and
    // wounds are put on them as on anyone.
    Kind {
        id: "undead",
        name: "Undead",
        sets: &[
            ("drained", 1.0), ("skin_color", 0.5), ("skin_hue", 66.0), ("skin_vivid", 0.28), ("skin_light", -0.3), ("tired", 1.0), ("wrinkles", 0.9), ("moles", 0.7),
            ("eye_cloudy", 0.85), ("eye_bloodshot", 0.9), ("eye_yellow", 0.7), ("lid_heavy", 0.7), ("lid_uneven", 0.45), ("eye_size", -0.2), ("iris", -0.5),
            ("cheek_hollow", -1.0), ("cheeks", -0.8), ("cheekbones", 0.7), ("temple_width", -0.5), ("upper_lip", -0.5), ("lower_lip", -0.4), ("mouth_corners", -0.7), ("mouth_crooked", 0.5), ("brow_lift", -0.7), ("brow_inner", -0.3), ("nose_width", -0.2), ("brow_ridge", 0.3),
            ("weight", 0.14), ("muscle", 0.32), ("neck_width", -0.5), ("adams_apple", 0.4), ("head_forward", 1.0), ("shoulder_roll", -1.0), ("upper_back", -1.0), ("hand_size", 0.3),
        ],
        shows: &["drained", "skin_color", "skin_hue", "skin_light", "tired", "eye_cloudy", "eye_bloodshot", "eye_yellow", "cheek_hollow", "cheeks", "cheekbones", "wrinkles", "head_forward", "shoulder_roll", "neck_width"],
        // Fresh or long dead, of any colour people had and any that is left of it.
        varies: &[
            ("skin_hue", &[28.0, 46.0, 62.0, 78.0, 205.0, 222.0]), ("skin_color", &[0.25, 0.7]), ("skin_vivid", &[0.14, 0.44]), ("skin_light", &[-0.7, -0.08]), ("drained", &[0.55, 1.0]),
            ("eye_cloudy", &[0.0, 0.5, 1.0]), ("eye_bloodshot", &[0.2, 1.0]), ("eye_yellow", &[0.1, 1.0]), ("iris", &[-0.8, 0.1]), ("lid_heavy", &[0.35, 1.0]), ("lid_uneven", &[-0.8, 0.8]), ("mouth_crooked", &[-0.9, 0.9]), ("brow_lift", &[-1.0, -0.2]), ("brow_inner", &[-0.8, 0.4]), ("tired", &[0.5, 1.0]),
            ("cheek_hollow", &[-1.0, 0.0]), ("cheeks", &[-1.0, 0.1]), ("cheekbones", &[0.1, 1.0]), ("temple_width", &[-1.0, 0.2]), ("wrinkles", &[0.3, 1.0]), ("moles", &[0.2, 1.0]),
            ("upper_lip", &[-1.0, 0.2]), ("lower_lip", &[-0.9, 0.3]), ("mouth_corners", &[-1.0, 0.0]), ("nose_width", &[-0.8, 0.8]), ("brow_ridge", &[0.0, 1.0]),
            ("weight", &[0.04, 0.5]), ("muscle", &[0.15, 0.55]), ("head_forward", &[0.2, 1.0]), ("shoulder_roll", &[-1.0, 0.1]), ("upper_back", &[-1.0, 0.1]),
            ("nose_length", &[-0.7, 0.8]), ("nose_hump", &[-0.5, 0.9]), ("nose_bridge", &[-0.7, 0.7]), ("jaw_width", &[-0.8, 0.9]), ("chin_length", &[-0.7, 0.9]), ("head_width", &[-0.7, 0.7]), ("mouth_width", &[-0.6, 0.8]), ("eye_tilt", &[-0.8, 0.6]), ("eye_spacing", &[-0.5, 0.6]),
        ],
    },
];

pub fn kind(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id.eq_ignore_ascii_case(name) || k.name.eq_ignore_ascii_case(name))
}

/// What kind of thing a slider sets, which half of makes no sense: a hue, or the shape of horns
/// where there were none. It is as the type has it as soon as there is any of the type.
fn is_whole(id: &str) -> bool {
    id.ends_with("_hue") || matches!(id, "skin_vivid" | "tusk_stain") || (id.starts_with("horn_") || id.starts_with("tusk_") || id.starts_with("tail_")) && !matches!(id, "horn_long" | "horn_middle" | "tusk_long" | "tail_long")
}

/// The type a character was made from: a note in its file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Typed {
    pub name: String,
    /// How much of it: 0 none, 1 all.
    pub much: f32,
    /// Where it puts sliders, and where each was before.
    sets: BTreeMap<String, f32>,
    was: BTreeMap<String, f32>,
}

impl Typed {
    /// Where it has a slider, with this much of it.
    fn at(&self, id: &str, much: f32) -> f32 {
        let from = self.was.get(id).copied().or(Settings::default().get(id)).unwrap_or(0.0);
        let Some(to) = self.sets.get(id) else { return from };
        match much {
            m if m <= 0.0 => from,
            m if m >= 1.0 || is_whole(id) => *to,
            // Someone a little ill looks it.
            m if matches!(id, "drained" | "tired" | "eye_bloodshot") => from + (to - from) * m.sqrt(),
            m => from + (to - from) * m,
        }
    }

    /// Whether it is it that put this slider where it is.
    pub fn has(&self, s: &Settings, id: &str) -> bool {
        self.sets.contains_key(id) && (s.of(id) - self.at(id, self.much)).abs() < 1e-3
    }

    /// The sliders it sets; one a later Wundur has is passed over.
    pub fn sets(&self) -> impl Iterator<Item = &'static str> {
        self.sets.keys().filter_map(|id| Some(slider(id)?.id))
    }
}

/// A type's name and where it puts sliders, whoever made it.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub name: String,
    sets: BTreeMap<&'static str, f32>,
}

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    settings: BTreeMap<String, f32>,
}

/// What a type leaves to each character: how they are drawn, their sex and age, their hair.
fn is_theirs(id: &str) -> bool {
    let hair = ["beard", "grey_"].iter().any(|p| id.starts_with(p)) || slider(id).is_some_and(|s| s.group == "Undercut" || s.group.starts_with("Hair "));
    // The shapes of a body are the type's, though a look can have them too.
    let drawn = slider(id).is_some_and(is_style) && !id.starts_with("toon_");
    hair || drawn || id.starts_with("gnm") || matches!(id, "masculine" | "age" | "mannequin")
}

impl Recipe {
    pub fn of(k: &Kind) -> Recipe {
        Recipe { name: k.name.into(), sets: k.sets.iter().filter_map(|(id, v)| Some((slider(id)?.id, *v))).collect() }
    }

    /// Whoever this is, as a type: all that isn't average and isn't left to each.
    pub fn from(name: &str, s: &Settings) -> Recipe {
        Recipe { name: name.into(), sets: SLIDERS.iter().filter(|x| !is_theirs(x.id) && (s.of(x.id) - x.usual).abs() > 1e-4).map(|x| (x.id, s.of(x.id))).collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }

    /// The sliders to show for it: those it moves furthest, the furthest first.
    pub fn shows(&self) -> Vec<&'static str> {
        foremost(self.sets.iter().map(|(id, v)| (*id, *v)))
    }

    /// Its name is its file's, `name`.
    pub fn parse(name: &str, text: &str) -> Result<Recipe, String> {
        let f: File = serde_json::from_str(text).map_err(|e| format!("it isn't a type: {e}"))?;
        if f.format != FORMAT {
            return Err("it isn't a type".into());
        }
        // One a later Wundur has is passed over.
        let sets = f.settings.iter().filter_map(|(id, v)| { let s = slider(id).filter(|s| !is_theirs(s.id))?; v.is_finite().then(|| (s.id, v.clamp(s.min, s.max))) }).collect();
        Ok(Recipe { name: name.into(), sets })
    }

    pub fn read(path: &Path) -> Result<Recipe, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let name = if is_type(path) { &name[..name.len() - ENDS.len()] } else { &name };
        Recipe::parse(name, &std::fs::read_to_string(path).map_err(|e| e.to_string())?)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let f = File { format: FORMAT.into(), version: 1, settings: self.sets.iter().map(|(k, v)| (k.to_string(), *v)).collect() };
        std::fs::write(path, serde_json::to_string_pretty(&f).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())
    }
}

fn foremost(sets: impl Iterator<Item = (&'static str, f32)>) -> Vec<&'static str> {
    let far = |id: &str, v: f32| slider(id).map_or(0.0, |s| (v - s.usual).abs() / (s.max - s.min).max(1e-6) * if s.min < 0.0 { 2.0 } else { 1.0 });
    let mut all: Vec<_> = sets.map(|(id, v)| (id, far(id, v))).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.into_iter().map(|x| x.0).filter(|id| !ALWAYS.contains(id)).take(15).collect()
}

/// Whether `path` is a type's file.
pub fn is_type(path: &Path) -> bool {
    path.file_name().is_some_and(|n| { let n = n.to_string_lossy().to_lowercase(); n.len() > ENDS.len() && n.ends_with(ENDS) })
}

/// A way to draw anyone: sliders of style alone. What it doesn't name is as usual, but for the
/// shapes a type gives, which are whose they are.
pub struct Style {
    pub id: &'static str,
    pub name: &'static str,
    sets: &'static [(&'static str, f32)],
}

/// The drawn face the styles of ink have in common.
const DRAWN: [(&str, f32); 14] = [
    ("paint_all", 1.0), ("paint_lids", 0.4), ("paint_crease", 0.7), ("paint_lash", 0.5), ("paint_nose_light", 0.6), ("paint_nose_shade", 0.5), ("paint_nostrils", 0.6), ("paint_lips", 0.3),
    ("paint_upper_lip", 0.5), ("paint_lip_line", 0.6), ("paint_lip_shadow", 0.6), ("paint_brush", 0.6), ("paint_body", 0.7), ("soft_face", 0.7),
];

pub const STYLES: [Style; 6] = [
    Style { id: "realistic", name: "Realistic", sets: &[] },
    Style {
        id: "painted",
        name: "Painted",
        sets: &[
            ("painted", 1.0), ("painted_clothes", 0.9), ("bold", 0.35), ("soft_face", 0.6), ("paint_all", 0.8), ("paint_lids", 0.4), ("paint_crease", 0.6), ("paint_lash", 0.5), ("paint_nose_light", 0.7), ("paint_nose_shade", 0.5),
            ("paint_nostrils", 0.5), ("paint_lips", 0.35), ("paint_upper_lip", 0.5), ("paint_lip_light", 0.6), ("paint_rosy", 0.5), ("paint_golden", 0.4), ("paint_brow_shade", 0.5), ("paint_cheek_shade", 0.6), ("paint_jaw_shade", 0.5), ("paint_brush", 0.9), ("paint_body", 0.8), ("eye_light", 0.7),
        ],
    },
    Style {
        id: "comic",
        name: "Comic",
        sets: &[
            ("painted", 0.85), ("painted_clothes", 0.8), ("ink", 1.0), ("outline", 0.5), ("bold", 0.6), ("crease_ink", 0.8), ("hair_ink", 0.7), ("hair_ink_width", 0.3), ("paint_crisp", 1.0), ("paint_lines", 1.0), ("paint_hatch", 0.0), ("paint_patches", 0.4), ("paint_marks", 0.3),
            ("paint_brow_shade", 1.0), ("paint_cheek_shade", 1.0), ("paint_jaw_shade", 1.0), ("eye_light", 0.8),
        ],
    },
    // As the characters of a dark thriller are drawn: ink kept thin, light in patches.
    Style {
        id: "noir",
        name: "Noir",
        sets: &[
            ("painted", 0.9), ("painted_clothes", 0.9), ("ink", 1.0), ("outline", 0.4), ("bold", 1.0), ("crease_ink", 0.5), ("hair_ink", 0.4), ("hair_ink_width", 0.3), ("paint_crisp", 0.8), ("paint_lines", 0.25), ("paint_patches", 0.7), ("paint_marks", 0.5), ("paint_hatch", 0.0),
            ("paint_brow_shade", 1.0), ("paint_cheek_shade", 1.0), ("paint_jaw_shade", 1.0), ("paint_hair_shade", 1.0), ("eye_light", 0.4),
        ],
    },
    // Soft and round with large eyes, lit as a film is.
    Style {
        id: "film",
        name: "Animated film",
        sets: &[
            ("toon_posture", 0.8), ("stylized", 1.0), ("painted", 1.0), ("painted_clothes", 1.0), ("soft_face", 1.0), ("toon_eyes", 0.6), ("toon_round", 0.35), ("toon_iris", 0.45), ("toon_lashes", 0.7), ("toon_brows", 0.5),
            ("toon_face", 0.5), ("toon_corner", -0.6), ("toon_plain", 0.45), ("toon_mouth", 0.2), ("toon_nose", 0.2), ("toon_head", 0.9), ("toon_neck", 0.5), ("toon_hands", 0.5), ("toon_figure", 0.6),
            ("toon_hair", 0.8), ("toon_build", -0.1), ("toon_shoulders", -0.3), ("toon_taper", 0.9), ("toon_flat", 0.8), ("toon_cloth", 0.9), ("toon_stubble", 1.0), ("toon_light", 0.15), ("paint_all", 0.8),
            ("paint_rosy", 1.0), ("paint_lips", 0.8), ("paint_nose_light", 0.4), ("paint_nose_shade", 0.6), ("paint_lip_shadow", 0.4), ("paint_golden", 0.15), ("paint_body", 0.6), ("eye_light", 1.0), ("eye_light_size", 0.8), ("toon_proportions", 0.55), ("toon_likeness", 0.6), ("toon_lines", 1.0),
        ],
    },
    // Flat colour in bold lines, square and broad, with small irises in white eyes.
    Style {
        id: "saturday",
        name: "Saturday cartoon",
        sets: &[
            ("toon_posture", 0.8), ("stylized", 1.0), ("painted", 1.0), ("painted_clothes", 0.7), ("ink", 0.6), ("outline", 1.0), ("soft_face", 1.0), ("toon_eyes", 0.65), ("toon_round", 0.25), ("toon_iris", -0.45),
            ("toon_lashes", 1.0), ("toon_brows", 1.0), ("toon_face", 0.15), ("toon_corner", 1.0), ("toon_plain", 0.6), ("toon_mouth", -0.15), ("toon_nose", 0.6), ("toon_head", 1.0), ("toon_neck", 0.6),
            ("toon_hands", 1.0), ("toon_shoulders", 0.4), ("toon_build", 0.15), ("toon_figure", 0.8), ("toon_hair", 1.0), ("toon_taper", 1.0), ("toon_flat", 1.0), ("toon_cloth", 1.0), ("toon_stubble", 1.0),
            ("toon_light", 1.0), ("paint_all", 1.0), ("paint_crisp", 1.0), ("paint_jaw_shade", 1.0), ("paint_lip_line", 1.0), ("paint_nose_shade", 0.8), ("paint_lips", 0.7), ("paint_lip_shadow", 0.6), ("eye_light", 1.0),
            ("eye_light_size", 0.2), ("toon_proportions", 1.0), ("toon_likeness", 0.8), ("toon_lines", 1.0), ("paint_upper_lip", 0.5),
        ],
    },
];

/// A style by its id or name. "Cartoon" was one before there were two of them.
pub fn style(name: &str) -> Option<&'static Style> {
    let name = if name.eq_ignore_ascii_case("cartoon") { "film" } else { name };
    STYLES.iter().find(|k| k.id.eq_ignore_ascii_case(name) || k.name.eq_ignore_ascii_case(name))
}

/// What a drawn style takes away from skin and brows, and the realistic one leaves.
const REAL: [&str; 2] = ["pores", "brow_soft"];

impl Style {
    pub fn look(&self) -> WorldLook {
        let mut look = WorldLook::of(&Settings::default());
        if matches!(self.id, "comic" | "noir") {
            for (id, v) in &DRAWN {
                look.set(id, Some(*v));
            }
        }
        for (id, v) in self.sets {
            look.set(id, Some(*v));
        }
        look
    }
}

impl CharacterDoc {
    /// The same one drawn as a look has it. The shapes their type gives them are who they are,
    /// and stay.
    pub fn drawn(&self, look: &WorldLook) -> CharacterDoc {
        let mut settings = look.on(self.settings);
        for id in self.kind.iter().flat_map(|k| k.sets()) {
            settings.set(id, self.settings.of(id));
        }
        CharacterDoc { settings, ..self.clone() }
    }

    /// The same one in a style that comes with Wundur: a look, and brows that go with it. Those
    /// chosen otherwise than the two everyone starts with stay.
    pub fn styled(&self, to: &Style) -> CharacterDoc {
        let mut out = self.drawn(&to.look());
        // Real skin and brows are part of whoever is new, and drawn styles are without: they keep
        // their own, or have them again.
        if to.id == "realistic" && self.settings.of("natural_joints") > 0.0 {
            for id in REAL {
                let own = self.settings.of(id);
                out.settings.set(id, if own > 0.0 { own } else { crate::bodies::fresh().of(id) });
            }
        }
        let (plain, inked) = ("eyebrow001", "base_brows");
        let want = if matches!(to.id, "realistic" | "painted") { plain } else { inked };
        if let Some(w) = self.wear.get("brows").filter(|w| w.id != want && [plain, inked].contains(&w.id.as_str())) {
            out.wear.put("brows", Some(want));
            out.wear.paint("brows", w.color.or(self.wear.get("hair").and_then(|h| h.color)));
        }
        out
    }

    /// Whether they are drawn in a style.
    pub fn is_styled(&self, to: &Style) -> bool {
        let mut drawn = self.drawn(&to.look()).settings;
        if to.id == "realistic" {
            REAL.into_iter().for_each(|id| { drawn.set(id, self.settings.of(id)); });
        }
        drawn == self.settings
    }

    /// Of no type: every slider the type set is where it was before.
    fn untyped(&self) -> CharacterDoc {
        let mut out = CharacterDoc { kind: None, ..self.clone() };
        for (id, v) in self.kind.iter().flat_map(|k| &k.was) {
            out.settings.set(id, *v);
        }
        out
    }

    /// Made this type, so much of it, instead of the one they are. Nothing else changes.
    pub fn typed(&self, to: &Recipe, much: f32) -> CharacterDoc {
        let mut out = self.untyped();
        if to.is_empty() {
            return out;
        }
        let was = to.sets.keys().map(|id| (id.to_string(), out.settings.of(id))).collect();
        let typed = Typed { name: to.name.clone(), much: much.clamp(0.0, 1.0), sets: to.sets.iter().map(|(k, v)| (k.to_string(), *v)).collect(), was };
        for id in to.sets.keys() {
            out.settings.set(id, typed.at(id, typed.much));
        }
        out.kind = Some(typed);
        out
    }

    /// More or less of their type. What was moved by hand since stays.
    pub fn with_much(&self, much: f32) -> CharacterDoc {
        let mut out = self.clone();
        if let Some(k) = &mut out.kind {
            let much = if much.is_finite() { much.clamp(0.0, 1.0) } else { 1.0 };
            for id in k.sets().filter(|id| k.has(&self.settings, id)) {
                out.settings.set(id, k.at(id, much));
            }
            k.much = much;
        }
        out
    }

    /// The sliders that matter most for whoever this is, and aren't always shown.
    pub fn foremost(&self) -> Vec<&'static str> {
        match &self.kind {
            None => KINDS[0].shows.to_vec(),
            Some(k) => match kind(&k.name) {
                Some(k) => k.shows.to_vec(),
                None => foremost(k.sets.iter().filter_map(|(id, v)| Some((slider(id)?.id, *v)))),
            },
        }
    }

    /// Sliders off average that neither the type nor how they are drawn accounts for, of those
    /// not in `shown`.
    pub fn moved_besides(&self, shown: &[&str]) -> Vec<&'static str> {
        let style = STYLES.iter().find(|s| self.is_styled(s)).map(|s| s.look().on(Settings::default()));
        // What everybody new has, and a ready-made body, say nothing about this one.
        let (usual, fresh) = (Settings::default(), crate::bodies::fresh());
        let body = crate::bodies::of(&self.settings).is_some();
        SLIDERS.iter().filter(|s| s.is_for(self.settings.is_googles())).map(|s| s.id)
            .filter(|id| !shown.contains(id) && !id.starts_with("gnm") && [usual, fresh].iter().all(|u| (self.settings.of(id) - u.of(id)).abs() > 1e-4))
            .filter(|id| !(body && crate::bodies::PLACES.contains(id)))
            .filter(|id| !self.kind.as_ref().is_some_and(|k| k.has(&self.settings, id)))
            .filter(|id| style.is_none_or(|s| (s.of(id) - self.settings.of(id)).abs() > 1e-4))
            .collect()
    }

    /// Someone else of the same type and sex, drawn and dressed the same: another face, build,
    /// age, hair and colouring. One `seed` is always the same person.
    pub fn another(&self, seed: u64) -> CharacterDoc {
        let mut r = Rolls(seed ^ 0x9e37_79b9_7f4a_7c15);
        let much = self.kind.as_ref().map_or(1.0, |k| k.much);
        let mut out = CharacterDoc { kind: None, picture: None, tattoos: vec![], settings: Settings::default(), ..self.clone() };
        // How they are drawn, but for shapes the type has given, which come with it again.
        let drawn = WorldLook::of(&self.untyped().settings);
        out.settings = drawn.on(out.settings.on_model_of(&self.settings));
        let man = self.settings.of("masculine");
        for id in ["masculine", "mannequin", "bust", "firmness", "neckline_shape", "neckline_height", "natural_joints", "natural_build", "skin_even", "skin_natural", "skin_deep", "pores", "eye_wet", "brow_hairs", "brow_taper", "brow_soft", "cut_real", "cut_detail"] {
            out.settings.set(id, self.settings.of(id));
        }
        // From one or two parts of the world.
        let parts = ["african", "asian", "caucasian"];
        let (a, b, mix) = (r.pick(3), r.pick(3), if r.next() < 0.6 { 0.0 } else { r.next() * 0.5 });
        for p in parts {
            out.settings.set(p, 0.0);
        }
        out.settings.set(parts[b], mix);
        out.settings.set(parts[a], if a == b { 1.0 } else { 1.0 - mix });
        out.settings.set("tone", 1.0 + 0.16 * r.bell());
        out.settings.set("skin_warmth", 0.5 * r.bell());
        let age = 20.0 + 42.0 * r.next() * r.next().max(0.35);
        out.settings.set("age", age.round());
        out.settings.set("line_pattern", (age * 977.0 % 100.0).round());
        for (id, spread) in [("height", 0.12), ("muscle", 0.2), ("weight", 0.18), ("proportions", 0.15)] {
            out.settings.set(id, 0.5 + spread * r.bell());
        }
        for id in ["waist", "hips", "shoulders", "arms", "thighs", "legs", "neck_length", "neck_width"] {
            out.settings.set(id, 0.3 * r.bell());
        }
        // One of the ready-made bodies, not quite as it comes.
        if self.settings.of("natural_build") >= 1.0 {
            let was = out.settings;
            out.settings = crate::bodies::FIGURES[r.pick(crate::bodies::FIGURES.len())].on(was);
            for id in ["muscle", "weight", "waist", "hips", "shoulders", "arms", "thighs", "legs", "neck_length", "neck_width"] {
                let usual = slider(id).map_or(0.0, |s| s.usual);
                out.settings.set(id, out.settings.of(id) + 0.3 * (was.of(id) - usual));
            }
        }
        for id in FACE {
            out.settings.set(id, 0.45 * r.bell());
        }
        out.settings.set("freckles", if r.next() < 0.2 { 0.3 + 0.5 * r.next() } else { 0.0 });
        if man > 0.5 && r.next() < 0.5 {
            out.settings.set("beard", 0.15 + 0.8 * r.next());
        }
        // Nobody bald gets hair, and a cut is one of those for their sex.
        if self.wear.get("hair").is_some() {
            let cuts: &[&str] = if man > 0.5 { &["base_crop", "base_side_part", "short01", "short02", "short04"] } else { &["base_bob", "base_waves", "short04", "ponytail01", "long01", "braid01"] };
            // Whoever is new has one of the ready-made cuts, curls more often where people have them.
            if self.settings.of("natural_build") >= 1.0 && self.settings.of("cut_real") > 0.0 {
                let cuts: &[&str] = match (man > 0.5, parts[a]) {
                    (true, "african") => &["curly-fade", "fade", "buzz", "afro"],
                    (true, _) => &["crop", "fade", "side-part", "slick", "swept", "buzz"],
                    (false, "african") => &["afro", "short-curls", "long-curls", "curly-bob", "long"],
                    _ => &["bob", "fringe", "long", "waves", "curly-bob", "long-curls", "undercut"],
                };
                out = crate::people::haircut(cuts[r.pick(cuts.len())]).map_or(out.clone(), |c| c.on(&out));
            } else {
            let cuts: Vec<_> = cuts.iter().filter(|c| crate::wear::item("hair", c).is_some_and(|i| !i.needs_credit())).collect();
            out.wear.put("hair", Some(cuts[r.pick(cuts.len())]));
            }
            const HAIR: [[u8; 3]; 8] = [[24, 20, 20], [34, 26, 22], [45, 31, 24], [74, 48, 33], [110, 72, 46], [148, 104, 66], [190, 150, 98], [140, 62, 30]];
            let fair = if parts[a] == "caucasian" { HAIR.len() } else { 3 };
            out.wear.paint("hair", Some(Color(HAIR[r.pick(fair)])));
        }
        out.settings.set("hair_grey", ((age - 42.0) / 30.0).max(0.0) * r.next());
        if let Some(k) = &self.kind {
            let varies = kind(&k.name).map_or(&[][..], |k| k.varies);
            let mut own = |id: &str| {
                let of = varies.iter().find(|v| v.0 == id)?.1;
                Some(if id.ends_with("_hue") {
                    (of[r.pick(of.len())] + 8.0 * r.bell()).rem_euclid(360.0)
                } else {
                    let i = r.pick(of.len() - 1);
                    of[i] + (of[i + 1] - of[i]) * r.next()
                })
            };
            let own: BTreeMap<&str, f32> = varies.iter().filter_map(|(id, _)| Some((*id, own(id)?))).collect();
            // What the type itself doesn't set is this one's face.
            own.iter().filter(|x| !k.sets.contains_key(*x.0)).for_each(|(id, v)| { out.settings.set(id, *v); });
            // No two of a type have it quite alike.
            let sets = k.sets.iter().filter_map(|(id, v)| {
                let s = slider(id)?;
                if let Some(v) = own.get(s.id) {
                    return Some((s.id, v.clamp(s.min, s.max)));
                }
                let to = if id.ends_with("_hue") { (v + 14.0 * r.bell()).rem_euclid(360.0) } else { s.usual + (v - s.usual) * (1.0 + 0.25 * r.bell()) };
                // One is darker, another paler.
                let to = if s.id == "skin_light" { to + 0.25 * r.bell() } else { to };
                Some((s.id, to.clamp(s.min, s.max)))
            });
            out = out.typed(&Recipe { name: k.name.clone(), sets: sets.collect() }, much);
        }
        out
    }
}

/// The sliders of a face that differ from one person to the next.
const FACE: [&str; 27] = [
    "oval", "round", "head_width", "temple_width", "eye_spacing", "eye_size", "eye_open", "eye_tilt", "eye_inner", "lid_heavy", "brow_thick", "brow_arch", "nose_width", "nose_length", "nose_tip", "nose_bridge", "nose_hump", "mouth_width", "mouth_corners", "upper_lip", "lower_lip", "cheekbones", "cheeks", "jaw", "jaw_width",
    "chin_length", "chin_width",
];

/// Small random numbers, the same for the same seed.
struct Rolls(u64);

impl Rolls {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn pick(&mut self, of: usize) -> usize {
        ((self.next() * of as f32) as usize).min(of.saturating_sub(1))
    }

    /// From -1 to 1, mostly near 0.
    fn bell(&mut self) -> f32 {
        (self.next() + self.next() + self.next()) * 2.0 / 3.0 - 1.0
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn ada() -> CharacterDoc {
        CharacterDoc { settings: Settings::default().with("age", 61.0).with("muscle", 0.3).with("nose_width", -0.2).with("skin_hue", 200.0), ..Default::default() }
    }

    /// Whoever it is, drawn in one of the styles.
    pub(crate) fn cartoon(name: &str, s: Settings) -> Settings {
        style(name).unwrap().look().on(s)
    }

    #[test]
    fn what_types_and_styles_name_is_there() {
        for k in &KINDS {
            for (id, v) in k.sets {
                let s = slider(id).unwrap_or_else(|| panic!("{} {id}", k.name));
                assert!((s.min..=s.max).contains(v) && !is_theirs(id), "{} {id}", k.name);
            }
            for id in k.shows {
                assert!(slider(id).is_some() && !ALWAYS.contains(id), "{} {id}", k.name);
            }
            assert!(k.shows.len() <= 15);
        }
        for s in &STYLES {
            for (id, v) in s.sets.iter().chain(&DRAWN) {
                let x = slider(id).unwrap_or_else(|| panic!("{} {id}", s.name));
                assert!(is_style(x) && (x.min..=x.max).contains(v), "{} {id}", s.name);
            }
        }
        assert!(FACE.iter().chain(&ALWAYS).all(|id| slider(id).is_some()));
    }

    #[test]
    fn a_type_only_sets_sliders_and_leaves_as_it_came() {
        let ada = ada();
        let orc = Recipe::of(kind("orc").unwrap());
        let made = ada.typed(&orc, 1.0);
        for s in &SLIDERS {
            assert_eq!(made.settings.of(s.id), orc.sets.get(s.id).copied().unwrap_or(ada.settings.of(s.id)), "{}", s.id);
        }
        // Any other, or none, is as if there had been no orc.
        let elf = Recipe::of(kind("Elf").unwrap());
        assert_eq!(made.typed(&elf, 1.0), ada.typed(&elf, 1.0));
        assert_eq!(made.typed(&Recipe::of(&KINDS[0]), 1.0), ada);
        // And an elf can have horns.
        let mut horned = ada.typed(&elf, 1.0);
        horned.settings.set("horn_long", 0.5);
        assert_eq!(horned.with_much(0.3).settings.of("horn_long"), 0.5);
    }

    #[test]
    fn there_can_be_more_or_less_of_a_type() {
        let ada = ada();
        let full = ada.typed(&Recipe::of(kind("orc").unwrap()), 1.0);
        let hint = full.with_much(0.2);
        assert!((hint.settings.of("tusk_long") - 0.064).abs() < 1e-5 && (hint.settings.of("muscle") - 0.43).abs() < 1e-5);
        // A horde is of every colour, and one is always the same.
        let dead = ada.typed(&Recipe::of(kind("undead").unwrap()), 1.0);
        let all: Vec<_> = (0..40).map(|i| dead.another(i)).collect();
        assert_eq!(all[3], dead.another(3));
        let far = |id: &str| { let of = all.iter().map(|d| d.settings.of(id)); of.clone().fold(f32::MIN, f32::max) - of.fold(f32::MAX, f32::min) };
        assert!(far("skin_hue") > 150.0 && far("skin_light") > 0.45 && far("eye_cloudy") > 0.7 && far("cheek_hollow") > 0.7 && far("jaw_width") > 1.2);
        assert!(all.iter().all(|d| d.kind.as_ref().unwrap().has(&d.settings, "skin_hue") && !(95.0..195.0).contains(&d.settings.of("skin_hue"))));
        for k in &KINDS {
            assert!(k.varies.iter().all(|(id, of)| of.len() > 1 && slider(id).is_some_and(|s| of.iter().all(|v| (s.min..=s.max).contains(v)))), "{}", k.id);
        }
        // A little undead is plainly ill, and not yet anything else.
        let ill = ada.typed(&Recipe::of(kind("undead").unwrap()), 0.25).settings;
        assert!((ill.of("drained") - 0.5).abs() < 1e-5 && ill.of("eye_cloudy") < 0.25 && ill.of("skin_color") < 0.15);
        // A hint of green is green.
        assert_eq!((hint.settings.of("skin_hue"), hint.settings.of("tusk_thick")), (95.0, 0.6));
        assert_eq!(hint.with_much(0.0).settings, ada.settings);
        let back = hint.with_much(0.0).with_much(1.0);
        assert!(SLIDERS.iter().all(|s| (back.settings.of(s.id) - full.settings.of(s.id)).abs() < 1e-5));
        // What was moved by hand stays.
        let mut by_hand = full.clone();
        by_hand.settings.set("tusk_long", 0.9);
        assert_eq!(by_hand.with_much(0.1).settings.of("tusk_long"), 0.9);
        // Kept in the file.
        let read = CharacterDoc::parse(&serde_json::to_string(&hint).unwrap()).unwrap();
        assert_eq!(read, hint);
        assert!(!serde_json::to_string(&ada).unwrap().contains("\"type\""));
        // One from a later Wundur, with a slider there isn't yet.
        let later = CharacterDoc::parse(r#"{"format":"wundur-character","version":1,"type":{"name":"Orc","much":1,"sets":{"gills":1,"jaw":0.5},"was":{"gills":0,"jaw":0}},"settings":{"jaw":0.5}}"#).unwrap();
        assert_eq!(later.with_much(0.5).settings.of("jaw"), 0.25);
        assert_eq!(later.drawn(&style("comic").unwrap().look()).typed(&Recipe::of(&KINDS[0]), 1.0).settings.of("jaw"), 0.0);
        assert!(!later.foremost().is_empty() && later.another(3).kind.is_some());
    }

    #[test]
    fn a_style_leaves_who_they_are() {
        let orc = ada().typed(&Recipe::of(kind("orc").unwrap()), 1.0);
        let cartoon = orc.drawn(&style("cartoon").unwrap().look());
        assert_eq!((cartoon.settings.of("stylized"), cartoon.settings.of("toon_jaw"), cartoon.settings.of("age")), (1.0, -0.7, 61.0));
        assert_eq!(cartoon.drawn(&style("Realistic").unwrap().look()), orc);
        // Its brows go with it, unless others were chosen.
        let brows = |d: &CharacterDoc| d.wear.get("brows").map(|w| w.id).unwrap_or_default();
        // There were one of them once, and its name still works.
        assert_eq!(["Cartoon", "animated film", "Saturday cartoon"].map(|n| style(n).unwrap().id), ["film", "film", "saturday"]);
        let inked = orc.styled(style("cartoon").unwrap());
        assert_eq!((brows(&inked), brows(&inked.styled(style("painted").unwrap()))), ("base_brows".into(), "eyebrow001".into()));
        assert!(inked.is_styled(style("cartoon").unwrap()) && !inked.is_styled(style("comic").unwrap()));
        let own = CharacterDoc { wear: orc.wear.clone().with("brows", "eyebrow003"), ..orc.clone() };
        assert_eq!(brows(&own.styled(style("comic").unwrap())), "eyebrow003");
        // Only what the type and the style don't account for is told of.
        assert_eq!(cartoon.moved_besides(&ALWAYS), Vec::<&str>::new());
        assert_eq!(ada().moved_besides(&ALWAYS), ["nose_width", "skin_hue"]);
        // Nor of what the model they are on has nothing of.
        let gap = CharacterDoc { settings: ada().settings.with("teeth_gap", 0.5), ..ada() };
        assert_eq!(gap.moved_besides(&ALWAYS).len(), 3);
        let copy = CharacterDoc { settings: gap.settings.with("gnm", 1.0), ..gap };
        assert_eq!(copy.moved_besides(&ALWAYS), ["nose_width", "skin_hue"]);
    }

    #[test]
    fn anyone_can_be_a_type() {
        let s = ada().settings.with("horn_long", 0.7).with("outline", 0.5).with("hair_grey", 0.4).with("toon_jaw", -0.5).with("skin_color", 1.0);
        let mine = Recipe::from("Troll", &s);
        assert_eq!(mine.sets.keys().copied().collect::<Vec<_>>(), ["horn_long", "muscle", "nose_width", "skin_color", "skin_hue", "toon_jaw"]);
        let path = std::env::temp_dir().join(format!("Troll-{}{ENDS}", std::process::id()));
        mine.write(&path).unwrap();
        let read = Recipe::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read.sets, mine.sets);
        assert!(read.name.starts_with("Troll-") && !read.name.contains('.'));
        let bo = CharacterDoc::default().typed(&mine, 1.0);
        assert_eq!(bo.settings.of("horn_long"), 0.7);
        assert_eq!(bo.foremost()[0], "skin_color");
        assert!(Recipe::parse("x", r#"{"format":"wundur-look","version":1,"settings":{}}"#).is_err() && !is_type(Path::new(".type.json")));
    }

    /// Whoever is new is realistic, and is so again after having been drawn any other way.
    #[test]
    fn somebody_new_comes_back_from_every_style() {
        let new = crate::people::person("nora").unwrap().instead_of(&CharacterDoc::default());
        assert!(new.is_styled(style("realistic").unwrap()));
        for s in &STYLES[1..] {
            let drawn = new.styled(s);
            assert!(drawn.is_styled(s) && !drawn.is_styled(&STYLES[0]), "{}", s.id);
            assert!(drawn.styled(&STYLES[0]).settings == new.settings, "{}", s.id);
            // And somebody else comes drawn as whoever they take the place of.
            let other = crate::people::person("kofi").unwrap().instead_of(&drawn);
            assert!(other.is_styled(s) && crate::people::person("kofi").unwrap().is(&other), "{}", s.id);
        }
    }

    #[test]
    fn another_is_someone_else_of_the_same_type() {
        let orc = ada().typed(&Recipe::of(kind("orc").unwrap()), 0.8).drawn(&style("comic").unwrap().look());
        let (a, b) = (orc.another(1), orc.another(2));
        assert_eq!(a, orc.another(1));
        assert!(a.settings != b.settings && a.settings.of("oval") != b.settings.of("oval"));
        // They come from all over.
        let mut from = [0; 3];
        for seed in 0..300 {
            let h = CharacterDoc::default().another(seed).settings.heritage();
            from[(0..3).max_by(|a, b| h[*a].total_cmp(&h[*b])).unwrap()] += 1;
        }
        assert!(from.iter().all(|n| (70..130).contains(n)), "{from:?}");
        for x in [&a, &b] {
            let k = x.kind.as_ref().unwrap();
            assert_eq!((k.name.as_str(), k.much, x.settings.of("masculine")), ("Orc", 0.8, 0.0));
            assert_eq!(x.drawn(&style("comic").unwrap().look()), *x);
            assert!(x.settings.of("tusk_long") > 0.2 && x.settings.of("age") >= 20.0);
            assert_eq!(x.wear.get("top"), orc.wear.get("top"));
        }
    }
}
