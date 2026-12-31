//! How somebody gets into the maker on Google's model: made new, or as a copy of one of our own maker's.

use wundur_human::{CharacterDoc, Settings};
use wundur_human::world_look::sliders;

/// Drawn cleanly: a border, plain shadows, painted lips and brows, and nothing hatched or smudged. What
/// one who isn't drawn yet has on the drawn side of "Drawn / real".
const CLEAN: [(&str, f32); 23] = [
    ("painted", 0.85), ("painted_clothes", 0.8), ("ink", 1.0), ("outline", 0.5), ("soft_face", 0.7), ("toon_flat", 0.9), ("crease_ink", 0.8), ("hair_ink", 0.7), ("hair_ink_width", 0.3),
    ("paint_crisp", 1.0), ("paint_crease", 0.25), ("paint_nose_light", 0.6), ("paint_nostrils", 0.6), ("paint_lips", 0.5), ("paint_upper_lip", 0.5), ("paint_lip_line", 0.6), ("paint_brush", 0.6), ("paint_body", 0.7),
    ("eye_light", 0.8), ("eye_ring", 0.6), ("iris_light", 0.6), ("lid_shadow", 0.5), ("cut_line", 0.4),
];

/// How real a drawn one is at first: closer to real than to drawn.
const BETWEEN: f32 = 0.67;

fn is_drawn(s: &Settings) -> bool {
    let usual = Settings::default();
    sliders().any(|x| !matches!(x.id, "pores" | "brow_soft") && !x.id.starts_with("gnm") && s.of(x.id) != usual.of(x.id))
}

/// The same one on Google's model. Whoever isn't drawn in any style stays real, and has one to be drawn in.
pub fn taken_in(doc: &CharacterDoc) -> CharacterDoc {
    let mut out = doc.clone();
    if out.settings.is_googles() {
        return out;
    }
    let drawn = is_drawn(&doc.settings);
    out.settings.set("gnm", 1.0);
    // Faces of its own are made of what our model's do.
    out.faces.clear();
    // Its lashes fold down as an eye shuts: a painted line of them would stay up beside it.
    out.settings.set("paint_lash", 0.0);
    out.settings.set("gnm_real", if drawn { BETWEEN } else { 1.0 });
    if !drawn {
        CLEAN.iter().for_each(|(id, v)| { out.settings.set(id, *v); });
    }
    out
}

/// Somebody new: more a real person than one of ours is, between drawn and real.
pub fn newcomer() -> CharacterDoc {
    let mut out = taken_in(&CharacterDoc::default());
    for (id, v) in [("gnm_real", BETWEEN), ("gnm_face", 0.2), ("gnm_smile", 0.3), ("bold", 0.6)] {
        out.settings.set(id, v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_on_googles_model_and_the_one_it_is_of_is_not() {
        let ada = CharacterDoc { settings: Settings::default().with("waist", -0.3), ..Default::default() };
        let copy = taken_in(&ada);
        assert!(copy.settings.is_googles() && !ada.settings.is_googles() && copy.settings.of("waist") == -0.3);
        // Nobody drew her yet: she looks as she did, and can be drawn.
        assert!(copy.settings.of("gnm_real") == 1.0 && copy.settings.of("outline") > 0.0);
        let bo = CharacterDoc { settings: Settings::default().with("outline", 0.2).with("paint_lash", 0.5), ..Default::default() };
        let copy = taken_in(&bo);
        assert!(copy.settings.of("outline") == 0.2 && copy.settings.of("painted") == 0.0 && copy.settings.of("paint_lash") == 0.0 && copy.settings.of("gnm_real") < 1.0);
        assert_eq!(taken_in(&copy), copy);
        // Faces of ours are made of other things than Google's, and stay behind.
        let sly = CharacterDoc { faces: [("Angry".to_string(), [("browDown".to_string(), 1.0)].into_iter().collect())].into_iter().collect(), ..ada };
        assert!(taken_in(&sly).faces.is_empty() && !sly.faces.is_empty());
        let theirs = CharacterDoc { faces: [("Sly".to_string(), [("Smile, one side".to_string(), 0.6)].into_iter().collect())].into_iter().collect(), ..copy };
        assert_eq!(taken_in(&theirs), theirs);
        assert!(CLEAN.iter().all(|(id, _)| wundur_human::doc::slider(id).is_some()));
    }
}
