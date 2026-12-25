//! The face matched to a picture, and shaped by hand: the picture beside the character with
//! its marks to drag, the fit, how near it came, the picture laid over the face, and the
//! handles on the face itself.

use super::*;
use wundur_human::doc::Picture;
use wundur_human::likeness::{self, Marks};
use wundur_human::{HANDLES, handles};
use crate::character_tools::{BY_HAND, NEAR};

/// The groups of these controls in the Face tab.
pub const MATCH: &str = "Match a picture";
pub const SHAPE: &str = "Shape by hand";

/// What is shown of a face: how wide and tall, and how far under the pupils its middle is, all
/// in distances between them.
const FACE: (f32, f32) = (3.4, 3.8);
const DOWN: f32 = 0.3;

/// Where the handles and the pupils are in a frame, and the camera it was drawn from.
pub struct FaceAt {
    pub camera: Camera,
    pub handles: Vec<[(Vec3, Vec3); 2]>,
    pub pupils: [Vec3; 2],
    /// Where hair grows: see [`Human::scalp`].
    pub scalp: Vec<(Vec3, Vec3, Vec3)>,
}

/// A handle being dragged.
struct Pull {
    handle: usize,
    right_side: bool,
    from: Point<Pixels>,
    was: [f32; 3],
    /// A pixel across the view, and one up, where it is (millimetres).
    right: Vec3,
    up: Vec3,
}

struct Shown {
    path: PathBuf,
    image: Arc<RenderImage>,
    size: (f32, f32),
}

pub struct State {
    /// The handles are on the face.
    pub shaping: bool,
    picked: Option<usize>,
    pull: Option<Pull>,
    /// The picked handle's offsets.
    nudge: [Entity<SliderState>; 3],
    picture: Option<Shown>,
    /// Why there is no picture to show, or no face in it.
    trouble: Option<String>,
    /// Where marks not put on are drawn to be picked up from.
    guess: Marks,
    grab: Option<String>,
    /// The part of the picture in the pane: its middle, and how wide and tall.
    area: [f32; 4],
    pane: Bounds<Pixels>,
    pub over: bool,
    /// The picture is above the face, not beside it: there is more height than width.
    pub stacked: bool,
    by_hand: bool,
    busy: bool,
    pub face: Option<Box<FaceAt>>,
}

impl State {
    pub fn new(subs: &mut Vec<Subscription>, window: &mut Window, cx: &mut Context<CharacterView>) -> State {
        let nudge = std::array::from_fn(|axis| {
            let far = handles::FAR;
            let state = cx.new(|_| SliderState::new().min(-far).max(far).step(0.1).default_value(0.0));
            subs.push(cx.subscribe_in(&state, window, move |v, _, ev: &SliderEvent, _, cx| {
                let (SliderEvent::Change(x) | SliderEvent::Release(x)) = ev;
                if let Some(i) = v.matching.picked {
                    let mut to = v.doc.settings.shape()[i];
                    to[axis] = x.end();
                    v.shape_to(i, to, cx);
                }
                if matches!(ev, SliderEvent::Release(_)) {
                    v.let_go(cx);
                }
            }));
            state
        });
        State { shaping: false, picked: None, pull: None, nudge, picture: None, trouble: None, guess: Marks::new(), grab: None, area: [0.0; 4], pane: Bounds::default(), over: false, stacked: false, by_hand: true, busy: false, face: None }
    }
}

/// Where a place is in a view this large (in points), from its top left.
pub fn on_view(camera: &Camera, at: Vec3, (w, h): (f32, f32)) -> Option<Point<Pixels>> {
    let (fwd, right, up) = axes(camera);
    let to = at - camera.eye;
    let deep = to.dot(fwd);
    if deep < 0.01 {
        return None;
    }
    let k = h * 0.5 / (camera.fov * 0.5).tan() / deep;
    Some(point(px(w * 0.5 + to.dot(right) * k), px(h * 0.5 - to.dot(up) * k)))
}

fn read_picture(path: &Path) -> Result<(Arc<RenderImage>, (f32, f32)), String> {
    let img = image::open(path).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?;
    let size = (img.width() as f32, img.height() as f32);
    let img = if size.0.max(size.1) > 2400.0 { img.resize(2400, 2400, image::imageops::FilterType::Triangle) } else { img };
    let mut px = img.to_rgba8();
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    Ok((Arc::new(RenderImage::new(vec![image::Frame::new(px)])), size))
}

impl CharacterView {
    // ------------------------------------------------------------------ the picture

    /// The picture is beside the face while its tab is open.
    pub(super) fn beside(&self) -> bool {
        self.matching.picture.is_some() && self.at_tab(Tab::Face) && !self.folded.contains(&MATCH)
    }

    /// Show the picture the character has, if it isn't shown already.
    pub(super) fn load_picture(&mut self, cx: &mut Context<Self>) {
        let path = self.doc.picture_path(&self.dir());
        if self.matching.picture.as_ref().map(|p| &p.path) == path.as_ref() {
            return self.guess();
        }
        self.matching.picture = None;
        self.matching.trouble = None;
        let Some(path) = path else {
            self.matching.over = false;
            return;
        };
        let read = path.clone();
        let work = cx.background_spawn(async move { read_picture(&read) });
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |v, cx| {
                if v.doc.picture_path(&v.dir()).as_ref() != Some(&path) {
                    return;
                }
                match done {
                    Ok((image, size)) => {
                        v.matching.picture = Some(Shown { path, image, size });
                        v.guess();
                        v.frame_marks();
                        v.request(cx);
                    }
                    Err(e) => v.matching.trouble = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn pick_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Use".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(p) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |v, window, cx| v.use_picture(p, window, cx));
        })
        .detach();
    }

    /// Match to this picture: its marks are looked for at once.
    pub(super) fn use_picture(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let file = path.strip_prefix(self.dir()).map(Path::to_path_buf).unwrap_or(path);
        self.note = None;
        self.folded.retain(|g| *g != MATCH);
        self.change(CharacterDoc { picture: Some(Picture { file: file.to_string_lossy().into(), marks: Marks::new() }), ..self.doc.clone() }, window, cx);
        self.find_marks(window, cx);
        self.look_alike(cx);
    }

    pub(super) fn find_marks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.doc.picture_path(&self.dir()).filter(|_| !self.matching.busy) else { return };
        self.matching.busy = true;
        self.matching.trouble = None;
        let read = path.clone();
        let work = cx.background_spawn(async move { crate::face_finder::find(&read).map(|f| f.marks()) });
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let _ = this.update_in(cx, |v, window, cx| {
                v.matching.busy = false;
                match done {
                    Ok(marks) if v.doc.picture_path(&v.dir()).as_ref() == Some(&path) => {
                        let mut doc = v.doc.clone();
                        if let Some(p) = &mut doc.picture {
                            p.marks = marks;
                        }
                        v.change(doc, window, cx);
                        v.frame_marks();
                    }
                    Ok(_) => {}
                    Err(e) => v.matching.trouble = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Work out the sliders, and the shape by hand if that is wanted, from the marks.
    pub(super) fn match_picture(&mut self, by_hand: f32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.doc.picture.clone().filter(|_| !self.matching.busy) else { return };
        self.matching.busy = true;
        self.matching.trouble = None;
        let (settings, wear) = (self.doc.settings, self.doc.wear.clone());
        let work = cx.background_spawn(async move { likeness::fit(&settings, &wear, &p.marks, by_hand) });
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let _ = this.update_in(cx, |v, window, cx| {
                v.matching.busy = false;
                match done {
                    // On top of whatever was moved meanwhile, but for the face.
                    Ok(to) => {
                        let mut now = v.doc.settings;
                        for s in SLIDERS.iter().filter(|s| to.of(s.id) != settings.of(s.id)) {
                            now.set(s.id, to.of(s.id));
                        }
                        for (h, by) in HANDLES.iter().zip(to.shape()) {
                            now.put(h.id, *by);
                        }
                        v.note = None;
                        v.change(CharacterDoc { settings: now, ..v.doc.clone() }, window, cx);
                    }
                    Err(e) => v.matching.trouble = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Where marks that aren't on the picture wait: where the character's own would be.
    fn guess(&mut self) {
        let Some(size) = self.matching.picture.as_ref().map(|p| p.size) else { return };
        let marks = self.doc.picture.as_ref().map(|p| &p.marks);
        let at = |name: &str, x: f32| marks.and_then(|m| m.get(name).copied()).unwrap_or([size.0 * x, size.1 * 0.45]);
        let on = [at("left pupil", 0.58), at("right pupil", 0.42)];
        self.matching.guess = likeness::own_marks(&self.doc.settings, &self.doc.wear, on);
    }

    /// Show the marked face as large as it goes, or the whole picture.
    fn frame_marks(&mut self) {
        let Some(size) = self.matching.picture.as_ref().map(|p| p.size) else { return };
        let marks = self.doc.picture.as_ref().map(|p| p.marks.clone()).unwrap_or_default();
        self.matching.area = [size.0 * 0.5, size.1 * 0.5, size.0, size.1];
        if let (Some(l), Some(r)) = (marks.get("left pupil"), marks.get("right pupil")) {
            let unit = (l[0] - r[0]).hypot(l[1] - r[1]).max(4.0);
            let at = |i: usize, by: f32| (l[i] + r[i]) * 0.5 + by * unit;
            self.matching.area = [at(0, 0.0), at(1, DOWN), (unit * FACE.0).min(size.0 * 1.2), (unit * FACE.1).min(size.1 * 1.2)];
        }
    }

    /// Look at the face straight from the front, as large as the picture's.
    fn look_alike(&mut self, cx: &mut Context<Self>) {
        self.look_at(Part::Face, 0.0, 0.0, cx);
        let (w, h) = self.view_size();
        let Some((f, o)) = self.matching.face.as_ref().zip(self.orbit.as_mut()) else { return };
        let (l, r) = (f.pupils[0], f.pupils[1]);
        let unit = l.x - r.x;
        let tall = unit * FACE.1.max(FACE.0 * h / w.max(1.0));
        o.target = (l + r) * 0.5 - Vec3::Y * (DOWN * unit);
        o.distance = tall * 0.5 / (o.camera().fov * 0.5).tan();
        self.request(cx);
    }

    /// The pane's size and how large a pixel of the picture is in it.
    fn pane_scale(&self) -> (f32, f32, f32) {
        let (w, h) = (self.matching.pane.size.width / px(1.0), self.matching.pane.size.height / px(1.0));
        let [_, _, aw, ah] = self.matching.area;
        (w, h, (w / aw.max(1.0)).min(h / ah.max(1.0)))
    }

    fn in_pane(&self, p: [f32; 2]) -> Point<Pixels> {
        let (w, h, k) = self.pane_scale();
        let a = self.matching.area;
        point(px((p[0] - a[0]) * k + w * 0.5), px((p[1] - a[1]) * k + h * 0.5))
    }

    /// A mark goes where the pointer is.
    fn drag_mark(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(name) = self.matching.grab.clone() else { return };
        let (w, h, k) = self.pane_scale();
        let a = self.matching.area;
        let d = to - self.matching.pane.origin;
        self.mark(&name, Some([(d.x / px(1.0) - w * 0.5) / k + a[0], (d.y / px(1.0) - h * 0.5) / k + a[1]]), cx);
    }

    fn mark(&mut self, name: &str, at: Option<[f32; 2]>, cx: &mut Context<Self>) {
        let now = self.doc.clone();
        let Some(p) = &mut self.doc.picture else { return };
        match at {
            Some(at) => p.marks.insert(name.into(), at.map(|x| (x * 10.0).round() / 10.0)),
            None => p.marks.remove(name),
        };
        if self.doc != now {
            self.before.get_or_insert(now);
        }
        if name.ends_with("pupil") {
            self.guess();
        }
        cx.notify();
    }

    fn drop_mark(&mut self, cx: &mut Context<Self>) {
        if self.matching.grab.take().is_some() {
            self.let_go(cx);
        }
    }

    /// The picture with its marks, beside the character.
    pub(super) fn picture_pane(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let (accent, border, loose) = (theme.blue, theme.border, theme.muted_foreground);
        let me = cx.entity().downgrade();
        let shown = self.matching.picture.as_ref().map(|p| (p.image.clone(), p.size));
        let (_, _, k) = self.pane_scale();
        let corner = self.in_pane([0.0, 0.0]);
        let picture = canvas(
            move |bounds, _, cx| {
                cx.defer(move |cx| {
                    let _ = me.update(cx, |v, cx| {
                        if v.matching.pane != bounds {
                            v.matching.pane = bounds;
                            cx.notify();
                        }
                    });
                });
            },
            move |bounds, _, window, _| {
                if let Some((img, (w, h))) = shown {
                    let at = Bounds { origin: bounds.origin + corner, size: size(px(w * k), px(h * k)) };
                    let _ = window.paint_image(at, at, Corners::default(), img, 0, false);
                }
            },
        )
        .size_full();
        let none = Marks::new();
        let marks = self.doc.picture.as_ref().map_or(&none, |p| &p.marks);
        let dots: Vec<_> = likeness::names()
            .enumerate()
            .filter_map(|(i, (name, m))| {
                let on = marks.get(&name);
                let at = self.in_pane(*on.or(self.matching.guess.get(&name))?);
                let held = self.matching.grab.as_ref() == Some(&name);
                let r = if m.id == "pupil" { 6.0 } else { 4.5 };
                let side = name.split_once(' ').map_or(String::new(), |s| format!(", their {}", s.0));
                let said = format!("{}{side}{}", m.label, if on.is_some() { ". Double-click to leave it out" } else { ": not marked. Drag it into place" });
                let grab = name.clone();
                Some(
                    div()
                        .id(("cv-mark", i))
                        .absolute()
                        .left(at.x - px(r))
                        .top(at.y - px(r))
                        .size(px(r * 2.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if on.is_some() { white() } else { loose })
                        .when(on.is_some(), |d| d.shadow_sm().bg(accent.opacity(if held { 1.0 } else { 0.75 })))
                        .hover(|d| d.bg(accent))
                        .cursor(if held { CursorStyle::ClosedHand } else { CursorStyle::PointingHand })
                        .when(!held, |d| d.tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |v, e: &MouseDownEvent, window, cx| {
                                window.focus(&v.focus, cx);
                                cx.stop_propagation();
                                if e.click_count >= 2 {
                                    v.matching.grab = None;
                                    v.mark(&grab, None, cx);
                                    return v.let_go(cx);
                                }
                                v.matching.grab = Some(grab.clone());
                                cx.notify();
                            }),
                        ),
                )
            })
            .collect();
        let release = || cx.listener(|v: &mut Self, _: &MouseUpEvent, _, cx| v.drop_mark(cx));
        let (up, out) = (release(), release());
        div()
            .id("cv-picture")
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .map(|d| if self.matching.stacked { d.w_full().border_b_1() } else { d.h_full().border_r_1() })
            .overflow_hidden()
            .border_color(border)
            .child(picture)
            .children(dots)
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, _, cx| {
                if v.matching.grab.is_some() {
                    if e.pressed_button.is_some() { v.drag_mark(e.position, cx) } else { v.drop_mark(cx) }
                }
            }))
            .on_mouse_up(MouseButton::Left, up)
            .on_mouse_up_out(MouseButton::Left, out)
            .on_scroll(cx.listener(|v, e: &ScrollEvent, _, cx| {
                let by = (-e.delta.pixel_delta(px(16.)).y / px(1.0) / 400.0).exp();
                let size = v.matching.picture.as_ref().map_or((1.0, 1.0), |p| p.size);
                let a = &mut v.matching.area;
                (a[2], a[3]) = ((a[2] * by).clamp(size.0 * 0.05, size.0 * 2.0), (a[3] * by).clamp(size.1 * 0.05, size.1 * 2.0));
                cx.notify();
            }))
    }

    /// The picture laid over the character, its pupils on theirs.
    pub(super) fn laid_over(&self) -> Option<Div> {
        let (shown, f) = (self.matching.picture.as_ref()?, self.matching.face.as_ref()?);
        let marks = &self.doc.picture.as_ref()?.marks;
        let (l, r) = (marks.get("left pupil")?, marks.get("right pupil")?);
        if !self.matching.over || !self.beside() || self.clip.is_some() {
            return None;
        }
        let view = self.view_size();
        let [a, b] = [on_view(&f.camera, f.pupils[0], view)?, on_view(&f.camera, f.pupils[1], view)?];
        let apart = (a.x - b.x) / px(1.0);
        let k = apart / (l[0] - r[0]).hypot(l[1] - r[1]).max(1.0);
        if !(1e-3..100.0).contains(&k) {
            return None;
        }
        let mid = |p: f32, q: f32| (p + q) * 0.5 * k;
        let at = point((a.x + b.x) * 0.5 - px(mid(l[0], r[0])), (a.y + b.y) * 0.5 - px(mid(l[1], r[1])));
        let (img, big) = (shown.image.clone(), size(px(shown.size.0 * k), px(shown.size.1 * k)));
        let picture = canvas(|_, _, _| {}, move |bounds, _, window, _| {
            let at = Bounds { origin: bounds.origin + at, size: big };
            let _ = window.paint_image(at, at, Corners::default(), img, 0, false);
        });
        Some(div().absolute().size_full().top_0().left_0().opacity(0.5).child(picture.size_full()))
    }

    pub(super) fn set_over(&mut self, on: bool, cx: &mut Context<Self>) {
        self.matching.over = on;
        if on {
            self.pause(cx);
            self.look_alike(cx);
        }
        cx.notify();
    }

    /// The picture's controls, and how near the face is to it.
    pub(super) fn match_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        if !self.group(MATCH, 0, &[], rows, cx) {
            return;
        }
        let (muted, busy) = (cx.theme().muted_foreground, self.matching.busy);
        let small = |t: String| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(t).into_any_element();
        if let Some(e) = &self.matching.trouble {
            rows.push(small(e.clone()));
        }
        let pick = Button::new("cv-picture-pick").ghost().xsmall().label(if self.doc.picture.is_some() { "Another…" } else { "Choose a picture…" }).tooltip("A PNG or JPEG of one face, seen straight from the front").on_click(cx.listener(|v, _, window, cx| v.pick_picture(window, cx)));
        let Some(p) = &self.doc.picture else {
            rows.push(small("Make this face like the one in a picture, seen straight from the front. Its eyes, brows, nose, mouth and jaw are found (on this Mac; it is sent nowhere), you put right what was marked wrong, and the sliders are worked out.".into()));
            rows.push(div().flex_none().flex().child(pick).into_any_element());
            return;
        };
        let (over, by_hand) = (self.matching.over, self.matching.by_hand);
        let ready = p.marks.contains_key("left pupil") && p.marks.contains_key("right pupil");
        let fit = Button::new("cv-match").primary().xsmall().label(if busy { "Working…" } else { "Fit the face" }).disabled(busy || !ready).tooltip("Work out the face's and the brows' sliders from the marks: one step to undo").on_click(cx.listener(move |v, _, window, cx| v.match_picture(if by_hand { BY_HAND } else { 0.0 }, window, cx)));
        let find = Button::new("cv-find").ghost().xsmall().label("Find marks").disabled(busy).tooltip("Look for the face again: marks you moved start over").on_click(cx.listener(|v, _, window, cx| v.find_marks(window, cx)));
        let lay = Button::new("cv-over").ghost().xsmall().label("Lay over").selected(over).tooltip("The picture over the face, pupils on pupils").on_click(cx.listener(move |v, _, _, cx| v.set_over(!over, cx)));
        let hand = Button::new("cv-by-hand").ghost().xsmall().label("Shape too").selected(by_hand).tooltip("What no slider reaches is shaped by hand, up to 6 mm. Off: sliders alone").on_click(cx.listener(|v, _, _, cx| {
            v.matching.by_hand = !v.matching.by_hand;
            cx.notify();
        }));
        let off = Button::new("cv-picture-off").ghost().xsmall().label("Remove").tooltip("The face stays as it is").on_click(cx.listener(|v, _, window, cx| v.change(CharacterDoc { picture: None, ..v.doc.clone() }, window, cx)));
        rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().items_center().gap_1().children([fit, lay, hand, find, pick, off]).into_any_element());
        if !ready {
            return rows.push(small("Drag the two pupils into place first: everything is measured from them.".into()));
        }
        let missing = likeness::names().filter(|n| !p.marks.contains_key(&n.0)).count();
        if missing > 0 {
            rows.push(small(format!("{missing} marks are hollow: they weren't found (a finder sees no ears). They count once you drag them into place.")));
        }
        let all = match likeness::compare(&self.doc.settings, &self.doc.wear, &p.marks) {
            Ok(all) => all,
            Err(e) => return rows.push(small(format!("It can't be measured: {e}."))),
        };
        let near = all.iter().filter(|m| m.off().abs() <= NEAR).count();
        rows.push(small(format!("{near} of {} within {NEAR} of the picture. Heights are from the line of the pupils; 1 is the distance between them.", all.len())));
        let line = |a: String, b: String, c: String, d: String, color: Hsla| {
            let n = |t: String| div().flex_none().w(px(46.)).text_right().child(t);
            div().flex_none().px(px(6.)).flex().gap_1().text_xs().text_color(color).child(div().flex_1().min_w_0().truncate().child(a)).child(n(b)).child(n(c)).child(n(d)).into_any_element()
        };
        rows.push(line(String::new(), "Picture".into(), "Face".into(), "Off".into(), muted));
        let warn = cx.theme().warning;
        rows.extend(all.iter().map(|m| line(m.label.clone(), format!("{:.2}", m.picture), format!("{:.2}", m.face), format!("{:+.2}", m.off()), if m.off().abs() > NEAR { warn } else { muted })));
    }

    // ------------------------------------------------------------------ the handles

    /// The size of the character's view, in points.
    pub(super) fn view_size(&self) -> (f32, f32) {
        (self.size.0 as f32 / self.scale.max(0.1), self.size.1 as f32 / self.scale.max(0.1))
    }

    /// A handle goes so far from where the sliders have it: part of one step to undo.
    fn shape_to(&mut self, handle: usize, to: [f32; 3], cx: &mut Context<Self>) {
        let now = self.doc.clone();
        self.doc.settings.put(HANDLES[handle].id, to);
        if self.doc == now {
            return;
        }
        self.before.get_or_insert(now);
        self.note = None;
        self.request(cx);
        cx.notify();
    }

    fn pick(&mut self, handle: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.matching.picked = handle;
        self.show_shape(window, cx);
        cx.notify();
    }

    /// The offsets' sliders show the picked handle's.
    pub(super) fn show_shape(&self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.matching.picked.map_or([0.0; 3], |i| self.doc.settings.shape()[i]);
        for (state, v) in self.matching.nudge.iter().zip(at) {
            state.update(cx, |s, cx| s.set_value(v, window, cx));
        }
    }

    pub(super) fn set_shaping(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.matching.shaping = on;
        self.matching.pull = None;
        if on {
            if self.clip.is_some() {
                self.choose(None, window, cx);
            }
            if self.part != Part::Face {
                self.look_from(20.0, 4.0, true, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn pulling(&self) -> bool {
        self.matching.pull.is_some()
    }

    fn take_handle(&mut self, handle: usize, right_side: bool, from: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = &self.matching.face else { return };
        let (fwd, right, up) = axes(&f.camera);
        let deep = (f.handles[handle][usize::from(right_side)].0 - f.camera.eye).dot(fwd);
        let dot = 2000.0 * deep * (f.camera.fov * 0.5).tan() / self.view_size().1.max(1.0);
        self.matching.pull = Some(Pull { handle, right_side, from, was: self.doc.settings.shape()[handle], right: right * dot, up: up * dot });
        self.pick(Some(handle), window, cx);
    }

    /// The handle held goes along with the pointer, and its twin with it.
    pub(super) fn drag_handle(&mut self, to: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.matching.pull else { return };
        let mut by = p.right * ((to.x - p.from.x) / px(1.0)) - p.up * ((to.y - p.from.y) / px(1.0));
        if p.right_side {
            by.x = -by.x;
        }
        let (handle, was) = (p.handle, p.was);
        self.shape_to(handle, std::array::from_fn(|i| was[i] + by[i]), cx);
        self.show_shape(window, cx);
    }

    pub(super) fn let_go_handle(&mut self, cx: &mut Context<Self>) {
        if self.matching.pull.take().is_some() {
            self.let_go(cx);
        }
    }

    /// The handles on the face that can be seen from here.
    pub(super) fn handle_dots(&self, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let Some(f) = self.matching.face.as_ref().filter(|_| self.matching.shaping && self.clip.is_none()) else { return vec![] };
        let (accent, view) = (cx.theme().blue, self.view_size());
        let mut dots = vec![];
        for (i, (h, sides)) in HANDLES.iter().zip(&f.handles).enumerate() {
            for (s, (at, faces)) in sides.iter().enumerate().take(if h.paired() { 2 } else { 1 }) {
                if faces.dot((f.camera.eye - *at).normalize_or_zero()) < 0.05 {
                    continue;
                }
                let Some(p) = on_view(&f.camera, *at, view) else { continue };
                let (picked, moved) = (self.matching.picked == Some(i), self.doc.settings.shape()[i] != [0.0; 3]);
                let r = if picked { 7.0 } else { 5.0 };
                dots.push(
                    div()
                        .id(("cv-handle", i * 2 + s))
                        .absolute()
                        .left(p.x - px(r))
                        .top(p.y - px(r))
                        .size(px(r * 2.0))
                        .rounded_full()
                        .border_1()
                        .border_color(white())
                        .shadow_sm()
                        .bg(if moved || picked { accent.opacity(0.9) } else { black().opacity(0.35) })
                        .hover(|d| d.bg(accent))
                        .cursor(if self.pulling() { CursorStyle::ClosedHand } else { CursorStyle::PointingHand })
                        .when(!self.pulling(), |d| d.tooltip(move |window, cx| Tooltip::new(format!("{}: drag to shape", h.label)).build(window, cx)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |v, e: &MouseDownEvent, window, cx| {
                                window.focus(&v.focus, cx);
                                v.take_handle(i, s == 1, e.position, window, cx);
                                cx.stop_propagation();
                            }),
                        ),
                );
            }
        }
        dots
    }

    /// The handles' controls: showing them, the one picked, and those that were moved.
    pub(super) fn shape_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let (shape, was) = (self.doc.settings.shape(), self.saved.settings.shape());
        let moved: Vec<usize> = (0..HANDLES.len()).filter(|i| shape[*i] != [0.0; 3]).collect();
        if !self.group(SHAPE, moved.len(), &[], rows, cx) {
            return;
        }
        let muted = cx.theme().muted_foreground;
        let small = |t: &str| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(t.to_string()).into_any_element();
        let on = self.matching.shaping;
        let show = Button::new("cv-shaping").ghost().xsmall().label(if on { "Hide the handles" } else { "Show the handles" }).selected(on).tooltip("Points on the face to drag").on_click(cx.listener(move |v, _, window, cx| v.set_shaping(!on, window, cx)));
        let clear = (!moved.is_empty()).then(|| {
            Button::new("cv-unshape").ghost().xsmall().label("Put all back").tooltip("The face as the sliders have it").on_click(cx.listener(|v, _, window, cx| v.change(CharacterDoc { settings: v.doc.settings.unshaped(), ..v.doc.clone() }, window, cx)))
        });
        rows.push(div().flex_none().flex().flex_wrap().gap_1().child(show).children(clear).into_any_element());
        if on {
            rows.push(small("Drag a point on the face: from the front it goes across and up, from the side forward. Both sides go alike, and sliders still work under it."));
        }
        if limited(&self.doc.settings).settings.shape() != shape {
            rows.push(small("Held back: this far, the face would cross itself"));
        }
        if let Some(i) = self.matching.picked {
            let h = &HANDLES[i];
            rows.push(self.heading(h.label, cx));
            for (axis, name) in ["Out", "Up", "Forward"].iter().enumerate().filter(|a| a.0 > 0 || h.paired()) {
                rows.push(self.slider_row(name, &self.matching.nudge[axis], format!("{:+.1}", shape[i][axis]), shape[i][axis] != was[i][axis], cx).into_any_element());
            }
            if shape[i] != [0.0; 3] {
                let back = Button::new("cv-handle-back").ghost().xsmall().label("Put it back").on_click(cx.listener(move |v, _, window, cx| {
                    let mut doc = v.doc.clone();
                    doc.settings.put(HANDLES[i].id, [0.0; 3]);
                    v.change(doc, window, cx);
                }));
                rows.push(div().flex_none().flex().child(back).into_any_element());
            }
        }
        if !moved.is_empty() {
            rows.push(self.heading("Moved (millimetres)", cx));
            let buttons = moved.into_iter().map(|i| Button::new(("cv-moved", i)).ghost().xsmall().label(HANDLES[i].label).selected(self.matching.picked == Some(i)).on_click(cx.listener(move |v, _, window, cx| v.pick(Some(i), window, cx))));
            let buttons: Vec<_> = buttons.collect();
            rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_0p5().children(buttons).into_any_element());
        }
    }

    /// Tests and scripting: see [`CharacterView::command`].
    pub(super) fn match_command(&mut self, cmd: &str, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let words: Vec<&str> = arg.split_whitespace().collect();
        let numbers = |from: usize| words.iter().skip(from).filter_map(|w| w.parse::<f32>().ok()).collect::<Vec<_>>();
        let handle = || handles::find(words.first().copied().unwrap_or("")).ok_or(format!("no handle in {arg}"));
        match cmd {
            "picture" if arg == "none" => self.change(CharacterDoc { picture: None, ..self.doc.clone() }, window, cx),
            "picture" => self.use_picture(PathBuf::from(arg), window, cx),
            "match" => self.match_picture(arg.parse().unwrap_or(BY_HAND), window, cx),
            "over" => self.set_over(arg != "off", cx),
            "handles" => self.set_shaping(arg != "off", window, cx),
            // `mark left chin 10 20`: a mark's name can have a space.
            "mark" => {
                let name = likeness::names().map(|n| n.0).find(|n| arg.starts_with(&format!("{n} "))).ok_or(format!("no mark in {arg}"))?;
                let at: Vec<f32> = arg[name.len()..].split_whitespace().filter_map(|w| w.parse().ok()).collect();
                self.mark(&name, <[f32; 2]>::try_from(at).ok(), cx);
                self.let_go(cx);
            }
            "shape" => {
                let to = <[f32; 3]>::try_from(numbers(1)).map_err(|_| "three numbers, in millimetres")?;
                self.shape_to(handle()?, to, cx);
                self.let_go(cx);
            }
            // A handle dragged so many pixels right and down.
            _ => {
                let (i, by) = (handle()?, numbers(1));
                self.take_handle(i, false, Point::default(), window, cx);
                self.drag_handle(point(px(by.first().copied().unwrap_or(0.0)), px(by.get(1).copied().unwrap_or(0.0))), window, cx);
                self.let_go_handle(cx);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Camera, Vec3, on_view, point, px};

    #[test]
    fn places_land_where_the_camera_sees_them() {
        let camera = Camera { eye: Vec3::new(0.0, 1.5, 2.0), target: Vec3::new(0.0, 1.5, 0.0), up: Vec3::Y, fov: 60f32.to_radians() };
        let at = |p| on_view(&camera, p, (400.0, 200.0));
        assert_eq!(at(camera.target), Some(point(px(200.0), px(100.0))));
        // Their left is on the right, and up is up.
        let p = at(Vec3::new(0.1, 1.6, 0.0)).unwrap();
        assert!(p.x > px(208.0) && p.x < px(209.0) && p.y > px(91.0) && p.y < px(92.0), "{p:?}");
        assert_eq!(at(Vec3::new(0.0, 1.5, 3.0)), None);
    }
}
