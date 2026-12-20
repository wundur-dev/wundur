//! The `.character.json` file: what the sliders say, so a character can be opened again.
//!
//! ```json
//! { "format": "wundur-character", "version": 1,
//!   "settings": { "age": 25, "weight": 0.5, "muscle": 0.5, "waist": 0, "head": 0 },
//!   "clips": "walks.glb" }
//! ```
//!
//! - A setting left out has its usual value; one out of range is brought into it.
//! - `clips`: a GLB whose animations it plays, relative to this file (or absolute).
//! - What this version doesn't know is kept when the file is saved.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const FORMAT: &str = "wundur-character";
pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Years.
    pub age: f32,
    /// 0 to 1, 0.5 average.
    pub weight: f32,
    pub muscle: f32,
    /// -1 narrow to 1 wide.
    pub waist: f32,
    /// -1 small to 1 large.
    pub head: f32,
}

impl Default for Settings {
    fn default() -> Self {
        let d = |id| slider(id).unwrap().usual;
        Settings { age: d("age"), weight: d("weight"), muscle: d("muscle"), waist: d("waist"), head: d("head") }
    }
}

/// A setting a person drags.
pub struct Slider {
    pub id: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub usual: f32,
}

pub const SLIDERS: [Slider; 5] = [
    Slider { id: "age", label: "Age", min: 18.0, max: 90.0, usual: 25.0 },
    Slider { id: "weight", label: "Weight", min: 0.0, max: 1.0, usual: 0.5 },
    Slider { id: "muscle", label: "Muscle", min: 0.0, max: 1.0, usual: 0.5 },
    Slider { id: "waist", label: "Waist", min: -1.0, max: 1.0, usual: 0.0 },
    Slider { id: "head", label: "Head size", min: -1.0, max: 1.0, usual: 0.0 },
];

pub fn slider(id: &str) -> Option<&'static Slider> {
    SLIDERS.iter().find(|s| s.id == id)
}

impl Settings {
    fn slot(&mut self, id: &str) -> Option<&mut f32> {
        Some(match id {
            "age" => &mut self.age,
            "weight" => &mut self.weight,
            "muscle" => &mut self.muscle,
            "waist" => &mut self.waist,
            "head" => &mut self.head,
            _ => return None,
        })
    }

    pub fn get(&self, id: &str) -> Option<f32> {
        { *self }.slot(id).copied()
    }

    /// Set a slider, within its range. Whether there is one called `id`.
    pub fn set(&mut self, id: &str, value: f32) -> bool {
        let (Some(s), Some(slot)) = (slider(id), self.slot(id)) else { return false };
        *slot = if value.is_finite() { value.clamp(s.min, s.max) } else { s.usual };
        true
    }

    /// Every setting within its range.
    pub fn in_range(mut self) -> Settings {
        for s in &SLIDERS {
            self.set(s.id, self.get(s.id).unwrap_or(s.usual));
        }
        self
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
        let mut d: CharacterDoc = serde_json::from_str(text).map_err(|e| format!("it isn't a character file: {e}"))?;
        if d.format != FORMAT {
            return Err(format!("it isn't a character file (its format is \"{}\")", d.format));
        }
        if d.version > VERSION {
            return Err("it was made by a newer Wundur".into());
        }
        d.settings = d.settings.in_range();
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
        assert_eq!((d.settings.age, d.settings.weight), (40.0, 0.5));
        assert!(d.settings.set("waist", -0.25) && !d.settings.set("wings", 1.0));
        let again = CharacterDoc::parse(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(again, d);
        assert_eq!(again.other["hair"], "braid");
    }

    #[test]
    fn out_of_range_settings_are_brought_in_and_other_files_refused() {
        let d = CharacterDoc::parse(r#"{"format":"wundur-character","version":1,"settings":{"age":4,"waist":-9,"head":7}}"#).unwrap();
        assert_eq!((d.settings.age, d.settings.waist, d.settings.head), (18.0, -1.0, 1.0));
        assert_eq!(CharacterDoc::parse(" \n").unwrap(), CharacterDoc::default());
        assert!(CharacterDoc::parse(r#"{"format":"wundur-pose","version":1}"#).is_err());
        assert!(CharacterDoc::parse(r#"{"format":"wundur-character","version":2}"#).unwrap_err().contains("newer"));
        assert!(CharacterDoc::parse("{").is_err());
    }
}
