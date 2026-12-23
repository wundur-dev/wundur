//! One look for a whole cast: a look's file beside the characters, given to some or all of them,
//! and taken back. A character open in a tab is changed there, as a step to undo.

use std::path::{Path, PathBuf};

use gpui::{App, AppContext as _, EntityId, Global};
use serde_json::Value;
use wundur_human::kinds::{self, Recipe, is_type};
use wundur_human::world_look::{ENDS, WorldLook, is_look, sliders};
use wundur_human::{CharacterDoc, SLIDERS};

use crate::character_tools::{every_tab, flag, number, object, resolve, shown, tabs, text, value};
use crate::character_view::is_character;

/// How each was drawn before a look was last given.
struct Before(Vec<(PathBuf, WorldLook)>);

impl Global for Before {}

/// What came of giving a look, by name.
#[derive(Debug, Default)]
pub struct Given {
    pub changed: Vec<String>,
    /// Changed in its tab, where there was more that isn't saved.
    pub unsaved: Vec<String>,
    pub same: Vec<String>,
    pub wrong: Vec<String>,
}

impl Given {
    pub fn said(&self) -> String {
        let list = |v: &[String]| v.join(", ");
        let mut out = vec![];
        if !self.changed.is_empty() {
            out.push(format!("Changed {}: {}.", self.changed.len(), list(&self.changed)));
        }
        if !self.unsaved.is_empty() {
            out.push(format!("Not saved yet, with other changes in the tab: {}.", list(&self.unsaved)));
        }
        if !self.same.is_empty() {
            out.push(format!("Had it already: {}.", list(&self.same)));
        }
        if !self.wrong.is_empty() {
            out.push(format!("Not changed: {}.", list(&self.wrong)));
        }
        if out.is_empty() { "There is nobody to give it to.".into() } else { out.join(" ") }
    }
}

/// A character's or a look's name: its file's, without the ending.
pub fn name(path: &Path) -> String {
    let n = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let end = if is_look(path) { ENDS.len() } else if is_type(path) { kinds::ENDS.len() } else if is_character(path) { ".character.json".len() } else { 0 };
    n.get(..n.len() - end).unwrap_or(&n).to_string()
}

fn beside(dir: &Path, is: fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        // macOS leaves files of its own on some drives.
        .filter(|p| is(p) && p.is_file() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"))).collect();
    all.sort();
    all
}

/// The characters in a folder.
pub fn cast(dir: &Path) -> Vec<PathBuf> {
    beside(dir, is_character)
}

/// The looks in a folder that can be read.
pub fn looks(dir: &Path) -> Vec<(PathBuf, WorldLook)> {
    beside(dir, is_look).into_iter().filter_map(|p| { let l = WorldLook::read(&p).ok()?; Some((p, l)) }).collect()
}

/// The types of the person's own in a folder that can be read.
pub fn types(dir: &Path) -> Vec<(PathBuf, Recipe)> {
    beside(dir, is_type).into_iter().filter_map(|p| { let r = Recipe::read(&p).ok().filter(|r| !r.is_empty())?; Some((p, r)) }).collect()
}

/// How many there are to take a look back from.
pub fn given(cx: &App) -> usize {
    cx.try_global::<Before>().map_or(0, |b| b.0.len())
}

/// Give a look to these. Not from inside a tab's own update, which it may have to change.
pub fn give(look: &WorldLook, to: &[PathBuf], cx: &mut App) -> Given {
    let all: Vec<_> = to.iter().map(|p| (p.clone(), look.clone())).collect();
    give_each(&all, cx)
}

/// Give everyone back how they were drawn before a look was last given, and leave all else that
/// was changed since. None: there is nothing to take back.
pub fn take_back(cx: &mut App) -> Option<Given> {
    let was = cx.try_global::<Before>().filter(|b| !b.0.is_empty())?.0.clone();
    let done = give_each(&was, cx);
    // Those it couldn't be given back to can still have it.
    let left = was.into_iter().filter(|(p, _)| { let who = format!("{} (", name(p)); done.wrong.iter().any(|w| w.starts_with(&who)) }).collect();
    cx.set_global(Before(left));
    Some(done)
}

fn give_each(all: &[(PathBuf, WorldLook)], cx: &mut App) -> Given {
    let (mut out, mut before) = (Given::default(), vec![]);
    for (path, look) in all {
        let who = name(path);
        match give_one(path, look, cx) {
            Ok((was, now, saved)) => {
                if was == now {
                    out.same.push(who);
                    continue;
                }
                before.push((path.clone(), WorldLook::of(&was.settings)));
                if saved { out.changed.push(who) } else { out.unsaved.push(who) }
            }
            Err(e) => out.wrong.push(format!("{who} ({e})")),
        }
    }
    if !before.is_empty() {
        cx.set_global(Before(before));
    }
    out
}

/// The character before and after, and whether that is in its file.
fn give_one(path: &Path, look: &WorldLook, cx: &mut App) -> Result<(CharacterDoc, CharacterDoc, bool), String> {
    let drawn = |d: &CharacterDoc| d.drawn(look);
    let (open, _) = tabs(path, EntityId::from(0u64), cx);
    let Some((view, window)) = open.first().cloned() else {
        let was = CharacterDoc::read(path)?;
        let now = drawn(&was);
        if now != was {
            now.write(path)?;
        }
        return Ok((was, now, true));
    };
    let done = cx.update_window(window, |_, window, cx| view.update(cx, |v, cx| {
        v.sync(window, cx);
        if let Some(e) = v.failed() {
            return Err(e.to_string());
        }
        let was = v.doc().clone();
        let now = drawn(&was);
        let saved = now == was || v.wear_look(now.clone(), window, cx)?;
        Ok((was, now, saved))
    })).map_err(|_| "its tab can't be reached".to_string())??;
    for (other, window) in open.into_iter().skip(1) {
        let _ = cx.update_window(window, |_, window, cx| other.update(cx, |v, cx| v.sync(window, cx)));
    }
    Ok(done)
}

/// The agent's tool: save a look, change it, give it to characters, take it back.
pub fn call(cwd: &Path, args: &Value, cx: &mut App) -> Result<String, String> {
    let done = run(cwd, args, cx);
    // Tabs list what is beside them.
    for (view, _) in every_tab(cx) {
        view.update(cx, |v, cx| v.find_looks(cx));
    }
    done
}

fn run(cwd: &Path, args: &Value, cx: &mut App) -> Result<String, String> {
    if flag(args, "undo") == Some(true) {
        return take_back(cx).map(|g| format!("Everyone is drawn as before the look was last given. {}", g.said())).ok_or("There is no look to take back.".into());
    }
    let character = |given: &str| {
        let path = resolve(cwd, given);
        if is_character(&path) && path.is_file() { Ok(path) } else { Err(format!("{given}: no such .character.json file.")) }
    };
    let from = text(args, "from").map(character).transpose()?;
    // Who gets it is known before anything is written.
    let list: Vec<String> = match args.get("to") {
        None | Some(Value::Null) => vec![],
        Some(Value::String(s)) => s.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string).ok_or("to is a list of .character.json paths, or all.")).collect::<Result<_, _>>()?,
        _ => return Err("to is a list of .character.json paths, or all.".into()),
    };
    let everyone = list.len() == 1 && list[0].eq_ignore_ascii_case("all");
    let mut to = if everyone { vec![] } else { list.iter().map(|p| character(p)).collect::<Result<Vec<_>, _>>()? };
    let given = text(args, "look").ok_or("Which look? Give its name (noir) or its path (art/noir.look.json) as look.")?;
    let path = if is_look(Path::new(given)) {
        resolve(cwd, given)
    } else {
        // By its name alone it is beside the characters.
        let dir = from.as_ref().or(to.first()).and_then(|p| p.parent()).unwrap_or(cwd);
        dir.join(format!("{given}{ENDS}"))
    };
    let dir = path.parent().unwrap_or(cwd).to_path_buf();
    if everyone {
        to = cast(&dir);
        if to.is_empty() {
            return Err(format!("There is no character beside {}: give their paths as to.", shown(cwd, &path)));
        }
    }
    let there = path.exists();
    let mut look = match &from {
        Some(p) => {
            if there && WorldLook::read(&path).is_err() {
                return Err(format!("{} is there already and isn't a look: choose another name.", shown(cwd, &path)));
            }
            let doc = match tabs(p, EntityId::from(0u64), cx).0.first() {
                Some(t) => t.0.read(cx).doc().clone(),
                None => CharacterDoc::read(p)?,
            };
            WorldLook::of(&doc.settings)
        }
        None if there => WorldLook::read(&path).map_err(|e| format!("Couldn't read {}: {e}.", shown(cwd, &path)))?,
        None => {
            let have = looks(&dir).iter().map(|l| name(&l.0)).collect::<Vec<_>>().join(", ");
            return Err(format!("There is no {}. {} from: a character makes one of how that one is drawn.", shown(cwd, &path), if have.is_empty() { "No look is there yet.".into() } else { format!("There: {have}.") }));
        }
    };
    let was = look.clone();
    let wrong = |id: &str| format!("A look has no \"{id}\". It has: {}.", sliders().map(|s| s.id).collect::<Vec<_>>().join(", "));
    for (id, v) in object(args, "settings")? {
        if v.is_null() {
            // Left to each character.
            if !look.set(&id, None) {
                return Err(wrong(&id));
            }
            continue;
        }
        let s = sliders().find(|s| s.id == id).ok_or_else(|| wrong(&id))?;
        let x = number(&v).filter(|x| (s.min..=s.max).contains(x)).ok_or_else(|| format!("{id} is a number from {} to {} (null: left to each character).", s.min, s.max))?;
        look.set(&id, Some(x));
    }
    let mut out = String::new();
    if from.is_some() || look != was {
        look.write(&path).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
        out.push_str(&format!("Saved {}. ", shown(cwd, &path)));
    }
    let set: Vec<String> = look.all().filter(|(s, v)| *v != s.usual).map(|(s, v)| format!("{} {}", s.id, value(v))).collect();
    let free: Vec<&str> = sliders().filter(|s| !look.all().any(|x| x.0.id == s.id)).map(|s| s.id).collect();
    out.push_str(&format!("The look {}: {}{}.", name(&path), if set.is_empty() { "every style slider at its usual".into() } else { set.join(", ") }, if free.is_empty() { String::new() } else { format!("; left to each character: {}", free.join(", ")) }));
    if !to.is_empty() {
        out.push_str(&format!("\n{} undo: true takes it back.", give(&look, &to, cx).said()));
    }
    Ok(out)
}

/// What a look can have, for `character_options`.
pub fn told() -> String {
    format!("A look for a whole cast (character_look) has these and leaves everything else: {}\n", SLIDERS.iter().filter(|s| wundur_human::world_look::is_style(s)).map(|s| s.id).collect::<Vec<_>>().join(", "))
}
