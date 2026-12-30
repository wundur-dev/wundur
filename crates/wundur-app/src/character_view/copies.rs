//! Copies of a character to try things on: a clone beside it, named -1, -2 and so on, and one
//! saved under another name.

use super::*;

const ENDS: &str = ".character.json";

/// A character file's name without what every one of them ends in.
pub(super) fn stem(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let at = name.len().saturating_sub(ENDS.len());
    if name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(ENDS) { name[..at].to_string() } else { name }
}

/// What a clone of `path` is called: the next number there is no file for. A clone's own clone
/// goes on counting ("ada-1" is followed by "ada-2").
fn next_name(path: &Path, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = stem(path);
    let numbered = stem.rsplit_once('-').filter(|(b, n)| !b.is_empty() && !n.is_empty() && !n.starts_with('0') && n.bytes().all(|c| c.is_ascii_digit()));
    let (base, from) = match numbered.and_then(|(b, n)| Some((b, n.parse::<u32>().ok()?.checked_add(1)?))) {
        Some(x) => x,
        None => (stem.as_str(), 1),
    };
    (from..).map(|n| path.with_file_name(format!("{base}-{n}{ENDS}"))).find(|p| !taken(p)).expect("a number no file has")
}

/// What a copy of another kind is called: "ada-google", or "ada-google-1" where that is there already.
pub(super) fn beside(path: &Path, kind: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let to = path.with_file_name(format!("{}-{kind}{ENDS}", stem(path)));
    if taken(&to) { next_name(&to, taken) } else { to }
}

/// The file meant by what was chosen: a character file, whatever ending was typed.
fn as_character(path: PathBuf) -> PathBuf {
    if is_character(&path) {
        return path;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let name = name.strip_suffix(".json").unwrap_or(&name).trim_end_matches(".character");
    path.with_file_name(format!("{name}{ENDS}"))
}

/// A name being typed for a clone.
pub(super) struct Naming {
    input: Entity<InputState>,
    problem: Option<String>,
    _sub: Subscription,
}

impl CharacterView {
    /// Write what is seen, saved or not, to a file of its own beside this one. This one stays as
    /// it is.
    pub(super) fn clone_it(&mut self, cx: &mut Context<Self>) -> Option<PathBuf> {
        if self.failed.is_some() {
            return None;
        }
        let to = next_name(&self.path, |p| p.exists());
        let done = self.doc.write(&to);
        self.note = Some(match &done {
            Ok(()) => format!("Cloned as {}.", stem(&to)),
            Err(e) => format!("Couldn't clone: {e}"),
        });
        cx.notify();
        done.ok()?;
        cx.emit(CharacterEvent::Cloned(to.clone()));
        Some(to)
    }

    /// Ask what this one is to be called, the name it has ready to be typed over.
    pub fn ask_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = stem(&self.path);
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        input.update(cx, |i, cx| {
            i.focus(window, cx);
            i.select_all(window, cx);
        });
        let sub = cx.subscribe_in(&input, window, |v, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => v.name_it(window, cx),
            InputEvent::Change => {
                if let Some(n) = v.naming.as_mut() {
                    n.problem = None;
                }
                cx.notify();
            }
            _ => {}
        });
        self.naming = Some(Naming { input, problem: None, _sub: sub });
        cx.notify();
    }

    /// Give the file the name typed.
    fn name_it(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(n) = &self.naming else { return };
        let name = n.input.read(cx).value().trim().to_string();
        match self.rename(&name, cx) {
            Ok(()) => self.keep_name(window, cx),
            Err(e) => {
                if let Some(n) = self.naming.as_mut() {
                    n.problem = Some(e);
                }
                cx.notify();
            }
        }
    }

    fn keep_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn rename(&mut self, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let name = stem(Path::new(name.trim())).trim().to_string();
        if name.is_empty() {
            return Err("Type a name.".into());
        }
        let to = wundur_core::files::rename(&wundur_core::host::LocalHost, &self.path, &format!("{name}{ENDS}"))?;
        self.is_at(to, cx);
        Ok(())
    }

    /// Its file is there now.
    pub fn is_at(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path != self.path {
            self.path = path;
            // The tab is opened again from where it is now.
            cx.emit(PanelEvent::LayoutChanged);
            cx.emit(CharacterEvent::Moved);
            cx.notify();
        }
    }

    /// Ask where, and go on with it there: the file it was in stays as it was last saved.
    pub(super) fn pick_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = format!("{}{ENDS}", stem(&self.path));
        let picked = cx.prompt_for_new_path(&self.dir(), Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(to))) = picked.await else { return };
            let _ = this.update(cx, |v, cx| v.save_as(to, cx));
        })
        .detach();
    }

    pub(super) fn save_as(&mut self, chosen: PathBuf, cx: &mut Context<Self>) {
        if self.failed.is_some() {
            return;
        }
        let to = as_character(chosen.clone());
        if to == self.path {
            return self.save(cx);
        }
        let shown = stem(&to);
        // Only the name as it was typed was asked about.
        let taken = to != chosen && to.exists();
        let open = crate::character_tools::is_open(&to, cx.entity_id(), cx);
        let problem = if open {
            Some(format!("{shown} is open in another tab: close it first, or choose another name."))
        } else if taken {
            Some(format!("{shown} exists already: choose another name."))
        } else {
            None
        };
        if let Some(p) = problem {
            self.note = Some(p);
            return cx.notify();
        }
        let from = self.dir();
        let dir = to.parent().map(Path::to_path_buf).unwrap_or_default();
        let doc = self.doc.moved(&from, &dir);
        match doc.write(&to) {
            Ok(()) => {
                // What can be undone names its files from there too.
                for d in self.undo.iter_mut().chain(&mut self.redo).chain(&mut self.agent_made).chain(&mut self.agent_saw).chain(&mut self.before) {
                    *d = d.moved(&from, &dir);
                }
                (self.saved, self.doc) = (doc.clone(), doc);
                self.naming = None;
                self.is_at(to, cx);
                self.note = Some(format!("Saved as {shown}."));
            }
            Err(e) => self.note = Some(format!("Couldn't save: {e}")),
        }
        cx.notify();
    }

    /// Under the toolbar while a clone is named.
    pub(super) fn naming_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        let n = self.naming.as_ref()?;
        let (border, muted, red) = (cx.theme().border, cx.theme().muted_foreground, cx.theme().red);
        Some(
            div()
                .flex_none()
                .px_2()
                .py_1()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .border_b_1()
                .border_color(border)
                .text_xs()
                .capture_key_down(cx.listener(|v, ev: &KeyDownEvent, window, cx| {
                    if ev.keystroke.key == "escape" {
                        cx.stop_propagation();
                        v.keep_name(window, cx);
                    }
                }))
                .child(div().text_color(muted).child("Name this one"))
                .child(div().w(px(220.)).child(Input::new(&n.input).xsmall()))
                .child(Button::new("cv-name").primary().xsmall().label("Rename").on_click(cx.listener(|v, _, window, cx| v.name_it(window, cx))))
                .child(Button::new("cv-name-keep").ghost().xsmall().label("Keep this name").on_click(cx.listener(|v, _, window, cx| v.keep_name(window, cx))))
                .children(n.problem.clone().map(|p| div().text_color(red).child(p))),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{ENDS, as_character, next_name, stem};

    #[test]
    fn clones_are_counted_on() {
        let next = |name: &str, taken: &[&str]| {
            let to = next_name(&Path::new("/p").join(name), |p| taken.iter().any(|t| p == Path::new("/p").join(format!("{t}{ENDS}"))));
            stem(&to)
        };
        assert_eq!(next("ada.character.json", &["ada"]), "ada-1");
        assert_eq!(next("ada.character.json", &["ada", "ada-1", "ada-2"]), "ada-3");
        assert_eq!(next("ada-1.character.json", &["ada", "ada-1"]), "ada-2");
        assert_eq!(next("sophia-ink.Character.json", &[]), "sophia-ink-1");
        assert_eq!(next("-5.character.json", &[]), "-5-1");
    }

    #[test]
    fn a_copy_of_another_kind_says_so() {
        let at = |n: &str| Path::new("/p").join(format!("{n}{ENDS}"));
        let to = |taken: &[&str]| stem(&super::beside(&at("ada"), "google", |p| taken.iter().any(|t| p == at(t))));
        assert_eq!((to(&[]).as_str(), to(&["ada-google"]).as_str()), ("ada-google", "ada-google-1"));
    }

    #[test]
    fn a_name_is_a_character_files_whatever_is_typed() {
        for typed in ["ada", "ada.json", "ada.character", "ada.character.json"] {
            assert_eq!(as_character(Path::new("/p").join(typed)), Path::new("/p/ada.character.json"));
        }
        assert_eq!(as_character("/p/v1.2".into()), Path::new("/p/v1.2.character.json"));
    }
}
