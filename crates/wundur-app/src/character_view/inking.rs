//! Tattoos, wounds and scars: the group in the Skin tab, and the one chosen dragged over the body.

use super::*;
use wundur_human::wound::KINDS;
use wundur_human::tattoo::{self, Art, DESIGNS, LETTERS, Lettering, MOST, NUMBERS, Spot, Tattoo};

/// The group of these controls in the Skin tab.
pub const INKS: &str = "Tattoos and wounds";

/// How far off the camera is at most when one is chosen.
const NEAR: f32 = 1.3;

/// Inks to start from.
const COLORS: [[u8; 3]; 8] = [[24, 24, 28], [40, 62, 110], [30, 96, 84], [150, 32, 36], [196, 96, 40], [214, 168, 60], [110, 60, 128], [236, 234, 228]];

/// And blood to start from.
const BLOODS: [[u8; 3]; 6] = [[112, 9, 9], [58, 12, 16], [24, 20, 26], [52, 110, 40], [40, 70, 150], [190, 170, 60]];

/// What the drawing thread found of the one chosen.
pub struct Mark {
    pub at: Vec3,
    pub camera: Camera,
    /// It faces the camera, with nothing of the body before it.
    pub seen: bool,
}

pub struct State {
    pub picked: Option<usize>,
    numbers: Vec<Entity<SliderState>>,
    color: Entity<ColorPickerState>,
    letters: Entity<InputState>,
    /// It is being dragged: how far its middle on the view is from the pointer in the window.
    pub held: Option<Point<Pixels>>,
    pub mark: Option<Box<Mark>>,
    /// Why some aren't drawn.
    pub wrong: Vec<String>,
}

/// Shown in centimetres, percents or degrees.
fn said(id: &str, v: f32) -> String {
    match id {
        "size" => format!("{:.1}", v * 100.0),
        "right" | "up" => format!("{:+.1}", v * 100.0),
        "turn" => format!("{v:.0}°"),
        "bend" => format!("{:+.0}", v * 100.0),
        _ => format!("{:.0}", v * 100.0),
    }
}

impl State {
    pub fn new(subs: &mut Vec<Subscription>, window: &mut Window, cx: &mut Context<CharacterView>) -> State {
        let numbers = NUMBERS
            .iter()
            .map(|n| {
                let step = match n.id {
                    "turn" => 1.0,
                    "size" | "right" | "up" => 0.001,
                    _ => 0.01,
                };
                let state = cx.new(|_| SliderState::new().min(n.min).max(n.max).step(step).default_value(n.usual));
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &SliderEvent, _, cx| {
                    let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
                    v.reink(|t| { t.set(n.id, x.end()); }, cx);
                    if matches!(ev, SliderEvent::Release(_)) {
                        v.let_go(cx);
                    }
                }));
                state
            })
            .collect();
        let color = cx.new(|cx| ColorPickerState::new(window, cx));
        subs.push(cx.subscribe_in(&color, window, |v, _, ev: &ColorPickerEvent, _, cx| {
            if let ColorPickerEvent::Change(Some(c)) = ev {
                let c = chosen(*c);
                v.reink(|t| t.color = Some(c), cx);
            }
        }));
        subs.push(cx.observe(&color, |v, state, cx| {
            if v.painting.is_none() && v.inking.held.is_none() && !state.read(cx).is_open() && v.before.as_ref().is_some_and(|b| b.settings == v.doc.settings && b.wear == v.doc.wear && b.tattoos != v.doc.tattoos) {
                v.let_go(cx);
            }
        }));
        let letters = cx.new(|cx| InputState::new(window, cx).placeholder("What it says"));
        subs.push(cx.subscribe_in(&letters, window, |v, input, ev: &InputEvent, _, cx| match ev {
            InputEvent::Change => {
                let text: String = input.read(cx).value().chars().take(LETTERS).collect();
                v.reink(|t| if let Art::Text(was) = &mut t.art { *was = text }, cx);
            }
            InputEvent::Blur | InputEvent::PressEnter { .. } => v.let_go(cx),
            _ => {}
        }));
        State { picked: None, numbers, color, letters, held: None, mark: None, wrong: vec![] }
    }
}

impl CharacterView {
    fn picked_ink(&self) -> Option<&Tattoo> {
        self.inking.picked.and_then(|i| self.doc.tattoos.get(i))
    }

    /// Whether the one chosen can be taken hold of on the body.
    pub(super) fn inking(&self) -> bool {
        self.at_tab(Tab::Skin) && !self.folded.contains(&INKS) && self.picked_ink().is_some()
    }

    /// Change the one chosen, as part of the step going on.
    fn reink(&mut self, change: impl FnOnce(&mut Tattoo), cx: &mut Context<Self>) {
        let now = self.doc.clone();
        let Some(t) = self.inking.picked.and_then(|i| self.doc.tattoos.get_mut(i)) else { return };
        change(t);
        if self.doc == now {
            return;
        }
        self.before.get_or_insert(now);
        self.note = None;
        self.request(cx);
        cx.notify();
    }

    /// Change them all at once: a step to undo.
    fn set_inks(&mut self, change: impl FnOnce(&mut Vec<Tattoo>), window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        change(&mut doc.tattoos);
        self.note = None;
        self.change(doc, window, cx);
    }

    fn reink_one(&mut self, change: impl FnOnce(&mut Tattoo), window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.inking.picked else { return };
        self.set_inks(|all| if let Some(t) = all.get_mut(i) { change(t) }, window, cx);
    }

    /// The controls show the one chosen.
    pub(super) fn show_inks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.doc.tattoos.len();
        self.inking.picked = self.inking.picked.filter(|i| *i < n).or(n.checked_sub(1));
        let Some(t) = self.picked_ink().cloned() else { return };
        for (n, state) in NUMBERS.iter().zip(&self.inking.numbers) {
            let v = t.get(n.id).unwrap_or(n.usual);
            state.update(cx, |s, cx| s.set_value(v, window, cx));
        }
        if let Some(c) = t.color
            && self.inking.color.read(cx).value().map(chosen) != Some(c)
        {
            self.inking.color.update(cx, |s, cx| s.set_value(shown(c), window, cx));
        }
        if let Art::Text(text) = &t.art
            && self.inking.letters.read(cx).value() != text.as_str()
        {
            self.inking.letters.update(cx, |s, cx| s.set_value(text.clone(), window, cx));
        }
    }

    /// Choose one, and turn to where it can be seen.
    pub(crate) fn pick_ink(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        self.inking.picked = Some(i);
        self.show_inks(window, cx);
        self.face_ink(cx);
        cx.notify();
    }

    fn face_ink(&mut self, cx: &mut Context<Self>) {
        if let Some((yaw, pitch, down)) = self.picked_ink().and_then(|t| tattoo::on_head(&t.place)) {
            (self.part, self.from) = (Part::Body, (yaw, pitch));
            self.orbit = Some(Orbit { yaw, pitch, distance: 0.6, target: Vec3::new(0.0, self.height - down, 0.03) });
            return self.request(cx);
        }
        let Some(spot) = self.picked_ink().and_then(Tattoo::spot) else { return };
        let (yaw, pitch) = spot.seen_from();
        // Near enough to place it by, and nearer if they were.
        let near = self.orbit.map_or(NEAR, |o| o.distance.min(NEAR));
        (self.part, self.from) = (Part::Body, (yaw, pitch));
        self.orbit = Some(Orbit { yaw, pitch, distance: near, target: spot.standing(self.height) });
        self.request(cx);
    }

    pub(super) fn add_ink(&mut self, art: Art, window: &mut Window, cx: &mut Context<Self>) {
        self.put_ink(Tattoo::new(art, "left upper arm"), window, cx);
    }

    /// Put on one like this, at a place it is given here.
    fn put_ink(&mut self, mut t: Tattoo, window: &mut Window, cx: &mut Context<Self>) {
        if self.doc.tattoos.len() >= MOST {
            self.note = Some(format!("{MOST} tattoos and wounds are the most there can be"));
            return cx.notify();
        }
        // Where the last one is, so a sleeve is built up in one place.
        if let Some(last) = self.picked_ink() {
            t.place = last.place.clone();
        }
        self.folded.retain(|g| *g != INKS);
        self.inking.picked = Some(self.doc.tattoos.len());
        self.set_inks(|all| all.push(t), window, cx);
        self.face_ink(cx);
    }

    /// Ink a picture: a new tattoo, or in place of the one chosen.
    fn pick_drawing(&mut self, instead: bool, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Ink".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(p) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |v, window, cx| {
                let art = Art::Image(p.strip_prefix(v.dir()).unwrap_or(&p).to_string_lossy().into());
                if instead { v.reink_one(|t| t.art = art, window, cx) } else { v.add_ink(art, window, cx) }
            });
        })
        .detach();
    }

    /// The same on the other side of the body, mirrored.
    fn mirror_ink(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut t) = self.picked_ink().cloned() else { return };
        t.place = match t.place.split_once(' ') {
            Some(("left", rest)) => format!("right {rest}"),
            Some(("right", rest)) => format!("left {rest}"),
            _ => t.place,
        };
        (t.right, t.turn) = (-t.right, -t.turn);
        // Letters would read backwards.
        t.flip ^= !matches!(t.art, Art::Text(_));
        self.inking.picked = Some(self.doc.tattoos.len());
        self.set_inks(|all| all.push(t), window, cx);
        self.face_ink(cx);
    }

    // ------------------------------------------------------------------ on the body

    /// The one held goes to the skin under the pointer.
    pub(super) fn drag_ink(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(off) = self.inking.held else { return };
        let ((w, h), at) = (self.view_size(), to + off);
        let _ = self.ask.send(Ask::Under(at.x / px(w), at.y / px(h)));
        cx.notify();
    }

    pub(super) fn let_go_ink(&mut self, cx: &mut Context<Self>) {
        if self.inking.held.take().is_some() {
            self.let_go(cx);
        }
    }

    pub(super) fn ink_under(&mut self, spot: Option<Spot>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spot) = spot else { return };
        // The pointer may have been let go of before the answer came: then it is a step of its own.
        self.reink(|t| t.move_to(spot), cx);
        for (n, state) in NUMBERS.iter().zip(&self.inking.numbers).filter(|n| matches!(n.0.id, "right" | "up")) {
            let v = self.picked_ink().and_then(|t| t.get(n.id)).unwrap_or(0.0);
            state.update(cx, |s, cx| s.set_value(v, window, cx));
        }
        if self.inking.held.is_none() {
            self.let_go(cx);
        }
    }

    /// The dot to take hold of it by.
    pub(super) fn ink_dot(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let m = self.inking.mark.as_ref().filter(|m| self.inking() && !self.playing && (m.seen || self.inking.held.is_some()))?;
        let (w, h) = self.view_size();
        let at = on_view(&m.camera, m.at, (w, h)).filter(|p| (px(0.)..px(w)).contains(&p.x) && (px(0.)..px(h)).contains(&p.y))?;
        let (accent, held) = (cx.theme().blue, self.inking.held.is_some());
        Some(
            div()
                .id("cv-ink")
                .absolute()
                .left(at.x - px(7.))
                .top(at.y - px(7.))
                .size(px(14.))
                .rounded_full()
                .border_2()
                .border_color(white())
                .shadow_sm()
                .bg(accent.opacity(if held { 0.0 } else { 0.25 }))
                .hover(|d| d.bg(accent.opacity(0.5)))
                .cursor(if held { CursorStyle::ClosedHand } else { CursorStyle::PointingHand })
                .when(!held, |d| d.tooltip(|window, cx| Tooltip::new("Drag to move it over the skin").build(window, cx)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |v, e: &MouseDownEvent, window, cx| {
                        window.focus(&v.focus, cx);
                        v.inking.held = Some(at - e.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
        )
    }

    // ------------------------------------------------------------------ the group

    pub(super) fn ink_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let all = &self.doc.tattoos;
        if !self.group(INKS, all.len(), &[], rows, cx) {
            return;
        }
        let muted = cx.theme().muted_foreground;
        let small = |text: String| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(text).into_any_element();
        for (i, t) in all.iter().enumerate() {
            let on = self.inking.picked == Some(i);
            let name = Button::new(("cv-ink-pick", i)).ghost().xsmall().label(t.name()).selected(on).on_click(cx.listener(move |v, _, window, cx| v.pick_ink(i, window, cx)));
            let off = Button::new(("cv-ink-off", i)).ghost().xsmall().label("Remove").on_click(cx.listener(move |v, _, window, cx| {
                v.set_inks(|all| drop(all.remove(i)), window, cx);
            }));
            let place = div().flex_1().min_w_0().truncate().text_xs().text_color(muted).child(t.place.clone());
            rows.push(div().flex_none().px(px(6.)).h(px(26.)).flex().items_center().gap_1().child(div().flex_none().max_w(px(130.)).overflow_hidden().child(name)).child(place).child(off).into_any_element());
        }
        rows.extend(self.inking.wrong.iter().cloned().map(small));
        let me = cx.entity().downgrade();
        let add = Button::new("cv-ink-add").ghost().xsmall().label("Add a tattoo").dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true);
            let choice = |name: &'static str, art: Option<Art>| {
                let me = me.clone();
                PopupMenuItem::new(name).on_click(move |_, window, cx| {
                    let art = art.clone();
                    let _ = me.update(cx, |v, cx| match art {
                        Some(a) => v.add_ink(a, window, cx),
                        None => v.pick_drawing(false, window, cx),
                    });
                })
            };
            menu = menu.item(choice("Letters", Some(Art::Text("Forever".into())))).item(choice("A picture (PNG, JPEG or SVG)…", None)).separator().label("Designs");
            for (id, label, _) in DESIGNS {
                menu = menu.item(choice(label, Some(Art::Design((*id).into()))));
            }
            menu
        });
        let me = cx.entity().downgrade();
        let hurt = Button::new("cv-ink-hurt").ghost().xsmall().label("Add a wound").dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true);
            let choice = |label: &'static str, id: &'static str, old: bool| {
                let me = me.clone();
                PopupMenuItem::new(label).on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| v.hurt(id, old, window, cx));
                })
            };
            for (id, label, _) in KINDS {
                menu = menu.item(choice(label, id, false));
            }
            menu.separator().item(choice("Old scar", "cut", true)).item(choice("Old burn", "burn", true))
        });
        rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().child(add).child(hurt).into_any_element());
        let Some((i, t)) = self.inking.picked.and_then(|i| Some((i, all.get(i)?))) else { return };
        let was = self.saved.tattoos.get(i);
        let row = |label: &'static str| div().flex_none().px(px(6.)).min_h(px(26.)).flex().flex_wrap().items_center().gap_1().child(div().flex_none().map(|d| if self.narrow { d.w_full() } else { d.w(px(112.)) }).child(label));

        rows.push(self.heading("The one chosen", cx));
        match &t.art {
            Art::Text(_) => {
                rows.push(div().flex_none().px(px(6.)).py_0p5().child(Input::new(&self.inking.letters).xsmall()).into_any_element());
                let how = Lettering::ALL.iter().map(|(id, label, l)| {
                    Button::new(format!("cv-ink-{id}")).ghost().xsmall().label(*label).selected(t.lettering == *l).on_click(cx.listener(move |v, _, window, cx| v.reink_one(|t| t.lettering = *l, window, cx)))
                });
                rows.push(row("Lettering").children(how).into_any_element());
            }
            Art::Design(_) => {
                let (me, now) = (cx.entity().downgrade(), t.art.clone());
                let pick = Button::new("cv-ink-design").ghost().xsmall().label(t.name()).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
                    menu = menu.scrollable(true);
                    for (id, label, _) in DESIGNS {
                        let (me, art) = (me.clone(), Art::Design((*id).into()));
                        menu = menu.item(PopupMenuItem::new(*label).checked(art == now).on_click(move |_, window, cx| {
                            let art = art.clone();
                            let _ = me.update(cx, |v, cx| v.reink_one(|t| t.art = art, window, cx));
                        }));
                    }
                    menu
                });
                rows.push(row("Design").child(pick).into_any_element());
            }
            Art::Wound(_) => {
                let (me, now) = (cx.entity().downgrade(), t.art.clone());
                let pick = Button::new("cv-ink-kind").ghost().xsmall().label(t.name()).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
                    for (id, label, _) in KINDS {
                        let (me, art) = (me.clone(), Art::Wound(id.into()));
                        menu = menu.item(PopupMenuItem::new(label).checked(art == now).on_click(move |_, window, cx| {
                            let art = art.clone();
                            let _ = me.update(cx, |v, cx| v.reink_one(|t| t.art = art, window, cx));
                        }));
                    }
                    menu
                });
                rows.push(row("Kind").child(pick).into_any_element());
            }
            Art::Image(_) => {
                let pick = Button::new("cv-ink-image").ghost().xsmall().label(t.name()).tooltip("Another picture in its place").on_click(cx.listener(|v, _, window, cx| v.pick_drawing(true, window, cx)));
                rows.push(row("Picture").child(pick).into_any_element());
            }
        }
        let (me, now, hurt) = (cx.entity().downgrade(), t.place.clone(), t.is_wound());
        let place = Button::new("cv-ink-place").ghost().xsmall().label(t.place.clone()).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true);
            for p in tattoo::places().filter(|p| !hurt || !tattoo::on_worn(p)) {
                let me = me.clone();
                menu = menu.item(PopupMenuItem::new(p).checked(p == now).on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| v.place_ink(p, window, cx));
                }));
            }
            menu
        });
        rows.push(row("Place").child(place).into_any_element());
        let wound = t.is_wound();
        for (n, state) in NUMBERS.iter().zip(&self.inking.numbers).filter(|n| wound || !n.0.is_wounds()) {
            let v = t.get(n.id).unwrap_or(n.usual);
            let changed = was.and_then(|w| w.get(n.id)).is_none_or(|w| (w - v).abs() > 1e-4);
            rows.push(self.slider_row(if wound { n.of_wound() } else { n.label }, state, said(n.id, v), changed, cx).into_any_element());
        }
        let picker = ColorPicker::new(&self.inking.color).xsmall().featured_colors(if wound { &BLOODS[..] } else { &COLORS[..] }.iter().map(|c| shown(Color(*c))).collect()).accessibility_label(if wound { "The blood's colour" } else { "The tattoo's ink" });
        let picker = if t.color.is_none() { picker.icon(gpui_kit::assets::IconName::Palette) } else { picker };
        let own = t.color.is_some().then(|| Button::new("cv-ink-own").ghost().xsmall().label(if wound { "Red" } else { "As drawn" }).on_click(cx.listener(|v, _, window, cx| v.reink_one(|t| t.color = None, window, cx))));
        rows.push(row(if wound { "Blood" } else { "One ink" }).child(picker).children(own).into_any_element());
        let flip = Button::new("cv-ink-flip").ghost().xsmall().label("Mirror").selected(t.flip).on_click(cx.listener(|v, _, window, cx| v.reink_one(|t| t.flip = !t.flip, window, cx)));
        let sided = t.place.starts_with("left ") || t.place.starts_with("right ");
        let both = Button::new("cv-ink-both").ghost().xsmall().label("Copy to the other side").disabled(!sided).on_click(cx.listener(|v, _, window, cx| v.mirror_ink(window, cx)));
        let top = (i + 1 < all.len()).then(|| {
            Button::new("cv-ink-top").ghost().xsmall().label("Bring to front").tooltip("Over those it crosses").on_click(cx.listener(move |v, _, window, cx| {
                v.inking.picked = Some(v.doc.tattoos.len() - 1);
                v.set_inks(|all| { let t = all.remove(i); all.push(t) }, window, cx);
            }))
        });
        rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().child(flip).child(both).children(top).into_any_element());
        rows.push(small("Drag its dot on the body to move it.".into()));
    }

    /// Put on a wound of a kind, or the scar one leaves.
    fn hurt(&mut self, id: &str, old: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut t = Tattoo::new(Art::Wound(id.into()), "left cheek");
        t.size = 0.06;
        if old {
            (t.age, t.blood) = (0.85, 0.0);
        }
        self.put_ink(t, window, cx);
    }

    fn place_ink(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.reink_one(|t| (t.place, t.right, t.up) = (place.into(), 0.0, 0.0), window, cx);
        self.face_ink(cx);
    }

    /// Whether a search is for these.
    pub(super) fn finds_inks(query: &str) -> bool {
        let q = query.to_lowercase();
        let mut q = q.split_whitespace().peekable();
        q.peek().is_some() && q.all(|w| "tattoos skin ink lettering text drawing design mark wounds scars cuts gash stitches scratches scrape bite burn sores bruises blood injury hurt".contains(w))
    }

    /// `ink design|text|image|wound <what>` (a new one), `ink scar <kind>`, `ink pick|off <number>`, `ink place <name>`,
    /// `ink <number's id> <value>`, `ink color <#rrggbb>|none`, `ink drop <x> <y>` (shares of the
    /// view), `ink flip|both`.
    pub(super) fn ink_command(&mut self, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let (what, rest) = arg.split_once(' ').unwrap_or((arg, ""));
        let number = || rest.trim().parse::<usize>().ok().filter(|i| (1..=self.doc.tattoos.len()).contains(i)).map(|i| i - 1).ok_or(format!("no tattoo {rest}"));
        match what {
            "design" if DESIGNS.iter().any(|d| d.0 == rest) => self.add_ink(Art::Design(rest.into()), window, cx),
            "text" => self.add_ink(Art::Text(rest.into()), window, cx),
            "wound" | "scar" => {
                let id = wundur_human::wound::kind(rest).ok_or(format!("no wound {rest}"))?;
                self.hurt(id, what == "scar", window, cx);
            }
            "image" => self.add_ink(Art::Image(rest.into()), window, cx),
            "pick" => {
                let i = number()?;
                self.pick_ink(i, window, cx);
            }
            "off" => {
                let i = number()?;
                self.set_inks(|all| drop(all.remove(i)), window, cx);
            }
            "place" => {
                let p = tattoo::place(rest).ok_or(format!("no place {rest}"))?;
                self.place_ink(p, window, cx);
            }
            "color" => {
                let c = if rest == "none" { None } else { Some(Color::parse(rest).ok_or(format!("no colour {rest}"))?) };
                self.reink_one(|t| t.color = c, window, cx);
            }
            "flip" => self.reink_one(|t| t.flip = !t.flip, window, cx),
            "both" => self.mirror_ink(window, cx),
            "drop" => {
                let (x, y) = rest.split_once(' ').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))).ok_or("ink drop <x> <y>")?;
                let _ = self.ask.send(Ask::Under(x, y));
            }
            id if NUMBERS.iter().any(|n| n.id == id) => {
                let v = rest.trim().parse().map_err(|_| format!("no value {rest}"))?;
                self.reink_one(|t| { t.set(id, v); }, window, cx);
            }
            _ => return Err(format!("nothing like ink {arg}")),
        }
        Ok(())
    }
}
