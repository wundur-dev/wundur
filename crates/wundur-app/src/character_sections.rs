//! Where each of the character builder's controls sits: six tabs, each with its groups, and the
//! words a search finds a control by besides its name. The view draws from this; the tests make
//! sure no control is left out or shown twice. What is worn is chosen in its slot's tab
//! ([`slot_tab`]): eyes with the eyes, hair, brows and lashes in Hair, clothes in Outfit.

use wundur_human::{SLIDERS, SLOTS, Slider};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Body,
    Face,
    Hair,
    Skin,
    Outfit,
    Style,
}

pub const TABS: [(Tab, &str); 6] = [(Tab::Body, "Body"), (Tab::Face, "Face"), (Tab::Hair, "Hair"), (Tab::Skin, "Skin"), (Tab::Outfit, "Outfit"), (Tab::Style, "Style")];

impl Tab {
    pub fn name(self) -> &'static str {
        TABS.iter().find(|t| t.0 == self).map_or("", |t| t.1)
    }

    pub fn parse(name: &str) -> Option<Tab> {
        TABS.iter().find(|t| t.1.eq_ignore_ascii_case(name)).map(|t| t.0)
    }
}

/// A group of sliders in a tab: its tab, its title, the sliders in it (by id), and whether it
/// starts folded away.
pub struct Section {
    pub tab: Tab,
    pub title: &'static str,
    pub sliders: &'static [&'static str],
    pub folded: bool,
}

const fn section(tab: Tab, title: &'static str, sliders: &'static [&'static str], folded: bool) -> Section {
    Section { tab, title, sliders, folded }
}

#[rustfmt::skip]
pub const SECTIONS: [Section; 13] = [
    section(Tab::Body, "Build", &["age", "height", "muscle", "weight", "proportions", "bust", "firmness"], false),
    section(Tab::Body, "Torso and hips", &["waist", "hips", "shoulders", "back", "seat"], false),
    section(Tab::Body, "Arms and legs", &["arms", "forearms", "deltoids", "thighs", "calves", "legs"], true),
    section(Tab::Body, "Neck and posture", &["neck_length", "neck_width", "under_chin", "neck_angle", "head_forward", "shoulder_roll", "upper_back"], true),
    section(Tab::Face, "Head shape and age", &["head", "face_age", "oval", "round"], false),
    section(Tab::Face, "Eyes and brows", &["eye_size", "eye_open", "eye_tilt", "brow_angle", "brow_height"], false),
    section(Tab::Face, "Nose", &["nose_width", "nose_length", "nose_tip"], true),
    section(Tab::Face, "Mouth", &["upper_lip", "lower_lip", "mouth_width", "mouth_corners"], true),
    section(Tab::Face, "Jaw and cheeks", &["chin_width", "jaw", "chin_forward", "cheeks", "cheekbones"], true),
    section(Tab::Skin, "Tone", &["tone"], false),
    section(Tab::Skin, "Surface details", &["wrinkles", "freckles", "freckle_shade", "moles", "blush", "tired"], false),
    section(Tab::Skin, "Heritage", &["african", "asian", "caucasian"], false),
    section(Tab::Style, "Effects", &["painted", "ink", "outline", "bold"], false),
];

/// The tab and group a slider is in.
pub fn place(id: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|s| s.sliders.contains(&id))
}

/// Which tab what is worn in a slot is chosen in.
pub fn slot_tab(slot: &str) -> Tab {
    match slot {
        "eyes" => Tab::Face,
        "hair" | "brows" | "lashes" => Tab::Hair,
        _ => Tab::Outfit,
    }
}

/// Other words people look for a slider by.
#[rustfmt::skip]
const ALIASES: [(&str, &str); 38] = [
    ("age", "old young years"),
    ("height", "tall short size"),
    ("muscle", "strong fit athletic"),
    ("weight", "fat thin heavy slim"),
    ("proportions", "ideal"),
    ("bust", "breasts chest"),
    ("firmness", "breasts chest sag"),
    ("waist", "belly stomach"),
    ("hips", "pelvis"),
    ("shoulders", "broad"),
    ("back", "lats taper"),
    ("seat", "butt buttocks glutes bottom"),
    ("thighs", "legs quads"),
    ("calves", "legs"),
    ("legs", "long short"),
    ("arms", "biceps upper arm"),
    ("forearms", "lower arm"),
    ("deltoids", "delts shoulders"),
    ("neck_angle", "posture slope tilt"),
    ("head_forward", "posture"),
    ("shoulder_roll", "posture hunch slouch"),
    ("upper_back", "posture hunch slouch spine"),
    ("under_chin", "double chin neck"),
    ("face_age", "old young"),
    ("oval", "face shape"),
    ("round", "face shape"),
    ("eye_open", "lids"),
    ("eye_tilt", "canthal tilt slant"),
    ("brow_angle", "eyebrows"),
    ("brow_height", "eyebrows"),
    ("mouth_corners", "smile frown"),
    ("jaw", "jawline"),
    ("cheeks", "face fat"),
    ("tone", "colour color dark light complexion"),
    ("tired", "bags dark circles"),
    ("painted", "comic toon cartoon"),
    ("ink", "lines comic"),
    ("bold", "comic exaggerate"),
];

fn words(text: &str) -> String {
    text.to_lowercase()
}

/// Whether every word of a search is in what a slider is called, its group, its tab, or the
/// other words it goes by.
pub fn finds(query: &str, s: &Slider) -> bool {
    let alias = ALIASES.iter().find(|a| a.0 == s.id).map_or("", |a| a.1);
    let (tab, group) = place(s.id).map_or(("", ""), |p| (p.tab.name(), p.title));
    let all = words(&format!("{} {} {} {} {}", s.label, s.id.replace('_', " "), tab, group, alias));
    let query = words(query);
    let mut q = query.split_whitespace().peekable();
    q.peek().is_some() && q.all(|w| all.contains(w))
}

/// Whether a search finds a slot (by its name, or "clothes" for any garment).
pub fn finds_slot(query: &str, slot: &str) -> bool {
    let Some((_, label, _)) = SLOTS.iter().find(|s| s.0 == slot) else { return false };
    let more = if slot_tab(slot) == Tab::Outfit { "clothes outfit wear" } else { "" };
    let all = words(&format!("{label} {slot} {more}"));
    let query = words(query);
    let mut q = query.split_whitespace().peekable();
    q.peek().is_some() && q.all(|w| all.contains(w))
}

/// The sliders a search finds, in the order the tabs show them.
pub fn search(query: &str) -> Vec<&'static Slider> {
    SECTIONS
        .iter()
        .flat_map(|s| s.sliders.iter())
        .filter_map(|id| SLIDERS.iter().find(|s| s.id == *id))
        .filter(|s| finds(query, s))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slider_is_in_exactly_one_group() {
        for s in &SLIDERS {
            let n = SECTIONS.iter().filter(|x| x.sliders.contains(&s.id)).count();
            assert_eq!(n, 1, "{} is in {n} groups", s.id);
        }
        let named: usize = SECTIONS.iter().map(|s| s.sliders.len()).sum();
        assert_eq!(named, SLIDERS.len(), "a group names a slider that isn't there");
        for a in &ALIASES {
            assert!(SLIDERS.iter().any(|s| s.id == a.0), "alias for no slider {}", a.0);
        }
    }

    #[test]
    fn every_slot_has_a_tab() {
        let tabs: Vec<Tab> = SLOTS.iter().map(|s| slot_tab(s.0)).collect();
        assert_eq!(tabs.iter().filter(|t| **t == Tab::Outfit).count(), 7);
        assert!(tabs.contains(&Tab::Hair) && tabs.contains(&Tab::Face));
    }

    #[test]
    fn a_search_finds_by_other_words_and_every_word_counts() {
        let ids = |q: &str| search(q).iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(ids("neck sloped"), ["neck_angle"]);
        assert!(ids("posture").contains(&"shoulder_roll"));
        assert!(ids("butt").contains(&"seat"));
        assert!(ids("NOSE").len() == 3);
        assert!(ids("").is_empty() && ids("   ").is_empty());
        assert!(ids("nose zebra").is_empty());
        assert!(finds_slot("jacket", "outer") && finds_slot("clothes", "shoes") && !finds_slot("clothes", "hair"));
    }
}
