//! The skills that come with Wundur (`crates/wundur-core/skills/<name>/SKILL.md`, in the usual
//! format), built into the app, so they are always the ones this version was made with.
//!
//! Every agent Wundur runs gets them from its tool server (`wundur-mcp`), as the tool
//! [`TOOL`]: nothing is written into an agent's own folders. The Skills tab lists them too, and
//! opens a copy kept in Wundur's settings folder.

use std::path::Path;

use serde_json::{Value, json};

use crate::frontmatter;
use crate::skills::{Entry, Group, Kind};

/// The tool that hands them over.
pub const TOOL: &str = "read_skill";

/// Each skill's folder, and its files (name and text); made by build.rs.
static SHIPPED: &[(&str, &[(&str, &str)])] = include!(concat!(env!("OUT_DIR"), "/shipped_skills.rs"));

pub struct Skill {
    pub name: &'static str,
    pub description: String,
    /// SKILL.md and what lies beside it.
    pub files: &'static [(&'static str, &'static str)],
}

pub fn all() -> Vec<Skill> {
    let about = |files: &[(&str, &str)]| files.iter().find(|f| f.0 == "SKILL.md").and_then(|f| frontmatter::parse(f.1).description);
    SHIPPED.iter().map(|&(name, files)| Skill { name, description: about(files).unwrap_or_default(), files }).collect()
}

/// [`TOOL`] as MCP describes it: the description says what each skill is for, as an agent's own
/// list of skills would.
pub fn tool() -> Value {
    let skills = all();
    let list: String = skills.iter().map(|s| format!("\n- {}: {}", s.name, s.description)).collect();
    json!({
        "name": TOOL,
        // In every session from the start, not waiting to be searched for: it is how an agent
        // knows the skills are there.
        "_meta": { "anthropic/alwaysLoad": true },
        "description": format!("Read a skill that comes with Wundur: instructions for a whole job with its tools. When the person asks for one of these, read its skill before anything else, then follow it. Free.{list}"),
        "inputSchema": {
            "type": "object",
            "properties": {
                "skill": { "type": "string", "enum": skills.iter().map(|s| s.name).collect::<Vec<_>>(), "description": "Which skill." },
                "file": { "type": "string", "description": "Another file of the skill's that its instructions name (default: SKILL.md)." },
            },
            "required": ["skill"],
        },
    })
}

/// The text a call of [`TOOL`] asks for, or what is wrong with the call.
pub fn read(args: &Value) -> Result<&'static str, String> {
    let of = |key: &str| args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let skills = all();
    let names = || skills.iter().map(|s| s.name).collect::<Vec<_>>().join(", ");
    let skill = skills.iter().find(|s| Some(s.name) == of("skill")).ok_or_else(|| format!("Say which skill. There are: {}.", names()))?;
    let file = of("file").unwrap_or("SKILL.md");
    let found = skill.files.iter().find(|f| f.0 == file);
    found.map(|f| f.1).ok_or_else(|| format!("{} has no {file}. It has: {}.", skill.name, skill.files.iter().map(|f| f.0).collect::<Vec<_>>().join(", ")))
}

/// The Skills tab's group of them, to read only. Their files are written into `dir` (a folder of
/// Wundur's own) for the tab to open, where they aren't already as they should be.
pub fn group(dir: &Path) -> std::io::Result<Group> {
    let mut entries = Vec::new();
    for s in all() {
        let folder = dir.join(s.name);
        std::fs::create_dir_all(&folder)?;
        for (file, text) in s.files {
            let path = folder.join(file);
            if std::fs::read_to_string(&path).ok().as_deref() != Some(*text) {
                std::fs::write(path, text)?;
            }
        }
        entries.push(Entry { kind: Kind::Skill, name: s.name.into(), description: s.description, path: folder.join("SKILL.md"), read_only: true });
    }
    Ok(Group { key: "wundur".into(), title: "Comes with Wundur".into(), entries, folded: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_a_proper_header_and_can_be_read() {
        let skills = all();
        assert!(skills.iter().any(|s| s.name == "character-from-picture"));
        for s in &skills {
            let text = read(&json!({ "skill": s.name })).unwrap();
            let header = frontmatter::parse(text);
            assert_eq!(header.name.as_deref(), Some(s.name), "the name is its folder's");
            // The limit agents put on a skill's description.
            assert!((40..=1024).contains(&s.description.chars().count()), "{}", s.name);
            assert!(header.body.lines().count() < 200, "{}: a long skill is followed badly", s.name);
            assert!(tool()["description"].as_str().unwrap().contains(&s.description));
        }
    }

    /// A page an agent is sent to and can't open is worse than none; one nobody names is never read.
    #[test]
    fn every_page_named_is_there_and_every_page_is_named() {
        let skills = all();
        let builder = skills.iter().find(|s| s.name == "character-builder").unwrap();
        assert!(builder.files.len() > 4);
        for s in &skills {
            for (file, text) in s.files {
                let named = text.split('`').skip(1).step_by(2).filter(|w| w.ends_with(".md") && w.chars().all(|c| c.is_ascii_lowercase() || c == '-' || c == '.'));
                for page in named {
                    assert!(s.files.iter().chain(builder.files).any(|f| f.0 == page), "{} {file} names {page}", s.name);
                }
                assert!(*file == "SKILL.md" || read(&json!({ "skill": s.name })).unwrap().contains(&format!("`{file}`")), "{} {file}", s.name);
            }
        }
    }

    /// The page `game-craft` keeps, and the note in every starter project that sends agents to it.
    #[test]
    fn a_new_game_is_pointed_at_its_record() {
        let skill = read(&json!({ "skill": "game-craft" })).unwrap();
        for heading in ["## Decided", "## Made up, not agreed yet", "## Open", "## Not now"] {
            assert!(skill.contains(heading), "{heading}");
        }
        for (engine, notes) in [
            ("godot", include_str!("../../../packs/engines/godot/template/common/AGENTS.md")),
            ("phaser", include_str!("../../../packs/engines/phaser/template/common/AGENTS.md")),
            ("threejs", include_str!("../../../packs/engines/threejs/template/common/AGENTS.md")),
            ("unity", include_str!("../../../packs/engines/unity/template/common/AGENTS.md")),
        ] {
            assert!(notes.contains("`GAME.md`") && notes.contains("`game-craft`"), "{engine}");
        }
    }

    #[test]
    fn a_wrong_call_says_what_there_is() {
        assert!(read(&json!({})).unwrap_err().contains("character-from-picture"));
        assert!(read(&json!({ "skill": "character-from-picture", "file": "../x" })).unwrap_err().contains("SKILL.md"));
    }

    #[test]
    fn the_tabs_copies_are_kept_as_shipped() {
        let dir = std::env::temp_dir().join(format!("wundur-shipped-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = group(&dir).unwrap().entries[0].path.clone();
        std::fs::write(&path, "from an older version").unwrap();
        let group = group(&dir).unwrap();
        assert!(group.entries.iter().all(|e| e.read_only));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), read(&json!({ "skill": group.entries[0].name })).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
