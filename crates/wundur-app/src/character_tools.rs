//! The agent's hands on the character builder: `character_new`, `character_edit`,
//! `character_match`, `character_view`, `character_look`, `character_motion`, `character_export`, `character_options` and
//! `show_character`.
//!
//! An agent and the person work on one character together. A change goes into the character's
//! open tab (opened if need be), as a step the person can undo, and is saved; pictures are
//! drawn from what the tab holds, sliders moved and not yet saved included. What the person
//! changed since the agent last looked is told in every answer.

use std::path::{Path, PathBuf};

use gpui_kit::{AnyWindowHandle, App, AppContext as _, AsyncApp, Context, Entity, EntityId, Global, WeakEntity, Window};
use serde_json::{Map, Value, json};
use wundur_human::body::limited;
use wundur_human::moods::{self, Faces, MOODS, PARTS};
use wundur_human::mouth;
use wundur_human::contact::{ClipRules, HANDS, MOST as FURTHEST, Motion, PLACES, touch, touches};
use wundur_human::wear::{credit_lines, credits, item, items};
use wundur_human::doc::Picture;
use wundur_human::{HANDLES, creases, handles, likeness};
use wundur_human::tattoo::{self, Art, Lettering, Tattoo};
use wundur_human::wound;
use wundur_human::{bodies, people, CharacterDoc, export, Clips, Color, Cut, Fabric, Finish, Fit, Front, Neck, Pattern, Human, SLIDERS, SLOTS, STYLES, Settings, has_fit, is_clothes, is_on_head, is_under};
use wundur_render::glam::Vec3;
use wundur_render::gltf::{Alpha, Model};
use wundur_render::pose::Scene;
use wundur_render::view::{FrameSpec, Orbit};
use wundur_render::{Look, Rig, View};

use wundur_human::kinds::{self, KINDS, Recipe};
use wundur_gnm::{Does, Somebody};
use crate::character_cast::{looks, types};
use crate::agent_session::{AgentSession, SessionEvent};
use crate::character_view::{CharacterView, Part, is_character};
use crate::hooks::Reply;

/// Pictures in one sheet, and across it.
const MOST: usize = 8;
const ACROSS: usize = 4;

/// A tab with a character in it, the session it is beside, and its window.
struct Open(WeakEntity<CharacterView>, EntityId, AnyWindowHandle);

#[derive(Default)]
struct OpenTabs(Vec<Open>);

impl Global for OpenTabs {}

/// A character's tab is made: the tools can find it.
pub fn opened(view: WeakEntity<CharacterView>, session: EntityId, window: AnyWindowHandle, cx: &mut App) {
    let tabs = &mut cx.default_global::<OpenTabs>().0;
    tabs.retain(|t| t.0.upgrade().is_some());
    tabs.push(Open(view, session, window));
}

/// The tabs `path` is open in, those beside `session` first; and whether there are such.
pub(crate) fn tabs(path: &Path, session: EntityId, cx: &App) -> (Vec<(Entity<CharacterView>, AnyWindowHandle)>, bool) {
    let all = cx.try_global::<OpenTabs>().map(|t| t.0.as_slice()).unwrap_or_default();
    let mut found: Vec<_> = all.iter().filter_map(|t| Some((t.0.upgrade()?, t.1 == session, t.2))).filter(|t| t.0.read(cx).path == path).collect();
    found.sort_by_key(|t| !t.1);
    let own = found.first().is_some_and(|t| t.1);
    (found.into_iter().map(|t| (t.0, t.2)).collect(), own)
}

/// Every character's tab there is.
pub(crate) fn every_tab(cx: &App) -> Vec<(Entity<CharacterView>, AnyWindowHandle)> {
    cx.try_global::<OpenTabs>().map(|t| t.0.iter().filter_map(|t| Some((t.0.upgrade()?, t.2))).collect()).unwrap_or_default()
}

/// Whether `path` is open in a tab other than `but`.
pub fn is_open(path: &Path, but: EntityId, cx: &App) -> bool {
    let all = cx.try_global::<OpenTabs>().map(|t| t.0.as_slice()).unwrap_or_default();
    // The one asking can't be read now.
    all.iter().filter(|t| t.0.entity_id() != but).filter_map(|t| t.0.upgrade()).any(|v| v.read(cx).path == path)
}

/// Run one of the tools for a session's agent, and answer.
pub fn call(session: Entity<AgentSession>, tool: String, args: Value, reply: Option<Reply>, cx: &mut App) {
    let cwd = session.read(cx).cwd().to_path_buf();
    if tool == "character_look" {
        let (text, error) = match crate::character_cast::call(&cwd, &args, cx) {
            Ok(t) => (t, false),
            Err(e) => (e, true),
        };
        if let Some(reply) = reply {
            reply.send(&json!({ "text": text, "error": error }).to_string());
        }
        return;
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        // A match is worked out first, and is then a change like any other.
        let (mut tool, mut args, mut told) = (tool, args, String::new());
        let mut wrong = None;
        if tool == "character_match" {
            let from = cx.update(|cx| {
                let path = named(&cwd, &args)?;
                let doc = match tabs(&path, session.entity_id(), cx).0.first() {
                    Some(t) => t.0.read(cx).doc().clone(),
                    None => CharacterDoc::read(&path)?,
                };
                Ok::<_, String>((path, doc))
            });
            let (cwd, given) = (cwd.clone(), args.clone());
            match cx.background_spawn(async move { from.and_then(|(path, doc)| matched(&cwd, &path, &doc, &given)) }).await {
                Ok((change, said)) => (tool, args, told) = ("character_edit".into(), change, said),
                Err(e) => wrong = Some(e),
            }
        }
        // All of the call is checked before any of it is done: a view it can't draw mustn't
        // leave a change behind.
        let checked = cx.update(|cx| {
            let path = if tool == "character_new" { new_path(&cwd, &args) } else { named(&cwd, &args) };
            let tab = path.ok().and_then(|p| tabs(&p, session.entity_id(), cx).0.first().map(|t| t.0.read(cx).doc().clone()));
            check(&cwd, &tool, &args, tab.as_ref())
        });
        let checked = match wrong.map_or(checked, Err) {
            Ok(Some((file, name))) => cx.background_spawn(async move { clips_of(file.as_deref()).and_then(|c| find_clip(&c.list(), &name)).map(drop) }).await,
            other => other.map(drop),
        };
        // Opening the tab takes a turn of the window's, so what it is told comes after.
        let begun = match checked {
            Ok(()) => cx.update(|cx| begin(&session, &cwd, &tool, &args, cx)),
            Err(e) => Err(e),
        };
        let job = match begun {
            Ok(path) => cx.update(|cx| act(&cwd, &tool, &args, path, session.entity_id(), cx)),
            Err(e) => Err(e),
        };
        std::thread::spawn(move || {
            let done = job.and_then(|job| match tool.as_str() {
                "character_export" => export(&cwd, &args, job),
                "character_motion" => motion(&cwd, &args, job).map(|text| (text, None)),
                _ => finish(&cwd, &args, tool != "show_character", job),
            });
            let (text, error, picture) = match done {
                Ok((text, picture)) => (format!("{told}{text}"), false, picture),
                Err(e) => (e, true, None),
            };
            let images = crate::tool_runs::images_as_content(picture.as_slice());
            if let Some(reply) = reply {
                reply.send(&json!({ "text": text, "error": error, "images": images }).to_string());
            }
        });
    })
    .detach();
}

/// The names in a list with commas between them. Some names have a comma of their own
/// ("Sitting, talking"): what is one whole name is never read as two.
fn names_in<'a>(list: &[(String, f32)], given: &'a str) -> Vec<&'a str> {
    let bare = |s: &'a str| s.trim().trim_matches(['"', '\'']).trim();
    let mut names = Vec::new();
    let mut rest = given;
    while !rest.is_empty() {
        let ends = rest.match_indices(',').map(|c| c.0).chain([rest.len()]).collect::<Vec<_>>();
        let whole = ends[1..].iter().rev().find(|&&e| list.iter().any(|c| c.0.eq_ignore_ascii_case(bare(&rest[..e]))));
        let end = *whole.unwrap_or(&ends[0]);
        names.push(bare(&rest[..end]));
        rest = rest.get(end + 1..).unwrap_or("");
    }
    names
}

/// The animations to go with an export: none, all, or those named.
fn chosen_clips(list: &[(String, f32)], v: Option<&Value>) -> Result<Vec<usize>, String> {
    let names: Vec<&str> = match v {
        None | Some(Value::Null) => vec![],
        Some(Value::String(s)) => names_in(list, s),
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().ok_or("animations are names.")).collect::<Result<_, _>>()?,
        _ => return Err("animations is all, none, or names with commas between them.".into()),
    };
    let names: Vec<&str> = names.into_iter().map(str::trim).filter(|n| !n.is_empty()).collect();
    match names[..] {
        [one] if one.eq_ignore_ascii_case("none") => Ok(vec![]),
        [one] if one.eq_ignore_ascii_case("all") => Ok((0..list.len()).collect()),
        _ => {
            let mut all = names.into_iter().map(|n| find_clip(list, n)).collect::<Result<Vec<_>, _>>()?;
            let mut seen = std::collections::HashSet::new();
            all.retain(|i| seen.insert(*i));
            Ok(all)
        }
    }
}

/// Which ready faces go with an export: all of them, none, or those named.
fn chosen_faces(all: &Faces, v: Option<&Value>) -> Result<Vec<&'static str>, String> {
    let names: Vec<&str> = match v {
        None | Some(Value::Null | Value::Bool(true)) => vec!["all"],
        Some(Value::Bool(false)) => vec![],
        Some(Value::String(s)) => s.split(',').collect(),
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().ok_or("faces are names.")).collect::<Result<_, _>>()?,
        _ => return Err("faces is all, none, or names with commas between them.".into()),
    };
    let names: Vec<&str> = names.into_iter().map(str::trim).filter(|n| !n.is_empty()).collect();
    match names[..] {
        [one] if one.eq_ignore_ascii_case("none") => Ok(vec![]),
        [one] if one.eq_ignore_ascii_case("all") => Ok(all.ready()),
        _ => names.into_iter().map(|n| all.named(n).filter(|n| all.parts(n).is_some()).ok_or_else(|| format!("There is no whole face \"{n}\". There are: {}.", all.ready().join(", ")))).collect(),
    }
}

/// How far a blink still has to go with each of those faces that has the lids part of the way down.
fn shares(all: &Faces, faces: &[&'static str]) -> Option<String> {
    let of = |n: &&'static str| { let shut = all.shut(n); (shut[0] > 0.0 && shut[0] == shut[1] && shut[0] < 1.0).then(|| format!("{} with {n}", value(1.0 - shut[0]))) };
    let said: Vec<String> = faces.iter().filter_map(of).collect();
    (!said.is_empty()).then(|| said.join(", "))
}

/// Write a character as a GLB, and show what the file holds, read back from it.
fn export(cwd: &Path, args: &Value, job: Job) -> Result<(String, Option<PathBuf>), String> {
    let Job::Tell { path, doc, said, .. } = job else { return Err("Nothing to export.".into()) };
    if doc.settings.is_googles() {
        return Err("This character is on Google's model, and those can't be exported yet.".into());
    }
    let to = match text(args, "path") {
        Some(p) => resolve(cwd, p),
        None => export_path(&path),
    };
    if !to.extension().is_some_and(|e| e.eq_ignore_ascii_case("glb")) {
        return Err(format!("{} must end in .glb: that is the only kind written so far.", shown(cwd, &to)));
    }
    if to.exists() && flag(args, "replace") != Some(true) && !export::ours(&to) {
        return Err(format!("{} is there already and isn't an exported character: give another path, or replace: true to write over it.", shown(cwd, &to)));
    }
    let whole = |key: &str, least: f32, most: f32| match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => number(v).filter(|n| (least..=most).contains(n)).map(Some).ok_or(format!("{key} is a number from {least} to {most}.")),
    };
    let triangles = whole("triangles", 3000.0, 1_000_000.0)?.map(|n| n as usize);
    let texture = whole("texture", 256.0, 4096.0)?.map_or(2048, |n| n as u32);
    let shots = if text(args, "views").is_some() { shots(args)?.unwrap_or_default() } else { ["front", "back", "face"].map(shot_of).into_iter().collect::<Result<_, _>>()? };
    if shots.contains(&Shot::Panel) {
        return Err("The pictures are of the file that is written, which the panel doesn't show: name angles.".into());
    }
    let helpers = flag(args, "helpers").unwrap_or(true) && doc.settings.of("natural_joints") > 0.0;
    let script = match flag(args, "unity_script") {
        Some(true) if !helpers => return Err("unity_script is for the bones that help joints bend, which this export has none of: turn the character's natural_joints on (character_edit), and leave helpers on.".into()),
        Some(true) => Some(unity_script_path(&to)),
        _ => None,
    };
    if let Some(s) = script.as_ref().filter(|s| flag(args, "replace") != Some(true) && std::fs::read_to_string(s).is_ok_and(|t| t != export::UNITY_JOINTS)) {
        return Err(format!("{} is there already and is different, changed or of another version: replace: true writes over it.", shown(cwd, s)));
    }
    let clips = clips_of(doc.clips_path(path.parent().unwrap_or(cwd)).as_deref())?;
    let chosen = chosen_clips(&clips.list(), args.get("animations"))?;
    let mut human = Human::new(doc.settings);
    let no_face = human.own_faces(&doc.faces);
    let faces = chosen_faces(human.faces(), args.get("faces"))?;
    let (speech, capture) = (flag(args, "speech").unwrap_or(true), flag(args, "capture").unwrap_or(false));
    human.dress(&doc.wear);
    let not_inked = human.tattoo(&doc.tattoos, path.parent().unwrap_or(cwd));
    let done = export::write(&doc, &mut human, &clips, &to, &export::Options { triangles, texture, clips: chosen, fit: flag(args, "fit").unwrap_or(true), speech, faces: Some(faces.iter().map(|f| f.to_string()).collect()), capture, hair: false, helpers })?;
    let total: usize = done.meshes.iter().map(|m| m.1).sum();
    let mut out = said;
    out.push_str(&format!("Wrote {}: {:.1} MB, {total} triangles ({}), {} animations, the skeleton with Mixamo's bone names.\n", shown(cwd, &to), done.bytes as f32 / 1e6, done.meshes.iter().map(|m| format!("{} {}", m.0, m.1)).collect::<Vec<_>>().join(", "), done.animations));
    if done.animations > 0 {
        out.push_str(if flag(args, "fit") == Some(false) {
            "The animations in the file are as they came, not fitted: hands may go through this body in a game.\n"
        } else {
            "The animations in the file are fitted to this body and what it wears, as the tab shows them: hands kept out of the body, feet on the floor. Change what it wears or its shape and export again.\n"
        });
    }
    if helpers {
        out.push_str("It has 26 bones more than Mixamo's (Helper_*), which keep joints full where they bend. The animations in the file move them; one from anywhere else doesn't, nor does one that Unity plays as Humanoid, and joints then bend worse. ");
        match &script {
            Some(s) => {
                let made = s.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(s, export::UNITY_JOINTS));
                made.map_err(|e| format!("Wrote {}, but couldn't write {}: {e}", shown(cwd, &to), shown(cwd, s)))?;
                out.push_str(&format!("For Unity, {} moves them in any animation: add the component WundurJoints to the character, on the object with its Animator (and to its prefab, if it is made by a script).\n", shown(cwd, s)));
            }
            None => out.push_str("For Unity, export with unity_script: true to get a component that moves them in any animation; for another engine put the animations in the file here, or export with helpers: false.\n"),
        }
    }
    out.push_str(&format!("Shapes of the face (blend shapes, 0 to 1), the same on each mesh of the face: set one on all of them. Blink{}{}{}. The eyes also turn on bones, mixamorig:LeftEye and RightEye.\n",
        if speech { "; jawOpen and 14 visemes for speech" } else { "" },
        if faces.is_empty() { String::new() } else { format!("; {} whole faces: {}", faces.len(), faces.join(", ")) },
        if capture { "; the 52 of face capture (ARKit's names)" } else { "" }));
    if let Some(shut) = shares(human.faces(), &faces) {
        out.push_str(&format!("Some of these faces have the lids part of the way down: with one on, blink only the rest of the way (Blink at most {shut}).\n"));
    }
    if let Some(one) = wordless(human.faces(), &faces).first().filter(|_| speech) {
        out.push_str(&format!("{} hold the lips apart, so with one on nobody can close them for p, b and m. For somebody who talks with such a face on, give them its version to talk with (character_edit, faces: {{ \"{one} talking\": {{ \"like\": \"{one}\", \"talking\": true }} }}) and export again, or have the game take the face down to a third while they speak.\n", wordless(human.faces(), &faces).join(", ")));
    }
    no_face.iter().chain(&not_inked).for_each(|e| out.push_str(&format!("{e}\n")));
    if triangles.is_some_and(|t| total > t + t / 50) {
        out.push_str("That is as few triangles as it goes: hair of many locks needs some for each.\n");
    }
    if let Some(credit) = done.files.get(1) {
        let owed = credits(&doc.wear);
        if !owed.is_empty() {
            out.push_str(&format!("Some of what it wears must be credited in the game:\n{}", credit_lines(owed)));
        }
        out.push_str(&format!("What to put in the game's credits and with its licences is in {}{}.\n", shown(cwd, credit), if speech || capture || !faces.is_empty() { " (the shapes of the face are partly from Google's GNM head, Apache License 2.0)" } else { "" }));
    }
    if shots.is_empty() {
        return Ok((out.trim_end().into(), None));
    }
    let mut model = wundur_render::gltf::load(&to)?;
    for m in model.materials.iter_mut().filter(|m| m.alpha == Alpha::Blend) {
        m.alpha = Alpha::Soft(0.8);
    }
    let sheet = picture(&human, Some(&model), None, None, &shots, light(args)?, None, 640)?;
    let (file, names) = save_sheet(cwd, &path, "export", &sheet, &shots)?;
    out.push_str(&format!("Picture of the file, read back, {}: {names}.", shown(cwd, &file)));
    Ok((out, Some(file)))
}

/// Where Unity's component for an export's joints goes: where the project it is in has it
/// already, else in its `Assets/Wundur`, or beside the export when that is in no project.
fn unity_script_path(export: &Path) -> PathBuf {
    fn find(dir: &Path) -> Option<PathBuf> {
        let mut dirs = vec![];
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => dirs.push(e.path()),
                Ok(t) if t.is_file() && e.file_name() == export::UNITY_JOINTS_FILE => return Some(e.path()),
                _ => {}
            }
        }
        dirs.iter().find_map(|d| find(d))
    }
    match export.ancestors().skip(1).find(|d| d.join("Assets").is_dir() && d.join("ProjectSettings/ProjectVersion.txt").is_file()) {
        Some(project) => find(&project.join("Assets")).unwrap_or_else(|| project.join("Assets/Wundur").join(export::UNITY_JOINTS_FILE)),
        None => export.with_file_name(export::UNITY_JOINTS_FILE),
    }
}

/// Where a character is exported to unless told: beside it, by the same name.
pub fn export_path(character: &Path) -> PathBuf {
    let name = character.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    character.with_file_name(format!("{}.glb", name.strip_suffix(".character.json").unwrap_or(&name)))
}

/// What is left to do away from the window: facts and pictures.
enum Job {
    Say(String),
    Tell { path: PathBuf, doc: Box<CharacterDoc>, panel: Option<Panel>, said: String },
}

/// What the person's tab is looking at.
#[derive(Clone)]
pub struct Panel {
    pub orbit: Option<Orbit>,
    pub face: bool,
    pub clip: Option<(String, f32)>,
    /// What the face does in it: how far the eyes are shut, what the mouth says, a face put on.
    pub does: Does,
    /// Whether animations are shown made to fit the body.
    pub fit: bool,
    pub look: Look,
    pub size: (u32, u32),
}

pub(crate) fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

pub(crate) fn flag(args: &Value, key: &str) -> Option<bool> {
    args.get(key).and_then(|v| v.as_bool().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
}

pub(crate) fn number(v: &Value) -> Option<f32> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).map(|x| x as f32).filter(|x| x.is_finite())
}

/// The mouth's shapes a call names, each with how far when that isn't all the way: "aa",
/// "jawOpen 0.4, viseme_O 0.5".
fn said_by(list: &str) -> Result<Vec<(&'static str, f32)>, String> {
    list.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|one| {
        let (name, much) = one.split_once(char::is_whitespace).unwrap_or((one, "1"));
        let name = name.strip_prefix("viseme_").unwrap_or(name);
        let known = mouth::SOUNDS.iter().find(|s| s.0.strip_prefix("viseme_").unwrap_or(s.0).eq_ignore_ascii_case(name));
        let much = much.trim().parse::<f32>().ok().filter(|k| (0.0..=1.0).contains(k));
        known.map(|s| s.0).zip(much).ok_or_else(|| format!("{one:?} is no shape of the mouth. Name one, with how far from 0 to 1 after it if not all the way: {}.", mouth::SOUNDS.map(|s| format!("{} ({})", s.0, s.1)).join(", ")))
    }).collect()
}

/// The shapes of the face a call names, each with how far when that isn't all the way: "Angry",
/// "Smile 0.6, browInnerUp 0.3". Whole faces, parts of one (both sides, without a side) and sounds.
pub(crate) fn put_on(faces: &Faces, list: &str) -> Result<Vec<(&'static str, f32)>, String> {
    let mut out = vec![];
    for one in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if matches!(one.to_lowercase().as_str(), "rest" | "at rest" | "none") {
            continue;
        }
        // A face of their own may have a name of several words.
        let (name, much) = match one.rsplit_once(char::is_whitespace).and_then(|(n, k)| Some((n.trim(), k.parse::<f32>().ok()?))) {
            Some((n, k)) => (n, k),
            None => (one, 1.0),
        };
        let shapes = faces.named(name).map(|n| vec![n]).or_else(|| moods::part(name)).filter(|_| (0.0..=1.0).contains(&much));
        let shapes = shapes.ok_or_else(|| format!("{one:?} is no shape of the face. Name one, with how far from 0 to 1 after it if not all the way: a whole face ({}), or a part of one ({}).", faces.ready().join(", "), PARTS.iter().flat_map(|g| g.1).map(|p| p.0).collect::<Vec<_>>().join(", ")))?;
        out.extend(shapes.into_iter().map(|n| (n, much)));
    }
    Ok(out)
}

/// Those of these faces that nobody can speak with (they hold the lips apart), but for one that there is
/// a version to talk with of.
fn wordless(all: &Faces, faces: &[&'static str]) -> Vec<&'static str> {
    let there: Vec<moods::Made> = faces.iter().map(|n| all.written(n)).collect();
    let has_one = |name: &str, of: &moods::Made| faces.iter().any(|n| n.eq_ignore_ascii_case(&format!("{name} talking"))) || there.contains(&moods::to_talk_with(of));
    faces.iter().zip(&there).filter(|(n, of)| moods::parts_the_lips(of) && !has_one(n, of)).map(|f| *f.0).collect()
}

/// Some faces of their own with what a call asks for: `{ "Sly": { "like": "Smirk", "browDown": 0.4 }, "Angry": null }`,
/// or `{ "Laugh talking": { "like": "Laugh", "talking": true } }`.
fn with_faces(from: &moods::Own, given: Map<String, Value>) -> Result<moods::Own, String> {
    let mut own = from.clone();
    for (name, v) in given {
        if let Some(why) = moods::unfit(&name) {
            return Err(why);
        }
        if v.is_null() {
            moods::own(&mut own, &name, None);
            continue;
        }
        let wrong = || format!(r#"The face {name} must be an object with its parts from 0 to {}, like {{ "mouthSmile": 0.6, "browInnerUp": 0.3 }}, or null: as it comes, or gone."#, moods::FAR);
        let parts = v.as_object().ok_or_else(wrong)?;
        let (faces, _) = Faces::read(&own);
        // Those not given stay: of this one, or of the one it is to be like.
        let like = match parts.get("like") {
            None => faces.named(&name),
            Some(l) if l.is_null() || l.as_str().is_some_and(|l| l.trim().eq_ignore_ascii_case("none")) => None,
            Some(l) => Some(l.as_str().and_then(|l| faces.named(l)).filter(|l| faces.parts(l).is_some()).ok_or_else(|| format!("{name} can be like one of: {} (or none).", faces.ready().join(", ")))?),
        };
        let mut made = like.map(|l| faces.written(l)).unwrap_or_default();
        if flag(&v, "talking") == Some(true) {
            if made.is_empty() {
                return Err(format!(r#"talking makes the version of a face to speak with: say of which, like {{ "Laugh talking": {{ "like": "Laugh", "talking": true }} }}, not only {name}."#));
            }
            made = moods::to_talk_with(&made);
        }
        for (part, k) in parts.iter().filter(|p| p.0 != "like" && p.0 != "talking") {
            let k = if k.is_null() { Some(0.0) } else { number(k).filter(|k| (0.0..=moods::FAR).contains(k)) }.ok_or_else(wrong)?;
            if !moods::put(&mut made, part, k) {
                return Err(format!("A face has no part \"{part}\". They are (add Left or Right for one side): {}.", PARTS.iter().flat_map(|g| g.1).map(|p| p.0).collect::<Vec<_>>().join(", ")));
            }
        }
        moods::own(&mut own, &name, Some(made));
    }
    Ok(own)
}

/// What a face is made of, in words.
fn made_of(made: &moods::Made) -> String {
    if made.is_empty() { "nothing: at rest".into() } else { made.iter().map(|(n, k)| format!("{n} {}", value(*k))).collect::<Vec<_>>().join(", ") }
}

/// An object, or one written out as text (some agents send those).
pub(crate) fn object(args: &Value, key: &str) -> Result<Map<String, Value>, String> {
    let wrong = || format!("{key} must be an object, like {}", if key == "wear" { r#"{ "hair": "bob01", "top": null }"# } else if key == "motion" { r#"{ "Sitting": { "touch": { "left hand": "left thigh" } } }"# } else if key == "faces" { r#"{ "Sly": { "like": "Smirk", "browDown": 0.4 } }"# } else { r#"{ "age": 40, "waist": -0.3 }"# });
    match args.get(key) {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(o)) => Ok(o.clone()),
        Some(Value::String(s)) => serde_json::from_str(s).map_err(|_| wrong()),
        _ => Err(wrong()),
    }
}

pub(crate) fn resolve(cwd: &Path, given: &str) -> PathBuf {
    match (given.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => cwd.join(given),
    }
}

pub(crate) fn shown(cwd: &Path, p: &Path) -> String {
    p.strip_prefix(cwd).unwrap_or(p).display().to_string()
}

/// The character a call names.
fn named(cwd: &Path, args: &Value) -> Result<PathBuf, String> {
    let given = text(args, "character").ok_or("Which character? Give its .character.json path as character.")?;
    let path = resolve(cwd, given);
    if !is_character(&path) {
        return Err(format!("{given} isn't a .character.json file."));
    }
    if !path.is_file() {
        return Err(format!("{given}: no such file. character_new makes one."));
    }
    Ok(path)
}

/// Where a new character goes: its name as a file in the project, or the path given.
fn new_path(cwd: &Path, args: &Value) -> Result<PathBuf, String> {
    let name = text(args, "name").ok_or("A new character needs a name.")?;
    if is_character(Path::new(name)) {
        return Ok(resolve(cwd, name));
    }
    let (folder, name) = name.rsplit_once('/').map_or((None, name), |(f, n)| (Some(f), n));
    let slug: String = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    if slug.is_empty() {
        return Err("A new character needs a name with letters or numbers in it.".into());
    }
    let dir = folder.map_or(cwd.to_path_buf(), |f| resolve(cwd, f));
    Ok(dir.join(format!("{slug}.character.json")))
}

/// Whether the pictures a call asks for can be drawn, and its tab turned as it says. Gives
/// the animation it names and the character's own file of them, which takes longer to look in.
/// `tab`: the character as an open tab has it.
fn check(cwd: &Path, tool: &str, args: &Value, tab: Option<&CharacterDoc>) -> Result<Option<(Option<PathBuf>, String)>, String> {
    if tool == "character_options" {
        return Ok(None);
    }
    let turned = if tool == "show_character" { text(args, "view").map(shot_of).transpose()?.into_iter().collect() } else { shots(args)?.unwrap_or_default() };
    light(args)?;
    let path = if tool == "character_new" { new_path(cwd, args)? } else { named(cwd, args)? };
    let shows = tool == "show_character" || !matches!(tool, "character_view" | "character_motion" | "character_export") && flag(args, "show").unwrap_or(true);
    if turned.contains(&Shot::Panel) && tab.is_none() && !shows {
        return Err(NO_PANEL.into());
    }
    let Some(name) = text(args, "animation") else {
        return if args.get("time").is_some_and(|t| !t.is_null()) { Err("time goes with animation: say which one.".into()) } else { Ok(None) };
    };
    if if tool == "show_character" { name.eq_ignore_ascii_case("none") } else { turned.is_empty() } {
        return Ok(None);
    }
    // The one it will have once the call is done.
    let given = args.get("animations").filter(|_| matches!(tool, "character_new" | "character_edit"));
    let file = match given {
        Some(v) => v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(|f| resolve(cwd, f)),
        None if tool == "character_new" => None,
        None => {
            let dir = path.parent().unwrap_or(cwd);
            match tab {
                Some(doc) => doc.clips_path(dir),
                None => CharacterDoc::read(&path)?.clips_path(dir),
            }
        }
    };
    Ok(Some((file, name.to_string())))
}

const NO_PANEL: &str = "The character isn't open in a tab, so there is no panel view: show_character opens it.";
/// The animations in a file, and those that come with Wundur.
fn clips_of(file: Option<&Path>) -> Result<Clips, String> {
    file.map_or(Ok(Clips::built_in()), |f| Clips::load(f).map_err(|e| format!("Couldn't use {}: {e}", f.display())))
}

/// Make the file of a new character, and open the tab if it is wanted.
fn begin(session: &Entity<AgentSession>, cwd: &Path, tool: &str, args: &Value, cx: &mut App) -> Result<PathBuf, String> {
    if tool == "character_options" {
        return Ok(PathBuf::new());
    }
    let path = if tool == "character_new" { new_path(cwd, args)? } else { named(cwd, args)? };
    let show = match tool {
        "character_new" | "character_edit" => flag(args, "show").unwrap_or(true),
        "show_character" => true,
        _ => false,
    };
    let (there, open) = tabs(&path, session.entity_id(), cx);
    if tool == "character_new" {
        if path.exists() && flag(args, "replace") != Some(true) {
            return Err(format!("{} is already there: change it with character_edit, or pass replace: true to start it again.", shown(cwd, &path)));
        }
        let mut start = CharacterDoc::default();
        // Which wrinkles they get is by their name: a cast hasn't all the same.
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        start.settings.set("line_pattern", (name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into())) % 101) as f32);
        let doc = changed(&start, args, cwd, &path)?;
        // One in a tab is replaced there, where it can be undone.
        if there.is_empty() {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't make {}: {e}", dir.display()))?;
            }
            doc.write(&path).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
        }
    } else if tool == "character_edit" && there.is_empty() {
        // Nothing opens for a change that can't be made.
        if flag(args, "undo") != Some(true) {
            changed(&CharacterDoc::read(&path)?, args, cwd, &path)?;
        }
    }
    // A tab that is there is brought forward only when that is asked for: the person may have
    // gone on to something else.
    if show && (!open || tool != "character_edit") {
        session.update(cx, |_, cx| cx.emit(SessionEvent::ShowCharacter(path.clone())));
    }
    Ok(path)
}

/// Do what was asked, in the tab if there is one, else in the file.
fn act(cwd: &Path, tool: &str, args: &Value, path: PathBuf, session: EntityId, cx: &mut App) -> Result<Job, String> {
    if tool == "character_options" {
        return options(cwd, args).map(Job::Say);
    }
    let undo = tool == "character_edit" && flag(args, "undo") == Some(true);
    let change = matches!(tool, "character_new" | "character_edit") && !undo;
    let (open, _) = tabs(&path, session, cx);
    let Some((view, window)) = open.first().cloned() else {
        if undo {
            return Err("Nothing to undo: the character isn't open in a tab, and its steps are kept there.".into());
        }
        let old = CharacterDoc::read(&path)?;
        let (doc, said) = if tool == "character_edit" {
            let doc = changed(&old, args, cwd, &path)?;
            doc.write(&path).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
            let said = said_changes(&old, &doc);
            (doc, said)
        } else {
            (old, String::new())
        };
        return Ok(Job::Tell { path, doc: Box::new(doc), panel: None, said });
    };
    let told = cx
        .update_window(window, |_, window, cx| {
            view.update(cx, |v, cx| -> Result<_, String> {
                v.sync(window, cx);
                if let Some(e) = v.failed() {
                    return Err(format!("Couldn't read {}: {e}", shown(cwd, &path)));
                }
                // What the person did meanwhile, which the agent hasn't seen.
                let theirs = v.agent_saw().map(|saw| differences(saw, v.doc())).unwrap_or_default();
                let old = v.doc().clone();
                if undo {
                    if !theirs.is_empty() {
                        return Err(format!("Not undone: the person has changed the character since ({}). Set what you want changed instead.", theirs.join(", ")));
                    }
                    if !v.agent_undo(window, cx)? {
                        return Err("Nothing of yours to undo: the last change is the person's, or there is none. Set what you want changed instead.".into());
                    }
                } else if change {
                    let from = if tool == "character_new" { CharacterDoc::default() } else { old.clone() };
                    let doc = changed(&from, args, cwd, &path)?;
                    let what = differences(&old, &doc);
                    v.agent_change(doc, what, window, cx)?;
                } else if tool == "show_character" {
                    turn(v, args, window, cx)?;
                }
                v.seen_by_agent();
                let mut said = if tool == "character_new" { String::new() } else { said_changes(&old, v.doc()) };
                if !theirs.is_empty() {
                    said = format!("The person changed, since you last looked: {}.\n{said}", theirs.join(", "));
                }
                Ok((v.doc().clone(), v.panel_view(), said))
            })
        })
        .map_err(|e| format!("Couldn't reach the character's tab: {e}"))??;
    // The same character beside another session.
    for (other, window) in open.into_iter().skip(1) {
        let _ = cx.update_window(window, |_, window, cx| other.update(cx, |v, cx| v.sync(window, cx)));
    }
    let (doc, panel, mut said) = told;
    if tool == "show_character" {
        said.push_str("It is open in the person's character tab.\n");
    }
    Ok(Job::Tell { path, doc: Box::new(doc), panel: Some(panel), said })
}

/// Turn the person's tab as `show_character` asks.
fn turn(v: &mut CharacterView, args: &Value, window: &mut Window, cx: &mut Context<CharacterView>) -> Result<(), String> {
    if let Some(shot) = text(args, "view") {
        match shot_of(shot)? {
            Shot::Panel => {}
            Shot::From { part, yaw, pitch, .. } => v.look_at(part, yaw, pitch, cx),
            Shot::Tattoo(i) if i < v.doc().tattoos.len() => v.pick_ink(i, window, cx),
            Shot::Tattoo(i) => return Err(format!("There is no tattoo {} to show.", i + 1)),
        }
    }
    if let Some(light) = light(args)? {
        v.light(light, cx);
    }
    if let Some(fit) = flag(args, "fit") {
        v.set_fit(fit, cx);
    }
    if let Some(face) = text(args, "face") {
        let does = faced(v.doc(), face)?;
        if v.is_googles() { v.google_mood(face, window, cx)? } else { v.wear_faces(does.looks, window, cx) }
    }
    let time = args.get("time").and_then(number);
    if let Some(name) = text(args, "animation") {
        v.play_named(name, time, window, cx)?;
    } else if time.is_some() {
        return Err("time goes with animation: say which one.".into());
    }
    Ok(())
}

/// Set one thing of what clothes are made of. False: it is none of those.
fn refinished(f: &mut Finish, usual: &Finish, slot: &str, name: &str, value: &Value) -> Result<bool, String> {
    let text = value.as_str();
    match name {
        "material" => f.material = if value.is_null() { Some(usual.material) } else { text.and_then(Fabric::parse) }.ok_or_else(|| format!("material is one of {}.", Fabric::ALL.map(|n| n.0).join(", ")))?,
        "pattern" => f.pattern = if value.is_null() { Some(Pattern::default()) } else { text.and_then(Pattern::parse) }.ok_or_else(|| format!("pattern is one of {}.", Pattern::ALL.map(|n| n.0).join(", ")))?,
        "stain_color" => f.stain_color = if value.is_null() { None } else { Some(text.and_then(|t| Color::parse(t.trim())).ok_or_else(|| format!("{slot}'s stain_color must look like #4e3926 (null: mud)."))?) },
        "trim" if is_on_head(slot) => f.trim = if value.is_null() { None } else { Some(text.and_then(|t| Color::parse(t.trim())).ok_or_else(|| format!("{slot}'s trim must look like #3b2a20 (null: as it comes)."))?) },
        "ragged" | "holes" if is_on_head(slot) => return Err(format!("What is worn on the head can be stained and worn, but has no {name}.")),
        "ragged" | "holes" if slot == "shoes" => return Err(format!("Boots can be stained and worn, but have no {name}.")),
        "pattern_color" => f.second = if value.is_null() { None } else { Some(text.and_then(|t| Color::parse(t.trim())).ok_or_else(|| format!("{slot}'s pattern_color must look like #3b2a20 (null: one that stands out)."))?) },
        _ => {
            let Some((_, _, least)) = Finish::NUMBERS.into_iter().find(|n| n.0 == name) else { return Ok(false) };
            let value = if value.is_null() { Some(0.0) } else { number(value).filter(|x| (least..=1.0).contains(x)) };
            f.set(name, value.ok_or_else(|| format!("{slot}'s {name} is a number from {least} to 1 (null: 0)."))?);
        }
    }
    Ok(true)
}

/// `from` with what a call asks for; nothing is changed if any of it can't be.
/// Someone else like this one, of a type, in a style: what sliders are then set on top of.
fn typed(mut doc: CharacterDoc, args: &Value, dir: &Path) -> Result<CharacterDoc, String> {
    match args.get("another") {
        None | Some(Value::Null | Value::Bool(false)) => {}
        Some(v) => doc = doc.another(v.as_u64().unwrap_or(1)),
    }
    if let Some(given) = args.get("type") {
        let name = given.as_str().or_else(|| given.get("name").and_then(Value::as_str));
        let much = match given.get("much") {
            None => None,
            Some(v) => Some(number(v).filter(|x| (0.0..=1.0).contains(x)).ok_or("type's much is a number from 0 (none of it) to 1 (all of it).")?),
        };
        doc = match name {
            _ if given.is_null() => doc.typed(&Recipe::of(&KINDS[0]), 1.0),
            Some(name) => {
                let own = types(dir).into_iter().map(|t| t.1);
                let r = own.clone().find(|r| r.name.eq_ignore_ascii_case(name)).or_else(|| kinds::kind(name).map(Recipe::of));
                doc.typed(&r.ok_or_else(|| format!("There is no type \"{name}\". There are: {}.", KINDS.iter().map(|k| k.name.to_string()).chain(own.map(|r| r.name)).collect::<Vec<_>>().join(", ")))?, much.unwrap_or(1.0))
            }
            None => match (much, &doc.kind) {
                (Some(m), Some(_)) => doc.with_much(m),
                (Some(_), None) => return Err("They are of no type to have more or less of: give type a name too.".into()),
                _ => return Err("type is a name, { name, much } or null for none.".into()),
            },
        };
    }
    if let Some(name) = text(args, "style") {
        let own = looks(dir);
        doc = match (kinds::style(name), own.iter().find(|l| crate::character_cast::name(&l.0).eq_ignore_ascii_case(name))) {
            (_, Some((_, look))) => doc.drawn(look),
            (Some(s), _) => doc.styled(s),
            _ => return Err(format!("There is no style \"{name}\". There are: {}.", kinds::STYLES.iter().map(|s| s.name.to_string()).chain(own.iter().map(|l| crate::character_cast::name(&l.0))).collect::<Vec<_>>().join(", "))),
        };
    }
    Ok(doc)
}

/// Why somebody hasn't that slider. Which model somebody is on is nobody's to change: a copy is made on the other.
fn lacks(googles: bool, s: &wundur_human::Slider) -> String {
    match googles {
        true if s.id == "gnm" => "A character stays on the model it was made on.".into(),
        true => format!("{} is only for characters on Wundur's own model. This one is on Google's, which has teeth of its own.", s.id),
        false => format!("{} is only for characters on Google's model, and this one isn't. The person can make a copy that is: Google copy, above the picture in the character's tab.", s.id),
    }
}

/// The face a call asks for: of somebody on Google's model one of theirs, with how much of it; of others these
/// shapes of the face.
fn faced(doc: &CharacterDoc, face: &str) -> Result<Does, String> {
    if !doc.settings.is_googles() {
        return Ok(Does { looks: put_on(&Faces::read(&doc.faces).0, face)?, ..Default::default() });
    }
    let (name, much) = wundur_gnm::moves::asked(face).map_err(|e| format!("There is {e}."))?;
    let moves = wundur_gnm::moves::face(name).unwrap_or_default().iter().map(|(n, k)| (*n, k * much)).collect();
    Ok(Does { moves, ..Default::default() })
}

fn changed(from: &CharacterDoc, args: &Value, cwd: &Path, path: &Path) -> Result<CharacterDoc, String> {
    let mut doc = if flag(args, "reset") == Some(true) { CharacterDoc { settings: bodies::fresh().on_model_of(&from.settings), wear: Default::default(), motion: Default::default(), picture: None, tattoos: vec![], kind: None, faces: Default::default(), ..from.clone() } } else { from.clone() };
    if let Some(name) = text(args, "person") {
        let p = people::person(name).ok_or_else(|| format!("There is no person \"{name}\". There are: {}.", people::PEOPLE.map(|p| p.name).join(", ")))?;
        doc = p.instead_of(&doc);
    }
    doc = typed(doc, args, path.parent().unwrap_or(cwd))?;
    let given = object(args, "settings")?;
    // A ready-made body is a man's or a woman's, so that comes first.
    if let Some(man) = given.iter().find(|x| x.0 == "masculine").and_then(|x| number(x.1)) {
        doc.settings = bodies::follow(&doc.settings, doc.settings.with("masculine", man));
    }
    if let Some(name) = text(args, "body") {
        let f = bodies::figure(name).ok_or_else(|| format!("There is no body \"{name}\". There are: {}.", bodies::FIGURES.map(|f| f.name).join(", ")))?;
        doc.settings = f.on(doc.settings);
    }
    if let Some(name) = text(args, "haircut") {
        let c = people::haircut(name).ok_or_else(|| format!("There is no haircut \"{name}\". There are: {}.", people::HAIRCUTS.map(|c| c.name).join(", ")))?;
        doc = c.on(&doc);
    }
    let googles = doc.settings.is_googles();
    for (name, value) in object(args, "settings")? {
        let s = SLIDERS.iter().find(|s| s.id == name || s.label.eq_ignore_ascii_case(&name)).ok_or_else(|| format!("There is no slider \"{name}\". They are: {}.", SLIDERS.iter().filter(|s| s.is_for(googles)).map(|s| s.id).collect::<Vec<_>>().join(", ")))?;
        if !s.is_for(googles) {
            return Err(lacks(googles, s));
        }
        let value = if value.is_null() { s.usual } else { number(&value).ok_or_else(|| format!("{name} needs a number from {} to {} (null: its usual {}).", s.min, s.max, s.usual))? };
        if value < s.min || value > s.max {
            return Err(format!("{name} goes from {} to {}, not {value}.", s.min, s.max));
        }
        doc.settings.set(s.id, value);
    }
    for (name, value) in object(args, "shape")? {
        let h = HANDLES.iter().find(|h| h.id == name || h.label.eq_ignore_ascii_case(&name)).ok_or_else(|| format!("There is no handle \"{name}\". They are: {}.", HANDLES.iter().map(|h| h.id).collect::<Vec<_>>().join(", ")))?;
        let to: Option<Vec<f32>> = if value.is_null() { Some(vec![0.0; 3]) } else { value.as_array().map(|a| a.iter().filter_map(number).collect()) };
        let to: [f32; 3] = to.and_then(|v| v.try_into().ok()).filter(|v: &[f32; 3]| v.iter().all(|x| x.abs() <= handles::FAR)).ok_or_else(|| format!("{name} needs [out, up, forward], each from -{0} to {0} millimetres (null: where the sliders have it).", handles::FAR))?;
        doc.settings.put(h.id, to);
    }
    if args.get("creases").is_some_and(Value::is_null) {
        *doc.settings.creases_mut() = Default::default();
    }
    for (name, value) in object(args, "creases")? {
        let line = creases::find(&name).ok_or_else(|| format!("There is no wrinkle \"{name}\". They are: {}.", wrinkle_names()))?;
        if value.is_null() {
            doc.settings.creases_mut().clear(line);
            continue;
        }
        for (what, v) in value.as_object().ok_or_else(|| format!("{name} must be an object, like {{ \"depth\": 0.5, \"width\": -0.3 }} (null: as it would be)."))? {
            let w = creases::WHATS.iter().find(|w| w.id == what).ok_or_else(|| format!("A wrinkle has no \"{what}\". It has: {}.", creases::WHATS.map(|w| w.id).join(", ")))?;
            let v = if v.is_null() { Some(0.0) } else { number(v) }.filter(|v| v.abs() <= w.far).ok_or_else(|| format!("{name}'s {what} goes from -{0} to {0} (0: as it would be).", w.far))?;
            doc.settings.creases_mut().set(&name, what, v);
        }
    }
    if args.get("faces").is_some_and(Value::is_null) {
        doc.faces.clear();
    }
    let given = object(args, "faces")?;
    if googles && !given.is_empty() {
        return Err(format!("This character is on Google's model, whose faces are its own: face puts one of them on, to look at ({}). faces is for characters on Wundur's own model.", wundur_gnm::FACES.map(|f| f.0).join(", ")));
    }
    doc.faces = with_faces(&doc.faces, given)?;
    if let Some(given) = args.get("picture") {
        doc.picture = if given.is_null() { None } else { Some(serde_json::from_value::<Picture>(given.clone()).map_err(|e| format!("picture: {e}"))?) };
    }
    let wear = object(args, "wear")?;
    if let Some(slot) = wear.keys().find(|k| !SLOTS.iter().any(|s| s.0 == *k)) {
        return Err(format!("There is nowhere called \"{slot}\" to wear something. There are: {}.", SLOTS.map(|s| s.0).join(", ")));
    }
    // What comes off first, so it can't take the place of what goes on.
    let none = |v: &Value| v.is_null() || v.as_str().is_some_and(|s| s.trim().eq_ignore_ascii_case("none"));
    for (slot, _) in wear.iter().filter(|w| none(w.1)) {
        doc.wear.put(slot, None);
    }
    let on: Vec<_> = wear.iter().filter(|w| !none(w.1)).collect();
    let puts = |slot: &str| on.iter().any(|(s, v)| *s == slot && (v.is_string() || v.get("id").is_some()));
    if puts("whole") && (puts("top") || puts("bottom")) {
        return Err("Something for the whole body takes the place of a top and a bottom: wear one or the other.".into());
    }
    for (slot, v) in on {
        if let Some(id) = v.as_str().or_else(|| v.get("id").and_then(Value::as_str)).map(str::trim) {
            let found = item(slot, id).or_else(|| items().iter().find(|i| i.slot == *slot && i.name.eq_ignore_ascii_case(id)));
            let found = found.ok_or_else(|| format!("There is no {slot} called \"{id}\". There are: {}.", items().iter().filter(|i| i.slot == *slot).map(|i| i.id.as_str()).collect::<Vec<_>>().join(", ")))?;
            if doc.wear.get(slot).is_none_or(|w| w.id != found.id) {
                doc.wear.put(slot, Some(&found.id));
            }
        } else if !v.is_object() {
            return Err(format!("{slot} needs an id, {{ id, color, fit }}, or null for nothing."));
        }
        let cut = doc.wear.get(slot).and_then(|w| w.cut);
        if let Some(mut cut) = cut {
            let id = doc.wear.get(slot).map(|w| w.id).unwrap_or_default();
            let usual = Cut::usual(&id).unwrap_or_default();
            let has = Cut::controls(&id);
            let mut finish = doc.wear.get(slot).and_then(|w| w.finish);
            for (name, value) in v.as_object().into_iter().flatten().filter(|x| !matches!(x.0.as_str(), "id" | "color")) {
                if name == "neck" && Cut::has_neck(&id) {
                    let neck = if value.is_null() { Some(usual.neck) } else { value.as_str().and_then(Neck::parse) };
                    cut.neck = neck.ok_or_else(|| format!("neck is one of {}.", Neck::ALL.map(|n| n.0).join(", ")))?;
                    continue;
                }
                if name == "front" && Cut::has_front(&id) {
                    let front = if value.is_null() { Some(usual.front) } else { value.as_str().and_then(Front::parse) };
                    cut.front = front.ok_or_else(|| format!("{slot}'s front is one of {}.", Front::ALL.map(|n| n.0).join(", ")))?;
                    continue;
                }
                if Cut::switches(&id).iter().any(|s| s.0 == name) {
                    let on = if value.is_null() { Some(usual.has(name)) } else { value.as_bool().or_else(|| value.as_str().and_then(|s| s.trim().parse().ok())) };
                    cut.switch(name, on.ok_or_else(|| format!("{slot}'s {name} is true or false."))?);
                    continue;
                }
                if let Some(f) = &mut finish
                    && refinished(f, &Finish::usual(&id), slot, name, value)?
                {
                    continue;
                }
                if !has.iter().any(|c| c.0 == name) {
                    return Err(format!("{id} has no \"{name}\". It has: {}{}{}{}, color.", has.iter().chain(Cut::switches(&id)).map(|c| c.0).collect::<Vec<_>>().join(", "), if Cut::has_neck(&id) { ", neck" } else { "" }, if Cut::has_front(&id) { ", front" } else { "" }, if finish.is_some() { ", material, pattern, pattern_color, pattern_scale, seams, texture, shine, worn, stain, stain_color, stain_size, stain_place, stain_wet, ragged, holes, hole_size, hole_place, scatter" } else { "" }));
                }
                let value = if value.is_null() { usual.get(name) } else { number(value).filter(|x| (-1.0..=1.0).contains(x)) };
                cut.set(name, value.ok_or_else(|| format!("{slot}'s {name} is a number from -1 to 1 (null: its usual {})", self::value(usual.get(name).unwrap_or_default())))?);
            }
            doc.wear.recut(slot, cut);
            if let Some(f) = finish {
                doc.wear.refinish(slot, f);
            }
        } else if let Some(name) = v.as_object().and_then(|o| o.keys().find(|k| matches!(k.as_str(), "sleeve" | "neck" | "rise" | "leg" | "waist" | "pleats" | "dip" | "slit" | "length" | "size" | "sole" | "toe" | "collar" | "cuff" | "tucked" | "boots" | "open" | "hood" | "folds" | "flow" | "drape" | "trim" | "pockets" | "cargo" | "laces" | "seams" | "texture" | "shine" | "front" | "material" | "pattern" | "pattern_color" | "pattern_scale" | "worn" | "stain" | "stain_color" | "stain_size" | "stain_place" | "stain_wet" | "ragged" | "holes" | "hole_size" | "hole_place" | "scatter"))) {
            return Err(format!("{name} can be set only on what Wundur cuts ({}); others have fit: {{ {} }}.", items().iter().filter(|i| i.is_cut() && i.slot == *slot).map(|i| i.id.as_str()).collect::<Vec<_>>().join(", "), Fit::NAMES.join(", ")));
        } else if let Some(given) = v.get("fit") {
            let Some(worn) = doc.wear.get(slot) else { return Err(format!("Nothing is worn as {slot} to fit.")) };
            if !has_fit(slot) {
                return Err(format!("The fit of {slot} can't be changed, only of a top, a bottom or a whole-body piece."));
            }
            let mut fit = if given.is_null() { Fit::default() } else { worn.fit };
            for (name, value) in if given.is_null() { Map::new() } else { object(v, "fit")? } {
                let value = if value.is_null() { Some(0.0) } else { number(&value).filter(|x| (-1.0..=1.0).contains(x)) };
                let value = value.ok_or_else(|| format!("{slot}'s fit: {name} goes from -1 to 1 (0: as it comes)."))?;
                if !fit.set(&name, value) {
                    return Err(format!("A fit has no \"{name}\". It has: {}.", Fit::NAMES.join(", ")));
                }
            }
            doc.wear.refit(slot, fit);
        }
        let Some(color) = v.get("color") else { continue };
        if doc.wear.get(slot).is_none() {
            return Err(format!("Nothing is worn as {slot} to give a colour to."));
        }
        let color = match color.as_str().map(str::trim) {
            None if color.is_null() => None,
            Some("original") => None,
            given => Some(given.and_then(Color::parse).ok_or_else(|| format!("{slot}'s color must look like #3b2a20, or be \"original\"."))?),
        };
        doc.wear.paint(slot, color);
    }
    if let Some(given) = args.get("animations") {
        doc.clips = match given.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            None => None,
            Some(given) => {
                let file = resolve(cwd, given);
                if !file.is_file() {
                    return Err(format!("{given}: no such file. animations is a GLB whose animations are for Mixamo's skeleton."));
                }
                let beside = path.parent().and_then(|d| file.strip_prefix(d).ok()).unwrap_or(&file);
                Some(beside.to_string_lossy().into())
            }
        };
    }
    if let Some(given) = args.get("tattoos") {
        doc.tattoos = tattooed(&doc.tattoos, given, cwd, path)?;
    }
    let given = object(args, "motion")?;
    if !given.is_empty() {
        let list = clips_of(doc.clips_path(path.parent().unwrap_or(cwd)).as_deref())?.list();
        for (name, v) in given {
            let clip = &list[find_clip(&list, &name)?].0;
            let mut rules = if v.is_null() { ClipRules::default() } else { doc.motion.get(clip).cloned().unwrap_or_default() };
            if !v.is_null() {
                decide(&mut rules, clip, &v)?;
            }
            doc.motion_of(clip, |r| *r = rules);
        }
    }
    // What it is to be looked at with, before anything is changed.
    text(args, "face").map(|f| faced(&doc, f)).transpose()?;
    text(args, "mouth").map(said_by).transpose()?;
    Ok(doc)
}

/// Every wrinkle's name: forehead_1 to forehead_6, and so on.
fn wrinkle_names() -> String {
    creases::GROUPS.iter().map(|g| format!("{0}_1 to {0}_{1}", g.id, g.len)).collect::<Vec<_>>().join(", ")
}

/// The tattoos with what a call asks for: a list is all of them, an object changes those it
/// numbers (null: gone) and adds what is in `new`.
fn tattooed(from: &[Tattoo], given: &Value, cwd: &Path, path: &Path) -> Result<Vec<Tattoo>, String> {
    let wrong = || r#"tattoos is a list, [{ "design": "lotus", "place": "nape", "size": 0.08 }], which replaces all there are (null: none), or an object that changes some: { "1": { "size": 0.12 }, "2": null, "new": { "text": "Ada", "place": "left wrist" } }."#.to_string();
    let read;
    let given = match given.as_str() {
        Some(s) => {
            read = serde_json::from_str::<Value>(s).map_err(|_| wrong())?;
            &read
        }
        None => given,
    };
    let make = |v: &Value| tattoo_of(None, v, cwd, path);
    let out = match given {
        Value::Null => vec![],
        Value::Array(a) => a.iter().map(make).collect::<Result<_, _>>()?,
        Value::Object(o) => {
            let mut all: Vec<Option<Tattoo>> = from.iter().cloned().map(Some).collect();
            for (key, v) in o.iter().filter(|x| x.0 != "new") {
                let i = key.trim().parse::<usize>().ok().filter(|i| (1..=from.len()).contains(i));
                let i = i.ok_or_else(|| if from.is_empty() { format!("There is no tattoo {key}: there are none yet. Give new ones as \"new\".") } else { format!("There is no tattoo {key}: they are numbered 1 to {}. {}", from.len(), wrong()) })? - 1;
                all[i] = if v.is_null() { None } else { Some(tattoo_of(Some(&from[i]), v, cwd, path)?) };
            }
            let mut all: Vec<Tattoo> = all.into_iter().flatten().collect();
            match o.get("new") {
                None | Some(Value::Null) => {}
                Some(Value::Array(a)) => all.extend(a.iter().map(make).collect::<Result<Vec<_>, _>>()?),
                Some(v) => all.push(make(v)?),
            }
            all
        }
        _ => return Err(wrong()),
    };
    if out.len() > tattoo::MOST { Err(format!("At most {} tattoos.", tattoo::MOST)) } else { Ok(out) }
}

/// One tattoo, new or changed.
fn tattoo_of(was: Option<&Tattoo>, given: &Value, cwd: &Path, path: &Path) -> Result<Tattoo, String> {
    let o = given.as_object().ok_or(r#"A tattoo is an object, like { "design": "lotus", "place": "nape" }."#)?;
    let said = |key: &str| o.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let arts: Vec<&str> = ["design", "text", "image", "wound"].into_iter().filter(|k| said(k).is_some()).collect();
    let art = match arts[..] {
        [] => None,
        ["design"] => {
            let id = said("design").unwrap_or_default().to_lowercase();
            let d = tattoo::DESIGNS.iter().find(|d| d.0 == id || d.1.to_lowercase() == id);
            Some(Art::Design(d.ok_or_else(|| format!("There is no design \"{id}\". There are: {}. For anything else give a picture as image.", designs()))?.0.into()))
        }
        ["wound"] => {
            let id = said("wound").unwrap_or_default();
            Some(Art::Wound(wound::kind(id).ok_or_else(|| format!("There is no wound \"{id}\". There are: {}.", wounds()))?.into()))
        }
        ["text"] => {
            let t = said("text").unwrap_or_default();
            if t.chars().count() > tattoo::LETTERS {
                return Err(format!("At most {} letters in a tattoo.", tattoo::LETTERS));
            }
            Some(Art::Text(t.into()))
        }
        ["image"] => {
            let given = said("image").unwrap_or_default();
            let file = resolve(cwd, given);
            if !file.is_file() {
                return Err(format!("{given}: no such picture."));
            }
            Some(Art::Image(path.parent().and_then(|d| file.strip_prefix(d).ok()).unwrap_or(&file).to_string_lossy().into()))
        }
        _ => return Err(format!("A tattoo is one of design, text, image or wound, not {}.", arts.join(" and "))),
    };
    let mut t = match (was, art) {
        (Some(t), art) => Tattoo { art: art.unwrap_or_else(|| t.art.clone()), ..t.clone() },
        (None, Some(art)) => {
            let place = said("place").ok_or_else(|| format!("Where does it go? place is one of {}.", places()))?;
            Tattoo::new(art, place)
        }
        (None, None) => return Err(format!("What is the tattoo? Give design ({}), text, image (a picture's path), or wound ({}).", designs(), wounds())),
    };
    for (name, v) in o {
        match name.as_str() {
            "design" | "text" | "image" | "wound" => {}
            "place" => t.place = v.as_str().and_then(tattoo::place).ok_or_else(|| format!("place is one of {}.", places()))?.into(),
            "lettering" => t.lettering = if v.is_null() { Some(Lettering::default()) } else { v.as_str().and_then(Lettering::parse) }.ok_or_else(|| format!("lettering is one of {}.", Lettering::ALL.map(|l| l.0).join(", ")))?,
            "flip" => t.flip = !v.is_null() && v.as_bool().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).ok_or("flip is true or false.")?,
            "color" => t.color = match v.as_str().map(str::trim) {
                None if v.is_null() => None,
                Some("original") => None,
                c => Some(c.and_then(Color::parse).ok_or("A tattoo's color must look like #204060 (null: the colours it is drawn in).")?),
            },
            _ => {
                let n = tattoo::NUMBERS.iter().find(|n| n.id == name).ok_or_else(|| format!("A tattoo has no \"{name}\". It has: design, text, image or wound, lettering, place, {}, color, flip.", tattoo::NUMBERS.map(|n| n.id).join(", ")))?;
                if n.is_wounds() && !t.is_wound() {
                    return Err(format!("Only a wound has {name}, not a tattoo."));
                }
                let v = if v.is_null() { n.usual } else { number(v).filter(|x| (n.min..=n.max).contains(x)).ok_or_else(|| format!("A tattoo's {name} is a number from {} to {} (null: {}).", n.min, n.max, n.usual))? };
                t.set(name, v);
            }
        }
    }
    Ok(t)
}

fn wounds() -> String {
    wound::KINDS.map(|k| k.0).join(", ")
}

fn designs() -> String {
    tattoo::DESIGNS.iter().map(|d| d.0).collect::<Vec<_>>().join(", ")
}

/// Every place for a tattoo, those there are two of named once.
fn places() -> String {
    let (left, one): (Vec<&str>, Vec<&str>) = tattoo::places().filter(|p| !p.starts_with("right ")).partition(|p| p.starts_with("left "));
    format!("{}; and left or right {}", one.join(", "), left.iter().map(|p| &p[5..]).collect::<Vec<_>>().join(", "))
}

/// A tattoo in words.
fn inked(t: &Tattoo) -> String {
    let what = match &t.art {
        Art::Design(id) | Art::Wound(id) => id.clone(),
        Art::Text(_) => format!("{} in {}", t.name(), t.lettering.name()),
        Art::Image(f) => f.clone(),
    };
    let numbers = t.numbers().filter_map(|n| Some((n, t.get(n.id)?))).filter(|(n, v)| n.id == "size" || *v != n.usual).map(|(n, v)| format!("{} {}", n.id, if n.max < 1.0 { format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').to_string() } else { value(v) }));
    format!("{what} on the {} ({})", t.place, numbers.chain(t.color.map(|c| format!("color {c}"))).chain(t.flip.then(|| "flip".to_string())).collect::<Vec<_>>().join(", "))
}

/// Work out a match to a picture: the change it is to the character, and what there is to tell.
fn matched(cwd: &Path, path: &Path, doc: &CharacterDoc, args: &Value) -> Result<(Value, String), String> {
    let dir = path.parent().unwrap_or(cwd);
    let given = text(args, "picture").map(|p| resolve(cwd, p));
    let file = given.clone().or_else(|| doc.picture_path(dir)).ok_or("Which picture? Give one of the face straight from the front as picture.")?;
    if !file.is_file() {
        return Err(format!("{}: no such picture.", shown(cwd, &file)));
    }
    let same = doc.picture_path(dir).is_some_and(|p| p == file);
    let mut marks = doc.picture.as_ref().filter(|_| same).map(|p| p.marks.clone()).unwrap_or_default();
    let own = object(args, "marks")?;
    let mut said = String::new();
    if flag(args, "find").unwrap_or(marks.is_empty()) {
        match crate::face_finder::find(&file) {
            Ok(found) => marks = found.marks(),
            // Those given may be enough.
            Err(e) if own.is_empty() => return Err(e),
            Err(e) => said = format!("{e} Used the marks you gave.\n"),
        }
    }
    for (name, v) in &own {
        if !likeness::names().any(|n| n.0 == *name) {
            return Err(format!("There is no mark \"{name}\". They are: {}.", likeness::names().map(|n| n.0).collect::<Vec<_>>().join(", ")));
        }
        if v.is_null() {
            marks.remove(name);
            continue;
        }
        let at: Option<[f32; 2]> = v.as_array().map(|a| a.iter().filter_map(number).collect::<Vec<_>>()).and_then(|a| a.try_into().ok());
        marks.insert(name.clone(), at.ok_or_else(|| format!("{name} needs [x, y] in the picture's pixels, from its top left (null: not marked)."))?);
    }
    let by_hand = args.get("by_hand").and_then(number).unwrap_or(BY_HAND).clamp(0.0, handles::FAR);
    let to = likeness::fit(&doc.settings, &doc.wear, &marks, by_hand)?;
    let settings: Map<String, Value> = SLIDERS.iter().filter(|s| to.of(s.id) != doc.settings.of(s.id)).map(|s| (s.id.into(), json!(to.of(s.id)))).collect();
    let shape: Map<String, Value> = HANDLES.iter().enumerate().filter(|(i, _)| to.shape()[*i] != doc.settings.shape()[*i]).map(|(i, h)| (h.id.into(), json!(to.shape()[i]))).collect();
    said.push_str("Marks on the picture (its pixels): ");
    said.push_str(&marks.iter().map(|(n, p)| format!("{n} [{:.0}, {:.0}]", p[0], p[1])).collect::<Vec<_>>().join(", "));
    let missing: Vec<String> = likeness::names().map(|n| n.0).filter(|n| !marks.contains_key(n)).collect();
    if !missing.is_empty() {
        said.push_str(&format!(".\nNot marked, so not matched: {}", missing.join(", ")));
    }
    said.push_str(&format!(".\nIn the picture, on the face now, and how far off (heights are from the line of the pupils; 1 is the distance between them):\n{}", measured(&likeness::compare(&to, &doc.wear, &marks)?)));
    let beside = file.strip_prefix(dir).unwrap_or(&file).to_string_lossy().to_string();
    let mut change = json!({ "character": args["character"], "settings": settings, "shape": shape, "picture": Picture { file: beside, marks }, "views": text(args, "views").unwrap_or("face front, face three-quarter, face left") });
    for key in ["show", "light"] {
        if let Some(v) = args.get(key) {
            change[key] = v.clone();
        }
    }
    Ok((change, said))
}

/// How far the shape by hand goes in a match, for what the sliders leave (millimetres).
pub const BY_HAND: f32 = 6.0;

/// Near enough that nobody sees it (a share of the distance between the pupils).
pub const NEAR: f32 = 0.05;

fn measured(all: &[likeness::Measure]) -> String {
    all.iter().map(|m| format!("{}: {:.2}, {:.2}, {:+.3}{}\n", m.label, m.picture, m.face, m.off(), if m.off().abs() > NEAR { " (off)" } else { "" })).collect()
}

/// Change what is decided about a clip: `{ touch: { "left hand": "left thigh" }, move: { "right hand": [0, 0.02, 0] } }`.
fn decide(rules: &mut ClipRules, clip: &str, v: &Value) -> Result<(), String> {
    let wrong = || format!("motion for {clip} is {{ touch: {{ \"left hand\": \"left thigh\" }}, move: {{ \"right hand\": [0, 0.02, 0] }} }}, or null for automatic.");
    let given = v.as_object().ok_or_else(wrong)?;
    if given.is_empty() || given.keys().any(|k| k != "touch" && k != "move") {
        return Err(wrong());
    }
    let hand = |name: &str| HANDS.into_iter().find(|h| h.eq_ignore_ascii_case(name.trim())).ok_or_else(|| format!("{clip}: \"{name}\" isn't a hand. There are: {}.", HANDS.join(", ")));
    for key in ["touch", "move"].into_iter().filter(|k| given.contains_key(*k)) {
        if given[key].is_null() {
            if key == "touch" { rules.touch.clear() } else { rules.shift.clear() }
            continue;
        }
        for (name, v) in given[key].as_object().ok_or_else(wrong)? {
            let hand = hand(name)?;
            if key == "move" {
                let by: Option<Vec<f32>> = if v.is_null() { Some(vec![0.0; 3]) } else { v.as_array().and_then(|a| a.iter().map(number).collect()) };
                let by: Option<[f32; 3]> = by.and_then(|b| b.try_into().ok()).filter(|b: &[f32; 3]| b.iter().all(|x| x.abs() <= FURTHEST));
                rules.set_moved(hand, by.ok_or_else(|| format!("{clip}: {hand} moves by [out, up, forward] in metres, each -{FURTHEST} to {FURTHEST}."))?);
                continue;
            }
            match v.as_str().map(|w| w.trim().to_lowercase()).as_deref() {
                None if v.is_null() => drop(rules.touch.remove(hand)),
                Some("automatic") => drop(rules.touch.remove(hand)),
                Some("nothing") => drop(rules.touch.insert(hand.into(), None)),
                Some(words) if touch(words).is_some() => drop(rules.touch.insert(hand.into(), Some(words.into()))),
                _ => return Err(format!("{clip}: {hand} can touch {}, each also with \" when near\" after it; or \"nothing\", or \"automatic\".", PLACES.join(", "))),
            }
        }
    }
    Ok(())
}

/// What hands do in a clip, in words.
fn said_rules(clip: &str, rules: Option<&ClipRules>) -> String {
    let hands = touches(clip, rules);
    let all = (0..2).map(|i| {
        let own = rules.is_some_and(|r| r.touch.contains_key(HANDS[i]));
        let on = match hands[i] {
            Some((p, near)) => format!("on the {}{}", PLACES[p], if near { " when near" } else { "" }),
            None if own => "touches nothing".into(),
            None => "free".into(),
        };
        let by = rules.map_or([0.0; 3], |r| r.moved(HANDS[i]));
        let by = if by == [0.0; 3] { String::new() } else { format!(", moved [{}]", by.map(|x| format!("{x}")).join(", ")) };
        format!("{} {on}{}{by}", HANDS[i], if own { " (set)" } else { "" })
    });
    all.collect::<Vec<_>>().join("; ")
}

/// How animations fit the body: which moments are still wrong, or were moved far to be right.
fn motion(cwd: &Path, args: &Value, job: Job) -> Result<String, String> {
    let Job::Tell { path, doc, said, .. } = job else { return Err("No character.".into()) };
    let clips = clips_of(doc.clips_path(path.parent().unwrap_or(cwd)).as_deref())?;
    let list = clips.list();
    let one = text(args, "animation").map(|n| find_clip(&list, n)).transpose()?;
    let (someone, _) = dressed(&doc, path.parent().unwrap_or(cwd));
    let human = &someone.human;
    let solid = human.solid();
    let mut out = said;
    let mut fine = vec![];
    for (i, (name, long)) in list.iter().enumerate().filter(|(i, _)| one.is_none_or(|o| o == *i)) {
        let rules = doc.motion.get(name);
        let fitted = human.fit_on(&solid, &clips, i, rules);
        let mut flags = fitted.flags();
        flags.sort_by(|a, b| a.0.total_cmp(&b.0));
        if flags.is_empty() && rules.is_none() && one.is_none() {
            fine.push(name.as_str());
            continue;
        }
        out.push_str(&format!("{name} ({long:.2} s): {}.\n", said_rules(name, rules)));
        if one.is_some() {
            let most = |g: &dyn Fn(&wundur_human::contact::Moment) -> f32| fitted.moments.iter().map(g).fold(0.0, f32::max) * 100.0;
            out.push_str(&format!("  As it came: hands up to {:.1} cm inside the body, feet up to {:.1} cm under the floor. Fitted: {:.1} and {:.1}.\n", most(&|m| m.hands[0].was.max(m.hands[1].was)), most(&|m| -m.feet[0]), most(&|m| m.hands[0].is.max(m.hands[1].is)), most(&|m| -m.feet[1])));
        }
        for (from, to, worst) in &flags {
            out.push_str(&format!("  {from:.2} to {to:.2} s, worst at {:.2}: {}\n", worst.time, worst.wrong().join(", ")));
        }
        if flags.is_empty() {
            out.push_str("  Nothing to look at.\n");
        }
    }
    if !fine.is_empty() {
        out.push_str(&format!("Fit, with nothing to look at: {}.\n", fine.join(", ")));
    }
    out.push_str("Look at a moment with character_view (animation, time; fit: false is as it came). Change one with character_edit's motion.");
    Ok(out)
}

/// What differs, in words: `waist -0.20 → -0.35`.
pub fn differences(old: &CharacterDoc, new: &CharacterDoc) -> Vec<String> {
    let mut out = vec![];
    let of = |d: &CharacterDoc| d.kind.as_ref().map_or("none".to_string(), |k| format!("{} {}", k.name, value(k.much)));
    if of(old) != of(new) {
        out.push(format!("type {} → {}", of(old), of(new)));
    }
    for s in &SLIDERS {
        let (a, b) = (old.settings.of(s.id), new.settings.of(s.id));
        if a != b {
            out.push(format!("{} {} → {}", s.id, value(a), value(b)));
        }
    }
    for (i, h) in HANDLES.iter().enumerate() {
        let (a, b) = (old.settings.shape()[i], new.settings.shape()[i]);
        if a != b {
            let say = |v: [f32; 3]| format!("[{}]", v.map(value).join(", "));
            out.push(if a == [0.0; 3] { format!("shape {} {}", h.id, say(b)) } else { format!("shape {} {} → {}", h.id, say(a), say(b)) });
        }
    }
    for l in (0..creases::LINES).filter(|_| old.settings.creases() != new.settings.creases()) {
        for w in &creases::WHATS {
            let (a, b) = (old.settings.creases().of(l, w.id), new.settings.creases().of(l, w.id));
            if a != b {
                out.push(format!("wrinkle {} {} {} → {}", creases::id(l), w.id, value(a), value(b)));
            }
        }
    }
    for (slot, ..) in SLOTS {
        let (a, b) = (old.wear.get(slot), new.wear.get(slot));
        if a != b {
            let say = |w: Option<wundur_human::doc::Worn>| w.map_or("nothing".to_string(), |w| worn(&w));
            out.push(format!("{slot} {} → {}", say(a), say(b)));
        }
    }
    if old.tattoos != new.tattoos {
        for i in 0..old.tattoos.len().max(new.tattoos.len()) {
            let (a, b) = (old.tattoos.get(i), new.tattoos.get(i));
            if a != b {
                let say = |t: Option<&Tattoo>| t.map_or("none".to_string(), inked);
                out.push(format!("tattoo {}: {} → {}", i + 1, say(a), say(b)));
            }
        }
    }
    let (was, is) = (Faces::read(&old.faces).0, Faces::read(&new.faces).0);
    let own: std::collections::BTreeSet<&str> = [&was, &is].into_iter().flat_map(|f| f.ready().into_iter().filter(|n| f.is_own(n))).collect();
    for name in own.into_iter().filter(|_| was != is) {
        let of = |f: &Faces| if f.is_own(name) { made_of(&f.written(name)) } else if f.parts(name).is_some() { "as it comes".into() } else { "none".into() };
        if of(&was) != of(&is) {
            out.push(format!("face {name}: {} → {}", of(&was), of(&is)));
        }
    }
    if old.picture != new.picture {
        out.push(match &new.picture {
            Some(p) => format!("the marks on {}", p.file),
            None => "no picture to match".into(),
        });
    }
    if old.clips != new.clips {
        out.push(format!("animations {}", new.clips.as_deref().unwrap_or("none")));
    }
    let mut names: Vec<&String> = old.motion.keys().chain(new.motion.keys()).collect();
    names.sort();
    names.dedup();
    for name in names {
        let of = |m: &Motion| m.get(name).map_or("automatic".to_string(), |r| said_rules(name, Some(r)));
        if old.motion.get(name) != new.motion.get(name) {
            out.push(format!("motion of {name}: {} → {}", of(&old.motion), of(&new.motion)));
        }
    }
    out
}

pub(crate) fn value(x: f32) -> String {
    format!("{:.2}", x).trim_end_matches('0').trim_end_matches('.').to_string()
}

/// What something is made of, where it isn't as usual: plain, new, and for most of them cotton.
fn said_finish(id: &str, f: &Finish) -> Vec<String> {
    let mut out = vec![];
    if f.material != Finish::usual(id).material {
        out.push(format!("material {}", f.material.name()));
    }
    if f.pattern != Pattern::default() {
        out.push(format!("pattern {}", f.pattern.name()));
        out.extend(f.second.map(|c| format!("pattern_color {c}")));
    }
    out.extend(f.trim.map(|c| format!("trim {c}")));
    if f.stain > 0.0 {
        out.extend(f.stain_color.map(|c| format!("stain_color {c}")));
    }
    out.extend(Finish::NUMBERS.iter().filter_map(|n| Some((n.0, f.get(n.0)?))).filter(|n| n.1 != 0.0).map(|(n, v)| format!("{n} {}", value(v))));
    out
}

fn worn(w: &wundur_human::doc::Worn) -> String {
    let mut said = w.id.clone();
    if let Some(c) = w.color {
        said.push_str(&format!(" {c}"));
    }
    let fit: Vec<String> = match w.cut {
        Some(c) => {
            let neck = Cut::has_neck(&w.id).then(|| format!("neck {}", c.neck.name()));
            let front = (c.front != Front::Plain).then(|| format!("front {}", c.front.name()));
            Cut::controls(&w.id).iter().filter_map(|(n, _)| Some(format!("{n} {}", value(c.get(n)?)))).chain(neck).chain(front).chain(Cut::switches(&w.id).iter().filter(|s| c.has(s.0)).map(|s| s.0.to_string())).chain(w.finish.iter().flat_map(|f| said_finish(&w.id, f))).collect()
        }
        None => Fit::NAMES.iter().filter_map(|n| Some((n, w.fit.get(n)?))).filter(|f| f.1 != 0.0).map(|(n, v)| format!("{n} {}", value(v))).collect(),
    };
    if !fit.is_empty() {
        said.push_str(&format!(" ({})", fit.join(", ")));
    }
    said
}

fn said_changes(old: &CharacterDoc, new: &CharacterDoc) -> String {
    let d = differences(old, new);
    if d.is_empty() { String::new() } else { format!("Changed: {}.\n", d.join(", ")) }
}

/// Them in what they wear, and what of their tattoos couldn't be used. One of ours isn't painted yet.
fn dressed(doc: &CharacterDoc, dir: &Path) -> (Somebody, Vec<String>) {
    let mut s = Somebody::new(doc.settings);
    let wrong = if doc.settings.is_googles() {
        s.set(doc.settings, &doc.wear, &doc.tattoos, dir)
    } else {
        s.human.dress(&doc.wear);
        s.human.tattoo(&doc.tattoos, dir)
    };
    (s, wrong)
}

/// How somebody is posed for a picture, whichever skin is drawn.
type Posing<'a> = Box<dyn Fn(&Human) -> Scene + 'a>;

/// The facts, and the pictures if any are wanted.
fn finish(cwd: &Path, args: &Value, draws: bool, job: Job) -> Result<(String, Option<PathBuf>), String> {
    let (path, doc, panel, said) = match job {
        Job::Say(text) => return Ok((text, None)),
        Job::Tell { path, doc, panel, said } => (path, doc, panel, said),
    };
    let (mut someone, not_inked) = dressed(&doc, path.parent().unwrap_or(cwd));
    let (googles, no_face) = (someone.is_googles(), someone.human.own_faces(&doc.faces));
    let mut out = said;
    out.push_str(&format!("{}: {:.2} m tall, {} triangles.\n", shown(cwd, &path), someone.human.height(), someone.triangles()));
    if googles {
        out.push_str("On Google's model of a human, in the maker for those: it can't be exported yet.\n");
    }
    if let Some(k) = &doc.kind {
        out.push_str(&format!("Made from the type {}, {} of it.\n", k.name, value(k.much)));
    }
    let moved: Vec<String> = SLIDERS.iter().filter(|s| s.is_for(googles) && doc.settings.of(s.id) != s.usual).map(|s| format!("{} {}", s.id, value(doc.settings.of(s.id)))).collect();
    out.push_str(&format!("Sliders away from their usual: {}.\n", if moved.is_empty() { "none".into() } else { moved.join(", ") }));
    let wears: Vec<String> = doc.wear.all().map(|w| format!("{} {}{}", w.slot, worn(&w), if item(w.slot, &w.id).is_none() { " (there is no such item: nothing is drawn)" } else { "" })).collect();
    out.push_str(&format!("Wears: {}.\n", if wears.is_empty() { "nothing but a plain cover".into() } else { wears.join(", ") }));
    if !doc.tattoos.is_empty() {
        out.push_str(&format!("Tattoos: {}.\n", doc.tattoos.iter().enumerate().map(|(i, t)| format!("{}: {}", i + 1, inked(t))).collect::<Vec<_>>().join("; ")));
        not_inked.iter().for_each(|e| out.push_str(&format!("{e}\n")));
    }
    // Google's model has faces of its own.
    if !googles {
        let faces = someone.human.faces();
        let own: Vec<String> = faces.ready().into_iter().filter(|n| faces.is_own(n)).map(|n| format!("{n} ({})", made_of(&faces.written(n)))).collect();
        if !own.is_empty() {
            out.push_str(&format!("Faces of their own, beside the ready ones: {}.\n", own.join("; ")));
        }
        no_face.iter().for_each(|e| out.push_str(&format!("{e}\n")));
    }
    let limits = limited(&doc.settings);
    if !limits.held.is_empty() {
        out.push_str(&format!("Held back, as the face would cross itself or the body can't go that far: {}.\n", limits.held.iter().map(|id| format!("{id} (drawn at {})", value(limits.settings.of(id)))).collect::<Vec<_>>().join(", ")));
    }
    for group in &limits.eased {
        out.push_str(&format!("{group}: too many sliders far out together, so all are drawn eased off.\n"));
    }
    let owed = credits(&doc.wear);
    if !owed.is_empty() {
        out.push_str(&format!("Any game with this character in it must credit:\n{}", credit_lines(owed)));
    }
    // Turning the tab is for the person; the agent looks with the others.
    let Some(shots) = shots(args)?.filter(|_| draws) else { return Ok((out.trim_end().into(), None)) };
    let dir = path.parent().unwrap_or(cwd);
    if !googles {
        someone.human.paint();
    }
    // What their face does is no part of the character: only of the picture. In the person's own view it is as there.
    let theirs = panel.as_ref().map(|p| p.does.clone()).filter(|_| shots.contains(&Shot::Panel)).unwrap_or_default();
    let exported = |what: &str| if googles { String::new() } else { format!(", as the export's {what}") };
    let shut = args.get("eyes_shut").and_then(number).unwrap_or(theirs.shut).clamp(0.0, 1.0);
    if shut > 0.0 {
        out.push_str(&format!("Eyes shut {}{}.\n", value(shut), exported("Blink shape does")));
    }
    let says = text(args, "mouth").map(said_by).transpose()?.unwrap_or(theirs.says);
    let shapes = |of: &[(&'static str, f32)]| of.iter().map(|(n, k)| format!("{n} {}", value(*k))).collect::<Vec<_>>().join(", ");
    if !says.is_empty() {
        out.push_str(&format!("The mouth at {}{}.\n", shapes(&says), exported("shapes of those names do")));
    }
    let face = text(args, "face").map(|f| faced(&doc, f)).transpose()?.unwrap_or(Does { moves: theirs.moves, looks: theirs.looks, ..Default::default() });
    if googles {
        // One of theirs is made of many moves, and goes by the name it was asked for.
        match text(args, "face") {
            _ if face.moves.is_empty() => {}
            Some(f) => out.push_str(&format!("With the face at {f}.\n")),
            None => out.push_str("With the face they have on in the tab.\n"),
        }
    } else if !face.looks.is_empty() {
        let whole = someone.human.faces().ready();
        let parts = if face.looks.iter().all(|l| whole.contains(&l.0)) { "" } else { " (single parts of a face are in it only with capture: true)" };
        out.push_str(&format!("With the face at {}, as the export's shapes of those names do{parts}.\n", shapes(&face.looks)));
    }
    someone.act(Does { says, shut, ..face });
    // The animation the call names, or for the person's own view the one in their tab.
    let mut pose: Option<Posing> = None;
    let in_panel = panel.as_ref().and_then(|p| p.clip.clone()).filter(|_| shots.iter().any(|s| matches!(s, Shot::Panel)));
    let wanted = text(args, "animation").map(|n| (n.to_string(), args.get("time").and_then(number))).or(in_panel.map(|(n, t)| (n, Some(t))));
    if let Some((name, time)) = wanted {
        let clips = clips_of(doc.clips_path(dir).as_deref())?;
        let list = clips.list();
        let i = find_clip(&list, &name)?;
        let time = time.unwrap_or(list[i].1 * 0.25).clamp(0.0, list[i].1);
        out.push_str(&format!("Posed as in {} at {time:.2} of {:.2} s.\n", list[i].0, list[i].1));
        // As the person has it, when it is their view.
        let theirs = panel.as_ref().is_none_or(|p| p.fit) || !shots.contains(&Shot::Panel);
        pose = Some(if flag(args, "fit").unwrap_or(theirs) {
            let rules = doc.motion.get(&list[i].0);
            let fitted = someone.human.fit_clip(&clips, i, rules);
            let flags: Vec<String> = fitted.flags().iter().map(|f| format!("at {:.2} s {}", f.2.time, f.2.wrong().join(", "))).collect();
            out.push_str(&format!("Fitted to the body: {}. {}\n", said_rules(&list[i].0, rules), if flags.is_empty() { "Nothing to look at in it.".into() } else { format!("To look at: {}.", flags.join("; ")) }));
            Box::new(move |h| h.pose_fitted(&clips, i, time, &fitted))
        } else {
            out.push_str("As it came, not fitted to the body.\n");
            Box::new(move |h| h.pose(Some((&clips, i, time))))
        });
    }
    let posed = pose.as_ref().map(|p| p(&someone.human));
    // Tattoos are found on our own skin, whichever is drawn.
    let marks = (googles && shots.iter().any(|s| matches!(s, Shot::Tattoo(_)))).then(|| someone.with_own_skin(|h| pose.as_ref().map_or_else(|| h.pose(None), |p| p(h))));
    let tall = args.get("size").and_then(number).unwrap_or(640.0).clamp(256.0, 1024.0) as u32;
    let sheet = picture(&someone.human, None, posed, marks.as_ref(), &shots, light(args)?, panel.as_ref(), tall)?;
    let (file, names) = save_sheet(cwd, &path, "character", &sheet, &shots)?;
    out.push_str(&format!("Picture {}: {names}.", shown(cwd, &file)));
    Ok((out, Some(file)))
}

/// Keep a sheet of pictures with the project's others; its file, and what it shows.
fn save_sheet(cwd: &Path, character: &Path, kind: &str, sheet: &image::RgbImage, shots: &[Shot]) -> Result<(PathBuf, String), String> {
    let own = cwd.join(".wundur");
    std::fs::create_dir_all(own.join("looks")).map_err(|e| e.to_string())?;
    if !own.join(".gitignore").exists() {
        let _ = std::fs::write(own.join(".gitignore"), "*\n");
    }
    let stem = character.file_name().map(|n| n.to_string_lossy().to_lowercase().replace(".character.json", "")).unwrap_or_default();
    let file = own.join("looks").join(format!("{stem}.{kind}.png"));
    sheet.save(&file).map_err(|e| format!("Couldn't save the picture: {e}"))?;
    let names: Vec<String> = shots.iter().map(Shot::name).collect();
    Ok((file, names.join(", ")))
}

/// The animation a name means: all of it, else part of it.
pub fn find_clip(list: &[(String, f32)], name: &str) -> Result<usize, String> {
    let want = name.to_lowercase();
    let at = list.iter().position(|c| c.0.to_lowercase() == want).or_else(|| list.iter().position(|c| c.0.to_lowercase().contains(&want)));
    at.ok_or_else(|| format!("There is no animation \"{name}\". There are: {}.", list.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ")))
}

#[derive(Clone, Debug, PartialEq)]
enum Shot {
    /// As the person's tab has it.
    Panel,
    From { part: Part, yaw: f32, pitch: f32, name: String },
    /// One of their tattoos up close, from where it faces.
    Tattoo(usize),
}

impl Shot {
    fn name(&self) -> String {
        match self {
            Shot::Panel => "as the person sees it".into(),
            Shot::From { name, .. } => name.clone(),
            Shot::Tattoo(i) => format!("tattoo {}", i + 1),
        }
    }
}

/// `front`, `face`, `face left`, `legs back`, `panel`.
fn shot_of(given: &str) -> Result<Shot, String> {
    let name = given.trim().to_lowercase();
    if name == "panel" {
        return Ok(Shot::Panel);
    }
    let (first, rest) = name.split_once(' ').unwrap_or((&name, ""));
    if first == "tattoo" {
        let n = if rest.is_empty() { Some(1) } else { rest.trim().parse::<usize>().ok() };
        return n.filter(|n| (1..=tattoo::MOST).contains(n)).map(|n| Shot::Tattoo(n - 1)).ok_or_else(|| "A tattoo is looked at by its number: \"tattoo 2\".".into());
    }
    let (part, view) = match Part::parse(first) {
        Some(p) => (p, rest.trim()),
        None => (Part::Body, name.as_str()),
    };
    let wrong = || format!("\"{given}\" isn't a view. A view is front, left, right, back, three-quarter, back-three-quarter or top, alone or after a part ({}): \"face\", \"face left\", \"legs back\". \"tattoo 2\" is their second tattoo up close. Or panel: as the person's tab has it.", Part::ALL.map(Part::name).join(", "));
    let (yaw, pitch) = match if view.is_empty() { View::Front } else { View::parse(view).ok_or_else(wrong)? } {
        View::Front => (0.0, 2.0),
        View::Left => (90.0, 2.0),
        View::Right => (270.0, 2.0),
        View::Back => (180.0, 2.0),
        View::ThreeQuarter => (35.0, 8.0),
        View::BackThreeQuarter => (215.0, 8.0),
        View::Top => (0.0, 80.0),
        View::Bottom => return Err(wrong()),
    };
    Ok(Shot::From { part, yaw, pitch, name })
}

/// The light a call asks for, if it does.
fn light(args: &Value) -> Result<Option<Rig>, String> {
    let Some(name) = text(args, "light") else { return Ok(None) };
    Rig::from_id(name).map(Some).ok_or_else(|| format!("There is no light \"{name}\". There are: {}.", Rig::ALL.map(Rig::id).join(", ")))
}

/// The views a call asks for. None: no picture.
fn shots(args: &Value) -> Result<Option<Vec<Shot>>, String> {
    let given: Vec<String> = match args.get("views") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        Some(v) => v.as_str().unwrap_or_default().split(',').map(str::to_string).collect(),
    };
    let given: Vec<&str> = given.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if given == ["none"] {
        return Ok(None);
    }
    if given.len() > MOST {
        return Err(format!("At most {MOST} views at a time."));
    }
    let given = if given.is_empty() { vec!["front", "three-quarter", "back", "face"] } else { given };
    given.into_iter().map(shot_of).collect::<Result<_, _>>().map(Some)
}

/// The shots side by side, `tall` pixels each.
/// `file`: what was written of them, to draw instead; `posed`: in the middle of an animation; `marks`:
/// what tattoos are found on, where that isn't what is drawn.
#[allow(clippy::too_many_arguments)]
fn picture(human: &Human, file: Option<&Model>, posed: Option<Scene>, marks: Option<&Scene>, shots: &[Shot], light: Option<Rig>, panel: Option<&Panel>, tall: u32) -> Result<image::RgbImage, String> {
    let wide = tall * 4 / 5;
    let (across, down) = (shots.len().min(ACROSS) as u32, shots.len().div_ceil(ACROSS) as u32);
    let mut sheet = image::RgbImage::from_pixel(across * wide, down * tall, image::Rgb([150, 152, 156]));
    let mut r = crate::model_view::renderer();
    let moves = posed.is_some();
    let standing = human.pose(None);
    let body = marks.or(posed.as_ref()).unwrap_or(&standing);
    let inks: Vec<Option<Orbit>> = human.tattoos().iter().map(|t| tattoo::on_head(&t.place).map(|(yaw, pitch, down)| Orbit { yaw, pitch, distance: 0.6, target: Vec3::new(0.0, human.height() - down, 0.03) }).or_else(|| t.spot().map(|at| {
        let (yaw, pitch) = tattoo::angles(at.facing(body));
        Orbit { yaw, pitch, distance: (t.size * 4.0).max(0.35), target: at.posed(body) }
    }))).collect();
    let scene = posed.unwrap_or_else(|| file.map_or_else(|| human.pose(None), |m| wundur_render::pose::pose(m, None)));
    for (n, shot) in shots.iter().enumerate() {
        let (orbit, part, look, w, h) = match shot {
            Shot::Tattoo(i) => {
                let near = inks.get(*i).copied().flatten().ok_or_else(|| format!("There is no tattoo {} to look at: they have {}.", i + 1, inks.len()))?;
                (Some(near), Part::Body, Look { floor: true, light: light.unwrap_or(Rig::Neutral), ..Default::default() }, wide, tall)
            }
            Shot::From { part, yaw, pitch, .. } => (part.orbit(human.height(), *yaw, *pitch), *part, Look { floor: true, light: light.unwrap_or(Rig::Neutral), ..Default::default() }, wide, tall),
            Shot::Panel => {
                let p = panel.ok_or(NO_PANEL)?;
                // Its own shape, as large as fits.
                let (pw, ph) = (p.size.0.max(1) as f32, p.size.1.max(1) as f32);
                let k = (wide as f32 / pw).min(tall as f32 / ph);
                (p.orbit, if p.face { Part::Face } else { Part::Body }, Look { light: light.unwrap_or(p.look.light), ..p.look }, ((pw * k) as u32).max(1), ((ph * k) as u32).max(1))
            }
        };
        let (yaw, pitch) = if let Shot::From { yaw, pitch, .. } = shot { (*yaw, *pitch) } else { crate::character_view::HOME };
        let mut seen = orbit.unwrap_or_else(|| Orbit::fit(&human.pose(None), yaw, pitch, w as f32 / h as f32));
        if moves && !matches!(shot, Shot::Tattoo(_)) {
            seen.target += part.moved(human, &scene);
        }
        let img = r.render(file.unwrap_or(&human.model), &scene, &seen.camera(), &FrameSpec { width: w, height: h, look, best: true });
        let (x0, y0) = ((n % ACROSS) as u32 * wide + (wide - w) / 2, (n / ACROSS) as u32 * tall + (tall - h) / 2);
        for (x, y, p) in img.enumerate_pixels() {
            sheet.put_pixel(x0 + x, y0 + y, image::Rgb([p[0], p[1], p[2]]));
        }
    }
    Ok(sheet)
}

/// What there is to choose from.
fn options(cwd: &Path, args: &Value) -> Result<String, String> {
    let what = text(args, "what").unwrap_or("all");
    let mut out = String::new();
    if matches!(what, "all" | "sliders" | "types") {
        out.push_str(&format!("People to start from, whole, in person (face, body, skin, hair and clothes, all of which can be changed after): {}\n", people::PEOPLE.iter().map(|p| format!("{} ({})", p.name, p.says)).collect::<Vec<_>>().join("; ")));
        out.push_str(&format!("Haircuts, in haircut (they keep the hair's colour; the sliders of Hair shape change them further): {}\n", people::HAIRCUTS.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")));
        out.push_str("Types to start from, in type: each only sets sliders, and any can be changed after (the ones that matter most for it)\n");
        out.extend(KINDS.iter().map(|k| format!("{}: {}\n", k.name, k.shows.join(", "))));
        out.push_str(&format!("Bodies to start from, in body, a woman's or a man's by masculine (a new character has the average one): {}. Each sets only {}\n", bodies::FIGURES.iter().map(|f| format!("{} ({})", f.name, f.says)).collect::<Vec<_>>().join(", "), bodies::PLACES.join(", ")));
        out.push_str(&format!("Any character's folder can have more types, as name.type.json: {{ \"format\": \"wundur-type\", \"version\": 1, \"settings\": {{ \"horn_long\": 0.4 }} }}\nStyles to draw anyone in, in style: {}\n", kinds::STYLES.iter().map(|s| s.name).collect::<Vec<_>>().join(", ")));
    }
    if matches!(what, "all" | "sliders") {
        // By group, in the order each first comes: a slider added later is with its own.
        let mut groups: Vec<&str> = vec![];
        for s in &SLIDERS {
            if !groups.contains(&s.group) {
                groups.push(s.group);
            }
        }
        for group in groups {
            let only = match group {
                wundur_human::GOOGLES => ". Only of characters made in the maker on Google's model",
                wundur_human::TEETH => ". Characters made in the maker on Google's model have only teeth_size, teeth_upper and teeth_lower",
                _ => "",
            };
            out.push_str(&format!("\n{group} (slider, from to, usual: what it is){only}\n"));
            for s in SLIDERS.iter().filter(|s| s.group == group && s.id != "gnm") {
                out.push_str(&format!("{} {} to {}, {}: {}\n", s.id, s.min, s.max, s.usual, s.label));
            }
        }
    }
    if matches!(what, "all" | "sliders") {
        out.push_str(&format!("\nHandles that shape the face on top of the sliders, in character_edit's shape: {{ \"chin\": [out, up, forward] }}, in millimetres up to {}, on both sides alike\n", handles::FAR));
        out.extend(HANDLES.iter().map(|h| format!("{}: {}{}\n", h.id, h.label, if h.paired() { "" } else { " (on the middle: out is always 0)" })));
        out.push_str(&format!("\nAny one wrinkle by itself, in character_edit's creases: {{ \"forehead_2\": {{ \"depth\": 0.5, \"width\": -0.3 }} }}. The groups' sliders do all of a group; these go on top, and bring a line out at any age (depth -1: gone). {}\nLines: {}. own_1 to own_6 are there only when given a depth: move them anywhere.\n", creases::WHATS.iter().map(|w| format!("{} -{1} to {1}: {2}", w.id, w.far, w.label)).collect::<Vec<_>>().join("; "), wrinkle_names()));
        let ids: Vec<&str> = SLIDERS.iter().filter(|s| s.group == "Style").take(STYLES[0].1.len()).map(|s| s.id).collect();
        out.push_str(&format!("\nOnly these five, at simple strengths ({}); a style sets them and the painting too, so prefer style\n", ids.join(", ")));
        out.extend(STYLES.iter().map(|(n, v)| format!("{n}: {}\n", v.map(value).join(", "))));
        out.push_str(&crate::character_cast::told());
    }
    if matches!(what, "all" | "animations") {
        let (file, settings) = match text(args, "character") {
            Some(_) => {
                let path = named(cwd, args)?;
                let doc = CharacterDoc::read(&path)?;
                (doc.clips_path(path.parent().unwrap_or(cwd)), doc.settings)
            }
            None => (None, Settings::default()),
        };
        out.push_str(&format!("\nAnimations (name: seconds, and how fast the feet go over the ground for {}: move them at that speed in a game, or they skate)\n", if text(args, "character").is_some() { "this character" } else { "someone average; name a character for theirs" }));
        let (clips, human) = (clips_of(file.as_deref())?, Human::new(settings));
        out.extend(clips.list().iter().enumerate().map(|(i, (n, s))| format!("{n}: {s:.2}{}\n", clips.speed(&human, i).map(|v| format!(", {v:.2} m/s")).unwrap_or_default())));
        out.push_str(&format!("What a hand ({}) can touch in one, in character_edit's motion: {}.\n", HANDS.join(", "), PLACES.join(", ")));
    }
    let whose = if matches!(what, "all" | "faces") && text(args, "character").is_some() { Some(CharacterDoc::read(&named(cwd, args)?)?) } else { None };
    let googles = whose.as_ref().is_some_and(|d| d.settings.is_googles());
    if matches!(what, "all" | "faces") && googles {
        out.push_str(&format!("\nFaces of somebody on Google's model, as this one is: put one on to look at with character_view's face, with how much of it from 0 to 1 after it if not all (\"Angry 0.7\"). They can't be changed: {}\n", wundur_gnm::FACES.map(|f| f.0).join(", ")));
    }
    if matches!(what, "all" | "faces") && !googles {
        let faces = whose.map_or_else(Faces::default, |d| Faces::read(&d.faces).0);
        out.push_str("\nWhole faces, each one shape of an export; look at one with character_view's face (name: what it is made of, 1 being as far as people go)\n");
        out.extend(faces.ready().iter().map(|n| format!("{n}{}: {}\n", if faces.is_own(n) { if MOODS.iter().any(|m| m.0 == *n) { " (their own way)" } else { " (their own)" } } else { "" }, made_of(&faces.written(n)))));
        out.push_str(&format!("What faces are made of, in character_edit's faces: {{ \"Sly\": {{ \"like\": \"Smirk\", \"browDown\": 0.4 }}, \"Angry\": {{ \"jawOpen\": 0.1 }} }}, each 0 to {} (more than 1 is a cartoon's); without a side it is both, with Left or Right one (their own left)\n", moods::FAR));
        out.extend(PARTS.iter().map(|(group, parts)| format!("  {group}: {}\n", parts.iter().map(|(id, _, says)| format!("{id}{} ({})", if moods::part(id).is_some_and(|p| p.len() == 2) || *id == "eyeBlink" { "*" } else { "" }, says)).collect::<Vec<_>>().join("; "))));
        out.push_str("  *: also with Left or Right\n");
        out.push_str(&format!("Lips can't close for p, b and m with one of these on: {}. {{ \"Laugh talking\": {{ \"like\": \"Laugh\", \"talking\": true }} }} is such a face to speak with: brows and eyes the same, the mouth left to the sounds\n", wordless(&faces, &faces.ready()).join(", ")));
    }
    if matches!(what, "all" | "tattoos") {
        out.push_str(&format!("\nTattoos, in tattoos: a list, each one of\n  design: {}\n  text: up to {} letters (\\n for a new line), with lettering: {}\n  image: a PNG, JPEG or SVG; on white or light paper the paper is left out, so a black drawing on white is best\n  wound: {}; how it has healed is its age, so an old scar is a wound with age 1\nplace: {}\nand numbers:\n", designs(), tattoo::LETTERS, Lettering::ALL.map(|l| l.0).join(", "), wounds(), places()));
        let what = |id: &str| match id {
            "size" => "its longer side in metres on an average body (the skin's picture has about a millimetre a pixel: fine lines need 0.06 or more, less on the head)",
            "turn" => "degrees clockwise. On arms and legs its top points to the body: 90 or -90 for letters along the limb",
            "right" | "up" => "metres over the skin from the place, seen from outside",
            "bend" => "arched, 1 half a circle; below 0 sagging",
            "strength" => "how much ink; how plain a wound is",
            "depth" => "of a wound: how far it goes in, and a scar stands out",
            "blood" => "of a wound: over it, and from 0.3 up running down from it; none once it is healed",
            "sore" => "of a wound: how red the skin round it is",
            "vary" => "of a wound: another number is another like it, so no two need be the same",
            _ => "0 fresh to 1 old: ink goes soft, pale and bluish; a wound is open at 0, a scab at 0.35, a pink scar at 0.6 and a pale one at 1",
        };
        out.extend(tattoo::NUMBERS.iter().map(|n| format!("  {} {} to {}, {}: {}\n", n.id, n.min, n.max, n.usual, what(n.id))));
        out.push_str("  color: #rrggbb, all of it in that ink (black unless it is drawn in colours); of a wound, its blood (red unless given); flip: true mirrors it\nThey are in the skin: clothes cover them, they bend with it, and the export has them. Those on a hat, a mask or an eyepatch (hat front, mask front, eyepatch and so on) are printed on that instead, as they are, white and all: a logo or a badge; they need one to be worn, and wounds don't go there. Look at one with views \"tattoo 1\"\n");
    }
    for (slot, label, usual) in SLOTS.iter().filter(|s| matches!(what, "all" | "wear") || s.0 == what) {
        let note = match *slot {
            "eyes" => "always there; color: the iris, its own unless given",
            _ if is_under(slot) => "usual: nothing. Painted on the skin, so it never shows through or clips. With nothing here, a plain cover is drawn wherever clothes leave the body bare, and nothing under clothes that cover it; color: charcoal unless given",
            _ if has_fit(slot) => "usual: nothing; color: its own unless given; fit: { loose, length, raise }, each -1 to 1, 0 as it comes",
            _ if is_clothes(slot) => "usual: nothing; color: its own unless given",
            _ => "color: a hair colour, brows follow the hair",
        };
        out.push_str(&format!("\n{label}: wear.{slot} ({note})\n"));
        for i in items().iter().filter(|i| i.slot == *slot && i.is_cut()) {
            let usual = Cut::usual(&i.id).unwrap_or_default();
            // As it is when it is put on, which is how people wear it.
            let on = wundur_human::Wear::default().with(slot, &i.id).get(slot).and_then(|w| w.cut).unwrap_or(usual);
            let controls: Vec<String> = Cut::controls(&i.id).iter().map(|(n, label)| {
                let more = match *n {
                    "folds" => "; -1 none: loose cloth hangs and gathers where it would",
                    "drape" => "; -1 a straight tube round the body, 1 falls in at the waist and the back",
                    "flow" => "; -1 folds pile up at the joints and over a waistband, 1 they run from the armpits, the chest and the knees as on clothes that are worn",
                    _ => "",
                };
                format!("{n} ({label}; {} when put on{more})", value(on.get(n).unwrap_or(0.0)))
            }).collect();
            let neck = if Cut::has_neck(&i.id) { format!(", neck: {}", Neck::ALL.map(|n| n.0).join(", ")) } else { String::new() };
            out.push_str(&format!("{}: {}. {} Beside its id and color, each -1 to 1: {}{neck}\n", i.id, i.name, if is_under(slot) { "From small to full." } else { if is_on_head(slot) { "Made to the head as it is, and goes with any hair: none shows above a hat's edge or through a mask." } else { "START HERE: Wundur cuts it to the body, so it fits any shape and moves cleanly." } }, controls.join(", ")));
            match *slot {
                "top" => out.push_str("  true or false (usual false): collar (folds over the neckline: crew a shirt collar, v an open polo, scoop a flat round one, high a turned-over roll-neck), cuff (sleeves end in one), tucked (into the bottom, whose waist then shows with a waistband; length then has no effect), pockets (one on the chest)\n  front: plain (usual), zip, buttons: a strip down the middle; with a collar, buttons make it a shirt\n"),
                "outer" => {
                    let has = Cut::switches(&i.id).iter().map(|(n, label)| format!("{n} ({label}; usual {})", *n == "pockets" || usual.has(n))).collect::<Vec<_>>().join(", ");
                    out.push_str(&format!("  Goes over a top or a whole-body piece, which is drawn in under it and shows where it is open. true or false: {has}. A hood lies on the back; it can't be put up\n  front: plain, zip, buttons (usual {}): what closes it, and it stays at the edges when open\n", usual.front.name()));
                }
                "bottom" if Cut::is_skirt(&i.id) => out.push_str("  One skirt from a mini to the ankle, from a pencil's to a full one (leg). It goes with any top, tucked in or over it. The slit is on the character's left. true or false: pockets (usually true)\n"),
                "whole" => out.push_str("  A dress in one piece, with a bodice as a T-shirt's and a skirt like base_skirt's, sewn on where rise puts the waist (1: under the bust). A jacket goes over it. The slit is on the character's left. sleeve -1: none. true or false (usual false): collar, cuff (sleeves end in one)\n  front: plain (usual), zip, buttons: a strip from the neck to the waist\n"),
                "bottom" => out.push_str("  true or false (usual false): cuff (the legs' ends are turned up; denim shows its pale side), boots (the legs go into the shoes, out of sight; else they go over them), cargo (a pocket with a flap on each thigh); pockets (at the hips and behind) is usually true\n"),
                "shoes" => out.push_str("  Flat ankle boots on a rubber sole, which lifts the character by its thickness. laces: true or false (true when put on): laces, eyelets, a toe cap and stitching; false is a plain boot. length runs from just over the ankle to mid-calf. pattern_color is the sole's colour (nearly black unless given). Trousers go over them unless the bottom has boots: true\n"),
                _ => {}
            }
            if is_on_head(slot) {
                let w = wundur_human::Wear::default().with(slot, &i.id).get(slot).expect("it was just put on");
                let has: Vec<String> = Cut::switches(&i.id).iter().map(|(n, label)| format!("{n} ({label}; {} when put on)", usual.has(n))).collect();
                if !has.is_empty() {
                    out.push_str(&format!("  true or false: {}\n", has.join(", ")));
                }
                if let Some(name) = w.trim_name() {
                    out.push_str(&format!("  trim: #rrggbb: {}\n", name.to_lowercase()));
                }
                if i.id == "base_mask" || i.id == "base_cup_mask" {
                    out.push_str("  rise 0 is over the nose, -0.5 leaves the nose out, -1 is under the chin\n");
                }
                if w.has_cloth() {
                    out.push_str(&format!("  material: {} (usual {})", Fabric::ALL.map(|n| n.0).join(", "), Finish::usual(&i.id).material.name()));
                    if w.has_pattern() {
                        out.push_str(&format!("; pattern: {}, with pattern_color and pattern_scale", Pattern::ALL.map(|n| n.0).join(", ")));
                    }
                    out.push_str("; seams, texture; ");
                } else {
                    out.push_str("  ");
                }
                out.push_str("shine -1 to 1; worn, stain (with stain_color, stain_size, stain_place, stain_wet, scatter) 0 to 1\n");
            } else if !is_under(slot) {
                let of = |all: &[&str]| all.join(", ");
                out.push_str(&format!(
                    "  What it is made of: material: {} (usual {}; each has a colour of its own unless color is given); pattern: {} (usual solid; two-tone is {}); pattern_color (one that stands out unless given); pattern_scale -1 small to 1 large; seams 0 to 1: how much its seams, stitches and hems show (1 when put on; none on boots); texture 0 even to 1: a deeper weave and uneven dye (0.4 when put on); shine -1 dull to 1 shining, beside what the material is (0; boots -0.4 when put on); worn 0 new to 1 worn out: faded where it rubs, grimy at the hems\n  Stains and tears, all 0 when put on: stain 0 to 1: how much of it is stained, with stain_color (mud; any colour does: blood #4a120e, soot #1e1c1b, dust #a89270, paint); stain_size -1 drops and splashes to 1 soaked; stain_place -1 only low to 1 only high, 0 all over; stain_wet 0 dried in to 1 wet and shining; ragged 0 to 1: hems and sleeve ends torn, a few millimetres to a hand's width; holes 0 to 1 with hole_size and hole_place, both -1 to 1 (what is under it shows: skin, a shirt, plain underwear); scatter 0 to 1: any other number puts them elsewhere, so that two people don't match. Boots: only stains\n",
                    of(&Fabric::ALL.map(|n| n.0)),
                    Finish::usual(&i.id).material.name(),
                    of(&Pattern::ALL.map(|n| n.0)),
                    if matches!(*slot, "top" | "whole") { "sleeves, neckband, collar and cuffs" } else if *slot == "outer" { "sleeves, collar or hood, cuffs and ribs" } else if *slot == "shoes" { "nothing on boots, whose sole has pattern_color" } else { "a band down the outside of each leg, or down a skirt's sides" },
                ));
            }
        }
        for i in items().iter().filter(|i| i.slot == *slot && !i.is_cut() && !i.is_old()) {
            out.push_str(&format!("{}: {}{}{}\n", i.id, i.name, if i.id == *usual { " (usual)" } else { "" }, if i.needs_credit() { format!(" [must credit {}, {}]", i.author, i.licence) } else { String::new() }));
        }
    }
    if out.is_empty() {
        return Err(format!("what is all, types, sliders, wear, faces, tattoos, animations, or one of {}.", SLOTS.map(|s| s.0).join(", ")));
    }
    Ok(out.trim().into())
}

impl Part {
    pub const ALL: [Part; 6] = [Part::Body, Part::Face, Part::Upper, Part::Legs, Part::Hand, Part::Feet];

    pub fn name(self) -> &'static str {
        match self {
            Part::Body => "body",
            Part::Face => "face",
            Part::Upper => "upper",
            Part::Legs => "legs",
            Part::Hand => "hand",
            Part::Feet => "feet",
        }
    }

    fn parse(s: &str) -> Option<Part> {
        match s {
            "head" => Some(Part::Face),
            "torso" | "chest" => Some(Part::Upper),
            "hands" => Some(Part::Hand),
            _ => Part::ALL.into_iter().find(|p| p.name() == s),
        }
    }

    /// Framed on someone this tall, standing. None: all of them, fitted.
    pub fn orbit(self, height: f32, yaw: f32, pitch: f32) -> Option<Orbit> {
        let (target, distance) = match self {
            Part::Body => return None,
            Part::Face => (Vec3::new(0.0, height - 0.12, 0.03), 0.95),
            Part::Upper => (Vec3::new(0.0, height * 0.76, 0.0), height * 1.25),
            Part::Legs => (Vec3::new(0.0, height * 0.27, 0.0), height * 1.3),
            // Its left, where the arm hangs.
            Part::Hand => (Vec3::new(height * 0.272, height * 0.585, 0.04), 0.8),
            Part::Feet => (Vec3::new(0.0, height * 0.05, 0.05), 1.1),
        };
        Some(Orbit { yaw, pitch, distance, target })
    }

    /// How far an animation has carried it from where it is standing.
    pub fn moved(self, human: &Human, scene: &wundur_render::pose::Scene) -> Vec3 {
        let joint = match self {
            Part::Body | Part::Feet => None,
            Part::Face => Some("mixamorig:Head"),
            Part::Upper => Some("mixamorig:Spine2"),
            Part::Legs => Some("mixamorig:Hips"),
            Part::Hand => Some("mixamorig:LeftHand"),
        };
        match joint.and_then(|j| human.joint(j)) {
            Some(j) => scene.world[j + 1].w_axis.truncate() - human.rest()[j].at,
            None => Vec3::new(scene.center().x, 0.0, scene.center().z),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_change(from: &CharacterDoc, args: Value) -> Result<CharacterDoc, String> {
        changed(from, &args, Path::new("/p"), Path::new("/p/a.character.json"))
    }

    #[test]
    fn a_change_is_made_whole_or_not_at_all_and_errors_name_what_there_is() {
        let d = CharacterDoc::default();
        let a = try_change(&d, json!({ "settings": { "age": "40", "Skin tone": 0.8 }, "wear": { "hair": { "id": "bob01", "color": "#804020" }, "lashes": null, "top": "janexx_old_female_sweater" } })).unwrap();
        assert_eq!((a.settings.of("age"), a.settings.of("tone")), (40.0, 0.8));
        let said = differences(&d, &a);
        assert_eq!(said[..2], ["age 25 → 40", "tone 1 → 0.8"]);
        assert_eq!(said[3..], ["lashes eyelashes01 #181210 → nothing", "hair ponytail01 #4a3021 → bob01 #804020", "top nothing → janexx_old_female_sweater"]);
        // Brows go with the hair.
        assert!(said[2].starts_with("brows eyebrow001") && said[2].ends_with("#603018"), "{}", said[2]);
        // A colour alone; its own colours again; a whole-body piece after the top comes off.
        let b = try_change(&a, json!({ "wear": { "top": { "color": "#102030" } } })).unwrap();
        assert_eq!(b.wear.get("top").unwrap().color.unwrap().to_string(), "#102030");
        assert_eq!(try_change(&b, json!({ "wear": { "top": { "color": "original" } } })).unwrap(), a);
        // How it sits: what is given changes, and it is told.
        let f = try_change(&b, json!({ "wear": { "top": { "fit": { "length": -0.5, "loose": 0.3 } } } })).unwrap();
        let f = try_change(&f, json!({ "wear": { "top": { "fit": { "loose": null } } } })).unwrap();
        assert_eq!(differences(&b, &f), ["top janexx_old_female_sweater #102030 → janexx_old_female_sweater #102030 (length -0.5)"]);
        assert_eq!(try_change(&f, json!({ "wear": { "top": { "fit": null } } })).unwrap(), b);
        // What Wundur cuts: its controls beside its id, told back in full.
        let t = try_change(&d, json!({ "wear": { "top": { "id": "base_top", "fit": 0.4, "sleeve": -1, "neck": "scoop", "color": "#55585c" } } })).unwrap();
        // Tattoos: a list is all of them, an object changes some; what can't be is said.
        let i = try_change(&d, json!({ "tattoos": [{ "design": "Lotus", "place": "Nape", "size": 0.08 }, { "text": "Ada", "lettering": "block", "place": "left inner forearm", "turn": 90, "color": "#204060" }] })).unwrap();
        assert_eq!(differences(&d, &i), ["tattoo 1: none → lotus on the nape (size 0.08)", "tattoo 2: none → “Ada” in block on the left inner forearm (size 0.1, turn 90, color #204060)"]);
        let j = try_change(&i, json!({ "tattoos": { "1": null, "2": { "size": 0.125, "up": -0.01, "color": null }, "new": { "design": "sun", "place": "chest", "flip": true } } })).unwrap();
        assert_eq!(j.tattoos.iter().map(inked).collect::<Vec<_>>(), ["“Ada” in block on the left inner forearm (size 0.125, turn 90, up -0.01)", "sun on the chest (size 0.1, flip)"]);
        assert_eq!(try_change(&j, json!({ "tattoos": null })).unwrap(), d);
        assert_eq!(try_change(&j, json!({ "reset": true })).unwrap().tattoos, []);
        // A wound is one too, with numbers of its own.
        let w = try_change(&d, json!({ "tattoos": [{ "wound": "Stitched cut", "place": "left cheek", "size": 0.05, "blood": 0.6, "vary": 0.2 }] })).unwrap();
        assert_eq!(differences(&d, &w), ["tattoo 1: none → stitches on the left cheek (size 0.05, blood 0.6, vary 0.2)"]);
        for (bad, says) in [
            (json!([{ "wound": "dragon", "place": "nape" }]), "scratches"),
            (json!([{ "design": "sun", "place": "nape", "blood": 1 }]), "Only a wound has blood"),
            (json!([{ "design": "lotus" }]), "back of hand"),
            (json!([{ "place": "nape" }]), "What is the tattoo"),
            (json!([{ "design": "skull", "place": "nape" }]), "mandala"),
            (json!([{ "design": "sun", "text": "x", "place": "nape" }]), "design and text"),
            (json!([{ "image": "none.png", "place": "nape" }]), "no such picture"),
            (json!([{ "design": "sun", "place": "tail" }]), "left or right"),
            (json!([{ "design": "sun", "place": "nape", "size": 5 }]), "0.01 to 0.5"),
            (json!([{ "design": "sun", "place": "nape", "glow": 1 }]), "no \"glow\""),
            (json!({ "3": { "size": 0.1 } }), "1 to 2"),
        ] {
            let e = try_change(&i, json!({ "tattoos": bad })).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
        // Somebody ready-made, with another cut and older: what is said goes on top of who it is.
        let k = try_change(&d, json!({ "person": "kofi", "haircut": "Buzz cut", "settings": { "age": 50 }, "wear": { "top": { "color": "#203040" } } })).unwrap();
        assert_eq!((k.settings.of("masculine"), k.settings.of("african"), k.settings.of("age"), people::cut_of(&k).map(|c| c.id)), (1.0, 1.0, 50.0, Some("buzz")));
        assert_eq!(k.wear.get("top").and_then(|t| t.color).unwrap().to_string(), "#203040");
        assert!(try_change(&d, json!({ "person": "Bob" })).unwrap_err().contains("Nora") && try_change(&d, json!({ "haircut": "Mullet" })).unwrap_err().contains("Afro"));
        assert!(matches!(shot_of("tattoo 2"), Ok(Shot::Tattoo(1))) && shot_of("tattoo x").is_err());
        assert_eq!(differences(&d, &t), ["top nothing → base_top #55585c (fit 0.4, length 0.2, sleeve -1, drape 0.6, folds 0, flow 1, neck scoop, seams 1, texture 0.4)"]);
        let made = try_change(&t, json!({ "wear": { "top": { "material": "denim", "pattern": "plaid", "pattern_color": "#102030", "pattern_scale": -0.5, "worn": 0.4 } } })).unwrap();
        assert!(differences(&t, &made)[0].ends_with("neck scoop, material denim, pattern plaid, pattern_color #102030, seams 1, texture 0.4, pattern_scale -0.5, worn 0.4)"));
        assert_eq!(try_change(&made, json!({ "wear": { "top": { "material": null, "pattern": "solid", "pattern_color": null, "pattern_scale": 0, "worn": null } } })).unwrap(), t);
        let torn = try_change(&t, json!({ "wear": { "top": { "stain": 0.5, "stain_color": "#4a120e", "stain_place": 0.6, "holes": 0.3, "ragged": 1 } } })).unwrap();
        assert!(differences(&t, &torn)[0].ends_with("stain_color #4a120e, seams 1, texture 0.4, stain 0.5, stain_place 0.6, ragged 1, holes 0.3)"), "{:?}", differences(&t, &torn));
        assert!(try_change(&t, json!({ "wear": { "shoes": { "id": "base_boots", "holes": 1 } } })).unwrap_err().contains("stained"));
        let t = try_change(&t, json!({ "wear": { "top": { "fit": null, "neck": null } } })).unwrap();
        assert_eq!(differences(&d, &t), ["top nothing → base_top #55585c (fit 0, length 0.2, sleeve -1, drape 0.6, folds 0, flow 1, neck crew, seams 1, texture 0.4)"]);
        let k = try_change(&t, json!({ "wear": { "top": { "collar": true, "tucked": "true" }, "bottom": { "id": "base_bottom", "cuff": true } } })).unwrap();
        assert_eq!(differences(&t, &k), ["top base_top #55585c (fit 0, length 0.2, sleeve -1, drape 0.6, folds 0, flow 1, neck crew, seams 1, texture 0.4) → base_top #55585c (fit 0, length 0.2, sleeve -1, drape 0.6, folds 0, flow 1, neck crew, collar, tucked, seams 1, texture 0.4)", "bottom nothing → base_bottom (fit -0.4, length 1, rise 0, leg -0.35, drape 0.6, folds 0, flow 1, cuff, pockets, seams 1, texture 0.4)"]);
        assert_eq!(try_change(&k, json!({ "wear": { "top": { "collar": null, "tucked": false }, "bottom": null } })).unwrap(), t);
        let j = try_change(&t, json!({ "wear": { "outer": { "id": "base_jacket", "open": false, "front": "buttons", "material": "leather", "color": "#2a2624" } } })).unwrap();
        assert_eq!(differences(&t, &j), ["outer nothing → base_jacket #2a2624 (fit -0.2, length 0, sleeve 1, drape 0.3, folds 0, flow 0, front buttons, collar, cuff, pockets, material leather, seams 1, texture 0.4)"]);
        // null is as it usually is, which for a jacket is open, with a zip, of shell.
        let j = try_change(&j, json!({ "wear": { "outer": { "open": null, "front": null, "material": null } } })).unwrap();
        assert_eq!(differences(&t, &j), ["outer nothing → base_jacket #2a2624 (fit -0.2, length 0, sleeve 1, drape 0.3, folds 0, flow 0, front zip, open, collar, cuff, pockets, seams 1, texture 0.4)"]);
        // What goes under them, beside a whole-body piece too.
        let u = try_change(&d, json!({ "wear": { "whole": "male_worksuit01", "under_top": { "id": "base_under_top", "size": 1 }, "under_bottom": "base_under_bottom" } })).unwrap();
        assert_eq!(differences(&d, &u)[..2], ["under_top nothing → base_under_top (size 1, length -0.75, sleeve -1)", "under_bottom nothing → base_under_bottom (size -0.5, rise 0)"]);
        assert!(u.wear.get("whole").is_some());
        let c = try_change(&b, json!({ "wear": { "whole": "male_worksuit01", "top": null } })).unwrap();
        assert!(c.wear.get("top").is_none() && c.wear.get("whole").is_some());
        // As text, the usual value again, and back to the start.
        assert_eq!(try_change(&a, json!({ "settings": "{\"age\": null, \"tone\": 1}", "reset": false })).unwrap().settings, d.settings);
        assert_eq!(try_change(&c, json!({ "reset": true })).unwrap(), d);
        for (args, says) in [
            (json!({ "settings": { "wings": 1 } }), "waist"),
            (json!({ "settings": { "age": 12 } }), "18 to 90"),
            (json!({ "settings": { "waist": "thin" } }), "number"),
            (json!({ "wear": { "cape": "red" } }), "shoes"),
            (json!({ "wear": { "hair": "wig99" } }), "bob01"),
            (json!({ "wear": { "hair": { "color": "red" } } }), "#3b2a20"),
            (json!({ "wear": { "shoes": { "color": "#102030" } } }), "Nothing is worn"),
            (json!({ "wear": { "bottom": { "id": "cortu_cargo_pants", "fit": { "length": 3 } } } }), "-1 to 1"),
            (json!({ "wear": { "bottom": { "id": "cortu_cargo_pants", "fit": { "width": 1 } } } }), "loose, length, raise"),
            (json!({ "wear": { "top": { "id": "base_top", "neck": "boat" } } }), "scoop"),
            (json!({ "wear": { "top": { "id": "base_top", "collar": "wide" } } }), "true or false"),
            (json!({ "wear": { "bottom": { "id": "base_bottom", "collar": true } } }), "cuff"),
            (json!({ "wear": { "top": { "id": "janexx_old_female_sweater", "tucked": true } } }), "base_top"),
            (json!({ "wear": { "top": { "id": "base_top", "material": "silk" } } }), "denim"),
            (json!({ "wear": { "outer": { "id": "base_jacket", "hood": true } } }), "front"),
            (json!({ "wear": { "outer": { "id": "base_jacket", "front": "laces" } } }), "buttons"),
            (json!({ "wear": { "top": { "id": "base_top", "pattern": "dots" } } }), "two-tone"),
            (json!({ "wear": { "top": { "id": "base_top", "worn": -1 } } }), "from 0 to 1"),
            (json!({ "wear": { "under_top": { "id": "base_under_top", "material": "denim" } } }), "has no"),
            (json!({ "wear": { "top": { "id": "janexx_old_female_sweater", "material": "denim" } } }), "base_top"),
            (json!({ "wear": { "bottom": { "id": "base_bottom", "sleeve": 1 } } }), "rise, leg"),
            (json!({ "wear": { "top": { "id": "base_top", "fit": { "loose": 1 } } } }), "a number from -1 to 1"),
            (json!({ "wear": { "top": { "id": "janexx_old_female_sweater", "sleeve": 1 } } }), "base_top"),
            (json!({ "wear": { "whole": "male_worksuit01", "top": "janexx_old_female_sweater" } }), "one or the other"),
            (json!({ "animations": "gone.glb" }), "no such file"),
            (json!({ "settings": [1] }), "object"),
            (json!({ "motion": { "cartwheel": null } }), "Crouch walk"),
            (json!({ "motion": { "Sitting": { "touch": { "left hand": "moon" } } } }), "left thigh"),
            (json!({ "motion": { "Sitting": { "touch": { "left foot": "belly" } } } }), "right hand"),
            (json!({ "motion": { "Sitting": { "move": { "left hand": [0, 2, 0] } } } }), "0.25"),
            (json!({ "motion": { "Sitting": { "hold": 1 } } }), "touch"),
        ] {
            let e = try_change(&d, args).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
    }

    #[test]
    fn a_character_stays_in_the_maker_it_was_made_in() {
        let (ours, theirs) = (CharacterDoc::default(), wundur_gnm::newcomer());
        for (d, args, says) in [
            (&ours, json!({ "settings": { "gnm": 1 } }), "Google copy"),
            (&ours, json!({ "settings": { "gnm_real": 0.5 } }), "Google copy"),
            (&theirs, json!({ "settings": { "gnm": 0 } }), "stays on the model"),
            // Each has teeth and faces of its own.
            (&theirs, json!({ "settings": { "teeth_gap": 1 } }), "has teeth of its own"),
            (&theirs, json!({ "faces": { "Sly": { "like": "Smirk" } } }), "Shocked"),
            (&theirs, json!({ "face": "Smirk" }), "no face \"Smirk\" on Google's model"),
            (&ours, json!({ "face": "Glaring" }), "Determined"),
        ] {
            let e = try_change(d, args).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
        assert_eq!(try_change(&theirs, json!({ "settings": { "gnm_real": 0.5 }, "face": "glaring 0.5" })).unwrap().settings.of("gnm_real"), 0.5);
        assert_eq!(try_change(&ours, json!({ "settings": { "teeth_gap": 1 }, "face": "smirk 0.5" })).unwrap().settings.of("teeth_gap"), 1.0);
        for args in [json!({ "reset": true }), json!({ "person": "kofi" }), json!({ "another": 3 }), json!({ "style": "Comic" }), json!({ "body": "Slim" })] {
            assert!(try_change(&theirs, args.clone()).unwrap().settings.is_googles(), "{args}");
            assert!(!try_change(&ours, args.clone()).unwrap().settings.is_googles(), "{args}");
        }
    }

    #[test]
    fn what_hands_do_in_an_animation_is_set_told_and_taken_back() {
        let d = CharacterDoc::default();
        let a = try_change(&d, json!({ "motion": { "sitting": { "touch": { "left hand": "nothing" }, "move": { "right hand": [0, 0.02, 0.01] } } } })).unwrap();
        assert_eq!(differences(&d, &a), ["motion of Sitting: automatic → left hand touches nothing (set); right hand on the right thigh, moved [0, 0.02, 0.01]"]);
        // One thing at a time, the rest stays; automatic again; all of a clip.
        let b = try_change(&a, json!({ "motion": { "Sitting": { "touch": { "left hand": "Belly when near", "right hand": "automatic" } } } })).unwrap();
        assert_eq!(said_rules("Sitting", b.motion.get("Sitting")), "left hand on the belly when near (set); right hand on the right thigh, moved [0, 0.02, 0.01]");
        assert_eq!(try_change(&b, json!({ "motion": { "Sitting": { "touch": null, "move": { "right hand": null } } } })).unwrap(), d);
        assert_eq!(try_change(&b, json!({ "motion": { "Sitting": null } })).unwrap(), d);
        assert_eq!(try_change(&b, json!({ "reset": true })).unwrap(), d);
        // The list: one clip with its numbers, all with those that are fine together.
        let doc = try_change(&b, json!({ "settings": { "hips": 1, "thighs": 1, "weight": 0.7 } })).unwrap();
        let list = |args: Value| motion(Path::new("/p"), &args, Job::Tell { path: "/p/a.character.json".into(), doc: Box::new(doc.clone()), panel: None, said: String::new() }).unwrap();
        let one = list(json!({ "animation": "sitting" }));
        assert!(one.starts_with("Sitting (") && one.contains("As it came: hands up to") && !one.contains("Idle"), "{one}");
        let all = list(json!({}));
        assert!(all.contains("Sitting (") && all.contains("Roll (") && all.contains("nothing to look at: Idle"), "{all}");
    }

    #[test]
    fn names_make_files_and_views_are_read() {
        let at = |name: &str| new_path(Path::new("/p"), &json!({ "name": name })).map(|p| p.display().to_string());
        assert_eq!(at("Captain Ada!").unwrap(), "/p/captain-ada.character.json");
        assert_eq!(at("chars/Ada").unwrap(), "/p/chars/ada.character.json");
        assert_eq!(at("chars/Ada.character.json").unwrap(), "/p/chars/Ada.character.json");
        assert!(at("!!").is_err() && at(" ").is_err());
        assert!(matches!(shot_of("Face left").unwrap(), Shot::From { part: Part::Face, yaw: 90.0, .. }));
        assert!(matches!(shot_of("three-quarter").unwrap(), Shot::From { part: Part::Body, yaw: 35.0, .. }));
        assert_eq!(shot_of("panel").unwrap(), Shot::Panel);
        assert!(shot_of("elbow").unwrap_err().contains("feet"));
        assert_eq!(shots(&json!({ "views": "none" })).unwrap(), None);
        assert_eq!(shots(&json!({ "views": ["front", "face"] })).unwrap().unwrap().len(), 2);
        assert_eq!(shots(&json!({})).unwrap().unwrap().len(), 4);
        let list = [("Walk_Fast".to_string(), 1.0), ("Walk".to_string(), 1.0)];
        assert_eq!((find_clip(&list, "walk"), find_clip(&list, "fast")), (Ok(1), Ok(0)));
        assert!(find_clip(&list, "jump").unwrap_err().contains("Walk_Fast"));
    }

    /// Nothing may be written by a call that then can't draw what it was asked for.
    #[test]
    fn a_call_that_cannot_be_answered_is_refused_before_it_changes_anything() {
        let cwd = std::env::temp_dir().join(format!("wundur-character-check-{}", std::process::id()));
        std::fs::create_dir_all(&cwd).unwrap();
        CharacterDoc::default().write(&cwd.join("a.character.json")).unwrap();
        std::fs::write(cwd.join("walks.glb"), "not a glb").unwrap();
        let try_it = |tool: &str, mut args: Value, tab: Option<&CharacterDoc>| {
            args["character"] = json!("a.character.json");
            args["name"] = json!("b");
            check(&cwd, tool, &args, tab)
        };
        for tool in ["character_new", "character_edit", "character_view"] {
            assert!(try_it(tool, json!({ "settings": { "jaw": 0.5 }, "views": "front, back upper" }), None).unwrap_err().contains("back upper"), "{tool}");
            assert_eq!(try_it(tool, json!({ "animation": "walk" }), None), Ok(Some((None, "walk".into()))), "{tool}");
            assert!(try_it(tool, json!({ "time": 1 }), None).unwrap_err().contains("animation"), "{tool}");
            assert!(try_it(tool, json!({ "light": "disco" }), None).unwrap_err().contains("neutral"), "{tool}");
            assert_eq!(try_it(tool, json!({ "views": "face left, legs back", "light": "sunset" }), None), Ok(None));
        }
        assert!(try_it("show_character", json!({ "view": "elbow" }), None).is_err());
        assert_eq!(try_it("show_character", json!({ "animation": "none" }), None), Ok(None));
        assert!(try_it("character_edit", json!({ "views": "panel", "show": false }), None).unwrap_err().contains("show_character"));
        assert_eq!(try_it("character_edit", json!({ "views": "panel", "show": false }), Some(&CharacterDoc::default())), Ok(None));
        // The file it will have by then, or that the tab has.
        let (file, name) = try_it("character_edit", json!({ "animations": "walks.glb", "animation": "walk" }), None).unwrap().unwrap();
        assert_eq!((file.clone(), name.as_str()), (Some(cwd.join("walks.glb")), "walk"));
        assert!(clips_of(file.as_deref()).err().unwrap().contains("walks.glb"));
        assert!(find_clip(&clips_of(None).unwrap().list(), "crouch").is_ok());
        let tab = CharacterDoc { clips: Some("tab.glb".into()), ..Default::default() };
        assert_eq!(try_it("character_view", json!({ "animation": "walk" }), Some(&tab)).unwrap().unwrap().0, Some(cwd.join("tab.glb")));
        let _ = std::fs::remove_dir_all(&cwd);
    }

    #[test]
    fn an_export_is_checked_first_and_writes_over_only_its_own() {
        let cwd = std::env::temp_dir().join(format!("wundur-character-export-{}", std::process::id()));
        std::fs::create_dir_all(&cwd).unwrap();
        let doc = try_change(&CharacterDoc::default(), json!({ "wear": { "top": "janexx_old_female_sweater" } })).unwrap();
        let run = |args: Value| export(&cwd, &args, Job::Tell { path: cwd.join("ada.character.json"), doc: Box::new(doc.clone()), panel: None, said: String::new() });
        for (args, says) in [
            (json!({ "path": "ada.fbx" }), ".glb"),
            (json!({ "triangles": 12 }), "triangles"),
            (json!({ "animations": "idle, moonwalk" }), "moonwalk"),
        ] {
            assert!(run(args).unwrap_err().contains(says));
        }
        assert!(!cwd.join("ada.glb").exists());
        let (text, pic) = run(json!({ "animations": "idle, walk, idle", "triangles": 15000 })).unwrap();
        assert!(text.contains("ada.glb") && text.contains("2 animations") && text.contains("ada.credits.txt"), "{text}");
        assert!(pic.unwrap().is_file() && std::fs::read_to_string(cwd.join("ada.credits.txt")).unwrap().contains("CC BY"));
        run(json!({ "views": "none" })).unwrap();
        std::fs::write(cwd.join("other.glb"), "something else").unwrap();
        assert!(run(json!({ "path": "other.glb" })).unwrap_err().contains("replace"));
        let _ = std::fs::remove_dir_all(&cwd);
    }

    #[test]
    fn unitys_component_goes_into_the_project_once_and_is_not_written_over_when_changed() {
        let cwd = std::env::temp_dir().join(format!("wundur-character-unity-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cwd);
        std::fs::create_dir_all(cwd.join("Assets/People")).unwrap();
        std::fs::create_dir_all(cwd.join("ProjectSettings")).unwrap();
        let run = |joints: f32, args: Value| {
            let doc = try_change(&CharacterDoc::default(), json!({ "settings": { "natural_joints": joints } })).unwrap();
            export(&cwd, &args, Job::Tell { path: cwd.join("Assets/People/ada.character.json"), doc: Box::new(doc), panel: None, said: String::new() })
        };
        let ask = json!({ "unity_script": true, "views": "none", "speech": false, "texture": 256 });
        assert!(run(0.0, ask.clone()).unwrap_err().contains("natural_joints"));
        assert!(!cwd.join("Assets/People/ada.glb").exists());
        // In no project, beside the file.
        assert_eq!(unity_script_path(&cwd.join("Assets/People/ada.glb")), cwd.join("Assets/People/WundurJoints.cs"));
        std::fs::write(cwd.join("ProjectSettings/ProjectVersion.txt"), "m_EditorVersion: 6000.5.2f1").unwrap();
        let at = cwd.join("Assets/Wundur/WundurJoints.cs");
        assert!(run(1.0, ask.clone()).unwrap().0.contains("Assets/Wundur/WundurJoints.cs"));
        assert_eq!(std::fs::read_to_string(&at).unwrap(), export::UNITY_JOINTS);
        // Moved by the person: found there, as two would not compile. Changed by them: left alone.
        let moved = cwd.join("Assets/People/WundurJoints.cs");
        std::fs::rename(&at, &moved).unwrap();
        run(1.0, ask.clone()).unwrap();
        assert!(!at.exists());
        std::fs::write(&moved, "// mine").unwrap();
        assert!(run(1.0, ask).unwrap_err().contains("replace"));
        assert_eq!(std::fs::read_to_string(&moved).unwrap(), "// mine");
        let _ = std::fs::remove_dir_all(&cwd);
    }

    #[test]
    fn the_answer_has_the_facts_the_credits_and_a_picture() {
        let cwd = std::env::temp_dir().join(format!("wundur-character-tools-{}", std::process::id()));
        std::fs::create_dir_all(&cwd).unwrap();
        let doc = try_change(&CharacterDoc::default(), json!({ "settings": { "weight": 0.0, "waist": -1 }, "wear": { "top": "janexx_old_female_sweater" } })).unwrap();
        let job = |panel| Job::Tell { path: cwd.join("ada.character.json"), doc: Box::new(doc.clone()), panel, said: String::new() };
        let (text, pic) = finish(&cwd, &json!({ "views": "front, face, legs back, hand, feet", "size": 256 }), true, job(None)).unwrap();
        assert!(text.contains("ada.character.json: 1.") && text.contains("waist (drawn at") && text.contains("janexx") && text.contains("CC BY"), "{text}");
        assert_eq!(image::image_dimensions(pic.unwrap()).unwrap(), (4 * 204, 512));
        assert!(finish(&cwd, &json!({ "views": "panel" }), true, job(None)).unwrap_err().contains("show_character"));
        let panel = Panel { orbit: None, face: false, clip: None, does: Does { looks: vec![("Angry", 0.7)], ..Default::default() }, fit: true, look: Look::default(), size: (800, 400) };
        let (text, pic) = finish(&cwd, &json!({ "views": "panel", "size": 256 }), true, job(Some(panel))).unwrap();
        assert!(pic.is_some() && text.contains("With the face at Angry 0.7"), "{text}");
        let looks = |how: &str| finish(&cwd, &json!({ "face": how, "views": "face", "size": 256 }), true, job(None));
        assert!(looks("sad 0.5, brow down 0.2").unwrap().0.contains("With the face at Sad 0.5, browDownLeft 0.2, browDownRight 0.2"));
        assert!(!looks("rest").unwrap().0.contains("With the face") && looks("Hungry").unwrap_err().contains("Determined"));
        assert!(finish(&cwd, &json!({ "animation": "walk", "views": "front", "size": 256 }), true, job(None)).unwrap().0.contains("Posed as in Walk at"));
        let speaks = |how: &str| finish(&cwd, &json!({ "mouth": how, "views": "face", "size": 256 }), true, job(None));
        assert!(speaks("aa 0.5, jawopen").unwrap().0.contains("viseme_aa 0.5, jawOpen 1"));
        assert!(speaks("aa 2").is_err() && speaks("quack").unwrap_err().contains("viseme_PP (p, b, m)"));
        assert!(finish(&cwd, &json!({ "animation": "cartwheel" }), true, job(None)).unwrap_err().contains("Crouch walk"));
        assert_eq!(finish(&cwd, &json!({ "views": "none" }), true, job(None)).unwrap().1, None);
        let _ = std::fs::remove_dir_all(&cwd);
        let all = options(&cwd, &json!({})).unwrap();
        assert!(all.contains("age 18 to 90, 25: Age") && all.contains("ponytail01") && all.contains("must credit"));
        let hair = options(&cwd, &json!({ "what": "hair" })).unwrap();
        assert!(!hair.contains("janexx_old_female_sweater"));
        // What was replaced isn't offered, and still goes on.
        assert!(hair.contains("ponytail01") && !hair.contains("afro01") && item("hair", "afro01").is_some());
        assert!(options(&cwd, &json!({ "what": "wings" })).unwrap_err().contains("sliders"));
    }

    /// A face of their own starts from nothing, from the ready one of its name or from another; what is
    /// given of it changes, the rest stays, and it is told, looked at and taken away.
    #[test]
    fn a_face_of_their_own_is_made_told_and_taken_back() {
        let d = CharacterDoc::default();
        let a = try_change(&d, json!({ "faces": { "Sly": { "like": "smirk", "browDown": 0.4 }, "angry": { "jawOpen": 0.2 }, "Half awake": { "eyeBlink": 0.5 } }, "face": "Half awake 0.5, sly" })).unwrap();
        assert!(a.faces.keys().eq(["Angry", "Half awake", "Sly"]) && a.faces["Sly"]["browDown"] == 0.4 && a.faces["Sly"]["mouthSmileLeft"] == 0.75);
        assert!(a.faces["Angry"]["jawOpen"] == 0.2 && a.faces["Angry"]["browDown"] == 1.0);
        let said = differences(&d, &a);
        assert!(said.len() == 3 && said[0].starts_with("face Angry: as it comes → browDown 1, ") && said[1] == "face Half awake: none → eyeBlink 0.5", "{said:?}");
        let b = try_change(&a, json!({ "faces": { "SLY": { "browDownLeft": 0, "like": null, "browDownRight": 0.3 }, "Angry": null } })).unwrap();
        assert_eq!((b.faces.keys().cloned().collect::<Vec<_>>(), &b.faces["SLY"]), (vec!["Half awake".to_string(), "SLY".into()], &moods::Made::from([("browDownRight".into(), 0.3)])));
        assert!(try_change(&b, json!({ "faces": null })).unwrap() == d && try_change(&b, json!({ "reset": true })).unwrap() == d);
        for (args, says) in [
            (json!({ "faces": { "Sly": { "tail": 1 } } }), "browInnerUp"),
            (json!({ "faces": { "Sly": { "jawOpen": 3 } } }), "0 to 1.5"),
            (json!({ "faces": { "Sly": 1 } }), "object"),
            (json!({ "faces": { "jawOpen": {} } }), "can't be called"),
            (json!({ "faces": { "Sly": { "like": "Hungry" } } }), "Determined"),
            (json!({ "faces": { "Sly": { "talking": true } } }), "say of which"),
            // A picture that can't be drawn leaves nothing changed.
            (json!({ "settings": { "age": 40 }, "face": "Sly" }), "whole face"),
            (json!({ "settings": { "age": 40 }, "mouth": "quack" }), "viseme_PP"),
        ] {
            let e = try_change(&d, args).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
        // One to talk with: its mouth is the sounds', and what is given besides is as it is given.
        let c = try_change(&d, json!({ "faces": { "Laugh talking": { "like": "Laugh", "talking": true, "browDown": 0 } } })).unwrap();
        let made = &c.faces["Laugh talking"];
        assert!(*made == moods::to_talk_with(&Faces::default().written("Laugh")).into_iter().filter(|p| p.0 != "browDown").collect() && made["eyeSquint"] == 0.42 && ["laugh", "jawOpen", "browDown"].iter().all(|p| !made.contains_key(*p)), "{made:?}");
        let all = Faces::read(&c.faces).0;
        assert!(wordless(&all, &["Laugh", "Smile", "Shocked"]) == ["Laugh", "Shocked"] && wordless(&all, &["Laugh", "Laugh talking"]).is_empty());
        let cwd = std::env::temp_dir().join(format!("wundur-character-faces-{}", std::process::id()));
        std::fs::create_dir_all(&cwd).unwrap();
        let tell = |doc: &CharacterDoc| Job::Tell { path: cwd.join("ada.character.json"), doc: Box::new(doc.clone()), panel: None, said: String::new() };
        let (text, pic) = finish(&cwd, &json!({ "face": "sly 0.8", "views": "face", "size": 256 }), true, tell(&a)).unwrap();
        assert!(text.contains("Faces of their own, beside the ready ones: Angry (") && text.contains("With the face at Sly 0.8") && pic.is_some(), "{text}");
        // In a file: those asked for, and what a blink then has left to do.
        let write = |args: Value| export(&cwd, &args, tell(&a));
        let (text, _) = write(json!({ "faces": "sly, Half awake", "triangles": 9000, "views": "none" })).unwrap();
        assert!(text.contains("2 whole faces: Sly, Half awake") && text.contains("Blink at most 0.5 with Half awake") && text.contains("mixamorig:LeftEye") && !text.contains("ARKit"), "{text}");
        let model = wundur_render::gltf::load(&cwd.join("ada.glb")).unwrap();
        let names: Vec<&str> = model.meshes.iter().flat_map(|m| &m.prims).flat_map(|p| &p.shapes).map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"Sly") && names.contains(&"Half awake") && !names.contains(&"Angry"));
        assert!(write(json!({ "faces": "jawOpen" })).unwrap_err().contains("Determined") && write(json!({ "faces": 3 })).is_err());
        let _ = std::fs::remove_dir_all(&cwd);
        let all = options(&cwd, &json!({ "what": "faces" })).unwrap();
        assert!(all.contains("with one of these on: Grin, Laugh, Surprised,") && all.contains("Smirk: ") && all.contains("jawOpen (the jaw down)") && all.contains("browDown* (") && !all.contains("jawOpen*"));
    }

    #[test]
    fn a_face_is_shaped_by_hand_and_told() {
        let d = CharacterDoc::default();
        let c = try_change(&d, json!({ "creases": { "forehead_2": { "depth": 0.5, "up": -3 }, "own_1": { "depth": 0.6 } } })).unwrap();
        assert_eq!((c.settings.creases().of(1, "up"), try_change(&c, json!({ "creases": { "forehead_2": null, "own_1": null } })).unwrap() == d, try_change(&c, json!({ "creases": null })).unwrap() == d), (-3.0, true, true));
        for (given, says) in [(json!({ "creases": { "chin_1": {} } }), "There is no wrinkle"), (json!({ "creases": { "crow_1": { "color": 1 } } }), "has no \"color\""), (json!({ "creases": { "crow_1": { "depth": 2 } } }), "goes from -1 to 1")] {
            assert!(try_change(&d, given).unwrap_err().contains(says));
        }
        let a = try_change(&d, json!({ "shape": { "chin": [0, 1.8, 0] } })).unwrap();
        assert_eq!(differences(&d, &a), ["shape chin [0, 1.8, 0]"]);
        assert_eq!(try_change(&a, json!({ "shape": { "chin": null } })).unwrap(), d);
        for (given, says) in [(json!({ "shape": { "beard": [0, 0, 0] } }), "There is no handle \"beard\""), (json!({ "shape": { "chin": [0, 1] } }), "needs [out, up, forward]"), (json!({ "shape": { "chin": [0, 99, 0] } }), "needs [out, up, forward]")] {
            let e = try_change(&d, given).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
    }

    /// From marks alone, with no face looked for: the character they were taken from.
    #[test]
    fn a_match_is_a_change_to_the_character() {
        let dir = std::env::temp_dir().join(format!("wundur-match-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("face.png"), b"").unwrap();
        let (path, d) = (dir.join("a.character.json"), CharacterDoc::default());
        let like = d.settings.with("jaw_taper", 0.5).with("chin_length", -0.5);
        let marks = likeness::own_marks(&like, &d.wear, [[300.0, 200.0], [100.0, 200.0]]);
        let ask = |args: Value| matched(&dir, &path, &d, &args);
        let (change, said) = ask(json!({ "character": "a", "picture": "face.png", "marks": marks, "find": false })).unwrap();
        assert!(!said.contains("(off)"), "{said}");
        let to = try_change(&d, change).unwrap();
        assert_eq!(to.picture.as_ref().map(|p| p.file.as_str()), Some("face.png"));
        assert!(to.settings.of("chin_length") < -0.2);
        for (args, says) in [
            (json!({}), "Which picture?"),
            (json!({ "picture": "none.png" }), "no such picture"),
            (json!({ "picture": "face.png", "find": false, "marks": { "beard": [1, 2] } }), "There is no mark \"beard\""),
            (json!({ "picture": "face.png", "find": false, "marks": { "chin": 3 } }), "needs [x, y]"),
        ] {
            let e = ask(args).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn animations_with_a_comma_in_their_name_are_one() {
        let list = ["Idle", "Idle, relaxed", "Walk", "Sitting", "Sitting, talking", "Talking"].map(|n| (n.to_string(), 1.0));
        let names = |v: Value| chosen_clips(&list, Some(&v)).map(|c| c.into_iter().map(|i| list[i].0.as_str()).collect::<Vec<_>>());
        assert_eq!(names(json!("Idle, Walk, sitting, talking")).unwrap(), ["Idle", "Walk", "Sitting, talking"]);
        assert_eq!(names(json!("\"Sitting, talking\", 'Idle, relaxed',Walk,")).unwrap(), ["Sitting, talking", "Idle, relaxed", "Walk"]);
        assert_eq!(names(json!("Talking, Sitting")).unwrap(), ["Talking", "Sitting"]);
        assert_eq!(names(json!(["Sitting, talking"])).unwrap(), ["Sitting, talking"]);
        assert_eq!((names(json!("none")).unwrap().len(), names(json!("all")).unwrap().len(), names(json!("")).unwrap().len()), (0, 6, 0));
        assert!(names(json!("Idle, fly")).unwrap_err().contains("\"fly\""));
    }

    #[test]
    fn an_agent_starts_from_a_type_and_a_style() {
        let dir = std::env::temp_dir().join(format!("wundur-character-types-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Troll.type.json"), r#"{"format":"wundur-type","version":1,"settings":{"horn_long":0.4}}"#).unwrap();
        let path = dir.join("a.character.json");
        let make = |from: &CharacterDoc, args: Value| changed(from, &args, &dir, &path);
        let ada = CharacterDoc::default();
        let orc = make(&ada, json!({ "type": { "name": "orc", "much": 0.5 }, "style": "comic", "settings": { "jaw_width": 0.1 } })).unwrap();
        assert_eq!((orc.settings.of("brow_ridge"), orc.settings.of("ink"), orc.settings.of("jaw_width")), (0.5, 1.0, 0.1));
        assert!(differences(&ada, &orc)[0].starts_with("type none → Orc 0.5"));
        assert_eq!(make(&orc, json!({ "type": { "much": 1 } })).unwrap().settings.of("brow_ridge"), 1.0);
        let back = make(&orc, json!({ "type": null, "style": "realistic" })).unwrap();
        assert_eq!((back.settings, back.wear.get("brows")), (ada.settings, ada.wear.get("brows")));
        assert_eq!(make(&ada, json!({ "type": "troll" })).unwrap().settings.of("horn_long"), 0.4);
        assert_eq!(make(&orc, json!({ "another": 4 })).unwrap(), orc.another(4));
        assert!(make(&ada, json!({ "type": "hat" })).unwrap_err().contains("Troll"));
        assert!(make(&ada, json!({ "style": "hat" })).unwrap_err().contains("Noir"));
        assert!(make(&ada, json!({ "type": { "much": 1 } })).is_err() && make(&orc, json!({ "type": { "much": 3 } })).is_err());
        assert!(options(&dir, &json!({ "what": "types" })).unwrap().contains("tusk_long"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
