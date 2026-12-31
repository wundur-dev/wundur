//! Somebody as a model to draw, with our body or with GNM's. Then our own is still there, out of sight
//! in GNM's shape: it wears the clothes, and GNM's skin and mouth are drawn in place of its own.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use wundur_human::body::{Held, places_of};
use wundur_human::data::Body;
use wundur_human::mouth::LARGE;
use wundur_human::world_look::is_style;
use wundur_human::{Clips, Human, SLIDERS, Settings, Slider, Tattoo, Wear};
use wundur_render::glam::{EulerRot, IVec3, Quat, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Lit, Material, Prim};
use wundur_render::pose::Scene;

use crate::data::{Gnm, Part};
use crate::jaw::{self, Jaw};
use crate::lashes::{self, Lashes};
use crate::light::{self, ease};
use crate::line::Line;
use crate::moves::{self, Does};
use crate::under::Ground;
use crate::{seams, throat};

/// How far eyes turn to either side, and up (degrees), at most.
const TURN: [f32; 2] = [32.0, 22.0];

/// How far from the middle of an eye its iris reaches (metres).
const IRIS: f32 = 0.0066;

/// How far the upper lids are raised on a face that does nothing. The average of all the scans
/// looks sleepy: its lids are 2.6 mm over the middle of the pupils, where 4 is usual.
const AWAKE: f32 = 0.42;

/// The colour of what there is in a mouth.
const TOOTH: Vec3 = Vec3::new(0.62, 0.56, 0.47);
const GUM: Vec3 = Vec3::new(0.32, 0.09, 0.08);
const TONGUE: Vec3 = Vec3::new(0.40, 0.12, 0.11);
/// How far from an eye's middle its socket goes, in metres, and what little light there is in it.
const SOCKET: f32 = 0.035;
const DARK: Vec3 = Vec3::new(0.26, 0.19, 0.17);

/// How strongly what is wet on the front teeth glints.
const WET: f32 = 0.05;

/// What only says how thick the line along the jaw is, and whether the border goes on to it.
const LINE: &str = "gnm_line";

/// How thick the border is at most (metres).
const BORDER: f32 = 0.004;

/// How far over the skin brows lie (metres).
const BROWS: f32 = 0.0006;

/// How much rougher skin is that is all drawn.
const MATTE: f32 = 1.4;

/// How much more or less of a row of teeth can show (metres).
const MORE: f32 = 0.003;

/// How distinct a jaw can be, at most: one in some hundreds has such a one.
const DISTINCT: f32 = 3.0;

/// How far behind itself the line round the skin is drawn (metres).
const BEHIND: f32 = 0.014;

/// The same of a head and its neck, further than any of it is behind the rest: they have a border and no lines
/// inside it, which would come and go at the nose and the ears as they turn.
const OPEN: f32 = 0.08;

/// The same where the border goes on to the line along the jaw: that far before itself, in front of the neck and of
/// what is right behind the edge of the jaw.
const JAW: f32 = -0.008;

/// How far before itself the edge in the line along the jaw is drawn (metres), at the chin and at the sides: over what
/// the skin bulges beside it.
const BEFORE: [f32; 2] = [0.008, 0.014];

/// From where up that is so, on GNM's usual person: where the neck begins (metres).
const HEAD: f32 = 1.44;

/// What the face's muscles move of one part of the model: each corner, and the points of the skin it
/// goes with.
struct Goes {
    prim: usize,
    /// The skin under it, and which way is out of that at each of its places.
    on: Ground,
    out: Vec<Vec3>,
    with: Vec<(usize, [(usize, f32); 3])>,
}

/// A point of the mouth's, or of the cheeks' inside, that is some way back: the skin's points that may be the
/// nearest to it as the face moves, and how much it is held under that one.
struct Over {
    at: usize,
    near: Vec<u16>,
    much: f32,
}

/// Part of the model at rest, before the face moves it: which, and its positions and normals.
type Rest = (usize, Vec<Vec3>, Option<Vec<Vec3>>);

/// Which way it is from the skull's middle, where it is now, and the way out ([`Human::scalp`]).
type Scalp = Vec<(Vec3, Vec3, Vec3)>;

/// How a place is held: by which joints, and how much by each.
pub(crate) type Hold = ([u16; 4], Vec4);

/// What was drawn over the skin's pictures: which ones have it ([`wundur_render::gltf::Texture::id`]), and of the line
/// along a jaw, which is in the first of them, for how thick a border it is and what was there before.
#[derive(Default)]
struct Painted {
    on: [u64; 3],
    thick: f32,
    was: Vec<(usize, [u8; 4])>,
}

/// How somebody was before a slider was taken hold of, and what is nearest to what on them.
struct Draft {
    now: Settings,
    shape: Vec<Vec3>,
    points: Vec<Vec3>,
    rest: Vec<Rest>,
    parts: Vec<(Vec<u32>, Vec<Vec3>)>,
}

/// Where GNM's points and our own body's positions are for some settings, before they stand on the
/// floor.
struct Shape {
    /// Our body as the settings have it, how much of it is kept, of the head and of the rest, how crisp the
    /// jaw is, how large the teeth are, how much of the upper and the lower ones shows, and what there is under
    /// the eyes and under the chin.
    of: (Vec<Vec3>, [f32; 8]),
    points: Vec<Vec3>,
    ours: Vec<Vec3>,
}

/// What there is of somebody while GNM's skin is drawn.
struct Googles {
    shape: Shape,
    /// Our own skin, kept meanwhile, and what was read off it.
    own: (Prim, Option<Held>),
    handles: Vec<[(Vec3, Vec3); 2]>,
    scalp: Scalp,
    /// Where each of GNM's points is: at rest, and as clothes and shoes have them.
    points: Vec<Vec3>,
    /// Each part of the model that moves, at rest.
    rest: Vec<Rest>,
    goes: Vec<Goes>,
    lashes: Vec<Lashes>,
    /// How each eye shuts.
    shut: [Vec<(usize, Vec3)>; 2],
    /// The skin between the eyes, which slides over what is there at rest.
    bone: Ground,
    /// From which part of the model on it is GNM's mouth: after ours, and their outlines.
    mouth: usize,
    drafted: Option<Draft>,
    /// What of the mouth is held under the skin.
    over: Vec<Over>,
    /// The skin's triangles round the mouth, and whether each is outside of it.
    lips: Vec<([usize; 3], bool)>,
    /// How rough our own skin is.
    shine: f32,
    /// How soft the light on their face is.
    soft: f32,
    /// The part that is the line round the skin, if it has one.
    line: Option<usize>,
    /// The part that is the inside of the cheeks, and which of the skin's corners it has.
    lining: (usize, Vec<u32>),
    /// The line along the jaw, for one with a border, and the part that is its edge.
    jaw: Option<(usize, Line)>,
}

pub struct Somebody {
    /// Our body, and all that is drawn.
    pub human: Human,
    settings: Settings,
    wear: Wear,
    /// What their face does, which is no part of who they are.
    does: Does,
    googles: Option<Googles>,
    painted: Option<Painted>,
}

/// What of a drawn look is not among the sliders of style.
const INKED: [&str; 5] = ["cut_toned", "cut_line", "eye_ring", "iris_light", "lid_shadow"];

/// What skin, eyes and brows have on somebody real.
const ALIVE: [&str; 4] = ["skin_natural", "eye_wet", "brow_hairs", "brow_soft"];

/// Of style, and not faded: how much there is of all that is painted, each of which is; pores, which
/// are the skin's own; the light in their eyes, without which nobody looks alive, not in a photograph either; and what
/// only says where, how large or which one something is.
const STAYS: [&str; 8] = ["paint_all", "paint_pattern", "paint_crisp", "pores", "hair_ink_width", "eye_light", "eye_light_size", "eye_light_side"];

/// The settings as they are drawn: the more real, the less there is of what is painted and inked. The
/// border stays until it is nearly real.
pub fn drawn(s: &Settings) -> Settings {
    let (real, usual) = (s.of("gnm_real"), wundur_human::bodies::fresh());
    let mut d = *s;
    if real <= 0.0 {
        return d;
    }
    let fades = |x: &Slider| INKED.contains(&x.id) || is_style(x) && !x.id.starts_with("gnm") && !STAYS.contains(&x.id);
    for x in SLIDERS.iter().filter(|x| fades(x)) {
        let less = if x.id == "outline" { ((real - 0.75) / 0.25).clamp(0.0, 1.0) } else { real };
        // Lips keep most of their colour: everybody's have some.
        let to = if x.id == "paint_lips" { 0.8 * s.of(x.id) } else { 0.0 };
        d.set(x.id, s.of(x.id) + (to - s.of(x.id)) * less);
    }
    for id in ALIVE {
        d.set(id, s.of(id).max(usual.of(id) * real));
    }
    d
}

/// The colours of the line round the skin, which say how far behind itself each place of it is drawn, in times
/// [`BEHIND`]. If there is a line `along` the `jaw` (0 to 1) it goes on to that.
fn border(along: f32, jaw: &Line) -> Option<Vec<Vec4>> {
    let gnm = Gnm::get();
    let k = |x: f32, a: f32, b: f32| ((x - a) / (b - a)).clamp(0.0, 1.0);
    Some(gnm.corners.iter().map(|v| {
        let (at, open) = (gnm.points[*v as usize], JAW + (OPEN - JAW) * (1.0 - along * jaw.joins(*v as usize)[0]).powi(3));
        Vec3::ONE.extend(1.0 + (open / BEHIND - 1.0) * k(at.y, HEAD - 0.04, HEAD) * k(at.x.abs(), 0.16, 0.12))
    }).collect())
}

/// The colour of a part of the mouth that so much light gets to (0 to 1). That has been round the mouth, and is red
/// from it, but teeth stay the lightest there is in it.
pub(crate) fn lit(part: Part, k: f32) -> Vec3 {
    let red = Vec3::new(k, k.powf(1.45), k.powf(1.5));
    match part {
        Part::Tooth => TOOTH * Vec3::new(k, k.powf(1.22), k.powf(1.19)),
        Part::Gum => GUM * red,
        Part::Tongue => TONGUE * red,
    }
}

/// How much each point of the skin is of our own body's positions, as our skin is drawn, and whether nobody sees it under
/// what is worn. In under cloth our skin's edge is drawn by having its last positions come along to there, in a few large
/// triangles. GNM's points stay where they are: they are the more of those the nearer these have come, and what is
/// further in than that edge isn't seen.
pub(crate) fn laid(human: &Human) -> Vec<(([u16; 3], Vec3), bool)> {
    let (hidden, ends) = (human.unseen(), human.skin_ends());
    Gnm::get().on.iter().map(|(v, k)| {
        let come = v.map(|v| ends.get(&usize::from(v)).map(|(_, far)| *far));
        let much: [f32; 3] = std::array::from_fn(|c| come[c].map_or(0.0, |far| k[c] / (1.0 - far)));
        let edge = much.iter().sum::<f32>();
        let unseen = edge >= 1.0 || v.iter().all(|v| hidden[*v as usize]);
        let rest = (0..3).filter(|c| come[*c].is_none()).map(|c| k[c]).sum::<f32>();
        let k = match edge {
            0.0 => *k,
            _ if edge >= 1.0 => Vec3::from_array(much) / edge,
            _ => Vec3::from_array(std::array::from_fn(|c| if come[c].is_some() { much[c] } else { k[c] * (1.0 - edge) / rest })),
        };
        ((*v, k), unseen)
    }).collect()
}

/// How a place is held that is so much of each of these.
pub(crate) fn together(of: impl Iterator<Item = (Hold, f32)>) -> Hold {
    let mut all: Vec<(u16, f32)> = Vec::with_capacity(12);
    for ((bones, weights), k) in of {
        for (b, w) in bones.iter().zip(weights.to_array()) {
            match all.iter_mut().find(|x| x.0 == *b) {
                Some(x) => x.1 += w * k,
                None => all.push((*b, w * k)),
            }
        }
    }
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.resize(4, (0, 0.0));
    let sum = all.iter().map(|x| x.1).sum::<f32>().max(1e-6);
    (std::array::from_fn(|i| all[i].0), Vec4::from_array(std::array::from_fn(|i| all[i].1 / sum)))
}

impl Shape {
    fn asked(s: &Settings) -> (Vec<Vec3>, [f32; 8]) {
        (places_of(s), ["gnm_face", "gnm_body", "gnm_jaw", "teeth_size", "teeth_upper", "teeth_lower", "eye_bags", "under_chin"].map(|id| s.of(id)))
    }

    /// The body these settings make, as somebody of GNM's: `was`, if that is still it.
    fn of(s: &Settings, was: Option<Shape>) -> Shape {
        let (asked, much) = Shape::asked(s);
        if let Some(was) = was.filter(|w| w.of.1 == much && w.of.0 == asked) {
            return was;
        }
        let gnm = Gnm::get();
        let mut points = gnm.person(&crate::near::nearest(&asked));
        let mut ours = gnm.ours(&points);
        // What no person of GNM's has.
        let left: Vec<Vec3> = asked.iter().zip(&ours).map(|(a, b)| *a - *b).collect();
        let left = shared_out(&left, [much[0], much[1]]);
        ours.iter_mut().zip(&left).for_each(|(p, d)| *p += *d);
        keep(&mut points, &left);
        flat(&mut points, -much[6]);
        let [_, _, crisp, size, upper, lower, _, full] = much;
        teeth(&mut points, size, [lower, upper]);
        if much[0] > 0.0 {
            narrow(&mut points);
        }
        if crisp != 0.0 || full != 0.0 {
            let was = gnm.ours(&points);
            if crisp != 0.0 {
                jaw::distinct().iter().for_each(|(i, d)| points[*i as usize] += *d * (crisp * DISTINCT));
            }
            // Our own body has little to say about what is there: this is how people differ.
            if full != 0.0 {
                throat::firm().iter().for_each(|(i, d)| points[*i as usize] -= *d * (full * throat::FIRM));
            }
            ours.iter_mut().zip(was.iter().zip(gnm.ours(&points))).for_each(|(p, (a, b))| *p += b - *a);
        }
        Shape { of: (asked, much), points, ours }
    }
}

impl Somebody {
    /// Somebody of ours, with nothing on yet and unpainted: [`Somebody::set`] makes them who they are.
    pub fn new(settings: Settings) -> Somebody {
        Somebody { human: Human::new(settings), settings, wear: Wear::none(), does: Does::default(), googles: None, painted: None }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Whether GNM's body is drawn.
    pub fn is_googles(&self) -> bool {
        self.googles.is_some()
    }

    /// Take these, wear this and be inked so (pictures are found from `dir`): what of that couldn't be
    /// used. What their face does stays.
    pub fn set(&mut self, settings: Settings, wear: &Wear, tattoos: &[Tattoo], dir: &Path) -> Vec<String> {
        self.undraft();
        let rests = |s: &Settings| s.with("gnm_smile", 0.0).with(LINE, 0.0);
        let same = rests(&settings) == rests(&self.settings) && *wear == self.wear;
        let smiles = settings != self.settings;
        (self.settings, self.wear) = (settings, wear.clone());
        if settings.is_googles() {
            let wrong = self.human.tattoo(tattoos, dir);
            if !same || self.googles.is_none() {
                self.build();
            } else {
                self.human.paint();
                self.paint_over(false);
                if let Some(Googles { line: Some(line), jaw: Some((_, jaw)), .. }) = &self.googles {
                    self.human.model.meshes[0].prims[*line].colors = border(settings.of(LINE), jaw);
                }
                if smiles {
                    self.make_face();
                }
            }
            return wrong;
        }
        self.back();
        self.human.own_shape();
        self.human.set(settings);
        self.human.dress(wear);
        let wrong = self.human.tattoo(tattoos, dir);
        if self.painted.take().is_some() {
            self.human.unpaint();
        }
        self.human.paint();
        self.make_face();
        wrong
    }

    /// Draw over the pictures of our skin what GNM's needs: they go on where it goes over their edges ([`seams`]), and
    /// the line along the jaw is as it is to be now, in place of the one that is there. `anew`: the jaw is another.
    fn paint_over(&mut self, anew: bool) {
        let was = self.painted.take().unwrap_or_default();
        let Some(g) = &self.googles else { return };
        let jaw = g.jaw.as_ref().map(|j| (&g.points, &j.1));
        let thick = jaw.map_or(0.0, |_| self.human.settings().of("outline") * BORDER * self.settings.of(LINE));
        let mut now = Painted { thick, ..was };
        for (i, picture) in self.human.model.images.iter_mut().enumerate().take(now.on.len()) {
            // (One that was painted again since has nothing over it.)
            let fresh = picture.as_ref().is_some_and(|t| t.id() != was.on[i]);
            let other = i == 0 && (was.thick != thick || anew && thick > 0.0);
            let Some(clean) = picture.take_if(|_| fresh || other) else { continue };
            let done = clean.drawn_on(|wide, px| {
                if fresh {
                    seams::close(wide, px, i == 1);
                } else {
                    now.was.iter().for_each(|(i, c)| px[*i..i + 4].copy_from_slice(c));
                }
                if i == 0 {
                    now.was = jaw.filter(|_| thick > 0.0).map(|(points, line)| line.paint(points, thick, wide, px)).unwrap_or_default();
                }
            });
            now.on[i] = done.id();
            *picture = Some(done);
        }
        self.painted = Some(now);
    }

    /// Have their face do this.
    pub fn act(&mut self, does: Does) {
        if does != self.does {
            self.does = does;
            self.make_face();
        }
    }

    pub(crate) fn does(&self) -> &Does {
        &self.does
    }

    /// Which parts of the model are GNM's teeth with their gums and the tongue, and the inside of the cheeks.
    pub(crate) fn mouth(&self) -> Option<[usize; 2]> {
        self.googles.as_ref().map(|g| [g.mouth, g.lining.0])
    }

    /// Ask something of them as they would be with these settings, on GNM's model all the same.
    pub(crate) fn as_if<T>(&mut self, settings: Settings, ask: impl FnOnce(&mut Somebody) -> T) -> T {
        let was = std::mem::replace(&mut self.settings, settings);
        self.build();
        let answer = ask(self);
        self.settings = was;
        self.build();
        answer
    }

    /// Show them nearly so at once, while a slider that shapes them is dragged: what they wear goes along
    /// with the skin under it. [`Somebody::set`] makes it right after. Whether that can be done: it can't
    /// where something else changes than their shape.
    pub fn draft(&mut self, settings: Settings, wear: &Wear) -> bool {
        let gnm = Gnm::get();
        let Some(g) = self.googles.as_mut().filter(|_| settings.is_googles() && *wear == self.wear) else { return false };
        if g.drafted.as_ref().is_some_and(|d| d.now == settings) {
            return true;
        }
        if g.drafted.is_none() && Shape::asked(&settings) == g.shape.of {
            return false;
        }
        let shape = Shape::of(&settings, None);
        if g.drafted.is_none() {
            let prims = &self.human.model.meshes[0].prims;
            let skin = &g.points[..gnm.skin];
            let own = |i: usize| i == 0 || i >= g.mouth || Some(i) == g.line;
            g.drafted = Some(Draft {
                now: self.settings,
                shape: g.shape.points.clone(),
                points: g.points.clone(),
                rest: g.rest.clone(),
                parts: prims.iter().enumerate().map(|(i, p)| if own(i) { (vec![], vec![]) } else { (nearest(&p.positions, skin), p.positions.clone()) }).collect(),
            });
        }
        let Some(mut d) = g.drafted.take() else { return false };
        let mut by: Vec<Vec3> = shape.points.iter().zip(&d.shape).map(|(a, b)| *a - *b).collect();
        let low = |at: &mut dyn Iterator<Item = f32>| at.fold(f32::MAX, f32::min);
        let up = low(&mut d.points[..gnm.skin].iter().map(|p| p.y)) - low(&mut d.points[..gnm.skin].iter().zip(&by).map(|(p, d)| p.y + d.y));
        by.iter_mut().for_each(|d| d.y += up);
        g.points = d.points.iter().zip(&by).map(|(p, d)| *p + *d).collect();
        let kinds = self.human.parts();
        let eyes = [by[by.len() - 2], by[by.len() - 1]];
        let moved = |i: usize, near: &[u32], at: &[Vec3]| -> Vec<Vec3> {
            let eye = matches!(kinds.get(i), Some(&"eyes" | &"eye_water"));
            at.iter().zip(near).map(|(p, n)| *p + if eye { eyes[usize::from(p.x < 0.0)] } else { by[*n as usize] }).collect()
        };
        for (i, (near, at)) in d.parts.iter().enumerate().filter(|x| !x.1.0.is_empty()) {
            self.human.model.meshes[0].prims[i].positions = moved(i, near, at);
        }
        for (now, was) in g.rest.iter_mut().zip(&d.rest) {
            if !d.parts[was.0].0.is_empty() {
                now.1 = moved(was.0, &d.parts[was.0].0, &was.1);
            }
        }
        d.now = settings;
        g.drafted = Some(d);
        self.make_face();
        true
    }

    /// As it was before anything was only drafted.
    fn undraft(&mut self) {
        let Some(g) = &mut self.googles else { return };
        let Some(d) = g.drafted.take() else { return };
        (g.points, g.rest) = (d.points, d.rest);
        for (i, (near, at)) in d.parts.into_iter().enumerate() {
            if !near.is_empty() {
                self.human.model.meshes[0].prims[i].positions = at;
            }
        }
        self.make_face();
    }

    /// Our body as it was before GNM's skin was drawn in it. What shape that had comes back.
    fn back(&mut self) -> Option<Shape> {
        self.undraft();
        let g = self.googles.take()?;
        self.human.swap_skin(g.own.0, g.own.1);
        let kinds = self.human.parts();
        let things = kinds.len();
        let model = &mut self.human.model;
        model.materials[0].roughness = g.shine;
        model.materials.iter_mut().zip(&kinds).filter(|x| *x.1 == "lashes").for_each(|(m, _)| m.lit = Lit::Plain);
        // What came after its own: the mouth, and any outlines.
        model.meshes[0].prims.truncate(things);
        model.materials.truncate(things);
        for (i, pos, nrm) in g.rest.into_iter().filter(|r| r.0 > 0 && r.0 < things) {
            let p = &mut model.meshes[0].prims[i];
            (p.positions, p.normals) = (pos, nrm);
        }
        Some(g.shape)
    }

    fn build(&mut self) {
        let (gnm, body) = (Gnm::get(), Body::get());
        let was = self.back();
        // Our own face does nothing meanwhile.
        self.human.shut_eyes(0.0);
        self.human.say(&[]);
        self.human.express(&[]);
        let look = drawn(&self.settings);
        let shape = Shape::of(&self.settings, was);
        let mut points = shape.points.clone();
        let (over, lips) = find_over(&points);
        self.human.take_shape(look, &self.wear, shape.ours.clone());
        self.human.paint();
        let (handles, scalp) = (self.human.handles(), self.human.scalp());

        // It stands on its soles: all of it was moved up or down for that.
        let hips = body.joints[0].head[0];
        let up = Vec3::Y * (self.human.places()[hips].y - shape.ours[hips].y);
        points.iter_mut().for_each(|p| *p += up);

        let parts = self.human.parts();
        let places = self.human.places().to_vec();
        let on = laid(&self.human);
        let own = self.human.model.meshes[0].prims[0].clone();
        // How each of its own positions is held, and how far cloth has pressed the skin in there. (The skin has
        // more corners after the body's own, in its face.)
        let run = &body.indices[body.parts[0].start..body.parts[0].start + body.parts[0].len];
        let (first, last) = run.iter().fold((usize::MAX, 0), |(a, b), i| (a.min(*i as usize), b.max(*i as usize)));
        let mut at = vec![0usize; places.len()];
        (first..=last).for_each(|c| at[body.verts[c] as usize] = c - first);
        let (bones, weights) = (own.joints.as_ref().unwrap(), own.weights.as_ref().unwrap());
        // Where the skin's edge is drawn in under cloth it goes a long way along itself: that is no pressing.
        let ends = self.human.skin_ends();
        let pressed = |v: usize| own.positions[at[v]] - ends.get(&v).map_or(places[v], |(n, k)| places[v].lerp(places[*n], *k));
        for (p, ((v, k), _)) in points.iter_mut().zip(&on) {
            let k = k.to_array();
            *p += (0..3).map(|c| pressed(v[c] as usize).clamp_length_max(0.012) * k[c]).sum::<Vec3>();
        }
        let hold = |(bones, weights): (&[[u16; 4]], &[Vec4]), (v, k): &([u16; 3], Vec3)| together(v.iter().zip(k.to_array()).map(|(v, k)| { let i = at[*v as usize]; ((bones[i], weights[i]), k) }));
        let [head, neck] = ["mixamorig:Head", "mixamorig:Neck"].map(|n| body.joint(n).expect("a head on a neck") as u16);
        let all = |of: (&[[u16; 4]], &[Vec4])| -> Vec<Hold> {
            let mut held = on.iter().map(|(on, _)| hold(of, on)).collect::<Vec<Hold>>();
            throat::evenly(&mut held, head, neck);
            held
        };
        let held = all((bones, weights));
        let plainly: Option<Held> = self.human.held_plainly().map(|(b, w)| { let held = all((b, w)); gnm.corners.iter().map(|p| held[*p as usize]).unzip() });
        let unseen: Vec<bool> = on.iter().map(|on| on.1).collect();
        let shown: Vec<bool> = unseen.iter().map(|u| !u).collect();
        crate::under::tuck_in(&mut points, &self.human.cloth(), &shown);
        let n = gnm.parts.len();
        // The light there is in a mouth: less and less of it, further in from its front teeth.
        let front = gnm.points[gnm.skin..gnm.skin + n].iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let light = |p: Vec3| {
            let k = ((front - p.z - 0.005) / 0.024).clamp(0.0, 1.0);
            1.0 - 0.88 * k * k * (3.0 - 2.0 * k)
        };
        // Just inside the lips' edge it is less light already, and redder. That edge lies on nothing in
        // our picture either: bits of it would be skin.
        let teeth = gnm.points[gnm.skin..gnm.skin + n].iter().sum::<Vec3>() / n as f32;
        // The line that is drawn between them is this, darker.
        let line = look.of("paint_lip_line") * look.of("paint_all");
        let dark = Vec3::new(0.42, 0.24, 0.24) * (1.0 - 0.6 * line);
        let rim = |i: usize| {
            let k = match gnm.from_inside[i] { 0 => 1.0, 1 => 0.7 + 0.3 * line, 2 => 0.3 + 0.2 * line, _ => 0.0 } * ((0.06 - gnm.points[i].distance(Vec3::new(0.0, teeth.y, front))) / 0.01).clamp(0.0, 1.0);
            Vec3::ONE.lerp(dark, k)
        };
        // How far each is from the jaw's edge. What is right under it mirrors nothing of what is round them,
        // only a neck.
        let from_jaw = Jaw::find(&points).measure(&points);
        let mirrors = |i: usize| {
            let k = |a: f32, b: f32| { let k = ((-from_jaw[i] - a) / (b - a)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
            1.0 - 0.92 * k(-0.001, 0.004) * (1.0 - k(0.035, 0.06))
        };
        let normals = normals(&points);
        // Behind the lids it is the skin below that eye, in the dark: it shows at an eye's corners.
        let eyes = &gnm.points[gnm.points.len() - 2..];
        let point = |c: u32| gnm.corners[c as usize] as usize;
        let is_inside = |t: &[u32; 3]| t.iter().all(|c| gnm.is_inside(point(*c)));
        let is_socket = |t: &[u32; 3]| is_inside(t) && t.iter().all(|c| eyes.iter().any(|e| e.distance(gnm.points[point(*c)]) < SOCKET));
        let is_lining = |t: &[u32; 3]| is_inside(t) && !is_socket(t);
        let below = [0, 1].map(|e| {
            let at = eyes[e] - Vec3::Y * 0.02;
            let far = |c: &usize| gnm.points[gnm.corners[*c] as usize].distance_squared(at);
            gnm.uv[(0..gnm.corners.len()).filter(|c| gnm.from_inside[gnm.corners[*c] as usize] > 4).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()]
        });
        let mut uv = gnm.uv.clone();
        let mut colors: Vec<Vec4> = gnm.corners.iter().map(|p| rim(*p as usize).extend(mirrors(*p as usize))).collect();
        for c in gnm.triangles.as_chunks::<3>().0.iter().filter(|t| is_socket(t)).flatten() {
            uv[*c as usize] = below[usize::from(gnm.points[point(*c)].x < 0.0)];
            colors[*c as usize] = DARK.extend(0.0);
        }
        let skin = Prim {
            positions: gnm.corners.iter().map(|p| points[*p as usize]).collect(),
            normals: Some(gnm.corners.iter().map(|p| normals[*p as usize]).collect()),
            uv0: Some(uv),
            uv1: None,
            joints: Some(gnm.corners.iter().map(|p| held[*p as usize].0).collect()),
            weights: Some(gnm.corners.iter().map(|p| held[*p as usize].1).collect()),
            indices: gnm.triangles.as_chunks::<3>().0.iter().filter(|t| !is_lining(t) && !t.iter().all(|c| unseen[gnm.corners[*c as usize] as usize])).flatten().copied().collect(),
            colors: Some(colors),
            shapes: vec![],
            told: vec![],
            ..own.clone()
        };
        let own = self.human.swap_skin(skin, plainly);
        // Nothing is drawn along a jaw through a beard or a mask. Hair on a head swings away from it.
        let mut hides = self.human.beard();
        hides.extend(parts.iter().zip(&self.human.model.meshes[0].prims).filter(|p| *p.0 == "mask").flat_map(|p| &p.1.positions));
        let jaw = Line::on(&points, &normals, &hides);
        let model = &mut self.human.model;
        // GNM's teeth, not ours. Of the water over the eyes only what is on the iris, where it glints:
        // the edge along the lids would stay where it is as they move.
        for (i, kind) in parts.iter().enumerate() {
            let p = &mut model.meshes[0].prims[i];
            match *kind {
                "mouth" => p.indices.clear(),
                "eye_water" => {
                    let middles = [points[points.len() - 2], points[points.len() - 1]];
                    let on = |c: u32| {
                        let at = p.positions[c as usize];
                        (at - middles[usize::from(at.x < 0.0)]).truncate().length() < IRIS
                    };
                    p.indices = p.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|c| on(*c))).flatten().copied().collect();
                    // Where a light is painted in them it doesn't: from the side one would see two.
                    if let Some(m) = p.material {
                        model.materials[m].base.w = (1.0 - 2.0 * look.of("eye_light")).max(0.0);
                    }
                }
                // Black ones that shone would be grey on a shut eye, where they lie to the light.
                "lashes" => model.materials[i].lit = Lit::Eye,
                _ => {}
            }
        }
        let color = |(i, p): (usize, &Part)| {
            // Teeth beside the front ones are under the cheeks: less gets to them.
            let back = if *p == Part::Tooth { 0.005 } else { 0.0 };
            lit(*p, light(gnm.points[gnm.skin + i] - Vec3::Z * back)).extend(1.0)
        };
        // The line round the skin goes round GNM's: the same, a little larger and inside out.
        let line = (model.meshes[0].prims.len() > parts.len()).then_some(parts.len());
        if let Some(line) = line {
            let skin = model.meshes[0].prims[0].clone();
            let inside = |c: u32| gnm.is_inside(gnm.corners[c as usize] as usize);
            let indices = skin.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().any(|c| inside(*c))).flat_map(|t| [t[0], t[2], t[1]]).collect();
            // Drawn some way behind itself, it leaves out what isn't an edge: the folds round a nose and
            // under eyes, which close and open as the face moves.
            let was = model.meshes[0].prims[line].material.and_then(|m| model.materials.get(m)).cloned().unwrap_or_default();
            let colors = border(self.settings.of(LINE), &jaw);
            model.meshes[0].prims[line] = Prim { indices, uv0: None, colors, material: Some(model.materials.len()), ..skin };
            model.materials.push(Material { lit: Lit::Shell, metallic: BEHIND, ..was });
        }
        // Drawn skin has no shine.
        let shine = model.materials[0].roughness;
        model.materials[0].roughness *= 1.0 + MATTE * (1.0 - self.settings.of("gnm_real"));
        // All of the mouth is lit alike, softly and less and less further in, with the lips' shadow on
        // it; only over the front teeth is there something that glints. Shiny, its depth would show.
        let from = model.meshes[0].prims.len();
        let mouth = Prim {
            positions: points[gnm.skin..gnm.skin + n].to_vec(),
            normals: Some(vec![Vec3::Z; n]),
            uv0: None,
            uv1: None,
            colors: Some(gnm.parts.iter().enumerate().map(color).collect()),
            joints: Some(vec![[head, 0, 0, 0]; n]),
            weights: Some(vec![Vec4::X; n]),
            indices: vec![],
            material: None,
            shapes: vec![],
            told: vec![],
        };
        let back = |i: u16| front - gnm.points[i as usize].z;
        let part = |i: u16| gnm.parts[i as usize - gnm.skin];
        // Nobody sees the gums behind the last teeth, and in a slim jaw they would come through it.
        let seen = |t: &&[u16; 3]| !t.iter().all(|i| part(*i) == Part::Gum && back(*i) > 0.036);
        let glints = |t: &&[u16; 3]| t.iter().all(|i| part(*i) == Part::Tooth && back(*i) < 0.012);
        let of = |on: &dyn Fn(&&[u16; 3]) -> bool| gnm.mouth.iter().filter(on).flatten().map(|i| (*i as usize - gnm.skin) as u32).collect::<Vec<_>>();
        for (indices, colors, material) in [
            (of(&seen), mouth.colors.clone(), Material { name: "mouth".into(), lit: Lit::Eye, roughness: 0.42, double_sided: true, ..Default::default() }),
            (of(&glints), None, Material { name: "teeth_wet".into(), lit: Lit::Clear, base: Vec4::new(0.01, 0.01, 0.01, WET), roughness: 0.2, alpha: Alpha::Soft(0.995), ..Default::default() }),
        ] {
            model.meshes[0].prims.push(Prim { indices, colors, material: Some(model.materials.len()), ..mouth.clone() });
            model.materials.push(material);
        }
        // The inside of the cheeks is the skin's own.
        let skin = &model.meshes[0].prims[0];
        let (mut corners, mut indices) = (vec![], vec![]);
        let mut which = HashMap::new();
        for c in gnm.triangles.as_chunks::<3>().0.iter().filter(|t| is_lining(t)).flatten() {
            indices.push(*which.entry(*c).or_insert_with(|| { corners.push(*c); corners.len() as u32 - 1 }));
        }
        let inside = Prim {
            positions: corners.iter().map(|c| skin.positions[*c as usize]).collect(),
            normals: skin.normals.as_ref().map(|n| corners.iter().map(|c| n[*c as usize]).collect()),
            uv0: None,
            uv1: None,
            colors: Some(corners.iter().map(|c| lit(Part::Gum, light(gnm.points[gnm.corners[*c as usize] as usize])).extend(1.0)).collect()),
            joints: skin.joints.as_ref().map(|j| corners.iter().map(|c| j[*c as usize]).collect()),
            weights: skin.weights.as_ref().map(|w| corners.iter().map(|c| w[*c as usize]).collect()),
            indices,
            material: Some(model.materials.len()),
            shapes: vec![],
            told: vec![],
        };
        let lining = (model.meshes[0].prims.len(), corners);
        model.meshes[0].prims.push(inside);
        model.materials.push(Material { name: "cheeks".into(), lit: Lit::Eye, double_sided: true, ..Default::default() });
        let jaw = line.map(|line| {
            let ink = model.meshes[0].prims[line].material.map(|m| model.materials[m].clone()).unwrap_or_default();
            let (positions, normals) = jaw.edge(&points, &normals, 0.0);
            let (joints, weights) = jaw.held(&held);
            let at = model.meshes[0].prims.len();
            model.meshes[0].prims.push(Prim { positions, normals: Some(normals), uv0: None, uv1: None, colors: Some(Line::before(BEFORE[1] / BEFORE[0])), joints: Some(joints), weights: Some(weights), indices: Line::triangles(), material: Some(model.materials.len()), shapes: vec![], told: vec![] });
            model.materials.push(Material { name: "jaw_line".into(), lit: Lit::Shell, metallic: -BEFORE[0], double_sided: true, ..ink });
            (at, jaw)
        });

        // What the face takes along.
        let mut moving = vec![false; gnm.skin];
        for m in moves::every() {
            gnm.expression(m).into_iter().flatten().filter(|r| (r.0 as usize) < gnm.skin).for_each(|r| moving[r.0 as usize] = true);
        }
        let moving: Vec<usize> = (0..gnm.skin).filter(|i| moving[*i]).collect();
        let lashes = parts.iter().enumerate().filter(|p| *p.1 == "lashes").map(|(i, _)| {
            let p = &model.meshes[0].prims[i];
            Lashes::grown(i, &p.positions, &p.indices, &points)
        }).collect();
        let goes = parts.iter().enumerate().filter(|p| *p.1 == "brows").map(|(prim, _)| {
            let p = &mut model.meshes[0].prims[prim];
            let on = Ground::round(&p.positions, &points);
            let out = away(&p.positions, p.normals.as_deref().unwrap_or_default());
            on.lay_on(&mut p.positions, &out, &p.indices, &points, BROWS);
            let at = &model.meshes[0].prims[prim].positions;
            let with = at.iter().enumerate().map(|(i, p)| {
                let mut near = [(f32::MAX, 0usize); 3];
                for v in &moving {
                    let d = points[*v].distance_squared(*p);
                    if d < near[2].0 {
                        near[2] = (d, *v);
                        near.sort_by(|a, b| a.0.total_cmp(&b.0));
                    }
                }
                let k = near.map(|n| 1.0 / (n.0 + 1e-8));
                let sum = k.iter().sum::<f32>();
                (i, std::array::from_fn(|c| (near[c].1, k[c] / sum)))
            }).collect();
            Goes { prim, on, out, with }
        }).collect();
        let rest = model.meshes[0].prims.iter().enumerate().filter(|(i, _)| *i == 0 || *i >= from || Some(*i) == line || parts.get(*i).is_some_and(|s| matches!(*s, "brows" | "lashes" | "eyes" | "eye_water"))).map(|(i, p)| (i, p.positions.clone(), p.normals.clone())).collect();
        let bone = Ground::round(&Slides::get().on_bone.iter().map(|(i, _)| points[*i]).collect::<Vec<_>>(), &points);
        self.googles = Some(Googles { shape, own, handles, scalp, shut: lashes::shut(&points), bone, points, rest, goes, lashes, mouth: from, drafted: None, over, lips, shine, soft: look.of("soft_face"), line, lining, jaw });
        self.paint_over(true);
        self.make_face();
    }

    /// Put on the face they have.
    fn make_face(&mut self) {
        let Some(g) = &self.googles else {
            self.human.shut_eyes(self.does.shut);
            self.human.say(&self.does.says);
            self.human.express(&self.does.looks);
            return;
        };
        let now = g.drafted.as_ref().map_or(self.settings, |d| d.now);
        let does = Does { smile: now.of("gnm_smile"), ..self.does.clone() };
        self.express(&does.muscles(), does.gaze);
    }

    /// Put these of GNM's expressions on, so much of each, and look there.
    fn express(&mut self, does: &[(&str, f32)], gaze: [f32; 2]) {
        let Some(g) = &self.googles else { return };
        let gnm = Gnm::get();
        let mut by = vec![Vec3::ZERO; g.points.len()];
        // What is kept of their own face has its lids.
        let kept = self.settings.of("gnm_face");
        let awake = AWAKE * (1.0 - kept);
        let lids = [("eyes_closed_l", "upper_lid_raiser_l"), ("eyes_closed_r", "upper_lid_raiser_r")].map(|(shut, up)| (up, awake * (1.0 - does.iter().filter(|d| d.0 == shut).map(|d| d.1).sum::<f32>()).clamp(0.0, 1.0)));
        for (name, k) in does.iter().chain(&lids) {
            match lashes::SHUT.iter().position(|s| s == name) {
                Some(eye) => g.shut[eye].iter().for_each(|(i, d)| by[*i] += *d * *k),
                None => gnm.expression(name).into_iter().flatten().for_each(|(i, d)| by[*i as usize] += *d * *k),
            }
        }
        slide(&g.bone, &g.points, &mut by);
        let mut now: Vec<Vec3> = g.points.iter().zip(&by).map(|(p, d)| *p + *d).collect();
        let out = normals(&now);
        // In the jaw of one of our builder's people, which GNM never had teeth for, the back teeth and
        // the gums would come through the skin, most of all in a wide smile: they are kept under it.
        // GNM's own people have teeth that fit them.
        for o in &g.over {
            let p = now[o.at];
            let Some(near) = o.near.iter().map(|i| *i as usize).min_by(|a, b| now[*a].distance_squared(p).total_cmp(&now[*b].distance_squared(p))) else { continue };
            let through = (p - now[near]).dot(out[near]) + 0.004;
            if through > 0.0 {
                now[o.at] -= out[near] * (through * o.much);
            }
        }
        behind_lips(&g.lips, &mut now);
        let lit = light::soft(&out, g.soft);
        let (parts, wide) = (self.human.parts(), self.human.settings().of("outline") * BORDER);
        let along = self.settings.of(LINE);
        let prims = &mut self.human.model.meshes[0].prims;
        for (i, pos, nrm) in &g.rest {
            let p = &mut prims[*i];
            p.positions.clone_from(pos);
            p.normals.clone_from(nrm);
            match parts.get(*i).copied() {
                Some("") => {
                    for (c, v) in gnm.corners.iter().enumerate() {
                        p.positions[c] = now[*v as usize];
                    }
                    p.normals = Some(gnm.corners.iter().map(|v| lit[*v as usize]).collect());
                }
                Some("eyes" | "eye_water") => {
                    let [side, up] = gaze.map(|g| g.clamp(-1.0, 1.0));
                    if side != 0.0 || up != 0.0 {
                        let turn = Quat::from_rotation_y((side * TURN[0]).to_radians()) * Quat::from_rotation_x((-up * TURN[1]).to_radians());
                        let middles = [g.points[g.points.len() - 2], g.points[g.points.len() - 1]];
                        let nrm = p.normals.as_mut().unwrap();
                        for (p, n) in p.positions.iter_mut().zip(nrm) {
                            let m = middles[usize::from(p.x < 0.0)];
                            *p = m + turn * (*p - m);
                            *n = turn * *n;
                        }
                    }
                }
                None if let (true, Some((_, jaw))) = (Some(*i) == g.line, &g.jaw) => {
                    let normals = p.normals.as_mut().unwrap();
                    for (c, v) in gnm.corners.iter().enumerate() {
                        // It thins out to nothing at the lips and the lids: they have their own.
                        let k = (gnm.from_inside[*v as usize] as f32 / 5.0 - 0.6).clamp(0.0, 1.0);
                        let thick = wide * (1.0 - along * jaw.joins(*v as usize)[1]);
                        p.positions[c] = now[*v as usize] + out[*v as usize] * (thick * k - 0.0004 * (1.0 - k));
                        normals[c] = -out[*v as usize];
                    }
                }
                None if let Some((_, jaw)) = g.jaw.as_ref().filter(|j| j.0 == *i) => {
                    let (at, faces) = jaw.edge(&now, &out, wide * along);
                    (p.positions, p.normals) = (at, Some(faces));
                }
                None if *i == g.lining.0 => {
                    let nrm = p.normals.as_mut().unwrap();
                    for ((at, n), c) in p.positions.iter_mut().zip(nrm).zip(&g.lining.1) {
                        let v = gnm.corners[*c as usize] as usize;
                        (*at, *n) = (now[v], out[v]);
                    }
                }
                None if *i >= g.mouth => {
                    p.positions.copy_from_slice(&now[gnm.skin..gnm.skin + gnm.parts.len()]);
                    p.normals = Some(out[gnm.skin..gnm.skin + gnm.parts.len()].to_vec());
                }
                _ => {}
            }
        }
        for l in &g.lashes {
            let p = &mut prims[l.prim];
            l.go(&g.points, &now, &mut p.positions);
        }
        for goes in &g.goes {
            let p = &mut prims[goes.prim];
            for (i, with) in &goes.with {
                p.positions[*i] += with.iter().map(|(v, k)| by[*v] * *k).sum::<Vec3>();
            }
            // Where the skin folds or bulges they are still on it.
            goes.on.lay_on(&mut p.positions, &goes.out, &p.indices, &now, BROWS);
        }
    }

    /// Ask something of our body with its own skin on, which is what places on a body are told by
    /// ([`wundur_human::tattoo`]).
    pub fn with_own_skin<T>(&mut self, ask: impl FnOnce(&Human) -> T) -> T {
        let Some(mut g) = self.googles.take() else { return ask(&self.human) };
        g.own = self.human.swap_skin(g.own.0, g.own.1);
        let answer = ask(&self.human);
        g.own = self.human.swap_skin(g.own.0, g.own.1);
        self.googles = Some(g);
        answer
    }

    /// The same, with their head turned (radians): to their left, up, and leaning to their left.
    pub fn pose_looking(&self, clip: (&Clips, usize, f32), [side, up, lean]: [f32; 3]) -> Scene {
        // The neck takes some of it.
        let by: Vec<_> = [("mixamorig:Neck", 0.4), ("mixamorig:Head", 0.6)].into_iter().filter_map(|(n, k)| Some((self.human.joint(n)?, Quat::from_euler(EulerRot::YXZ, side * k, -up * k, -lean * k)))).collect();
        self.human.pose_turned(clip, &by)
    }

    /// The middle of their face.
    pub fn face_at(&self) -> Vec3 {
        let [left, right] = self.human.pupils();
        (left + right) * 0.5 - Vec3::Y * 0.025
    }

    /// Where GNM's points are while the face does nothing: none while our body is drawn.
    pub fn at_rest(&self) -> &[Vec3] {
        self.googles.as_ref().map_or(&[], |g| &g.points)
    }

    /// [`Human::handles`], which are found on our own skin.
    pub fn handles(&self) -> Vec<[(Vec3, Vec3); 2]> {
        self.googles.as_ref().map_or_else(|| self.human.handles(), |g| g.handles.clone())
    }

    /// [`Human::scalp`], likewise.
    pub fn scalp(&self) -> Scalp {
        self.googles.as_ref().map_or_else(|| self.human.scalp(), |g| g.scalp.clone())
    }

    /// How many triangles they have, without those of any line round or on them.
    pub fn triangles(&self) -> usize {
        let Some(g) = &self.googles else { return self.human.triangles() };
        let is_line = |i: usize| (self.human.parts().len()..g.mouth).contains(&i) || g.jaw.as_ref().is_some_and(|j| j.0 == i);
        self.human.model.meshes[0].prims.iter().enumerate().filter(|(i, _)| !is_line(*i)).map(|(_, p)| p.indices.len() / 3).sum()
    }
}

/// Teeth and gums that would come out through a lip are put just behind it. It is about what is
/// seen from the front, where faces look.
fn behind_lips(lips: &[([usize; 3], bool)], now: &mut [Vec3]) {
    const CELL: f32 = 0.0005;
    const UNDER: f32 = 0.0006;
    let gnm = Gnm::get();
    let (skin, mouth) = now.split_at_mut(gnm.skin);
    let mouth = &mut mouth[..gnm.parts.len()];
    let (low, high) = mouth.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let cell = |x: f32, low: f32| (x - low) / CELL;
    let (wide, tall) = (cell(high.x, low.x) as usize + 1, cell(high.y, low.y) as usize + 1);
    // What of the skin is in front in each place: how far, and whether that is outside the mouth.
    let mut front = vec![(f32::MIN, false); wide * tall];
    for (t, outside) in lips {
        let [a, b, c] = t.map(|v| Vec3::new(cell(skin[v].x, low.x), cell(skin[v].y, low.y), skin[v].z));
        let (from, to) = (a.min(b).min(c), a.max(b).max(c));
        let all = (b - a).truncate().perp_dot((c - a).truncate());
        if all.abs() < 1e-6 || to.x < 0.0 || to.y < 0.0 {
            continue;
        }
        for y in from.y.max(0.0) as usize..(to.y.ceil() as usize).min(tall) {
            for x in from.x.max(0.0) as usize..(to.x.ceil() as usize).min(wide) {
                let p = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                let (u, v) = ((c - b).truncate().perp_dot((p - b).truncate()) / all, (a - c).truncate().perp_dot((p - c).truncate()) / all);
                let w = 1.0 - u - v;
                if u < 0.0 || v < 0.0 || w < 0.0 {
                    continue;
                }
                let (z, at) = (a.z * u + b.z * v + c.z * w, y * wide + x);
                if z > front[at].0 {
                    front[at] = (z, *outside);
                }
            }
        }
    }
    for (p, _) in mouth.iter_mut().zip(&gnm.parts).filter(|p| *p.1 != Part::Tongue) {
        // Right beside a lip counts too: its edge is round.
        let (x, y) = (cell(p.x, low.x) as usize, cell(p.y, low.y) as usize);
        let beside = (y.saturating_sub(1)..(y + 2).min(tall)).flat_map(|y| (x.saturating_sub(1)..(x + 2).min(wide)).map(move |x| y * wide + x));
        let z = beside.map(|at| front[at]).filter(|f| f.1 && p.z < f.0 + 0.012).map(|f| f.0).fold(f32::MAX, f32::min);
        p.z = p.z.min(z - UNDER);
    }
}

/// What of the mouth is to be held under the skin (not what is behind the lips, which lie on the teeth); and
/// the triangles round the mouth, each with whether it is outside of it.
#[allow(clippy::type_complexity)]
fn find_over(points: &[Vec3]) -> (Vec<Over>, Vec<([usize; 3], bool)>) {
    let gnm = Gnm::get();
    let mouth = &points[gnm.skin..points.len() - 2];
    let teeth = mouth.iter().sum::<Vec3>() / mouth.len() as f32;
    let round: Vec<u16> = (0..gnm.skin as u16).filter(|i| gnm.from_inside[*i as usize] > 5 && points[*i as usize].distance(teeth) < 0.08).collect();
    // Only what is some way back: the front is what shows, and it stays as regular as it is.
    let front = mouth.iter().map(|p| p.z).fold(f32::MIN, f32::max);
    let lining = (0..gnm.skin).filter(|i| gnm.is_inside(*i) && points[*i].distance(teeth) < 0.07);
    let over = lining.chain(gnm.skin..points.len() - 2).filter_map(|at| {
        let p = points[at];
        let from = if at < gnm.skin || gnm.parts[at - gnm.skin] != Part::Tooth { 0.016 } else { 0.034 };
        let much = ((front - p.z - from) / 0.006).clamp(0.0, 1.0);
        if much == 0.0 { return None }
        let mut near: Vec<(f32, u16)> = round.iter().map(|i| (points[*i as usize].distance_squared(p), *i)).collect();
        let many = near.len().min(48);
        if many == 0 { return None }
        near.select_nth_unstable_by(many - 1, |a, b| a.0.total_cmp(&b.0));
        Some(Over { at, near: near[..many].iter().map(|n| n.1).collect(), much })
    }).collect();
    let near: Vec<bool> = points[..gnm.skin].iter().map(|p| p.distance(Vec3::new(teeth.x, teeth.y, front)) < 0.06).collect();
    let lips = gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)).filter(|t| t.iter().any(|v| near[*v])).map(|t| (t, !t.iter().all(|v| gnm.is_inside(*v)))).collect();
    (over, lips)
}

/// How much of the way back to the face at rest the skin that slides between the eyes stays: with all of it a frown would
/// have no bulge, and with none a fold across the nose.
const ON_BONE: f32 = 0.35;

/// A point that goes along with those beside it: how much, and how much of that is as each of them goes, the more the
/// nearer that is.
type Along = (usize, f32, Vec<(usize, f32)>);

/// The skin between the eyes that goes along with the brows, and that round there which stays on the bone as it goes.
struct Slides {
    along: Vec<Along>,
    on_bone: Vec<(usize, f32)>,
}

impl Slides {
    fn get() -> &'static Slides {
        static ALL: std::sync::OnceLock<Slides> = std::sync::OnceLock::new();
        ALL.get_or_init(|| {
            let gnm = Gnm::get();
            let eyes = gnm.points[gnm.points.len() - 1];
            // From and to where it is less and less: out to the sides, down from the eyes, and up.
            let round = |out: [f32; 2], down: [f32; 2], up: [f32; 2]| (0..gnm.skin).filter_map(move |i| {
                let p = gnm.points[i];
                let k = ease(p.x.abs(), out[0], out[1]) * ease(p.y - eyes.y, down[0], down[1]) * ease(p.y - eyes.y, up[0], up[1]);
                (k > 0.0 && p.z > eyes.z && gnm.from_inside[i] > 2).then_some((i, k))
            });
            let along = round([0.018, 0.01], [-0.026, -0.014], [0.024, 0.012]).map(|(i, k)| {
                let mut beside: Vec<(usize, f32)> = gnm.beside[i].iter().map(|b| (*b as usize, 1.0 / gnm.points[i].distance(gnm.points[*b as usize]).max(1e-4))).collect();
                let all = beside.iter().map(|b| b.1).sum::<f32>();
                beside.iter_mut().for_each(|b| b.1 /= all);
                (i, k, beside)
            }).collect();
            Slides { along, on_bone: round([0.026, 0.016], [-0.032, -0.022], [0.04, 0.026]).collect() }
        })
    }
}

/// Between the eyes the skin slides over the bone with the brows. In GNM's moves it stands still there, and brows drawn
/// far down would lay it in a fold across the nose: how it moves is spread from the brows down the bridge, and it stays
/// nearer to the face at rest (`points`, of which `bone` is what is round there).
fn slide(bone: &Ground, points: &[Vec3], by: &mut [Vec3]) {
    let Slides { along, on_bone } = Slides::get();
    let mut to = vec![Vec3::ZERO; along.len()];
    for _ in 0..200 {
        for (to, (i, k, beside)) in to.iter_mut().zip(along) {
            *to = by[*i].lerp(beside.iter().map(|(b, much)| by[*b] * *much).sum::<Vec3>(), *k);
        }
        along.iter().zip(&to).for_each(|(a, d)| by[a.0] = *d);
    }
    let at: Vec<Vec3> = on_bone.iter().map(|(i, _)| points[*i] + by[*i]).collect();
    on_bone.iter().zip(bone.before(&at, points)).for_each(|((i, k), d)| by[*i].z += d * k * ON_BONE);
}

/// Let the skin run straight from the lower lids down to the cheeks, so much of it, without the roll and the hollow
/// that are there.
fn flat(points: &mut [Vec3], how: f32) {
    if how <= 0.0 {
        return;
    }
    let gnm = Gnm::get();
    let eyes = [gnm.points[gnm.points.len() - 2], gnm.points[gnm.points.len() - 1]];
    // How much of it is at a place: none at the lid's edge, at the corners and on the cheek.
    let much: Vec<(usize, f32)> = (0..gnm.skin).filter_map(|i| {
        let p = gnm.points[i];
        let d = p - eyes[usize::from(p.x < 0.0)];
        let out = d.x * p.x.signum();
        let k = ease(gnm.from_inside[i] as f32, 1.0, 4.0) * ease(d.y, -0.034, -0.024) * ease(d.y, 0.0, -0.008) * ease(out, -0.024, -0.012) * ease(out, 0.03, 0.018);
        (k > 0.0 && d.z > 0.0).then_some((i, k))
    }).collect();
    // (How far each is before that of GNM's usual person, who has neither: that goes evenly from one edge to the other.)
    let mut by: Vec<f32> = points[..gnm.skin].iter().zip(&gnm.points).map(|(p, g)| p.z - g.z).collect();
    let was = by.clone();
    for _ in 0..400 {
        let next: Vec<f32> = much.iter().map(|(i, _)| gnm.beside[*i].iter().map(|b| by[*b as usize]).sum::<f32>() / gnm.beside[*i].len().max(1) as f32).collect();
        much.iter().zip(next).for_each(|((i, _), n)| by[*i] = n);
    }
    much.iter().for_each(|(i, k)| points[*i].z += (by[*i] - was[*i]) * k * how);
}

/// Make each row of teeth larger or smaller about the edge of its two in the middle, with its gum, and have more or
/// less of it (the lower row, the upper) show: GNM's are the same grown person's in every mouth.
fn teeth(points: &mut [Vec3], size: f32, shows: [f32; 2]) {
    let gnm = Gnm::get();
    for ((jaw, up), shows) in gnm.jaws().into_iter().zip([1.0, -1.0]).zip(shows) {
        let two = jaw.clone().filter(|i| gnm.parts[*i] == Part::Tooth && gnm.points[gnm.skin + i].x.abs() < 0.0085).map(|i| points[gnm.skin + i]);
        let (low, high) = two.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        let edge = Vec3::new((low.x + high.x) / 2.0, if up > 0.0 { high.y } else { low.y }, high.z);
        for p in &mut points[gnm.skin + jaw.start..gnm.skin + jaw.end] {
            *p = edge + (*p - edge) * (1.0 + LARGE * size) + Vec3::Y * (up * MORE * shows);
        }
    }
}

pub(crate) fn normals(at: &[Vec3]) -> Vec<Vec3> {
    let gnm = Gnm::get();
    let mut n = vec![Vec3::ZERO; at.len()];
    let skin = gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize));
    for t in skin.chain(gnm.mouth.iter().map(|t| t.map(|v| v as usize))) {
        let x = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]);
        t.iter().for_each(|v| n[*v] += x);
    }
    n.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
    n
}

/// What is kept of somebody at each of our positions: so much of their head, and so much of the rest. The
/// neck goes from one to the other, and the head goes on it, wherever that is.
fn shared_out(left: &[Vec3], [head, body]: [f32; 2]) -> Vec<Vec3> {
    if body == head {
        return left.iter().map(|d| *d * head).collect();
    }
    let gnm = Gnm::get();
    let n = gnm.points.len();
    let chin = (gnm.points[gnm.skin..n - 2].iter().sum::<Vec3>() / (n - 2 - gnm.skin) as f32).y - 0.045;
    // Told by where it is on the average body, which stands with its arms out: nothing else is that high.
    let base = gnm.ours(&gnm.points);
    let k = |p: Vec3| { let k = ((p.y - (chin - 0.085)) / 0.075).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
    let at_neck: Vec<usize> = (0..left.len()).filter(|i| gnm.lies_on_it(*i) && (0.2..0.8).contains(&k(base[*i])) && base[*i].x.abs() < 0.08).collect();
    let whole = at_neck.iter().map(|i| left[*i]).sum::<Vec3>() / at_neck.len().max(1) as f32;
    // The body as it is kept there, and the head as it stands on that.
    left.iter().zip(&base).map(|(d, p)| (*d * body).lerp(whole * body + (*d - whole) * head, k(*p))).collect()
}

/// Move GNM's points by so much at our positions: the skin by where it lies on ours, and the mouth
/// and the eyes with the skin and the eyes there.
fn keep(points: &mut [Vec3], left: &[Vec3]) {
    let (gnm, body) = (Gnm::get(), Body::get());
    let mut by: Vec<Vec3> = gnm.on.iter().map(|(v, k)| (0..3).map(|c| left[v[c] as usize] * k[c]).sum::<Vec3>()).collect();
    // Where neighbours lie on places of ours far from each other, as in the folds of a neck, the
    // skin would be torn: it is evened out there, and a little way round it.
    let n = points.len();
    let teeth = gnm.points[gnm.skin..n - 2].iter().sum::<Vec3>() / (n - 2 - gnm.skin) as f32;
    // Below the jaw, and behind it up to the ears.
    let low = |p: Vec3| p.y < teeth.y - 0.045 + ((teeth.z - 0.03 - p.z) / 0.03).clamp(0.0, 1.0) * 0.05;
    // So it is at the corners of a mouth, where what lies on one lip may be nearest to the other. Between them
    // lips are as full as they are asked to be.
    let front = gnm.points[gnm.skin..n - 2].iter().map(|p| p.z).fold(f32::MIN, f32::max);
    let lips = |i: usize| gnm.from_inside[i] <= 4 && gnm.points[i].distance(Vec3::new(0.0, teeth.y, front)) < 0.06;
    // What is inside of them lies on nothing of ours, and says nothing about them: all that is reached from there.
    let mut inner: Vec<bool> = (0..gnm.skin).map(|i| lips(i) && gnm.is_inside(i)).collect();
    let mut reached: Vec<usize> = (0..gnm.skin).filter(|i| inner[*i]).collect();
    while let Some(i) = reached.pop() {
        for b in gnm.beside[i].iter().map(|b| *b as usize) {
            if gnm.is_inside(b) && !inner[b] { inner[b] = true; reached.push(b) }
        }
    }
    let round = |i: usize| gnm.beside[i].iter().map(|b| *b as usize).filter(|b| !inner[*b]);
    let head = |i: usize| {
        let (p, eyes) = (gnm.points[i], gnm.points[n - 1].y);
        // But for the lids, which have to close: what is right below the lower ones would be bags.
        let lids = p.x.abs() > 0.01 && p.x.abs() < 0.055 && (p.y - eyes).abs() < 0.02 && p.z > teeth.z - 0.02 && (p.y > eyes || gnm.from_inside[i] < 5);
        !lids && p.y > teeth.y - 0.1 && p.x.abs() < 0.12
    };
    let nose = |i: usize| { let p = gnm.points[i] - Vec3::new(0.0, teeth.y, front); p.x.abs() < 0.022 && p.y > 0.008 && p.y < 0.05 };
    let may: Vec<bool> = (0..gnm.skin).map(|i| !inner[i] && (low(gnm.points[i]) || lips(i) || head(i))).collect();
    let apart = |i: usize, b: usize| by[b].distance(by[i]) / gnm.points[b].distance(gnm.points[i]).max(0.0005);
    let most = |i: usize| if lips(i) { 1.5 } else if low(gnm.points[i]) { 0.6 } else { 0.9 };
    let mut torn: Vec<bool> = (0..gnm.skin).map(|i| may[i] && round(i).any(|b| apart(i, b) > most(i))).collect();
    for step in 0..3 {
        torn = (0..gnm.skin).map(|i| torn[i] || may[i] && (step == 0 || low(gnm.points[i])) && round(i).any(|b| torn[b])).collect();
    }
    let sum = |by: &[Vec3], i: usize| round(i).fold((Vec3::ZERO, 0.0), |(s, n), b| (s + by[b], n + 1.0));
    for _ in 0..40 {
        by = (0..gnm.skin).map(|i| if torn[i] { let (s, n) = sum(&by, i); (by[i] + s) / (1.0 + n) } else { by[i] }).collect();
    }
    // The rest of a head a little, as no place of ours is quite where GNM's is; more round the nostrils, and most
    // where the lips meet: one that stood out from the other there would leave a dark hole at each end of a mouth.
    let much = |i: usize| match i {
        _ if nose(i) => 0.45,
        _ if lips(i) => 0.1 + 1.5 * ease(gnm.points[i].x.abs(), 0.010, 0.018),
        _ => 0.2,
    };
    let own = by.clone();
    for _ in 0..30 {
        by = (0..gnm.skin).map(|i| if may[i] { let (k, (s, n)) = (much(i), sum(&by, i)); (own[i] + s * k) / (1.0 + n * k) } else { by[i] }).collect();
    }
    // It goes along with them: from their edge inwards, and evenly.
    let mut known: Vec<bool> = inner.iter().map(|x| !x).collect();
    loop {
        let next: Vec<(usize, Vec3)> = (0..gnm.skin).filter(|i| !known[*i]).filter_map(|i| {
            let (s, n) = gnm.beside[i].iter().filter(|b| known[**b as usize]).fold((Vec3::ZERO, 0.0), |(s, n), b| (s + by[*b as usize], n + 1.0));
            (n > 0.0).then(|| (i, s / n))
        }).collect();
        if next.is_empty() { break }
        next.into_iter().for_each(|(i, d)| (known[i], by[i]) = (true, d));
    }
    for _ in 0..40 {
        by = (0..gnm.skin).map(|i| if inner[i] { gnm.beside[i].iter().map(|b| by[*b as usize]).sum::<Vec3>() / gnm.beside[i].len().max(1) as f32 } else { by[i] }).collect();
    }
    // The teeth go with the jaws round them, a jaw's all as one, or they would stand crooked. The front ones
    // stay as far behind the lips as they were, wherever the cheeks go, and from there back a jaw gets as much
    // wider and deeper as the skin round it.
    let edge: Vec<Vec3> = (0..gnm.skin).filter(|i| gnm.from_inside[*i] == 1 && gnm.points[*i].x.abs() < 0.012 && gnm.points[*i].distance(Vec3::new(0.0, teeth.y, front)) < 0.03).map(|i| by[i]).collect();
    let lips = edge.iter().sum::<Vec3>() / edge.len().max(1) as f32;
    let round: Vec<usize> = (0..gnm.skin).filter(|i| !gnm.is_inside(*i) && gnm.points[*i].distance(teeth) < 0.075).collect();
    let skin = points[..gnm.skin].to_vec();
    for jaw in gnm.jaws() {
        let (at, goes): (Vec<Vec3>, Vec<Vec3>) = jaw.clone().filter(|i| gnm.parts[*i] == Part::Tooth).step_by(3).map(|i| {
            let p = points[gnm.skin + i];
            let near = round.iter().map(|i| (skin[*i].distance_squared(p), by[*i]));
            let least = near.clone().map(|x| x.0).fold(f32::MAX, f32::min);
            let (all, sum) = near.map(|(d, by)| ((least - d) / (2.0 * 0.012 * 0.012), by)).fold((0.0, Vec3::ZERO), |(k, s), (d, by)| (k + d.exp(), s + by * d.exp()));
            (p, sum / all)
        }).unzip();
        let mean = |v: &[Vec3]| v.iter().sum::<Vec3>() / v.len().max(1) as f32;
        let (m, by) = (mean(&at), mean(&goes));
        let (up, down) = at.iter().zip(&goes).fold((Vec3::ZERO, Vec3::splat(1e-9)), |(u, d), (p, g)| (u + (*p - m) * (*g - by), d + (*p - m) * (*p - m)));
        let mut wide = (up / down).clamp(Vec3::splat(-0.12), Vec3::splat(0.12));
        // Teeth are as tall as they are.
        wide.y = 0.0;
        let by = Vec3::new(by.x, lips.y, lips.z);
        let m = m.with_z(at.iter().map(|p| p.z).fold(f32::MIN, f32::max));
        points[gnm.skin + jaw.start..gnm.skin + jaw.end].iter_mut().for_each(|p| *p += by + (*p - m) * wide);
    }
    points.iter_mut().zip(&by).for_each(|(p, d)| *p += *d);
    let eyes = &body.parts[1];
    for (k, side) in [1.0, -1.0].into_iter().enumerate() {
        let at: BTreeSet<usize> = body.indices[eyes.start..eyes.start + eyes.len].iter().map(|i| body.verts[*i as usize] as usize).filter(|v| body.base[*v].x * side > 0.0).collect();
        points[n - 2 + k] += at.iter().map(|v| left[*v]).sum::<Vec3>() / at.len().max(1) as f32;
    }
}

/// Make the teeth's arches so much narrower, more the further back, that they stay under the skin of a
/// jaw GNM never had teeth for. All of an arch goes smoothly together, so no tooth stands crooked.
fn narrow(points: &mut [Vec3]) {
    let gnm = Gnm::get();
    const BINS: usize = 16;
    const DEEP: f32 = 0.004;
    let n = points.len();
    let out = normals(points);
    let teeth = points[gnm.skin..n - 2].iter().sum::<Vec3>() / (n - 2 - gnm.skin) as f32;
    let round: Vec<usize> = (0..gnm.skin).filter(|i| !gnm.is_inside(*i) && gnm.from_inside[*i] > 5 && points[*i].distance(teeth) < 0.075).collect();
    for jaw in gnm.jaws() {
        let of = gnm.skin + jaw.start..gnm.skin + jaw.end;
        let front = points[of.clone()].iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let bin = |p: Vec3| ((front - p.z) / DEEP).clamp(0.0, BINS as f32 - 1.001);
        let mut much = [0.0f32; BINS + 1];
        for p in &points[of.clone()] {
            // What is in the middle is under the chin or the nose, not beside a cheek.
            if p.x.abs() < 0.012 { continue }
            let near = round.iter().copied().min_by(|a, b| points[*a].distance_squared(*p).total_cmp(&points[*b].distance_squared(*p)));
            let Some(near) = near else { continue };
            let (d, side) = ((*p - points[near]).dot(out[near]) + 0.003, out[near].x * p.x.signum());
            if d > 0.0 && side > 0.3 {
                let b = bin(*p) as usize;
                much[b] = much[b].max((d / side / p.x.abs()).min(0.35));
            }
        }
        // Set in from the corners of the mouth, where little light gets to.
        for (i, m) in much.iter_mut().enumerate() { *m = m.max(0.1 * ((i as f32 * DEEP - 0.006) / 0.016).clamp(0.0, 1.0)) }
        // Never less further back than before, and no steps in it.
        for i in 1..=BINS { much[i] = much[i].max(much[i - 1] * 0.98) }
        for _ in 0..6 { much = std::array::from_fn(|i| (much[i.saturating_sub(1)] + much[i] * 2.0 + much[(i + 1).min(BINS)]) / 4.0) }
        much[0] = much[0].min(0.02);
        for p in &mut points[of] {
            let b = bin(*p);
            let k = much[b as usize] + (much[b as usize + 1] - much[b as usize]) * b.fract();
            p.x *= 1.0 - k;
        }
    }
}

/// Which way out of the face each place of a brow is: as those round it face on the whole. One by itself may lie on
/// the side of a thick one, and face an eye.
fn away(at: &[Vec3], faces: &[Vec3]) -> Vec<Vec3> {
    const WIDE: f32 = 0.006;
    at.iter().map(|p| at.iter().zip(faces).map(|(q, n)| *n * (-p.distance_squared(*q) / (WIDE * WIDE)).exp()).sum::<Vec3>().normalize_or(Vec3::Z)).collect()
}

/// The point nearest to each of `at`, of `of`, found by the cube of space they are in.
fn nearest(at: &[Vec3], of: &[Vec3]) -> Vec<u32> {
    const WIDE: f32 = 0.03;
    let cell = |p: Vec3| (p / WIDE).floor().as_ivec3();
    let mut cubes: HashMap<IVec3, Vec<u32>> = HashMap::new();
    of.iter().enumerate().for_each(|(i, p)| cubes.entry(cell(*p)).or_default().push(i as u32));
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let find = |p: &Vec3| -> u32 {
        let c = cell(*p);
        for r in 1..8 {
            let mut best = (f32::MAX, 0);
            for (x, y, z) in (-r..=r).flat_map(|x| (-r..=r).flat_map(move |y| (-r..=r).map(move |z| (x, y, z)))) {
                for i in cubes.get(&(c + IVec3::new(x, y, z))).into_iter().flatten() {
                    let d = of[*i as usize].distance_squared(*p);
                    if d < best.0 {
                        best = (d, *i);
                    }
                }
            }
            if best.0 < f32::MAX {
                return best.1;
            }
        }
        0
    };
    let find = &find;
    std::thread::scope(|s| {
        let runs: Vec<_> = at.chunks(at.len().div_ceil(cores).max(1)).map(|run| s.spawn(move || run.iter().map(find).collect::<Vec<u32>>())).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    })
}
