//! The maker on Google's model (`wundur-gnm`): the same view with people of another body, for those whose
//! file says so. What only they have comes first in the panel: how real they are drawn, faces to look
//! at them with, and how much of a scanned person they are. Our own maker has none of it.

use super::*;
use wundur_gnm::moves::Faces;
use wundur_gnm::{Does, FACES, MOVES};

pub(super) const DRAWN: &str = "Drawn or real";
const MOODS: &str = "Moods";
pub(super) const PERSON: &str = "Scanned person or your own";
pub(super) const MUSCLES: &str = "Single muscles of the face";

/// How long a face takes to change to another, about (seconds).
const SOON: f32 = 0.075;

/// What the face does in the picture, which is no part of the character.
pub(super) struct State {
    /// So much of each of `MOVES` there is, and there is to be.
    now: Vec<f32>,
    to: Vec<f32>,
    /// The mood chosen, and how much of it.
    mood: String,
    much: Entity<SliderState>,
    muscles: Vec<Entity<SliderState>>,
    goes: Option<Task<()>>,
}

impl State {
    pub fn new(subs: &mut Vec<Subscription>, window: &mut Window, cx: &mut Context<CharacterView>) -> State {
        let much = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(1.));
        subs.push(cx.subscribe_in(&much, window, |v, _, ev: &SliderEvent, window, cx| {
            let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
            v.set_mood(&v.google.mood.clone(), x.end(), window, cx);
        }));
        let muscles = (0..MOVES.len())
            .map(|i| {
                let state = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(0.));
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &SliderEvent, _, cx| {
                    let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
                    (v.google.now[i], v.google.to[i]) = (x.end(), x.end());
                    v.request(cx);
                    cx.notify();
                }));
                state
            })
            .collect();
        State { now: vec![0.0; MOVES.len()], to: vec![0.0; MOVES.len()], mood: FACES[0].0.into(), much, muscles, goes: None }
    }

    /// A little nearer to the face there is to be. Whether there is more to come.
    fn step(&mut self, dt: f32) -> bool {
        let k = 1.0 - (-dt / SOON).exp();
        self.now.iter_mut().zip(&self.to).for_each(|(n, t)| *n += (t - *n) * k);
        let there = self.now.iter().zip(&self.to).all(|(n, t)| (n - t).abs() < 0.004);
        if there {
            self.now.clone_from(&self.to);
        }
        !there
    }

    fn moves(so_much: &[f32]) -> Vec<(&'static str, f32)> {
        MOVES.iter().zip(so_much).filter(|m| *m.1 != 0.0).map(|(m, k)| (m.0, *k)).collect()
    }

    /// The face there is to be, however far it is by now.
    pub fn to_be(&self) -> Vec<(&'static str, f32)> {
        State::moves(&self.to)
    }
}

impl CharacterView {
    /// Whether this is somebody of the maker on Google's model.
    pub fn is_googles(&self) -> bool {
        self.doc.settings.is_googles()
    }

    /// What their face does in the picture.
    pub(super) fn does(&self) -> Does {
        Does { moves: State::moves(&self.google.now), looks: self.looking(), says: self.saying(), shut: self.shut, ..Default::default() }
    }

    /// The whole faces they have: everyone's on Google's model, and their own.
    fn their_faces(&self) -> Faces {
        Faces::read(&self.doc.faces).0
    }

    /// Have them make a face, so much of it: over a moment, so one sees how it gets there.
    fn set_mood(&mut self, mood: &str, much: f32, window: &mut Window, cx: &mut Context<Self>) {
        let faces = self.their_faces();
        let of = faces.moves(mood).unwrap_or_default();
        self.google.mood = mood.into();
        self.google.to = MOVES.iter().map(|m| of.iter().find(|x| x.0 == m.0).map_or(0.0, |x| x.1 * much)).collect();
        for (state, to) in self.google.muscles.iter().zip(&self.google.to) {
            state.update(cx, |s, cx| s.set_value(*to, window, cx));
        }
        let mut last = Instant::now();
        self.google.goes = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let dt = last.elapsed().as_secs_f32();
                last = Instant::now();
                let more = this.update(cx, |v, cx| {
                    let more = v.google.step(dt);
                    v.request(cx);
                    more
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        }));
        cx.notify();
    }

    /// The mood that is on, as their faces have it by now: none, where it was one of their own that is gone.
    pub(super) fn show_mood(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mood = self.their_faces().named(&self.google.mood).unwrap_or(FACES[0].0).to_string();
        let much = self.google.much.read(cx).value().end();
        self.set_mood(&mood, much, window, cx);
    }

    /// `mood <name> [how much]`, or `mood rest`.
    pub fn google_mood(&mut self, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let faces = self.their_faces();
        let (mood, much) = faces.asked(arg)?;
        self.google.much.update(cx, |s, cx| s.set_value(much, window, cx));
        self.set_mood(mood, much, window, cx);
        Ok(())
    }

    /// The sliders of theirs that are open, by id.
    pub(super) fn google_sliders(&self) -> Vec<&'static str> {
        self.sections(Tab::Google).filter(|s| !self.folded.contains(&s.title)).flat_map(|s| s.sliders.iter().copied()).collect()
    }

    /// What only they have.
    pub(super) fn google_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let muted = cx.theme().muted_foreground;
        let small = |text: &'static str| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(text).into_any_element();
        let sliders = |of: &str| SECTIONS.iter().find(|s| s.tab == Tab::Google && s.title == of).map_or(&[][..], |s| s.sliders);
        let row = |id: &str, label: &str, cx: &mut Context<Self>| wundur_human::doc::slider(id).map(|s| self.setting_row_as(label, s, false, cx).into_any_element());
        if self.group(DRAWN, 6, &[], rows, cx) {
            let real = self.doc.settings.of("gnm_real");
            let steps = [("Comic", 0.0), ("Between", 0.67), ("Real", 1.0)].map(|(name, at)| {
                Button::new(SharedString::from(format!("cv-real-{name}"))).ghost().xsmall().label(name).selected((real - at).abs() < 0.005).on_click(cx.listener(move |v, _, window, cx| {
                    let settings = v.doc.settings.with("gnm_real", at);
                    v.change(CharacterDoc { settings, ..v.doc.clone() }, window, cx)
                }))
            });
            rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().children(steps).into_any_element());
            for (id, label) in [("gnm_real", "Drawn / real"), ("outline", "Border"), ("gnm_jaw", "Jaw soft / defined"), ("gnm_line", "Line along the jaw"), ("gnm_smile", "Small smile"), ("eye_size", "Eyes small / large")] {
                rows.extend(row(id, label, cx));
            }
        }
        let faces = self.their_faces();
        let moods: Vec<&str> = [FACES[0].0].into_iter().chain(faces.ready()).collect();
        if self.group(MOODS, moods.len(), &[], rows, cx) {
            let moods = moods.into_iter().enumerate().map(|(i, name)| {
                let mood = name.to_string();
                Button::new(("cv-mood", i)).ghost().xsmall().label(mood.clone()).selected(self.google.mood == name).on_click(cx.listener(move |v, _, window, cx| {
                    let much = v.google.much.read(cx).value().end();
                    v.set_mood(&mood, much, window, cx)
                }))
            });
            rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().children(moods).into_any_element());
            let much = self.google.much.read(cx).value().end();
            rows.push(self.slider_row("How strong", &self.google.much, format!("{:.0}", much * 100.0), false, cx).into_any_element());
            rows.push(self.slider_row("Eyes shut", &self.shutting, format!("{:.0}", self.shut * 100.0), false, cx).into_any_element());
            rows.push(small("Only to look at, and not saved. Talk, above the picture, has them speak."));
        }
        if self.group(PERSON, 2, sliders(PERSON), rows, cx) {
            rows.extend(row("gnm_face", "Face scan / own", cx));
            rows.extend(row("gnm_body", "Body scan / own", cx));
            rows.push(small("Google learned its people from scans. Of those, it takes the one nearest to what the other sliders ask for; towards \"own\", more of what that one lacks is kept."));
        }
        if self.group(MUSCLES, MOVES.len(), &[], rows, cx) {
            for (i, (name, ..)) in MOVES.iter().enumerate() {
                rows.push(self.slider_row(name, &self.google.muscles[i], format!("{:.0}", self.google.to[i] * 100.0), false, cx).into_any_element());
            }
        }
    }

    /// Write whoever this is, as seen, as somebody on Google's model in a file beside this one, which
    /// opens in the other maker. This one stays as it is.
    pub(super) fn copy_to_google(&mut self, cx: &mut Context<Self>) -> Option<PathBuf> {
        if self.failed.is_some() || self.is_googles() {
            return None;
        }
        let to = copies::beside(&self.path, "google", |p| p.exists());
        let done = wundur_gnm::taken_in(&self.doc).write(&to);
        self.note = Some(match &done {
            Ok(()) => format!("Copied to Google's model as {}. This one stays as it is.{}", copies::stem(&to), if self.doc.faces.is_empty() { "" } else { " Its own faces aren't on the copy: there a face is made of other things." }),
            Err(e) => format!("Couldn't copy: {e}"),
        });
        cx.notify();
        done.ok()?;
        cx.emit(CharacterEvent::Cloned(to.clone()));
        Some(to)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions, px, size};
    use wundur_human::{CharacterDoc, Settings};

    use super::CharacterView;

    /// A copy is somebody of the other maker, with what only its people have; the one it is of
    /// stays as it was, on our own model and in our own maker.
    #[gpui_kit::test]
    async fn a_copy_goes_to_the_other_maker_and_the_original_stays(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!("wundur-character-google-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ada = dir.join("ada.character.json");
        let face = |name: &str, of: &str, k: f32| [(name.to_string(), [(of.to_string(), k)].into())].into();
        CharacterDoc { settings: Settings::default().with("waist", -0.35), faces: face("Sly", "browDown", 0.4), ..CharacterDoc::default() }.write(&ada).unwrap();
        let written = std::fs::read(&ada).unwrap();
        let open = |path: std::path::PathBuf, cx: &mut TestAppContext| {
            let mut views: Vec<Entity<CharacterView>> = vec![];
            let handle = cx.update(|cx| {
                let bounds = Bounds { origin: Default::default(), size: size(px(900.), px(600.)) };
                let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
                gpui_kit::open_window(options, cx, |window, cx| {
                    let v = cx.new(|cx| CharacterView::new(path, window, cx));
                    views.push(v.clone());
                    v
                })
                .unwrap()
                .0
            });
            cx.run_until_parked();
            let v = views.remove(0);
            (v.clone(), handle, move |line: &str, cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.command(line, window, cx))).unwrap())
        };
        let (ours, _, run) = open(ada.clone(), cx);
        // What is seen goes, saved or not.
        run("set hips 0.4", cx);
        let copy = std::path::PathBuf::from(run("google", cx));
        assert_eq!(copy, dir.join("ada-google.character.json"));
        assert!(run("google", cx).ends_with("ada-google-1.character.json"));
        assert_eq!(std::fs::read(&ada).unwrap(), written);
        let doc = CharacterDoc::read(&copy).unwrap();
        assert!(doc.settings.is_googles() && (doc.settings.of("waist"), doc.settings.of("hips")) == (-0.35, 0.4));
        // A face of ours is made of other things than Google's, and that it stayed behind is said.
        cx.update(|cx| { let note = ours.read(cx).note.clone().unwrap(); assert!(doc.faces.is_empty() && note.contains("faces"), "{note}"); });
        CharacterDoc { faces: face("Mood_Calm", "Smile", 0.3), ..doc }.write(&copy).unwrap();
        let shows = |text: String| text.rsplit_once("shows ").map(|x| x.1.contains("gnm_")).unwrap();
        for view in ["simple on", "simple off", "find jaw", "find"] {
            run(view, cx);
            assert!(!shows(run("panel", cx)), "{view}");
        }
        cx.update(|cx| assert!(!ours.read(cx).is_googles()));

        let (theirs, window, run) = open(copy.clone(), cx);
        for view in ["simple on", "simple off", "find jaw", "find"] {
            run(view, cx);
            assert!(shows(run("panel", cx)), "{view}");
        }
        // They are of it already.
        assert_eq!(run("google", cx), "not copied");
        // A face is only to look at, one of everyone's or their own.
        assert!(run("mood Bored", cx).starts_with("no face"));
        for (asked, mood) in [("mood Angry 0.5", "Angry"), ("mood mood calm", "Mood_Calm")] {
            run(asked, cx);
            cx.update(|cx| { let v = theirs.read(cx); assert!(v.google.mood == mood && v.google.to.iter().any(|k| *k > 0.0) && !v.dirty(), "{mood}: {}", v.google.mood); });
        }
        // They go into a file as anybody does, with whole faces, but for what only our own model has.
        let file = dir.join("ada.glb");
        cx.update(|cx| theirs.update(cx, |v, _| (v.with_clips, v.with_capture) = (false, true)));
        run(&format!("export {} 9000", file.display()), cx);
        cx.run_until_parked();
        cx.update(|cx| { let note = theirs.read(cx).note.clone().unwrap(); assert!(note.starts_with("Exported ada.glb"), "{note}"); });
        let model = wundur_render::gltf::load(&file).unwrap();
        let shapes: Vec<&str> = model.meshes.iter().flat_map(|m| &m.prims).flat_map(|p| &p.shapes).map(|s| s.name.as_str()).collect();
        assert!(["Blink", "Angry", "Mood_Calm"].iter().all(|n| shapes.contains(n)) && !shapes.contains(&"browInnerUp"), "{shapes:?}");
        // A face that is on changes and goes with the one it is.
        let have = |faces, cx: &mut TestAppContext| {
            cx.update_window(window, |_, window, cx| theirs.update(cx, |v, cx| v.change(CharacterDoc { faces, ..v.doc.clone() }, window, cx))).unwrap();
            cx.update(|cx| { let v = theirs.read(cx); (v.google.mood.clone(), v.google.to.iter().copied().fold(0.0, f32::max)) })
        };
        assert_eq!(have(face("Mood_Calm", "Smile", 0.7), cx), ("Mood_Calm".into(), 0.7));
        assert_eq!(have(Default::default(), cx), ("At rest".into(), 0.0));
        // Somebody else, or another style, stays in the maker it is made in.
        for line in ["person Kofi", "another 3", "body Slim", "haircut Buzz cut", "type Orc", "draw Comic"] {
            let said = run(line, cx);
            assert!(!said.starts_with("no "), "{line}: {said}");
            cx.update(|cx| assert!(theirs.read(cx).is_googles(), "{line}"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
