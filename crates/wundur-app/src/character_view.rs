//! The character builder: a `.character.json` in a tab. Sliders beside a person who changes
//! as they move, standing or in the middle of an animation, so a joint that bends badly shows
//! at once.
//!
//! The body is shaped, posed and drawn by `wundur-human` and the GPU renderer on a thread of
//! the tab's own; the newest request wins, so dragging never queues up frames. An empty file
//! is a new character.

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent, PanelInfo, PanelState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable as _, Icon, Selectable as _, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use wundur_human::body::limited;
use wundur_human::{moods, mouth};
use wundur_human::contact::{self, ClipRules, Fitted, HANDS, Held, Moment, PLACES, Solid, touch};
use wundur_human::wear::{credit_lines, credits, item, items};
use wundur_human::{bodies, people, CharacterDoc, Clips, Color, Cut, Fabric, Finish, Fit, Front, Human, Neck, Pattern, export, fabric, SLIDERS, SLOTS, STYLES, Settings, Wear, has_fit, is_clothes, is_on_head, is_under, own_colors};
use wundur_render::glam::Vec3;
use wundur_human::tattoo::{self, Spot, Tattoo};
use wundur_gnm::{Does, Somebody};
use wundur_render::pose::Scene;
use wundur_render::{Camera, Look, Rig, Shading};
use wundur_render::view::{FrameSpec, Orbit};

use crate::character_sections::{self as sections, SECTIONS, Section, TABS, Tab, slot_tab};
use wundur_human::Slider as Setting;
use crate::character_tools::{Panel as Seen, find_clip};
use crate::actions::{PoseRedo, PoseUndo, Save};
use crate::model_view::{look_of, renderer, saved_look, thousands};
use crate::panels::{LIST_SMALL, section_header};

mod copies;
mod combing;
mod google;
mod inking;
mod wrinkling;
mod expressing;
mod matching;
mod simple;
mod world_look;
use matching::{FaceAt, on_view};

/// Whether `path` is a character file.
pub fn is_character(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_lowercase().ends_with(".character.json"))
}

pub enum CharacterEvent {
    Activated,
    Closed,
    /// A copy of it was written there.
    Cloned(PathBuf),
    /// It was written there for a game.
    Exported(PathBuf),
    /// Its file has another name or place.
    Moved,
}

impl EventEmitter<CharacterEvent> for CharacterView {}
impl EventEmitter<PanelEvent> for CharacterView {}

/// Where the view starts: turned a little, from just above.
pub const HOME: (f32, f32) = (25.0, 6.0);

/// What to look closely at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body,
    Face,
    Upper,
    Legs,
    Hand,
    Feet,
}

struct Frame {
    settings: Settings,
    wear: Wear,
    tattoos: Vec<Tattoo>,
    /// Where their pictures are found from, and which is to be told of.
    dir: PathBuf,
    inked: Option<usize>,
    /// Tattoos are being placed.
    inks: bool,
    /// And which wrinkle is chosen.
    creased: Option<usize>,
    clip: Option<(usize, f32)>,
    /// What the face does, to look at: a blink, the shapes for speech, and a face put on.
    does: Does,
    /// A slider is being dragged: nearly so and at once will do, where it can be had.
    held: bool,
    /// Faces of their own.
    faces: moods::Own,
    /// What is decided about that clip; None: shown as it came, not made to fit the body.
    rules: Option<ClipRules>,
    /// None: frame the whole body.
    orbit: Option<Orbit>,
    /// Where it is framed from, then.
    from: (f32, f32),
    /// From far off through a long lens, as the pictures faces are matched to are drawn.
    long: bool,
    /// What the camera goes along with.
    part: Part,
    look: Look,
    width: u32,
    height: u32,
}

enum Ask {
    Frame(Box<Frame>),
    /// The file of its own animations (None: only those that come with Wundur).
    Clips(Option<PathBuf>),
    /// What skin is at this place in the last frame, each way a share of it from its top left.
    Under(f32, f32),
    /// Which wrinkle is there.
    Crease(f32, f32),
}

enum Answer {
    /// `fitted`: where it was framed from, if that was left to it.
    Frame { image: Arc<RenderImage>, orbit: Orbit, fitted: Option<(f32, f32)>, ms: f32, triangles: usize, height: f32, motion: Option<Box<Motion>>, face: Option<Box<FaceAt>>, mark: Option<Box<inking::Mark>>, crease: Option<Box<wrinkling::Mark>>, wrong: Vec<String> },
    Under(Option<Spot>),
    Crease(Option<usize>),
    Clips(Result<Vec<(String, f32)>, String>),
}

/// The animation in a frame, as it was made to fit.
struct Motion {
    clip: usize,
    /// None: shown as it came.
    fitted: Option<Arc<Fitted>>,
    held: Held,
    camera: Camera,
}

/// A hand being moved.
struct Grip {
    side: usize,
    from: Point<Pixels>,
    /// How far it was moved before.
    was: [f32; 3],
    held: Held,
    /// A pixel across the view, where the hand is, and one up.
    right: Vec3,
    up: Vec3,
}

/// The last clip made to fit: the body it was for, then the clip and what is decided about it.
#[derive(Default)]
struct Kept {
    body: Option<(Shape, Solid)>,
    clip: Option<(usize, ClipRules, Arc<Fitted>)>,
}

/// What a body's surface depends on; the colours of what is worn don't count.
type Shape = (Settings, Vec<(&'static str, String, Fit, Option<Cut>)>);

/// In `painting`, this and a slot is its pattern's other colour.
const SECOND: usize = 100;
/// The same of what stains it.
const STAINS: usize = 200;
/// And from here on those of what is worn on the head: a band, lenses.
const TRIMS: usize = 300;

/// What clothes get stained with: mud, dust, soot, grease, blood dried and fresh, moss, paint.
const FILTH: [[u8; 3]; 8] = [[78, 57, 38], [168, 146, 112], [30, 28, 27], [62, 52, 28], [74, 18, 14], [122, 12, 10], [74, 88, 40], [226, 224, 216]];

/// The Outfit tab's tile that shows every garment's colour.
const COLORS: &str = "colors";

/// Every control of how something sits, whoever cut it.
const SITS: [&str; 43] = ["crown", "brim", "curl", "taper", "pinch", "slouch", "tilt", "lean", "turn", "round", "thick", "tint", "size", "fit", "loose", "length", "raise", "sleeve", "waist", "rise", "leg", "pleats", "dip", "slit", "folds", "flow", "drape", "sole", "toe", "seams", "texture", "shine", "pattern_scale", "worn", "stain", "stain_size", "stain_place", "stain_wet", "ragged", "holes", "hole_size", "hole_place", "scatter"];

/// The least a control of how something sits goes to.
fn least(name: &str) -> f32 {
    Finish::NUMBERS.iter().find(|n| n.0 == name).map_or(-1.0, |n| n.2)
}

/// Whether what is in a slot can have sliders for how it sits: shoes when Wundur cuts them.
fn sits_in(slot: &str) -> bool {
    has_fit(slot) || slot == "shoes" || is_on_head(slot)
}

fn sits(wear: &Wear, slot: &str, name: &str) -> f32 {
    wear.sits(slot).iter().find(|s| s.0 == name).map_or(0.0, |s| s.2)
}

impl Kept {
    fn fit(&mut self, human: &Human, f: &Frame, clips: &Clips, clip: usize, rules: &ClipRules) -> Arc<Fitted> {
        let shape: Shape = (f.settings, f.wear.all().map(|w| (w.slot, w.id, w.fit, w.cut)).collect());
        if self.body.as_ref().is_none_or(|b| b.0 != shape) {
            *self = Kept { body: Some((shape, human.solid())), clip: None };
        }
        let solid = &self.body.as_ref().expect("just made").1;
        match &self.clip {
            Some((c, r, fitted)) if *c == clip && r == rules => fitted.clone(),
            _ => {
                let fitted = Arc::new(human.fit_on(solid, clips, clip, Some(rules)));
                self.clip = Some((clip, rules.clone(), fitted.clone()));
                fitted
            }
        }
    }
}

/// The sliders' width beside the body.
const PANEL: Pixels = px(290.);

/// Ahead of a camera, to its right, and up.
fn axes(c: &Camera) -> (Vec3, Vec3, Vec3) {
    let fwd = (c.target - c.eye).normalize_or(Vec3::NEG_Z);
    let right = fwd.cross(c.up).normalize_or(Vec3::X);
    (fwd, right, right.cross(fwd))
}

/// Whether a tab this wide has no room for the sliders beside the body (the side column at its
/// usual width hasn't).
fn is_narrow(tab: Pixels) -> bool {
    tab < PANEL + px(240.)
}

/// Hair colours people have, and a few they dye it, offered first.
const HAIR: [[u8; 3]; 12] = [
    [24, 20, 20],
    [45, 31, 24],
    [74, 48, 33],
    [110, 72, 46],
    [148, 104, 66],
    [190, 150, 98],
    [222, 194, 146],
    [140, 62, 30],
    [94, 30, 26],
    [150, 148, 146],
    [226, 224, 220],
    [52, 92, 150],
];

/// Eyes' colours to start from.
const IRIS: [[u8; 3]; 8] = [[58, 34, 20], [92, 58, 32], [128, 92, 48], [104, 110, 62], [78, 104, 78], [74, 106, 136], [116, 150, 178], [126, 134, 138]];

/// Colours for clothes to start from.
const CLOTH: [[u8; 3]; 12] = [
    [30, 30, 34],
    [92, 94, 98],
    [168, 168, 164],
    [240, 238, 232],
    [196, 172, 132],
    [104, 74, 50],
    [74, 84, 56],
    [34, 46, 84],
    [66, 104, 152],
    [44, 110, 100],
    [150, 36, 40],
    [206, 150, 52],
];

fn shown(c: Color) -> Hsla {
    let [r, g, b] = c.0.map(|x| x as f32 / 255.0);
    Rgba { r, g, b, a: 1.0 }.into()
}

fn chosen(c: Hsla) -> Color {
    let c = Rgba::from(c);
    Color([c.r, c.g, c.b].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8))
}

/// The look last chosen in a character's tab: at first, light that shows colours as they are. Those on
/// Google's model have their own, which starts with the light drawn faces look best in.
fn last_look(googles: bool, cx: &App) -> Look {
    let saved = cx.try_global::<crate::AppSettings>().and_then(|s| {
        let s = s.0.borrow();
        if googles { s.google_viewer.clone() } else { s.character_viewer.clone() }
    });
    saved.map_or(Look { floor: true, light: if googles { Rig::Front } else { Rig::Neutral }, ..Default::default() }, |l| look_of(&l))
}

pub struct CharacterView {
    pub path: PathBuf,
    focus: FocusHandle,
    doc: CharacterDoc,
    saved: CharacterDoc,
    /// Why the file couldn't be read: nothing is drawn or saved over it.
    failed: Option<String>,
    /// The name being typed for it, just after it was cloned.
    naming: Option<copies::Naming>,
    /// The looks and the cast beside it.
    world: world_look::Beside,
    sliders: Vec<Entity<SliderState>>,
    /// The colour of what is in each of `SLOTS`.
    colors: Vec<Entity<ColorPickerState>>,
    /// How what is in a slot sits: the slot, which of its controls (`Wear::sits`), and its slider.
    fits: Vec<(&'static str, &'static str, Entity<SliderState>)>,
    /// The other colour of what is in a slot, for those Wundur makes.
    seconds: Vec<(usize, Entity<ColorPickerState>)>,
    /// The few controls that matter most are shown, not the tabs with all of them.
    simple: bool,
    /// How much of their type there is.
    much: Entity<SliderState>,
    /// The tab of the panel shown.
    tab: Tab,
    /// The garment chosen in the Outfit tab (`COLORS`: every garment's colour).
    outfit: &'static str,
    /// Only what changed since the last save is shown.
    changed_only: bool,
    /// Search all controls: what is typed, and where.
    query: String,
    find: Entity<InputState>,
    /// The slot being given a colour: one step to undo, until its picker closes.
    painting: Option<usize>,
    /// The character before the drag going on.
    before: Option<CharacterDoc>,
    undo: Vec<CharacterDoc>,
    redo: Vec<CharacterDoc>,
    /// The character as an agent last changed or looked at it.
    agent_saw: Option<CharacterDoc>,
    /// What each of an agent's changes left: it can undo only those.
    agent_made: Vec<CharacterDoc>,
    ask: mpsc::Sender<Ask>,
    clips: Vec<(String, f32)>,
    /// The file of its own animations is being read.
    reading: bool,
    clip: Option<usize>,
    /// An animation to show (and where in it to stop) once they are read.
    wanted: Option<(String, Option<f32>)>,
    time: f32,
    playing: bool,
    scrub: Entity<SliderState>,
    /// How far the eyes are shut in the picture: to look at the blink a file has, and no part of
    /// the character.
    shut: f32,
    shutting: Entity<SliderState>,
    /// How far the mouth is open in the picture, looked at in the same way.
    open: f32,
    opening: Entity<SliderState>,
    /// How far into the made-up sentence it speaks, while it does (seconds).
    talk: Option<f32>,
    talker: Option<Task<()>>,
    /// Animations are made to fit the body (off: shown as they came, to compare).
    fit: bool,
    /// The last frame's.
    motion: Option<Motion>,
    grip: Option<Grip>,
    /// Matching a picture, and shaping by hand.
    matching: matching::State,
    inking: inking::State,
    wrinkles: wrinkling::State,
    faces: expressing::State,
    combs: combing::State,
    /// Faces to look at them with, of those on Google's model.
    google: google::State,
    /// Where the picture begins in the window.
    stage_at: Point<Pixels>,
    orbit: Option<Orbit>,
    /// Where the body is framed from, while `orbit` is none.
    from: (f32, f32),
    /// What is being looked at.
    part: Part,
    look: Look,
    frame: Option<Arc<RenderImage>>,
    size: (u32, u32),
    scale: f32,
    /// Too narrow for the sliders beside the body: they go under it.
    narrow: bool,
    drag: Option<(Point<Pixels>, bool)>,
    ms: f32,
    drawn: u64,
    triangles: usize,
    /// Standing, in metres.
    height: f32,
    /// Groups of sliders folded away.
    folded: Vec<&'static str>,
    /// How far down the panel is.
    scroll: ScrollHandle,
    note: Option<String>,
    /// Whether an export takes the animations along, the ready faces, and the shapes for face capture.
    with_clips: bool,
    with_faces: bool,
    with_capture: bool,
    /// A file is being written.
    exporting: bool,
    player: Option<Task<()>>,
    _draw: Task<()>,
    _subs: Vec<Subscription>,
}

/// How many times further off the camera is for a long lens.
const LONG: f32 = 8.0;

/// The drawing thread: it ends when the view (the only asker) is gone.
fn draw(asks: mpsc::Receiver<Ask>, answers: async_channel::Sender<Answer>) {
    let mut r = renderer();
    let mut someone: Option<Somebody> = None;
    let mut clips = Clips::built_in();
    let mut kept = Kept::default();
    let mut last: Option<(Scene, Camera, f32)> = None;
    // The same, with our own skin on: where places on a body are told by it.
    let mut own: Option<Scene> = None;
    let mut wrong: Vec<String> = vec![];
    while let Ok(first) = asks.recv() {
        let (mut newest, mut under, mut creased) = (None, None, None);
        for ask in std::iter::once(first).chain(asks.try_iter()) {
            if matches!(ask, Ask::Clips(_)) {
                kept.clip = None;
            }
            match ask {
                Ask::Frame(f) => newest = Some(*f),
                Ask::Under(x, y) => under = Some((x, y)),
                Ask::Crease(x, y) => creased = Some((x, y)),
                Ask::Clips(None) => {
                    clips = Clips::built_in();
                    newest = newest.map(|f: Frame| Frame { clip: None, ..f });
                }
                Ask::Clips(Some(path)) => {
                    let read = Clips::load(&path);
                    let said = read.as_ref().map(Clips::list).map_err(|e| format!("Couldn't use {}: {e}", path.display()));
                    // Those that come with Wundur are there whatever the file is.
                    clips = read.unwrap_or_else(|_| Clips::built_in());
                    // What was asked before names another file's animations.
                    newest = newest.map(|f: Frame| Frame { clip: None, ..f });
                    if answers.send_blocking(Answer::Clips(said)).is_err() {
                        return;
                    }
                }
            }
        }
        let ray = |camera: &Camera, aspect: f32, (x, y): (f32, f32)| {
            let (fwd, right, up) = axes(camera);
            let k = (camera.fov * 0.5).tan() * 2.0;
            (fwd + right * ((x - 0.5) * k * aspect) - up * ((y - 0.5) * k)).normalize()
        };
        if let Some(at) = creased {
            let line = last.as_ref().zip(someone.as_ref()).and_then(|((scene, camera, aspect), someone)| someone.human.crease_under(scene, camera.eye, ray(camera, *aspect, at)));
            if answers.send_blocking(Answer::Crease(line)).is_err() {
                return;
            }
        }
        if let Some(at) = under {
            let spot = last.as_ref().and_then(|(scene, camera, aspect)| tattoo::under(own.as_ref().unwrap_or(scene), camera.eye, ray(camera, *aspect, at)));
            if answers.send_blocking(Answer::Under(spot)).is_err() {
                return;
            }
        }
        let Some(f) = newest else { continue };
        let t = Instant::now();
        let someone = someone.get_or_insert_with(|| {
            Human::warm(f.settings, &f.wear);
            Somebody::new(f.settings)
        });
        someone.human.own_faces(&f.faces);
        someone.act(f.does.clone());
        if !(f.held && someone.draft(f.settings, &f.wear)) {
            wrong = someone.set(f.settings, &f.wear, &f.tattoos, &f.dir);
        }
        let human = &someone.human;
        let clip = f.clip.filter(|(i, _)| *i < clips.list().len()).map(|(i, t)| (&clips, i, t));
        let fitted = clip.zip(f.rules.as_ref()).map(|((c, i, _), rules)| kept.fit(human, &f, c, i, rules));
        let pose = |human: &Human| match (clip, &fitted) {
            (Some((c, i, t)), Some(fitted)) => human.pose_fitted(c, i, t, fitted),
            _ => human.pose(clip),
        };
        let scene = pose(human);
        // Only while tattoos are placed: it is another pose of the whole body.
        own = (someone.is_googles() && f.inks).then(|| someone.with_own_skin(pose));
        let human = &someone.human;
        let home = || Orbit::fit(&human.pose(None), f.from.0, f.from.1, f.width as f32 / f.height as f32);
        let orbit = f.orbit.unwrap_or_else(home);
        // The camera goes along with a body that walks off.
        let mut seen = orbit;
        if clip.is_some() {
            seen.target += f.part.moved(human, &scene);
        }
        let mut camera = seen.camera();
        if f.long {
            let wide = (camera.fov * 0.5).tan();
            camera.fov = 2.0 * (wide / LONG).atan();
            camera.eye = camera.target + (camera.eye - camera.target) * LONG;
        }
        let motion = clip.map(|(_, i, _)| Box::new(Motion { clip: i, fitted, held: human.held(&scene), camera }));
        let face = clip.is_none().then(|| Box::new(FaceAt { camera, handles: someone.handles(), pupils: human.pupils(), scalp: someone.scalp() }));
        let told = own.as_ref().unwrap_or(&scene);
        let mark = f.inked.and_then(|i| f.tattoos.get(i)?.spot()).map(|spot| {
            let at = spot.posed(told);
            let way = (at - camera.eye).normalize_or(Vec3::NEG_Z);
            let seen = tattoo::under(told, camera.eye, way).is_some_and(|s| s.posed(told).distance(at) < 0.01);
            Box::new(inking::Mark { at, camera, seen })
        });
        let crease = f.creased.and_then(|l| human.crease_at(&scene, l)).map(|at| Box::new(wrinkling::Mark { at, camera }));
        let mut img = r.render(&human.model, &scene, &camera, &FrameSpec { width: f.width, height: f.height, look: f.look, best: false });
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        // gpui keeps images as BGRA.
        for p in img.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(img)]));
        if answers.send_blocking(Answer::Frame { image, orbit, fitted: f.orbit.is_none().then_some(f.from), ms, triangles: someone.triangles(), height: human.height(), motion, face, mark, crease, wrong: wrong.clone() }).is_err() {
            return;
        }
        last = Some((scene, camera, f.width as f32 / f.height.max(1) as f32));
    }
}

impl CharacterView {
    pub fn new(path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (doc, failed) = match CharacterDoc::read(&path) {
            Ok(d) => (d, None),
            Err(e) => (CharacterDoc::default(), Some(e)),
        };
        let mut subs = vec![];
        let sliders = SLIDERS
            .iter()
            .map(|s| {
                let step = if matches!(s.id, "age" | "line_pattern" | "teeth_which") || s.id.ends_with("_hue") { 1.0 } else { 0.01 };
                let state = cx.new(|_| SliderState::new().min(s.min).max(s.max).step(step).default_value(doc.settings.get(s.id).unwrap_or(s.usual)));
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &SliderEvent, window, cx| match ev {
                    SliderEvent::Change(x) => v.slide(s.id, x.end(), window, cx),
                    SliderEvent::Release(x) => {
                        v.slide(s.id, x.end(), window, cx);
                        v.let_go(cx);
                    }
                }));
                state
            })
            .collect();
        let fits = (SLOTS.iter().map(|s| s.0).filter(|s| sits_in(s)).flat_map(|s| SITS.map(|n| (s, n))))
            .map(|(slot, name)| {
                let at = sits(&doc.wear, slot, name);
                let state = cx.new(|_| SliderState::new().min(least(name)).max(1.0).step(0.01).default_value(at));
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &SliderEvent, _, cx| match ev {
                    SliderEvent::Change(x) => v.refit(slot, name, x.end(), cx),
                    SliderEvent::Release(x) => {
                        v.refit(slot, name, x.end(), cx);
                        v.let_go(cx);
                    }
                }));
                (slot, name, state)
            })
            .collect();
        let colors = SLOTS
            .iter()
            .enumerate()
            .map(|(i, (slot, ..))| {
                let color = doc.wear.get(slot).and_then(|w| w.color).map(shown);
                let state = cx.new(|cx| {
                    let s = ColorPickerState::new(window, cx);
                    if let Some(c) = color { s.default_value(c) } else { s }
                });
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &ColorPickerEvent, window, cx| {
                    if let ColorPickerEvent::Change(Some(c)) = ev {
                        v.paint(i, Some(chosen(*c)), window, cx);
                    }
                }));
                subs.push(cx.observe(&state, move |v, state, cx| {
                    if v.painting == Some(i) && !state.read(cx).is_open() {
                        v.let_go(cx);
                    }
                }));
                state
            })
            .collect();
        let seconds = (SLOTS.iter().enumerate())
            .filter(|(_, s)| !is_under(s.0) && wundur_human::wear::items().iter().any(|i| i.slot == s.0 && i.is_cut()))
            .flat_map(|(i, s)| [Some(SECOND + i), Some(STAINS + i), is_on_head(s.0).then_some(TRIMS + i)].into_iter().flatten())
            .map(|i| {
                let state = cx.new(|cx| ColorPickerState::new(window, cx));
                subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &ColorPickerEvent, window, cx| {
                    if let ColorPickerEvent::Change(Some(c)) = ev {
                        v.paint_second(i, chosen(*c), window, cx);
                    }
                }));
                subs.push(cx.observe(&state, move |v, state, cx| {
                    if v.painting == Some(i) && !state.read(cx).is_open() {
                        v.let_go(cx);
                    }
                }));
                (i, state)
            })
            .collect();
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Search all controls  /"));
        subs.push(cx.subscribe_in(&find, window, |v, input, ev: &InputEvent, _, cx| {
            if let InputEvent::Change = ev {
                v.query = input.read(cx).value().to_string();
                v.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        }));
        let scrub = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.001).default_value(0.));
        subs.push(cx.subscribe_in(&scrub, window, |v, _, ev: &SliderEvent, _, cx| {
            let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
            v.pause(cx);
            v.time = x.end() * v.clip_len();
            v.request(cx);
        }));
        let much = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(doc.kind.as_ref().map_or(1.0, |k| k.much)));
        subs.push(cx.subscribe_in(&much, window, |v, _, ev: &SliderEvent, window, cx| match ev {
            SliderEvent::Change(x) => v.have_much(x.end(), window, cx),
            SliderEvent::Release(x) => {
                v.have_much(x.end(), window, cx);
                v.let_go(cx);
            }
        }));
        let shutting = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(0.));
        subs.push(cx.subscribe_in(&shutting, window, |v, _, ev: &SliderEvent, _, cx| {
            let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
            v.shut_eyes(x.end(), cx);
        }));
        let opening = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(0.));
        subs.push(cx.subscribe_in(&opening, window, |v, _, ev: &SliderEvent, _, cx| {
            let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
            v.open_mouth(x.end(), cx);
        }));
        let matching = matching::State::new(&mut subs, window, cx);
        let inking = inking::State::new(&mut subs, window, cx);
        let wrinkles = wrinkling::State::new(&mut subs, window, cx);
        let faces = expressing::State::new(&mut subs, window, cx);
        let combs = combing::State::new(&mut subs, cx);
        let google = google::State::new(&mut subs, window, cx);
        let googles = doc.settings.is_googles();
        let (ask, asks) = mpsc::channel();
        let (answer, answers) = async_channel::unbounded();
        // Not in tests: gpui's test scheduler refuses to be woken from another thread. `draw`
        // has a test of its own.
        if !cfg!(test) {
            std::thread::Builder::new().name("character-view".into()).spawn(move || draw(asks, answer)).ok();
        }
        let _draw = cx.spawn_in(window, async move |this, cx| {
            while let Ok(a) = answers.recv().await {
                if this.update_in(cx, |v, window, cx| v.answered(a, window, cx)).is_err() {
                    break;
                }
            }
        });
        let mut v = Self {
            focus: cx.focus_handle(),
            saved: doc.clone(),
            doc,
            failed,
            naming: None,
            world: Default::default(),
            sliders,
            colors,
            fits,
            seconds,
            simple: !cx.try_global::<crate::AppSettings>().is_some_and(|s| s.0.borrow().character_advanced),
            much,
            tab: Tab::Body,
            outfit: "top",
            changed_only: false,
            query: String::new(),
            find,
            painting: None,
            scroll: ScrollHandle::new(),
            before: None,
            undo: vec![],
            redo: vec![],
            agent_saw: None,
            agent_made: vec![],
            ask,
            clips: Clips::built_in().list(),
            reading: false,
            clip: None,
            wanted: None,
            time: 0.0,
            playing: false,
            scrub,
            shut: 0.0,
            shutting,
            open: 0.0,
            opening,
            talk: None,
            talker: None,
            fit: true,
            motion: None,
            grip: None,
            matching,
            inking,
            wrinkles,
            faces,
            combs,
            google,
            stage_at: Point::default(),
            orbit: None,
            from: HOME,
            part: Part::Body,
            look: last_look(googles, cx),
            frame: None,
            size: (0, 0),
            narrow: false,
            scale: 1.0,
            drag: None,
            ms: 0.0,
            drawn: 0,
            triangles: 0,
            height: 1.65,
            folded: SECTIONS.iter().filter(|s| s.folded).map(|s| s.title).chain([matching::SHAPE, simple::BESIDES, wrinkling::WRINKLES, expressing::FACES, google::MUSCLES]).collect(),
            note: None,
            with_clips: true,
            with_faces: true,
            with_capture: false,
            exporting: false,
            player: None,
            _draw,
            _subs: subs,
            path,
        };
        if v.doc.picture.is_none() {
            v.folded.push(matching::MATCH);
        }
        v.load_picture(cx);
        v.read_clips();
        v.show_colors(None, window, cx);
        v.show_inks(window, cx);
        v
    }

    fn dir(&self) -> PathBuf {
        self.path.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    fn dirty(&self) -> bool {
        self.doc != self.saved
    }

    fn read_clips(&mut self) {
        let file = self.doc.clips_path(&self.dir());
        self.reading = file.is_some();
        let _ = self.ask.send(Ask::Clips(file));
    }

    // ------------------------------------------------------------------ changes

    /// A slider moved: one step to undo from when it is picked up to when it is let go.
    fn slide(&mut self, id: &str, value: f32, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.doc.clone();
        if !self.doc.settings.set(id, value) || self.doc == now {
            return;
        }
        // A ready-made body is a man's or a woman's.
        if id == "masculine" {
            self.doc.settings = bodies::follow(&now.settings, self.doc.settings);
            for (s, state) in SLIDERS.iter().zip(&self.sliders).filter(|s| s.0.id != id && self.doc.settings.of(s.0.id) != now.settings.of(s.0.id)) {
                let at = self.doc.settings.of(s.id);
                state.update(cx, |x, cx| x.set_value(at, window, cx));
            }
        }
        self.before.get_or_insert(now);
        self.note = None;
        self.request(cx);
        cx.notify();
    }

    /// What is in a slot sits another way.
    fn refit(&mut self, slot: &str, name: &str, value: f32, cx: &mut Context<Self>) {
        let now = self.doc.clone();
        self.doc.wear.sit(slot, name, value);
        if self.doc == now {
            return;
        }
        self.before.get_or_insert(now);
        self.note = None;
        self.request(cx);
        cx.notify();
    }

    /// The top, or a dress, gets another opening.
    fn neck(&mut self, neck: Neck, window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        let Some((slot, cut)) = ["top", "whole"].iter().find_map(|s| { let w = doc.wear.get(s)?; Some((*s, w.cut.filter(|_| Cut::has_neck(&w.id))?)) }) else { return };
        doc.wear.recut(slot, Cut { neck, ..cut });
        self.note = None;
        self.change(doc, window, cx);
    }

    /// What closes the front of something Wundur cut.
    fn front(&mut self, slot: &str, front: Front, window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        let Some(cut) = doc.wear.get(slot).and_then(|w| w.cut) else { return };
        doc.wear.recut(slot, Cut { front, ..cut });
        self.note = None;
        self.change(doc, window, cx);
    }

    /// What Wundur cut in a slot gets a collar, cuffs and so on, or loses it.
    fn switch(&mut self, slot: &str, name: &str, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        let Some(mut cut) = doc.wear.get(slot).and_then(|w| w.cut) else { return };
        cut.switch(name, on);
        doc.wear.recut(slot, cut);
        self.note = None;
        self.change(doc, window, cx);
    }

    /// What Wundur made in a slot is made of something else.
    fn refinish(&mut self, slot: &str, change: impl FnOnce(&mut Finish), window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        let Some(mut f) = doc.wear.get(slot).and_then(|w| w.finish) else { return };
        change(&mut f);
        doc.wear.refinish(slot, f);
        self.note = None;
        self.change(doc, window, cx);
    }

    /// A pattern's other colour or a stain's, being chosen (`which`: as in `painting`).
    fn paint_second(&mut self, which: usize, color: Color, window: &mut Window, cx: &mut Context<Self>) {
        let name = SLOTS[which % 100].0;
        let Some(mut f) = self.doc.wear.get(name).and_then(|w| w.finish) else { return };
        let of = match which {
            w if w >= TRIMS => &mut f.trim,
            w if w >= STAINS => &mut f.stain_color,
            _ => &mut f.second,
        };
        if of.replace(color) == Some(color) {
            return;
        }
        self.painting = Some(which);
        self.before.get_or_insert(self.doc.clone());
        self.doc.wear.refinish(name, f);
        self.note = None;
        self.show_colors(Some(which), window, cx);
        self.request(cx);
        cx.notify();
    }

    /// The fit's sliders show the character's.
    fn show_fits(&self, window: &mut Window, cx: &mut Context<Self>) {
        for (slot, name, state) in &self.fits {
            let value = sits(&self.doc.wear, slot, name);
            state.update(cx, |x, cx| x.set_value(value, window, cx));
        }
    }

    /// What is in a slot gets another colour (None: those it was made in).
    fn paint(&mut self, slot: usize, color: Option<Color>, window: &mut Window, cx: &mut Context<Self>) {
        let name = SLOTS[slot].0;
        if self.doc.wear.get(name).is_none_or(|w| w.color == color) {
            return;
        }
        self.painting = Some(slot);
        self.before.get_or_insert(self.doc.clone());
        self.doc.wear.paint(name, color);
        self.note = None;
        self.show_colors(Some(slot), window, cx);
        self.request(cx);
        cx.notify();
    }

    /// Put something else (None: nothing) in a slot.
    fn put_on(&mut self, slot: &str, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        doc.wear.put(slot, id);
        self.note = None;
        self.change(doc, window, cx);
    }

    /// What is in a slot goes back to the colours it was made in.
    fn uncolor(&mut self, slot: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        self.paint(slot, None, window, cx);
        self.let_go(cx);
    }

    /// The credits a game with this character in must give, on the clipboard.
    fn copy_credits(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(credit_lines(credits(&self.doc.wear))));
        self.note = Some("Copied the credits.".into());
        cx.notify();
    }

    /// The pickers show the character's colours (`but`: the one being used already does).
    fn show_colors(&self, but: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        for (i, state) in self.colors.iter().enumerate().filter(|x| Some(x.0) != but) {
            let Some(c) = self.doc.wear.get(SLOTS[i].0).and_then(|w| w.color) else { continue };
            if state.read(cx).value().map(chosen) != Some(c) {
                state.update(cx, |s, cx| s.set_value(shown(c), window, cx));
            }
        }
        for (i, state) in self.seconds.iter().filter(|x| Some(x.0) != but) {
            let Some(w) = self.doc.wear.get(SLOTS[*i % 100].0) else { continue };
            let Some(f) = w.finish else { continue };
            let c = match *i {
                i if i >= TRIMS => f.trim.unwrap_or_else(|| w.shade()),
                i if i >= STAINS => f.stain_color.unwrap_or(fabric::STAIN),
                _ => fabric::second(&f, w.shade()),
            };
            if state.read(cx).value().map(chosen) != Some(c) {
                state.update(cx, |s, cx| s.set_value(shown(c), window, cx));
            }
        }
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        self.painting = None;
        if let Some(b) = self.before.take()
            && b != self.doc
        {
            self.undo.push(b);
            self.redo.clear();
            // While it was dragged, only nearly so.
            if self.is_googles() {
                self.request(cx);
            }
        }
        cx.notify();
    }

    fn show(&mut self, doc: CharacterDoc, window: &mut Window, cx: &mut Context<Self>) -> CharacterDoc {
        let old = std::mem::replace(&mut self.doc, doc);
        for (s, state) in SLIDERS.iter().zip(&self.sliders) {
            let value = self.doc.settings.get(s.id).unwrap_or(s.usual);
            state.update(cx, |x, cx| x.set_value(value, window, cx));
        }
        let much = self.doc.kind.as_ref().map_or(1.0, |k| k.much);
        self.much.update(cx, |x, cx| x.set_value(much, window, cx));
        self.show_colors(None, window, cx);
        self.show_fits(window, cx);
        self.show_shape(window, cx);
        self.show_inks(window, cx);
        self.show_creases(window, cx);
        self.show_faces(window, cx);
        if self.is_googles() && self.doc.faces != old.faces {
            self.show_mood(window, cx);
        }
        if self.doc.picture.is_some() && old.picture.is_none() {
            self.folded.retain(|g| *g != matching::MATCH);
        }
        self.load_picture(cx);
        if self.doc.clips != old.clips {
            (self.clips, self.clip) = (Clips::built_in().list(), None);
            self.pause(cx);
            self.read_clips();
        }
        self.request(cx);
        cx.notify();
        old
    }

    fn change(&mut self, doc: CharacterDoc, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        if doc != self.doc {
            let old = self.show(doc, window, cx);
            self.undo.push(old);
            self.redo.clear();
        }
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        if let Some(d) = self.undo.pop() {
            let old = self.show(d, window, cx);
            self.redo.push(old);
        }
    }

    fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        if let Some(d) = self.redo.pop() {
            let old = self.show(d, window, cx);
            self.undo.push(old);
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.failed.is_some() {
            return;
        }
        self.note = Some(match self.doc.write(&self.path) {
            Ok(()) => {
                self.saved = self.doc.clone();
                "Saved.".into()
            }
            Err(e) => format!("Couldn't save: {e}"),
        });
        cx.notify();
    }

    /// Ask where, and write the character as a GLB of at most `triangles`.
    fn pick_export(&mut self, triangles: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let to = crate::character_tools::export_path(&self.path);
        let name = to.file_name().map(|n| n.to_string_lossy().to_string());
        let picked = cx.prompt_for_new_path(to.parent().unwrap_or(Path::new(".")), name.as_deref());
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(to))) = picked.await else { return };
            let _ = this.update(cx, |v, cx| v.export(to, triangles, cx));
        })
        .detach();
    }

    fn export(&mut self, to: PathBuf, triangles: Option<usize>, cx: &mut Context<Self>) {
        if self.exporting || self.failed.is_some() {
            return;
        }
        self.exporting = true;
        self.note = Some("Exporting…".into());
        cx.notify();
        let (doc, dir, own, with_clips) = (self.doc.clone(), self.dir(), self.doc.clips_path(&self.dir()), self.with_clips);
        // The shapes of face capture are only there on our own model.
        let (faces, capture) = (if self.with_faces { None } else { Some(vec![]) }, self.with_capture && !self.is_googles());
        let to = if to.extension().is_some_and(|e| e.eq_ignore_ascii_case("glb")) { to } else { PathBuf::from(format!("{}.glb", to.display())) };
        let work = cx.background_spawn(async move {
            let clips = own.map_or(Ok(Clips::built_in()), |f| Clips::load(&f).map_err(|e| format!("couldn't use {}: {e}", f.display())))?;
            let (mut someone, _) = crate::character_tools::dressed(&doc, &dir);
            let chosen = if with_clips { (0..clips.list().len()).collect() } else { vec![] };
            wundur_gnm::export::write(&doc, &mut someone, &clips, &to, &export::Options { triangles, texture: 2048, clips: chosen, fit: true, speech: true, faces, capture, hair: false, helpers: true }).map(|e| (to, e))
        });
        cx.spawn(async move |this, cx| {
            let done: Result<_, String> = work.await;
            let _ = this.update(cx, |v, cx| {
                v.exporting = false;
                v.note = Some(match done {
                    Ok((to, e)) => {
                        cx.emit(CharacterEvent::Exported(to.clone()));
                        let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        let credits = if e.files.len() > 1 { ", with the credits its game must give beside it" } else { "" };
                        let motion = if e.animations > 0 { format!(", {} animations fitted to the body", e.animations) } else { String::new() };
                        format!("Exported {name}: {:.1} MB, {} triangles{credits}{motion}", e.bytes as f32 / 1e6, e.meshes.iter().map(|m| m.1).sum::<usize>())
                    }
                    Err(e) => format!("Couldn't export: {e}"),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn use_clips(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let given = path.strip_prefix(self.dir()).map(Path::to_path_buf).unwrap_or(path);
        self.note = None;
        self.change(CharacterDoc { clips: Some(given.to_string_lossy().into()), ..self.doc.clone() }, window, cx);
    }

    fn pick_clips(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Use".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(p) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |v, window, cx| v.use_clips(p, window, cx));
        })
        .detach();
    }

    // ------------------------------------------------------------------ playing

    fn clip_len(&self) -> f32 {
        self.clip.and_then(|c| self.clips.get(c)).map_or(0.0, |c| c.1.max(1e-3))
    }

    fn choose(&mut self, clip: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.clip = clip;
        self.time = 0.0;
        self.scrub.update(cx, |s, cx| s.set_value(0.0, window, cx));
        if clip.is_some() { self.play(window, cx) } else { self.pause(cx) }
        self.request(cx);
    }

    fn play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.clip.is_none() {
            return;
        }
        self.playing = true;
        let mut last = Instant::now();
        self.player = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let dt = last.elapsed().as_secs_f32();
                last = Instant::now();
                let go = this.update_in(cx, |v, window, cx| {
                    let len = v.clip_len();
                    if !v.playing || len == 0.0 {
                        return false;
                    }
                    v.time = (v.time + dt).rem_euclid(len);
                    let at = v.time / len;
                    v.scrub.update(cx, |s, cx| s.set_value(at, window, cx));
                    v.request(cx);
                    cx.notify();
                    true
                });
                if !go.unwrap_or(false) {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn pause(&mut self, cx: &mut Context<Self>) {
        self.playing = false;
        self.player = None;
        cx.notify();
    }

    // ------------------------------------------------------------------ fitting animations

    fn clip_name(&self) -> Option<&str> {
        self.clip.and_then(|c| self.clips.get(c)).map(|c| c.0.as_str())
    }

    /// What is decided about the animation playing.
    fn rules(&self) -> ClipRules {
        self.clip_name().and_then(|c| self.doc.motion.get(c)).cloned().unwrap_or_default()
    }

    /// How the animation playing was made to fit, once a frame of it is drawn.
    fn fitted(&self) -> Option<&Fitted> {
        self.motion.as_ref().filter(|m| Some(m.clip) == self.clip).and_then(|m| m.fitted.as_deref())
    }

    fn decide(&mut self, change: impl FnOnce(&mut ClipRules), window: &mut Window, cx: &mut Context<Self>) {
        let Some(clip) = self.clip_name().map(str::to_string) else { return };
        let mut doc = self.doc.clone();
        doc.motion_of(&clip, change);
        self.fit = true;
        self.note = None;
        self.change(doc, window, cx);
    }

    /// What a hand touches: `None`, as the animation means it; `Some(None)`, nothing.
    fn set_touch(&mut self, side: usize, to: Option<Option<String>>, window: &mut Window, cx: &mut Context<Self>) {
        self.decide(
            |r| {
                match to {
                    Some(to) => r.touch.insert(HANDS[side].into(), to),
                    None => r.touch.remove(HANDS[side]),
                };
            },
            window,
            cx,
        );
    }

    pub fn set_fit(&mut self, on: bool, cx: &mut Context<Self>) {
        self.fit = on;
        self.grip = None;
        self.request(cx);
        cx.notify();
    }

    /// Where a hand is in the view, from its top left; only while it can be taken hold of.
    fn hand_at(&self, side: usize) -> Option<Point<Pixels>> {
        let m = self.motion.as_ref().filter(|m| Some(m.clip) == self.clip && m.fitted.is_some() && !self.playing)?;
        let (w, h) = self.view_size();
        on_view(&m.camera, m.held.hands[side], (w, h)).filter(|p| (px(0.)..px(w)).contains(&p.x) && (px(0.)..px(h)).contains(&p.y))
    }

    fn take(&mut self, side: usize, from: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(m) = self.motion.as_ref().filter(|m| m.fitted.is_some()) else { return };
        let (fwd, right, up) = axes(&m.camera);
        let deep = (m.held.hands[side] - m.camera.eye).dot(fwd);
        let dot = 2.0 * deep * (m.camera.fov * 0.5).tan() / (self.size.1 as f32 / self.scale.max(0.1)).max(1.0);
        self.grip = Some(Grip { side, from, was: self.rules().moved(HANDS[side]), held: m.held, right: right * dot, up: up * dot });
        cx.notify();
    }

    /// The hand held goes along with the pointer, in the whole animation.
    fn drag_hand(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(g), Some(clip)) = (&self.grip, self.clip_name().map(str::to_string)) else { return };
        let side = g.side;
        let by = g.right * ((to.x - g.from.x) / px(1.0)) - g.up * ((to.y - g.from.y) / px(1.0));
        let by = g.held.shift(side, by);
        let to = std::array::from_fn(|i| g.was[i] + by[i]);
        let now = self.doc.clone();
        self.doc.motion_of(&clip, |r| r.set_moved(HANDS[side], to));
        if self.doc == now {
            return;
        }
        self.before.get_or_insert(now);
        self.note = contact::touches(&clip, Some(&self.rules()))[side].map(|(place, _)| format!("This hand stays on the {}. To lift it off, choose \"Touches nothing\" for it under Animation", PLACES[place]));
        self.request(cx);
        cx.notify();
    }

    fn let_go_hand(&mut self, cx: &mut Context<Self>) {
        if self.grip.take().is_some() {
            self.let_go(cx);
        }
    }

    // ------------------------------------------------------------------ drawing

    fn shut_eyes(&mut self, much: f32, cx: &mut Context<Self>) {
        self.shut = much.clamp(0.0, 1.0);
        self.request(cx);
        cx.notify();
    }

    /// Opens the mouth by hand, which ends the talking.
    fn open_mouth(&mut self, much: f32, cx: &mut Context<Self>) {
        (self.open, self.talk, self.talker) = (much.clamp(0.0, 1.0), None, None);
        self.request(cx);
        cx.notify();
    }

    /// Has them speak a made-up sentence, over and over, or stop. An animation may play meanwhile.
    fn set_talk(&mut self, on: bool, cx: &mut Context<Self>) {
        self.talk = on.then_some(0.0);
        self.talker = on.then(|| {
            let mut last = Instant::now();
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(16)).await;
                    let dt = last.elapsed().as_secs_f32();
                    last = Instant::now();
                    let go = this.update(cx, |v, cx| {
                        let Some(t) = &mut v.talk else { return false };
                        *t = (*t + dt).rem_euclid(mouth::SENTENCE);
                        v.request(cx);
                        true
                    });
                    if !go.unwrap_or(false) {
                        break;
                    }
                }
            })
        });
        self.request(cx);
        cx.notify();
    }

    /// The shapes the mouth has on in the picture.
    fn saying(&self) -> Vec<(&'static str, f32)> {
        match self.talk {
            Some(t) => mouth::speaking(t),
            None if self.open > 0.0 => vec![(mouth::OPEN, self.open)],
            None => vec![],
        }
    }

    fn request(&mut self, _: &mut Context<Self>) {
        let (width, height) = self.size;
        if width < 2 || height < 2 || self.failed.is_some() {
            return;
        }
        let _ = self.ask.send(Ask::Frame(Box::new(Frame { settings: self.doc.settings, wear: self.doc.wear.clone(), tattoos: self.doc.tattoos.clone(), dir: self.dir(), inked: self.inking.picked.filter(|_| self.inking()), creased: self.wrinkles.picked.filter(|_| self.wrinkling()), inks: self.inking(), clip: self.clip.map(|c| (c, self.time)), does: self.does(), held: self.before.is_some(), faces: self.doc.faces.clone(), rules: self.fit.then(|| self.rules()), orbit: self.orbit, from: self.from, long: self.beside(), part: self.part, look: self.look, width, height })));
    }

    fn answered(&mut self, a: Answer, window: &mut Window, cx: &mut Context<Self>) {
        match a {
            Answer::Frame { image, orbit, fitted, ms, triangles, height, motion, face, mark, crease, wrong } => {
                self.wrinkles.mark = crease;
                self.motion = motion.map(|m| *m);
                self.matching.face = face;
                self.combed();
                (self.inking.mark, self.inking.wrong) = (mark, wrong);
                if let Some(old) = self.frame.replace(image) {
                    // Its pixels leave the GPU's image atlas: this window's too, which gpui
                    // passes over while it is being updated unless it is given.
                    cx.drop_image(old, Some(window));
                }
                // The camera keeps its framing as the body grows or shrinks.
                let grew = height / self.height;
                match self.orbit.as_mut() {
                    Some(o) if (grew - 1.0).abs() > 1e-4 => {
                        o.target.y *= grew;
                        o.distance *= grew;
                        self.request(cx);
                    }
                    Some(_) => {}
                    // Not from a frame asked for before the camera was turned.
                    None if fitted == Some(self.from) => self.orbit = Some(orbit),
                    None => {}
                }
                (self.ms, self.triangles, self.height) = (ms, triangles, height);
                self.drawn += 1;
            }
            Answer::Under(spot) => self.ink_under(spot, window, cx),
            Answer::Crease(line) => {
                if line.is_some() {
                    self.pick_crease(line, window, cx);
                }
            }
            Answer::Clips(Ok(list)) => {
                self.reading = false;
                self.clips = list;
                if let Some((name, time)) = self.wanted.take() {
                    if let Err(e) = self.play_named(&name, time, window, cx) {
                        self.note = Some(e);
                    }
                    return cx.notify();
                }
                let walk = self.clips.iter().position(|c| c.0.to_lowercase().contains("walk")).unwrap_or(0);
                self.choose(Some(walk), window, cx);
            }
            Answer::Clips(Err(e)) => {
                (self.clips, self.clip, self.wanted, self.reading) = (Clips::built_in().list(), None, None, false);
                self.pause(cx);
                self.note = Some(e);
            }
        }
        cx.notify();
    }

    fn resized(&mut self, size: (u32, u32), scale: f32, cx: &mut Context<Self>) {
        if (self.size, self.scale) != (size, scale) {
            (self.size, self.scale) = (size, scale);
            self.request(cx);
        }
    }

    fn look_from(&mut self, yaw: f32, pitch: f32, close: bool, cx: &mut Context<Self>) {
        self.look_at(if close { Part::Face } else { Part::Body }, yaw, pitch, cx);
    }

    /// Light them another way, here only.
    pub fn light(&mut self, light: Rig, cx: &mut Context<Self>) {
        self.look.light = light;
        self.request(cx);
        cx.notify();
    }

    /// The person's choice of look: the next tab opens with it.
    fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        self.look = look;
        if let Some(settings) = cx.try_global::<crate::AppSettings>().map(|s| s.0.clone()) {
            let saved = Some(saved_look(look));
            if self.is_googles() { settings.borrow_mut().google_viewer = saved } else { settings.borrow_mut().character_viewer = saved }
            let _ = settings.borrow().save();
        }
        self.request(cx);
        cx.notify();
    }

    /// Look at a part of them from an angle (0 is from the front, 90 from their left).
    pub fn look_at(&mut self, part: Part, yaw: f32, pitch: f32, cx: &mut Context<Self>) {
        (self.part, self.from) = (part, (yaw, pitch));
        // On a body whose height the sliders set: from the last frame's.
        self.orbit = part.orbit(self.height, yaw, pitch);
        self.request(cx);
    }

    // ------------------------------------------------------------------ the agent's

    pub fn doc(&self) -> &CharacterDoc {
        &self.doc
    }

    pub fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// What the person is looking at.
    pub fn panel_view(&self) -> Seen {
        let clip = self.clip.and_then(|c| self.clips.get(c)).map(|c| (c.0.clone(), self.time));
        // The face they are to have on, not how far it is by now.
        let does = Does { moves: self.google.to_be(), looks: self.faces.worn().to_vec(), ..self.does() };
        Seen { orbit: self.orbit, face: self.part == Part::Face, clip, does, fit: self.fit, look: self.look, size: self.size }
    }

    pub fn agent_saw(&self) -> Option<&CharacterDoc> {
        self.agent_saw.as_ref()
    }

    pub fn seen_by_agent(&mut self) {
        self.agent_saw = Some(self.doc.clone());
    }

    /// An agent's change: shown at once, one step to undo, and saved.
    pub fn agent_change(&mut self, doc: CharacterDoc, what: Vec<String>, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let before = self.undo.len() + usize::from(self.before.is_some());
        self.change(doc, window, cx);
        if self.undo.len() > before {
            self.agent_made.push(self.doc.clone());
        }
        self.agent_saved(cx)?;
        self.note = (!what.is_empty()).then(|| format!("The agent changed {}", what.join(", ")));
        Ok(())
    }

    /// Undo an agent's last change. Whether there was one, with nothing of the person's since.
    pub fn agent_undo(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<bool, String> {
        self.let_go(cx);
        if self.undo.is_empty() || self.agent_made.last() != Some(&self.doc) {
            return Ok(false);
        }
        self.agent_made.pop();
        self.undo(window, cx);
        self.agent_saved(cx)?;
        self.note = Some("The agent undid the last change".into());
        Ok(true)
    }

    fn agent_saved(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        self.save(cx);
        if self.dirty() { Err(self.note.clone().unwrap_or_default()) } else { Ok(()) }
    }

    /// Play an animation, or stop at `time` in it. While they are being read it waits.
    pub fn play_named(&mut self, name: &str, time: Option<f32>, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        if name.eq_ignore_ascii_case("none") {
            self.choose(None, window, cx);
            return Ok(());
        }
        if self.reading {
            self.wanted = Some((name.into(), time));
            return Ok(());
        }
        let i = find_clip(&self.clips, name)?;
        self.choose(Some(i), window, cx);
        if let Some(t) = time {
            self.stop_at(t, window, cx);
        }
        Ok(())
    }

    fn stop_at(&mut self, time: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.pause(cx);
        self.time = time.clamp(0.0, self.clip_len());
        let at = self.time / self.clip_len().max(1e-3);
        self.scrub.update(cx, |s, cx| s.set_value(at, window, cx));
        self.request(cx);
    }

    /// Take what something else wrote to the file: a step to undo, so what was here and not
    /// saved isn't lost. A file that can't be read (half written, say) changes nothing.
    pub fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(disk) = CharacterDoc::read(&self.path) else { return };
        if self.failed.take().is_none() && disk == self.saved {
            return;
        }
        let unsaved = self.dirty() && self.doc != disk;
        self.saved = disk.clone();
        self.change(disk, window, cx);
        self.note = Some(if unsaved { "The file was changed: undo brings back what you hadn't saved" } else { "The file was changed" }.into());
        cx.notify();
    }

    /// Tests and scripting (the control channel's `character …`): `set <slider> <value>`,
    /// `drag <slider> <value>` (without letting go), `wear <slot> <id>|none`, `has <slot> collar|cuff|tucked|open|hood|pockets|cargo|laces on|off`,
    /// `neck crew|scoop|v|high`, `front <slot> plain|zip|buttons`,
    /// `paint <slot> <#rrggbb>|none`, `fabric <slot> <name>`, `pattern <slot> <name>`,
    /// `second <slot> <#rrggbb>` (the pattern's other colour), `colors <slot>` (open or close its picker), `credits`,
    /// `scroll <px>` (the panel), `clips <path>`, `clip <name>|rest`,
    /// `play`, `pause`, `time <seconds>`, `adapt on|off`, `touch left|right <place>|nothing|auto`,
    /// `hold left|right <x> <y>`, `flags`, `view <yaw> <pitch>`, `face`, `body`, `undo`,
    /// `redo`, `save`, `state`; `picture <path>|none`, `mark <name> <x> <y>|none`,
    /// `match <mm by hand>`, `over on|off`, `handles on|off`, `shape <handle> <out> <up> <forward>`,
    /// `pull <handle> <px right> <px down>`; `ink …` (tattoos: see `ink_command`), `look …` (see `look_command`);
    /// `mood …` (faces: see `mood_command`, and `google_mood` for one on Google's model); `simple on|off`, `type …`,
    /// `much`, `another`, `draw` (see `simple_command`); `google` (a copy on Google's model).
    pub fn command(&mut self, line: &str, window: &mut Window, cx: &mut Context<Self>) -> String {
        let (cmd, arg) = line.trim().split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((line.trim(), ""));
        let two = arg.split_once(' ').unwrap_or((arg, ""));
        match cmd {
            "set" | "drag" => {
                let (Some(i), Ok(value)) = (SLIDERS.iter().position(|s| s.id == two.0), two.1.trim().parse::<f32>()) else { return format!("no slider or value in {arg}") };
                self.sliders[i].update(cx, |s, cx| s.set_value(value, window, cx));
                self.slide(two.0, value, window, cx);
                if cmd == "set" {
                    self.let_go(cx);
                }
            }
            "fit" => {
                let (name, value) = two.1.trim().split_once(' ').unwrap_or_default();
                let Some(f) = self.fits.iter().find(|f| f.0 == two.0 && f.1 == name) else { return format!("no fit {arg}") };
                let value = value.parse().unwrap_or(0.0);
                f.2.clone().update(cx, |s, cx| s.set_value(value, window, cx));
                self.refit(two.0, name, value, cx);
                self.let_go(cx);
            }
            "shut" => {
                let Ok(much) = arg.parse::<f32>() else { return format!("no number in {arg}") };
                self.shutting.update(cx, |s, cx| s.set_value(much, window, cx));
                self.shut_eyes(much, cx);
            }
            "open" => {
                let Ok(much) = arg.parse::<f32>() else { return format!("no number in {arg}") };
                self.opening.update(cx, |s, cx| s.set_value(much, window, cx));
                self.open_mouth(much, cx);
            }
            "talk" => self.set_talk(arg != "off", cx),
            "mood" => {
                if let Err(e) = if self.is_googles() { self.google_mood(arg, window, cx) } else { self.mood_command(arg, window, cx) } {
                    return e;
                }
            }
            "google" => return self.copy_to_google(cx).map_or("not copied".into(), |p| p.display().to_string()),
            "neck" => match Neck::parse(arg) {
                Some(n) => self.neck(n, window, cx),
                None => return format!("no neck {arg}"),
            },
            "front" => match Front::parse(two.1) {
                Some(f) => self.front(two.0, f, window, cx),
                None => return format!("no front {arg}"),
            },
            "has" => {
                let (name, on) = two.1.trim().split_once(' ').unwrap_or_default();
                let known = self.doc.wear.get(two.0).is_some_and(|w| Cut::switches(&w.id).iter().any(|s| s.0 == name));
                if !known || !matches!(on, "on" | "off") {
                    return format!("nothing like {arg}");
                }
                self.switch(two.0, name, on == "on", window, cx);
            }
            "fabric" | "pattern" | "second" | "stained" => {
                let what = two.1.trim();
                match cmd {
                    "fabric" => match Fabric::parse(what) {
                        Some(m) => self.refinish(two.0, |f| f.material = m, window, cx),
                        None => return format!("no fabric {what}"),
                    },
                    "pattern" => match Pattern::parse(what) {
                        Some(p) => self.refinish(two.0, |f| f.pattern = p, window, cx),
                        None => return format!("no pattern {what}"),
                    },
                    _ => match Color::parse(what) {
                        Some(c) => self.refinish(two.0, |f| *if cmd == "stained" { &mut f.stain_color } else { &mut f.second } = Some(c), window, cx),
                        None => return format!("no colour {what}"),
                    },
                }
            }
            "fitting" | "outfit" => self.choose_outfit(SLOTS.iter().find(|s| s.0 == arg && slot_tab(s.0) == Tab::Outfit).map_or(COLORS, |s| s.0), cx),
            "body" if arg.is_empty() => self.look_from(0.0, 0.0, false, cx),
            "simple" | "type" | "body" | "person" | "haircut" | "much" | "another" | "draw" => {
                if let Err(e) = self.simple_command(cmd, arg, window, cx) {
                    return e;
                }
            }
            "tab" => match Tab::parse(arg) {
                Some(t) => self.open_tab(t, window, cx),
                None => return format!("no tab {arg}"),
            },
            // Set by hand, the field doesn't say it changed.
            "find" => {
                self.find.update(cx, |s, cx| s.set_value(arg.to_string(), window, cx));
                self.query = arg.to_string();
                cx.notify();
            }
            "changed" => {
                self.changed_only = arg != "off";
                cx.notify();
            }
            "restore" => match (SLIDERS.iter().any(|s| s.id == arg), SLOTS.iter().any(|s| s.0 == arg)) {
                (true, _) => self.restore(arg, window, cx),
                (_, true) => self.restore_slot(arg, window, cx),
                _ => return format!("nothing called {arg}"),
            },
            "reset" => match SECTIONS.iter().find(|s| s.title.eq_ignore_ascii_case(arg)) {
                Some(s) => self.reset(s.sliders, window, cx),
                None => return format!("no group {arg}"),
            },
            "panel" => return self.panel_text(),
            "look" => {
                if let Err(e) = self.look_command(arg, window, cx) {
                    return e;
                }
            }
            "ink" => {
                if let Err(e) = self.ink_command(arg, window, cx) {
                    return e;
                }
            }
            "wrinkle" => {
                if let Err(e) = self.wrinkle_command(arg, window, cx) {
                    return e;
                }
            }
            "comb" => {
                if let Err(e) = self.comb_command(arg, window, cx) {
                    return e;
                }
            }
            "picture" | "match" | "over" | "handles" | "mark" | "shape" | "pull" => {
                if let Err(e) = self.match_command(cmd, arg, window, cx) {
                    return e;
                }
            }
            "style" => match STYLES.iter().find(|s| s.0.eq_ignore_ascii_case(arg)) {
                Some(s) => self.change(CharacterDoc { settings: self.doc.settings.styled(s.1), ..self.doc.clone() }, window, cx),
                None => return format!("no style {arg}"),
            },
            "toon" => self.set_look(Look { shading: if self.look.shading == Shading::Toon { Shading::Material } else { Shading::Toon }, ..self.look }, cx),
            "wear" | "paint" => {
                let Some(i) = SLOTS.iter().position(|s| s.0 == two.0) else { return format!("no slot {}", two.0) };
                let what = two.1.trim();
                if cmd == "paint" && what == "none" && own_colors(two.0) {
                    self.uncolor(i, window, cx);
                } else if cmd == "paint" {
                    let Some(c) = Color::parse(what) else { return format!("no colour {what}") };
                    self.colors[i].update(cx, |s, cx| s.select_color(shown(c), window, cx));
                } else if what == "none" || item(two.0, what).is_some() {
                    self.put_on(two.0, Some(what).filter(|w| *w != "none"), window, cx);
                } else {
                    return format!("no {} called {what}", two.0);
                }
            }
            "colors" => {
                let Some(i) = SLOTS.iter().position(|s| s.0 == arg) else { return format!("no slot {arg}") };
                self.colors[i].update(cx, |s, cx| s.toggle_open(cx));
            }
            "credits" => return credit_lines(credits(&self.doc.wear)),
            "scroll" => {
                self.scroll.set_offset(point(px(0.), px(-arg.parse::<f32>().unwrap_or(0.0))));
                cx.notify();
            }
            "clips" => self.use_clips(PathBuf::from(arg), window, cx),
            "clip" => {
                let found = self.clips.iter().position(|c| c.0.eq_ignore_ascii_case(arg));
                if found.is_none() && arg != "rest" {
                    return format!("no clip {arg}");
                }
                self.choose(found, window, cx);
            }
            // Whether animations are made to fit; what a hand touches; a hand dragged so many
            // pixels right and down; what is to be looked at.
            "adapt" => self.set_fit(arg != "off", cx),
            "touch" => {
                let to = match two.1.trim() {
                    "auto" => None,
                    "nothing" => Some(None),
                    words if touch(words).is_some() => Some(Some(words.to_string())),
                    words => return format!("no place {words}"),
                };
                self.set_touch(usize::from(two.0 == "right"), to, window, cx);
            }
            "hold" => {
                let (x, y) = two.1.trim().split_once(' ').unwrap_or_default();
                let by = point(px(x.parse().unwrap_or(0.0)), px(y.parse().unwrap_or(0.0)));
                self.take(usize::from(two.0 == "right"), Point::default(), cx);
                self.drag_hand(by, cx);
                self.let_go_hand(cx);
            }
            "flags" => {
                let flags = self.fitted().map(Fitted::flags);
                let said: Vec<String> = flags.iter().flatten().map(|f| format!("{:.2}-{:.2} {}", f.0, f.1, f.2.wrong().join(", "))).collect();
                return format!("fit {} · hands {:?} · {} · {}", self.fit, [0, 1].map(|i| self.hand_at(i)), serde_json::to_string(&self.doc.motion).unwrap_or_default(), if flags.is_some() { said.join("; ") } else { "not worked out".into() });
            }
            "play" => self.play(window, cx),
            "pause" => self.pause(cx),
            "time" => {
                self.stop_at(arg.parse::<f32>().unwrap_or(0.0), window, cx);
            }
            "view" => {
                if let (Some(o), Ok(yaw), Ok(pitch)) = (self.orbit.as_mut(), two.0.parse(), two.1.parse()) {
                    (o.yaw, o.pitch) = (yaw, pitch);
                }
                self.request(cx);
            }
            "light" => match Rig::from_id(arg) {
                Some(light) => self.set_look(Look { light, ..self.look }, cx),
                None => return format!("no light \"{arg}\" ({})", Rig::ALL.into_iter().chain(Rig::DRAWN).map(Rig::id).collect::<Vec<_>>().join(", ")),
            },
            "dark" => self.set_look(Look { dark: !self.look.dark, ..self.look }, cx),
            "fixed" => self.set_look(Look { fixed_light: !self.look.fixed_light, ..self.look }, cx),
            "face" => self.look_from(20.0, 4.0, true, cx),
            "undo" => self.undo(window, cx),
            "redo" => self.redo(window, cx),
            "save" => self.save(cx),
            "clone" => return self.clone_it(cx).map_or("not cloned".into(), |p| p.display().to_string()),
            "ask-name" => self.ask_name(window, cx),
            "rename" => {
                if let Err(e) = self.rename(arg, cx) {
                    return e;
                }
            }
            "save-as" => self.save_as(self.dir().join(arg), cx),
            "export" => self.export(PathBuf::from(two.0), two.1.trim().parse().ok(), cx),
            "state" => {}
            other => return format!("unknown character command {other}"),
        }
        format!(
            "{} · wears {} · clip {} at {:.2} · undo {} · dirty {} · frames {} · {:.1} ms at {}x{} · {}",
            serde_json::to_string(&self.doc.settings).unwrap_or_default(),
            self.doc.wear.all().map(|w| format!("{} {} {}", w.slot, w.id, w.color.map_or("as made".into(), |c| c.to_string()))).collect::<Vec<_>>().join(", "),
            self.clip.and_then(|c| self.clips.get(c)).map_or("-", |c| c.0.as_str()),
            self.time,
            self.undo.len(),
            self.dirty(),
            self.drawn,
            self.ms,
            self.size.0,
            self.size.1,
            self.failed.as_deref().or(self.note.as_deref()).unwrap_or("-")
        )
    }

    // ------------------------------------------------------------------ the view

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        use gpui_kit::assets::IconName as I;
        let (border, muted) = (cx.theme().border, cx.theme().muted_foreground);
        let me = cx.entity().downgrade();
        let (chosen, clips) = (self.clip, self.clips.clone());
        let label = chosen.and_then(|c| clips.get(c)).map_or("Standing".to_string(), |c| c.0.clone());
        let googles = self.is_googles();
        // Which of the two makers this is.
        let maker = googles.then(|| div().id("cv-maker").flex_none().px(px(6.)).rounded_sm().text_xs().bg(cx.theme().blue.opacity(0.16)).child("Google's model").tooltip(|window, cx| Tooltip::new("The maker on Google's model of a human (GNM). Their hair, clothes and skin are made as in Wundur's own").build(window, cx)));
        let mut left = div().flex().flex_wrap().min_w_0().items_center().gap_1().children(maker).child(
            Button::new("cv-clip").ghost().xsmall().label(label).dropdown_caret(true).tooltip("Play an animation on them while you shape them").dropdown_menu(move |mut menu, _, _| {
                let pick = |to: Option<usize>| {
                    let me = me.clone();
                    move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                        let _ = me.update(cx, |v, cx| v.choose(to, window, cx));
                    }
                };
                menu = menu.scrollable(true).item(PopupMenuItem::new("Standing").checked(chosen.is_none()).on_click(pick(None)));
                // A file's own come first.
                let own = clips.len() - Clips::built_in().list().len();
                for (i, (name, len)) in clips.iter().enumerate() {
                    if i == own {
                        menu = menu.separator();
                    }
                    menu = menu.item(PopupMenuItem::new(format!("{name}  ({len:.2}s)")).checked(chosen == Some(i)).on_click(pick(Some(i))));
                }
                let me = me.clone();
                menu.separator().item(PopupMenuItem::new("Your own, from a GLB…").on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| v.pick_clips(window, cx));
                }))
            }),
        );
        if self.clip.is_some() {
            let playing = self.playing;
            left = left
                .child(
                    Button::new("cv-play")
                        .ghost()
                        .xsmall()
                        .icon(if playing { I::Pause } else { I::Play })
                        .tooltip(if playing { "Pause" } else { "Play" })
                        .on_click(cx.listener(move |v, _, window, cx| if playing { v.pause(cx) } else { v.play(window, cx) })),
                )
                .child(self.timeline(cx))
                .child(div().text_xs().text_color(muted).w(px(78.)).child(format!("{:.2} / {:.2}s", self.time, self.clip_len())))
                .child(
                    Button::new("cv-adapt")
                        .ghost()
                        .xsmall()
                        .label("Fit to body")
                        .selected(self.fit)
                        .tooltip(if self.fit { "Hands are kept out of the body and clothes, and feet on the floor. Click to compare with the animation as it came" } else { "Shown as it came: hands may go through the body. Click to fit it again" })
                        .on_click(cx.listener(|v, _, _, cx| v.set_fit(!v.fit, cx))),
                );
        }
        let talking = self.talk.is_some();
        left = left.child(
            Button::new("cv-talk")
                .ghost()
                .xsmall()
                .label("Talk")
                .selected(talking)
                .tooltip(if talking { "Stop talking" } else { "Speaks a made-up sentence, without sound, to look at the shapes for speech an export has" })
                .on_click(cx.listener(move |v, _, _, cx| v.set_talk(!talking, cx))),
        );
        // Those on Google's model have faces of their own, in the panel.
        if !googles {
            left = left.child(self.face_menu(cx));
        }
        let (look, me) = (self.look, cx.entity().downgrade());
        let light = Button::new("cv-light").ghost().xsmall().label(look.light.label()).dropdown_caret(true).tooltip("The light on them").dropdown_menu(move |mut menu, _, _| {
            let pick = |to: Look| {
                let me = me.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    let _ = me.update(cx, |v, cx| v.set_look(to, cx));
                }
            };
            let drawn = if googles { &Rig::DRAWN[..] } else { &[] };
            for light in drawn.iter().copied().chain([Rig::Neutral]).chain(Rig::ALL.into_iter().filter(|l| *l != Rig::Neutral)) {
                let name = if light == Rig::Neutral { "Neutral  (colours as they are)" } else { light.label() };
                menu = menu.item(PopupMenuItem::new(name).checked(look.light == light).on_click(pick(Look { light, ..look })));
            }
            let toon = look.shading == Shading::Toon;
            menu.separator()
                .item(PopupMenuItem::new("Toon shading, as a comic game draws").checked(toon).on_click(pick(Look { shading: if toon { Shading::Material } else { Shading::Toon }, ..look })))
                .item(PopupMenuItem::new("Light stays put as the view turns").checked(look.fixed_light).on_click(pick(Look { fixed_light: !look.fixed_light, ..look })))
                .item(PopupMenuItem::new("Dark backdrop").checked(look.dark).on_click(pick(Look { dark: !look.dark, ..look })))
        });
        let (with, me) = ([self.with_clips, self.with_faces, self.with_capture], cx.entity().downgrade());
        let export = Button::new("cv-export").ghost().xsmall().label("Export").dropdown_caret(true).disabled(self.exporting || self.failed.is_some()).tooltip("Write them as a rigged GLB for a game engine").dropdown_menu(move |mut menu, _, _| {
            for (name, triangles) in [("GLB, full detail…", None), ("GLB, 25,000 triangles…", Some(25_000)), ("GLB, 15,000 triangles…", Some(15_000))] {
                let me = me.clone();
                menu = menu.item(PopupMenuItem::new(name).on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| v.pick_export(triangles, window, cx));
                }));
            }
            menu = menu.separator();
            // The last is only there on our own model.
            for (i, name) in ["With all the animations", "With whole faces, one shape each", "With the 52 shapes of face capture (ARKit)"].into_iter().enumerate().take(if googles { 2 } else { 3 }) {
                let me = me.clone();
                menu = menu.item(PopupMenuItem::new(name).checked(with[i]).on_click(move |_, _, cx| {
                    let _ = me.update(cx, |v, cx| {
                        let with = match i {
                            0 => &mut v.with_clips,
                            1 => &mut v.with_faces,
                            _ => &mut v.with_capture,
                        };
                        *with = !*with;
                        cx.notify();
                    });
                }));
            }
            menu
        });
        let dirty = self.dirty();
        let right = div()
            .flex()
            .flex_wrap()
            .min_w_0()
            .items_center()
            .gap_0p5()
            .child(light)
            .child(Button::new("cv-body").ghost().xsmall().label("Body").tooltip("Frame the whole body (or double-click)").on_click(cx.listener(|v, _, _, cx| v.look_from(0.0, 0.0, false, cx))))
            .child(Button::new("cv-face").ghost().xsmall().label("Face").tooltip("Look closely at the face").on_click(cx.listener(|v, _, _, cx| v.look_from(20.0, 4.0, true, cx))))
            .child(div().w(px(1.)).h(px(16.)).mx_1().bg(border))
            .child(Button::new("cv-undo").ghost().xsmall().icon(I::Undo2).tooltip("Undo (Cmd+Z)").disabled(self.undo.is_empty() && self.before.is_none()).on_click(cx.listener(|v, _, window, cx| v.undo(window, cx))))
            .child(Button::new("cv-redo").ghost().xsmall().icon(I::Redo2).tooltip("Redo (Shift+Cmd+Z)").disabled(self.redo.is_empty()).on_click(cx.listener(|v, _, window, cx| v.redo(window, cx))))
            .child(Button::new("cv-save").ghost().xsmall().icon(I::Save).selected(dirty).tooltip(if dirty { "Save the character (Cmd+S): there are changes" } else { "Saved: nothing to save" }).on_click(cx.listener(|v, _, _, cx| v.save(cx))))
            .child(Button::new("cv-save-as").ghost().xsmall().label("Save as…").disabled(self.failed.is_some()).tooltip("Save under another name and go on with that one; this file stays as it was last saved").on_click(cx.listener(|v, _, window, cx| v.pick_save_as(window, cx))))
            .child(Button::new("cv-clone").ghost().xsmall().label("Clone").disabled(self.failed.is_some()).tooltip("A copy as they are now, in a tab and a file of its own, to try things on").on_click(cx.listener(|v, _, _, cx| { v.clone_it(cx); })))
            .when(!googles, |d| d.child(Button::new("cv-google").ghost().xsmall().label("Google copy").disabled(self.failed.is_some()).tooltip("A copy of them on Google's model, in the other character maker. This one stays as it is").on_click(cx.listener(|v, _, _, cx| { v.copy_to_google(cx); }))))
            .child(export);
        div().flex_none().min_h(px(34.)).px_2().py_0p5().flex().flex_wrap().items_center().justify_between().gap_x_2().border_b_1().border_color(border).child(left).child(right)
    }

    /// The slider through an animation, with the moments to look at marked under it.
    fn timeline(&self, cx: &mut Context<Self>) -> Div {
        let long = self.clip_len();
        let flags = self.fitted().map(Fitted::flags).unwrap_or_default();
        let (wrong, far) = (cx.theme().warning, cx.theme().muted_foreground.opacity(0.4));
        let marks = flags.into_iter().enumerate().map(|(i, (from, to, worst))| {
            let (a, b) = ((from / long).clamp(0.0, 1.0), (to / long).clamp(0.0, 1.0));
            let says: SharedString = format!("{:.2} s: {}", worst.time, worst.wrong().join(", ")).into();
            div()
                .id(("cv-mark", i))
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(a.min(0.97)))
                .w(relative((b - a).max(0.03)))
                .rounded_sm()
                .bg(if worst.amiss() { wrong } else { far })
                .cursor_pointer()
                .tooltip(move |window, cx| Tooltip::new(says.clone()).build(window, cx))
                .on_click(cx.listener(move |v, _, window, cx| v.stop_at(worst.time, window, cx)))
        });
        div().flex_none().w(px(150.)).flex().flex_col().child(div().h(px(20.)).child(Slider::new(&self.scrub))).child(div().relative().w_full().h(px(5.)).children(marks))
    }

    /// What a hand does in the animation, to choose from.
    fn hand_row(&self, side: usize, cx: &mut Context<Self>) -> Div {
        let clip = self.clip_name().unwrap_or_default();
        let rules = self.rules();
        let own = rules.touch.contains_key(HANDS[side]);
        let now = contact::touches(clip, Some(&rules))[side];
        let on = |t: Option<(usize, bool)>| t.map_or("Moves freely".to_string(), |(p, near)| format!("On the {}{}", PLACES[p], if near { ", when near" } else { "" }));
        let usual = on(contact::touches(clip, None)[side]);
        let label = match (own, now) {
            (true, None) => "Touches nothing".to_string(),
            _ => on(now),
        };
        let me = cx.entity().downgrade();
        let pick = Button::new(("cv-touch", side)).ghost().xsmall().label(label).dropdown_caret(true).tooltip("What this hand rests on in this animation").dropdown_menu(move |mut menu, _, _| {
            let choice = |name: String, checked: bool, to: Option<Option<String>>| {
                let me = me.clone();
                PopupMenuItem::new(name).checked(checked).on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| v.set_touch(side, to.clone(), window, cx));
                })
            };
            let words = |place: usize, near: bool| Some(Some(format!("{}{}", PLACES[place], if near { " when near" } else { "" })));
            menu = menu.item(choice(format!("Automatic ({})", usual.to_lowercase()), !own, None)).item(choice("Touches nothing".into(), own && now.is_none(), Some(None))).separator();
            for (i, place) in PLACES.iter().enumerate() {
                menu = menu.item(choice(format!("On the {place}"), own && now.is_some_and(|n| n.0 == i), words(i, now.is_some_and(|n| n.1))));
            }
            if let Some((place, near)) = now {
                menu = menu.separator().item(choice("Only while it is near".into(), near, words(place, !near)));
            }
            menu
        });
        let name = ["Left hand", "Right hand"][side];
        div().flex_none().px(px(6.)).h(px(26.)).flex().items_center().gap_2().child(div().flex_none().w(px(if self.narrow { 66. } else { 112. })).truncate().child(name)).child(div().flex_1().min_w_0().flex().child(pick))
    }

    /// How the animation playing fits the body: what hands rest on, and what is to be looked at.
    fn motion_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let muted = cx.theme().muted_foreground;
        let small = |text: String| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(text).into_any_element();
        if !self.fit {
            return vec![small("Shown as it came. \"Fit to body\" above keeps hands out of the body.".into())];
        }
        let rules = self.rules();
        let mut rows: Vec<AnyElement> = vec![];
        for (side, hand) in HANDS.into_iter().enumerate() {
            rows.push(self.hand_row(side, cx).into_any_element());
            let by = Vec3::from_array(rules.moved(hand)).length();
            if by > 0.0 {
                let back = Button::new(("cv-unmove", side)).ghost().xsmall().label("Put back").on_click(cx.listener(move |v, _, window, cx| v.decide(|r| r.set_moved(hand, [0.0; 3]), window, cx)));
                rows.push(div().flex_none().px(px(6.)).flex().items_center().justify_between().text_xs().text_color(muted).child(format!("You moved it {:.0} cm", (by * 100.0).max(1.0))).child(back).into_any_element());
            }
        }
        match self.fitted().map(Fitted::flags) {
            None => rows.push(small("Working it out…".into())),
            Some(flags) if flags.is_empty() => rows.push(small("Fits: nothing goes through the body.".into())),
            Some(flags) => {
                let mut said = None;
                for (i, worst) in flags.iter().map(|f| f.2).filter(Moment::amiss).chain(flags.iter().map(|f| f.2).filter(|m| !m.amiss())).enumerate() {
                    if said != Some(worst.amiss()) {
                        said = Some(worst.amiss());
                        rows.push(small(if worst.amiss() { "Not quite right yet:" } else { "Moved a long way to fit. Does it still look right?" }.into()));
                    }
                    let says = format!("{:.2} s  {}", worst.time, worst.wrong().first().cloned().unwrap_or_default());
                    let go = div().id(("cv-flag", i)).flex_none().px(px(6.)).py(px(1.)).text_xs().rounded_sm().cursor_pointer().hover(|d| d.bg(cx.theme().accent)).child(says).on_click(cx.listener(move |v, _, window, cx| v.stop_at(worst.time, window, cx)));
                    rows.push(go.into_any_element());
                }
            }
        }
        let hint = if self.playing { "Pause to move a hand by dragging it." } else { "Drag the dot on a hand to move it in the whole animation." };
        rows.push(small(hint.into()));
        if !rules.is_empty() {
            let auto = Button::new("cv-auto").ghost().xsmall().label("Back to automatic").tooltip("Forget what you changed in this animation").on_click(cx.listener(|v, _, window, cx| v.decide(|r| *r = ClipRules::default(), window, cx)));
            rows.push(div().flex_none().flex().child(auto).into_any_element());
        }
        rows
    }

    // ------------------------------------------------------------------ the panel's places

    /// Show a tab: what was being searched for or only what changed gives way to it.
    fn open_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if !self.query.is_empty() {
            self.find.update(cx, |s, cx| s.set_value("", window, cx));
            self.query.clear();
        }
        // It is above whatever tab is open.
        let tab = if tab == Tab::Google { self.tab } else { tab };
        (self.simple, self.tab, self.changed_only) = (false, tab, false);
        if tab == Tab::Style {
            self.find_looks(cx);
        }
        // The picture beside the face comes and goes with its tab, and the lens with it.
        self.request(cx);
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Choose a tile of the Outfit tab: a garment, or `COLORS`.
    fn choose_outfit(&mut self, slot: &'static str, cx: &mut Context<Self>) {
        (self.simple, self.tab, self.outfit, self.changed_only) = (false, Tab::Outfit, slot, false);
        cx.notify();
    }

    /// Go to a garment's own place in the Outfit tab, from a search or a list.
    fn edit_garment(&mut self, slot: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tab(Tab::Outfit, window, cx);
        self.choose_outfit(slot, cx);
    }

    /// Whether a garment is shown in its own place in the Outfit tab.
    fn editing(&self, slot: &str) -> bool {
        self.at_tab(Tab::Outfit) && self.outfit == slot
    }

    /// Sliders not where the last save left them, in the order the tabs show them.
    fn changed_sliders(&self) -> Vec<&'static Setting> {
        let (now, saved) = (&self.doc.settings, &self.saved.settings);
        SECTIONS.iter().flat_map(|s| s.sliders.iter()).filter(|id| (now.of(id) - saved.of(id)).abs() > 1e-4).filter_map(|id| wundur_human::doc::slider(id)).collect()
    }

    /// Slots whose garment, colour, fit or cut isn't what the last save had.
    fn changed_slots(&self) -> Vec<&'static str> {
        SLOTS.iter().map(|s| s.0).filter(|s| self.doc.wear.get(s) != self.saved.wear.get(s)).collect()
    }

    /// A slider goes back to where the last save had it: one step to undo.
    fn restore(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        doc.settings.set(id, self.saved.settings.of(id));
        self.change(doc, window, cx);
    }

    /// What is in a slot goes back to what the last save had there: one step to undo.
    fn restore_slot(&mut self, slot: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut doc = self.doc.clone();
        doc.wear.restore(slot, &self.saved.wear);
        self.change(doc, window, cx);
    }

    /// A group's sliders go back to average: one step to undo.
    fn reset(&mut self, ids: &[&str], window: &mut Window, cx: &mut Context<Self>) {
        let (usual, mut doc) = (Settings::default(), self.doc.clone());
        for id in ids {
            doc.settings.set(id, usual.of(id));
        }
        self.change(doc, window, cx);
    }

    /// The sliders the panel shows open, by id: for the `panel` command and its tests.
    fn shown_sliders(&self) -> Vec<&'static str> {
        if !self.query.trim().is_empty() {
            return sections::search(&self.query, self.is_googles()).iter().map(|s| s.id).collect();
        }
        if self.changed_only {
            return self.changed_sliders().iter().map(|s| s.id).collect();
        }
        if self.simple {
            return self.google_sliders().into_iter().chain(self.simple_sliders()).collect();
        }
        self.google_sliders().into_iter().chain(self.sections(self.tab).filter(|s| !self.folded.contains(&s.title)).flat_map(|s| s.sliders.iter().copied())).collect()
    }

    /// The groups of a tab that somebody on this one's model has.
    fn sections(&self, tab: Tab) -> impl Iterator<Item = &'static Section> + use<> {
        sections::of(self.is_googles()).filter(move |s| s.tab == tab)
    }

    fn panel_text(&self) -> String {
        format!(
            "{} · tab {} · outfit {} · changed only {} ({} sliders, {} slots) · find {:?} · shows {}",
            if self.simple { "simple" } else { "advanced" },
            self.tab.name(),
            self.outfit,
            self.changed_only,
            self.changed_sliders().len(),
            self.changed_slots().len(),
            self.query,
            self.shown_sliders().join(" ")
        )
    }

    /// Whether a slot has what the last save had in it: only then is a fit "changed".
    fn same_garment(&self, slot: &str) -> bool {
        self.saved.wear.get(slot).map(|w| w.id) == self.doc.wear.get(slot).map(|w| w.id)
    }

    /// A small heading inside a group.
    fn heading(&self, title: &'static str, cx: &Context<Self>) -> AnyElement {
        self.heading_of(title.into(), cx)
    }

    fn heading_of(&self, title: String, cx: &Context<Self>) -> AnyElement {
        div().flex_none().px(px(6.)).pt_2().pb_0p5().text_xs().font_weight(FontWeight::MEDIUM).text_color(cx.theme().muted_foreground).child(title).into_any_element()
    }

    /// A group's header, which folds it, with how many controls it has while folded, and a
    /// Reset while any of `reset` is off average. Whether the group is open.
    fn group(&self, group: &'static str, count: usize, reset: &'static [&'static str], rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) -> bool {
        let open = !self.folded.contains(&group);
        let fold = cx.listener(move |v, _: &ClickEvent, _, cx| {
            let before = v.folded.len();
            v.folded.retain(|g| *g != group);
            if v.folded.len() == before {
                v.folded.push(group);
            }
            cx.notify();
        });
        let first = rows.is_empty();
        let usual = Settings::default();
        let off = reset.iter().any(|id| (self.doc.settings.of(id) - usual.of(id)).abs() > 1e-4);
        let header = section_header(format!("cv-group-{group}").into(), None, group, (!open && count > 0).then(|| count.to_string()), Some(open), first, cx).flex_1().min_w_0().on_click(fold);
        let reset = off.then(|| {
            Button::new(format!("cv-reset-{group}")).ghost().xsmall().label("Reset").tooltip("This group back to average").on_click(cx.listener(move |v, _, window, cx| v.reset(reset, window, cx)))
        });
        rows.push(div().flex_none().flex().items_end().gap_1().child(header).children(reset).into_any_element());
        open
    }

    /// What a slider's value is shown as (`now`: the value it has, which for the height is
    /// measured).
    fn value_text(&self, sl: &Setting, value: f32, now: bool) -> String {
        match sl.id {
            id if matches!(id, "age" | "line_pattern" | "teeth_which") || id.ends_with("_hue") => format!("{value:.0}"),
            "height" if now => format!("{:.2}m", self.height),
            _ if sl.min < 0.0 => format!("{:+.0}", value * 100.0),
            _ => format!("{:.0}", value * 100.0),
        }
    }

    /// A slider's row, with why it is held back when it is.
    fn setting_row(&self, sl: &'static Setting, held: bool, cx: &Context<Self>) -> Div {
        self.setting_row_as(sl.label, sl, held, cx)
    }

    /// The same under another name.
    fn setting_row_as(&self, label: &str, sl: &'static Setting, held: bool, cx: &Context<Self>) -> Div {
        let i = SLIDERS.iter().position(|s| s.id == sl.id).unwrap_or(0);
        let value = self.doc.settings.of(sl.id);
        let changed = (value - self.saved.settings.of(sl.id)).abs() > 1e-4;
        let why = match sl.id {
            "face_age" | "height" => "Held back: these are adults",
            "waist" => "Held back: no narrower on a body this thin",
            "legs" => "Held back by the height",
            id if held && sections::place(id).is_some_and(|p| p.tab == Tab::Face) => &format!("Held at {}: any further, the face would cross itself", self.value_text(sl, limited(&self.doc.settings).settings.of(id), false)),
            _ => "Held back: it wouldn't fit this body",
        };
        let small = div().px(px(6.)).text_xs().text_color(cx.theme().muted_foreground);
        self.slider_row(label, &self.sliders[i], self.value_text(sl, value, true), changed, cx).when(held, |d| d.child(small.child(why.to_string())))
    }

    /// A group of sliders in a tab.
    fn section_rows(&self, sec: &'static Section, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let limits = limited(&self.doc.settings);
        let (eyes, lips) = (sec.title == "Eyes", sec.title == "Mouth");
        if !self.group(sec.title, sec.sliders.len() + 2 * usize::from(eyes) + usize::from(lips), sec.sliders, rows, cx) {
            return;
        }
        let of = |id: &&str| wundur_human::doc::slider(id);
        if sec.sliders.iter().filter_map(of).any(|s| limits.eased.contains(&s.group)) {
            rows.push(div().px(px(6.)).text_xs().text_color(cx.theme().muted_foreground).child("Eased off: so many of these this far out don't make a person").into_any_element());
        }
        if eyes && let Some(i) = SLOTS.iter().position(|s| s.0 == "eyes") {
            rows.push(self.slot_row(i, cx).into_any_element());
        }
        if sec.title == combing::HAIR_TYPE {
            self.type_row(rows, cx);
        }
        for sl in sec.sliders.iter().filter_map(of) {
            rows.push(self.setting_row(sl, limits.held.contains(&sl.id), cx).into_any_element());
        }
        if eyes {
            let note = div().px(px(6.)).text_xs().text_color(cx.theme().muted_foreground).child("Only to look at the blink an export has. Not saved.");
            rows.push(self.slider_row("Eyes shut", &self.shutting, format!("{:.2}", self.shut), false, cx).child(note).into_any_element());
        }
        if lips {
            let note = div().px(px(6.)).text_xs().text_color(cx.theme().muted_foreground).child("Only to look at the mouth an export has. Talk, above the picture, has them speak. Not saved.");
            let row = self.slider_row("Mouth open", &self.opening, format!("{:.2}", self.open), false, cx);
            rows.push(row.child(note).into_any_element());
        }
    }

    /// Who must be credited for what is worn, when anyone must.
    fn credit_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let owed = credits(&self.doc.wear);
        if owed.is_empty() || !self.group("Credits", owed.len(), &[], rows, cx) {
            return;
        }
        let muted = cx.theme().muted_foreground;
        rows.push(div().px(px(6.)).text_xs().text_color(muted).child("Any game or work with this character in it must credit:").into_any_element());
        rows.extend(owed.iter().map(|i| div().flex_none().px(px(6.)).text_xs().child(format!("{}, by {} ({})", i.name, i.author, i.licence)).into_any_element()));
        let copy = Button::new("cv-credits").ghost().xsmall().label("Copy credits").tooltip("The lines to put in your game's credits").on_click(cx.listener(|v, _, _, cx| v.copy_credits(cx)));
        rows.push(div().flex_none().flex().child(copy).into_any_element());
    }

    /// The Outfit tab's tiles: a garment slot each, and every garment's colour.
    fn outfit_tiles(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (border, ring, muted, hover) = (theme.border, theme.ring, theme.muted_foreground, theme.secondary_hover);
        let changed = self.changed_slots();
        let mut tiles: Vec<(&'static str, &'static str, String)> = SLOTS
            .iter()
            .filter(|s| slot_tab(s.0) == Tab::Outfit)
            .map(|(slot, label, _)| {
                let name = match self.doc.wear.get(slot) {
                    None if self.doc.wear.get("whole").is_some() && matches!(*slot, "top" | "bottom") => "In whole body".to_string(),
                    // What is drawn there all the same.
                    None if is_under(slot) && ["whole", &slot["under_".len()..]].iter().all(|s| self.doc.wear.get(s).is_none()) => "Plain cover".to_string(),
                    None => "None".to_string(),
                    Some(w) => item(slot, &w.id).map_or(w.id.clone(), |x| x.name.clone()),
                };
                (*slot, *label, name)
            })
            .collect();
        let worn = SLOTS.iter().filter(|s| slot_tab(s.0) == Tab::Outfit && self.doc.wear.get(s.0).is_some()).count();
        tiles.push((COLORS, "Colours", format!("{worn} worn")));
        let tile = |(slot, label, name): (&'static str, &'static str, String)| {
            let on = self.outfit == slot;
            let dot = div().flex_none().size(px(5.)).rounded_full().when(changed.contains(&slot), |d| d.bg(ring));
            div()
                .id(SharedString::from(format!("cv-tile-{slot}")))
                .flex_1()
                .min_w_0()
                .px(px(6.))
                .py(px(3.))
                .rounded(px(5.))
                .border_1()
                .border_color(if on { ring } else { border })
                .when(on, |d| d.bg(ring.opacity(0.12)))
                .hover(|d| d.bg(hover))
                .cursor_pointer()
                .child(div().flex().items_center().gap(px(4.)).text_xs().text_color(muted).child(label).child(dot))
                .child(div().truncate().child(name))
                .on_click(cx.listener(move |v, _, _, cx| v.choose_outfit(slot, cx)))
        };
        let mut grid = div().flex_none().flex().flex_col().gap_1().px(px(6.)).pb_1();
        let mut it = tiles.into_iter();
        while let Some(a) = it.next() {
            let b = it.next();
            grid = grid.child(div().flex().gap_1().child(tile(a)).children(b.map(tile)));
        }
        grid.into_any_element()
    }

    /// What the search finds: each control under where it lives, with a way there.
    fn found_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let (q, muted) = (self.query.trim(), cx.theme().muted_foreground);
        let limits = limited(&self.doc.settings);
        let place = |rows: &mut Vec<AnyElement>, key: String, where_: String, tab: Tab, unfold: Option<&'static str>, slot: Option<&'static str>, cx: &mut Context<Self>| {
            let open = Button::new(SharedString::from(format!("cv-open-{key}"))).ghost().xsmall().label("Open").on_click(cx.listener(move |v, _, window, cx| {
                if let Some(g) = unfold {
                    v.folded.retain(|f| *f != g);
                }
                match slot {
                    Some(s) => v.edit_garment(s, window, cx),
                    None => v.open_tab(tab, window, cx),
                }
            }));
            rows.push(div().flex_none().mt_2().px(px(6.)).flex().items_center().gap_1().text_xs().text_color(muted).child(div().flex_1().min_w_0().truncate().child(where_)).child(open).into_any_element());
        };
        let found = sections::search(q, self.is_googles());
        let mut any = false;
        for sec in SECTIONS.iter() {
            let here: Vec<_> = found.iter().filter(|s| sec.sliders.contains(&s.id)).collect();
            if here.is_empty() {
                continue;
            }
            any = true;
            place(rows, sec.title.replace(' ', "-"), format!("{} › {}", sec.tab.name(), sec.title), sec.tab, Some(sec.title), None, cx);
            for &sl in here {
                rows.push(self.setting_row(sl, limits.held.contains(&sl.id), cx).into_any_element());
            }
        }
        for (i, (slot, label, _)) in SLOTS.iter().enumerate().filter(|s| sections::finds_slot(q, s.1.0)) {
            any = true;
            let tab = slot_tab(slot);
            place(rows, slot.to_string(), format!("{} › {label}", tab.name()), tab, None, (tab == Tab::Outfit).then_some(*slot), cx);
            rows.push(self.slot_row(i, cx).into_any_element());
        }
        if Self::finds_inks(q) {
            any = true;
            place(rows, "tattoos".into(), format!("Skin › {}", inking::INKS), Tab::Skin, Some(inking::INKS), None, cx);
        }
        if !self.is_googles() && Self::finds_faces(q) {
            any = true;
            place(rows, "faces".into(), format!("Face › {}", expressing::FACES), Tab::Face, Some(expressing::FACES), None, cx);
        }
        if !any {
            rows.push(div().px(px(6.)).pt_2().text_xs().text_color(muted).child(format!("Nothing is called anything like “{q}”.")).into_any_element());
        }
    }

    /// What changed since the last save, each with what it was and a way back.
    fn changed_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let muted = cx.theme().muted_foreground;
        let (sliders, slots) = (self.changed_sliders(), self.changed_slots());
        let was = |said: String, restore: Button| {
            div().flex_none().px(px(6.)).pl(px(15.)).flex().items_center().gap_1().text_xs().text_color(muted).child(div().flex_1().min_w_0().truncate().child(said)).child(restore).into_any_element()
        };
        let restore = |key: &str| Button::new(SharedString::from(format!("cv-restore-{key}"))).ghost().xsmall().label("Restore");
        rows.push(self.heading("Changed since the last save", cx));
        if self.doc.tattoos != self.saved.tattoos {
            let n = self.saved.tattoos.len();
            rows.push(was(format!("Skin › {} · Saved {}", inking::INKS, if n == 0 { "none".into() } else { format!("{n}, or otherwise placed") }), restore("tattoos").on_click(cx.listener(|v, _, window, cx| v.change(CharacterDoc { tattoos: v.saved.tattoos.clone(), ..v.doc.clone() }, window, cx)))));
        }
        if self.doc.settings.creases() != self.saved.settings.creases() {
            rows.push(was(format!("Skin › {}", wrinkling::WRINKLES), restore("wrinkles").on_click(cx.listener(|v, _, window, cx| {
                let mut doc = v.doc.clone();
                *doc.settings.creases_mut() = *v.saved.settings.creases();
                v.change(doc, window, cx);
            }))));
        }
        if self.doc.faces != self.saved.faces {
            rows.push(was(format!("Face › {}", expressing::FACES), restore("faces").on_click(cx.listener(|v, _, window, cx| v.change(CharacterDoc { faces: v.saved.faces.clone(), ..v.doc.clone() }, window, cx)))));
        }
        if rows.len() == 1 && sliders.is_empty() && slots.is_empty() {
            rows.push(div().px(px(6.)).text_xs().text_color(muted).child("Nothing has changed since it was saved.").into_any_element());
        }
        let limits = limited(&self.doc.settings);
        for sl in sliders {
            rows.push(self.setting_row(sl, limits.held.contains(&sl.id), cx).into_any_element());
            let at = self.value_text(sl, self.saved.settings.of(sl.id), false);
            let place = sections::place(sl.id).map_or(String::new(), |p| format!("{} › {} · ", p.tab.name(), p.title));
            rows.push(was(format!("{place}Saved {at}"), restore(sl.id).on_click(cx.listener(move |v, _, window, cx| v.restore(sl.id, window, cx)))));
        }
        for slot in slots {
            let Some(i) = SLOTS.iter().position(|s| s.0 == slot) else { continue };
            rows.push(self.slot_row(i, cx).into_any_element());
            let then = self.saved.wear.get(slot).map_or("None".to_string(), |w| item(slot, &w.id).map_or(w.id.clone(), |x| x.name.clone()));
            let same = self.saved.wear.get(slot).map(|w| w.id) == self.doc.wear.get(slot).map(|w| w.id);
            let said = if same { format!("Saved {then}, coloured or fitted otherwise") } else { format!("Saved {then}") };
            rows.push(was(said, restore(slot).on_click(cx.listener(move |v, _, window, cx| v.restore_slot(slot, window, cx)))));
        }
    }

    /// What a tab shows.
    fn tab_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        match self.tab {
            Tab::Hair => {
                let hair: Vec<usize> = (0..SLOTS.len()).rev().filter(|i| slot_tab(SLOTS[*i].0) == Tab::Hair).collect();
                if self.group("Hair, brows and lashes", hair.len(), &[], rows, cx) {
                    rows.extend(hair.into_iter().map(|i| self.slot_row(i, cx).into_any_element()));
                }
                let worn = self.doc.wear.get("hair");
                // Some hair's own, while it is worn.
                let shown = self.sections(Tab::Hair).filter(|s| sections::is_for(s.title, worn.as_ref().map(|w| w.id.as_ref())));
                // What kind of hair it is, then what is done to it.
                let (kind, others): (Vec<_>, Vec<_>) = shown.partition(|s| s.title == combing::HAIR_TYPE);
                kind.into_iter().for_each(|sec| self.section_rows(sec, rows, cx));
                self.comb_rows(rows, cx);
                others.into_iter().for_each(|sec| self.section_rows(sec, rows, cx));
                self.credit_rows(rows, cx);
            }
            Tab::Outfit => {
                rows.push(self.outfit_tiles(cx));
                if self.outfit == COLORS {
                    rows.push(self.heading("Every garment", cx));
                    rows.extend((0..SLOTS.len()).filter(|i| slot_tab(SLOTS[*i].0) == Tab::Outfit).map(|i| self.slot_row(i, cx).into_any_element()));
                } else if let Some(i) = SLOTS.iter().position(|s| s.0 == self.outfit) {
                    rows.push(self.heading("Item and colour", cx));
                    rows.push(self.slot_row(i, cx).into_any_element());
                    if sits_in(self.outfit) && self.doc.wear.get(self.outfit).is_some_and(|w| item(self.outfit, &w.id).is_some()) {
                        rows.extend(self.fit_rows(SLOTS[i].0, cx));
                    }
                }
                self.credit_rows(rows, cx);
            }
            Tab::Style => {
                self.look_rows(rows, cx);
                if self.group("Presets", STYLES.len(), &[], rows, cx) {
                    let s = self.doc.settings;
                    let looks = STYLES.iter().enumerate().map(|(i, (name, style))| {
                        let to = s.styled(*style);
                        Button::new(("cv-style", i)).ghost().xsmall().label(*name).selected(to == s).on_click(cx.listener(move |v, _, window, cx| v.change(CharacterDoc { settings: to, ..v.doc.clone() }, window, cx)))
                    });
                    rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().children(looks).into_any_element());
                }
                for sec in self.sections(Tab::Style) {
                    self.section_rows(sec, rows, cx);
                }
            }
            tab => {
                if tab == Tab::Skin {
                    self.ink_rows(rows, cx);
                }
                if tab == Tab::Face {
                    self.match_rows(rows, cx);
                    self.shape_rows(rows, cx);
                    if !self.is_googles() {
                        self.face_rows(rows, cx);
                    }
                }
                for sec in self.sections(tab).filter(|s| !s.sliders.is_empty()) {
                    if sec.title == sections::FIRST_WRINKLES {
                        self.crease_rows(rows, cx);
                    }
                    self.section_rows(sec, rows, cx);
                }
            }
        }
    }

    /// A name, a slider and its value, as wide as the panel lets it.
    fn slider_row(&self, label: &str, state: &Entity<SliderState>, value: String, changed: bool, cx: &Context<Self>) -> Div {
        // A dot: not as it was saved.
        let dot = div().flex_none().size(px(5.)).rounded_full().when(changed, |d| d.bg(cx.theme().ring));
        let label = div().flex_none().flex().items_center().gap(px(4.)).overflow_hidden().child(dot).child(div().min_w_0().truncate().child(label.to_string()));
        let value = div().flex_none().w(px(40.)).text_right().text_color(cx.theme().muted_foreground).child(value);
        let line = div().flex().items_center().gap_2();
        let d = div().flex_none().px(px(6.));
        // No room for all three on one line in the side column.
        if self.narrow {
            d.pb_2().child(line.justify_between().child(label).child(value)).child(Slider::new(state))
        } else {
            d.child(line.h(px(24.)).child(label.w(px(112.))).child(div().flex_1().min_w_0().child(Slider::new(state))).child(value))
        }
    }

    /// How what is in a slot sits, while it is shown.
    fn fit_rows(&self, slot: &'static str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows: Vec<AnyElement> = vec![];
        let of_finish = |name: &str| Finish::NUMBERS.iter().any(|n| n.0 == name);
        // Tucked in, it is as long as that takes.
        let tucked = slot == "top" && self.doc.wear.tucked();
        for (name, label, value) in self.doc.wear.sits(slot).into_iter().filter(|s| !of_finish(s.0) && !(tucked && s.0 == "length")) {
            if let Some((.., state)) = self.fits.iter().find(|f| f.0 == slot && f.1 == name) {
                if rows.is_empty() {
                    rows.push(self.heading("Fit", cx));
                }
                let changed = self.same_garment(slot) && (sits(&self.saved.wear, slot, name) - value).abs() > 1e-4;
                rows.push(self.slider_row(label, state, format!("{:+.0}", value * 100.0), changed, cx).into_any_element());
            }
        }
        let worn = self.doc.wear.get(slot);
        let cut_of = worn.as_ref().and_then(|w| Some((w.id.clone(), w.cut?)));
        if cut_of.as_ref().is_some_and(|(id, _)| Cut::has_neck(id) || Cut::has_front(id) || !Cut::switches(id).is_empty()) {
            rows.push(self.heading("Cut and details", cx));
        }
        if let Some(cut) = self.doc.wear.get(slot).filter(|w| Cut::has_neck(&w.id)).and_then(|w| w.cut) {
            let necks = Neck::ALL.iter().enumerate().map(|(i, (_, label, neck))| {
                Button::new(("cv-neck", i)).ghost().xsmall().label(*label).selected(cut.neck == *neck).on_click(cx.listener(move |v, _, window, cx| v.neck(*neck, window, cx)))
            });
            let label = div().flex_none().when(!self.narrow, |d| d.w(px(112.))).child("Neck");
            rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().items_center().gap_1().child(label).children(necks).into_any_element());
        }
        if let Some((_, cut)) = self.doc.wear.get(slot).and_then(|w| Some((w.id, w.cut?))).filter(|w| Cut::has_front(&w.0)) {
            let fronts = Front::ALL.iter().map(|(name, label, front)| {
                Button::new(format!("cv-front-{slot}-{name}")).ghost().xsmall().label(*label).selected(cut.front == *front).on_click(cx.listener(move |v, _, window, cx| v.front(slot, *front, window, cx)))
            });
            let label = div().flex_none().when(!self.narrow, |d| d.w(px(112.))).child("Front");
            rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().items_center().gap_1().child(label).children(fronts).into_any_element());
        }
        if let Some((id, cut)) = self.doc.wear.get(slot).and_then(|w| Some((w.id, w.cut?))).filter(|w| !Cut::switches(&w.0).is_empty()) {
            let has = Cut::switches(&id).iter().map(|(name, label)| {
                let on = cut.has(name);
                // Into nothing it can't go.
                let idle = *name == "tucked" && self.doc.wear.get("bottom").is_none();
                let button = Button::new(format!("cv-has-{slot}-{name}")).ghost().xsmall().label(*label).selected(on).when(idle, |b| b.tooltip("Once there is a bottom to tuck it into"));
                button.on_click(cx.listener(move |v, _, window, cx| v.switch(slot, name, !on, window, cx)))
            });
            let label = div().flex_none().when(!self.narrow, |d| d.w(px(112.))).child("Details");
            rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().items_center().gap_1().child(label).children(has).into_any_element());
        }
        rows.extend(self.finish_rows(slot, cx));
        rows
    }

    /// What something Wundur made is made of: its cloth, its pattern, and how worn it is.
    fn finish_rows(&self, slot: &'static str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(w) = self.doc.wear.get(slot) else { return vec![] };
        let Some(f) = w.finish else { return vec![] };
        let row = |label: &'static str| div().flex_none().px(px(6.)).flex().flex_wrap().items_center().gap_1().child(div().flex_none().map(|d| if self.narrow { d.w_full() } else { d.w(px(112.)) }).child(label));
        let fabrics = Fabric::ALL.iter().map(|(id, label, m)| {
            Button::new(format!("cv-fabric-{slot}-{id}")).ghost().xsmall().label(*label).selected(f.material == *m).on_click(cx.listener(move |v, _, window, cx| v.refinish(slot, |f| f.material = *m, window, cx)))
        });
        let mut rows = vec![self.heading("Material", cx)];
        if w.has_cloth() {
            rows.push(row("Fabric").children(fabrics).into_any_element());
        }
        if let Some(name) = w.trim_name() && let Some((_, state)) = self.seconds.iter().find(|s| s.0 >= TRIMS && SLOTS[s.0 - TRIMS].0 == slot) {
            let picker = ColorPicker::new(state).xsmall().featured_colors(CLOTH.iter().map(|c| shown(Color(*c))).collect()).accessibility_label(format!("{name}: colour"));
            let back = f.trim.is_some().then(|| Button::new(format!("cv-trim-{slot}")).ghost().xsmall().label("As usual").on_click(cx.listener(move |v, _, window, cx| v.refinish(slot, |f| f.trim = None, window, cx))));
            rows.push(row(name).child(picker).children(back).into_any_element());
        }
        let patterns = Pattern::ALL.iter().map(|(id, label, p)| {
            Button::new(format!("cv-pattern-{slot}-{id}")).ghost().xsmall().label(*label).selected(f.pattern == *p).on_click(cx.listener(move |v, _, window, cx| v.refinish(slot, |f| f.pattern = *p, window, cx)))
        });
        if w.has_pattern() {
            rows.push(row("Pattern").children(patterns).into_any_element());
        }
        // A boot's sole has the pattern's other colour, whatever the pattern.
        let soled = slot == "shoes";
        if (f.pattern != Pattern::Solid || soled)
            && let Some((_, state)) = self.seconds.iter().find(|s| s.0 < STAINS && SLOTS[s.0 - SECOND].0 == slot)
        {
            let picker = ColorPicker::new(state).xsmall().featured_colors(CLOTH.iter().map(|c| shown(Color(*c))).collect()).accessibility_label(if soled { "The sole's colour" } else { "The pattern's other colour" });
            rows.push(row(if soled { "Sole colour" } else { "Other colour" }).child(picker).into_any_element());
        }
        for (name, label, _) in Finish::NUMBERS {
            // Sleeves are as large as they are.
            let sized = f.pattern != Pattern::Solid && w.has_pattern() && !(f.pattern == Pattern::TwoTone && slot != "bottom");
            if name == "pattern_scale" && !sized || slot == "shoes" && matches!(name, "seams" | "ragged" | "holes") || is_on_head(slot) && matches!(name, "ragged" | "holes") || !w.has_cloth() && matches!(name, "seams" | "texture") {
                continue;
            }
            // How stains and holes are, once there are any.
            if matches!(name, "stain_size" | "stain_place" | "stain_wet") && f.stain <= 0.0 || matches!(name, "hole_size" | "hole_place") && f.holes <= 0.0 || name == "scatter" && f.stain <= 0.0 && f.holes <= 0.0 && f.ragged <= 0.0 {
                continue;
            }
            if name == "stain" {
                rows.push(self.heading("Stains and tears", cx));
            }
            if let Some((.., state)) = self.fits.iter().find(|x| x.0 == slot && x.1 == name) {
                let value = f.get(name).unwrap_or(0.0) * 100.0;
                let changed = self.same_garment(slot) && (sits(&self.saved.wear, slot, name) - value / 100.0).abs() > 1e-4;
                rows.push(self.slider_row(label, state, if least(name) == 0.0 { format!("{value:.0}") } else { format!("{value:+.0}") }, changed, cx).into_any_element());
            }
            if name == "stain"
                && f.stain > 0.0
                && let Some((_, state)) = self.seconds.iter().find(|s| (STAINS..TRIMS).contains(&s.0) && SLOTS[s.0 - STAINS].0 == slot)
            {
                let picker = ColorPicker::new(state).xsmall().featured_colors(FILTH.iter().map(|c| shown(Color(*c))).collect()).accessibility_label("The stains' colour");
                rows.push(row("Stain colour").child(picker).into_any_element());
            }
        }
        rows
    }

    /// A slot: what is in it, and its colour.
    fn slot_row(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let (slot, label, _) = SLOTS[i];
        let worn = self.doc.wear.get(slot);
        let known = worn.as_ref().map(|w| item(slot, &w.id));
        let name = match (&worn, known) {
            (None, _) if self.doc.wear.get("whole").is_some() && matches!(slot, "top" | "bottom") => "In whole body".to_string(),
            // What is drawn there all the same.
            (None, _) if is_under(slot) && ["whole", &slot["under_".len()..]].iter().all(|s| self.doc.wear.get(s).is_none()) => "None (plain cover)".to_string(),
            (None, _) => "None".to_string(),
            (_, Some(Some(x))) => x.name.clone(),
            (Some(w), _) => format!("{} (missing)", w.id),
        };
        let (me, now) = (cx.entity().downgrade(), worn.as_ref().map(|w| w.id.clone()));
        let colored = own_colors(slot) && worn.as_ref().is_some_and(|w| w.color.is_some());
        let pick = Button::new(("cv-wear", i)).ghost().xsmall().label(name).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
            let choice = |name: String, id: Option<&'static str>| {
                let me = me.clone();
                PopupMenuItem::new(name).checked(now.as_deref() == id).on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| v.put_on(slot, id, window, cx));
                })
            };
            menu = menu.scrollable(true);
            if slot != "eyes" {
                menu = menu.item(choice("None".into(), None));
            }
            if colored {
                let me = me.clone();
                menu = menu.item(PopupMenuItem::new("Original colours").on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| v.uncolor(i, window, cx));
                }));
            }
            menu = menu.separator();
            let (own, rest): (Vec<_>, Vec<_>) = items().iter().filter(|x| x.slot == slot && (!x.is_old() || now.as_deref() == Some(&x.id))).partition(|x| x.is_cut());
            if !own.is_empty() {
                menu = menu.label(if is_under(slot) { "Painted on, small to full" } else { "Cut to fit, with every control" });
                for x in own {
                    menu = menu.item(choice(x.name.clone(), Some(&x.id)));
                }
                if !rest.is_empty() {
                    menu = menu.separator().label("As they were made");
                }
            }
            let (owed, free): (Vec<_>, Vec<_>) = rest.into_iter().partition(|x| x.needs_credit());
            for x in free {
                menu = menu.item(choice(x.name.clone(), Some(&x.id)));
            }
            if !owed.is_empty() {
                menu = menu.separator().label("Must be credited in your game");
            }
            for x in owed {
                menu = menu.item(choice(format!("{}  ({})", x.name, x.author), Some(&x.id)));
            }
            menu
        });
        let start = match slot {
            "eyes" => IRIS.to_vec(),
            _ if is_clothes(slot) => CLOTH.to_vec(),
            _ => HAIR.to_vec(),
        };
        let color = ColorPicker::new(&self.colors[i]).xsmall().featured_colors(start.into_iter().map(|c| shown(Color(c))).collect()).accessibility_label(format!("{label} colour"));
        // In the colours it was made in, there is no one colour to show.
        let color = if worn.as_ref().is_some_and(|w| w.color.is_none()) { color.icon(gpui_kit::assets::IconName::Palette) } else { color };
        div()
            .flex_none()
            .px(px(6.))
            .h(px(26.))
            .flex()
            .items_center()
            .map(|d| if self.narrow { d.gap_0p5() } else { d.gap_2() })
            .child(div().flex_none().w(px(if self.narrow { 80. } else { 112. })).truncate().child(label))
            .child(div().flex_1().min_w_0().flex().overflow_hidden().child(pick))
            // Elsewhere than its own place in the Outfit tab: a way there.
            .when(slot_tab(slot) == Tab::Outfit && known.flatten().is_some() && !self.editing(slot), |d| {
                let made = worn.as_ref().is_some_and(|w| w.finish.is_some());
                let tip = if made { "Its fit, cut, fabric, pattern and wear" } else { "How it sits: tighter or looser, shorter or longer" };
                d.child(Button::new(("cv-fit", i)).ghost().xsmall().label("Edit").tooltip(tip).on_click(cx.listener(move |v, _, window, cx| v.edit_garment(slot, window, cx))))
            })
            .when(known.flatten().is_some(), |d| d.child(div().flex_none().child(color)))
    }

    fn panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let border = cx.theme().border;
        let s = &self.doc.settings;
        let searching = !self.query.trim().is_empty();
        let mut rows: Vec<AnyElement> = vec![];
        if searching {
            self.found_rows(&mut rows, cx);
        } else if self.changed_only {
            self.changed_rows(&mut rows, cx);
        } else {
            if self.clip.is_some() && self.group("Animation", 0, &[], &mut rows, cx) {
                rows.extend(self.motion_rows(cx));
            }
            if self.is_googles() {
                self.google_rows(&mut rows, cx);
            }
            if self.simple {
                self.simple_rows(&mut rows, cx);
            } else {
                self.tab_rows(&mut rows, cx);
            }
        }
        let changes = self.changed_sliders().len() + self.changed_slots().len() + usize::from(self.doc.tattoos != self.saved.tattoos) + usize::from(self.doc.settings.creases() != self.saved.settings.creases()) + usize::from(self.doc.faces != self.saved.faces);
        let changed = Button::new("cv-changed")
            .ghost()
            .xsmall()
            .label(format!("Changed {changes}"))
            .selected(self.changed_only && !searching)
            .tooltip("Only what changed since the last save, each with a way back")
            .on_click(cx.listener(|v, _, _, cx| {
                v.changed_only = !v.changed_only;
                v.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }));
        let tabs = TABS.iter().enumerate().map(|(i, (tab, name))| {
            let tab = *tab;
            Button::new(("cv-tab", i)).ghost().xsmall().label(*name).selected(!searching && !self.changed_only && self.tab == tab).on_click(cx.listener(move |v, _, window, cx| v.open_tab(tab, window, cx)))
        });
        let views = [(true, "Simple", "What they are and how they are drawn, with the sliders that matter most for it"), (false, "Advanced", "Every slider there is")].map(|(simple, label, what)| {
            Button::new(label).ghost().small().flex_1().label(label).tooltip(what).selected(self.simple == simple && !searching && !self.changed_only).on_click(cx.listener(move |v, _, window, cx| v.show_simple(simple, window, cx)))
        });
        let top = div()
            .flex_none()
            .px_2()
            .pt_2()
            .pb_1()
            .flex()
            .flex_col()
            .gap_1()
            .border_b_1()
            .border_color(border)
            .child(div().flex().gap_1().children(views))
            .child(div().flex().items_center().gap_1().child(div().flex_1().min_w_0().child(Input::new(&self.find).xsmall().cleanable(true))).child(changed))
            .when(!self.simple, |d| d.child(div().flex().flex_wrap().gap_0p5().children(tabs)));
        let usual = cx.listener(|v, _: &ClickEvent, window, cx| v.change(CharacterDoc { settings: Settings::default().on_model_of(&v.doc.settings), kind: None, ..v.doc.clone() }, window, cx));
        let body = div()
            .id("cv-rows")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p_2()
            .flex()
            .flex_col()
            .children(rows)
            .child(div().flex_none().pt_2().child(Button::new("cv-usual").ghost().xsmall().label("Back to average").tooltip("Every slider back to average; what is worn stays").disabled(*s == Settings::default().on_model_of(s)).on_click(usual)));
        div()
            .id("cv-panel")
            .flex_none()
            .map(|d| if self.narrow { d.w_full().h(relative(0.45)).border_t_1() } else { d.w(PANEL).h_full().border_r_1() })
            .border_color(border)
            .flex()
            .flex_col()
            .text_size(px(LIST_SMALL))
            .child(top)
            .child(body)
    }

    fn stage(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let me = cx.entity().downgrade();
        let frame = self.frame.clone();
        let narrow = self.narrow;
        // The picture takes half of what is beside the sliders.
        let beside = self.beside();
        let shares = if beside && !self.matching.stacked { 2.0 } else { 1.0 };
        let canvas = canvas(
            move |bounds, window, cx| {
                let s = window.scale_factor();
                let dots = |p: Pixels| ((p / px(1.0)) * s).round().max(0.0) as u32;
                let size = (dots(bounds.size.width), dots(bounds.size.height));
                let me = me.clone();
                // The whole tab's width, whichever way it is laid out now.
                let tab = bounds.size.width * shares + if narrow { px(0.) } else { PANEL };
                cx.defer(move |cx| {
                    let _ = me.update(cx, |v, cx| {
                        let tall = bounds.size.height * if beside && shares == 1.0 { 2.0 } else { 1.0 };
                        let stacked = tall > bounds.size.width * shares;
                        if beside && v.matching.stacked != stacked {
                            v.matching.stacked = stacked;
                            return cx.notify();
                        }
                        if v.narrow != is_narrow(tab) {
                            v.narrow = is_narrow(tab);
                            return cx.notify();
                        }
                        v.stage_at = bounds.origin;
                        v.resized(size, s, cx)
                    });
                });
            },
            move |bounds, _, window, _| {
                if let Some(img) = frame {
                    let _ = window.paint_image(bounds, bounds, Corners::default(), img, 0, false);
                }
            },
        )
        .size_full();
        let handles = self.handle_dots(cx);
        let ink = self.ink_dot(cx);
        let press = |pan: bool| {
            cx.listener(move |v: &mut Self, e: &MouseDownEvent, window, cx| {
                window.focus(&v.focus, cx);
                if !pan && !e.modifiers.shift && !e.modifiers.alt && v.take_comb(e.position, cx) {
                    return;
                }
                if e.click_count >= 2 && !pan {
                    return v.look_from(0.0, 0.0, false, cx);
                }
                v.wrinkles.pressed = (!pan).then_some(e.position);
                v.drag = Some((e.position, pan || e.modifiers.shift || e.modifiers.alt));
                cx.notify();
            })
        };
        let (left, right) = (press(false), press(true));
        let release = || {
            cx.listener(|v: &mut Self, e: &MouseUpEvent, window, cx| {
                v.click_crease(e.position, cx);
                v.let_go_comb(window, cx);
                v.let_go_hand(cx);
                v.let_go_handle(cx);
                v.let_go_ink(cx);
                if v.drag.take().is_some() {
                    cx.notify();
                }
            })
        };
        let accent = cx.theme().blue;
        let dots = [0, 1].into_iter().filter_map(|side| Some((side, self.hand_at(side)?))).map(|(side, at)| {
            let held = self.grip.as_ref().is_some_and(|g| g.side == side);
            div()
                .id(("cv-hand", side))
                .absolute()
                .left(at.x - px(8.))
                .top(at.y - px(8.))
                .size(px(16.))
                .rounded_full()
                .border_2()
                .border_color(white())
                .shadow_sm()
                .bg(accent.opacity(if held { 0.9 } else { 0.6 }))
                .hover(|d| d.bg(accent))
                .cursor(if held { CursorStyle::ClosedHand } else { CursorStyle::PointingHand })
                .when(!held, |d| d.tooltip(move |window, cx| Tooltip::new(format!("Drag to move the {} in the whole animation", HANDS[side])).build(window, cx)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |v, e: &MouseDownEvent, window, cx| {
                        window.focus(&v.focus, cx);
                        v.take(side, e.position, cx);
                        cx.stop_propagation();
                    }),
                )
        });
        let dots: Vec<_> = dots.collect();
        div()
            .id("cv-stage")
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .map(|d| if self.narrow || self.beside() && self.matching.stacked { d.w_full() } else { d.h_full() })
            .overflow_hidden()
            .cursor(if self.drag.is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
            .child(canvas)
            .children(self.laid_over())
            .children(self.comb_lines(cx))
            .children(dots)
            .children(handles)
            .children(ink)
            .children(self.crease_dot(cx))
            .on_mouse_down(MouseButton::Left, left)
            .on_mouse_down(MouseButton::Right, right)
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, window, cx| {
                if v.pulling() {
                    return if e.pressed_button.is_some() { v.drag_handle(e.position, window, cx) } else { v.let_go_handle(cx) };
                }
                if v.inking.held.is_some() {
                    return if e.pressed_button.is_some() { v.drag_ink(e.position, cx) } else { v.let_go_ink(cx) };
                }
                if v.grip.is_some() {
                    return if e.pressed_button.is_some() { v.drag_hand(e.position, cx) } else { v.let_go_hand(cx) };
                }
                if v.holds_comb() && e.pressed_button.is_none() {
                    return v.let_go_comb(window, cx);
                }
                if v.combing() && v.drag.is_none() {
                    return v.move_comb(e.position, cx);
                }
                let Some((last, pan)) = v.drag else { return };
                if e.pressed_button.is_none() {
                    v.drag = None;
                    cx.notify();
                    return;
                }
                let (dx, dy) = ((e.position.x - last.x) / px(1.0), (e.position.y - last.y) / px(1.0));
                v.drag = Some((e.position, pan));
                let height = v.size.1 as f32 / v.scale.max(1.0);
                if let Some(o) = v.orbit.as_mut() {
                    if pan { o.pan(dx, dy, height) } else { o.turn(dx, dy) }
                }
                v.request(cx);
            }))
            .on_mouse_up(MouseButton::Left, release())
            .on_mouse_up(MouseButton::Right, release())
            .on_mouse_up_out(MouseButton::Left, release())
            .on_mouse_up_out(MouseButton::Right, release())
            .on_scroll(cx.listener(|v, e: &ScrollEvent, _, cx| {
                let dy = e.delta.pixel_delta(px(16.)).y / px(1.0);
                if let Some(o) = v.orbit.as_mut() {
                    o.zoom(dy / 40.0);
                }
                v.request(cx);
            }))
    }
}

impl Focusable for CharacterView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CharacterView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, fg, muted) = (cx.theme().background, cx.theme().foreground, cx.theme().muted_foreground);
        let root = div()
            .id("character-view")
            .key_context("CharacterView")
            .track_focus(&self.focus)
            .on_action(cx.listener(|v, _: &PoseUndo, window, cx| v.undo(window, cx)))
            .on_action(cx.listener(|v, _: &PoseRedo, window, cx| v.redo(window, cx)))
            .on_action(cx.listener(|v, _: &Save, _, cx| v.save(cx)))
            // "/" searches all controls, unless something that takes typing has the keys.
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "/" && !e.keystroke.modifiers.modified() && v.focus.is_focused(window) {
                    v.find.update(cx, |s, cx| s.focus(window, cx));
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(bg)
            .text_color(fg);
        if let Some(e) = &self.failed {
            return root.child(div().flex_1().flex().items_center().justify_center().p_4().text_sm().text_color(muted).child(format!("Couldn't open {}: {e}", self.path.display())));
        }
        let over = if self.look.dark { hsla(0., 0., 0.85, 0.85) } else { hsla(0., 0., 0.15, 0.75) };
        let foot = div()
            .absolute()
            .left(px(10.))
            .right(px(10.))
            .bottom(px(8.))
            .flex()
            .gap_2()
            .text_xs()
            .text_color(over)
            // No room for both on one line in the side column: what happened goes above.
            .when(self.narrow, |d| d.flex_col().gap_0())
            .when(!self.narrow || self.note.is_some(), |d| {
                let said = div().min_w_0().child(self.note.clone().unwrap_or_else(|| "Drag: turn · Shift-drag: pan · Scroll: zoom".into()));
                d.child(if self.narrow { said.line_clamp(3) } else { said.flex_1().truncate() })
            })
            .child(div().flex_none().child(format!("{:.2} m · {} triangles · {:.0} ms", self.height, thousands(self.triangles), self.ms)));
        let (bar, panel, stage) = (self.toolbar(cx), self.panel(cx), self.stage(cx));
        let body = div().flex_1().min_h_0().flex();
        let stage = stage.child(foot).when(self.frame.is_none(), |d| {
            // Their first picture takes a moment: skin, hair and clothes are made for them.
            d.child(div().absolute().inset_0().flex().items_center().justify_center().text_sm().text_color(muted).child("Getting them ready…"))
        });
        let seen = if self.beside() { div().flex_1().min_w_0().min_h_0().flex().when(self.matching.stacked, |d| d.flex_col()).child(self.picture_pane(cx)).child(stage).into_any_element() } else { stage.into_any_element() };
        root.child(bar).children(self.naming_row(cx)).child(if self.narrow { body.flex_col().child(seen).child(panel) } else { body.child(panel).child(seen) })
    }
}

impl BasePanel for CharacterView {
    fn panel_name(&self) -> &'static str {
        "Character"
    }
    fn on_removed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(CharacterEvent::Closed);
    }
    fn set_active(&mut self, active: bool, window: &mut Window, cx: &mut Context<Self>) {
        if active {
            self.sync(window, cx);
            self.find_looks(cx);
            cx.emit(CharacterEvent::Activated);
        } else {
            // Behind another tab, nothing needs drawing.
            self.pause(cx);
        }
    }
    fn dump(&self, _: &App) -> PanelState {
        let mut s = PanelState::new(self.panel_name());
        s.info = PanelInfo::panel(serde_json::json!({ "path": self.path }));
        s
    }
}

impl Panel for CharacterView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Character".into());
        let name = if self.dirty() { format!("{name} •") } else { name };
        div().flex().items_center().gap_1().child(Icon::new(gpui_kit::assets::IconName::PersonStanding).xsmall()).child(div().max_w(px(180.)).truncate().child(name)).when(self.is_googles(), |d| d.child(div().text_xs().opacity(0.6).child("Google")))
    }
    fn inner_padding(&self, _: &App) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use gpui_kit::{AppContext, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions, px, size};
    use wundur_human::{CharacterDoc, Settings, Wear};

    use super::{Answer, Ask, CharacterView, Frame, HOME, Look, Part, Path, draw, is_character};

    #[test]
    fn only_character_files_open_here() {
        assert!(is_character(Path::new("a/Hero.Character.json")) && !is_character(Path::new("a/character.json")));
    }

    /// Of the frames asked for while it is busy only the newest is drawn; animations it can't
    /// read are said so and drawing goes on; it ends when nobody can ask.
    #[test]
    fn the_drawing_thread_draws_the_newest_and_survives_bad_clips() {
        let (ask, asks) = mpsc::channel();
        let (answer, answers) = async_channel::unbounded();
        let frame = |width| Ask::Frame(Box::new(Frame { settings: Settings::default(), wear: Default::default(), tattoos: vec![], dir: Default::default(), inked: None, inks: false, creased: None, clip: Some((3, 0.5)), does: super::Does { shut: 1.0, says: vec![("viseme_aa", 1.0)], looks: vec![("Angry", 1.0)], ..Default::default() }, held: false, faces: Default::default(), rules: Some(Default::default()), orbit: None, from: HOME, long: false, part: Part::Face, look: Look::default(), width, height: 40 }));
        ask.send(frame(30)).unwrap();
        ask.send(Ask::Clips(Some("/nowhere/walks.glb".into()))).unwrap();
        ask.send(frame(50)).unwrap();
        drop(ask);
        draw(asks, answer);
        assert!(matches!(answers.recv_blocking(), Ok(Answer::Clips(Err(e))) if e.contains("walks.glb")));
        let Ok(Answer::Frame { image, orbit, triangles, .. }) = answers.recv_blocking() else { panic!("no frame") };
        assert_eq!(image.size(0).width.0, 50);
        assert!(orbit.distance > 1.0 && triangles > 20_000);
        assert!(answers.recv_blocking().is_err());
    }

    /// The one chosen is found on the body, and the skin under a pointer is where it was drawn.
    #[test]
    fn a_tattoo_is_found_where_it_is_drawn() {
        let (ask, asks) = mpsc::channel();
        let (answer, answers) = async_channel::unbounded();
        let t = super::Tattoo::new(wundur_human::tattoo::Art::Design("sun".into()), "chest");
        let (w, h) = (90, 120);
        let frame = |from| Ask::Frame(Box::new(Frame { settings: Settings::default(), wear: Default::default(), tattoos: vec![t.clone()], dir: Default::default(), inked: Some(0), inks: true, creased: None, clip: None, does: Default::default(), held: false, faces: Default::default(), rules: None, orbit: None, from, long: false, part: Part::Body, look: Look::default(), width: w, height: h }));
        let thread = std::thread::spawn(move || draw(asks, answer));
        ask.send(frame(HOME)).unwrap();
        let Ok(Answer::Frame { mark: Some(m), wrong, .. }) = answers.recv_blocking() else { panic!("no mark") };
        assert!(m.seen && wrong.is_empty());
        let at = super::on_view(&m.camera, m.at, (w as f32, h as f32)).unwrap();
        ask.send(Ask::Under(at.x / px(w as f32), at.y / px(h as f32))).unwrap();
        let Ok(Answer::Under(Some(spot))) = answers.recv_blocking() else { panic!("no skin there") };
        let mut moved = t.clone();
        moved.move_to(spot);
        assert!(moved.place == "chest" && moved.right.abs() < 0.004 && moved.up.abs() < 0.004, "{moved:?}");
        ask.send(Ask::Under(0.01, 0.01)).unwrap();
        assert!(matches!(answers.recv_blocking(), Ok(Answer::Under(None))));
        // From behind it is out of sight.
        ask.send(frame((180.0, 6.0))).unwrap();
        assert!(matches!(answers.recv_blocking(), Ok(Answer::Frame { mark: Some(m), .. }) if !m.seen));
        drop(ask);
        thread.join().unwrap();
    }

    /// A clone has what is seen, and the one it is of stays unsaved as it was; renamed or saved
    /// as another, the tab goes on with that file, and the old one stays as it was saved.
    #[gpui_kit::test]
    async fn it_is_cloned_renamed_and_saved_as(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!("wundur-character-copies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let at = |n: &str| dir.join(format!("{n}.character.json"));
        CharacterDoc { clips: Some("walk.glb".into()), ..CharacterDoc::default() }.write(&at("ada")).unwrap();
        let mut views = vec![];
        let handle = cx.update(|cx| {
            let bounds = Bounds { origin: Default::default(), size: size(px(900.), px(600.)) };
            let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
            gpui_kit::open_window(options, cx, |window, cx| {
                let v = cx.new(|cx| CharacterView::new(at("ada"), window, cx));
                views.push(v.clone());
                v
            })
            .unwrap()
            .0
        });
        let v = views[0].clone();
        let run = |line: &str, cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.command(line, window, cx))).unwrap();
        let waist = |n: &str| CharacterDoc::read(&at(n)).unwrap().settings.of("waist");
        run("set waist -0.5", cx);
        assert!(run("clone", cx).ends_with("ada-1.character.json") && run("clone", cx).ends_with("ada-2.character.json"));
        assert_eq!((waist("ada"), waist("ada-1")), (wundur_human::bodies::fresh().of("waist"), -0.5));
        cx.update(|cx| assert!(v.read(cx).dirty() && v.read(cx).path == at("ada")));
        // Not over another.
        assert!(run("rename ada-1", cx).contains("already exists"));
        run("ask-name", cx);
        run("rename Ada in red", cx);
        assert!(!at("ada").exists() && waist("Ada in red") == wundur_human::bodies::fresh().of("waist"));
        run("save-as sub/eva", cx);
        assert_eq!((waist("Ada in red"), waist("sub/eva")), (wundur_human::bodies::fresh().of("waist"), -0.5));
        cx.update(|cx| assert!(!v.read(cx).dirty() && v.read(cx).path == at("sub/eva")));
        assert_eq!(CharacterDoc::read(&at("sub/eva")).unwrap().clips_path(&dir.join("sub")).unwrap(), dir.join("walk.glb"));
        // A name that was completed was not asked about.
        run("set waist 0.25", cx);
        run("save-as ../ada-1", cx);
        assert_eq!((waist("ada-1"), waist("sub/eva")), (-0.5, -0.5));
        run("save", cx);
        assert_eq!(waist("sub/eva"), 0.25);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One look for a cast: those open are changed in their tabs, the others in their files, and
    /// all get their own back.
    #[gpui_kit::test]
    async fn a_look_is_given_to_a_cast_and_taken_back(cx: &mut TestAppContext) {
        use crate::character_cast::{call, given};
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!("wundur-character-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let at = |n: &str| dir.join(format!("{n}.character.json"));
        let made = |n: &str, set: &[(&str, f32)]| CharacterDoc { settings: set.iter().fold(Settings::default(), |s, (id, v)| s.with(id, *v)), ..CharacterDoc::default() }.write(&at(n)).unwrap();
        made("ada", &[("age", 61.0), ("outline", 0.5), ("paint_lines", 0.7)]);
        made("bo", &[("age", 30.0), ("outline", 0.1)]);
        made("cy", &[("age", 40.0)]);
        std::fs::write(at("bad"), "{ half").unwrap();
        let mut views = vec![];
        let handle = cx.update(|cx| {
            let bounds = Bounds { origin: Default::default(), size: size(px(900.), px(600.)) };
            let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
            gpui_kit::open_window(options, cx, |window, cx| {
                for n in ["ada", "bo"] {
                    let v = cx.new(|cx| CharacterView::new(at(n), window, cx));
                    crate::character_tools::opened(v.downgrade(), v.entity_id(), window.window_handle(), cx);
                    views.push(v);
                }
                views[0].clone()
            })
            .unwrap()
            .0
        });
        let (ada, bo) = (views[0].clone(), views[1].clone());
        let run = |v: &Entity<CharacterView>, line: &str, cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.command(line, window, cx))).unwrap();
        let of = |n: &str| { let s = CharacterDoc::read(&at(n)).unwrap().settings; (s.of("age"), s.of("outline"), s.of("paint_lines")) };
        let tool = |args: serde_json::Value, cx: &mut TestAppContext| cx.update(|cx| call(&dir, &args, cx));

        // From the panel: Ada's, whatever ending was typed, to all.
        run(&ada, &format!("look save {}", dir.join("noir").display()), cx);
        assert!(dir.join("noir.look.json").is_file());
        run(&bo, "set waist -0.5", cx);
        run(&ada, "look give 1", cx);
        cx.run_until_parked();
        let note = cx.update(|cx| ada.read(cx).note.clone()).unwrap();
        assert!(note.contains("Changed 1: cy.") && note.contains("in the tab: bo.") && note.contains("already: ada.") && note.contains("Not changed: bad ("), "{note}");
        assert_eq!((of("cy"), std::fs::read_to_string(at("bad")).unwrap().as_str()), ((40.0, 0.5, 0.7), "{ half"));
        // Bo's had more that wasn't saved: it is in the tab, and a step to undo.
        assert_eq!(of("bo"), (30.0, 0.1, 0.0));
        cx.update(|cx| { let v = bo.read(cx); assert!(v.doc.settings.of("outline") == 0.5 && v.doc.settings.of("waist") == -0.5 && v.dirty() && v.undo.len() == 2); });
        run(&bo, "save", cx);
        // What changed since stays when they get their own back.
        let mut cy = CharacterDoc::read(&at("cy")).unwrap();
        cy.settings.set("age", 44.0);
        cy.write(&at("cy")).unwrap();
        run(&ada, "look back", cx);
        cx.run_until_parked();
        assert_eq!((of("cy"), of("bo"), of("ada")), ((44.0, 0.0, 0.0), (30.0, 0.1, 0.0), (61.0, 0.5, 0.7)));
        assert_eq!(cx.update(|cx| given(cx)), 0);
        run(&bo, "look use 1", cx);
        cx.update(|cx| assert!(bo.read(cx).doc.settings.of("outline") == 0.5 && bo.read(cx).dirty()));

        // An agent's: changed, one slider left to each, and given to one.
        let said = tool(serde_json::json!({ "look": "noir", "settings": { "outline": 0.25, "paint_lines": null }, "to": ["cy.character.json"] }), cx).unwrap();
        assert!(said.contains("Saved noir.look.json") && said.contains("outline 0.25") && said.contains("left to each character: paint_lines") && said.contains("Changed 1: cy."), "{said}");
        assert_eq!(of("cy"), (44.0, 0.25, 0.0));
        assert!(tool(serde_json::json!({ "undo": true }), cx).unwrap().contains("cy") && of("cy") == (44.0, 0.0, 0.0));
        assert!(tool(serde_json::json!({ "look": "soft", "from": "bo.character.json" }), cx).unwrap().contains("Saved soft.look.json"));
        cx.update(|cx| assert_eq!(ada.read(cx).world_looks(), ["noir", "soft"]));
        let kept = std::fs::read(dir.join("noir.look.json")).unwrap();
        for (args, says) in [
            (serde_json::json!({}), "Which look"),
            (serde_json::json!({ "undo": true }), "no look to take back"),
            (serde_json::json!({ "look": "grim" }), "There: noir, soft"),
            (serde_json::json!({ "look": "noir", "settings": { "age": 3 } }), "A look has no \"age\""),
            (serde_json::json!({ "look": "noir", "settings": { "ink": 3 } }), "0 to 1"),
            (serde_json::json!({ "look": "noir", "settings": { "ink": 1 }, "to": ["dan.character.json"] }), "no such"),
        ] {
            let e = tool(args, cx).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
        assert_eq!(std::fs::read(dir.join("noir.look.json")).unwrap(), kept);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A drag is one step to undo; saving writes the file; a file it can't read is never
    /// written over.
    #[gpui_kit::test]
    async fn sliders_undo_and_save(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!("wundur-character-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, bad) = (dir.join("a.character.json"), dir.join("b.character.json"));
        std::fs::write(&path, "").unwrap();
        std::fs::write(&bad, "{ not json").unwrap();
        let mut views = vec![];
        let handle = cx.update(|cx| {
            let bounds = Bounds { origin: Default::default(), size: size(px(700.), px(500.)) };
            let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
            gpui_kit::open_window(options, cx, |window, cx| {
                views.push(cx.new(|cx| CharacterView::new(bad.clone(), window, cx)));
                let v = cx.new(|cx| CharacterView::new(path.clone(), window, cx));
                views.push(v.clone());
                v
            })
            .unwrap()
            .0
        });
        let (broken, v) = (views[0].clone(), views[1].clone());
        let run = |v: &Entity<CharacterView>, line: &str, cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.command(line, window, cx))).unwrap();
        for at in ["30", "45", "60"] {
            run(&v, &format!("drag age {at}"), cx);
        }
        run(&v, "set age 61", cx);
        run(&v, "set waist -0.5", cx);
        cx.update(|cx| assert_eq!((v.read(cx).undo.len(), v.read(cx).dirty()), (2, true)));
        // Shut eyes are only looked at: nothing to undo or save.
        run(&v, "shut 1", cx);
        cx.update(|cx| assert_eq!((v.read(cx).shut, v.read(cx).undo.len()), (1.0, 2)));
        // So is speaking, which opening the mouth by hand ends.
        run(&v, "talk", cx);
        cx.update(|cx| assert!(v.read(cx).talk.is_some() && v.read(cx).talker.is_some()));
        run(&v, "open 0.5", cx);
        cx.update(|cx| {
            let v = v.read(cx);
            assert!(v.talk.is_none() && v.talker.is_none() && v.undo.len() == 2);
            assert_eq!(v.panel_view().does.says, [("jawOpen", 0.5)]);
        });
        // And a face, which comes on little by little; a new one, and one changed, are the character's.
        run(&v, "mood angry 0.8", cx);
        cx.update(|cx| {
            let v = v.read(cx);
            assert!(v.undo.len() == 2 && v.panel_view().does.looks == [("Angry", 0.8)] && v.looking().is_empty());
        });
        run(&v, "mood alive", cx);
        cx.update_window(handle, |_, _, cx| v.update(cx, |v, cx| {
            assert!(v.move_on(0.05, cx) && v.looking().iter().any(|f| f.0 == "Angry" && f.1 > 0.2 && f.1 < 0.6));
            (0..8).for_each(|_| { v.move_on(0.15, cx); });
            assert!(v.looking().contains(&("Angry", 0.8)) && v.looking().iter().any(|f| f.0 == "Blink"));
        })).unwrap();
        run(&v, "mood alive off", cx);
        cx.update_window(handle, |_, _, cx| v.update(cx, |v, cx| assert!(!v.move_on(0.01, cx)))).unwrap();
        run(&v, "mood part jawOpen 0.2", cx);
        run(&v, "mood new Sly one", cx);
        run(&v, "mood part mouthSmileLeft 0.5", cx);
        run(&v, "mood call Foxy", cx);
        cx.update(|cx| {
            let v = v.read(cx);
            assert_eq!((v.undo.len(), v.panel_view().does.looks, v.doc.faces.keys().cloned().collect::<Vec<_>>()), (6, vec![("Foxy", 1.0)], vec!["Angry".to_string(), "Foxy".into()]));
            assert!(v.doc.faces["Foxy"]["mouthSmileLeft"] == 0.5 && v.doc.faces["Foxy"]["jawOpen"] == 0.2 && !v.doc.faces["Angry"].contains_key("mouthSmileLeft"));
        });
        assert!(run(&v, "mood call sad", cx).contains("already") && run(&v, "mood hungry", cx).contains("Determined") && run(&v, "mood part tail 1", cx).contains("no part"));
        run(&v, "mood angry", cx);
        // As everyone has it again, it is nobody's own; and one that is gone is taken off.
        run(&v, "mood part jawOpen 0", cx);
        cx.update(|cx| assert!(v.read(cx).doc.faces.keys().eq(["Foxy"])));
        // The version of a face to talk with is made once.
        for _ in 0..2 {
            run(&v, "mood shocked", cx);
            run(&v, "mood talk", cx);
        }
        cx.update(|cx| assert!(v.read(cx).undo.len() == 8 && v.read(cx).panel_view().does.looks == [("Shocked talking", 1.0)] && !v.read(cx).doc.faces["Shocked talking"].contains_key("jawOpen")));
        run(&v, "undo", cx);
        run(&v, "mood foxy", cx);
        (0..5).for_each(|_| drop(run(&v, "undo", cx)));
        cx.update(|cx| assert!(v.read(cx).doc.faces.is_empty() && v.read(cx).panel_view().does.looks.is_empty() && v.read(cx).undo.len() == 2));
        run(&v, "save", cx);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("shut"));
        let saved = CharacterDoc::read(&path).unwrap().settings;
        assert_eq!((saved.of("age"), saved.of("waist")), (61.0, -0.5));
        run(&v, "undo", cx);
        run(&v, "undo", cx);
        cx.update(|cx| assert_eq!(v.read(cx).doc.settings, wundur_human::bodies::fresh()));
        run(&v, "redo", cx);
        cx.update(|cx| assert_eq!(v.read(cx).doc.settings.of("age"), 61.0));
        // What is worn: a choice and a colour are a step each, and brows follow the hair.
        let wears = |cx: &mut TestAppContext| cx.update(|cx| v.read(cx).doc.wear.all().map(|w| format!("{} {}", w.id, w.color.map_or("-".into(), |c| c.to_string()))).collect::<Vec<_>>());
        let usual = wears(cx);
        let steps = cx.update(|cx| v.read(cx).undo.len());
        run(&v, "wear hair braid01", cx);
        run(&v, "paint hair #c08040", cx);
        run(&v, "wear lashes none", cx);
        assert_eq!(wears(cx), ["brown -", "eyebrow001 #906030", "braid01 #c08040"]);
        cx.update(|cx| {
            assert_eq!(v.read(cx).undo.len(), steps + 3);
            assert_eq!(v.read(cx).colors[1].read(cx).value().map(super::chosen).unwrap().to_string(), "#906030");
        });
        assert!(run(&v, "wear hair wig99", cx).starts_with("no hair"));
        run(&v, "save", cx);
        assert_eq!(cx.update(|cx| v.read(cx).doc.clone()), CharacterDoc::read(&path).unwrap());
        for _ in 0..3 {
            run(&v, "undo", cx);
        }
        assert_eq!(wears(cx), usual);
        cx.update(|cx| assert_eq!(v.read(cx).colors[3].read(cx).value().map(super::chosen).unwrap().to_string(), "#4a3021"));
        // Clothes: a whole-body piece takes the place of both halves; a colour can be taken off
        // again; what must be credited is.
        run(&v, "wear top janexx_old_female_sweater", cx);
        run(&v, "wear bottom cortu_jeans_shorts", cx);
        run(&v, "paint top #203040", cx);
        assert_eq!(wears(cx)[4..], ["janexx_old_female_sweater #203040", "cortu_jeans_shorts -"]);
        let owed = run(&v, "credits", cx);
        assert!(owed.lines().count() == 1 && owed.contains("janexx") && owed.contains("CC BY"), "{owed}");
        run(&v, "paint top none", cx);
        assert_eq!(wears(cx)[4], "janexx_old_female_sweater -");
        run(&v, "paint eyes #406040", cx);
        assert_eq!(wears(cx)[0], "brown #406040");
        run(&v, "paint eyes none", cx);
        assert_eq!(wears(cx)[0], "brown -");
        run(&v, "wear whole male_worksuit01", cx);
        assert_eq!(wears(cx)[4..], ["male_worksuit01 -"]);
        assert_eq!(run(&v, "credits", cx), "");
        run(&v, "undo", cx);
        assert_eq!(wears(cx).len(), 6);
        // What Wundur cuts has its own controls, and each is a step to undo.
        run(&v, "wear top base_top", cx);
        run(&v, "fit top sleeve 0.5", cx);
        run(&v, "neck v", cx);
        let cut = |cx: &mut TestAppContext| cx.update(|cx| v.read(cx).doc.wear.get("top").and_then(|w| w.cut));
        assert!(cut(cx).is_some_and(|c| c.sleeve == 0.5 && c.neck == wundur_human::Neck::V));
        run(&v, "undo", cx);
        assert!(cut(cx).is_some_and(|c| c.sleeve == 0.5 && c.neck == wundur_human::Neck::Crew));
        ["has top collar on", "has top tucked on"].iter().for_each(|c| drop(run(&v, c, cx)));
        assert!(cut(cx).is_some_and(|c| c.collar && c.tucked && !c.cuff && c.sleeve == 0.5));
        assert!(run(&v, "has bottom collar on", cx).contains("nothing like"));
        run(&v, "has top collar off", cx);
        assert!(cut(cx).is_some_and(|c| !c.collar && c.tucked));
        (0..3).for_each(|_| drop(run(&v, "undo", cx)));
        assert!(cut(cx).is_some_and(|c| !c.collar && !c.tucked));
        // And what it is made of.
        let made = |cx: &mut TestAppContext| cx.update(|cx| v.read(cx).doc.wear.get("top").and_then(|w| w.finish).unwrap());
        ["fabric top denim", "pattern top plaid", "second top #102030", "fit top worn 0.5", "fit top pattern_scale -1"].iter().for_each(|c| drop(run(&v, c, cx)));
        use wundur_human::{Color, Fabric, Finish, Pattern};
        assert_eq!(made(cx), Finish { material: Fabric::Denim, pattern: Pattern::Plaid, second: Some(Color([16, 32, 48])), scale: -1.0, worn: 0.5, ..made(cx) });
        assert_eq!((made(cx).seams, made(cx).texture), (1.0, 0.4));
        (0..5).for_each(|_| drop(run(&v, "undo", cx)));
        assert_eq!(made(cx), Finish { seams: 1.0, texture: 0.4, ..Default::default() });
        run(&v, "undo", cx);
        run(&v, "undo", cx);
        assert_eq!(cut(cx), None);
        // A jacket goes over it, open with a zip until told otherwise.
        ["wear outer base_jacket", "has outer open off", "front outer buttons"].iter().for_each(|c| drop(run(&v, c, cx)));
        let over = |cx: &mut TestAppContext| cx.update(|cx| v.read(cx).doc.wear.get("outer").and_then(|w| w.cut));
        assert!(over(cx).is_some_and(|c| !c.open && c.collar && c.front == wundur_human::Front::Buttons));
        assert!(run(&v, "has outer hood on", cx).contains("nothing like"));
        (0..3).for_each(|_| drop(run(&v, "undo", cx)));
        assert_eq!(over(cx), None);
        // Tattoos: each change is a step; one put on is the one chosen.
        let inks = |cx: &mut TestAppContext| cx.update(|cx| v.read(cx).doc.tattoos.iter().map(|t| format!("{} {} {:.2}", t.name(), t.place, t.size)).collect::<Vec<_>>());
        run(&v, "tab skin", cx);
        for c in ["ink design lotus", "ink place left_calf", "ink size 0.2", "ink text Ada", "ink color #204060", "ink both"] {
            run(&v, c, cx);
        }
        assert_eq!(inks(cx), ["Lotus left calf 0.20", "“Ada” left calf 0.10", "“Ada” right calf 0.10"]);
        cx.run_until_parked();
        run(&v, "ink pick 1", cx);
        cx.update(|cx| assert!(v.read(cx).inking() && v.read(cx).inking.picked == Some(0)));
        run(&v, "ink off 2", cx);
        assert_eq!(inks(cx), ["Lotus left calf 0.20", "“Ada” right calf 0.10"]);
        for bad in ["ink pick 9", "ink place tail", "ink design skull"] {
            assert!(run(&v, bad, cx).starts_with("no"), "{bad}");
        }
        (0..7).for_each(|_| drop(run(&v, "undo", cx)));
        assert!(inks(cx).is_empty());
        cx.update(|cx| assert!(!v.read(cx).inking()));
        // An agent's change is a step of its own, saved with what the person had moved; what
        // else writes the file is taken in, and undo has what wasn't saved.
        run(&v, "set age 33", cx);
        let edit = |id: &'static str, to: f32, cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| {
                let doc = CharacterDoc { settings: v.doc.settings.with(id, to), ..v.doc.clone() };
                v.agent_change(doc, vec!["it".into()], window, cx).unwrap();
            })).unwrap()
        };
        edit("jaw", 0.5, cx);
        let disk = CharacterDoc::read(&path).unwrap();
        assert_eq!((disk.settings.of("age"), disk.settings.of("jaw")), (33.0, 0.5));
        cx.update(|cx| assert!(!v.read(cx).dirty() && v.read(cx).note.as_deref() == Some("The agent changed it")));
        // An agent undoes its own changes, never the person's.
        let agent_undo = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.agent_undo(window, cx).unwrap())).unwrap();
        edit("jaw", 0.7, cx);
        assert!(agent_undo(cx));
        run(&v, "set chin_width 0.5", cx);
        assert!(!agent_undo(cx));
        run(&v, "undo", cx);
        assert!(agent_undo(cx) && !agent_undo(cx));
        cx.update(|cx| assert_eq!((v.read(cx).doc.settings.of("age"), v.read(cx).doc.settings.of("jaw")), (33.0, 0.0)));
        run(&v, "set age 44", cx);
        CharacterDoc { settings: Settings::default().with("age", 70.0), ..disk }.write(&path).unwrap();
        cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.sync(window, cx))).unwrap();
        cx.update(|cx| assert_eq!((v.read(cx).doc.settings.of("age"), v.read(cx).dirty()), (70.0, false)));
        run(&v, "undo", cx);
        cx.update(|cx| assert_eq!((v.read(cx).doc.settings.of("age"), v.read(cx).dirty()), (44.0, true)));
        std::fs::write(&path, "{ half").unwrap();
        cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.sync(window, cx))).unwrap();
        cx.update(|cx| assert_eq!(v.read(cx).doc.settings.of("age"), 44.0));
        run(&broken, "set age 50", cx);
        run(&broken, "save", cx);
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui::test]
    async fn the_panel_finds_shows_what_changed_and_takes_it_back(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!("wundur-character-panel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.character.json");
        let start = CharacterDoc { settings: Settings::default().with("waist", -0.35).with("hips", 0.4), wear: Wear::default().with("top", "base_top").with("bottom", "base_bottom"), ..CharacterDoc::default() };
        start.write(&path).unwrap();
        let written = std::fs::read(&path).unwrap();
        let mut views = vec![];
        let handle = cx.update(|cx| {
            let bounds = Bounds { origin: Default::default(), size: size(px(900.), px(600.)) };
            let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
            gpui_kit::open_window(options, cx, |window, cx| {
                let v = cx.new(|cx| CharacterView::new(path.clone(), window, cx));
                views.push(v.clone());
                v
            })
            .unwrap()
            .0
        });
        let v = views[0].clone();
        let run = |line: &str, cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.command(line, window, cx))).unwrap();
        let shows = |cx: &mut TestAppContext| run("panel", cx).rsplit_once("shows ").map(|x| x.1.to_string()).unwrap();
        // Every tab and garment visited: nothing changes, and saving writes the same file.
        for t in ["face", "hair", "skin", "outfit", "style", "body"] {
            run(&format!("tab {t}"), cx);
            cx.run_until_parked();
        }
        for g in ["top", "bottom", "outer", "whole", "shoes", "colors"] {
            run(&format!("outfit {g}"), cx);
            cx.run_until_parked();
        }
        assert!(run("panel", cx).contains("(0 sliders, 0 slots)"));
        run("save", cx);
        assert_eq!(std::fs::read(&path).unwrap(), written);
        // Body starts with two groups open; a search finds across tabs, by other words too.
        run("tab body", cx);
        assert_eq!(shows(cx), "masculine age height muscle weight proportions bust firmness neckline_shape neckline_height mannequin natural_build natural_joints waist hips shoulders back abs definition seat chest_muscle lats belly chest_depth");
        run("find neck sloped", cx);
        assert_eq!(shows(cx), "neck_angle");
        run("tab face", cx);
        assert!(run("panel", cx).contains("find \"\""));
        // What changed, and a way back for each: restoring the waist leaves the hips.
        run("set waist 0.2", cx);
        run("set hips 0.6", cx);
        run("set nose_tip 0.5", cx);
        run("fit top sleeve 0.4", cx);
        run("wear outer base_jacket", cx);
        run("fit outer sleeve -0.5", cx);
        let sleeve = |slot: &str, cx: &mut TestAppContext| cx.update(|cx| v.read(cx).doc.wear.get(slot).and_then(|w| w.cut).map(|c| c.sleeve));
        // The jacket's sleeves are its own.
        assert_eq!((sleeve("top", cx), sleeve("outer", cx)), (Some(0.4), Some(-0.5)));
        run("changed on", cx);
        assert_eq!(shows(cx), "waist hips nose_tip");
        assert!(run("panel", cx).contains("(3 sliders, 2 slots)"));
        let steps = cx.update(|cx| v.read(cx).undo.len());
        run("restore waist", cx);
        let s = cx.update(|cx| v.read(cx).doc.settings);
        assert_eq!((s.of("waist"), s.of("hips")), (-0.35, 0.6));
        run("restore outer", cx);
        assert_eq!((sleeve("top", cx), sleeve("outer", cx)), (Some(0.4), None));
        cx.update(|cx| assert_eq!(v.read(cx).undo.len(), steps + 2));
        run("undo", cx);
        assert_eq!(sleeve("outer", cx), Some(-0.5));
        // A group back to average is one step; Back to average leaves what is worn.
        run("reset Torso and hips", cx);
        let s = cx.update(|cx| v.read(cx).doc.settings);
        assert_eq!((s.of("waist"), s.of("hips"), s.of("nose_tip")), (0.0, 0.0, 0.5));
        run("undo", cx);
        cx.update(|cx| assert_eq!(v.read(cx).doc.settings.of("hips"), 0.6));
        // Changing what is shown never changes the character.
        let before = cx.update(|cx| v.read(cx).doc.clone());
        ["changed off", "tab outfit", "outfit outer", "find jacket", "find", "tab skin"].iter().for_each(|c| drop(run(c, cx)));
        cx.update(|cx| assert_eq!(v.read(cx).doc, before));
        assert!(run("tab hats", cx).starts_with("no tab") && run("restore ears", cx).starts_with("nothing"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The simple view: a type and a style are steps to undo, what was moved by hand stays, and
    /// what was changed in the other view is told of.
    #[gpui::test]
    async fn the_simple_view_makes_types_and_hides_nothing(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!("wundur-character-simple-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.character.json");
        CharacterDoc { settings: Settings::default().with("nose_width", 0.3), ..CharacterDoc::default() }.write(&path).unwrap();
        let mut views = vec![];
        let handle = cx.update(|cx| {
            let bounds = Bounds { origin: Default::default(), size: size(px(900.), px(600.)) };
            let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
            gpui_kit::open_window(options, cx, |window, cx| {
                let v = cx.new(|cx| CharacterView::new(path.clone(), window, cx));
                views.push(v.clone());
                v
            })
            .unwrap()
            .0
        });
        let v = views[0].clone();
        let run = |line: &str, cx: &mut TestAppContext| {
            let said = cx.update_window(handle, |_, window, cx| v.update(cx, |v, cx| v.command(line, window, cx))).unwrap();
            cx.run_until_parked();
            said
        };
        let shows = |cx: &mut TestAppContext| run("panel", cx).rsplit_once("shows ").map(|x| x.1.to_string()).unwrap();
        let of = |id: &str, cx: &mut TestAppContext| cx.update(|cx| v.read(cx).doc.settings.of(id));
        let steps = |cx: &mut TestAppContext| cx.update(|cx| v.read(cx).undo.len());
        assert!(run("panel", cx).starts_with("simple") && shows(cx).starts_with("masculine age height"));
        // Somebody ready-made and another cut: a step each, and back to who was here.
        run("person walter", cx);
        run("haircut slicked back", cx);
        assert_eq!((of("masculine", cx), of("cut_gel", cx) > 0.5, steps(cx)), (1.0, true, 2));
        assert!(run("haircut mullet", cx).contains("no haircut"));
        run("undo", cx);
        run("undo", cx);
        assert_eq!((of("nose_width", cx), steps(cx)), (0.3, 0));
        run("type orc", cx);
        assert!(shows(cx).contains("tusk_long") && shows(cx).contains("horn_long") && shows(cx).split(' ').count() <= 21);
        assert_eq!((of("nose_width", cx), steps(cx)), (0.6, 1));
        // The sliders go along with how much of it there is, but for one moved by hand.
        run("set jaw_width 0.1", cx);
        run("much 0.5", cx);
        assert_eq!((of("jaw_width", cx), of("brow_ridge", cx), steps(cx)), (0.1, 0.5, 3));
        cx.update(|cx| {
            let v = v.read(cx);
            let i = wundur_human::SLIDERS.iter().position(|s| s.id == "brow_ridge").unwrap();
            assert_eq!((v.sliders[i].read(cx).value().end(), v.much.read(cx).value().end()), (0.5, 0.5));
        });
        run("draw comic", cx);
        assert!(of("ink", cx) == 1.0 && of("brow_ridge", cx) == 0.5);
        run("undo", cx);
        run("undo", cx);
        cx.update(|cx| assert_eq!(v.read(cx).much.read(cx).value().end(), 1.0));
        run("type elf", cx);
        assert_eq!((of("tusk_long", cx), of("nose_width", cx)), (0.0, -0.35));
        run("type human", cx);
        cx.update(|cx| assert_eq!(v.read(cx).doc.settings, Settings::default().with("nose_width", 0.3)));
        // What is off average elsewhere is told of, and is there to change.
        run("set tail_long 0.4", cx);
        assert_eq!(cx.update(|cx| v.read(cx).doc.moved_besides(&["nose_width"])), ["tail_long"]);
        // One of its own.
        run(&format!("type save {}", dir.join("Newt").display()), cx);
        assert!(dir.join("Newt.type.json").is_file());
        run("type human", cx);
        run("set tail_long 0", cx);
        run("type newt", cx);
        assert_eq!((of("tail_long", cx), cx.update(|cx| v.read(cx).doc.kind.as_ref().map(|k| k.name.clone()))), (0.4, Some("Newt".into())));
        assert!(run("type hat", cx).starts_with("no type") && run("draw hat", cx).starts_with("no style"));
        let before = cx.update(|cx| v.read(cx).doc.clone());
        run("another 7", cx);
        assert!(cx.update(|cx| v.read(cx).doc != before));
        run("undo", cx);
        assert!(cx.update(|cx| v.read(cx).doc == before));
        // A tab is the Advanced view's.
        run("tab face", cx);
        assert!(run("panel", cx).starts_with("advanced"));
        run("simple", cx);
        assert!(run("panel", cx).starts_with("simple"));
        run("save", cx);
        assert_eq!(CharacterDoc::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
