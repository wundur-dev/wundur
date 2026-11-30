//! The agent's voxel tools: `voxel_new`, `voxel_edit`, `voxel_script`, `voxel_palette`,
//! `voxel_view` and `voxel_export`, over models saved as `<name>.vox.json` in the project (see `wundur-voxel`).
//! Each call loads the file, changes it and saves it; the file before each change is kept in
//! `.wundur/voxels/history/` so `voxel_edit` can undo.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};
use wundur_voxel::edit::{apply, summary};
use wundur_voxel::model::{Kind, Material, color_hex, parse_color, valid_name};
use wundur_voxel::{Mode, Model, Seams};

/// One model file changes at a time.
static LOCK: Mutex<()> = Mutex::new(());
/// Wundur's working folder for voxel models in a project (ignored by git, like looks).
pub const WORK: &str = ".wundur/voxels";
const HISTORY_KEEP: usize = 40;

/// What a voxel tool answers.
#[derive(Debug, Default)]
pub struct VoxelReply {
    pub text: String,
    pub image: Option<PathBuf>,
    pub failed: bool,
}

fn fail(text: impl Into<String>) -> VoxelReply {
    VoxelReply { text: text.into(), failed: true, ..Default::default() }
}

fn resolve(cwd: &Path, given: &str) -> PathBuf {
    match (given.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ if Path::new(given).is_absolute() => PathBuf::from(given),
        _ => cwd.join(given),
    }
}

fn shown(cwd: &Path, p: &Path) -> String {
    p.strip_prefix(cwd).unwrap_or(p).display().to_string()
}

fn stem(p: &Path) -> String {
    let name = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    name.trim_end_matches(".json").trim_end_matches(".vox").to_string()
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "model".into() } else { out }
}

/// Run one voxel tool for a session in `cwd`.
pub fn run(cwd: &Path, tool: &str, args: &Value) -> VoxelReply {
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    match tool {
        "voxel_new" => new(cwd, args),
        "voxel_edit" => edit(cwd, args),
        "voxel_palette" => palette(cwd, args),
        "voxel_view" => view(cwd, args),
        "voxel_export" => export(cwd, args),
        "voxel_script" => script(cwd, args),
        _ => fail(format!("no voxel tool {tool}")),
    }
}

fn model_path(cwd: &Path, args: &Value) -> Result<PathBuf, String> {
    let given = args.get("model").and_then(Value::as_str).map(str::trim).unwrap_or_default();
    if given.is_empty() {
        return Err("needs model: the path of a .vox.json (voxel_new makes one)".into());
    }
    let p = resolve(cwd, given);
    if !given.ends_with(".vox.json") {
        return Err(format!("{given} isn't a voxel model (a .vox.json file)"));
    }
    if !p.is_file() {
        return Err(format!("{given}: no such file (voxel_new makes one)"));
    }
    Ok(p)
}

fn new(cwd: &Path, args: &Value) -> VoxelReply {
    let name = args.get("name").and_then(Value::as_str).map(str::trim).unwrap_or_default();
    if name.is_empty() {
        return fail("voxel_new needs a name");
    }
    let path = match args.get("path").and_then(Value::as_str).map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) if p.ends_with(".vox.json") => resolve(cwd, p),
        Some(p) if p.ends_with('/') || resolve(cwd, p).is_dir() => resolve(cwd, p).join(format!("{}.vox.json", slug(name))),
        Some(p) => return fail(format!("path {p} must end in .vox.json (or be a folder)")),
        None => cwd.join(format!("{}.vox.json", slug(name))),
    };
    if path.exists() && !args.get("replace").and_then(Value::as_bool).unwrap_or(false) {
        return fail(format!("{} already exists: edit it with voxel_edit, or pass replace: true to start over", shown(cwd, &path)));
    }
    let voxel_size = args.get("voxel_size").and_then(Value::as_f64).unwrap_or(0.0625) as f32;
    let size = match args.get("size").and_then(Value::as_array) {
        Some(a) if a.len() == 3 => {
            let v: Vec<u32> = a.iter().filter_map(Value::as_u64).map(|n| n.min(100_000) as u32).collect();
            if v.len() != 3 {
                return fail("size is [x, y, z] in voxels");
            }
            [v[0], v[1], v[2]]
        }
        Some(_) => return fail("size is [x, y, z] in voxels"),
        None => [32, 32, 32],
    };
    let mut m = match Model::new(name, voxel_size, size) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    if let Some(entries) = args.get("palette")
        && let Err(e) = set_palette(&mut m, entries)
    {
        return fail(e);
    }
    if let Err(e) = m.save(&path) {
        return fail(e);
    }
    VoxelReply { text: format!("Made {}.\n{}", shown(cwd, &path), summary(&m)), ..Default::default() }
}

fn history_dir(cwd: &Path, path: &Path) -> PathBuf {
    // Keyed by the file's place in the project, so two models with one name don't mix.
    let key = slug(&shown(cwd, path).replace(['/', '\\'], "-"));
    cwd.join(WORK).join("history").join(key)
}

fn remember(cwd: &Path, path: &Path) {
    let dir = history_dir(cwd, path);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut taken: Vec<PathBuf> = std::fs::read_dir(&dir).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    taken.sort();
    let next = taken.last().and_then(|p| p.file_stem()?.to_str()?.split('.').next()?.parse::<u64>().ok()).map_or(1, |n| n + 1);
    let _ = std::fs::copy(path, dir.join(format!("{next:06}.vox.json")));
    if taken.len() + 1 > HISTORY_KEEP {
        for old in &taken[..taken.len() + 1 - HISTORY_KEEP] {
            let _ = std::fs::remove_file(old);
        }
    }
}

fn undo(cwd: &Path, path: &Path) -> VoxelReply {
    let dir = history_dir(cwd, path);
    let mut taken: Vec<PathBuf> = std::fs::read_dir(&dir).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    taken.sort();
    let Some(last) = taken.pop() else {
        return fail("nothing to undo for this model");
    };
    let m = match Model::load(&last) {
        Ok(m) => m,
        Err(e) => return fail(format!("the saved step is unreadable: {e}")),
    };
    if let Err(e) = m.save(path) {
        return fail(e);
    }
    let _ = std::fs::remove_file(&last);
    VoxelReply { text: format!("Undid the last change ({} more steps can be undone).\n{}", taken.len(), summary(&m)), ..Default::default() }
}

fn edit(cwd: &Path, args: &Value) -> VoxelReply {
    let path = match model_path(cwd, args) {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    if args.get("undo").and_then(Value::as_bool).unwrap_or(false) {
        return undo(cwd, &path);
    }
    let mut m = match Model::load(&path) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let mut lines = Vec::new();
    if let Some(r) = args.get("resize") {
        let size = r.get("size").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|n| n.min(100_000) as u32).collect::<Vec<_>>());
        let shift = r.get("shift").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).map(|n| n.clamp(-4096, 4096) as i32).collect::<Vec<_>>()).unwrap_or(vec![0, 0, 0]);
        match (size, shift.len()) {
            (Some(s), 3) if s.len() == 3 => match m.resize([s[0], s[1], s[2]], [shift[0], shift[1], shift[2]]) {
                Ok(lost) => lines.push(format!("resize: now {}×{}×{}{}", s[0], s[1], s[2], if lost > 0 { format!(", {lost} voxels fell outside and were dropped") } else { String::new() })),
                Err(e) => return fail(format!("resize: {e}")),
            },
            _ => return fail("resize is { size: [x, y, z], shift?: [x, y, z] }"),
        }
    }
    let ops: Vec<Value> = match args.get("ops") {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
            Ok(Value::Array(a)) => a,
            _ => return fail("ops must be a list of op objects"),
        },
        Some(o @ Value::Object(_)) => vec![o.clone()],
        None if !lines.is_empty() => Vec::new(),
        _ => return fail("voxel_edit needs ops: a list of edits (or undo: true)"),
    };
    match apply(&mut m, &ops) {
        Ok(done) => lines.extend(done.lines),
        // Nothing is saved when an op fails, so the model stays as it was.
        Err(e) => return fail(format!("{e}. Nothing was changed.")),
    }
    remember(cwd, &path);
    if let Err(e) = m.save(&path) {
        return fail(e);
    }
    VoxelReply { text: format!("{}\n{}", lines.join("\n"), summary(&m)), ..Default::default() }
}

pub(crate) fn set_palette(m: &mut Model, entries: &Value) -> Result<Vec<String>, String> {
    let list = entries.as_array().ok_or("palette is a list of { name, color, kind?, strength?, roughness? }")?;
    let mut said = Vec::new();
    for e in list {
        let name = e.get("name").and_then(Value::as_str).unwrap_or_default().trim().to_string();
        if !valid_name(&name) {
            return Err(format!("colour name \"{name}\": use 1 to 48 of a-z 0-9 _ -"));
        }
        let existing = m.palette.iter().position(|c| c.name == name);
        let color = match e.get("color").and_then(Value::as_str) {
            Some(c) => parse_color(c).ok_or(format!("{name}: \"{c}\" isn't a colour like #8a5a2b"))?,
            None => match existing {
                Some(i) => m.palette[i].color,
                None => return Err(format!("{name} needs a color")),
            },
        };
        let kind = match e.get("kind").and_then(Value::as_str) {
            Some("glass") => Kind::Glass,
            Some("emissive") => Kind::Emissive { strength: e.get("strength").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 10.0) as f32 },
            Some("solid") => Kind::Solid,
            Some(k) => return Err(format!("{name}: kind is solid, emissive or glass, not {k}")),
            None => existing.map(|i| m.palette[i].kind).unwrap_or(if color[3] < 255 { Kind::Glass } else { Kind::Solid }),
        };
        let roughness = e.get("roughness").and_then(Value::as_f64).map(|r| r.clamp(0.0, 1.0) as f32).or(existing.map(|i| m.palette[i].roughness)).unwrap_or(0.8);
        let mat = Material { name: name.clone(), color, kind, roughness };
        match existing {
            Some(i) => {
                m.palette[i] = mat;
                said.push(format!("changed {name}"));
            }
            None => {
                let i = m.add_colour(mat)?;
                said.push(format!("added {name} as {i}"));
            }
        }
    }
    Ok(said)
}

fn palette(cwd: &Path, args: &Value) -> VoxelReply {
    let path = match model_path(cwd, args) {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    let mut m = match Model::load(&path) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let mut said = Vec::new();
    if let Some(img) = args.get("from_image").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        let count = args.get("count").and_then(Value::as_u64).unwrap_or(12) as usize;
        let colours = match wundur_voxel::palette::from_image(&resolve(cwd, img), count) {
            Ok(c) => c,
            Err(e) => return fail(e),
        };
        let prefix = args.get("prefix").and_then(Value::as_str).map(slug).unwrap_or_else(|| "c".into());
        let mut added = Vec::new();
        for (i, c) in colours.iter().enumerate() {
            let rgba = [c[0], c[1], c[2], 255];
            if m.palette.iter().any(|p| p.color == rgba) {
                continue;
            }
            let mut name = format!("{prefix}{}", i + 1);
            while m.palette.iter().any(|p| p.name == name) {
                name.push('x');
            }
            match m.add_colour(Material { name: name.clone(), color: rgba, kind: Kind::Solid, roughness: 0.8 }) {
                Ok(_) => added.push(format!("{name} {}", color_hex(rgba))),
                Err(e) => return fail(e),
            }
        }
        said.push(format!("from {img}: {} (most common first; rename them with set)", if added.is_empty() { "no new colours".into() } else { added.join(", ") }));
    }
    if let Some(entries) = args.get("set") {
        match set_palette(&mut m, entries) {
            Ok(s) => said.extend(s),
            Err(e) => return fail(format!("{e}. Nothing was changed.")),
        }
    }
    if said.is_empty() {
        return VoxelReply { text: summary(&m), ..Default::default() };
    }
    remember(cwd, &path);
    if let Err(e) = m.save(&path) {
        return fail(e);
    }
    VoxelReply { text: format!("{}\n{}", said.join("; "), summary(&m)), ..Default::default() }
}

fn script(cwd: &Path, args: &Value) -> VoxelReply {
    let given = args.get("model").and_then(Value::as_str).map(str::trim).unwrap_or_default();
    if !given.ends_with(".vox.json") {
        return fail("voxel_script needs model: a .vox.json path (made if it doesn't exist yet, with size)");
    }
    let path = resolve(cwd, given);
    let existing = if path.is_file() {
        match Model::load(&path) {
            Ok(m) => Some(m),
            Err(e) => return fail(e),
        }
    } else {
        None
    };
    let rebuild = args.get("rebuild").and_then(Value::as_bool).unwrap_or(false);
    let stored = existing.as_ref().and_then(|m| m.source.clone());

    // The script: given inline (and saved to script_file when one is named), read from
    // script_file, or, rebuilding, the file the model was built from.
    let inline = args.get("script").and_then(Value::as_str).filter(|s| !s.trim().is_empty());
    let file = args
        .get("script_file")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| if rebuild || inline.is_none() { stored.as_ref().and_then(|s| s["script"].as_str().map(str::to_string)) } else { None });
    let source = match (inline, &file) {
        (Some(src), Some(f)) => {
            let fp = resolve(cwd, f);
            if let Some(d) = fp.parent()
                && let Err(e) = std::fs::create_dir_all(d)
            {
                return fail(e.to_string());
            }
            if let Err(e) = std::fs::write(&fp, src) {
                return fail(format!("couldn't save the script to {f}: {e}"));
            }
            src.to_string()
        }
        (Some(src), None) => src.to_string(),
        (None, Some(f)) => match std::fs::read_to_string(resolve(cwd, f)) {
            Ok(s) => s,
            Err(e) => return fail(format!("couldn't read the script {f}: {e}")),
        },
        (None, None) => return fail("voxel_script needs a script (or script_file, or rebuild: true on a model built from a script file)"),
    };

    // Params: what the model was built with (same script file), then what this call gives.
    let mut params = serde_json::Map::new();
    if let (Some(src), Some(f)) = (&stored, &file)
        && src["script"].as_str() == Some(f.as_str())
        && let Some(p) = src["params"].as_object()
    {
        params.extend(p.clone());
    }
    match args.get("params") {
        Some(Value::Object(p)) => params.extend(p.clone()),
        Some(Value::Null) | None => {}
        Some(_) => return fail("params is an object of names and values, e.g. { \"W\": 80, \"levels\": 3 }"),
    }

    // The model to run on: empty (a generator: the same script and params always give the
    // same model) or as it stands (a pass over it, like a colour pass).
    let fresh = args.get("fresh").and_then(Value::as_bool).unwrap_or(file.is_some() || existing.is_none());
    let size = match args.get("size").and_then(Value::as_array) {
        Some(a) => {
            let v: Vec<u32> = a.iter().filter_map(Value::as_u64).map(|n| n.min(100_000) as u32).collect();
            if v.len() != 3 {
                return fail("size is [x, y, z] in voxels");
            }
            Some([v[0], v[1], v[2]])
        }
        None => None,
    };
    let start = match (&existing, fresh) {
        (Some(m), false) => {
            if size.is_some_and(|s| s != m.size) {
                return fail("size only applies to a fresh model; use voxel_edit resize to change this one's box");
            }
            m.clone()
        }
        (old, _) => {
            let Some(size) = size.or(old.as_ref().map(|m| m.size)) else {
                return fail("a new model needs size: [x, y, z] in voxels");
            };
            let voxel_size = args.get("voxel_size").and_then(Value::as_f64).map(|v| v as f32).or(old.as_ref().map(|m| m.voxel_size)).unwrap_or(0.0625);
            let name = args.get("name").and_then(Value::as_str).map(str::to_string).or(old.as_ref().map(|m| m.name.clone())).unwrap_or_else(|| stem(&path));
            let mut m = match Model::new(&name, voxel_size, size) {
                Ok(m) => m,
                Err(e) => return fail(e),
            };
            // Colours stay (by name and number), so a rebuild keeps what refers to them.
            if let Some(old) = old {
                m.palette = old.palette.clone();
            }
            m
        }
    };
    let t = std::time::Instant::now();
    let (mut m, ran) = match crate::voxel_script::run(start, &source, &params) {
        Ok(r) => r,
        Err(e) => return fail(format!("The script failed, {e}. Nothing was changed.")),
    };
    let took = t.elapsed();
    m.source = match &file {
        Some(f) => Some(json!({ "script": f, "params": params })),
        None if fresh => None,
        None => m.source,
    };
    if path.is_file() {
        remember(cwd, &path);
    }
    if let Err(e) = m.save(&path) {
        return fail(e);
    }
    let mut text = format!(
        "Ran the script{} in {} ms: {} shape calls, {} voxels changed{}.",
        file.as_ref().map(|f| format!(" {f}")).unwrap_or_default(),
        took.as_millis(),
        ran.calls,
        ran.changed,
        if fresh { ", from an empty model" } else { "" }
    );
    if !params.is_empty() {
        text.push_str(&format!(" Params: {}.", Value::Object(params)));
    }
    for line in &ran.log {
        text.push_str(&format!("\nlog: {line}"));
    }
    text.push('\n');
    text.push_str(&summary(&m));
    VoxelReply { text, ..Default::default() }
}

fn mode_of(args: &Value) -> Result<Mode, String> {
    match args.get("mode").and_then(Value::as_str).unwrap_or("sheets") {
        "sheets" => Ok(Mode::Sheets),
        "palette" => Ok(Mode::Palette),
        m => Err(format!("mode is sheets or palette, not {m}")),
    }
}

fn view(cwd: &Path, args: &Value) -> VoxelReply {
    let path = match model_path(cwd, args) {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    let m = match Model::load(&path) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let out = match wundur_voxel::glb::export(&m, Mode::Sheets, 1, Seams::Closed) {
        Ok(o) => o,
        Err(e) => return fail(e),
    };
    let glb = cwd.join(WORK).join("views").join(format!("{}.glb", stem(&path)));
    if let Some(d) = glb.parent()
        && let Err(e) = std::fs::create_dir_all(d)
    {
        return fail(e.to_string());
    }
    if let Err(e) = std::fs::write(&glb, &out.bytes) {
        return fail(e.to_string());
    }
    let mut look_args = json!({ "models": glb.to_string_lossy(), "name": format!("voxel-{}", stem(&path)), "labels": m.name });
    for k in ["views", "focus", "zoom", "size"] {
        if let Some(v) = args.get(k) {
            look_args[k] = v.clone();
        }
    }
    let look = crate::model_look::look(cwd, &look_args);
    VoxelReply { text: format!("{}\n{}", summary(&m), look.text), image: look.image, failed: look.failed }
}

fn export(cwd: &Path, args: &Value) -> VoxelReply {
    let path = match model_path(cwd, args) {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    let m = match Model::load(&path) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let mode = match mode_of(args) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let texel = args.get("texel").and_then(Value::as_u64).unwrap_or(1).clamp(1, 8) as u32;
    let seams = match args.get("seams").and_then(Value::as_str).unwrap_or("closed") {
        "closed" => Seams::Closed,
        "open" => Seams::Open,
        other => return fail(format!("seams is closed or open, not {other}")),
    };
    let out_path = match args.get("out").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        Some(o) if o.to_lowercase().ends_with(".glb") => resolve(cwd, o),
        Some(o) => return fail(format!("out {o} must end in .glb")),
        None => path.with_file_name(format!("{}.glb", stem(&path))),
    };
    let out = match wundur_voxel::glb::export(&m, mode, texel, seams) {
        Ok(o) => o,
        Err(e) => return fail(e),
    };
    if let Some(d) = out_path.parent()
        && let Err(e) = std::fs::create_dir_all(d)
    {
        return fail(e.to_string());
    }
    if let Err(e) = std::fs::write(&out_path, &out.bytes) {
        return fail(e.to_string());
    }
    let voxels: usize = m.counts().iter().sum();
    let mut text = format!(
        "Wrote {} ({} KB): {} triangles from {} quads covering {voxels} voxels, texture {}×{}, {} part{}, {} point{}. Front faces +Z, 1 unit = 1 m, standing on y = 0.",
        shown(cwd, &out_path),
        out.bytes.len().div_ceil(1024),
        out.triangles,
        out.quads,
        out.atlas.0,
        out.atlas.1,
        m.parts.len(),
        if m.parts.len() == 1 { "" } else { "s" },
        m.points.len(),
        if m.points.len() == 1 { "" } else { "s" },
    );
    if out.seam_triangles > 0 {
        text.push_str(&format!(
            "\n{} of the triangles close seams where a big quad meets smaller ones (without them, hairline cracks can show); seams: \"open\" leaves them out.",
            out.seam_triangles
        ));
    } else if seams == Seams::Open {
        text.push_str("\nSeams open: 2 triangles a quad; where a big quad meets smaller ones a hairline crack can show, worst close up and at grazing angles.");
    }
    for n in &out.notes {
        text.push_str(&format!("\nNote: {n}"));
    }
    text.push_str("\nCheck it with look_at_model.");
    VoxelReply { text, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("wundur-voxel-tools-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn make_edit_undo_and_export() {
        let cwd = temp();
        let r = run(&cwd, "voxel_new", &json!({ "name": "Small Crate", "size": [16, 16, 16], "palette": [{ "name": "wood", "color": "#8a5a2b" }] }));
        assert!(!r.failed, "{}", r.text);
        assert!(cwd.join("small-crate.vox.json").is_file());
        let model = "small-crate.vox.json";
        let r = run(&cwd, "voxel_edit", &json!({ "model": model, "ops": [{ "op": "add", "shape": "box", "from": [0, 0, 0], "to": [15, 15, 15], "color": "wood" }] }));
        assert!(!r.failed, "{}", r.text);
        assert!(r.text.contains("4096 voxels"), "{}", r.text);
        // A failing op changes nothing.
        let r = run(&cwd, "voxel_edit", &json!({ "model": model, "ops": [{ "op": "subtract", "shape": "box", "from": [0, 0, 0], "to": [3, 3, 3] }, { "op": "add", "shape": "nope" }] }));
        assert!(r.failed && r.text.contains("Nothing was changed"), "{}", r.text);
        assert_eq!(Model::load(&cwd.join(model)).unwrap().counts()[0], 4096);
        run(&cwd, "voxel_edit", &json!({ "model": model, "ops": [{ "op": "subtract", "shape": "box", "from": [0, 0, 0], "to": [3, 3, 3] }] }));
        assert_eq!(Model::load(&cwd.join(model)).unwrap().counts()[0], 4096 - 64);
        let r = run(&cwd, "voxel_edit", &json!({ "model": model, "undo": true }));
        assert!(!r.failed, "{}", r.text);
        assert_eq!(Model::load(&cwd.join(model)).unwrap().counts()[0], 4096);
        let r = run(&cwd, "voxel_export", &json!({ "model": model }));
        assert!(!r.failed, "{}", r.text);
        assert!(r.text.contains("12 triangles"), "{}", r.text);
        assert!(cwd.join("small-crate.glb").is_file());
        let _ = std::fs::remove_dir_all(&cwd);
    }

    #[test]
    fn scripts_build_variants_from_params_and_rebuild() {
        let cwd = temp();
        let script = "colour('stone', '#888888');\nfor (let k = 0; k < levels; k++) box('stone', [k, k*2, k], [W-1-k, k*2+1, D-1-k]);";
        let r = run(&cwd, "voxel_script", &json!({ "model": "hq.vox.json", "size": [16, 16, 16], "script": script, "script_file": "voxel/hq.js", "params": { "levels": 3 } }));
        assert!(!r.failed, "{}", r.text);
        assert!(cwd.join("voxel/hq.js").is_file(), "the script is kept in its file");
        let three = Model::load(&cwd.join("hq.vox.json")).unwrap();
        assert_eq!(three.source.as_ref().unwrap()["params"]["levels"], 3);
        // The same script with other params: a variant, from empty.
        let r = run(&cwd, "voxel_script", &json!({ "model": "hq.vox.json", "rebuild": true, "params": { "levels": 1 } }));
        assert!(!r.failed, "{}", r.text);
        let one = Model::load(&cwd.join("hq.vox.json")).unwrap();
        assert!(one.counts()[0] < three.counts()[0]);
        // A failing script changes nothing and says the line.
        let r = run(&cwd, "voxel_script", &json!({ "model": "hq.vox.json", "script": "box('stone', [0,0,0], [1,1,1]);\nnope();" }));
        assert!(r.failed && r.text.contains("line 2"), "{}", r.text);
        assert_eq!(Model::load(&cwd.join("hq.vox.json")).unwrap(), one);
        // An inline pass on the model as it stands keeps what's there.
        let r = run(&cwd, "voxel_script", &json!({ "model": "hq.vox.json", "script": "colour('dark', '#333333'); paint('box', { from: [0,0,0], to: [W-1,0,D-1], color: 'dark' });" }));
        assert!(!r.failed, "{}", r.text);
        assert_eq!(Model::load(&cwd.join("hq.vox.json")).unwrap().counts(), one.counts());
        let _ = std::fs::remove_dir_all(&cwd);
    }

    #[test]
    fn refuses_to_overwrite_and_reports_bad_paths() {
        let cwd = temp();
        assert!(!run(&cwd, "voxel_new", &json!({ "name": "a" })).failed);
        assert!(run(&cwd, "voxel_new", &json!({ "name": "a" })).failed);
        assert!(run(&cwd, "voxel_edit", &json!({ "model": "missing.vox.json", "ops": [] })).failed);
        assert!(run(&cwd, "voxel_edit", &json!({ "model": "a.glb", "ops": [] })).failed);
        let _ = std::fs::remove_dir_all(&cwd);
    }
}
