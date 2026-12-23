//! The group in the Style tab for a look the whole cast has: saved beside the characters, put on
//! this one or on all of them.

use super::*;
use crate::character_cast::{self, Given, cast, looks, name, types};
use wundur_human::world_look::{ENDS, WorldLook, is_look};

pub const WORLD: &str = "World look";

/// What there is beside this character, as it was last looked for.
#[derive(Default)]
pub struct Beside {
    looks: Vec<(PathBuf, WorldLook)>,
    cast: Vec<PathBuf>,
    pub types: Vec<(PathBuf, wundur_human::kinds::Recipe)>,
}

impl Beside {
    pub fn looks(&self) -> &[(PathBuf, WorldLook)] {
        &self.looks
    }
}

impl CharacterView {
    /// Look again for looks and characters beside this one.
    pub fn find_looks(&mut self, cx: &mut Context<Self>) {
        let dir = self.dir();
        self.world = Beside { looks: looks(&dir), cast: cast(&dir), types: types(&dir) };
        cx.notify();
    }

    #[cfg(test)]
    pub fn world_looks(&self) -> Vec<String> {
        self.world.looks.iter().map(|l| name(&l.0)).collect()
    }

    /// Be drawn as a look has it: a step to undo. Saved, unless there was more that isn't: whether
    /// it is.
    pub fn wear_look(&mut self, doc: CharacterDoc, window: &mut Window, cx: &mut Context<Self>) -> Result<bool, String> {
        let more = self.dirty();
        self.change(doc, window, cx);
        if !more {
            self.save(cx);
            if self.dirty() {
                return Err(self.note.clone().unwrap_or_default());
            }
        }
        self.note = Some("Drawn as the world look has it".into());
        cx.notify();
        Ok(!more)
    }

    fn pick_look_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_new_path(&self.dir(), Some(&format!("world{ENDS}")));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(to))) = picked.await else { return };
            let _ = this.update(cx, |v, cx| v.save_look(to, cx));
        })
        .detach();
    }

    /// Write how this one is drawn to a look's file.
    pub(super) fn save_look(&mut self, chosen: PathBuf, cx: &mut Context<Self>) {
        let to = if is_look(&chosen) {
            chosen.clone()
        } else {
            let n = chosen.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let n = n.strip_suffix(".json").unwrap_or(&n).trim_end_matches(".look");
            chosen.with_file_name(format!("{n}{ENDS}"))
        };
        // Only the name as it was typed was asked about.
        self.note = Some(if to != chosen && to.exists() {
            format!("{} exists already: choose another name.", name(&to))
        } else {
            match WorldLook::of(&self.doc.settings).write(&to) {
                Ok(()) => format!("Saved the look {}.", name(&to)),
                Err(e) => format!("Couldn't save the look: {e}"),
            }
        });
        self.find_looks(cx);
    }

    /// Change others, this one among them, once this one isn't being changed itself.
    fn with_cast(&mut self, act: impl FnOnce(&mut App) -> Option<Given> + 'static, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        self.let_go(cx);
        cx.defer(move |cx| {
            let done = act(cx);
            let _ = me.update(cx, |v, cx| {
                v.note = done.map(|d| d.said());
                v.find_looks(cx);
            });
        });
    }

    pub(super) fn give_look(&mut self, i: usize, everyone: bool, window: &mut Window, cx: &mut Context<Self>) {
        // As the files are now.
        self.find_looks(cx);
        let Some((_, look)) = self.world.looks.get(i).cloned() else { return };
        if !everyone {
            self.note = None;
            return self.change(self.doc.drawn(&look), window, cx);
        }
        let all = self.world.cast.clone();
        self.with_cast(move |cx| Some(character_cast::give(&look, &all, cx)), cx);
    }

    pub(super) fn look_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let all = &self.world.looks;
        if !self.group(WORLD, all.len(), &[], rows, cx) {
            return;
        }
        let muted = cx.theme().muted_foreground;
        let small = |text: String| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(text).into_any_element();
        rows.push(small("One style for everyone: painting, ink, outline and stylized shapes, and nothing of who they are.".into()));
        let others = self.world.cast.len();
        let who: SharedString = self.world.cast.iter().map(|p| name(p)).collect::<Vec<_>>().join(", ").into();
        for (i, (path, look)) in all.iter().enumerate() {
            let on = self.doc.drawn(look) == self.doc;
            let here = Button::new(("cv-look-here", i)).ghost().xsmall().label("Use here").selected(on).on_click(cx.listener(move |v, _, window, cx| v.give_look(i, false, window, cx)));
            let give = Button::new(("cv-look-all", i)).ghost().xsmall().label(format!("Give to all {others}")).tooltip(who.clone()).disabled(others == 0).on_click(cx.listener(move |v, _, window, cx| v.give_look(i, true, window, cx)));
            rows.push(div().flex_none().px(px(6.)).min_h(px(26.)).flex().flex_wrap().items_center().gap_1().child(div().flex_1().min_w(px(60.)).truncate().child(name(path))).child(here).child(give).into_any_element());
        }
        let save = Button::new("cv-look-save").ghost().xsmall().label("Save this one's as a look…").on_click(cx.listener(|v, _, window, cx| v.pick_look_file(window, cx)));
        let n = character_cast::given(cx);
        let back = (n > 0).then(|| {
            Button::new("cv-look-back").ghost().xsmall().label(format!("Give {n} their own back")).tooltip("How each was drawn before a look was last given").on_click(cx.listener(|v, _, _, cx| v.with_cast(character_cast::take_back, cx)))
        });
        rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().child(save).children(back).into_any_element());
    }

    /// `look save <path>`, `look use|give <number>`, `look back`.
    pub(super) fn look_command(&mut self, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let (what, rest) = arg.split_once(' ').unwrap_or((arg, ""));
        match (what, rest.trim().parse::<usize>()) {
            ("save", _) if !rest.is_empty() => self.save_look(rest.into(), cx),
            ("use" | "give", Ok(n)) if n > 0 => self.give_look(n - 1, what == "give", window, cx),
            ("back", _) => self.with_cast(character_cast::take_back, cx),
            _ => return Err(format!("nothing like look {arg}")),
        }
        Ok(())
    }
}
