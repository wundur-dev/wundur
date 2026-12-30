//! What Wundur remembers between runs: recent folders and the layout (column widths, the
//! sidebar folded or not). One small JSON file in the user's config folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Recent folders kept at most.
pub const MAX_RECENT: usize = 12;

/// Where Wundur keeps its files: `WUNDUR_CONFIG_DIR` when set (tests), else
/// [`DIR_NAME`] in the user's config folder. The folder of an earlier name of the app
/// (`keleuo`, copied so Keleuo keeps its own; `keleion` and `workbench` before it, moved) comes
/// The folder Wundur Studio keeps its files in, in the user's config folder.
pub const DIR_NAME: &str = "wundur-studio";

/// there the first time; if it cannot, it is used where it is.
pub fn config_dir() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| match crate::env_var_os("CONFIG_DIR") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => dirs::config_dir().map(|d| {
            let earlier = migrate(&d.join("workbench"), &d.join("keleion"));
            let earlier = migrate(&earlier, &d.join("keleuo"));
            // Copied, not moved: Keleuo, when it is still installed, keeps its own.
            // Its own name: a folder called "Wundur" may be another app's (macOS folder names
            // ignore case, so "wundur" would be the same one).
            copy_over(&earlier, &d.join(DIR_NAME))
        }),
    })
    .clone()
}

/// `new`, after copying `old` there when only `old` exists; `old` when that copy fails.
pub fn copy_over(old: &Path, new: &Path) -> PathBuf {
    if !new.exists() && old.is_dir() {
        let partial = new.with_extension("partial");
        let _ = std::fs::remove_dir_all(&partial);
        if copy_dir(old, &partial).and_then(|_| std::fs::rename(&partial, new)).is_err() {
            let _ = std::fs::remove_dir_all(&partial);
            return old.to_path_buf();
        }
    }
    new.to_path_buf()
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        let kind = e.file_type()?;
        if kind.is_dir() {
            copy_dir(&src, &dst)?;
        } else if cfg!(unix) && kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(&src)?, &dst)?;
        } else {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// `new`, after moving `old` there when only `old` exists; `old` when that move fails.
pub fn migrate(old: &Path, new: &Path) -> PathBuf {
    if !new.exists() && old.is_dir() && std::fs::rename(old, new).is_err() {
        return old.to_path_buf();
    }
    new.to_path_buf()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub sidebar_width: f32,
    /// The width of the window's left column (the projects and the tool panels under them).
    pub list_width: f32,
    pub claude_width: f32,
    /// The tool panels (files, changes, the agent's subagents, skills) under the list of
    /// sessions are hidden; Cmd+B shows them again. Shown by default.
    pub sidebar_folded: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            sidebar_width: 240.0,
            list_width: 280.0,
            claude_width: 640.0,
            sidebar_folded: false,
        }
    }
}

/// When to tell the person through the Dock (a bounce, a count on its icon) that a session
/// needs them. Both on by default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notify {
    /// It waits for a permission answer, or asks something in its terminal.
    pub waiting: bool,
    /// Its turn finished: it waits for the next message.
    pub finished: bool,
}

impl Default for Notify {
    fn default() -> Self {
        Self { waiting: true, finished: true }
    }
}

/// Behaviour that can be turned off in Settings. Everything here is on by default, which is
/// why it is apart from [`Settings`] (whose missing fields read as off).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Open again the sessions that were open when Wundur quit.
    pub reopen_sessions: bool,
    /// A session's agent (its Claude Code process) ends after this many minutes unused; its
    /// next message starts it again. 0: never.
    pub idle_minutes: u32,
    /// Light Markdown highlighting in the message box.
    pub markdown_marks: bool,
    /// Misspelled words in the message box are underlined as they are typed.
    pub spell_check: bool,
    /// The side lists' text looks pressed into the surface: mid dark grey, with a light copy a
    /// pixel lower.
    pub inset_text: bool,
    /// A long paste goes in the message box as a pill, its text kept aside.
    pub paste_pills: bool,
    /// A turn that changed files ends with a card listing them.
    pub turn_card: bool,
    /// While the agent thinks (no tool running, no text coming), the working line says a
    /// playful word ("Pondering", "Spelunking") instead of "Thinking".
    pub playful_thinking: bool,
    /// Files changed by commands (not the edit tools) are found with git.
    pub command_changes: bool,
    /// A terminal shows what it showed before Wundur last quit.
    pub keep_terminal_history: bool,
    /// A shell in a terminal marks its commands (see [`crate::shell_integration`]): long
    /// output folds, a command's output copies, the parts of a command line can be clicked.
    pub shell_integration: bool,
    /// Command output a program printed plain gets light colouring (see
    /// [`crate::output_colors`]).
    pub color_output: bool,
    /// A shell's terminal has a toolbar: its folder, branch and shell, what runs, a way
    /// between commands, and Blocks on or off.
    pub terminal_toolbar: bool,
    /// Each command has a row of actions below its output (copy, send to chat, more).
    pub command_actions: bool,
    /// A shell's terminal has a footer: Follow output, how many commands ran, and how to
    /// interrupt the one running.
    pub terminal_footer: bool,
    /// The terminals' font size, in points.
    pub terminal_font_size: f32,
    /// Agents write only inside their session's folder (and their own state, caches and
    /// temporary folders); they read anywhere. See [`crate::sandbox`].
    pub sandbox_writes: bool,
}

/// The terminals' font size when none is set, and the range allowed.
pub const TERMINAL_FONT_SIZE: f32 = 11.0;
pub const TERMINAL_FONT_SIZES: std::ops::RangeInclusive<f32> = 9.0..=24.0;

impl Default for Prefs {
    fn default() -> Self {
        Self {
            reopen_sessions: true,
            markdown_marks: true,
            spell_check: true,
            idle_minutes: 15,
            inset_text: true,
            paste_pills: true,
            turn_card: true,
            playful_thinking: true,
            command_changes: true,
            keep_terminal_history: true,
            shell_integration: true,
            color_output: true,
            terminal_toolbar: true,
            command_actions: true,
            terminal_footer: true,
            terminal_font_size: TERMINAL_FONT_SIZE,
            sandbox_writes: true,
        }
    }
}

impl Prefs {
    /// The terminal font size, kept in range (a hand-edited file may hold anything).
    pub fn terminal_font_size(&self) -> f32 {
        if self.terminal_font_size.is_finite() {
            self.terminal_font_size.clamp(*TERMINAL_FONT_SIZES.start(), *TERMINAL_FONT_SIZES.end())
        } else {
            TERMINAL_FONT_SIZE
        }
    }
}

/// A session open in the window, opened again on the next start (closing it removes it;
/// quitting does not).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSession {
    /// The session's place in the list (its tab name is kept by it).
    pub number: usize,
    pub folder: PathBuf,
    /// The agent (backend id).
    pub backend: String,
    /// Its conversation, once it has one.
    pub id: Option<String>,
    /// Its agent may write anywhere (else only in its folder; see [`crate::sandbox`]).
    pub writes_anywhere: bool,
    /// Folders outside its own that its agent may write in too.
    pub writable: Vec<PathBuf>,
}


/// A project: a name for a folder. Sessions whose folder is it or inside it show under it in
/// the session list; a new session from it starts there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub name: String,
    pub root: PathBuf,
    /// Its sessions hidden in the list.
    pub folded: bool,
    /// Folders outside it its sessions' agents may write to too (a build cache, a shared
    /// assets folder), on top of each session's own.
    pub writable: Vec<PathBuf>,
}

impl Project {
    /// Whether a session in `folder` belongs to it.
    pub fn holds(&self, folder: &std::path::Path) -> bool {
        !self.root.as_os_str().is_empty() && folder.starts_with(&self.root)
    }
}

/// The project a session in `folder` belongs to: the one with the deepest folder holding it.
pub fn project_of<'a>(projects: &'a [Project], folder: &std::path::Path) -> Option<&'a Project> {
    projects.iter().filter(|p| p.holds(folder)).max_by_key(|p| p.root.components().count())
}

/// How the model viewer draws a model: its shading and light (by `wundur_render` id: `Shading`
/// and `Rig`), whether the light stays put as the camera turns, the backdrop and the floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewerLook {
    pub shading: String,
    pub light: String,
    pub fixed_light: bool,
    pub dark: bool,
    pub floor: bool,
}

impl Default for ViewerLook {
    fn default() -> Self {
        ViewerLook { shading: "material".into(), light: "studio".into(), fixed_light: false, dark: false, floor: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Most recent first.
    pub recent: Vec<PathBuf>,
    /// Projects: named folders whose sessions are grouped under them in the session list
    /// (see [`Project`]), in the order shown.
    pub projects: Vec<Project>,
    pub layout: Layout,
    /// The permission mode new sessions start in (the agent's own mode name: `"default"` asks
    /// before acting, `"auto"`, `"acceptEdits"`, `"plan"`); empty is `"auto"`.
    pub default_permission_mode: String,
    /// The permission mode each session was last set to, by session id.
    pub session_modes: std::collections::BTreeMap<String, String>,
    /// The session list folded to a rail.
    pub sessions_folded: bool,
    /// The sessions open when the window last changed, in list order.
    pub open_sessions: Vec<SavedSession>,
    /// Which of them was shown (its number).
    pub shown_session: Option<usize>,
    /// When to show what a session costs: `"auto"` (the default: only when the agent is
    /// billed per use, else how full its context is), `"always"` or `"never"`.
    pub cost_display: String,
    /// Light or dark: `"system"` (the default: follow macOS), `"light"` or `"dark"`.
    pub appearance: String,
    /// The app's font (panels, inputs, menus): a family Wundur carries, or empty for the
    /// system's.
    pub ui_font: String,
    /// The chat's font (its messages and message box): as `ui_font`; empty: the app's.
    pub chat_font: String,
    /// The terminals' font, and code's in the chat: a monospace Wundur carries, or empty for
    /// the system's.
    pub terminal_font: String,
    /// How tabs are drawn: `"modern"` (the default, also when empty), `"block"`, `"sheet"` or
    /// `"underline"`.
    pub tab_style: String,
    /// Model names typed in beyond a backend's own list, most recent first.
    pub recent_models: Vec<String>,
    /// Where the New Project wizard puts new projects unless told otherwise (none:
    /// `~/Wundur Projects`, see [`crate::engines::projects_folder`]).
    pub projects_folder: Option<PathBuf>,
    /// The message box keeps its proportional font even with a code block in it (by default
    /// it turns monospace while a message holds a ``` fence).
    pub always_proportional: bool,
    /// When to tell the person a session needs them.
    pub notify: Notify,
    /// What can be turned off in Settings.
    pub prefs: Prefs,
    /// Conversations that were working when Wundur quit, to be told to carry on when it starts
    /// again (the person asked for it on quitting).
    pub continue_on_start: Vec<String>,
    /// Turn summaries by a language model server (off until set up).
    pub summaries: crate::summary::Config,
    /// The model viewer's look as last chosen: new model tabs open with it.
    pub model_viewer: ViewerLook,
    /// The character builder's, when one was chosen.
    pub character_viewer: Option<ViewerLook>,
    /// The same of the builder on Google's model.
    pub google_viewer: Option<ViewerLook>,
    /// The character builder opens with every slider, not the few of its simple view.
    pub character_advanced: bool,
    /// The Wundur account ([`crate::account`]): the API's address, this machine's key id.
    pub account: crate::account::Config,
    /// Parent mode ([`crate::parent`]): off until a parent sets it up.
    pub parent: crate::parent::Config,
    /// Tool servers (MCP) every agent gets ([`crate::mcp`]); and each folder's own.
    pub mcp_servers: Vec<crate::mcp::Server>,
    pub folder_mcp: std::collections::BTreeMap<PathBuf, crate::mcp::FolderServers>,
    /// Tools made from command-line programs ([`crate::cli_tools`]); and each folder's own.
    pub cli_tools: Vec<crate::cli_tools::Tool>,
    /// Tool packs' settings ([`crate::packs`]), by pack id; and the packs turned off.
    pub pack_settings: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    pub packs_off: Vec<String>,
    pub folder_tools: std::collections::BTreeMap<PathBuf, crate::cli_tools::FolderTools>,
    /// Settings this build does not know (written by a newer one), kept as they are so
    /// saving does not drop them.
    #[serde(flatten)]
    pub unknown: serde_json::Map<String, serde_json::Value>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Settings {
    /// Put a typed model name first among the recent ones (at most six are kept).
    pub fn remember_model(&mut self, model: &str) {
        let model = model.trim();
        if model.is_empty() {
            return;
        }
        self.recent_models.retain(|m| m != model);
        self.recent_models.insert(0, model.to_string());
        self.recent_models.truncate(6);
    }

    /// `settings.json` in [`config_dir`].
    pub fn default_path() -> Option<PathBuf> {
        config_dir().map(|d| d.join("settings.json"))
    }

    /// Load from `path`; missing or unreadable gives the defaults. `None` keeps it in memory.
    ///
    /// A file that is there but can't be read as settings is kept beside itself as
    /// `settings.json.unreadable` before the defaults take its place: the next save would
    /// otherwise write the defaults over the only copy of what the person had.
    pub fn load(path: Option<PathBuf>) -> Self {
        let text = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        let mut s: Settings = match text.as_deref().map(serde_json::from_str::<Settings>) {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                if let (Some(p), Some(text)) = (&path, &text) {
                    let mut name = p.file_name().unwrap_or_default().to_os_string();
                    name.push(".unreadable");
                    let aside = p.with_file_name(name);
                    eprintln!("wundur: {} could not be read ({e}); kept as {} and starting from the defaults", p.display(), aside.display());
                    let _ = crate::save::whole(&aside, text);
                }
                Settings::default()
            }
            None => Settings::default(),
        };
        s.path = path;
        s
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        crate::save::whole(path, serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)
    }

    /// Put `folder` first in the recent list.
    /// A folder was renamed: recent folders at or under it follow.
    pub fn folder_renamed(&mut self, old: &Path, new: &Path) {
        for p in &mut self.recent {
            if let Ok(rest) = p.strip_prefix(old) {
                *p = if rest.as_os_str().is_empty() { new.to_path_buf() } else { new.join(rest) };
            }
        }
        let mut seen = std::collections::HashSet::new();
        self.recent.retain(|p| seen.insert(p.clone()));
    }

    pub fn add_recent(&mut self, folder: &Path) {
        self.recent.retain(|p| p != folder);
        self.recent.insert(0, folder.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }

    /// The permission mode a session runs in: the one it was set to, else the default.
    pub fn mode_for(&self, session: Option<&str>) -> String {
        session
            .and_then(|id| self.session_modes.get(id))
            .cloned()
            .unwrap_or_else(|| if self.default_permission_mode.is_empty() { "auto".into() } else { self.default_permission_mode.clone() })
    }

    /// Remember a session's permission mode (kept to the last few hundred sessions).
    pub fn set_mode(&mut self, session: &str, mode: &str) {
        self.session_modes.insert(session.to_string(), mode.to_string());
        while self.session_modes.len() > 500 {
            let first = self.session_modes.keys().next().cloned().unwrap_or_default();
            self.session_modes.remove(&first);
        }
    }

    /// Recent folders that still exist.
    pub fn existing_recent(&self) -> Vec<PathBuf> {
        self.recent.iter().filter(|p| p.is_dir()).cloned().collect()
    }
}

/// A folder as a file name: every character that is not a letter or digit becomes `-`.
pub fn encode_folder(folder: &std::path::Path) -> String {
    folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_session_belongs_to_the_deepest_project_holding_its_folder() {
        let p = |name: &str, root: &str| Project { name: name.into(), root: root.into(), ..Default::default() };
        let projects = [p("Games", "/work/games"), p("Jurassic Rampage", "/work/games/jurassic"), p("Empty", "")];
        let of = |f: &str| project_of(&projects, std::path::Path::new(f)).map(|p| p.name.as_str());
        assert_eq!(of("/work/games/jurassic"), Some("Jurassic Rampage"));
        assert_eq!(of("/work/games/jurassic/art"), Some("Jurassic Rampage"));
        assert_eq!(of("/work/games/other"), Some("Games"));
        assert_eq!(of("/work/gamesx"), None, "a folder whose name starts the same isn't inside");
        assert_eq!(of("/elsewhere"), None);
    }

    #[test]
    fn settings_from_a_newer_build_survive_a_save() {
        let path = std::env::temp_dir().join(format!("wundur-settings-unknown-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"appearance":"dark","from_the_future":{"on":true}}"#).unwrap();
        let mut s = Settings::load(Some(path.clone()));
        assert_eq!(s.appearance, "dark");
        s.appearance = "light".into();
        s.save().unwrap();
        let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["appearance"], "light");
        assert_eq!(saved["from_the_future"]["on"], true);
        let _ = std::fs::remove_file(&path);
    }


    #[test]
    fn prefs_are_on_unless_turned_off() {
        // An older file has no prefs at all: everything on.
        let old: Settings = serde_json::from_str(r#"{"appearance": "dark"}"#).unwrap();
        assert_eq!(old.prefs, Prefs::default());
        assert!(old.prefs.reopen_sessions && old.prefs.paste_pills && old.prefs.command_changes);
        // One turned off keeps the others on.
        let one: Settings = serde_json::from_str(r#"{"prefs": {"turn_card": false}}"#).unwrap();
        assert!(!one.prefs.turn_card && one.prefs.markdown_marks && one.prefs.spell_check);
        // A font size out of range is brought back into it.
        let big: Settings = serde_json::from_str(r#"{"prefs": {"terminal_font_size": 90}}"#).unwrap();
        assert_eq!(big.prefs.terminal_font_size(), 24.0);
    }

    #[test]
    fn typed_models_are_remembered_most_recent_first() {
        let mut s = Settings::default();
        for m in ["a", "b", "a", " ", "c", "d", "e", "f", "g"] {
            s.remember_model(m);
        }
        assert_eq!(s.recent_models, ["g", "f", "e", "d", "c", "a"]);
    }

    #[test]
    fn recent_folders_follow_a_rename() {
        let mut s = Settings::default();
        for p in ["/w/other", "/w/keleion/sub", "/w/keleion-site", "/w/keleion"] {
            s.add_recent(Path::new(p));
        }
        s.folder_renamed(Path::new("/w/keleion"), Path::new("/w/wundur"));
        let got: Vec<_> = s.recent.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(got, ["/w/wundur", "/w/keleion-site", "/w/wundur/sub", "/w/other"]);
    }

    #[test]
    fn the_old_folder_moves_to_the_new_name() {
        let base = std::env::temp_dir().join(format!("wundur-migrate-{}", std::process::id()));
        let (old, new) = (base.join("keleion"), base.join("wundur"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("settings.json"), "{}").unwrap();
        assert_eq!(super::migrate(&old, &new), new);
        assert!(new.join("settings.json").exists() && !old.exists());
        // Once moved, nothing more happens.
        assert_eq!(super::migrate(&old, &new), new);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn keleuos_folder_is_copied_and_kept() {
        let base = std::env::temp_dir().join(format!("wundur-copy-{}", std::process::id()));
        let (old, new) = (base.join("keleuo"), base.join(super::DIR_NAME));
        std::fs::create_dir_all(old.join("layouts")).unwrap();
        std::fs::write(old.join("settings.json"), "{}").unwrap();
        std::fs::write(old.join("layouts/a.json"), "[]").unwrap();
        assert_eq!(super::copy_over(&old, &new), new);
        assert!(new.join("settings.json").exists() && new.join("layouts/a.json").exists());
        assert!(old.join("settings.json").exists(), "Keleuo keeps its own");
        // Once there, it isn't copied again over what Wundur changed.
        std::fs::write(new.join("settings.json"), "{\"changed\": 1}").unwrap();
        assert_eq!(super::copy_over(&old, &new), new);
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "{\"changed\": 1}");
        let _ = std::fs::remove_dir_all(base);
    }
    use super::*;

    #[test]
    fn a_settings_file_that_cannot_be_read_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("wundur-settings-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        // Cut off mid-write, as an in-place write could leave it.
        std::fs::write(&path, r#"{"appearance":"dark","recent":["/a","#).unwrap();
        let s = Settings::load(Some(path.clone()));
        assert_eq!(s.appearance, Settings::default().appearance, "the defaults, as before");
        assert_eq!(std::fs::read_to_string(dir.join("settings.json.unreadable")).unwrap(), r#"{"appearance":"dark","recent":["/a","#, "what was there is not lost");
        // Saving the defaults doesn't touch the copy.
        s.save().unwrap();
        assert!(dir.join("settings.json.unreadable").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_project_from_before_writable_folders_reads_with_none() {
        let p: Project = serde_json::from_str(r#"{"name":"Wundur","root":"/w","folded":false}"#).unwrap();
        assert!(p.writable.is_empty());
        let with: Project = serde_json::from_str(r#"{"name":"Wundur","root":"/w","writable":["/Volumes/SSD/caches"]}"#).unwrap();
        assert_eq!(with.writable, [PathBuf::from("/Volumes/SSD/caches")]);
    }

    #[test]
    fn notifications_are_on_unless_turned_off() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.notify, Notify { waiting: true, finished: true });
        let s: Settings = serde_json::from_str(r#"{"notify":{"finished":false}}"#).unwrap();
        assert_eq!(s.notify, Notify { waiting: true, finished: false });
    }

    #[test]
    fn recent_and_layout_round_trip() {
        let dir = std::env::temp_dir().join(format!("wb-settings-{}", std::process::id()));
        let path = dir.join("settings.json");
        let mut s = Settings::load(Some(path.clone()));
        assert_eq!(s.layout, Layout::default());
        for i in 0..15 {
            s.add_recent(Path::new(&format!("/p/{i}")));
        }
        s.add_recent(Path::new("/p/3"));
        s.layout.claude_width = 700.0;
        s.layout.sidebar_folded = true;
        s.open_sessions = vec![
            SavedSession { number: 2, folder: "/p/a".into(), backend: "claude".into(), id: Some("abc".into()), ..Default::default() },
            SavedSession { number: 5, folder: "/p/b".into(), backend: "claude".into(), id: None, ..Default::default() },
        ];
        s.shown_session = Some(5);
        s.save().unwrap();
        let back = Settings::load(Some(path.clone()));
        assert_eq!(back.open_sessions, s.open_sessions);
        assert_eq!(back.shown_session, Some(5));
        assert_eq!(back.recent.len(), MAX_RECENT);
        assert_eq!(back.recent[0], PathBuf::from("/p/3"));
        assert_eq!(back.recent[1], PathBuf::from("/p/14"));
        assert_eq!(back.recent.iter().filter(|p| p.ends_with("3")).count(), 1);
        assert_eq!(back.layout.claude_width, 700.0);
        assert!(back.layout.sidebar_folded);
        assert!(back.existing_recent().is_empty());
        // Unknown or missing fields fall back to defaults.
        std::fs::write(&path, r#"{"layout":{"claude_width":500}}"#).unwrap();
        let partial = Settings::load(Some(path));
        assert_eq!(partial.layout.claude_width, 500.0);
        assert_eq!(partial.layout.sidebar_width, 240.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
