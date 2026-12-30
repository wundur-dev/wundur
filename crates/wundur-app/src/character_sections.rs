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
    /// Not a tab of its own: what only somebody on Google's model has, above all the others.
    Google,
}

pub const TABS: [(Tab, &str); 6] = [(Tab::Body, "Body"), (Tab::Face, "Face"), (Tab::Hair, "Hair"), (Tab::Skin, "Skin"), (Tab::Outfit, "Outfit"), (Tab::Style, "Style")];

impl Tab {
    pub fn name(self) -> &'static str {
        TABS.iter().find(|t| t.0 == self).map_or(wundur_human::GOOGLES, |t| t.1)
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
pub const SECTIONS: [Section; 47] = [
    section(Tab::Google, "Drawn or real", &["gnm_real", "gnm_jaw", "gnm_line", "gnm_smile"], false),
    section(Tab::Google, "Scanned person or your own", &["gnm_face", "gnm_body"], true),
    section(Tab::Body, "Build", &["masculine", "age", "height", "muscle", "weight", "proportions", "bust", "firmness", "neckline_shape", "neckline_height", "mannequin", "natural_build", "natural_joints"], false),
    section(Tab::Body, "Torso and hips", &["waist", "hips", "shoulders", "back", "abs", "definition", "seat", "chest_muscle", "lats", "belly", "chest_depth"], false),
    section(Tab::Body, "Arms and legs", &["arms", "forearms", "deltoids", "thighs", "calves", "legs"], true),
    section(Tab::Body, "Hands and feet", &["hand_size", "foot_size"], true),
    section(Tab::Body, "Body hair", &["chest_hair", "limb_hair"], true),
    section(Tab::Body, "Tail", &["tail_long", "tail_thick", "tail_taper", "tail_lift", "tail_curl", "tail_side", "tail_fur", "tail_tuft", "tail_spade", "tail_spikes", "tail_stripes", "tail_color", "tail_hue", "tail_vivid", "tail_light", "tail_swing"], true),
    section(Tab::Body, "Neck and posture", &["neck_length", "neck_width", "collarbones", "neck_cords", "neck_hollows", "under_chin", "adams_apple", "neck_angle", "head_forward", "shoulder_slope", "shoulder_roll", "upper_back"], true),
    section(Tab::Face, "Head shape and age", &["head", "face_age", "oval", "round", "head_width", "head_height", "skull_width", "temple_width", "forehead_height", "forehead_forward"], false),
    section(Tab::Face, "Eyes", &["eye_spacing", "eye_height", "eye_size", "eye_width", "eye_open", "lid_heavy", "lid_uneven", "eye_tilt", "eye_inner", "eye_fold", "iris", "eye_wet", "eye_ring", "iris_light", "lid_shadow", "eye_light", "eye_light_size", "eye_light_side", "eye_cloudy", "eye_yellow", "eye_bloodshot"], false),
    section(Tab::Face, "Brows", &["brow_lift", "brow_apart", "brow_thick", "brow_long", "brow_inner", "brow_outer", "brow_arch", "brow_soft", "brow_taper", "brow_hairs", "brow_angle", "brow_height", "brow_ridge"], true),
    section(Tab::Face, "Nose", &["nose_width", "nose_length", "nose_height", "nose_tip", "nose_tip_width", "nose_bridge", "nose_bridge_width", "nostrils", "nose_forward", "nose_hump"], true),
    section(Tab::Face, "Mouth", &["nose_mouth", "mouth_height", "mouth_width", "mouth_corners", "mouth_crooked", "upper_lip", "lower_lip", "upper_lip_height", "lower_lip_height", "cupids_bow", "mouth_forward"], true),
    section(Tab::Face, "Jaw and cheeks", &["cheek_width", "cheeks", "cheekbones", "cheek_height", "cheek_hollow", "jaw_taper", "jaw", "jaw_width", "jaw_drop", "chin_length", "chin_width", "chin_point", "chin_forward", "chin_cleft"], true),
    section(Tab::Face, "Ears", &["ear_size", "ear_height", "ear_out", "ear_large", "ear_broad", "ear_point", "ear_long", "ear_back", "ear_side", "ear_lobe"], true),
    section(Tab::Face, "Horns", &["horn_long", "horn_middle", "horn_thick", "horn_curl", "horn_side", "horn_rise", "horn_place", "horn_apart", "horn_ridges", "horn_blunt", "horn_light", "horn_hue", "horn_vivid", "horn_tip"], true),
    section(Tab::Face, "Teeth", &["teeth_size", "teeth_upper", "teeth_lower"], true),
    section(Tab::Face, "Teeth one by one", &["teeth_gap", "teeth_apart", "teeth_crooked", "teeth_eye", "teeth_bite", "teeth_worn", "teeth_missing", "teeth_gold", "teeth_which", "teeth_yellow", "gums_dark", "teeth_plain"], true),
    section(Tab::Face, "Tusks and fangs", &["tusk_long", "fang_long", "tusk_thick", "tusk_curve", "tusk_side", "tusk_apart", "tusk_stain", "tusk_lip", "tusk_worn", "tusk_uneven"], true),
    section(Tab::Hair, "Where the hair sits", &["hair_up", "hair_forward", "hair_turn", "hair_lean", "hair_size", "hair_left", "hair_right", "hair_crown"], false),
    section(Tab::Hair, "Cut and colour", &["hair_length", "hair_front", "hair_mirror", "hair_strands", "hair_ink", "hair_ink_width", "hair_grey", "grey_temples", "grey_narrow", "grey_salt", "grey_streak", "grey_streak_side", "grey_streak_width"], false),
    section(Tab::Hair, "Undercut", &["lock_separation", "front_variety", "full_sides", "end_flick", "strands", "hairline", "sweep", "lock_tip"], false),
    section(Tab::Hair, "Shaved side", &["stubble_reach", "stubble_ear", "stubble_fade", "stubble", "stubble_dots", "scalp_dark"], false),
    section(Tab::Hair, "Hair type", &["cut_wave", "cut_curl", "cut_coarse", "cut_frizz"], false),
    section(Tab::Hair, "Hair shape", &["cut_length", "cut_volume", "cut_round", "cut_part", "cut_fringe", "cut_lift", "cut_fade", "cut_ends", "cut_uneven", "cut_tufts", "cut_sides", "cut_locks", "cut_strands", "cut_real", "cut_detail", "cut_toned", "cut_line", "cut_before", "cut_shave", "cut_sweep", "cut_across", "cut_bangs", "cut_bind", "cut_twist", "cut_gel", "cut_spikes", "cut_spike_size", "cut_strays", "cut_tones", "cut_swing", "hair_swing"], false),
    section(Tab::Hair, "Facial hair", &["beard", "beard_length", "beard_shade"], false),
    section(Tab::Hair, "Beard shape", &["beard_moustache", "beard_chin", "beard_sides", "beard_neck", "beard_line", "beard_edge", "beard_dots"], false),
    section(Tab::Skin, "Tone", &["tone", "skin_warmth"], false),
    section(Tab::Skin, "Ageing", &["natural_age", "wrinkles", "line_pattern", "jowls", "eye_bags", "cheek_folds", "loose_neck", "gaunt", "age_spots", "worn_skin"], false),
    section(Tab::Skin, "Forehead lines", &["forehead_lines_depth", "forehead_lines_width", "forehead_lines_length", "forehead_lines_many", "forehead_lines_apart", "forehead_lines_wavy", "forehead_lines_broken", "forehead_lines_height", "forehead_lines_arch"], true),
    section(Tab::Skin, "Frown lines", &["frown_lines_depth", "frown_lines_width", "frown_lines_length", "frown_lines_many", "frown_lines_apart"], true),
    section(Tab::Skin, "Crow's feet", &["crow_lines_depth", "crow_lines_width", "crow_lines_length", "crow_lines_many", "crow_lines_apart", "crow_lines_wavy", "crow_lines_broken"], true),
    section(Tab::Skin, "Lines under the eyes", &["under_eye_lines_depth", "under_eye_lines_width", "under_eye_lines_length", "under_eye_lines_many", "under_eye_lines_apart", "under_eye_lines_wavy", "under_eye_lines_broken"], true),
    section(Tab::Skin, "Nose to mouth lines", &["fold_lines_depth", "fold_lines_width", "fold_lines_length"], true),
    section(Tab::Skin, "Mouth corner lines", &["mouth_lines_depth", "mouth_lines_width", "mouth_lines_length"], true),
    section(Tab::Skin, "Lip lines", &["lip_lines_depth", "lip_lines_width", "lip_lines_length", "lip_lines_many", "lip_lines_apart", "lip_lines_wavy", "lip_lines_broken"], true),
    section(Tab::Skin, "Neck lines", &["neck_lines_depth", "neck_lines_width", "neck_lines_length", "neck_lines_many", "neck_lines_apart", "neck_lines_wavy", "neck_lines_broken"], true),
    section(Tab::Skin, "Any colour", &["skin_color", "skin_hue", "skin_vivid", "skin_light", "drained"], false),
    section(Tab::Skin, "Surface details", &["freckles", "freckle_shade", "moles", "pores", "blush", "tired", "skin_even", "skin_natural", "skin_deep"], false),
    section(Tab::Skin, "Heritage", &["african", "asian", "caucasian"], false),
    section(Tab::Skin, "Painted face", &["paint_all", "paint_lids", "paint_crease", "paint_lash", "paint_under_eye", "paint_nose_light", "paint_nose_shade", "paint_nostrils", "paint_lips", "paint_upper_lip", "paint_lip_light", "paint_lip_line", "paint_lip_shadow"], false),
    section(Tab::Skin, "Painted colour and shade", &["paint_rosy", "paint_golden", "paint_brow_shade", "paint_hair_shade", "paint_cheek_shade", "paint_jaw_shade", "paint_brush", "paint_body"], false),
    section(Tab::Skin, "Ink, edges, patches and marks", &["paint_lines", "paint_hatch", "paint_crisp", "paint_patches", "paint_marks", "paint_pattern"], false),
    section(Tab::Style, "Effects", &["painted", "painted_clothes", "ink", "crease_ink", "outline", "bold", "soft_face", "toon_flat", "toon_light", "toon_cloth", "toon_stubble", "toon_lashes", "toon_lid", "toon_lines"], false),
    section(Tab::Style, "Stylized shapes", &["stylized", "toon_head", "toon_eyes", "toon_nose", "toon_jaw", "toon_neck", "toon_hands", "toon_figure", "toon_legs", "toon_smooth"], false),
    section(Tab::Style, "Cartoon shapes", &["toon_face", "toon_corner", "toon_plain", "toon_mouth", "toon_round", "toon_iris", "toon_brows", "toon_hair", "toon_build", "toon_shoulders", "toon_taper", "toon_posture", "toon_proportions", "toon_likeness"], false),
];

/// The first group of wrinkles: any one of them alone comes before it.
pub const FIRST_WRINKLES: &str = "Forehead lines";

/// Whether a group is about the hair worn: the undercut, any with a shaved side, and hair that is grown have their own.
pub fn is_for(title: &str, hair: Option<&str>) -> bool {
    match title {
        "Undercut" => hair == Some("base_undercut"),
        "Shaved side" => matches!(hair, Some("base_undercut" | "base_swept")),
        "Hair shape" | "Hair type" => hair.and_then(|id| wundur_human::wear::item("hair", id)).is_some_and(|i| i.is_grown()),
        _ => true,
    }
}

/// The groups somebody on Google's model has (`googles`), or somebody on our own. A group is all of one kind.
pub fn of(googles: bool) -> impl Iterator<Item = &'static Section> {
    SECTIONS.iter().filter(move |s| s.sliders.first().and_then(|id| wundur_human::doc::slider(id)).is_none_or(|x| x.is_for(googles)))
}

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
const ALIASES: [(&str, &str); 345] = [
    ("gnm_real", "comic realistic natural photo style cartoon"),
    ("gnm_jaw", "edge chin sharp bone"),
    ("gnm_line", "border outline edge chin ink"),
    ("gnm_smile", "mouth mood happy expression"),
    ("gnm_face", "scan likeness natural"),
    ("gnm_body", "scan figure natural"),
    ("natural_age", "old aging realistic elderly"),
    ("jowls", "sag sagging old"),
    ("eye_bags", "puffy tired old"),
    ("cheek_folds", "nasolabial smile sag old"),
    ("loose_neck", "wattle turkey sag old"),
    ("gaunt", "hollow sunken old"),
    ("age_spots", "liver spots sun old"),
    ("worn_skin", "blotchy pale veins old"),
    ("line_pattern", "wrinkles random seed other"),
    ("forehead_lines_depth", "wrinkles creases old"),
    ("forehead_lines_width", "wrinkles creases old"),
    ("forehead_lines_length", "wrinkles creases old"),
    ("forehead_lines_many", "wrinkles creases old"),
    ("forehead_lines_apart", "wrinkles creases old"),
    ("forehead_lines_wavy", "wrinkles creases old"),
    ("forehead_lines_broken", "wrinkles creases old"),
    ("forehead_lines_height", "wrinkles creases old"),
    ("forehead_lines_arch", "wrinkles creases old"),
    ("frown_lines_depth", "wrinkles creases eleven brows old"),
    ("frown_lines_width", "wrinkles creases eleven brows old"),
    ("frown_lines_length", "wrinkles creases eleven brows old"),
    ("frown_lines_many", "wrinkles creases eleven brows old"),
    ("frown_lines_apart", "wrinkles creases eleven brows old"),
    ("crow_lines_depth", "wrinkles creases eyes old"),
    ("crow_lines_width", "wrinkles creases eyes old"),
    ("crow_lines_length", "wrinkles creases eyes old"),
    ("crow_lines_many", "wrinkles creases eyes old"),
    ("crow_lines_apart", "wrinkles creases eyes old"),
    ("crow_lines_wavy", "wrinkles creases eyes old"),
    ("crow_lines_broken", "wrinkles creases eyes old"),
    ("under_eye_lines_depth", "wrinkles creases eyes old"),
    ("under_eye_lines_width", "wrinkles creases eyes old"),
    ("under_eye_lines_length", "wrinkles creases eyes old"),
    ("under_eye_lines_many", "wrinkles creases eyes old"),
    ("under_eye_lines_apart", "wrinkles creases eyes old"),
    ("under_eye_lines_wavy", "wrinkles creases eyes old"),
    ("under_eye_lines_broken", "wrinkles creases eyes old"),
    ("fold_lines_depth", "wrinkles creases nasolabial smile old"),
    ("fold_lines_width", "wrinkles creases nasolabial smile old"),
    ("fold_lines_length", "wrinkles creases nasolabial smile old"),
    ("mouth_lines_depth", "wrinkles creases marionette old"),
    ("mouth_lines_width", "wrinkles creases marionette old"),
    ("mouth_lines_length", "wrinkles creases marionette old"),
    ("lip_lines_depth", "wrinkles creases smoker old"),
    ("lip_lines_width", "wrinkles creases smoker old"),
    ("lip_lines_length", "wrinkles creases smoker old"),
    ("lip_lines_many", "wrinkles creases smoker old"),
    ("lip_lines_apart", "wrinkles creases smoker old"),
    ("lip_lines_wavy", "wrinkles creases smoker old"),
    ("lip_lines_broken", "wrinkles creases smoker old"),
    ("neck_lines_depth", "wrinkles creases rings old"),
    ("neck_lines_width", "wrinkles creases rings old"),
    ("neck_lines_length", "wrinkles creases rings old"),
    ("neck_lines_many", "wrinkles creases rings old"),
    ("neck_lines_apart", "wrinkles creases rings old"),
    ("neck_lines_wavy", "wrinkles creases rings old"),
    ("neck_lines_broken", "wrinkles creases rings old"),
    ("masculine", "man male men woman female sex gender feminine"),
    ("chest_muscle", "pecs pectorals strong"),
    ("lats", "wings strong wide v shape"),
    ("belly", "stomach gut paunch pregnant beer"),
    ("chest_depth", "ribcage barrel"),
    ("hand_size", "fingers big small"),
    ("foot_size", "feet big small"),
    ("adams_apple", "throat larynx voice"),
    ("collarbones", "clavicle chest bones shoulders bony thin"),
    ("neck_cords", "muscles sternomastoid tendons strain"),
    ("neck_hollows", "collarbones notch chest bony thin"),
    ("brow_ridge", "eyebrows bone heavy forehead"),
    ("nose_hump", "roman hooked aquiline bridge"),
    ("beard", "stubble facial five o'clock shadow shave goatee"),
    ("beard_length", "long short medium facial wizard viking"),
    ("beard_shade", "stubble facial colour color grey"),
    ("beard_moustache", "mustache upper lip facial"),
    ("beard_chin", "goatee facial"),
    ("beard_sides", "sideburns cheeks facial"),
    ("beard_edge", "groomed neat sharp facial"),
    ("beard_dots", "stubble comic drawn facial"),
    ("chest_hair", "hairy"),
    ("hair_mirror", "flip mirror parting side swap"),
    ("hair_length", "cut shorten trim haircut length"),
    ("hair_front", "bangs fringe lock"),
    ("hair_strands", "detail texture"),
    ("cut_swing", "physics move bones bounce sway"),
    ("hair_swing", "physics move bones bounce sway motion collar undercut bob"),
    ("hair_ink", "lines drawn comic telltale strands"),
    ("hair_ink_width", "lines thick thin"),
    ("hair_grey", "gray white silver old"),
    ("grey_temples", "gray white silver sides salt pepper distinguished"),
    ("grey_streak", "gray white silver highlight"),
    ("cut_length", "haircut longer shorter grow bob crop"),
    ("cut_volume", "thick thin body flat big"),
    ("cut_part", "parting middle side swept combed"),
    ("cut_fringe", "bangs forehead"),
    ("cut_lift", "quiff pompadour height up"),
    ("cut_fade", "undercut taper shaved sides skin buzz"),
    ("cut_wave", "curly curls waves texture type"),
    ("cut_curl", "curly coily kinky afro ringlets springs type texture straight"),
    ("cut_round", "afro natural fro ball puff shape high top"),
    ("cut_coarse", "thick thin fine limp stiff wiry heavy type texture"),
    ("cut_frizz", "frizzy flyaway messy wild smooth type texture"),
    ("cut_ends", "flick tips curl under"),
    ("cut_tufts", "choppy textured messy piecey spiky points crop"),
    ("cut_sides", "short sides long ears temples taper"),
    ("grey_narrow", "gray silver salt pepper sideburns"),
    ("grey_salt", "gray salt and pepper strands silver scattered"),
    ("cut_uneven", "messy choppy layered hem"),
    ("cut_before", "long front back shoulders chest"),
    ("cut_shave", "undercut shaved sidecut buzzed stubble one side"),
    ("cut_twist", "dreadlocks locs dreads twists ropes braids"),
    ("cut_bind", "clumps chunks strands thick locks pieces"),
    ("cut_sweep", "fringe bangs over eye across front"),
    ("cut_gel", "wet slicked back pomade wax shiny greased product"),
    ("cut_spikes", "spikes spiked punk anime gel points standing"),
    ("cut_spike_size", "spikes spiky number thickness"),
    ("cut_detail", "triangles polygons quality strands close-up budget"),
    ("cut_toned", "ink paint detailed cel shading strands"),
    ("cut_line", "ink outline contour silhouette"),
    ("cut_across", "fringe bangs swept side curtain"),
    ("cut_bangs", "fringe bangs full blunt straight forehead brows"),
    ("cut_strays", "flyaway stray loose baby hairs wisps outline messy"),
    ("cut_tones", "colour variation highlights streaks natural"),
    ("cut_locks", "strands clumps detail"),
    ("cut_strands", "highlights streaks lines"),
    ("limb_hair", "hairy arms legs"),
    ("lid_heavy", "eyelids hooded sleepy tired eyes"),
    ("brow_soft", "eyebrows taper fade blunt"),
    ("brow_taper", "eyebrows pointed tips tail thin"),
    ("brow_hairs", "eyebrows strands strokes brush"),
    ("eye_ring", "limbal ring iris edge"),
    ("iris_light", "glow bright colour eyes"),
    ("lid_shadow", "eyelid shade eyeball"),
    ("eye_light", "highlight sparkle reflection glint"),
    ("eye_light_size", "highlight sparkle reflection glint"),
    ("eye_light_side", "highlight sparkle reflection glint"),
    ("hair_left", "width volume side wide"),
    ("hair_right", "width volume side wide"),
    ("hair_crown", "volume top tall lift"),
    ("lock_separation", "strands clumps loose separate"),
    ("front_variety", "fringe bangs loose messy crossing locks notch"),
    ("full_sides", "thick waves volume left back layers"),
    ("stubble_dots", "shaved dots drawn comic edge"),
    ("stubble_ear", "shaved sideburn temple hairline undercut"),
    ("scalp_dark", "roots red band shadow under hair dyed"),
    ("end_flick", "tips curl turn outward inward"),
    ("strands", "highlights streaks lighter darker lines"),
    ("age", "old young years"),
    ("height", "tall short size"),
    ("muscle", "strong fit athletic"),
    ("abs", "six pack abdominals stomach belly toned core definition"),
    ("definition", "toned ripped cut lean muscles collarbones"),
    ("weight", "fat thin heavy slim"),
    ("natural_build", "muscle weight realistic body range"),
    ("natural_joints", "helper bones shoulder elbow knee bend skinning"),
    ("skin_even", "red knees legs feet blotchy uneven"),
    ("skin_deep", "subsurface scattering translucent light absorbs soft wax ears glow metahuman"),
    ("shoulder_slope", "posture traps square"),
    ("proportions", "ideal"),
    ("bust", "breasts chest"),
    ("firmness", "breasts chest sag"),
    ("neckline_shape", "cleavage chest low cut neckline"),
    ("neckline_height", "cleavage chest low cut neckline up down move"),
    ("mannequin", "dummy underwear undressed bare plain smooth doll"),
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
    ("eye_inner", "canthal tilt slant cat"),
    ("brow_angle", "eyebrows bone"),
    ("brow_height", "eyebrows bone"),
    ("brow_lift", "eyebrows height raise"),
    ("brow_apart", "eyebrows distance gap"),
    ("brow_thick", "eyebrows thickness bushy"),
    ("brow_long", "eyebrows length"),
    ("brow_inner", "eyebrows sad worried"),
    ("brow_outer", "eyebrows drop tail"),
    ("brow_arch", "eyebrows straight curve"),
    ("eye_spacing", "distance apart wide set"),
    ("iris", "eye colour size pupil"),
    ("temple_width", "face width"),
    ("cheek_width", "face width narrow"),
    ("jaw_taper", "v shape face jawline"),
    ("jaw_width", "jawline square"),
    ("chin_length", "face length short"),
    ("nose_mouth", "philtrum upper lip distance"),
    ("hair_up", "position hairline"),
    ("hairline", "forehead fringe height"),
    ("sweep", "fringe lock forehead"),
    ("mouth_corners", "smile frown"),
    ("jaw", "jawline"),
    ("cheeks", "face fat"),
    ("tone", "colour color dark light complexion"),
    ("tired", "bags dark circles"),
    ("ear_large", "giant big small little"),
    ("ear_broad", "wide thin goblin orc bat"),
    ("ear_point", "elf elven fairy goblin orc alien tip sharp"),
    ("ear_long", "elf elven fairy goblin length"),
    ("ear_back", "elf angle lean sweep"),
    ("ear_side", "goblin droop floppy horizontal wide"),
    ("ear_lobe", "earlobe hanging stretched"),
    ("horn_long", "demon devil goat ram bull satyr antlers"),
    ("horn_middle", "unicorn rhino single"),
    ("horn_thick", "width heavy"),
    ("horn_curl", "ram spiral roll twist goat"),
    ("horn_side", "bull angle spread"),
    ("horn_rise", "bull bend"),
    ("horn_place", "position forehead crown"),
    ("horn_apart", "distance gap"),
    ("horn_ridges", "rings texture"),
    ("horn_blunt", "stump broken filed"),
    ("horn_light", "color dark white"),
    ("horn_hue", "color"),
    ("horn_vivid", "color saturation"),
    ("horn_tip", "color dark white"),
    ("tusk_long", "orc boar troll ogre teeth"),
    ("fang_long", "vampire sabre teeth canines"),
    ("tusk_thick", "teeth width"),
    ("tusk_curve", "teeth bend"),
    ("tusk_side", "teeth angle"),
    ("tusk_apart", "teeth distance"),
    ("tusk_lip", "teeth mouth bulge gum root"),
    ("tusk_worn", "teeth blunt round point"),
    ("teeth_size", "tooth mouth smile big small denture"),
    ("teeth_upper", "tooth mouth smile speaking talking gums"),
    ("teeth_lower", "tooth mouth jaw speaking talking"),
    ("teeth_plain", "tooth comic cartoon flat clean gaps lines"),
    ("teeth_yellow", "tooth stained old smoker white"),
    ("teeth_gap", "tooth diastema middle front"),
    ("teeth_apart", "tooth gaps spacing gappy"),
    ("teeth_crooked", "tooth uneven braces straight turned"),
    ("teeth_eye", "tooth canines fangs vampire pointed"),
    ("teeth_worn", "tooth old ground short chipped"),
    ("teeth_missing", "tooth lost gap pirate old toothless"),
    ("teeth_bite", "tooth jaw underbite overbite buck"),
    ("teeth_gold", "tooth golden grill pirate metal"),
    ("teeth_which", "tooth random seed other pattern"),
    ("gums_dark", "gum mouth colour color brown"),
    ("tusk_uneven", "teeth asymmetry crooked broken"),
    ("tusk_stain", "teeth dirty brown"),
    ("tail_long", "demon cat dragon lizard fox animal"),
    ("tail_thick", "width"),
    ("tail_taper", "point tip"),
    ("tail_lift", "raised droop angle"),
    ("tail_curl", "curve roll"),
    ("tail_side", "bend left right"),
    ("tail_fur", "fox wolf cat hairy fluffy bushy"),
    ("tail_tuft", "lion bull tassel brush"),
    ("tail_spade", "devil demon tip"),
    ("tail_spikes", "dragon lizard dinosaur crest"),
    ("tail_stripes", "cat tiger raccoon bands pattern"),
    ("tail_color", "color"),
    ("tail_hue", "color"),
    ("tail_vivid", "color saturation"),
    ("tail_light", "color white black"),
    ("tail_swing", "physics sway move bounce"),
    ("skin_color", "color green blue grey gray purple tint alien fantasy"),
    ("skin_hue", "color colour green blue purple tint"),
    ("skin_vivid", "color colour saturation strong"),
    ("skin_light", "pale white black albino chalk ash dark"),
    ("drained", "pale grey gray sick ill bloodless dead ashen cold"),
    ("eye_wet", "cornea tears glossy shiny realistic deep highlight"),
    ("eye_cloudy", "milky blind white cataract dead pale"),
    ("eye_yellow", "sclera jaundice sick ill whites"),
    ("eye_bloodshot", "sclera red veins tired sick whites"),
    ("skin_warmth", "colour color undertone warm yellow olive"),
    ("paint_all", "makeup comic brush strength"),
    ("paint_lids", "eyeshadow makeup eyes"),
    ("paint_crease", "eyelid fold eyes"),
    ("paint_lash", "eyeliner wing makeup lashes eyes"),
    ("paint_under_eye", "bags fold"),
    ("paint_nose_light", "highlight bridge tip"),
    ("paint_nostrils", "line"),
    ("paint_lips", "lipstick makeup mouth color"),
    ("paint_upper_lip", "mouth"),
    ("paint_lip_light", "highlight gloss mouth"),
    ("paint_lip_line", "mouth corners"),
    ("paint_rosy", "blush red warm"),
    ("paint_golden", "warm yellow"),
    ("paint_jaw_shade", "neck shadow"),
    ("paint_body", "knuckles fingertips collarbone"),
    ("paint_lines", "comic black telltale crease nostril ear collarbone"),
    ("paint_hatch", "crosshatch strokes comic shadow telltale"),
    ("paint_crisp", "hard edge drawn shadow shapes comic cel"),
    ("paint_patches", "blotches uneven colour color areas"),
    ("paint_marks", "scratches ticks dots texture lines"),
    ("paint_pattern", "random other seed different"),
    ("pores", "texture photo realistic detail"),
    ("painted", "comic toon cartoon"),
    ("ink", "lines comic"),
    ("crease_ink", "lines comic telltale folds lapel jacket shirt clothes"),
    ("bold", "comic exaggerate"),
    ("stylized", "cartoon toon animated film proportions exaggerate"),
    ("toon_head", "cartoon big proportions"),
    ("toon_eyes", "cartoon big"),
    ("toon_jaw", "cartoon heart face chin"),
    ("toon_hands", "cartoon fingers"),
    ("toon_figure", "cartoon silhouette shape hourglass"),
    ("toon_smooth", "cartoon simple planes low detail"),
    ("toon_face", "cartoon short chin baby"),
    ("toon_corner", "cartoon square angular jaw chubby cheeks"),
    ("toon_plain", "cartoon simple nostrils"),
    ("toon_mouth", "cartoon tiny lips"),
    ("toon_round", "cartoon big wide open"),
    ("toon_iris", "cartoon pupils dot"),
    ("toon_lashes", "cartoon eyeliner lash line"),
    ("toon_brows", "cartoon bold eyebrows"),
    ("toon_hair", "cartoon chunky simple locks clumps"),
    ("toon_shoulders", "cartoon hero"),
    ("toon_build", "cartoon stocky stout thin tall noodle"),
    ("toon_taper", "cartoon arms legs noodle"),
    ("toon_flat", "cartoon cel plain colour"),
    ("toon_cloth", "cartoon plain fabric wrinkles texture"),
    ("toon_stubble", "cartoon beard shadow"),
    ("lid_uneven", "eyelids lazy droopy eye asymmetry one side"),
    ("mouth_crooked", "smirk lopsided asymmetry one side"),
    ("toon_proportions", "cartoon big head hands feet chibi heads tall"),
    ("toon_likeness", "cartoon caricature exaggerate features"),
    ("toon_lines", "cartoon wrinkles old"),
    ("toon_lid", "cartoon eyeliner lash line man"),
    ("toon_posture", "cartoon hunch slouch stoop zombie"),
    ("toon_light", "cartoon cel flat unlit shading"),
    ("soft_face", "smudge shadow smooth shading jaw dents light even"),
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
    let more = match slot {
        "hat" => "clothes outfit wear cap beanie fedora cowboy bucket beret top headwear",
        "mask" => "clothes outfit wear face bandana surgical respirator scarf",
        "eyewear" => "clothes outfit wear glasses sunglasses goggles eyepatch shades spectacles",
        _ if slot_tab(slot) == Tab::Outfit => "clothes outfit wear",
        _ => "",
    };
    let all = words(&format!("{label} {slot} {more}"));
    let query = words(query);
    let mut q = query.split_whitespace().peekable();
    q.peek().is_some() && q.all(|w| all.contains(w))
}

/// The sliders a search finds, in the order the tabs show them (`googles`: for somebody on Google's
/// model, who has a few of their own).
pub fn search(query: &str, googles: bool) -> Vec<&'static Slider> {
    of(googles)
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
        // Which maker somebody is of is chosen by where they are made.
        for s in SLIDERS.iter().filter(|s| s.id != "gnm") {
            let n = SECTIONS.iter().filter(|x| x.sliders.contains(&s.id)).count();
            assert_eq!(n, 1, "{} is in {n} groups", s.id);
        }
        let named: usize = SECTIONS.iter().map(|s| s.sliders.len()).sum();
        assert_eq!(named, SLIDERS.len() - 1, "a group names a slider that isn't there");
        // One of a group tells whose all of it are.
        for sec in &SECTIONS {
            for googles in [false, true] {
                let whose: Vec<bool> = sec.sliders.iter().filter_map(|id| wundur_human::doc::slider(id)).map(|s| s.is_for(googles)).collect();
                assert!(whose.iter().all(|w| *w == whose[0]), "{} has some of each", sec.title);
            }
        }
        for a in &ALIASES {
            assert!(SLIDERS.iter().any(|s| s.id == a.0), "alias for no slider {}", a.0);
        }
    }

    #[test]
    fn hair_has_the_sliders_that_do_something_to_it() {
        let shown = |hair: Option<&str>| ["Undercut", "Shaved side", "Hair shape", "Cut and colour"].map(|t| is_for(t, hair));
        assert_eq!(shown(None), [false, false, false, true]);
        assert_eq!(shown(Some("bob01")), [false, false, false, true]);
        assert_eq!(shown(Some("base_undercut")), [true, true, false, true]);
        assert_eq!(shown(Some("base_swept")), [false, true, true, true]);
        for id in ["base_crop", "base_side_part", "base_bob", "base_waves"] {
            assert_eq!(shown(Some(id)), [false, false, true, true]);
        }
    }

    #[test]
    fn every_slot_has_a_tab() {
        let tabs: Vec<Tab> = SLOTS.iter().map(|s| slot_tab(s.0)).collect();
        assert_eq!(tabs.iter().filter(|t| **t == Tab::Outfit).count(), 10);
        assert!(tabs.contains(&Tab::Hair) && tabs.contains(&Tab::Face));
    }

    #[test]
    fn a_search_finds_by_other_words_and_every_word_counts() {
        let ids = |q: &str| search(q, false).iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(ids("neck sloped"), ["neck_angle"]);
        assert!(ids("posture").contains(&"shoulder_roll"));
        assert!(ids("butt").contains(&"seat"));
        assert!(ids("NOSE").len() == 20, "{:?}", ids("NOSE"));
        assert!(ids("face width").contains(&"cheek_width") && ids("eyebrows sad") == ["brow_inner"]);
        assert!(ids("").is_empty() && ids("   ").is_empty());
        assert!(ids("nose zebra").is_empty());
        // What only one model has is found with its people only.
        assert!(ids("braces") == ["teeth_crooked"] && search("braces", true).is_empty());
        assert!(["teeth_size", "teeth_upper", "teeth_lower"].iter().all(|id| ids("teeth").contains(id) && search("teeth", true).iter().any(|s| s.id == *id)));
        assert!(ids("scan").is_empty() && search("scan", true).len() == 2 && !SLIDERS.iter().any(|s| ids(s.label).iter().any(|id| id.starts_with("gnm"))));
        assert!(finds_slot("jacket", "outer") && finds_slot("clothes", "shoes") && !finds_slot("clothes", "hair"));
    }
}
