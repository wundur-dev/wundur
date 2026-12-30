//! What no person grows: horns, tusks, fangs and a tail. Each is a tube along a line that is
//! worked out on the body as it is, with a picture and a relief drawn for it. Horns and teeth go
//! with the head; a tail has bones of its own (`Tail_1` and on, see `swing`).

use std::f32::consts::{PI, TAU};

use wundur_render::glam::{Mat3, Quat, Vec2, Vec3, Vec4};
use wundur_render::gltf::{Prim, Texture};

use crate::doc::Settings;
use crate::data::Body;
use crate::hairdo::smooth;
use crate::swing::Bone;

/// The slots they are in: not ones a file or a person can change.
pub(crate) const HORNS: &str = "horns";
pub(crate) const TAIL: &str = "tail";

pub(crate) fn is(slot: &str) -> bool {
    matches!(slot, HORNS | TAIL)
}

/// What a mesh of them is called in a file.
pub(crate) fn label(slot: &str) -> Option<&'static str> {
    match slot { HORNS => Some("Horns"), TAIL => Some("Tail"), _ => None }
}

/// How many bones a tail has.
pub(crate) const LINKS: usize = 8;
const SIDES: usize = 16;
/// Rings along a horn, a tooth and a tail.
const HORN: usize = 56;
const TOOTH: usize = 28;
/// How much of a tooth's rings, and of its picture, is its root in the gum.
const ROOT: f32 = 0.2;
const LONG: usize = 88;

/// The "Horns", "Tusks and fangs" and "Tail" sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Growths {
    horn: Horn,
    teeth: Teeth,
    tail: Tail,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Horn { long: f32, middle: f32, thick: f32, curl: f32, side: f32, rise: f32, place: f32, apart: f32, ridges: f32, blunt: f32, light: f32, hue: f32, vivid: f32, tip: f32 }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Teeth { tusk: f32, fang: f32, thick: f32, curve: f32, side: f32, apart: f32, stain: f32, lip: f32, worn: f32, uneven: f32, over: bool }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tail { long: f32, thick: f32, taper: f32, lift: f32, curl: f32, side: f32, fur: f32, tuft: f32, spade: f32, spikes: f32, stripes: f32, color: f32, hue: f32, vivid: f32, light: f32 }

impl Growths {
    pub fn of(s: &Settings) -> Growths {
        let v = |id: &str| s.of(id);
        // How one is matters once there is one.
        let horn = if v("horn_long") > 0.0 || v("horn_middle") > 0.0 {
            Horn { long: v("horn_long"), middle: v("horn_middle"), thick: v("horn_thick"), curl: v("horn_curl"), side: v("horn_side"), rise: v("horn_rise"), place: v("horn_place"), apart: v("horn_apart"), ridges: v("horn_ridges"), blunt: v("horn_blunt"), light: v("horn_light"), hue: v("horn_hue"), vivid: v("horn_vivid"), tip: v("horn_tip") }
        } else {
            Horn::default()
        };
        let teeth = if v("tusk_long") > 0.0 || v("fang_long") > 0.0 {
            Teeth { tusk: v("tusk_long"), fang: v("fang_long"), thick: v("tusk_thick"), curve: v("tusk_curve"), side: v("tusk_side"), apart: v("tusk_apart"), stain: v("tusk_stain"), lip: v("tusk_lip"), worn: v("tusk_worn"), uneven: v("tusk_uneven"), over: crate::toon::reshaped(s) }
        } else {
            Teeth::default()
        };
        let tail = if v("tail_long") > 0.0 {
            Tail { long: v("tail_long"), thick: v("tail_thick"), taper: v("tail_taper"), lift: v("tail_lift"), curl: v("tail_curl"), side: v("tail_side"), fur: v("tail_fur"), tuft: v("tail_tuft"), spade: v("tail_spade"), spikes: v("tail_spikes"), stripes: v("tail_stripes"), color: v("tail_color"), hue: v("tail_hue"), vivid: v("tail_vivid"), light: v("tail_light") }
        } else {
            Tail::default()
        };
        Growths { horn, teeth, tail }
    }

    /// Which there are: another mesh for each lot.
    pub fn there(&self) -> [bool; 5] {
        [self.horn.long > 0.0, self.horn.middle > 0.0, self.teeth.tusk > 0.0, self.teeth.fang > 0.0, self.tail.long > 0.0]
    }

    pub fn slots(&self) -> impl Iterator<Item = &'static str> {
        let t = self.there();
        [(HORNS, t[..4].contains(&true)), (TAIL, t[4])].into_iter().filter(|s| s.1).map(|s| s.0)
    }

    /// The tubes of a slot: how many rings each has, and whether its picture is the teeth's half.
    fn tubes(&self, slot: &str) -> Vec<(usize, bool)> {
        if slot == TAIL {
            return vec![(LONG, false)];
        }
        let [pair, middle, tusk, fang, _] = self.there();
        let mut all = vec![];
        all.extend([(HORN, false); 2].into_iter().filter(|_| pair));
        all.extend([(HORN, false)].into_iter().filter(|_| middle));
        all.extend([(TOOTH, true); 2].into_iter().filter(|_| tusk));
        all.extend([(TOOTH, true); 2].into_iter().filter(|_| fang));
        all
    }

    /// Its corners on the picture, and its triangles: the same however it is shaped.
    pub fn mesh(&self, slot: &str) -> (Vec<Vec2>, Vec<u32>) {
        let (mut uv, mut tris) = (vec![], vec![]);
        for (rings, tooth) in self.tubes(slot) {
            let first = uv.len() as u32;
            // Horns have the left of their picture, teeth its right.
            let (from, wide) = if slot == TAIL { (0.0, 1.0) } else if tooth { (0.77, 0.21) } else { (0.01, 0.73) };
            for r in 0..rings {
                uv.extend((0..=SIDES).map(|s| Vec2::new(from + wide * s as f32 / SIDES as f32, 0.004 + 0.992 * r as f32 / (rings - 1) as f32)));
            }
            let row = SIDES as u32 + 1;
            for r in 0..rings as u32 - 1 {
                for s in 0..SIDES as u32 {
                    let a = first + r * row + s;
                    tris.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
                }
            }
        }
        (uv, tris)
    }
}

/// One ring of a tube: its middle, which way it goes, which way is its back, and how wide it is
/// across and from back to front.
#[derive(Clone, Copy)]
struct Ring {
    at: Vec3,
    way: Vec3,
    back: Vec3,
    wide: Vec2,
    /// How far its back stands up in a spike.
    spike: f32,
    /// How uneven it is, as fur is.
    shaggy: f32,
}

/// Its places and the ways out of them, in the order `Growths::mesh` has its corners.
fn tube(rings: &[Ring]) -> (Vec<Vec3>, Vec<Vec3>) {
    let n = rings.len();
    let at: Vec<Vec3> = rings.iter().enumerate().flat_map(|(i, r)| {
        let side = r.way.cross(r.back).normalize_or(Vec3::X);
        (0..=SIDES).map(move |s| {
            // Its seam is in front, where it is seen least.
            let a = (s % SIDES) as f32 / SIDES as f32 * TAU + PI;
            let up = (a.cos() - 0.86).max(0.0) / 0.14;
            // Locks of it lie over the next.
            let lock = if r.shaggy > 0.0 { let row = i as f32 / 7.0 + noise((s % SIDES) as f32 * 0.5, 0.0, 8) * 2.0; 1.0 + r.shaggy * (0.26 * row.fract() - 0.1 + 0.1 * (hash((s % SIDES) as i32, row as i32) - 0.5)) } else { 1.0 };
            r.at + side * a.sin() * r.wide.x * lock + r.back * (a.cos() * r.wide.y * lock + r.spike * up)
        })
    }).collect();
    let row = SIDES + 1;
    let out = (0..at.len()).map(|i| {
        let (r, s) = (i / row, i % row % SIDES);
        let p = |r: usize, s: usize| at[r * row + s % SIDES];
        let along = p((r + 1).min(n - 1), s) - p(r.saturating_sub(1), s);
        let round = p(r, s + 1) - p(r, s + SIDES - 1);
        // At its very end there is no way round it.
        let out = round.cross(along);
        if out.length() < 1e-9 || r + 1 == n { rings[r].way } else { out.normalize() }
    }).collect();
    (at, out)
}

/// Follow a line, `turn` saying how it bends at each share of it: each place and the way there.
fn line(from: Vec3, way: Vec3, long: f32, n: usize, turn: impl Fn(f32, Vec3) -> Quat) -> Vec<(Vec3, Vec3)> {
    let (mut p, mut d) = (from, way.normalize_or(Vec3::Y));
    (0..n).map(|i| {
        let here = (p, d);
        p += d * long / (n - 1) as f32;
        d = (turn(i as f32 / (n - 1) as f32, d) * d).normalize();
        here
    }).collect()
}

/// Which way is the back of each place of a line, turning as little as it can from the first.
fn backs(line: &[(Vec3, Vec3)], first: Vec3) -> Vec<Vec3> {
    let mut b = (first - line[0].1 * first.dot(line[0].1)).normalize_or(line[0].1.any_orthonormal_vector());
    line.iter().scan(line[0].1, |was, (_, d)| {
        b = Quat::from_rotation_arc(*was, *d) * b;
        b = (b - *d * b.dot(*d)).normalize_or(b);
        *was = *d;
        Some(b)
    }).collect()
}

/// Where a line from inside comes out of the skin at last, the way out there, and the body's
/// position next to it.
fn out_of(pos: &[Vec3], from: Vec3, way: Vec3) -> Option<(Vec3, Vec3, usize)> {
    let body = Body::get();
    let skin = &body.parts[0];
    let mut best: Option<(f32, Vec3, usize)> = None;
    for t in body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0 {
        let v = t.map(|i| body.verts[i as usize] as usize);
        let [a, b, c] = v.map(|v| pos[v]);
        let (e, f) = (b - a, c - a);
        let h = way.cross(f);
        let det = e.dot(h);
        if det.abs() < 1e-12 {
            continue;
        }
        let s = from - a;
        let u = s.dot(h) / det;
        let q = s.cross(e);
        let w = way.dot(q) / det;
        let far = f.dot(q) / det;
        if u < -1e-4 || w < -1e-4 || u + w > 1.0001 || far <= 0.0 || best.is_some_and(|b| b.0 >= far) {
            continue;
        }
        let near = if u > 0.5 { v[1] } else if w > 0.5 { v[2] } else { v[0] };
        best = Some((far, e.cross(f).normalize_or(way), near));
    }
    best.map(|(far, n, v)| (from + way * far, n, v))
}

/// The body's position nearest a place on the packed body.
pub(crate) fn nearest(p: Vec3) -> usize {
    let body = Body::get();
    let skin = &body.parts[0];
    body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).min_by(|a, b| body.base[*a].distance_squared(p).total_cmp(&body.base[*b].distance_squared(p))).expect("skin")
}

/// The middle of the skull between the ears, and how large the head is beside the packed one.
fn skull(pos: &[Vec3]) -> (Vec3, f32) {
    static AT: std::sync::OnceLock<[usize; 4]> = std::sync::OnceLock::new();
    let at = AT.get_or_init(|| [Vec3::new(0.68, 7.25, 0.42), Vec3::new(-0.68, 7.25, 0.42), Vec3::new(0.0, 6.2, 1.4), Vec3::new(0.0, 8.2, 0.5)].map(nearest));
    let base = &Body::get().base;
    ((pos[at[0]] + pos[at[1]]) * 0.5, pos[at[2]].distance(pos[at[3]]) / (base[at[2]].distance(base[at[3]]) * 0.1))
}

/// Where a tusk or a fang comes out: at which side (`x`), at what place on the lips' line and
/// which of the body's positions is next to it, how wide and long it is, and the line's middle.
struct Rooted {
    down: bool,
    x: f32,
    lip: Vec3,
    v: usize,
    wide: f32,
    long: f32,
    from: Vec3,
}

fn rooted(t: &Teeth, pos: &[Vec3], size: f32) -> Vec<Rooted> {
    static LIPS: std::sync::OnceLock<[usize; 2]> = std::sync::OnceLock::new();
    let ends = *LIPS.get_or_init(|| [Vec3::new(0.267, 6.609, 1.415), Vec3::new(-0.267, 6.609, 1.415)].map(nearest));
    let corners = ends.map(|v| pos[v]);
    let mouth = (corners[0] + corners[1]) * 0.5;
    let half = corners[0].distance(corners[1]) * 0.5;
    [(false, t.tusk), (true, t.fang)].into_iter().filter(|x| x.1 > 0.0).flat_map(|(down, much)| [1.0f32, -1.0].map(|x| {
        // Fangs are nearer the middle than tusks.
        let along = if down { 0.52 } else { 0.62 } + 0.24 * t.apart;
        let side = corners[usize::from(x < 0.0)];
        let from = Vec3::new(mouth.x + half * along * x, mouth.y + (side.y - mouth.y) * along, mouth.z - 0.03 * size);
        // A lip pulled far back may not be there: the mouth's corner is.
        let v = ends[usize::from(x < 0.0)];
        let (lip, _, v) = out_of(pos, from, Vec3::Z).unwrap_or((Vec3::new(from.x, mouth.y, pos[v].z), Vec3::Z, v));
        let wide = if down { 0.0036 } else { 0.0054 } * size * 2f32.powf(t.thick) * (0.75 + 0.6 * much);
        let long = if down { 0.008 + 0.05 * much } else { 0.012 + 0.085 * much } * size;
        Rooted { down, x, lip, v, wide, long, from }
    })).collect()
}

/// The lips make room for them: the lower one is pushed out and down round each tusk's root and
/// folds over it, the upper one bulges over a fang's (`pos`, in metres).
pub(crate) fn lips(pos: &mut [Vec3], s: &Settings) {
    let t = Growths::of(s).teeth;
    if t.lip == 0.0 || t.tusk <= 0.0 && t.fang <= 0.0 {
        return;
    }
    let size = skull(pos).1;
    let of = rooted(&t, pos, size);
    for p in pos.iter_mut() {
        let mut by = Vec3::ZERO;
        for r in &of {
            let d = *p - r.lip;
            if d.x.abs() > 4.0 * r.wide || d.z < -2.6 * r.wide || d.y.abs() > 6.0 * r.wide {
                continue;
            }
            let near = (-(d.x / (1.5 * r.wide)).powi(2)).exp() * smooth(-2.6 * r.wide, -0.8 * r.wide, d.z);
            // Below the line of the lips, and above it.
            let (low, high) = (smooth(0.12 * r.wide, -0.12 * r.wide, d.y), smooth(-0.12 * r.wide, 0.12 * r.wide, d.y));
            let far = |k: f32| smooth(k * r.wide, 0.6 * r.wide, d.y.abs());
            by += near * r.wide * if r.down { high * far(4.5) * Vec3::new(0.0, 0.3, 0.75) + low * far(3.0) * Vec3::new(0.0, -0.1, 0.0) } else { low * far(5.0) * Vec3::new(0.0, -0.75, 1.15) + high * far(3.0) * Vec3::new(0.0, 0.4, 0.35) };
        }
        *p += by * t.lip * 1.4;
    }
}

/// The body's position a tooth is at, and whether it is a fang; none for a horn.
type Lip = Option<(usize, bool)>;

/// Where horns and teeth are on this body: each place and the way out of it, and for each tube
/// the body's position it goes with when the mouth moves.
fn horns(g: &Growths, pos: &[Vec3]) -> (Vec<Vec3>, Vec<Vec3>, Vec<Lip>) {
    let (mut at, mut out, mut with) = (vec![], vec![], vec![]);
    let mut add = |rings: Vec<Ring>, on: Lip| {
        let (a, n) = tube(&rings);
        at.extend(a);
        out.extend(n);
        with.push(on);
    };
    let (middle, size) = skull(pos);
    let h = &g.horn;
    let there = g.there();
    let mut horn = |side: Option<f32>, long: f32| {
        // Round to the side, and up over the head.
        let (round, up) = (side.map_or(0.0, |_| 38.0 + 26.0 * h.apart), if h.place < 0.0 { 48.0 + 24.0 * h.place } else { 48.0 + 52.0 * h.place });
        let x = side.unwrap_or(1.0);
        let (round, up) = (f32::to_radians(round), f32::to_radians(up));
        let to = Vec3::new(round.sin() * up.cos().max(0.35) * x, up.sin(), round.cos() * up.cos());
        // As many corners come out as the mesh has, whatever the head is like.
        let (from, n, _) = out_of(pos, middle, to.normalize()).unwrap_or((middle + to.normalize() * 0.09 * size, to.normalize(), 0));
        let wide = 0.0165 * size * 2f32.powf(h.thick * 1.2) * (0.7 + 0.6 * long);
        let long = (0.03 + 0.52 * long) * size;
        // Up and a little out of where it grows, or out to the side.
        let way = match side {
            Some(x) => {
                let a = f32::to_radians(if h.side < 0.0 { 28.0 + 34.0 * h.side } else { 28.0 + 66.0 * h.side });
                (Vec3::new(a.sin() * x, a.cos(), 0.0) * 1.6 + n * 0.8).normalize()
            }
            None => (n + Vec3::Y * 0.5 * (1.0 - h.side)).normalize(),
        };
        let step = 1.0 / (HORN - 1) as f32;
        // It curls in a plane that leans out half as far as it does.
        let round = side.map_or(Vec3::X, |x| { let a = way.x.abs().min(0.98).asin() * 0.62; Vec3::new(a.cos(), -a.sin() * x, 0.0) });
        let curl = if h.curl > 0.0 { -h.curl * TAU * 1.2 } else { -h.curl * 2.0 };
        let run = line(from - way * wide * 0.9, way, long + wide * 0.9, HORN, |t, d| {
            let tight = 0.55 + 0.9 * t;
            let mut q = Quat::from_axis_angle(round, curl * step * tight);
            if let Some(x) = side {
                let axis = d.cross(Vec3::Y).normalize_or(Vec3::Z * x);
                q = Quat::from_axis_angle(axis, h.rise * 2.3 * step * tight) * q;
                // Rolled up, it goes a little out as well, or it would run into itself.
                q = Quat::from_axis_angle(d.cross(Vec3::X * x).normalize_or(Vec3::Y), h.curl.max(0.0) * 0.3 * step) * q;
            }
            q
        });
        let back = backs(&run, Vec3::Z);
        add(run.iter().zip(back).enumerate().map(|(i, ((p, d), b))| {
            let t = i as f32 * step;
            let thin = (1.0 - t).powf(0.8 - 0.35 * h.blunt).max(0.0);
            let end = if i + 1 == HORN { 0.0 } else { thin.max(0.42 * h.blunt * (1.0 - smooth(0.94, 1.0, t))) };
            // Wider where it grows out, and thick in rings.
            let ring = (t * (9.0 + 9.0 * long / size) * TAU).sin();
            let r = wide * end * (1.0 + 0.16 * (-t * 22.0).exp()) * (1.0 + 0.1 * h.ridges * ring * (1.0 - smooth(0.6, 0.92, t)));
            Ring { at: *p, way: *d, back: b, wide: Vec2::new(r, r * (1.0 + 0.12 * h.ridges)), spike: 0.0, shaggy: 0.0 }
        }).collect(), None);
    };
    if there[0] {
        horn(Some(1.0), h.long);
        horn(Some(-1.0), h.long);
    }
    if there[1] {
        horn(None, h.middle);
    }
    let t = &g.teeth;
    for tooth in rooted(t, pos, size) {
        let Rooted { down, x, lip, v, wide, long, from } = tooth;
        let up = if down { Vec3::NEG_Y } else { Vec3::Y };
        // No two grew alike.
        let odd = t.uneven * if x > 0.0 { 1.0 } else { -1.0 } * if down { -1.0 } else { 1.0 };
        let long = long * (1.0 + 0.16 * odd);
        // Out of the mouth first, over the lip, then up beside it.
        let way = if down { up + Vec3::Z * 0.3 + Vec3::X * x * (0.1 + 0.3 * t.side) } else { up * 0.75 + Vec3::Z * (0.95 + 0.1 * odd) + Vec3::X * x * (0.3 + 0.6 * t.side) }.normalize();
        let to = if down { up + Vec3::NEG_Z * 0.3 } else { up + Vec3::Z * (0.02 - 0.12 * odd) + Vec3::X * x * (0.02 + 0.45 * t.side + 0.08 * odd) }.normalize();
        let bend = way.angle_between(to) * (1.0 + 0.95 * t.curve);
        let axis = way.cross(to).normalize_or(Vec3::X);
        // Its root is in the gum, behind the lip.
        let deep = wide * if down { 2.0 } else { 2.4 };
        let root = lip - way * deep * 0.8 - Vec3::Z * wide * if down { 0.9 } else { 0.5 };
        const FINE: usize = 65;
        let whole = deep + long;
        let mut run = line(root, way, whole, FINE, |s, _| {
            // Most of its bend is where it comes over the lip.
            let out = ((s * whole - deep) / long).clamp(0.0, 1.0);
            Quat::from_axis_angle(axis, if s * whole > deep { bend * 1.35 * (1.0 - 0.52 * out) / (FINE as f32 * long / whole) } else { 0.0 })
        });
        let at = |i: usize| i as f32 / (FINE - 1) as f32;
        if t.over {
            // A small mouth has fuller lips and cheeks over it: it leans out until it is past them.
            let start = deep / whole;
            let shift = |s: f32| ((s - start * 0.5) / (1.0 - start * 0.5)).max(0.0).sqrt();
            let out = run.iter().enumerate().filter(|(i, _)| at(*i) > start * 1.25).step_by(4).filter_map(|(i, (p, _))| {
                let skin = out_of(pos, Vec3::new(p.x, p.y, from.z), Vec3::Z)?.0;
                (skin.z < lip.z + 0.03 * size).then(|| (skin.z + wide * 0.5 - p.z) / shift(at(i)))
            }).fold(0.0, f32::max);
            run.iter_mut().enumerate().for_each(|(i, r)| r.0.z += out * shift(at(i)));
            for i in 0..FINE {
                run[i].1 = (run[(i + 1).min(FINE - 1)].0 - run[i.saturating_sub(1)].0).normalize_or(run[i].1);
            }
        }
        // The first rings are the root, close together, and the last its tip.
        let rings: Vec<(f32, (Vec3, Vec3))> = (0..TOOTH).map(|i| {
            let r = i as f32 / (TOOTH - 1) as f32;
            let s = if r < ROOT { r / ROOT * deep } else { deep + long * (1.0 - (1.0 - (r - ROOT) / (1.0 - ROOT)).powf(1.25)) } / whole;
            let k = (s * (FINE - 1) as f32).min(FINE as f32 - 1.001);
            let (a, b) = (run[k as usize], run[k as usize + 1]);
            ((s * whole - deep) / long, (a.0.lerp(b.0, k.fract()), a.1.lerp(b.1, k.fract()).normalize_or(a.1)))
        }).collect();
        let back = backs(&rings.iter().map(|r| r.1).collect::<Vec<_>>(), Vec3::NEG_Z);
        // How wide it still is just before its end, where it is worn round.
        let blunt = if down { 0.14 } else { 0.34 } * if t.worn < 0.0 { 1.0 + 0.85 * t.worn } else { 1.0 + 0.9 * t.worn };
        add(rings.iter().zip(back).enumerate().map(|(i, ((s, (p, d)), b))| {
            let most = if down { 0.1 } else { 0.3 };
            let u = ((s - most) / (1.0 - most)).clamp(0.0, 1.0);
            let r = wide * if *s < most { 0.84 + 0.16 * smooth(-0.1, most, *s) } else { (1.0 - (1.0 - blunt) * u.powf(1.35)) * (1.0 - u.powf(3.0 + 6.0 / (0.4 + blunt * 3.0))).max(0.0).sqrt() };
            // The gum round its root is wider, and turns in to it.
            let gum = if *s < 0.0 { 1.0 + 0.22 * smooth(-0.02, -0.3, *s * long / wide) } else { 1.0 };
            let r = if i + 1 == TOOTH { 0.0 } else { r * gum };
            Ring { at: *p, way: *d, back: b, wide: Vec2::new(r * 0.86, r * 1.12), spike: 0.0, shaggy: 0.0 }
        }).collect(), Some((v, down)));
    }
    (at, out, with)
}

/// A tail's middle line from where it grows, as this body stands, how wide it is there and how
/// long.
fn trail(g: &Growths, pos: &[Vec3]) -> (Vec<(Vec3, Vec3)>, f32, f32) {
    let body = Body::get();
    let mean = |of: &[usize]| of.iter().map(|i| pos[*i]).sum::<Vec3>() / of.len().max(1) as f32;
    let hips = mean(&body.joints[body.joint("mixamorig:Hips").expect("the body has hips")].head);
    let t = &g.tail;
    let from = Vec3::new(0.0, hips.y + 0.035, hips.z);
    let root = out_of(pos, from, Vec3::NEG_Z).map_or(from, |o| o.0);
    let size = skull(pos).1.max(0.6);
    let wide = 0.026 * size * 2f32.powf(t.thick * 1.3) * (0.75 + 0.4 * t.long);
    let long = (0.08 + 1.25 * t.long) * size;
    // Up from level as it leaves, how it hangs from there, and how its end turns up.
    let first = f32::to_radians(-38.0 + 75.0 * t.lift);
    let hang = f32::to_radians(if t.lift < 0.0 { -78.0 - 8.0 * t.lift.abs() } else { -78.0 + 150.0 * t.lift });
    let end = hang + f32::to_radians(35.0) + t.curl * if t.curl > 0.0 { 6.4 } else { 1.6 };
    let (mut p, mut all) = (root + Vec3::Z * wide * 1.2, vec![]);
    let floor = wide + 0.012;
    for i in 0..LONG {
        let s = i as f32 / (LONG - 1) as f32;
        let mut a = first + (hang - first) * smooth(0.0, 0.42, s) + (end - hang) * smooth(0.38, 1.0, s).powf(1.4);
        // On the floor it lies.
        let low = ((p.y - floor) / 0.16).clamp(0.0, 1.0);
        if a.sin() < 0.0 {
            a = a.sin().max(-low).asin();
        }
        let side = t.side * 1.5 * smooth(0.1, 0.9, s);
        let d = Vec3::new(a.cos() * side.sin(), a.sin(), -a.cos() * side.cos()).normalize();
        all.push((p, d));
        p += d * long / (LONG - 1) as f32;
    }
    (all, wide, long)
}

/// Where a slot's mesh is on this body (`pos`, in metres), and what holds it: `first` is the
/// joint a tail's own bones begin at.
pub(crate) fn lay(slot: &str, g: &Growths, pos: &[Vec3], first: usize, prim: &mut Prim) -> Vec<Bone> {
    let body = Body::get();
    if slot == HORNS {
        let (at, out, _) = horns(g, pos);
        let head = body.joint("mixamorig:Head").expect("a head") as u16;
        prim.joints = Some(vec![[head; 4]; at.len()]);
        prim.weights = Some(vec![Vec4::X; at.len()]);
        (prim.positions, prim.normals) = (at, Some(out));
        return vec![];
    }
    let t = &g.tail;
    let (mut run, wide, long) = trail(g, pos);
    let back = backs(&run, Vec3::Y);
    let rings: Vec<Ring> = run.iter().zip(&back).enumerate().map(|(i, ((p, d), b))| {
        let s = i as f32 / (LONG - 1) as f32;
        let thin = 1.0 - t.taper * (0.93 * s.powf(0.85));
        let furry = 1.0 + t.fur * 1.9 * smooth(0.05, 0.6, s) * (1.0 - 0.55 * smooth(0.6, 1.0, s));
        let bump = |a: f32, b: f32| if (a..=b).contains(&s) { let u = (s - a) / (b - a); u.powf(0.7) * (1.0 - u).powf(0.55) * 1.75 } else { 0.0 };
        let r = (wide * thin * furry).max(wide * 0.07) + wide * 2.6 * t.tuft * bump(0.76, 1.0);
        // Its end is as round as it is wide.
        let cap = (wide * thin * furry / long).clamp(0.02, 0.5);
        let round = (1.0 - ((s - 1.0 + cap) / cap).max(0.0).powi(2)).max(0.0).sqrt();
        // A flat arrow at its end: wide at once, then to a point.
        let arrow = if s > 0.86 { let u = (s - 0.86) / 0.14; smooth(0.0, 0.22, u) * (1.0 - u).powf(0.9) } else { 0.0 };
        let r = if i + 1 == LONG { 0.0 } else { r * round };
        // Each leans back: it rises slowly and falls at once.
        let saw = (s * 26.0).fract();
        let spike = t.spikes * wide * 1.25 * (1.0 - 0.75 * s) * smooth(0.04, 0.12, s) * (1.0 - smooth(0.86, 0.97, s)) * if saw < 0.7 { saw / 0.7 } else { (1.0 - saw) / 0.3 };
        Ring { at: *p, way: *d, back: *b, wide: Vec2::new(r + wide * 2.1 * t.spade * arrow, r * (1.0 - 0.45 * t.spade * smooth(0.84, 0.9, s))), spike, shaggy: t.fur.max(t.tuft * smooth(0.76, 0.84, s)) }
    }).collect();
    let (mut at, out) = tube(&rings);
    // Fur, a tuft or a spade is wider than the tail that lies there: it lies on the floor, too.
    for (at, (p, _)) in at.chunks_mut(SIDES + 1).zip(&mut run) {
        let up = 0.001 - at.iter().map(|p| p.y).fold(0.001, f32::min);
        at.iter_mut().for_each(|p| p.y += up);
        p.y += up;
    }
    let hips = body.joint("mixamorig:Hips").expect("the body has hips");
    let (mut joints, mut weights) = (vec![], vec![]);
    for i in 0..LONG {
        // Its root stays where it grows.
        let u = i as f32 / (LONG - 1) as f32 * LINKS as f32;
        let k = (u + 0.5).floor();
        let half = smooth(0.0, 1.0, u + 0.5 - k);
        let of = |k: f32| if k < 0.5 { if u < 0.25 { hips } else { first } } else { first + (k as usize).min(LINKS) - 1 };
        let (a, b) = (of(k), of(k + 1.0));
        for _ in 0..=SIDES {
            joints.push([a as u16, b as u16, hips as u16, hips as u16]);
            weights.push(Vec4::new(1.0 - half, half, 0.0, 0.0));
        }
    }
    (prim.positions, prim.normals, prim.joints, prim.weights) = (at, Some(out), Some(joints), Some(weights));
    let end = |k: usize| run[(k * (LONG - 1)) / LINKS].0;
    (0..LINKS).map(|k| {
        let dir = (end(k + 1) - end(k)).normalize_or(Vec3::NEG_Y);
        let x = Vec3::X - dir * dir.x;
        let x = x.normalize_or(dir.any_orthonormal_vector());
        Bone { name: format!("Tail_{}", k + 1), parent: if k == 0 { hips } else { first + k - 1 }, at: end(k), end: end(k + 1), turn: Quat::from_mat3(&Mat3::from_cols(x, dir, x.cross(dir))).normalize() }
    }).collect()
}

/// How far each corner of the horns' mesh goes when the mouth moves so (each of the body's
/// positions, in metres): tusks go with the lip they stand behind, fangs stay before it.
pub(crate) fn spoken(g: &Growths, pos: &[Vec3], by: &[Vec3]) -> Vec<Vec3> {
    let with = horns(g, pos).2;
    let low = skull(pos).1 * 0.011;
    g.tubes(HORNS).iter().zip(with).flat_map(|((rings, _), v)| {
        // The lower lip, under where it comes out.
        let to = v.map_or(Vec3::ZERO, |(v, down)| {
            let p = pos[v] - Vec3::Y * low;
            let near = (0..pos.len()).filter(|i| by[*i] != Vec3::ZERO).min_by(|a, b| pos[*a].distance_squared(p).total_cmp(&pos[*b].distance_squared(p)));
            let by = near.map_or(Vec3::ZERO, |i| by[i]);
            // A fang stays where it is, but before a lip that is pushed out.
            if down { Vec3::Z * by.z.max(0.0) } else { by }
        });
        std::iter::repeat_n(to, rings * (SIDES + 1))
    }).collect()
}

/// A colour by its hue (degrees), how vivid and how light it is, 0 to 1 each.
fn color(hue: f32, vivid: f32, light: f32) -> Vec3 {
    let h = hue / 60.0;
    let pure = Vec3::new((h - 3.0).abs() - 1.0, 2.0 - (h - 2.0).abs(), 2.0 - (h - 4.0).abs()).clamp(Vec3::ZERO, Vec3::ONE);
    let c = Vec3::ONE.lerp(pure, vivid);
    // As light as asked for, whatever the hue.
    let luma = c.dot(Vec3::new(0.3, 0.59, 0.11));
    let to = 0.045 + 0.85 * light;
    let k = to / luma;
    let top = (c * k).max_element();
    if top <= 1.0 { c * k } else { (c * k / top).lerp(Vec3::ONE, ((to - luma / c.max_element()) / (1.0 - luma / c.max_element()).max(1e-3)).clamp(0.0, 1.0)) }
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Soft noise from 0 to 1 that comes round after `every` across.
fn noise(x: f32, y: f32, every: i32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (smooth(0.0, 1.0, x - i), smooth(0.0, 1.0, y - j));
    let at = |a: i32, b: i32| hash((i as i32 + a).rem_euclid(every), j as i32 + b);
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
}

/// A slot's picture and relief: `skin` is the skin's colour (a tail has it unless it is given
/// another), `ink` how much is drawn in lines and `painted` how much by a brush.
pub(crate) fn pictures(slot: &str, g: &Growths, skin: Vec3, painted: f32, ink: f32) -> [Texture; 2] {
    let (w, h) = (512u32, 1024u32);
    let mut high = vec![0.0f32; (w * h) as usize];
    let mut px = vec![0u8; (w * h * 4) as usize];
    let (hn, th, tl) = (&g.horn, &g.teeth, &g.tail);
    let detail = 1.0 - 0.7 * painted;
    let own = color(tl.hue, tl.vivid, tl.light);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (u, t) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let i = y * w as usize + x;
            let c = if slot == TAIL {
                let base = skin.lerp(own, tl.color);
                // Its back is where the middle of the picture is.
                let back = 1.0 - (u - 0.5).abs() * 2.0;
                let mut c = base * (0.86 + 0.2 * (1.0 - back));
                let band = smooth(-0.15, 0.25, (t * 11.0 * TAU + 1.6 * noise(u * 8.0, t * 14.0, 8)).sin() - 0.1);
                c *= 1.0 - 0.72 * tl.stripes * band * smooth(0.05, 0.12, t) * (0.45 + 0.55 * back);
                // Hairs run along it.
                let fur = tl.fur.max(tl.tuft * smooth(0.76, 0.8, t));
                let lean = u + 0.012 * (t * 60.0).sin();
                let hair = 0.55 * noise(lean * 150.0, t * 26.0, 150) + 0.45 * noise(lean * 60.0, t * 11.0, 60);
                c *= 1.0 + (hair - 0.5) * 0.95 * fur * detail;
                let pore = noise(u * 64.0, t * 260.0, 64) - 0.5;
                c *= 1.0 + pore * 0.12 * (1.0 - fur) * detail;
                high[i] = hair * 1.6 * fur + pore * 0.5 * (1.0 - fur);
                if ink > 0.0 {
                    c *= 1.0 - 0.5 * ink * fur * smooth(0.68, 0.8, hair);
                }
                c
            } else if u < 0.755 {
                let around = u / 0.75;
                let base = color(hn.hue, hn.vivid, hn.light);
                let grain = noise(around * 46.0, t * 9.0, 46) * 0.6 + noise(around * 110.0, t * 22.0, 110) * 0.4;
                // Between its rings it is dark.
                let long = if hn.long > 0.0 { hn.long } else { hn.middle };
                let ring = 0.5 + 0.5 * ((t * (9.0 + 9.0 * (0.03 + 0.52 * long)) + 0.05 * noise(around * 6.0, t * 20.0, 6)) * TAU).sin();
                let ringed = hn.ridges * (1.0 - smooth(0.6, 0.92, t));
                let mut c = base * (1.0 + (grain - 0.5) * 0.5 * detail);
                c *= 1.0 - 0.45 * ringed * smooth(0.55, 0.0, ring);
                c *= 1.0 - 0.45 * smooth(0.09, 0.02, t);
                c = if hn.tip >= 0.0 { c * (1.0 - 0.88 * hn.tip * smooth(0.45, 0.95, t)) } else { c.lerp(Vec3::new(0.9, 0.86, 0.76), -hn.tip * smooth(0.4, 0.95, t)) };
                c *= 1.0 - 0.75 * ink * ringed * smooth(0.12, 0.02, ring);
                high[i] = ring * 7.0 * ringed + grain * 1.1;
                c
            } else {
                let around = ((u - 0.77) / 0.21).clamp(0.0, 1.0);
                // Lines run along it, a few of them cracks.
                let wander = around * 26.0 + 0.5 * noise(around * 4.0, t * 5.0, 4);
                let grain = 0.6 * noise(wander, t * 1.8, 26) + 0.4 * noise(around * 60.0, t * 4.0, 60);
                let cracks = smooth(0.8, 0.95, noise(around * 34.0 + 0.4 * (t * 9.0).sin(), t * 2.2 + 9.0, 34)) * (0.3 + th.stain);
                // How far along it, from where it leaves the gum.
                let s = ((t - ROOT) / (1.0 - ROOT)).max(0.0);
                let (ivory, old, tip) = (Vec3::new(0.86, 0.79, 0.64), Vec3::new(0.5, 0.33, 0.15), Vec3::new(0.97, 0.94, 0.86));
                let mut c = if th.over {
                    // Two flat colours, with an edge between them.
                    let edge = 0.3 + 0.05 * (around * TAU * 2.0).sin();
                    ivory.lerp(tip, 0.6).lerp(ivory.lerp(old, 0.45 + 0.4 * th.stain), smooth(edge + 0.012, edge - 0.012, s))
                } else {
                    let worn = noise(around * 9.0, s * 5.0, 9);
                    let c = ivory.lerp(tip, smooth(0.45, 0.95, s) * (1.0 - 0.5 * th.stain));
                    let c = c.lerp(old, ((0.3 + 0.7 * th.stain) * smooth(0.62, 0.0, s + 0.22 * (worn - 0.5)) + 0.3 * th.stain * worn).min(0.92));
                    c * (1.0 + (grain - 0.5) * 0.3 * detail) * (1.0 - 0.35 * cracks * detail)
                };
                // The gum, and the dark where they meet.
                c = c.lerp(Vec3::new(0.36, 0.13, 0.12), smooth(ROOT + 0.004, ROOT - 0.012, t));
                c *= 1.0 - 0.7 * smooth(0.05, 0.0, (t - ROOT - 0.008).abs());
                high[i] = (grain * 1.3 - cracks * 1.5) * detail;
                c
            };
            let c = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round();
            px[i * 4..i * 4 + 4].copy_from_slice(&[c.x as u8, c.y as u8, c.z as u8, 255]);
        }
    }
    let relief = image::RgbaImage::from_fn(w, h, |x, y| {
        let at = |x: u32, y: u32| high[(y.min(h - 1) * w + x % w) as usize];
        let (dx, dy) = (at(x + 1, y) - at(x + w - 1, y), at(x, y + 1) - at(x, y.saturating_sub(1)));
        let n = Vec3::new(-dx * 0.35, dy * 0.35, 1.0).normalize();
        let b = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
        image::Rgba([b(n.x), b(n.y), b(n.z), 255])
    });
    [Texture::new(image::RgbaImage::from_raw(w, h, px).expect("a whole picture")), Texture::new(relief)]
}

/// What their pictures were drawn for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Drawn {
    pub of: Growths,
    pub skin: Vec3,
    pub look: [f32; 2],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::OWN;
    use crate::{Clips, Human, SLIDERS, Settings, Wear};

    const ALL: [&str; 5] = ["horn_long", "horn_middle", "tusk_long", "fang_long", "tail_long"];

    fn with(much: f32) -> Settings {
        ALL.iter().fold(Settings::default(), |s, id| s.with(id, much))
    }

    fn prim<'a>(h: &'a Human, slot: &str) -> Option<&'a Prim> {
        h.slots().position(|s| s == slot).map(|i| &h.model.meshes[0].prims[OWN + i])
    }

    /// Nobody has any until asked, the rest stays as it was, and taken away they are gone.
    #[test]
    fn they_come_and_go_and_leave_the_rest() {
        let mut h = Human::new(Settings::default());
        let (skin, nodes) = (h.model.meshes[0].prims[0].clone(), h.model.nodes.len());
        assert!(prim(&h, HORNS).is_none() && prim(&h, TAIL).is_none());
        h.set(with(0.5));
        h.paint();
        assert!(h.model.meshes[0].prims[0].positions != skin.positions, "the lips make room");
        h.set(with(0.5).with("tusk_lip", 0.0));
        assert!(h.model.meshes[0].prims[0].positions == skin.positions);
        assert_eq!(h.model.nodes.len(), nodes + LINKS);
        for slot in [HORNS, TAIL] {
            let p = prim(&h, slot).unwrap();
            assert!(p.positions.iter().chain(p.normals.as_ref().unwrap()).all(|v| v.is_finite()));
            assert!(p.uv0.as_ref().unwrap().len() == p.positions.len() && p.indices.iter().all(|i| (*i as usize) < p.positions.len()));
            assert!(p.weights.as_ref().unwrap().iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-4));
            // Its sides face out.
            let good = p.indices.as_chunks::<3>().0.iter().filter(|t| {
                let [a, b, c] = t.map(|i| p.positions[i as usize]);
                (b - a).cross(c - a).dot(p.normals.as_ref().unwrap()[t[0] as usize]) >= -1e-10
            }).count();
            assert!(good * 100 > p.indices.len() / 3 * 97, "{slot}: {good} of {}", p.indices.len() / 3);
        }
        assert_eq!(prim(&h, HORNS).unwrap().positions.len(), (3 * HORN + 4 * TOOTH) * (SIDES + 1));
        h.set(Settings::default());
        assert!(prim(&h, HORNS).is_none() && h.model.nodes.len() == nodes);
    }

    #[test]
    fn every_slider_changes_them() {
        let look = |s: Settings| {
            let g = Growths::of(&s);
            let pos: Vec<Vec3> = Human::new(s).model.meshes[0].prims[OWN..].iter().flat_map(|p| p.positions.clone()).collect();
            (pos, g)
        };
        let on = with(0.6).with("tail_color", 0.5).with("tail_tuft", 0.1);
        let was = look(on);
        for s in SLIDERS.iter().filter(|s| matches!(s.group, "Horns" | "Tusks and fangs" | "Tail") && s.id != "tail_swing") {
            for at in [s.min, s.max] {
                let is = look(on.with(s.id, at));
                assert!(is.1 != was.1 || at == s.usual, "{} at {at}", s.id);
                let painted = ["light", "hue", "vivid", "tip", "stain", "stripes", "color"].iter().any(|n| s.id.ends_with(n));
                assert!(painted || at == s.usual || is.0 != was.0, "{} at {at}", s.id);
                assert!(is.0.iter().all(|p| p.is_finite()), "{} at {at}", s.id);
            }
        }
    }

    /// A tail bends and comes round in every clip, beside long hair's bones too, and stays off
    /// the floor; stiff it moves less.
    #[test]
    fn a_tail_goes_with_the_body() {
        let clips = Clips::built_in();
        let list = clips.list();
        let make = |swing: f32| {
            let mut h = Human::new(Settings::default().with("tail_long", 0.8).with("tail_swing", swing));
            h.dress(&Wear::default().with("hair", "base_waves"));
            h
        };
        let h = make(0.0);
        assert_eq!(h.model.nodes.iter().filter(|n| n.name.starts_with("Tail_")).count(), LINKS);
        for (i, (name, long)) in list.iter().enumerate() {
            let turns = h.turns(&clips, i, *long, None);
            assert!(turns.iter().flatten().all(|q| q.is_finite() && q.is_normalized()), "{name}");
            let part = |f: &Vec<Quat>| f[f.len() - LINKS..].to_vec();
            let fast = turns.iter().zip(&turns[1..]).flat_map(|(a, b)| part(a).into_iter().zip(part(b)).map(|(a, b)| a.angle_between(b)).collect::<Vec<_>>()).fold(0.0, f32::max);
            assert!(fast < 0.6, "{name} jumps {fast}");
            if name == "Walk" {
                let off = part(&turns[0]).iter().zip(part(&turns[turns.len() - 1])).map(|(a, b)| a.angle_between(b)).fold(0.0, f32::max);
                assert!(off < 0.02, "it doesn't come round: {off}");
            }
        }
        let much = |h: Human| {
            let i = list.iter().position(|c| c.0 == "Walk").unwrap();
            let turns = h.turns(&clips, i, list[i].1, None);
            (turns[0].len() - LINKS..turns[0].len()).map(|b| turns.iter().map(|f| f[b].angle_between(turns[0][b])).fold(0.0, f32::max)).sum::<f32>()
        };
        assert!(much(make(-1.0)) < much(make(1.0)));
    }

    /// In a file they are meshes of their own, with their pictures, and tusks go with the lip.
    #[test]
    fn a_file_has_them() {
        let clips = Clips::built_in();
        let mut h = Human::new(with(0.5));
        let o = crate::export::Options { triangles: None, texture: 256, clips: vec![0], fit: false, speech: true, faces: Some(vec![]), capture: false, hair: false, helpers: true };
        let m = crate::export::model(&mut h, &clips, None, &o);
        for name in ["Horns", "Tail"] {
            let n = m.nodes.iter().find(|n| n.name == name && n.mesh.is_some()).unwrap();
            let p = &m.meshes[n.mesh.unwrap()].prims[0];
            assert!(m.images[m.materials[p.material.unwrap()].base_tex.as_ref().unwrap().image.unwrap()].is_some(), "{name}");
        }
        let horns = m.nodes.iter().find(|n| n.name == "Horns" && n.mesh.is_some()).unwrap();
        let open = m.meshes[horns.mesh.unwrap()].prims[0].shapes.iter().find(|s| s.name == crate::mouth::OPEN).unwrap();
        assert!(open.positions[0] == Vec3::ZERO && open.positions.iter().any(|d| d.y < -0.002));
        assert!(m.animations[0].channels.iter().any(|c| m.nodes[c.node].name == "Tail_8"));
    }

    /// However odd the face, there are as many corners as triangles need.
    #[test]
    fn a_mesh_is_whole_on_any_head() {
        for n in 0..48u32 {
            let s = crate::SLIDERS.iter().enumerate().fold(Settings::default(), |s, (i, x)| s.with(x.id, if (n.wrapping_mul(2654435761) ^ (i as u32 * 40503)).count_ones().is_multiple_of(2) { x.min } else { x.max }));
            let s = [("horn_long", 0.0), ("horn_middle", 0.5), ("tusk_long", 0.6), ("fang_long", 0.4)].iter().fold(s, |s, (id, v)| s.with(id, *v));
            let h = Human::new(s);
            for p in &h.model.meshes[0].prims {
                assert!(p.indices.iter().all(|i| (*i as usize) < p.positions.len()), "{n}");
            }
        }
    }
}
