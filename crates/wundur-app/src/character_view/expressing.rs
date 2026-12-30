//! Faces: the one they have on in the picture, to look at, and the group in the Face tab where one is
//! changed, or a new one made.

use super::*;
use wundur_human::moods::{self, Faces, MOODS, PARTS};

/// The group of these controls in the Face tab.
pub const FACES: &str = "Expressions";

/// How soon a face comes on and goes in the picture: most of the way in twice that (seconds).
const SOON: f32 = 0.08;

const SIDES: [&str; 2] = ["Left", "Right"];

/// A slider for a part of a face: both its sides, or one of them.
struct Knob {
    id: &'static str,
    side: &'static str,
    state: Entity<SliderState>,
}

pub struct State {
    /// What they are to have on, each that far: only to look at, and no part of the character.
    to: Vec<(&'static str, f32)>,
    /// And how far each of it is by now.
    on: Vec<(&'static str, f32)>,
    /// The ready face that is, which is the one to change.
    picked: Option<&'static str>,
    much: Entity<SliderState>,
    knobs: Vec<Knob>,
    /// Parts of it shown though they are at nothing: added, or moved there.
    kept: Vec<&'static str>,
    /// Each side by itself.
    apart: bool,
    name: Entity<InputState>,
    problem: Option<String>,
    /// How far into blinking and looking about they are, while they do (seconds).
    alive: Option<f32>,
    moving: bool,
    mover: Option<Task<()>>,
}

fn paired(id: &str) -> bool {
    id == "eyeBlink" || moods::part(id).is_some_and(|p| p.len() == 2)
}

fn is_ready(name: &str) -> bool {
    MOODS.iter().any(|m| m.0 == name)
}

impl State {
    pub fn new(subs: &mut Vec<Subscription>, window: &mut Window, cx: &mut Context<CharacterView>) -> State {
        let mut knobs = vec![];
        for id in PARTS.iter().flat_map(|g| g.1).map(|p| p.0) {
            for side in [""].into_iter().chain(SIDES.into_iter().filter(|_| paired(id))) {
                let state = cx.new(|_| SliderState::new().min(0.).max(moods::FAR).step(0.01).default_value(0.));
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &SliderEvent, _, cx| {
                    let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
                    v.remake(id, side, x.end(), cx);
                    if matches!(ev, SliderEvent::Release(_)) {
                        v.let_go(cx);
                    }
                }));
                knobs.push(Knob { id, side, state });
            }
        }
        let much = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(1.));
        subs.push(cx.subscribe_in(&much, window, |v, _, ev: &SliderEvent, _, cx| {
            let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
            if let Some(n) = v.faces.picked {
                // At once: it is dragged.
                (v.faces.to, v.faces.on) = (vec![(n, x.end())], vec![(n, x.end())]);
                v.request(cx);
                cx.notify();
            }
        }));
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("What it is called"));
        subs.push(cx.subscribe_in(&name, window, |v, input, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                let name = input.read(cx).value().to_string();
                v.faces.problem = v.call_face(&name, window, cx).err();
                cx.notify();
            }
            InputEvent::Change => v.faces.problem = None,
            _ => {}
        }));
        State { to: vec![], on: vec![], picked: None, much, knobs, kept: vec![], apart: false, name, problem: None, alive: None, moving: false, mover: None }
    }

    /// What they are to have on, whether or not it is on yet.
    pub fn worn(&self) -> &[(&'static str, f32)] {
        &self.to
    }
}

impl CharacterView {
    fn all_faces(&self) -> Faces {
        Faces::read(&self.doc.faces).0
    }

    /// The shapes of the face that are on in the picture now, but for what it says.
    pub(super) fn looking(&self) -> Vec<(&'static str, f32)> {
        self.faces.on.iter().copied().chain(self.faces.alive.into_iter().flat_map(moods::alive)).filter(|f| f.1 > 0.0).collect()
    }

    /// Put these on in the picture, each that far, in place of what is there.
    pub fn wear_faces(&mut self, to: Vec<(&'static str, f32)>, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        // A name being typed for the one there was is given to it.
        let name = self.faces.name.read(cx).value().to_string();
        let _ = self.call_face(&name, window, cx);
        let all = self.all_faces();
        let picked = match to[..] {
            [(n, _)] if all.parts(n).is_some() => Some(n),
            _ => None,
        };
        if picked != self.faces.picked {
            (self.faces.kept, self.faces.problem) = (vec![], None);
        }
        let much = to.first().filter(|_| picked.is_some()).map_or(1.0, |f| f.1);
        self.faces.much.update(cx, |s, cx| s.set_value(much, window, cx));
        (self.faces.picked, self.faces.to) = (picked, to);
        self.show_faces(window, cx);
        self.stir(cx);
    }

    fn pick_face(&mut self, name: Option<&'static str>, window: &mut Window, cx: &mut Context<Self>) {
        self.wear_faces(name.map(|n| (n, 1.0)).into_iter().collect(), window, cx);
    }

    /// They blink and look about, or stop.
    fn set_alive(&mut self, on: bool, cx: &mut Context<Self>) {
        self.faces.alive = on.then_some(0.0);
        self.stir(cx);
    }

    /// What is on goes to what is to be, and eyes look about, until nothing moves any more.
    fn stir(&mut self, cx: &mut Context<Self>) {
        self.request(cx);
        cx.notify();
        if std::mem::replace(&mut self.faces.moving, true) {
            return;
        }
        let mut last = Instant::now();
        self.faces.mover = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let dt = last.elapsed().as_secs_f32();
                last = Instant::now();
                if !this.update(cx, |v, cx| v.move_on(dt, cx)).unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// A moment later; whether anything still moves.
    pub(super) fn move_on(&mut self, dt: f32, cx: &mut Context<Self>) -> bool {
        let f = &mut self.faces;
        for (n, _) in &f.to {
            if !f.on.iter().any(|o| o.0 == *n) {
                f.on.push((n, 0.0));
            }
        }
        let mut still = true;
        for (n, k) in &mut f.on {
            let to = f.to.iter().find(|t| t.0 == *n).map_or(0.0, |t| t.1);
            if (to - *k).abs() < 0.004 {
                *k = to;
            } else {
                *k += (to - *k) * (1.0 - (-dt / SOON).exp());
                still = false;
            }
        }
        f.on.retain(|o| o.1 > 0.0);
        if let Some(t) = &mut f.alive {
            *t = (*t + dt).rem_euclid(moods::WHILE);
            still = false;
        }
        f.moving = !still;
        self.request(cx);
        cx.notify();
        !still
    }

    /// A part of the face that is on goes that far, while its slider is dragged.
    fn remake(&mut self, id: &'static str, side: &str, to: f32, cx: &mut Context<Self>) {
        let Some(face) = self.faces.picked else { return };
        let now = self.doc.clone();
        let mut made = self.all_faces().written(face);
        moods::put(&mut made, &format!("{id}{side}"), to);
        // As everyone has it, it isn't their own.
        let own = !is_ready(face) || made != Faces::default().written(face);
        moods::own(&mut self.doc.faces, face, own.then_some(made));
        if self.doc == now {
            return;
        }
        if !self.faces.kept.contains(&id) {
            self.faces.kept.push(id);
        }
        self.before.get_or_insert(now);
        self.note = None;
        self.request(cx);
        cx.notify();
    }

    /// The controls show the face that is on. One that is gone from the character is taken off.
    pub(super) fn show_faces(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.all_faces();
        let there = |n: &str| all.named(n) == Some(n);
        self.faces.to.retain(|f| there(f.0));
        self.faces.on.retain(|f| there(f.0));
        self.faces.picked = self.faces.picked.filter(|n| there(n));
        let Some(face) = self.faces.picked else { return };
        let made = all.written(face);
        for k in &self.faces.knobs {
            let [left, right] = moods::much(&made, k.id);
            let v = if k.side == "Right" { right } else { left };
            k.state.update(cx, |s, cx| s.set_value(v, window, cx));
        }
        self.faces.name.update(cx, |i, cx| i.set_value(face, window, cx));
    }

    fn set_face(&mut self, name: &str, to: Option<moods::Made>, window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        moods::own(&mut doc.faces, name, to);
        self.note = None;
        self.change(doc, window, cx);
    }

    /// A face of their own, made as the one that is on, ready to be given a name.
    fn new_face(&mut self, name: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let all = self.all_faces();
        let name = match name {
            Some(n) => n.trim().to_string(),
            None => (1..).map(|n| format!("Face {n}")).find(|n| all.named(n).is_none()).expect("a number no face has"),
        };
        if let Some(why) = moods::unfit(&name).or_else(|| all.named(&name).map(|n| format!("There is a face called {n} already."))) {
            return Err(why);
        }
        let made = self.faces.picked.map(|n| all.written(n)).unwrap_or_default();
        self.set_face(&name, Some(made), window, cx);
        let name = self.all_faces().named(&name);
        self.pick_face(name, window, cx);
        self.faces.name.update(cx, |i, cx| {
            i.focus(window, cx);
            i.select_all(window, cx);
        });
        Ok(())
    }

    /// The version to talk with of the face that is on: made, unless they have it.
    fn talking_face(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let all = self.all_faces();
        let face = self.faces.picked.ok_or("no face is on")?;
        let name = format!("{face} talking");
        if all.named(&name).is_none() {
            if let Some(why) = moods::unfit(&name) {
                return Err(why);
            }
            self.set_face(&name, Some(moods::to_talk_with(&all.written(face))), window, cx);
        }
        let name = self.all_faces().named(&name);
        self.pick_face(name, window, cx);
        Ok(())
    }

    /// Give the face of their own that is on another name.
    fn call_face(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let (name, all) = (name.trim(), self.all_faces());
        let Some(old) = self.faces.picked.filter(|n| all.is_own(n) && !is_ready(n)) else { return Ok(()) };
        if name == old {
            return Ok(());
        }
        if let Some(why) = moods::unfit(name).or_else(|| all.named(name).filter(|n| *n != old).map(|n| format!("There is a face called {n} already."))) {
            return Err(why);
        }
        let mut doc = self.doc.clone();
        moods::own(&mut doc.faces, old, None);
        moods::own(&mut doc.faces, name, Some(all.written(old)));
        let (much, name) = (self.faces.to.first().map_or(1.0, |f| f.1), Faces::read(&doc.faces).0.named(name));
        self.change(doc, window, cx);
        // The same face: it doesn't go and come again.
        (self.faces.picked, self.faces.to) = (name, name.map(|n| (n, much)).into_iter().collect());
        self.faces.on = self.faces.to.clone();
        self.show_faces(window, cx);
        self.request(cx);
        Ok(())
    }

    /// The face to put on them, above the picture.
    pub(super) fn face_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (me, all, picked, alive) = (cx.entity().downgrade(), self.all_faces(), self.faces.picked, self.faces.alive.is_some());
        let rest = self.faces.to.is_empty();
        let label = picked.unwrap_or(if rest { "Face at rest" } else { "Several faces" });
        Button::new("cv-look").ghost().xsmall().label(label).dropdown_caret(true).tooltip("Put a face on them to look at. An export has each as one shape").dropdown_menu(move |mut menu, _, _| {
            let pick = |to: Option<&'static str>| {
                let me = me.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    let _ = me.update(cx, |v, cx| v.pick_face(to, window, cx));
                }
            };
            menu = menu.scrollable(true).item(PopupMenuItem::new("At rest").checked(rest).on_click(pick(None))).separator();
            let (own, ready): (Vec<_>, Vec<_>) = all.ready().into_iter().partition(|n| !is_ready(n));
            for n in &own {
                menu = menu.item(PopupMenuItem::new(*n).checked(picked == Some(n)).on_click(pick(Some(n))));
            }
            if !own.is_empty() {
                menu = menu.separator();
            }
            for n in ready {
                menu = menu.item(PopupMenuItem::new(n).checked(picked == Some(n)).on_click(pick(Some(n))));
            }
            let me = me.clone();
            menu.separator().item(PopupMenuItem::new("Blinks and looks about").checked(alive).on_click(move |_, _, cx| {
                let _ = me.update(cx, |v, cx| v.set_alive(!alive, cx));
            }))
        })
    }

    /// Whether these controls are what is searched for.
    pub(super) fn finds_faces(query: &str) -> bool {
        let q = query.to_lowercase();
        let mut q = q.split_whitespace().peekable();
        q.peek().is_some() && q.all(|w| "expressions faces facial emotions moods blend shapes morph targets blendshapes arkit capture smile grin laugh angry sad cry surprised shocked afraid wink frown sneer squint pout tongue".contains(w))
    }

    pub(super) fn face_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let all = self.all_faces();
        let ready = all.ready();
        if !self.group(FACES, ready.len(), &[], rows, cx) {
            return;
        }
        let muted = cx.theme().muted_foreground;
        let small = |text: SharedString| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(text).into_any_element();
        rows.push(small("Choose one to look at it and to change it. An export has each of them as one shape.".into()));
        let (own, usual): (Vec<_>, Vec<_>) = ready.into_iter().partition(|n| !is_ready(n));
        let picks = own.into_iter().chain(usual).enumerate().map(|(i, n)| {
            let changed = if is_ready(n) && all.is_own(n) { "•" } else { "" };
            let on = self.faces.picked == Some(n);
            Button::new(("cv-face-pick", i)).ghost().xsmall().label(format!("{n}{changed}")).selected(on).on_click(cx.listener(move |v, _, window, cx| v.pick_face((!on).then_some(n), window, cx)))
        }).collect::<Vec<_>>();
        let new = Button::new("cv-face-new").ghost().xsmall().icon(gpui_kit::assets::IconName::Plus).label("New").tooltip(match self.faces.picked {
            Some(n) => format!("A face of your own, starting as {n}"),
            None => "A face of your own. Choose one first to start from that".into(),
        }).on_click(cx.listener(|v, _, window, cx| {
            if let Err(e) = v.new_face(None, window, cx) {
                v.note = Some(e);
            }
        }));
        rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().items_center().gap_0p5().children(picks).child(new).into_any_element());
        let Some(face) = self.faces.picked else { return };

        let (made, was) = (all.written(face), Faces::read(&self.saved.faces).0.written(face));
        let back = all.is_own(face).then(|| {
            let (label, tip) = if is_ready(face) { ("Reset", "As everyone has it") } else { ("Remove", "Take it away: undo brings it back") };
            Button::new("cv-face-back").ghost().xsmall().label(label).tooltip(tip).on_click(cx.listener(move |v, _, window, cx| v.set_face(face, None, window, cx)))
        });
        rows.push(div().flex_none().flex().items_end().gap_1().child(div().flex_1().child(self.heading_of(face.to_string(), cx))).children(back).into_any_element());
        if !is_ready(face) {
            rows.push(div().flex_none().px(px(6.)).py_0p5().child(Input::new(&self.faces.name).xsmall()).into_any_element());
            rows.extend(self.faces.problem.clone().map(|p| small(p.into())));
        }
        let much = self.faces.to.first().map_or(1.0, |f| f.1);
        rows.push(self.slider_row("How far", &self.faces.much, format!("{:.0}", much * 100.0), false, cx).child(div().px(px(6.)).text_xs().text_color(muted).child("Only to look at it. A game sets this.")).into_any_element());
        let row = |id: &str, side: &str, label: &str, rows: &mut Vec<AnyElement>, cx: &Context<Self>| {
            let Some(k) = self.faces.knobs.iter().find(|k| k.id == id && k.side == side) else { return };
            let of = |m: &moods::Made| { let [l, r] = moods::much(m, id); if side == "Right" { r } else { l } };
            rows.push(self.slider_row(label, &k.state, format!("{:.0}", of(&made) * 100.0), (of(&made) - of(&was)).abs() > 1e-4, cx).into_any_element());
        };
        let shown = |id: &str| self.faces.kept.contains(&id) || moods::much(&made, id) != [0.0; 2];
        for (_, parts) in PARTS {
            for (id, label, _) in parts.iter().filter(|p| shown(p.0)) {
                let [l, r] = moods::much(&made, id);
                if paired(id) && (self.faces.apart || l != r) {
                    rows.push(div().flex_none().px(px(6.)).pl(px(15.)).pt_1().child(*label).into_any_element());
                    SIDES.iter().for_each(|side| row(id, side, side, rows, cx));
                } else {
                    row(id, "", label, rows, cx);
                }
            }
        }
        let missing: Vec<(&str, Vec<(&'static str, &'static str)>)> = PARTS.iter().map(|(g, parts)| (*g, parts.iter().filter(|p| !shown(p.0)).map(|p| (p.0, p.1)).collect())).collect();
        let me = cx.entity().downgrade();
        let add = Button::new("cv-face-add").ghost().xsmall().icon(gpui_kit::assets::IconName::Plus).label("Add a part").dropdown_caret(true).tooltip("Something else this face does").dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true);
            for (group, parts) in missing.iter().filter(|m| !m.1.is_empty()) {
                menu = menu.label(group.to_string());
                for (id, label) in parts {
                    let (me, id) = (me.clone(), *id);
                    menu = menu.item(PopupMenuItem::new(*label).on_click(move |_, _, cx| {
                        let _ = me.update(cx, |v, cx| {
                            v.faces.kept.push(id);
                            cx.notify();
                        });
                    }));
                }
            }
            menu
        });
        let apart = self.faces.apart;
        let sides = Button::new("cv-face-sides").ghost().xsmall().label("Each side by itself").selected(apart).tooltip("Left and right are the character's own").on_click(cx.listener(move |v, _, _, cx| {
            v.faces.apart = !apart;
            cx.notify();
        }));
        let talking = moods::parts_the_lips(&made).then(|| {
            Button::new("cv-face-talk").ghost().xsmall().icon(gpui_kit::assets::IconName::Plus).label("One to talk with").tooltip("Lips held apart can't close for p, b and m. This makes the same face with the mouth left to the words").on_click(cx.listener(|v, _, window, cx| {
                if let Err(e) = v.talking_face(window, cx) {
                    v.note = Some(e);
                }
            }))
        });
        rows.push(div().flex_none().px(px(6.)).pt_1().flex().flex_wrap().gap_1().child(add).child(sides).children(talking).into_any_element());
    }

    /// `mood <name> [how far]|rest`, `mood alive on|off`, `mood new [name]`, `mood call <name>`, `mood talk`
    /// (its version to talk with), `mood part <id> <value>`, `mood back` (as everyone has it, or gone),
    /// `mood apart on|off`.
    pub(super) fn mood_command(&mut self, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let (what, rest) = arg.split_once(' ').map_or((arg, ""), |(a, b)| (a, b.trim()));
        match what {
            "rest" | "" => self.pick_face(None, window, cx),
            "alive" => self.set_alive(rest != "off", cx),
            "apart" => self.faces.apart = rest != "off",
            "new" => self.new_face((!rest.is_empty()).then_some(rest), window, cx)?,
            "call" => self.call_face(rest, window, cx)?,
            "talk" => self.talking_face(window, cx)?,
            "back" => {
                let face = self.faces.picked.ok_or("no face is on")?;
                self.set_face(face, None, window, cx);
            }
            "part" => {
                let (id, k) = rest.split_once(' ').ok_or("mood part <id> <value>")?;
                let k = k.trim().parse::<f32>().map_err(|e| e.to_string())?;
                let (one, side) = SIDES.into_iter().find_map(|s| Some((id.strip_suffix(s).filter(|o| paired(o))?, s))).unwrap_or((id, ""));
                let id = PARTS.iter().flat_map(|g| g.1).map(|p| p.0).find(|p| *p == one).ok_or(format!("no part {id}"))?;
                self.faces.picked.ok_or("no face is on")?;
                self.remake(id, side, k, cx);
                self.let_go(cx);
                self.show_faces(window, cx);
            }
            _ => {
                self.folded.retain(|g| *g != FACES);
                let looks = crate::character_tools::put_on(&self.all_faces(), arg)?;
                self.wear_faces(looks, window, cx);
            }
        }
        cx.notify();
        Ok(())
    }
}
