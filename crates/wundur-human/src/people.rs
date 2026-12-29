//! Ready-made people to start from, whole: a face, a body, skin, hair and clothes. And the haircuts
//! they have, for anyone.
//!
//! As with bodies ([`crate::bodies`]) there is nothing to them but places for sliders and what is
//! worn: every part of them can be changed, and nothing about where they came from is kept.

use crate::bodies;
use crate::doc::{CharacterDoc, Color, Settings, Wear};
use crate::world_look::WorldLook;

/// A cut and what makes it that one, on any head and in any colour.
pub struct Haircut {
    pub id: &'static str,
    pub name: &'static str,
    /// Which hair it is made of.
    pub of: &'static str,
    sets: &'static [(&'static str, f32)],
}

/// Every slider a haircut places: as somebody new has it where the cut doesn't say.
pub const PLACES: [&str; 44] = [
    "cut_length", "cut_volume", "cut_part", "cut_fringe", "cut_lift", "cut_fade", "cut_wave", "cut_curl", "cut_coarse", "cut_frizz", "cut_round", "cut_ends", "cut_uneven", "cut_tufts", "cut_sides", "cut_locks", "cut_before", "cut_shave", "cut_bind", "cut_twist", "cut_sweep",
    "cut_across", "cut_bangs", "cut_gel", "cut_spikes", "cut_strays", "cut_real",
    "hair_size", "hair_up", "hair_left", "hair_crown", "hairline", "sweep", "lock_separation", "front_variety", "full_sides", "end_flick", "stubble", "stubble_fade", "stubble_dots", "scalp_dark", "cut_toned", "cut_tones", "cut_line",
];

pub const HAIRCUTS: [Haircut; 17] = [
    Haircut { id: "crop", name: "Crop", of: "base_crop", sets: &[("cut_volume", 0.2)] },
    Haircut { id: "textured", name: "Textured crop", of: "base_crop", sets: &[
        ("cut_tufts", 0.85), ("cut_sides", 0.7), ("cut_length", 0.4), ("cut_fringe", 0.4), ("cut_part", 0.8), ("cut_volume", 0.7), ("cut_lift", 0.2), ("cut_wave", 0.3), ("cut_strays", 0.0),
    ] },
    Haircut { id: "fade", name: "Fade", of: "base_crop", sets: &[("cut_fade", 1.0), ("cut_length", 0.0), ("cut_volume", 0.2), ("cut_lift", 0.4)] },
    Haircut { id: "buzz", name: "Buzz cut", of: "base_crop", sets: &[("cut_length", -1.0), ("cut_volume", -0.8), ("cut_lift", 0.0), ("cut_strays", 0.0)] },
    Haircut { id: "curly-fade", name: "Curly fade", of: "base_crop", sets: &[("cut_fade", 0.9), ("cut_curl", 0.6), ("cut_length", 0.3)] },
    Haircut { id: "short-curls", name: "Short curls", of: "base_crop", sets: &[("cut_curl", 1.0), ("cut_length", 0.7), ("cut_volume", 0.8)] },
    Haircut { id: "afro", name: "Afro", of: "base_crop", sets: &[("cut_round", 1.0), ("cut_curl", 1.0), ("cut_length", 0.1), ("cut_volume", 0.3), ("cut_strays", 0.0)] },
    Haircut { id: "side-part", name: "Side part", of: "base_side_part", sets: &[("cut_volume", 0.4)] },
    Haircut { id: "slick", name: "Slicked back", of: "base_side_part", sets: &[("cut_gel", 0.9), ("cut_lift", 0.0), ("cut_volume", -0.2), ("cut_strays", 0.0)] },
    Haircut { id: "swept", name: "Long on top", of: "base_side_part", sets: &[("cut_length", 1.0), ("cut_volume", 0.8), ("cut_lift", 1.0), ("cut_wave", 0.5)] },
    Haircut { id: "undercut", name: "Undercut", of: "base_swept", sets: &[
        ("cut_volume", 0.0), ("cut_lift", 0.0), ("cut_wave", 0.0), ("cut_uneven", 0.0), ("hair_size", -0.25), ("hair_up", -0.35), ("hair_left", -1.0), ("hair_crown", -0.85), ("hairline", -0.6), ("sweep", 1.0), ("lock_separation", 0.3),
        ("front_variety", 1.0), ("full_sides", 1.0), ("end_flick", 0.7), ("stubble", 0.5), ("stubble_fade", 1.0), ("stubble_dots", 1.0), ("scalp_dark", 0.7),
        // Of loose strands with ink and paint too.
        ("cut_toned", 0.25), ("cut_tones", 0.3), ("cut_line", 0.7),
    ] },
    Haircut { id: "bob", name: "Bob", of: "base_bob", sets: &[("cut_volume", 0.35), ("cut_lift", 0.3)] },
    Haircut { id: "fringe", name: "Bob with a fringe", of: "base_bob", sets: &[("cut_bangs", 0.8), ("cut_volume", 0.3), ("cut_lift", 0.0)] },
    Haircut { id: "curly-bob", name: "Curly bob", of: "base_bob", sets: &[("cut_curl", 0.45), ("cut_volume", 0.5), ("cut_length", 0.25)] },
    Haircut { id: "long", name: "Long", of: "base_waves", sets: &[("cut_wave", -1.0), ("cut_length", 0.1), ("cut_volume", 0.3)] },
    Haircut { id: "waves", name: "Long waves", of: "base_waves", sets: &[("cut_volume", 0.6), ("cut_wave", 0.8)] },
    Haircut { id: "long-curls", name: "Long curls", of: "base_waves", sets: &[("cut_curl", 0.55), ("cut_volume", 0.5)] },
];

pub fn haircut(name: &str) -> Option<&'static Haircut> {
    HAIRCUTS.iter().find(|h| h.id.eq_ignore_ascii_case(name) || h.name.eq_ignore_ascii_case(name))
}

impl Haircut {
    fn at(&self, id: &str) -> f32 {
        self.sets.iter().find(|x| x.0 == id).map_or_else(|| bodies::fresh().of(id), |x| x.1)
    }

    /// Somebody with their hair cut so, in the colour it was.
    pub fn on(&self, from: &CharacterDoc) -> CharacterDoc {
        let mut out = from.clone();
        for id in PLACES {
            out.settings.set(id, self.at(id));
        }
        // As finely as it was, if it was: what was only drawn wasn't at all.
        if from.settings.of("cut_real") <= 0.0 {
            out.settings.set("cut_detail", bodies::fresh().of("cut_detail"));
        }
        let color = from.wear.get("hair").and_then(|h| h.color);
        out.wear.put("hair", Some(self.of));
        out.wear.paint("hair", color.or(Some(Color([70, 48, 34]))));
        out
    }

    /// Whether their hair is this, with nothing of it moved.
    pub fn is(&self, doc: &CharacterDoc) -> bool {
        doc.wear.get("hair").is_some_and(|h| h.id == self.of) && PLACES.iter().all(|id| (doc.settings.of(id) - self.at(id)).abs() < 2e-3)
    }
}

/// Which cut somebody has, if it is one of them.
pub fn cut_of(doc: &CharacterDoc) -> Option<&'static Haircut> {
    HAIRCUTS.iter().find(|h| h.is(doc))
}

/// Somebody to start from.
pub struct Person {
    pub id: &'static str,
    pub name: &'static str,
    /// Who they are, in a few words.
    pub says: &'static str,
    man: bool,
    /// Their body and hair, by id, and what colour that is.
    body: &'static str,
    hair: (&'static str, [u8; 3]),
    /// Of what heritage: African, Asian, Caucasian.
    from: [f32; 3],
    sets: &'static [(&'static str, f32)],
    /// What they wear: where, what, and in which colour.
    wears: &'static [(&'static str, &'static str, [u8; 3])],
}

pub const PEOPLE: [Person; 12] = [
    Person {
        id: "nora", name: "Nora", says: "late twenties, freckles, auburn waves", man: false, body: "slim", hair: ("waves", [96, 52, 34]), from: [0.0, 0.0, 1.0],
        sets: &[("age", 28.0), ("height", 0.56), ("tone", 0.95), ("freckles", 0.6), ("freckle_shade", 0.35), ("blush", 0.25), ("oval", 0.4), ("cheekbones", 0.35), ("eye_size", 0.25), ("nose_width", -0.25), ("nose_tip", 0.25), ("jaw_taper", 0.35), ("mouth_corners", 0.35), ("lower_lip", 0.25), ("brow_inner", 0.25), ("chin_width", -0.2)],
        wears: &[("top", "base_top", [186, 180, 166]), ("outer", "base_overshirt", [66, 80, 64]), ("bottom", "base_bottom", [62, 80, 108]), ("shoes", "base_boots", [92, 62, 42]), ("eyes", "green", [92, 104, 74])],
    },
    Person {
        id: "amara", name: "Amara", says: "thirties, athletic, short curls", man: false, body: "athletic", hair: ("short-curls", [28, 22, 20]), from: [1.0, 0.0, 0.0],
        sets: &[("age", 33.0), ("height", 0.565), ("tone", 0.96), ("skin_warmth", 0.15), ("oval", 0.45), ("cheekbones", 0.6), ("eye_size", 0.2), ("eye_tilt", 0.3), ("jaw_taper", 0.3), ("mouth_corners", 0.35), ("nose_width", -0.2), ("brow_arch", 0.2), ("brow_inner", 0.2)],
        wears: &[("top", "base_top", [122, 52, 40]), ("bottom", "base_bottom", [44, 46, 52]), ("shoes", "base_boots", [180, 174, 164])],
    },
    Person {
        id: "mei", name: "Mei", says: "twenties, long straight black hair", man: false, body: "average", hair: ("long", [24, 21, 22]), from: [0.0, 1.0, 0.0],
        sets: &[("age", 26.0), ("height", 0.6), ("tone", 0.95), ("skin_warmth", 0.1), ("oval", 0.5), ("cheeks", 0.15), ("eye_size", 0.25), ("jaw_taper", 0.4), ("nose_width", -0.2), ("nose_bridge", 0.2), ("lower_lip", 0.25), ("mouth_corners", 0.3), ("brow_inner", 0.2), ("blush", 0.2), ("chin_width", -0.2)],
        wears: &[("whole", "base_dress", [38, 48, 70]), ("shoes", "base_boots", [48, 40, 38])],
    },
    Person {
        id: "lucia", name: "Lucia", says: "forties, curvy, a dark curly bob", man: false, body: "curvy", hair: ("curly-bob", [44, 30, 24]), from: [0.3, 0.05, 0.65],
        sets: &[("age", 43.0), ("height", 0.5), ("skin_warmth", 0.25), ("round", 0.2), ("cheekbones", 0.35), ("cheeks", 0.2), ("eye_size", 0.3), ("nose_length", 0.15), ("mouth_width", 0.25), ("upper_lip", 0.25), ("lower_lip", 0.3), ("mouth_corners", 0.4), ("brow_thick", 0.2), ("brow_inner", 0.25), ("moles", 0.25)],
        wears: &[("top", "base_top", [88, 34, 44]), ("bottom", "base_skirt", [54, 52, 60]), ("shoes", "base_boots", [58, 40, 34])],
    },
    Person {
        id: "ingrid", name: "Ingrid", says: "sixties, a silver bob with a fringe", man: false, body: "full", hair: ("fringe", [150, 146, 142]), from: [0.0, 0.0, 1.0],
        sets: &[("age", 66.0), ("height", 0.5), ("tone", 0.94), ("hair_grey", 0.85), ("wrinkles", 0.2), ("cheeks", 0.15), ("oval", 0.2), ("nose_length", 0.2), ("mouth_corners", 0.35), ("upper_lip", -0.15), ("brow_thick", -0.3), ("brow_inner", 0.3), ("blush", 0.3)],
        wears: &[("top", "base_top", [178, 170, 158]), ("outer", "base_overshirt", [82, 62, 74]), ("bottom", "base_bottom", [74, 78, 86]), ("shoes", "base_boots", [70, 54, 46])],
    },
    Person {
        id: "priya", name: "Priya", says: "thirties, long dark curls", man: false, body: "average", hair: ("long-curls", [30, 23, 22]), from: [0.38, 0.22, 0.4],
        sets: &[("age", 35.0), ("height", 0.53), ("tone", 0.98), ("skin_warmth", 0.35), ("oval", 0.5), ("cheekbones", 0.3), ("eye_size", 0.45), ("eye_tilt", 0.15), ("nose_width", -0.25), ("nose_bridge", 0.25), ("lower_lip", 0.3), ("mouth_corners", 0.35), ("brow_thick", 0.25), ("brow_arch", 0.25), ("brow_inner", 0.2), ("jaw_taper", 0.25)],
        wears: &[("top", "base_top", [150, 108, 46]), ("outer", "base_jacket", [48, 52, 62]), ("bottom", "base_bottom", [40, 44, 54]), ("shoes", "base_boots", [52, 42, 38])],
    },
    Person {
        id: "daniel", name: "Daniel", says: "thirties, athletic, a brown side part and stubble", man: true, body: "athletic", hair: ("side-part", [84, 56, 38]), from: [0.0, 0.0, 1.0],
        sets: &[("age", 33.0), ("height", 0.51), ("tone", 0.94), ("beard", 0.32), ("jaw_width", 0.2), ("jaw", 0.25), ("cheekbones", 0.2), ("nose_length", 0.15), ("nose_bridge", 0.2), ("mouth_corners", 0.3), ("brow_inner", 0.25), ("brow_thick", 0.1), ("chin_width", 0.15)],
        wears: &[("top", "base_top", [190, 186, 178]), ("outer", "base_overshirt", [46, 60, 82]), ("bottom", "base_bottom", [58, 60, 66]), ("shoes", "base_boots", [96, 66, 44]), ("eyes", "blue", [86, 104, 122])],
    },
    Person {
        id: "kofi", name: "Kofi", says: "twenties, a curly fade and a short beard", man: true, body: "average", hair: ("curly-fade", [26, 21, 20]), from: [1.0, 0.0, 0.0],
        sets: &[("age", 27.0), ("height", 0.475), ("tone", 0.98), ("beard", 0.36), ("beard_edge", 0.8), ("jaw_width", 0.25), ("cheekbones", 0.4), ("nose_width", -0.1), ("mouth_corners", 0.3), ("brow_inner", 0.2), ("oval", 0.2)],
        wears: &[("top", "base_top", [192, 189, 182]), ("bottom", "base_bottom", [98, 90, 72]), ("shoes", "base_boots", [184, 180, 172])],
    },
    Person {
        id: "kenji", name: "Kenji", says: "forties, slim, slicked-back hair going grey", man: true, body: "slim", hair: ("slick", [28, 25, 26]), from: [0.0, 1.0, 0.0],
        sets: &[("age", 47.0), ("height", 0.6), ("grey_temples", 0.7), ("tone", 0.93), ("cheekbones", 0.4), ("jaw_width", 0.1), ("nose_bridge", 0.25), ("mouth_corners", 0.15), ("brow_inner", 0.15), ("wrinkles", 0.1), ("cheek_hollow", -0.25), ("beard", 0.2)],
        wears: &[("top", "base_top", [62, 64, 70]), ("outer", "base_jacket", [38, 40, 46]), ("bottom", "base_bottom", [50, 52, 58]), ("shoes", "base_boots", [34, 30, 30])],
    },
    Person {
        id: "omar", name: "Omar", says: "thirties, broad, a full dark beard", man: true, body: "broad", hair: ("fade", [32, 25, 23]), from: [0.25, 0.1, 0.65],
        sets: &[("age", 38.0), ("height", 0.55), ("skin_warmth", 0.3), ("beard", 0.75), ("beard_length", 0.0), ("nose_length", 0.3), ("nose_bridge", 0.35), ("nose_hump", 0.2), ("brow_thick", 0.45), ("eye_size", 0.2), ("mouth_corners", 0.25), ("brow_inner", 0.2), ("cheekbones", 0.2)],
        wears: &[("top", "base_top", [74, 84, 74]), ("outer", "base_jacket", [74, 50, 34]), ("bottom", "base_bottom", [48, 58, 78]), ("shoes", "base_boots", [66, 48, 38])],
    },
    Person {
        id: "walter", name: "Walter", says: "late sixties, heavy, white hair and beard", man: true, body: "full", hair: ("crop", [168, 164, 160]), from: [0.0, 0.0, 1.0],
        sets: &[("age", 69.0), ("height", 0.53), ("tone", 0.95), ("hair_grey", 1.0), ("wrinkles", 0.2), ("beard", 0.75), ("beard_length", 0.05), ("nose_width", 0.25), ("nose_length", 0.2), ("ear_size", 0.35), ("cheeks", 0.2), ("mouth_corners", 0.3), ("brow_thick", 0.35), ("brow_inner", 0.3), ("blush", 0.3), ("hairline", 0.35)],
        wears: &[("top", "base_top", [172, 164, 150]), ("outer", "base_overshirt", [92, 42, 36]), ("bottom", "base_bottom", [70, 76, 90]), ("shoes", "base_boots", [84, 58, 42]), ("eyes", "blue", [86, 104, 122])],
    },
    Person {
        id: "jonas", name: "Jonas", says: "twenties, strong, fair hair long on top", man: true, body: "strong", hair: ("swept", [176, 134, 84]), from: [0.0, 0.0, 1.0],
        sets: &[("age", 25.0), ("height", 0.56), ("tone", 0.95), ("jaw_width", 0.4), ("jaw", 0.35), ("chin_width", 0.25), ("cheekbones", 0.35), ("nose_bridge", 0.25), ("mouth_corners", 0.3), ("brow_inner", 0.2), ("brow_lift", -0.1), ("beard", 0.25), ("freckles", 0.1)],
        wears: &[("outer", "base_hoodie", [70, 78, 88]), ("top", "base_top", [186, 184, 180]), ("bottom", "base_bottom", [46, 50, 60]), ("shoes", "base_boots", [178, 172, 162]), ("eyes", "bluegreen", [96, 116, 118])],
    },
];

pub fn person(name: &str) -> Option<&'static Person> {
    PEOPLE.iter().find(|p| p.id.eq_ignore_ascii_case(name) || p.name.eq_ignore_ascii_case(name))
}

impl Person {
    /// Whether this is who is there, with nothing about them changed.
    pub fn is(&self, doc: &CharacterDoc) -> bool {
        doc.settings.of("masculine") == f32::from(self.man) && self.instead_of(doc) == *doc
    }

    pub fn is_man(&self) -> bool {
        self.man
    }

    /// Their sliders, drawn realistically.
    fn settings(&self) -> Settings {
        let mut s = bodies::fresh().with("masculine", f32::from(self.man));
        s = bodies::figure(self.body).map_or(s, |f| f.on(s));
        for (id, v) in ["african", "asian", "caucasian"].into_iter().zip(self.from) {
            s.set(id, v);
        }
        // Nobody has another's wrinkles.
        s.set("line_pattern", PEOPLE.iter().position(|p| p.id == self.id).map_or(0.0, |i| (i * 7 + 1) as f32));
        for (id, v) in self.sets {
            s.set(id, *v);
        }
        s
    }

    /// This one in place of whoever is there, drawn as those were and moving as they did.
    pub fn instead_of(&self, was: &CharacterDoc) -> CharacterDoc {
        let mut wear = Wear::default().with("hair", "base_crop");
        for (slot, id, color) in self.wears {
            wear.put(slot, Some(id));
            wear.paint(slot, Some(Color(*color)));
        }
        wear.paint("hair", Some(Color(self.hair.1)));
        let look = WorldLook::of(&was.settings);
        let new = CharacterDoc { settings: look.on(self.settings().on_model_of(&was.settings)), wear, picture: None, tattoos: vec![], kind: None, ..was.clone() };
        let mut new = haircut(self.hair.0).map_or(new.clone(), |h| h.on(&new));
        // Brows are of the hair's colour, and drawn as the style has them.
        if let Some(b) = was.wear.get("brows") {
            new.wear.put("brows", Some(&b.id));
        }
        new.wear.paint("brows", Some(Color(self.hair.1.map(|c| (c as f32 * 0.8) as u8))));
        new
    }
}

/// Whether every slider named here is there.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::slider;
    use crate::wear::item;

    #[test]
    fn people_and_cuts_name_only_what_there_is() {
        for h in &HAIRCUTS {
            assert!(item("hair", h.of).is_some(), "{}", h.id);
            for (id, v) in h.sets {
                let s = slider(id).unwrap_or_else(|| panic!("{}: no slider {id}", h.id));
                assert!(PLACES.contains(id) && (s.min..=s.max).contains(v), "{}: {id} at {v}", h.id);
            }
        }
        for p in &PEOPLE {
            assert!(bodies::figure(p.body).is_some() && haircut(p.hair.0).is_some(), "{}", p.id);
            for (id, v) in p.sets {
                let s = slider(id).unwrap_or_else(|| panic!("{}: no slider {id}", p.id));
                assert!((s.min..=s.max).contains(v), "{}: {id} at {v}", p.id);
            }
            for (slot, id, _) in p.wears {
                assert!(item(slot, id).is_some(), "{}: no {slot} {id}", p.id);
            }
        }
        assert!(person("Nora").is_some() && haircut("side part").is_some());
    }

    #[test]
    fn an_undercut_is_of_loose_strands_and_leaves_nothing_to_the_next_cut() {
        let nora = person("nora").unwrap().instead_of(&CharacterDoc::default());
        let of = |id: &str, d: &CharacterDoc| haircut(id).unwrap().on(d);
        let cut = of("undercut", &nora);
        assert_eq!(cut_of(&cut).map(|c| c.id), Some("undercut"));
        assert_eq!(of("bob", &cut), of("bob", &nora));
        let mut h = crate::Human::new(cut.settings);
        h.dress(&cut.wear);
        let hair: Vec<_> = h.model.materials.iter().filter(|m| m.name == "base_swept").map(|m| m.lit).collect();
        assert!(!hair.is_empty() && hair.iter().all(|l| *l == wundur_render::gltf::Lit::Strands), "{hair:?}");
    }
}
