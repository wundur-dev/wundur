//! Single wrinkles: the group in the Skin tab where any one line of the face is changed by itself.
//! One is chosen there or by clicking it on the face.

use super::*;
use wundur_human::creases::{self, Creases, GROUPS, LINES, WHATS};

/// The group of these controls in the Skin tab.
pub const WRINKLES: &str = "One wrinkle at a time";

/// Where the middle of the one chosen is, and what it was seen by.
pub struct Mark {
    pub at: Vec3,
    pub camera: Camera,
}

pub struct State {
    pub picked: Option<usize>,
    sliders: Vec<Entity<SliderState>>,
    /// Where the pointer went down, while it may be a click.
    pub pressed: Option<Point<Pixels>>,
    pub mark: Option<Box<Mark>>,
}

fn said(what: &str, v: f32) -> String {
    match what {
        "up" | "out" => format!("{v:+.1}"),
        "turn" => format!("{v:+.0}°"),
        _ => format!("{:+.0}", v * 100.0),
    }
}

impl State {
    pub fn new(subs: &mut Vec<Subscription>, window: &mut Window, cx: &mut Context<CharacterView>) -> State {
        let sliders = WHATS
            .iter()
            .map(|w| {
                let step = match w.id {
                    "turn" => 1.0,
                    "up" | "out" => 0.5,
                    _ => 0.01,
                };
                // A whole face across is further than anyone moves one with a slider.
                let far = if matches!(w.id, "up" | "out") { 40.0 } else { w.far };
                let state = cx.new(|_| SliderState::new().min(-far).max(far).step(step).default_value(0.));
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &SliderEvent, _, cx| {
                    let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
                    v.recrease(w.id, x.end(), cx);
                    if matches!(ev, SliderEvent::Release(_)) {
                        v.let_go(cx);
                    }
                }));
                state
            })
            .collect();
        State { picked: None, sliders, pressed: None, mark: None }
    }
}

impl CharacterView {
    /// Whether a click on the face chooses a wrinkle.
    pub(super) fn wrinkling(&self) -> bool {
        self.at_tab(Tab::Skin) && !self.folded.contains(&WRINKLES)
    }

    fn recrease(&mut self, what: &str, to: f32, cx: &mut Context<Self>) {
        let now = self.doc.clone();
        let Some(line) = self.wrinkles.picked else { return };
        self.doc.settings.creases_mut().set(&creases::id(line), what, to);
        if self.doc == now {
            return;
        }
        self.before.get_or_insert(now);
        self.note = None;
        self.request(cx);
        cx.notify();
    }

    /// Change single wrinkles all at once: a step to undo.
    fn set_creases(&mut self, change: impl FnOnce(&mut creases::Edits), window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        change(doc.settings.creases_mut());
        self.change(doc, window, cx);
    }

    /// The controls show the one chosen.
    pub(super) fn show_creases(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line) = self.wrinkles.picked else { return };
        for (w, state) in WHATS.iter().zip(&self.wrinkles.sliders) {
            let v = self.doc.settings.creases().of(line, w.id);
            state.update(cx, |s, cx| s.set_value(v, window, cx));
        }
    }

    pub(super) fn pick_crease(&mut self, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        self.wrinkles.picked = line;
        self.wrinkles.mark = None;
        self.show_creases(window, cx);
        self.request(cx);
        cx.notify();
    }

    /// The pointer came up where it went down: which wrinkle is there?
    pub(super) fn click_crease(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(from) = self.wrinkles.pressed.take() else { return };
        let off = at - from;
        if !self.wrinkling() || off.x.abs() > px(3.) || off.y.abs() > px(3.) {
            return;
        }
        let ((w, h), at) = (self.view_size(), at - self.stage_at);
        let _ = self.ask.send(Ask::Crease(at.x / px(w), at.y / px(h)));
        cx.notify();
    }

    /// The dot on the one chosen.
    pub(super) fn crease_dot(&self, cx: &Context<Self>) -> Option<Div> {
        let m = self.wrinkles.mark.as_ref().filter(|_| self.wrinkling() && !self.playing)?;
        let (w, h) = self.view_size();
        let at = on_view(&m.camera, m.at, (w, h)).filter(|p| (px(0.)..px(w)).contains(&p.x) && (px(0.)..px(h)).contains(&p.y))?;
        Some(div().absolute().left(at.x - px(4.)).top(at.y - px(4.)).size(px(8.)).rounded_full().border_1().border_color(white()).bg(cx.theme().blue.opacity(0.8)))
    }

    pub(super) fn crease_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let (edits, there) = (self.doc.settings.creases(), Creases::of(&self.doc.settings));
        let much = |l: usize| there.as_ref().map_or(0.0, |c| c.much(l));
        // Those that are there, and those that were taken away, to have them back.
        let shown = |l: &usize| much(*l) > 0.02 || edits.is_changed(*l) || self.wrinkles.picked == Some(*l);
        let count = (0..LINES).filter(|l| shown(l)).count();
        if !self.group(WRINKLES, count, &[], rows, cx) {
            return;
        }
        let muted = cx.theme().muted_foreground;
        let small = |text: &'static str| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(text).into_any_element();
        rows.push(small(if count == 0 { "There are none yet: they come with age, or with the groups below." } else { "Click a wrinkle on the face, or choose it here." }));
        for g in &GROUPS {
            let of: Vec<usize> = (g.from..g.from + g.len).filter(shown).collect();
            if of.is_empty() {
                continue;
            }
            let picks: Vec<_> = of.into_iter().map(|l| {
                let changed = if edits.is_changed(l) { "•" } else { "" };
                Button::new(("cv-crease", l)).ghost().xsmall().label(format!("{}{changed}", l - g.from + 1)).tooltip(creases::name(l)).selected(self.wrinkles.picked == Some(l)).on_click(cx.listener(move |v, _, window, cx| v.pick_crease(Some(l), window, cx)))
            }).collect();
            rows.push(div().flex_none().px(px(6.)).min_h(px(24.)).flex().flex_wrap().items_center().gap_0p5().child(div().flex_none().w(px(112.)).truncate().child(g.name)).children(picks).into_any_element());
        }
        let add = edits.spare().map(|l| {
            Button::new("cv-crease-add").ghost().xsmall().label("Add a line").tooltip("One of your own, to put anywhere on the face").on_click(cx.listener(move |v, _, window, cx| {
                v.wrinkles.picked = Some(l);
                v.set_creases(|e| { e.set(&creases::id(l), "depth", 0.6); }, window, cx);
            }))
        });
        let back = (!edits.is_none()).then(|| Button::new("cv-crease-none").ghost().xsmall().label("Put all back").on_click(cx.listener(|v, _, window, cx| v.set_creases(|e| *e = Default::default(), window, cx))));
        rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().children(add).children(back).into_any_element());
        let Some(l) = self.wrinkles.picked else { return };
        let gone = Button::new("cv-crease-off").ghost().xsmall().label("Remove").on_click(cx.listener(move |v, _, window, cx| {
            let own = l >= LINES - 6;
            if own {
                v.wrinkles.picked = None;
            }
            v.set_creases(|e| if own { e.clear(l) } else { e.set(&creases::id(l), "depth", -1.0); }, window, cx);
        }));
        let reset = edits.is_changed(l).then(|| Button::new("cv-crease-reset").ghost().xsmall().label("Reset").on_click(cx.listener(move |v, _, window, cx| v.set_creases(|e| e.clear(l), window, cx))));
        rows.push(div().flex_none().flex().items_end().gap_1().child(div().flex_1().child(self.heading_of(creases::name(l), cx))).children(reset).child(gone).into_any_element());
        for (w, state) in WHATS.iter().zip(&self.wrinkles.sliders).filter(|w| w.0.id != "side" || creases::paired(l)) {
            let (v, was) = (edits.of(l, w.id), self.saved.settings.creases().of(l, w.id));
            rows.push(self.slider_row(w.label, state, said(w.id, v), (v - was).abs() > 1e-4, cx).into_any_element());
        }
    }

    /// `wrinkle <name, such as forehead_2>|none|add|reset`, `wrinkle <depth, width, …> <value>`,
    /// `wrinkle at <x> <y>` (shares of the view).
    pub(super) fn wrinkle_command(&mut self, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let (what, rest) = arg.split_once(' ').unwrap_or((arg, ""));
        match what {
            "none" => self.pick_crease(None, window, cx),
            "add" => {
                let l = self.doc.settings.creases().spare().ok_or("all of one's own are there")?;
                self.wrinkles.picked = Some(l);
                self.set_creases(|e| { e.set(&creases::id(l), "depth", 0.6); }, window, cx);
            }
            "reset" => {
                let l = self.wrinkles.picked.ok_or("none is chosen")?;
                self.set_creases(|e| e.clear(l), window, cx);
            }
            "at" => {
                let mut n = rest.split_whitespace().filter_map(|x| x.parse::<f32>().ok());
                let (Some(x), Some(y)) = (n.next(), n.next()) else { return Err("wrinkle at <x> <y>".into()) };
                let _ = self.ask.send(Ask::Crease(x, y));
            }
            w if WHATS.iter().any(|x| x.id == w) => {
                let to = rest.trim().parse::<f32>().map_err(|e| e.to_string())?;
                let l = self.wrinkles.picked.ok_or("none is chosen")?;
                self.set_creases(|e| { e.set(&creases::id(l), w, to); }, window, cx);
            }
            name => {
                let l = creases::find(name).ok_or(format!("no wrinkle {name}"))?;
                self.folded.retain(|g| *g != WRINKLES);
                self.pick_crease(Some(l), window, cx);
            }
        }
        Ok(())
    }
}
