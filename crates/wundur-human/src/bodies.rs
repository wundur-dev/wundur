//! Ready-made bodies: slim, average, athletic and so on, a woman's and a man's of each. A new
//! character starts as the average one.
//!
//! A body is nothing but places for sliders, as a type is ([`crate::kinds`]): one is recognised
//! by where they are, so nothing about it is kept in a character's file, and moving any of them
//! makes it that character's own.

use crate::doc::{Settings, slider};

/// A body to start from.
pub struct Figure {
    pub id: &'static str,
    pub name: &'static str,
    /// What it is, in a few words.
    pub says: &'static str,
    woman: &'static [(&'static str, f32)],
    man: &'static [(&'static str, f32)],
}

/// Every slider a body places: at its usual one where a body doesn't say.
pub const PLACES: [&str; 24] = [
    "muscle", "weight", "proportions", "bust", "firmness", "shoulders", "shoulder_slope", "waist", "hips", "seat", "back", "lats", "chest_muscle", "belly", "chest_depth",
    "arms", "forearms", "deltoids", "thighs", "calves", "legs", "neck_length", "neck_width", "upper_back",
];

pub const FIGURES: [Figure; 8] = [
    Figure {
        id: "slim",
        name: "Slim",
        says: "little fat and narrow",
        woman: &[("muscle", 0.45), ("weight", 0.2), ("proportions", 0.7), ("shoulders", -0.2), ("waist", -0.15), ("hips", 0.1), ("seat", 0.15), ("bust", 0.4), ("firmness", 0.65), ("neck_length", 0.2), ("neck_width", -0.15), ("upper_back", 0.15), ("arms", -0.1), ("shoulder_slope", 0.75)],
        man: &[("muscle", 0.48), ("weight", 0.2), ("proportions", 0.42), ("shoulders", -0.2), ("neck_length", 0.15), ("neck_width", -0.1), ("upper_back", 0.05), ("arms", -0.1), ("legs", 0.15), ("shoulder_slope", 0.6)],
    },
    Figure {
        id: "average",
        name: "Average",
        says: "what most people are",
        woman: &[("muscle", 0.5), ("weight", 0.55), ("proportions", 0.6), ("shoulders", -0.2), ("waist", -0.1), ("hips", 0.1), ("seat", 0.15), ("bust", 0.48), ("neck_length", 0.1), ("neck_width", -0.1), ("firmness", 0.55), ("upper_back", 0.15), ("legs", 0.05), ("shoulder_slope", 0.75)],
        man: &[("muscle", 0.52), ("weight", 0.56), ("proportions", 0.5), ("shoulders", -0.1), ("waist", 0.0), ("chest_muscle", 0.1), ("neck_length", 0.05), ("upper_back", 0.1), ("seat", 0.1), ("legs", 0.1), ("shoulder_slope", 0.6)],
    },
    Figure {
        id: "athletic",
        name: "Athletic",
        says: "trained and lean",
        woman: &[("muscle", 0.72), ("weight", 0.38), ("proportions", 0.75), ("shoulders", 0.0), ("waist", -0.2), ("hips", 0.05), ("seat", 0.4), ("bust", 0.4), ("firmness", 0.75), ("neck_length", 0.1), ("neck_width", -0.05), ("upper_back", 0.3), ("thighs", 0.15), ("calves", 0.1), ("back", 0.1), ("shoulder_slope", 0.75)],
        man: &[("muscle", 0.75), ("weight", 0.4), ("proportions", 0.62), ("shoulders", 0.05), ("waist", -0.1), ("chest_muscle", 0.3), ("back", 0.15), ("neck_length", 0.05), ("upper_back", 0.25), ("seat", 0.25), ("calves", 0.05), ("legs", 0.1), ("shoulder_slope", 0.6)],
    },
    Figure {
        id: "strong",
        name: "Strong",
        says: "a lot of muscle",
        woman: &[("muscle", 0.95), ("weight", 0.45), ("proportions", 0.7), ("shoulders", 0.1), ("waist", -0.15), ("hips", 0.1), ("seat", 0.5), ("bust", 0.45), ("firmness", 0.75), ("neck_width", 0.0), ("upper_back", 0.3), ("thighs", 0.3), ("calves", 0.15), ("back", 0.25), ("deltoids", 0.15), ("lats", 0.2), ("forearms", -0.35), ("shoulder_slope", 0.75)],
        man: &[("muscle", 1.0), ("weight", 0.48), ("proportions", 0.7), ("shoulders", 0.2), ("waist", -0.15), ("chest_muscle", 0.45), ("lats", 0.3), ("back", 0.3), ("neck_length", 0.1), ("upper_back", 0.25), ("seat", 0.3), ("thighs", 0.15), ("deltoids", 0.15), ("legs", 0.1), ("shoulder_slope", 0.6)],
    },
    Figure {
        id: "curvy",
        name: "Curvy",
        says: "a waist and full hips",
        woman: &[("muscle", 0.45), ("weight", 0.62), ("proportions", 0.7), ("shoulders", -0.15), ("waist", -0.45), ("hips", 0.45), ("seat", 0.5), ("bust", 0.72), ("firmness", 0.6), ("neck_length", 0.1), ("neck_width", -0.15), ("upper_back", 0.2), ("thighs", 0.15), ("shoulder_slope", 0.75)],
        man: &[("muscle", 0.42), ("weight", 0.64), ("proportions", 0.42), ("shoulders", -0.15), ("hips", 0.3), ("seat", 0.35), ("upper_back", 0.0), ("legs", 0.05), ("shoulder_slope", 0.6)],
    },
    Figure {
        id: "broad",
        name: "Broad",
        says: "wide shoulders and a solid build",
        woman: &[("muscle", 0.65), ("weight", 0.58), ("proportions", 0.65), ("shoulders", 0.4), ("waist", 0.05), ("hips", -0.05), ("seat", 0.2), ("bust", 0.5), ("firmness", 0.6), ("upper_back", 0.25), ("back", 0.2), ("deltoids", 0.1), ("shoulder_slope", 0.75)],
        man: &[("muscle", 0.7), ("weight", 0.62), ("proportions", 0.6), ("shoulders", 0.4), ("chest_muscle", 0.3), ("back", 0.3), ("lats", 0.2), ("neck_width", 0.1), ("upper_back", 0.15), ("deltoids", 0.2), ("seat", 0.15), ("legs", 0.05), ("shoulder_slope", 0.6)],
    },
    Figure {
        id: "full",
        name: "Full",
        says: "soft, with some weight",
        woman: &[("muscle", 0.42), ("weight", 0.76), ("proportions", 0.55), ("shoulders", -0.1), ("waist", -0.12), ("hips", 0.2), ("seat", 0.3), ("bust", 0.65), ("firmness", 0.5), ("neck_width", -0.1), ("upper_back", 0.05), ("arms", -0.15), ("shoulder_slope", 0.75)],
        man: &[("muscle", 0.45), ("weight", 0.76), ("proportions", 0.42), ("shoulders", -0.05), ("belly", 0.15), ("upper_back", -0.05), ("seat", 0.1), ("shoulder_slope", 0.6)],
    },
    Figure {
        id: "heavy",
        name: "Heavy",
        says: "a lot of weight",
        woman: &[("muscle", 0.4), ("weight", 0.96), ("proportions", 0.45), ("shoulders", -0.05), ("waist", 0.0), ("hips", 0.2), ("seat", 0.35), ("bust", 0.7), ("firmness", 0.4), ("neck_width", -0.1), ("arms", -0.2), ("shoulder_slope", 0.75)],
        man: &[("muscle", 0.45), ("weight", 0.97), ("proportions", 0.4), ("shoulders", 0.05), ("belly", 0.25), ("seat", 0.15), ("shoulder_slope", 0.6)],
    },
];

pub fn figure(name: &str) -> Option<&'static Figure> {
    FIGURES.iter().find(|f| f.id.eq_ignore_ascii_case(name) || f.name.eq_ignore_ascii_case(name))
}

impl Figure {
    /// Where it has a slider on somebody so masculine.
    fn at(&self, id: &str, masculine: f32) -> f32 {
        let usual = slider(id).map_or(0.0, |s| s.usual);
        let of = |sets: &[(&str, f32)]| sets.iter().find(|x| x.0 == id).map_or(usual, |x| x.1);
        let (a, b) = (of(self.woman), of(self.man));
        a + (b - a) * masculine
    }

    /// The same person with this body. Their face, skin, age and height stay.
    pub fn on(&self, mut s: Settings) -> Settings {
        let man = s.of("masculine");
        for id in PLACES {
            s.set(id, self.at(id, man));
        }
        s.set("natural_build", 1.0);
        s
    }

    /// Whether this is their body, with nothing of it moved.
    pub fn is(&self, s: &Settings) -> bool {
        s.of("natural_build") >= 1.0 && PLACES.iter().all(|id| (s.of(id) - self.at(id, s.of("masculine"))).abs() < 2e-3)
    }
}

/// Whose body this is, if it is one of them.
pub fn of(s: &Settings) -> Option<&'static Figure> {
    FIGURES.iter().find(|f| f.is(s))
}

/// `now` after somebody was made more or less masculine: whoever had one of these bodies has it
/// still, a man's instead of a woman's.
pub fn follow(was: &Settings, now: Settings) -> Settings {
    match of(was) {
        Some(f) if was.of("masculine") != now.of("masculine") => f.on(now),
        _ => now,
    }
}

/// What somebody new has: a body whose joints bend as one's own do, skin that light goes into, wet
/// eyes, brows of hairs, and hair of strands. In a style that isn't real these do nothing.
const FRESH: [(&str, f32); 21] = [
    ("natural_joints", 1.0), ("height", 0.55), ("skin_even", 0.9), ("skin_natural", 0.6), ("skin_deep", 1.0), ("pores", 0.4), ("eye_wet", 1.0), ("brow_hairs", 1.0), ("brow_taper", 0.4), ("brow_soft", 0.3),
    ("cut_real", 1.0), ("cut_detail", 0.5), ("cut_volume", 0.35), ("cut_lift", 0.2), ("cut_uneven", 0.25), ("cut_strays", 0.25), ("cut_wave", 0.1),
    ("natural_age", 1.0), ("collarbones", 0.6), ("neck_cords", 0.45), ("neck_hollows", 0.55),
];

/// What somebody new starts from. It is written down in their file: one that doesn't say is as it
/// always was.
pub fn fresh() -> Settings {
    let mut s = Settings::default();
    for (id, v) in FRESH {
        s.set(id, v);
    }
    FIGURES[1].on(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::CharacterDoc;

    #[test]
    fn every_body_places_only_what_all_of_them_do() {
        for f in &FIGURES {
            for (id, v) in f.woman.iter().chain(f.man) {
                let s = slider(id).unwrap_or_else(|| panic!("{}: no slider {id}", f.id));
                assert!(PLACES.contains(id) && (s.min..=s.max).contains(v), "{}: {id} at {v}", f.id);
            }
            for man in [0.0, 0.5, 1.0] {
                let s = f.on(fresh().with("masculine", man));
                assert_eq!(of(&s).map(|f| f.id), Some(f.id));
                // None is held back as too far for a person.
                let held = crate::body::limited(&s).held;
                assert!(held.is_empty(), "{} at {man}: {held:?}", f.id);
            }
        }
    }

    #[test]
    fn a_body_goes_with_the_sex_until_it_is_ones_own() {
        let ada = figure("athletic").unwrap().on(fresh());
        let bo = follow(&ada, ada.with("masculine", 1.0));
        assert_eq!(of(&bo).unwrap().id, "athletic");
        assert_ne!(bo.of("shoulders"), ada.of("shoulders"));
        // Moved by hand, it stays.
        let own = ada.with("waist", 0.5);
        assert!(of(&own).is_none());
        assert_eq!(follow(&own, own.with("masculine", 1.0)), own.with("masculine", 1.0));
    }

    #[test]
    fn who_is_new_starts_average_and_who_was_saved_stays() {
        assert_eq!(of(&CharacterDoc::default().settings).unwrap().id, "average");
        let old = CharacterDoc::parse(r#"{ "format": "wundur-character", "version": 1, "settings": {}, "wear": {} }"#).unwrap();
        assert_eq!(old.settings, Settings::default());
    }

    /// Weight and muscle are to be seen: litres of body, and how far round.
    #[test]
    fn weight_and_muscle_make_a_body_bigger() {
        let litres = |s: Settings| {
            let h = crate::Human::new(s);
            let p = &h.model.meshes[0].prims[0];
            p.indices.chunks(3).map(|t| p.positions[t[0] as usize].dot(p.positions[t[1] as usize].cross(p.positions[t[2] as usize])) / 6.0).sum::<f32>().abs() * 1000.0
        };
        for man in [0.0, 1.0] {
            let d = Settings::default().with("natural_build", 1.0).with("masculine", man);
            let by = |id: &str, v: f32| litres(d.with(id, v));
            let (thin, usual, full, heavy) = (by("weight", 0.0), litres(d), by("weight", 0.75), by("weight", 1.0));
            assert!(thin < usual * 0.9 && usual * 1.2 < full && full * 1.2 < heavy, "weight at {man}: {thin} {usual} {full} {heavy}");
            assert!(by("muscle", 1.0) > usual * 1.08, "muscle at {man}: {} of {usual}", by("muscle", 1.0));
            let was = litres(d.with("natural_build", 0.0));
            assert!((was - usual).abs() < 0.01 * usual, "in the middle nothing changes: {was} {usual}");
        }
    }
}
