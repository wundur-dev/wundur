//! The pose editor: a `.pose.json` in a tab. Put a jointed figure's prop and hands where you
//! want them in each stance, made for people who have never used a 3D tool (the Fort Ruckus
//! pose editor, made general and native).
//!
//! - Every piece you can move has a faint box; hover brightens it, click picks it. Only then
//!   do handles show, and only that piece's: three arrows (left/right, up/down, toward/away),
//!   a ring where turning makes sense, a ball at a prop's muzzle to point it.
//! - A small card per piece, in plain words. A hand: On the prop / Placed / Relaxed.
//! - Undo and redo (Cmd+Z, Shift+Cmd+Z) for every change.
//! - A hand holding the prop stays on it: its arm is posed by its elbow. A free hand is posed
//!   by dragging it.
//! - A hand that can't reach shows red where it was asked to go; the pose is kept.
//!
//! The figure and props are posed by `wundur-pose` and drawn by the GPU renderer, on the UI
//! thread (a frame takes a few milliseconds); the boxes and handles are drawn over it by gpui.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent, PanelInfo, PanelState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme, Disableable as _, Icon, Selectable as _, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use wundur_pose::doc::{r3, r4};
use wundur_pose::glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use wundur_pose::rig::LimbKind;
use wundur_pose::{Figure, Hand, Piece, PieceKind, PoseDoc, Posed, PropDoc, Stance};
use wundur_render::gpu::GpuRenderer;
use wundur_render::view::{FrameRenderer, FrameSpec, Orbit};
use wundur_render::{Camera, Look};

use crate::actions::{PoseRedo, PoseUndo, Save};

/// Whether `path` is a pose file this editor opens.
pub fn is_pose(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_lowercase().ends_with(".pose.json"))
}

/// The pose file for a model (`trooper.glb` → `trooper.pose.json`), made if it isn't there.
pub fn pose_file_for(model: &Path) -> Result<PathBuf, String> {
    let stem = model.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "model".into());
    let path = model.with_file_name(format!("{stem}.pose.json"));
    if !path.exists() {
        let name = model.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        PoseDoc::new(&name).write(&path)?;
    }
    Ok(path)
}

pub enum PoseEvent {
    Activated,
    Closed,
}

impl EventEmitter<PoseEvent> for PoseEditor {}
impl EventEmitter<PanelEvent> for PoseEditor {}

const ORANGE: u32 = 0xf0a030;
const BLUE: u32 = 0x4fc3f7;
const GREEN: u32 = 0xb6f06a;
const WHITE: u32 = 0xf2f2f2;
const RED: u32 = 0xff4040;
/// Which stances the best-guess rules know.
const RULES: &[(&str, &str)] = &[("slung", "on his back"), ("ready", "held low across him, ready to raise"), ("aiming", "raised to his shoulder at eye height, pointing ahead")];

#[derive(Clone, Copy, PartialEq)]
enum Ring {
    Turn,
    Nod,
}

/// A line over the frame: its points, colour, opacity and width.
type Stroke = (Vec<Vec2>, u32, f32, f32);
/// A dot over the frame: its centre, radius and colour.
type Ball = (Vec2, f32, u32);

/// What a drag is doing.
enum Drag {
    Orbit { last: Point<Pixels>, pan: bool, moved: bool, from: Point<Pixels> },
    Arrow { axis: usize, from: Point<Pixels>, before: PoseDoc, screen: Vec2, length: f32, start: Vec3 },
    Ring { centre: Vec2, last: f32, before: PoseDoc, axis: Vec3, toward_eye: bool },
    Swing { before: PoseDoc, plane: (Vec3, Vec3) },
}

/// The selected piece's handles, in the world.
struct Handles {
    origin: Vec3,
    arrows: bool,
    ring: Option<Vec3>,
    ball: Option<Vec3>,
}

pub struct PoseEditor {
    pub path: PathBuf,
    focus: FocusHandle,
    doc: PoseDoc,
    saved: PoseDoc,
    figure: Result<Figure, String>,
    pieces: Vec<Piece>,
    stance: usize,
    selected: Option<PieceKind>,
    hovered: Option<PieceKind>,
    orbit: Option<Orbit>,
    renderer: GpuRenderer,
    frame: Option<Arc<RenderImage>>,
    posed: Option<Posed>,
    cam: Option<Camera>,
    /// The stage in window coordinates, and device pixels per point.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    scale: f32,
    undo: Vec<PoseDoc>,
    redo: Vec<PoseDoc>,
    drag: Option<Drag>,
    /// Moving the prop brings the hands on it along (off: they stay, the prop slides under them).
    hands_follow: bool,
    ring: Ring,
    note: Option<String>,
}

impl PoseEditor {
    pub fn new(path: PathBuf, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let (doc, figure) = match PoseDoc::read(&path) {
            Ok(d) => {
                let f = Figure::load(&d, &dir);
                (d, f)
            }
            Err(e) => (PoseDoc::new(""), Err(e)),
        };
        let pieces = figure.as_ref().map(|f| f.pieces()).unwrap_or_default();
        let mut ed = Self {
            path,
            focus: cx.focus_handle(),
            saved: doc.clone(),
            doc,
            figure,
            pieces,
            stance: 0,
            selected: None,
            hovered: None,
            orbit: None,
            renderer: GpuRenderer::default(),
            frame: None,
            posed: None,
            cam: None,
            bounds: Rc::new(Cell::new(Bounds::default())),
            scale: 1.0,
            undo: Vec::new(),
            redo: Vec::new(),
            drag: None,
            hands_follow: true,
            ring: Ring::Turn,
            note: None,
        };
        ed.renderer.start();
        // A prop and no stances yet: start from the presets.
        if let Ok(f) = &ed.figure
            && ed.doc.stances.is_empty()
            && !f.props.is_empty()
        {
            ed.doc.stances = f.presets(&ed.doc, 0);
        }
        ed.stance = ed.doc.stances.iter().position(|s| s.name == "ready").unwrap_or(0);
        ed
    }

    fn dir(&self) -> PathBuf {
        self.path.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    fn dirty(&self) -> bool {
        self.doc != self.saved
    }

    fn current(&self) -> Option<&Stance> {
        self.doc.stances.get(self.stance)
    }

    // ------------------------------------------------------------------ changes

    /// Make a change that can be undone.
    fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut PoseDoc, &Figure, usize)) {
        let Ok(fig) = &self.figure else { return };
        let before = self.doc.clone();
        f(&mut self.doc, fig, self.stance);
        if self.doc != before {
            self.undo.push(before);
            self.redo.clear();
        }
        self.redraw(cx);
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, d));
            self.stance = self.stance.min(self.doc.stances.len().saturating_sub(1));
            self.redraw(cx);
        }
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, d));
            self.stance = self.stance.min(self.doc.stances.len().saturating_sub(1));
            self.redraw(cx);
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        match self.doc.write(&self.path) {
            Ok(()) => {
                self.saved = self.doc.clone();
                self.say("Saved.", cx);
            }
            Err(e) => self.say(format!("Couldn't save: {e}"), cx),
        }
    }

    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.note = Some(text.into());
        cx.notify();
    }

    /// Add a prop from another model: the main hand on its grip, the other on its support,
    /// and the preset stances if there are none.
    fn add_prop(&mut self, model: PathBuf, cx: &mut Context<Self>) {
        let dir = self.dir();
        let rel = pathdiff(&model, &dir);
        let name = model.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "prop".into());
        let name = name.split('.').next().unwrap_or("prop").to_string();
        let mut doc = self.doc.clone();
        if doc.props.iter().any(|p| p.name == name) {
            self.say(format!("There's already a prop called {name}."), cx);
            return;
        }
        doc.props.push(PropDoc { name: name.clone(), model: rel, node: None });
        let fig = match Figure::load(&doc, &dir) {
            Ok(f) => f,
            Err(e) => {
                self.say(format!("Couldn't add it: {e}"), cx);
                return;
            }
        };
        let pi = fig.props.len() - 1;
        fig.default_holds(&mut doc, pi);
        if doc.stances.is_empty() {
            doc.stances = fig.presets(&doc, pi);
        }
        self.undo.push(std::mem::replace(&mut self.doc, doc));
        self.redo.clear();
        self.pieces = fig.pieces();
        self.figure = Ok(fig);
        self.stance = self.doc.stances.iter().position(|s| s.name == "ready").unwrap_or(0);
        self.say(format!("Added the {name}. Pick a stance at the top and click a box to move that part."), cx);
        self.redraw(cx);
    }

    fn pick_prop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Add".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(p) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |v, cx| v.add_prop(p, cx));
        })
        .detach();
    }

    // ------------------------------------------------------------------ drawing

    fn redraw(&mut self, cx: &mut Context<Self>) {
        let size = self.bounds.get().size;
        let (w, h) = (((size.width / px(1.0)) * self.scale).round() as u32, ((size.height / px(1.0)) * self.scale).round() as u32);
        let Ok(fig) = &self.figure else { return };
        if w < 2 || h < 2 {
            return;
        }
        let empty = Stance::default();
        let stance = self.doc.stances.get(self.stance).unwrap_or(&empty);
        let posed = fig.pose(&self.doc, stance);
        let scene = wundur_render::pose::pose_with(&fig.model, None, &posed.set);
        let orbit = *self.orbit.get_or_insert_with(|| {
            let rest = wundur_render::pose::pose_with(&fig.model, None, &[]);
            let mut o = Orbit::fit(&rest, 0.0, 8.0, w as f32 / h as f32);
            o.distance *= 1.15;
            o
        });
        let cam = orbit.camera();
        let mut img = self.renderer.render(&fig.model, &scene, &cam, &FrameSpec { width: w, height: h, look: Look { dark: false, floor: true, ..Default::default() }, best: false });
        for p in img.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(img)]));
        if let Some(old) = self.frame.replace(image) {
            cx.drop_image(old, None);
        }
        self.posed = Some(posed);
        self.cam = Some(cam);
        cx.notify();
    }

    fn view_matrix(&self) -> Option<Mat4> {
        let cam = self.cam?;
        let size = self.bounds.get().size;
        let aspect = (size.width / px(1.0)).max(1.0) / (size.height / px(1.0)).max(1.0);
        let dist = (cam.target - cam.eye).length();
        let near = (dist * 1e-3).max(1e-5);
        Some(Mat4::perspective_rh(cam.fov, aspect, near, dist * 100.0) * Mat4::look_at_rh(cam.eye, cam.target, cam.up))
    }

    /// A world point on the stage (points from its top left), if it's in front of the camera.
    fn project(&self, vp: &Mat4, p: Vec3) -> Option<Vec2> {
        let c = *vp * Vec4::new(p.x, p.y, p.z, 1.0);
        if c.w <= 1e-6 {
            return None;
        }
        let size = self.bounds.get().size;
        let (w, h) = (size.width / px(1.0), size.height / px(1.0));
        Some(Vec2::new((c.x / c.w * 0.5 + 0.5) * w, (0.5 - c.y / c.w * 0.5) * h))
    }

    /// The ray through a stage point: from the eye, a direction.
    fn ray(&self, at: Vec2) -> Option<(Vec3, Vec3)> {
        let vp = self.view_matrix()?;
        let size = self.bounds.get().size;
        let (w, h) = (size.width / px(1.0), size.height / px(1.0));
        let ndc = Vec2::new(at.x / w * 2.0 - 1.0, 1.0 - at.y / h * 2.0);
        let inv = vp.inverse();
        let far = inv * Vec4::new(ndc.x, ndc.y, 1.0, 1.0);
        let eye = self.cam?.eye;
        Some((eye, (far.truncate() / far.w - eye).normalize()))
    }

    fn local(&self, p: Point<Pixels>) -> Vec2 {
        let b = self.bounds.get();
        Vec2::new((p.x - b.origin.x) / px(1.0), (p.y - b.origin.y) / px(1.0))
    }

    // ------------------------------------------------------------------ pieces and handles

    fn hand_mode(&self, limb: usize) -> &'static str {
        let (Ok(f), Some(s)) = (&self.figure, self.current()) else { return "relaxed" };
        match s.hands.get(&f.limbs[limb].id) {
            Some(Hand::Prop) => "prop",
            Some(Hand::Placed { .. }) => "placed",
            None => "relaxed",
        }
    }

    fn active(&self, k: PieceKind) -> bool {
        match k {
            PieceKind::Elbow(l) => self.hand_mode(l) != "relaxed",
            _ => true,
        }
    }

    fn colour(&self, k: PieceKind) -> u32 {
        let Ok(f) = &self.figure else { return WHITE };
        match k {
            PieceKind::Prop(_) => GREEN,
            PieceKind::Hand(l) | PieceKind::Elbow(l) => {
                if f.limbs[l].right {
                    ORANGE
                } else {
                    BLUE
                }
            }
            PieceKind::Joint(_) => WHITE,
        }
    }

    fn handles(&self) -> Option<Handles> {
        let (Ok(f), Some(posed), Some(sel)) = (&self.figure, &self.posed, self.selected) else { return None };
        Some(match sel {
            PieceKind::Prop(p) => {
                let pr = &f.props[p];
                let w = posed.world[pr.node];
                let tip = pr.point("muzzle").unwrap_or_else(|| {
                    let c = (pr.bounds.0 + pr.bounds.1) * 0.5;
                    c + pr.axis * (pr.bounds.1 - pr.bounds.0).dot(pr.axis.abs()) * 0.5
                });
                Handles { origin: w.w_axis.truncate(), arrows: true, ring: None, ball: Some(w.transform_point3(tip + pr.axis * f.unit() * 2.0)) }
            }
            PieceKind::Hand(l) => {
                let st = &posed.limbs[l];
                Handles { origin: st.target.unwrap_or(st.hand), arrows: true, ring: None, ball: None }
            }
            PieceKind::Elbow(l) => Handles { origin: posed.limbs[l].elbow, arrows: true, ring: None, ball: None },
            PieceKind::Joint(n) => Handles {
                origin: posed.world[n].w_axis.truncate(),
                arrows: false,
                ring: Some(if self.ring == Ring::Turn { Vec3::Y } else { Vec3::X }),
                ball: None,
            },
        })
    }

    fn arrow_length(&self) -> f32 {
        self.figure.as_ref().map(|f| f.height() * 0.14).unwrap_or(0.1)
    }

    /// The handle under a stage point: an arrow (0 x, 1 y, 2 z), the ring (3), the ball (4).
    fn handle_at(&self, at: Vec2) -> Option<usize> {
        let h = self.handles()?;
        let vp = self.view_matrix()?;
        let o = self.project(&vp, h.origin)?;
        if let Some(b) = h.ball
            && let Some(bs) = self.project(&vp, b)
            && bs.distance(at) < 11.0
        {
            return Some(4);
        }
        if h.arrows {
            let len = self.arrow_length();
            let mut best: Option<(f32, usize)> = None;
            for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].iter().enumerate() {
                let Some(e) = self.project(&vp, h.origin + *axis * len) else { continue };
                let d = seg_dist(at, o, e);
                if d < 8.0 && at.distance(o) > 4.0 && best.is_none_or(|b| d < b.0) {
                    best = Some((d, i));
                }
            }
            if let Some((_, i)) = best {
                return Some(i);
            }
        }
        if let Some(axis) = h.ring {
            let pts = self.ring_points(&vp, h.origin, axis);
            if pts.windows(2).any(|w| seg_dist(at, w[0], w[1]) < 8.0) {
                return Some(3);
            }
        }
        None
    }

    fn ring_points(&self, vp: &Mat4, origin: Vec3, axis: Vec3) -> Vec<Vec2> {
        let r = self.arrow_length() * 0.75;
        let (u, v) = axis.any_orthonormal_pair();
        (0..=48).filter_map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            self.project(vp, origin + (u * a.cos() + v * a.sin()) * r)
        }).collect()
    }

    /// The piece under a stage point: smaller pieces first where they overlap.
    fn piece_at(&self, at: Vec2) -> Option<PieceKind> {
        let (Ok(_), Some(posed)) = (&self.figure, &self.posed) else { return None };
        let (eye, dir) = self.ray(at)?;
        let rank = |k: PieceKind| match k {
            PieceKind::Hand(_) => 0,
            PieceKind::Joint(_) => 1,
            PieceKind::Elbow(_) => 2,
            PieceKind::Prop(_) => 3,
        };
        self.pieces
            .iter()
            .filter(|p| self.active(p.kind))
            .filter_map(|p| {
                let inv = posed.world[p.node].inverse();
                let (o, d) = (inv.transform_point3(eye), inv.transform_vector3(dir));
                ray_box(o, d, p.min, p.max).map(|t| (rank(p.kind), t, p.kind))
            })
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|x| x.2)
    }

    // ------------------------------------------------------------------ dragging

    fn start_handle(&mut self, handle: usize, at: Point<Pixels>) {
        let (Some(h), Some(vp)) = (self.handles(), self.view_matrix()) else { return };
        let Some(o) = self.project(&vp, h.origin) else { return };
        let before = self.doc.clone();
        let local = self.local(at);
        self.drag = match handle {
            0..=2 => {
                let axis = [Vec3::X, Vec3::Y, Vec3::Z][handle];
                let len = self.arrow_length();
                let e = self.project(&vp, h.origin + axis * len).unwrap_or(o);
                // A free hand dragged becomes placed where it is.
                if let Some(PieceKind::Hand(l)) = self.selected
                    && self.hand_mode(l) == "relaxed"
                    && let (Ok(f), Some(p)) = (&self.figure, &self.posed)
                {
                    let id = f.limbs[l].id.clone();
                    let at = r3(p.limbs[l].hand.to_array());
                    if let Some(s) = self.doc.stances.get_mut(self.stance) {
                        s.hands.insert(id, Hand::Placed { at });
                    }
                }
                Some(Drag::Arrow { axis: handle, from: at, before, screen: e - o, length: len, start: h.origin })
            }
            3 => {
                let axis = h.ring.unwrap_or(Vec3::Y);
                let toward_eye = self.cam.is_some_and(|c| axis.dot(c.eye - h.origin) > 0.0);
                Some(Drag::Ring { centre: o, last: (local - o).y.atan2((local - o).x), before, axis, toward_eye })
            }
            _ => {
                let normal = self.cam.map(|c| (c.eye - c.target).normalize()).unwrap_or(Vec3::Z);
                Some(Drag::Swing { before, plane: (h.ball.unwrap_or(h.origin), normal) })
            }
        };
    }

    /// The holding hands' places in the world now (to keep them there while the prop slides).
    fn held_now(&self) -> Vec<(String, Vec3)> {
        let (Ok(f), Some(p), Some(s)) = (&self.figure, &self.posed, self.current()) else { return Vec::new() };
        f.limbs.iter().enumerate().filter(|(_, l)| matches!(s.hands.get(&l.id), Some(Hand::Prop))).filter_map(|(i, l)| p.limbs[i].target.map(|t| (l.id.clone(), t))).collect()
    }

    /// After the prop moved with hands staying put: their holds become where they are on it.
    fn keep_hands(&mut self, held: &[(String, Vec3)], prop: usize) {
        let Ok(f) = &self.figure else { return };
        let Some(s) = self.doc.stances.get(self.stance) else { return };
        let pl = f.place(s, prop);
        let inv = Mat4::from_scale_rotation_translation(f.props[prop].scale, Quat::from_array(pl.turn).normalize(), Vec3::from(pl.at)).inverse();
        for (id, w) in held {
            if let Some(h) = self.doc.holds.get_mut(id) {
                h.at = r3(inv.transform_point3(*w).to_array());
            }
        }
    }

    fn drag_to(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let local = self.local(at);
        match self.drag.take() {
            Some(Drag::Arrow { axis, from, before, screen, length, start }) => {
                let d = self.local(at) - self.local(from);
                let amount = if screen.length_squared() > 1.0 { d.dot(screen) / screen.length_squared() * length } else { 0.0 };
                let mv = [Vec3::X, Vec3::Y, Vec3::Z][axis] * amount;
                let held = if self.hands_follow { Vec::new() } else { self.held_now() };
                // Applied to the doc as it was when the drag started.
                let keep = self.doc.stances.get(self.stance).and_then(|s| {
                    if let Some(PieceKind::Hand(l)) = self.selected { self.figure.as_ref().ok().and_then(|f| s.hands.get(&f.limbs[l].id).cloned()) } else { None }
                });
                let mut doc = before.clone();
                if let (Some(PieceKind::Hand(l)), Some(k)) = (self.selected, keep.clone())
                    && let (Ok(f), Some(s)) = (&self.figure, doc.stances.get_mut(self.stance))
                {
                    s.hands.entry(f.limbs[l].id.clone()).or_insert(k);
                }
                self.move_selected(&mut doc, mv, start);
                self.doc = doc;
                if let Some(PieceKind::Prop(p)) = self.selected
                    && !held.is_empty()
                {
                    self.keep_hands(&held, p);
                }
                self.drag = Some(Drag::Arrow { axis, from, before, screen, length, start });
            }
            Some(Drag::Ring { centre, last, before, axis, toward_eye }) => {
                let a = (local - centre).y.atan2((local - centre).x);
                let mut delta = a - last;
                if delta > std::f32::consts::PI {
                    delta -= std::f32::consts::TAU;
                } else if delta < -std::f32::consts::PI {
                    delta += std::f32::consts::TAU;
                }
                // Screen y runs down: a turn on screen is the other way in the world, unless the
                // axis points away from the eye.
                let delta = if toward_eye { -delta } else { delta };
                if let (Some(PieceKind::Joint(n)), Ok(f), Some(p)) = (self.selected, &self.figure, &self.posed) {
                    let parent = f.parents[n].map(|i| p.world[i]).unwrap_or(Mat4::IDENTITY);
                    let (_, wp, _) = parent.to_scale_rotation_translation();
                    let (_, wn, _) = p.world[n].to_scale_rotation_translation();
                    let q = (wp.inverse() * Quat::from_axis_angle(axis, delta) * wn).normalize();
                    let name = f.model.nodes[n].name.clone();
                    if let Some(s) = self.doc.stances.get_mut(self.stance) {
                        s.joints.insert(name, r4(q.to_array()));
                    }
                }
                self.drag = Some(Drag::Ring { centre, last: a, before, axis, toward_eye });
            }
            Some(Drag::Swing { before, plane }) => {
                if let (Some((eye, dir)), Some(PieceKind::Prop(p)), Ok(f)) = (self.ray(local), self.selected, &self.figure) {
                    let denom = dir.dot(plane.1);
                    if denom.abs() > 1e-6 {
                        let hit = eye + dir * ((plane.0 - eye).dot(plane.1) / denom);
                        let held = if self.hands_follow { Vec::new() } else { self.held_now() };
                        if let Some(s) = self.doc.stances.get_mut(self.stance) {
                            let mut pl = f.place(s, p);
                            let q = Quat::from_array(pl.turn).normalize();
                            let now = q * f.props[p].axis;
                            let want = hit - Vec3::from(pl.at);
                            if want.length() > 1e-4 {
                                let q2 = (wundur_pose::solve::arc(now, want) * q).normalize();
                                pl.turn = r4(q2.to_array());
                                s.props.insert(f.props[p].name.clone(), pl);
                            }
                        }
                        if !held.is_empty() {
                            self.keep_hands(&held, p);
                        }
                    }
                }
                self.drag = Some(Drag::Swing { before, plane });
            }
            Some(Drag::Orbit { last, pan, from, moved }) => {
                let (dx, dy) = ((at.x - last.x) / px(1.0), (at.y - last.y) / px(1.0));
                let moved = moved || (at.x - from.x).abs() > px(4.) || (at.y - from.y).abs() > px(4.);
                if let Some(o) = &mut self.orbit {
                    if pan {
                        o.pan(dx, dy, self.bounds.get().size.height / px(1.0));
                    } else {
                        o.turn(dx, dy);
                    }
                }
                self.drag = Some(Drag::Orbit { last: at, pan, from, moved });
            }
            None => {}
        }
        self.redraw(cx);
    }

    /// Move the selected piece by `mv` (world) in `doc`.
    fn move_selected(&self, doc: &mut PoseDoc, mv: Vec3, start: Vec3) {
        let (Ok(f), Some(sel), Some(posed)) = (&self.figure, self.selected, &self.posed) else { return };
        let si = self.stance;
        match sel {
            PieceKind::Prop(p) => {
                if let Some(s) = doc.stances.get_mut(si) {
                    let mut pl = f.place(s, p);
                    pl.at = r3((Vec3::from(pl.at) + mv).to_array());
                    s.props.insert(f.props[p].name.clone(), pl);
                }
            }
            PieceKind::Hand(l) => {
                let id = f.limbs[l].id.clone();
                let Some(s) = doc.stances.get(si) else { return };
                match s.hands.get(&id).cloned() {
                    Some(Hand::Placed { at }) => {
                        if let Some(s) = doc.stances.get_mut(si) {
                            s.hands.insert(id, Hand::Placed { at: r3((Vec3::from(at) + mv).to_array()) });
                        }
                    }
                    Some(Hand::Prop) => {
                        // Where this hand grips the prop: the same spot in every stance.
                        if let Some(hold) = doc.holds.get(&id).cloned()
                            && let Some(pi) = f.prop(&hold.prop)
                        {
                            let w = posed.world[f.props[pi].node];
                            let target = w.transform_point3(Vec3::from(hold.at)) + mv;
                            if let Some(h) = doc.holds.get_mut(&id) {
                                h.at = r3(w.inverse().transform_point3(target).to_array());
                            }
                        }
                    }
                    None => {}
                }
            }
            PieceKind::Elbow(l) => {
                let id = f.limbs[l].id.clone();
                let at = r3((start + mv).to_array());
                if let Some(s) = doc.stances.get_mut(si) {
                    s.elbows.insert(id, at);
                }
            }
            PieceKind::Joint(_) => {}
        }
    }

    fn end_drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(Drag::Arrow { before, .. }) | Some(Drag::Ring { before, .. }) | Some(Drag::Swing { before, .. }) => {
                if before != self.doc {
                    self.undo.push(before);
                    self.redo.clear();
                }
            }
            Some(Drag::Orbit { moved: false, .. }) => {
                // A click: pick what's under it (or nothing).
                let k = self.piece_at(self.local(at));
                self.selected = k;
                self.note = None;
            }
            _ => {}
        }
        self.redraw(cx);
    }

    // ------------------------------------------------------------------ buttons

    fn set_hand(&mut self, limb: usize, mode: &'static str, cx: &mut Context<Self>) {
        let at_now = self.posed.as_ref().map(|p| p.limbs[limb].target.unwrap_or(p.limbs[limb].hand));
        self.edit(cx, |doc, f, si| {
            let id = f.limbs[limb].id.clone();
            let has_hold = doc.holds.contains_key(&id);
            let Some(s) = doc.stances.get_mut(si) else { return };
            match mode {
                "relaxed" => {
                    s.hands.remove(&id);
                    s.elbows.remove(&id);
                }
                "prop" if has_hold => {
                    s.hands.insert(id, Hand::Prop);
                }
                "placed" => {
                    if let Some(at) = at_now {
                        s.hands.insert(id, Hand::Placed { at: r3(at.to_array()) });
                    }
                }
                _ => {}
            }
        });
    }

    fn fit(&mut self, prop: usize, cx: &mut Context<Self>) {
        let mut ok = false;
        self.edit(cx, |doc, f, si| {
            let Some(s) = doc.stances.get(si) else { return };
            if let Some(n) = f.fit_to_hands(doc, s, prop) {
                doc.stances[si] = n;
                ok = true;
            }
        });
        self.say(if ok { "Fitted it into the hands." } else { "Needs two arms, each with a grip spot on it." }, cx);
    }

    fn guess(&mut self, prop: usize, cx: &mut Context<Self>) {
        let Some(name) = self.current().map(|s| s.name.clone()) else { return };
        let Some((_, says)) = RULES.iter().find(|r| r.0 == name) else { return };
        self.edit(cx, |doc, f, si| {
            let Some(s) = doc.stances.get(si) else { return };
            if let Some(n) = f.guess(doc, s, prop, &name) {
                doc.stances[si] = n;
            }
        });
        self.say(format!("Best guess: {says}. Tweak from here."), cx);
    }

    fn roll(&mut self, prop: usize, dir: f32, cx: &mut Context<Self>) {
        let held = if self.hands_follow { Vec::new() } else { self.held_now() };
        let before = self.doc.clone();
        if let (Ok(f), Some(s)) = (&self.figure, self.doc.stances.get_mut(self.stance)) {
            let mut pl = f.place(s, prop);
            let q = Quat::from_array(pl.turn).normalize();
            pl.turn = r4((q * Quat::from_axis_angle(f.props[prop].axis, dir * std::f32::consts::PI / 12.0)).normalize().to_array());
            s.props.insert(f.props[prop].name.clone(), pl);
        }
        if !held.is_empty() {
            self.keep_hands(&held, prop);
        }
        if before != self.doc {
            self.undo.push(before);
            self.redo.clear();
        }
        self.redraw(cx);
    }

    fn copy_hands(&mut self, from: usize, cx: &mut Context<Self>) {
        let label = self.doc.stances.get(from).map(|s| s.label.clone()).unwrap_or_default();
        self.edit(cx, |doc, _, si| {
            let Some(src) = doc.stances.get(from).cloned() else { return };
            if let Some(s) = doc.stances.get_mut(si) {
                s.hands = src.hands;
                s.elbows = src.elbows;
            }
        });
        self.say(format!("Copied the hands and elbows from {label}."), cx);
    }

    fn view(&mut self, yaw: f32, pitch: f32, cx: &mut Context<Self>) {
        if let Some(o) = &mut self.orbit {
            o.yaw = yaw;
            o.pitch = pitch;
        }
        self.redraw(cx);
    }

    /// Tests and scripting (the control channel's `pose …`): `stance <name>`, `select
    /// prop|hand-r|hand-l|elbow-r|elbow-l|head|none`, `fit`, `guess`, `undo`, `redo`, `save`,
    /// `state`.
    pub fn command(&mut self, line: &str, cx: &mut Context<Self>) -> String {
        let (cmd, arg) = line.trim().split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((line.trim(), ""));
        match cmd {
            "stance" => match self.doc.stances.iter().position(|s| s.name == arg || s.label.eq_ignore_ascii_case(arg)) {
                Some(i) => {
                    self.stance = i;
                    self.redraw(cx);
                }
                None => return format!("no stance {arg}"),
            },
            "select" => {
                let Ok(f) = &self.figure else { return "no figure".into() };
                let arm = |right: bool| f.arms().find(|(_, l)| l.right == right).map(|(i, _)| i);
                self.selected = match arg {
                    "prop" => (!f.props.is_empty()).then_some(PieceKind::Prop(0)),
                    "hand-r" => arm(true).map(PieceKind::Hand),
                    "hand-l" => arm(false).map(PieceKind::Hand),
                    "elbow-r" => arm(true).map(PieceKind::Elbow),
                    "elbow-l" => arm(false).map(PieceKind::Elbow),
                    "head" => f.head.map(PieceKind::Joint),
                    _ => None,
                };
                cx.notify();
            }
            "fit" => self.fit(0, cx),
            "guess" => self.guess(0, cx),
            "undo" => self.undo(cx),
            "redo" => self.redo(cx),
            "save" => self.save(cx),
            "state" => {}
            other => return format!("unknown pose command {other}"),
        }
        let reach = self.posed.as_ref().map(|p| p.limbs.iter().all(|l| l.reached)).unwrap_or(false);
        format!(
            "stance {} · selected {:?} · undo {} · dirty {} · reached {}",
            self.current().map(|s| s.label.as_str()).unwrap_or("-"),
            self.selected,
            self.undo.len(),
            self.dirty(),
            reach
        )
    }

    // ------------------------------------------------------------------ the view

    /// The bar across the top: stances, then what you can add or copy, how to look at him,
    /// and undo, redo and save. Icons, each with a tooltip saying what it does.
    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        use gpui_kit::assets::IconName as I;
        let border = cx.theme().border;
        let sep = || div().w(px(1.)).h(px(16.)).mx_1().bg(border);
        let mut stances = div().flex().items_center().gap_0p5();
        for (i, s) in self.doc.stances.iter().enumerate() {
            let says = RULES.iter().find(|r| r.0 == s.name).map(|r| format!("{}: {}", s.label, r.1)).unwrap_or_else(|| s.label.clone());
            stances = stances.child(
                Button::new(("pe-stance", i))
                    .ghost()
                    .xsmall()
                    .label(s.label.clone())
                    .selected(i == self.stance)
                    .tooltip(says)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.stance = i;
                        v.note = None;
                        v.redraw(cx);
                    })),
            );
        }
        let me = cx.entity().downgrade();
        let others: Vec<(usize, String)> = self.doc.stances.iter().enumerate().filter(|(i, _)| *i != self.stance).map(|(i, s)| (i, s.label.clone())).collect();
        let can_copy = !others.is_empty();
        let copy = Button::new("pe-copy").ghost().xsmall().icon(I::Copy).dropdown_caret(true).tooltip("Copy the hands and elbows from another stance into this one").disabled(!can_copy).dropdown_menu(move |mut menu, _, _| {
            for (i, label) in &others {
                let (me, i) = (me.clone(), *i);
                menu = menu.item(PopupMenuItem::new(format!("From {label}")).on_click(move |_, _, cx| {
                    let _ = me.update(cx, |v, cx| v.copy_hands(i, cx));
                }));
            }
            menu
        });
        let add = Button::new("pe-add").ghost().xsmall().icon(I::PackagePlus).tooltip("Add a prop: pick a model (a rifle, a club, a shield) to put in his hands").on_click(cx.listener(|v, _, window, cx| v.pick_prop(window, cx)));
        let me = cx.entity().downgrade();
        let look = Button::new("pe-look").ghost().xsmall().icon(I::Camera).dropdown_caret(true).tooltip("Look at him from the front, a side, the back or three-quarter").dropdown_menu(move |mut menu, _, _| {
            for (name, yaw, pitch) in [("Front", 0.0, 8.0), ("Left side", 90.0, 8.0), ("Right side", 270.0, 8.0), ("Back", 180.0, 8.0), ("Three-quarter", 35.0, 20.0)] {
                let me = me.clone();
                menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                    let _ = me.update(cx, |v, cx| v.view(yaw, pitch, cx));
                }));
            }
            menu
        });
        let reset = Button::new("pe-reset").ghost().xsmall().icon(I::RotateCcw).tooltip("Back to the starting view").on_click(cx.listener(|v, _, _, cx| {
            v.orbit = None;
            v.redraw(cx);
        }));
        let dirty = self.dirty();
        let file = div()
            .flex()
            .items_center()
            .gap_0p5()
            .child(Button::new("pe-undo").ghost().xsmall().icon(I::Undo2).tooltip("Undo (Cmd+Z)").disabled(self.undo.is_empty()).on_click(cx.listener(|v, _, _, cx| v.undo(cx))))
            .child(Button::new("pe-redo").ghost().xsmall().icon(I::Redo2).tooltip("Redo (Shift+Cmd+Z)").disabled(self.redo.is_empty()).on_click(cx.listener(|v, _, _, cx| v.redo(cx))))
            .child(
                Button::new("pe-save")
                    .ghost()
                    .xsmall()
                    .icon(I::Save)
                    .selected(dirty)
                    .tooltip(if dirty { "Save the pose file (Cmd+S): there are changes" } else { "Saved: nothing to save" })
                    .on_click(cx.listener(|v, _, _, cx| v.save(cx))),
            );
        div()
            .flex_none()
            .min_h(px(34.))
            .px_2()
            .py_0p5()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x_2()
            .border_b_1()
            .border_color(border)
            .child(div().flex().flex_wrap().items_center().gap_0p5().child(stances).when(!self.doc.stances.is_empty(), |d| d.child(sep())).child(add).child(copy).child(sep()).child(look).child(reset))
            .child(file)
    }

    fn card(&self, cx: &mut Context<Self>) -> Div {
        let title = |text: String, colour: u32| div().flex().items_center().gap_2().text_sm().font_weight(FontWeight::SEMIBOLD).child(div().size(px(9.)).rounded_full().bg(rgb(colour))).child(text);
        let tip = |text: &str| div().text_xs().text_color(hsla(0., 0., 1., 0.85)).child(text.to_string());
        let row = || div().flex().flex_wrap().items_center().gap_1().mt_1();
        let base = div().flex().flex_col().gap_1().p_3().rounded_lg().bg(hsla(0., 0., 0., 0.62)).text_color(rgb(WHITE)).min_w(px(320.)).max_w(px(520.));
        let Ok(f) = &self.figure else { return base };
        if f.props.is_empty() {
            return base.min_w(px(0.)).py_2().child(tip("No prop yet. Add one with the box-and-plus button in the toolbar."));
        }
        let Some(sel) = self.selected else {
            return base
                .child(title("Click a box to move that part".into(), WHITE))
                .child(tip("The green box is the prop, the orange and blue boxes are his right and left hands. Once a hand holds something, click the upper arm to move the elbow."))
                .child(div().text_xs().text_color(hsla(0., 0., 1., 0.6)).child("Drag empty space to turn the camera, scroll to zoom."));
        };
        match sel {
            PieceKind::Prop(p) => {
                let has_rule = self.current().is_some_and(|s| RULES.iter().any(|r| r.0 == s.name));
                let follow = self.hands_follow;
                base.child(title(f.props[p].label(), GREEN))
                    .child(tip("Slide it: drag an arrow. Point it: grab the green ball at its end and drag."))
                    .child(
                        row()
                            .child(Button::new("pe-fit").small().label("Fit to hands").tooltip("Snap it so its grip spots land in the hands").on_click(cx.listener(move |v, _, _, cx| v.fit(p, cx))))
                            .when(has_rule, |r| r.child(Button::new("pe-guess").small().label("✨ Best guess").on_click(cx.listener(move |v, _, _, cx| v.guess(p, cx))))),
                    )
                    .child(
                        row()
                            .child(div().text_xs().child("Roll it:"))
                            .child(Button::new("pe-roll-l").xsmall().ghost().label("⟲ left").on_click(cx.listener(move |v, _, _, cx| v.roll(p, -1.0, cx))))
                            .child(Button::new("pe-roll-r").xsmall().ghost().label("right ⟳").on_click(cx.listener(move |v, _, _, cx| v.roll(p, 1.0, cx)))),
                    )
                    .child(row().child(Button::new("pe-follow").xsmall().ghost().label(if follow { "☑ Hands come with it" } else { "☐ Hands come with it" }).on_click(cx.listener(|v, _, _, cx| {
                        v.hands_follow = !v.hands_follow;
                        cx.notify();
                    }))))
                    .child(div().text_xs().text_color(hsla(0., 0., 1., 0.6)).child(if follow {
                        "Hands holding it move with it. Untick to slide it under the hands."
                    } else {
                        "The hands stay where they are; it slides under them, and they grip wherever it ends up."
                    }))
            }
            PieceKind::Hand(l) => {
                let limb = &f.limbs[l];
                let mode = self.hand_mode(l);
                let can_hold = self.doc.holds.contains_key(&limb.id);
                let seg = |id: &'static str, label: &'static str, m: &'static str| {
                    Button::new(id).small().label(label).when(mode == m, |b| b.primary()).when(mode != m, |b| b.ghost()).on_click(cx.listener(move |v, _, _, cx| v.set_hand(l, m, cx)))
                };
                let tips = match mode {
                    "prop" => "Drag the arrows to move where this hand grips. It's the same grip spot in every stance.",
                    "placed" => "Drag the arrows to put the hand anywhere; it stays put when the prop moves. Place both hands, then pick the prop and press Fit to hands.",
                    _ => "The arm hangs at his side. Drag an arrow to put the hand somewhere.",
                };
                let reached = self.posed.as_ref().is_none_or(|p| p.limbs[l].reached);
                base.child(title(limb.hand_label(), self.colour(sel)))
                    .child(row().when(can_hold, |r| r.child(seg("pe-h-prop", "On the prop", "prop"))).child(seg("pe-h-placed", "Placed", "placed")).child(seg("pe-h-relaxed", "Relaxed", "relaxed")))
                    .child(tip(tips))
                    .when(!reached, |c| c.child(div().text_xs().text_color(rgb(0xff8a80)).child("He can't reach that far. The red ball shows where you asked for.")))
                    .when(mode != "relaxed", |c| c.child(row().child(Button::new("pe-elbow").xsmall().ghost().label("Move the elbow").on_click(cx.listener(move |v, _, _, cx| {
                        v.selected = Some(PieceKind::Elbow(l));
                        cx.notify();
                    })))))
            }
            PieceKind::Elbow(l) => {
                let limb = &f.limbs[l];
                let custom = self.current().is_some_and(|s| s.elbows.contains_key(&limb.id));
                let what = if limb.kind == LimbKind::Arm { "hand" } else { "foot" };
                base.child(title(limb.elbow_label(), self.colour(sel)))
                    .child(tip(&format!("Drag the arrows to swing it. The {what} stays where it is.")))
                    .child(
                        row()
                            .child(Button::new("pe-auto").xsmall().ghost().label("Back to automatic").disabled(!custom).on_click(cx.listener(move |v, _, _, cx| {
                                v.edit(cx, |doc, f, si| {
                                    if let Some(s) = doc.stances.get_mut(si) {
                                        s.elbows.remove(&f.limbs[l].id);
                                    }
                                })
                            })))
                            .child(Button::new("pe-tohand").xsmall().ghost().label(format!("Back to the {what}")).on_click(cx.listener(move |v, _, _, cx| {
                                v.selected = Some(PieceKind::Hand(l));
                                cx.notify();
                            }))),
                    )
            }
            PieceKind::Joint(n) => {
                let ring = self.ring;
                let name = f.model.nodes[n].name.clone();
                base.child(title("Head".into(), WHITE))
                    .child(tip("Drag along the ring to turn it."))
                    .child(
                        row()
                            .child(Button::new("pe-turn").small().label("Look left / right").when(ring == Ring::Turn, |b| b.primary()).when(ring != Ring::Turn, |b| b.ghost()).on_click(cx.listener(|v, _, _, cx| {
                                v.ring = Ring::Turn;
                                cx.notify();
                            })))
                            .child(Button::new("pe-nod").small().label("Look up / down").when(ring == Ring::Nod, |b| b.primary()).when(ring != Ring::Nod, |b| b.ghost()).on_click(cx.listener(|v, _, _, cx| {
                                v.ring = Ring::Nod;
                                cx.notify();
                            })))
                            .child(Button::new("pe-straight").small().ghost().label("Straighten").on_click(cx.listener(move |v, _, _, cx| {
                                let name = name.clone();
                                v.edit(cx, move |doc, _, si| {
                                    if let Some(s) = doc.stances.get_mut(si) {
                                        s.joints.remove(&name);
                                    }
                                })
                            }))),
                    )
            }
        }
    }

    /// Lines and balls to draw over the frame: (points, colour, alpha, width) and (centre,
    /// radius, colour).
    fn overlay(&self) -> (Vec<Stroke>, Vec<Ball>) {
        let mut lines = Vec::new();
        let mut balls = Vec::new();
        let (Ok(_), Some(posed), Some(vp)) = (&self.figure, &self.posed, self.view_matrix()) else { return (lines, balls) };
        if self.drag.as_ref().is_some_and(|d| matches!(d, Drag::Orbit { moved: true, .. })) {
            return (lines, balls);
        }
        for p in &self.pieces {
            if !self.active(p.kind) {
                continue;
            }
            let (sel, hov) = (self.selected == Some(p.kind), self.hovered == Some(p.kind));
            let alpha = if sel || hov { 1.0 } else if self.selected.is_some() { 0.22 } else { 0.6 };
            let w = posed.world[p.node];
            let c: Vec<Option<Vec2>> = (0..8)
                .map(|i| {
                    let v = Vec3::new(if i & 1 == 0 { p.min.x } else { p.max.x }, if i & 2 == 0 { p.min.y } else { p.max.y }, if i & 4 == 0 { p.min.z } else { p.max.z });
                    self.project(&vp, w.transform_point3(v))
                })
                .collect();
            for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                if let (Some(a), Some(b)) = (c[a], c[b]) {
                    lines.push((vec![a, b], self.colour(p.kind), alpha, if sel { 1.6 } else { 1.0 }));
                }
            }
        }
        // Hands out of reach: a red ball where they were asked to go.
        for (i, st) in posed.limbs.iter().enumerate() {
            if !st.reached
                && let Some(t) = st.target
                && let Some(s) = self.project(&vp, t)
            {
                balls.push((s, 6.0, RED));
                let _ = i;
            }
        }
        if let Some(h) = self.handles()
            && self.drag.as_ref().is_none_or(|d| !matches!(d, Drag::Orbit { .. }))
            && let Some(o) = self.project(&vp, h.origin)
        {
            let colour = self.selected.map(|k| self.colour(k)).unwrap_or(WHITE);
            if h.arrows {
                let len = self.arrow_length();
                for (axis, c) in [(Vec3::X, 0xff5050u32), (Vec3::Y, 0x60e060), (Vec3::Z, 0x5090ff)] {
                    if let Some(e) = self.project(&vp, h.origin + axis * len) {
                        lines.push((vec![o, e], c, 1.0, 3.0));
                        let d = (e - o).normalize_or_zero();
                        let n = Vec2::new(-d.y, d.x);
                        lines.push((vec![e - d * 9.0 + n * 5.0, e, e - d * 9.0 - n * 5.0], c, 1.0, 3.0));
                    }
                }
                balls.push((o, 4.0, colour));
            }
            if let Some(axis) = h.ring {
                lines.push((self.ring_points(&vp, h.origin, axis), if axis == Vec3::Y { 0x60e060 } else { 0xff5050 }, 1.0, 3.0));
            }
            if let Some(b) = h.ball
                && let Some(s) = self.project(&vp, b)
            {
                balls.push((s, 8.0, GREEN));
            }
        }
        (lines, balls)
    }

    fn stage(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let me = cx.entity().downgrade();
        let frame = self.frame.clone();
        let bounds_cell = self.bounds.clone();
        let (lines, balls) = self.overlay();
        let canvas = canvas(
            move |bounds, window, cx| {
                let old = bounds_cell.get();
                bounds_cell.set(bounds);
                let s = window.scale_factor();
                if old.size != bounds.size {
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |v, cx| {
                            v.scale = s;
                            v.redraw(cx);
                        });
                    });
                }
            },
            move |bounds, _, window, _| {
                if let Some(img) = frame {
                    let _ = window.paint_image(bounds, bounds, Corners::default(), img, 0, false);
                }
                let at = |p: Vec2| point(bounds.origin.x + px(p.x), bounds.origin.y + px(p.y));
                for (pts, colour, alpha, width) in &lines {
                    let mut b = PathBuilder::stroke(px(*width));
                    let mut it = pts.iter();
                    let Some(first) = it.next() else { continue };
                    b.move_to(at(*first));
                    for p in it {
                        b.line_to(at(*p));
                    }
                    if let Ok(path) = b.build() {
                        let mut c: Hsla = rgb(*colour).into();
                        c.a = *alpha;
                        window.paint_path(path, c);
                    }
                }
                for (c, r, colour) in &balls {
                    window.paint_quad(fill(Bounds::centered_at(at(*c), size(px(r * 2.0), px(r * 2.0))), rgb(*colour)).corner_radii(px(*r)));
                }
            },
        )
        .size_full();
        div()
            .id("pe-stage")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .cursor(match &self.drag {
                Some(Drag::Orbit { moved: true, .. }) => CursorStyle::ClosedHand,
                Some(_) => CursorStyle::ClosedHand,
                None if self.hovered.is_some() => CursorStyle::PointingHand,
                None => CursorStyle::Arrow,
            })
            .child(canvas)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, e: &MouseDownEvent, window, cx| {
                    window.focus(&v.focus, cx);
                    let local = v.local(e.position);
                    match v.handle_at(local) {
                        Some(h) => v.start_handle(h, e.position),
                        None => v.drag = Some(Drag::Orbit { last: e.position, pan: e.modifiers.shift || e.modifiers.alt, moved: false, from: e.position }),
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|v, e: &MouseDownEvent, _, cx| {
                    v.drag = Some(Drag::Orbit { last: e.position, pan: true, moved: true, from: e.position });
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, _, cx| {
                if v.drag.is_some() {
                    if e.pressed_button.is_none() {
                        v.end_drag(e.position, cx);
                    } else {
                        v.drag_to(e.position, cx);
                    }
                    return;
                }
                let local = v.local(e.position);
                let hov = if v.handle_at(local).is_some() { None } else { v.piece_at(local) };
                if hov != v.hovered {
                    v.hovered = hov;
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|v, e: &MouseUpEvent, _, cx| v.end_drag(e.position, cx)))
            .on_mouse_up(MouseButton::Right, cx.listener(|v, e: &MouseUpEvent, _, cx| v.end_drag(e.position, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|v, e: &MouseUpEvent, _, cx| v.end_drag(e.position, cx)))
            .on_scroll(cx.listener(|v, e: &ScrollEvent, _, cx| {
                let dy = e.delta.pixel_delta(px(16.)).y / px(1.0);
                if let Some(o) = &mut v.orbit {
                    o.zoom(dy / 40.0);
                }
                v.redraw(cx);
            }))
    }
}

/// `to` relative to `dir` when it's inside it, else as given.
fn pathdiff(to: &Path, dir: &Path) -> String {
    to.strip_prefix(dir).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| to.to_string_lossy().to_string())
}

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-6 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// Where a ray meets a box (its distance along the ray), if it does.
fn ray_box(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let (mut t0, mut t1) = (0.0f32, f32::MAX);
    for i in 0..3 {
        if d[i].abs() < 1e-9 {
            if o[i] < lo[i] || o[i] > hi[i] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

impl Focusable for PoseEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for PoseEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .id("pose-editor")
            .key_context("PoseEditor")
            .track_focus(&self.focus)
            .on_action(cx.listener(|v, _: &PoseUndo, _, cx| v.undo(cx)))
            .on_action(cx.listener(|v, _: &PoseRedo, _, cx| v.redo(cx)))
            .on_action(cx.listener(|v, _: &Save, _, cx| v.save(cx)))
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    v.selected = None;
                    cx.notify();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xc9cbd0));
        if let Err(e) = &self.figure {
            return root.child(div().flex_1().flex().items_center().justify_center().p_4().text_sm().child(format!("Couldn't open {}: {e}", self.path.display())));
        }
        let stage = self.stage(cx);
        let note = self.note.clone().map(|n| div().absolute().bottom(px(8.)).right(px(8.)).max_w(px(360.)).px_2().py_1().rounded_md().bg(hsla(0., 0., 0., 0.55)).text_xs().text_color(rgb(WHITE)).child(n));
        let card = div().absolute().bottom(px(14.)).left_0().right_0().flex().justify_center().child(self.card(cx));
        let bar = self.toolbar(cx);
        root.child(bar).child(stage.child(card).children(note))
    }
}

impl BasePanel for PoseEditor {
    fn panel_name(&self) -> &'static str {
        "Pose"
    }
    fn on_removed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(PoseEvent::Closed);
    }
    fn set_active(&mut self, active: bool, _: &mut Window, cx: &mut Context<Self>) {
        if active {
            cx.emit(PoseEvent::Activated);
        }
    }
    fn dump(&self, _: &App) -> PanelState {
        let mut s = PanelState::new(self.panel_name());
        s.info = PanelInfo::panel(serde_json::json!({ "path": self.path }));
        s
    }
}

impl Panel for PoseEditor {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Pose".into());
        let name = if self.dirty() { format!("{name} •") } else { name };
        div().flex().items_center().gap_1().child(Icon::new(gpui_kit::assets::IconName::PersonStanding).xsmall()).child(div().max_w(px(180.)).truncate().child(name))
    }
    fn inner_padding(&self, _: &App) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn rays_hit_boxes_and_segments_measure() {
        assert_eq!(ray_box(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z, Vec3::splat(-1.0), Vec3::ONE), Some(4.0));
        assert_eq!(ray_box(Vec3::new(3.0, 0.0, 5.0), Vec3::NEG_Z, Vec3::splat(-1.0), Vec3::ONE), None);
        assert!((seg_dist(Vec2::new(5.0, 3.0), Vec2::ZERO, Vec2::new(10.0, 0.0)) - 3.0).abs() < 1e-5);
        assert!(is_pose(Path::new("a/trooper.pose.json")) && !is_pose(Path::new("a/trooper.json")));
    }
}
