//! The `.pose.json` file: what to pose and the stances, the editable source saved beside an
//! exported GLB.
//!
//! ```json
//! {
//!   "format": "wundur-pose", "version": 1,
//!   "model": "trooper.glb",
//!   "props": [{ "name": "rifle", "model": "rifle.glb" }],
//!   "holds": { "arm-l": { "prop": "rifle", "at": [0, -0.1, 0.07] } },
//!   "stances": [{ "name": "aiming", "label": "Aiming",
//!                 "props": { "rifle": { "at": [0, 0.7, 0.3], "turn": [0, 0, 0, 1] } },
//!                 "hands": { "arm-l": { "on": "prop" }, "arm-r": { "on": "placed", "at": [0.2, 0.6, 0.2] } },
//!                 "elbows": { "arm-r": [0.4, 0.5, -0.3] },
//!                 "joints": { "head": [0.07, 0, 0, 0.997] } }]
//! }
//! ```
//!
//! - Model paths are relative to the pose file.
//! - Limbs are named by their upper bone's node (`arm-l`, `upper_arm_L`).
//! - `holds`: where each hand grips a prop, in the prop's frame; the same in every stance.
//! - A stance's `props` place each prop (its pivot `at`, its `turn` as a quaternion, x y z w)
//!   in the model's frame; a prop a stance doesn't place stays where the previous stance had
//!   it (or at the model's origin).
//! - `hands`: `prop` (on its hold), `placed` (at a spot in the model's frame, staying put when
//!   the prop moves), or left out (relaxed: the arm as the joints say).
//! - `elbows`: a spot each holding arm's elbow bends toward (else elbows go back and in).
//! - `joints`: a node's own rotation (head, a free arm, a leg), x y z w.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "wundur-pose";
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseDoc {
    pub format: String,
    pub version: u32,
    pub model: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<PropDoc>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub holds: BTreeMap<String, Hold>,
    #[serde(default)]
    pub stances: Vec<Stance>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropDoc {
    pub name: String,
    pub model: String,
    /// The node of the prop's model that is the prop (default: the one its points hang on, or
    /// the first with a mesh).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hold {
    pub prop: String,
    pub at: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub at: [f32; 3],
    pub turn: [f32; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "lowercase")]
pub enum Hand {
    Prop,
    Placed { at: [f32; 3] },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Stance {
    pub name: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Place>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hands: BTreeMap<String, Hand>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub elbows: BTreeMap<String, [f32; 3]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub joints: BTreeMap<String, [f32; 4]>,
}

impl PoseDoc {
    /// A new file for `model` (a path relative to where the file will be), no props, no stances.
    pub fn new(model: &str) -> PoseDoc {
        PoseDoc { format: FORMAT.into(), version: VERSION, model: model.into(), props: Vec::new(), holds: BTreeMap::new(), stances: Vec::new() }
    }

    pub fn read(path: &Path) -> Result<PoseDoc, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
        PoseDoc::parse(&text)
    }

    pub fn parse(text: &str) -> Result<PoseDoc, String> {
        let doc: PoseDoc = serde_json::from_str(text).map_err(|e| format!("not a pose file: {e}"))?;
        if doc.format != FORMAT {
            return Err(format!("not a pose file (format is \"{}\", not \"{FORMAT}\")", doc.format));
        }
        if doc.version > VERSION {
            return Err(format!("made by a newer Wundur (version {}; this one reads up to {VERSION})", doc.version));
        }
        Ok(doc)
    }

    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).unwrap_or_default();
        s.push('\n');
        s
    }

    /// Write it (through a temporary file, so a crash never leaves half a file).
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn stance(&self, name: &str) -> Option<&Stance> {
        self.stances.iter().find(|s| s.name == name)
    }

    pub fn stance_mut(&mut self, name: &str) -> Option<&mut Stance> {
        self.stances.iter_mut().find(|s| s.name == name)
    }
}

/// Rounded for the file: millimetres, and five places for turns.
pub fn r3(v: [f32; 3]) -> [f32; 3] {
    v.map(|x| (x * 10_000.0).round() / 10_000.0)
}

pub fn r4(v: [f32; 4]) -> [f32; 4] {
    v.map(|x| (x * 100_000.0).round() / 100_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_refuses_others() {
        let mut d = PoseDoc::new("trooper.glb");
        d.props.push(PropDoc { name: "rifle".into(), model: "rifle.glb".into(), node: None });
        d.holds.insert("arm-l".into(), Hold { prop: "rifle".into(), at: [0.0, -0.1, 0.07] });
        let mut s = Stance { name: "aiming".into(), label: "Aiming".into(), ..Default::default() };
        s.props.insert("rifle".into(), Place { at: [0.0, 0.7, 0.3], turn: [0.0, 0.0, 0.0, 1.0] });
        s.hands.insert("arm-l".into(), Hand::Prop);
        s.hands.insert("arm-r".into(), Hand::Placed { at: [0.2, 0.6, 0.2] });
        d.stances.push(s);
        let text = d.to_json();
        assert!(text.contains("\"on\": \"placed\""), "{text}");
        assert_eq!(PoseDoc::parse(&text).unwrap(), d);
        assert!(PoseDoc::parse("{\"format\":\"other\",\"version\":1,\"model\":\"a\"}").is_err());
        assert!(PoseDoc::parse("{\"format\":\"wundur-pose\",\"version\":9,\"model\":\"a\"}").unwrap_err().contains("newer"));
    }
}
