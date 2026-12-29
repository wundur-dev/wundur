//! A look for everyone in a game: how characters are drawn, apart from who they are.
//!
//! It is a file beside them (`noir.look.json`) with the sliders of style alone: painting, ink,
//! outlines, stylized shapes. Given to a character it sets those and leaves the rest, so a cast
//! made one at a time looks like it comes from one hand.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::doc::{GOOGLES, SLIDERS, Settings, Slider, slider};

/// What the name of a look's file ends in.
pub const ENDS: &str = ".look.json";
const FORMAT: &str = "wundur-look";

/// Of style, and in no group of it.
const OTHERS: [&str; 9] = ["hair_ink", "hair_ink_width", "pores", "brow_soft", "eye_light", "eye_light_size", "eye_light_side", "gnm_real", "gnm_line"];

/// Whether a slider is about how everyone is drawn, not about this one.
pub fn is_style(s: &Slider) -> bool {
    s.group == "Style" || s.id == "stylized" || s.id.starts_with("toon_") || s.id.starts_with("paint_") || OTHERS.contains(&s.id)
}

/// Every slider a look can have.
pub fn sliders() -> impl Iterator<Item = &'static Slider> {
    SLIDERS.iter().filter(|s| is_style(s))
}

/// What a look sets. One that isn't in it is left to each character.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldLook(BTreeMap<&'static str, f32>);

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    settings: BTreeMap<String, f32>,
}

impl WorldLook {
    /// How this one is drawn.
    pub fn of(s: &Settings) -> WorldLook {
        WorldLook(sliders().filter(|x| s.is_googles() || x.group != GOOGLES).map(|x| (x.id, s.of(x.id))).collect())
    }

    /// The same person, drawn so.
    pub fn on(&self, mut s: Settings) -> Settings {
        let googles = s.is_googles();
        for (id, v) in self.0.iter().filter(|x| googles || slider(x.0).is_some_and(|x| x.group != GOOGLES)) {
            s.set(id, *v);
        }
        s
    }

    /// Set one of its sliders, or leave it to each character. Whether it is one a look has.
    pub fn set(&mut self, id: &str, to: Option<f32>) -> bool {
        let Some(s) = sliders().find(|s| s.id == id) else { return false };
        match to {
            Some(v) => { self.0.insert(s.id, if v.is_finite() { v.clamp(s.min, s.max) } else { s.usual }); }
            None => { self.0.remove(s.id); }
        }
        true
    }

    /// Everything it sets.
    pub fn all(&self) -> impl Iterator<Item = (&'static Slider, f32)> {
        SLIDERS.iter().filter_map(|s| Some((s, *self.0.get(s.id)?)))
    }

    pub fn parse(text: &str) -> Result<WorldLook, String> {
        let f: File = serde_json::from_str(text).map_err(|e| format!("it isn't a look: {e}"))?;
        if f.format != FORMAT {
            return Err("it isn't a look".into());
        }
        let mut out = WorldLook::default();
        // One a later Wundur has is passed over.
        for (id, v) in &f.settings {
            out.set(id, Some(*v));
        }
        Ok(out)
    }

    pub fn read(path: &Path) -> Result<WorldLook, String> {
        WorldLook::parse(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let f = File { format: FORMAT.into(), version: 1, settings: self.0.iter().map(|(k, v)| (k.to_string(), *v)).collect() };
        std::fs::write(path, serde_json::to_string_pretty(&f).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())
    }
}

/// Whether `path` is a look's file.
pub fn is_look(path: &Path) -> bool {
    path.file_name().is_some_and(|n| { let n = n.to_string_lossy().to_lowercase(); n.len() > ENDS.len() && n.ends_with(ENDS) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_changes_how_someone_is_drawn_and_not_who_they_are() {
        let ada = Settings::default().with("age", 61.0).with("jaw", 0.4).with("tone", 0.3).with("outline", 0.6).with("toon_eyes", 0.5).with("paint_lines", 0.7).with("hair_ink", 0.4);
        let look = WorldLook::of(&ada);
        let bo = Settings::default().with("age", 30.0).with("nose_width", -0.5).with("outline", 0.1).with("painted", 1.0);
        let drawn = look.on(bo);
        for s in &SLIDERS {
            assert_eq!(drawn.of(s.id), if is_style(s) { ada.of(s.id) } else { bo.of(s.id) }, "{}", s.id);
        }
        // And back, from what it had.
        assert_eq!(WorldLook::of(&bo).on(drawn), bo);
        assert!(sliders().count() > 40 && !sliders().any(|s| matches!(s.id, "age" | "skin_hue" | "beard" | "horn_long" | "freckles")));
    }

    #[test]
    fn a_file_has_what_it_sets_and_leaves_the_rest() {
        let mut look = WorldLook::default();
        assert!(look.set("outline", Some(9.0)) && look.set("ink", Some(0.5)) && look.set("bold", Some(0.2)) && look.set("bold", None) && !look.set("age", Some(40.0)));
        assert_eq!(look.all().map(|x| (x.0.id, x.1)).collect::<Vec<_>>(), [("ink", 0.5), ("outline", 1.0)]);
        let path = std::env::temp_dir().join(format!("wundur-{}{ENDS}", std::process::id()));
        look.write(&path).unwrap();
        assert_eq!(WorldLook::read(&path).unwrap(), look);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(look.on(Settings::default().with("bold", 0.7)).of("bold"), 0.7);
        assert!(WorldLook::parse(r#"{"format":"wundur-character","version":1,"settings":{}}"#).is_err() && WorldLook::parse("{}").is_err());
        assert_eq!(WorldLook::parse(r#"{"format":"wundur-look","version":1,"settings":{"glow":1,"age":3}}"#).unwrap(), WorldLook::default());
        assert!(is_look(Path::new("a/Noir.look.json")) && !is_look(Path::new("a/.look.json")) && !is_look(Path::new("a/ada.character.json")));
    }
}
