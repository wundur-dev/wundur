//! What a face can do: the shapes its muscles make of a skin that is fine enough to fold, and what
//! is behind its lips (`data/face.bin`, made by `tools/face`).
//!
//! The shapes and the tongue are those of Google's GNM head (Apache License 2.0, see NOTICE), laid
//! onto the packed body's face once; the teeth and the gums are made to the measures of a grown
//! person's, along its jaws. The skin is drawn with more triangles
//! where a shape folds it. Their corners lie flat on the body's own triangles, so a face at rest
//! looks as it did without them, and nothing worn has to know of them. On any other face each
//! movement is turned and stretched as the skin round it is; but the jaw is one solid piece on all of
//! them, and turns about its hinge with the lower teeth and the chin on it.
//!
//! The names are ARKit's, which face capture and game engines know, each of them made of those
//! shapes; then `Blink`, which shuts both eyes, and Meta's names for the shapes of sounds.
//!
//! The file, zlib over: a JSON header (u32 length first); the further places (three of the body's
//! positions, u16, and their shares in eighths, u8); the further corners (place, three of the
//! drawn corners, u16, shares, u8); which pairs of triangles are drawn finer (u16) and with how
//! many (u8), and those (u16); the teeth, gums and tongue: places (u16, a fiftieth of a
//! millimetre), what each is and which tooth it is of (u8), corners (place, UV, u16) and triangles;
//! then the shapes' rows as byte planes: index gaps (u16) and x, y, z (i16, a hundredth of a
//! millimetre), each as it differs from the row before.

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use serde::Deserialize;
use wundur_render::glam::{Mat2, Mat3, Quat, Vec2, Vec3};

use crate::blink::{NAME as BLINK, normals, surface};
use crate::data::Body;
use crate::moods::Part;

static FACE: &[u8] = include_bytes!("../data/face.bin");

/// The rows' unit in the packed body's (decimetres).
const UNIT: f32 = 1e-4;
/// Below this none of the skin moves in any shape (decimetres, on the packed body).
const LOW: f32 = 5.7;

/// Where a shape moves which places, at full strength.
pub(crate) type Rows = Vec<(u16, [i16; 3])>;
type Tri = [Vec3; 3];
/// A shape's name, and what it is made of: others, each so far.
type Made = (&'static str, &'static [(&'static str, f32)]);

/// ARKit's shapes, of GNM's. The eyes' lids that shut are worked out from this face's own
/// ([`crate::blink`]).
#[rustfmt::skip]
const ARKIT: [Made; 52] = [
    ("eyeBlinkLeft", &[]),
    ("eyeLookDownLeft", &[("eyes_look_down_l", 1.0)]),
    ("eyeLookInLeft", &[("eyes_look_right_l", 1.0)]),
    ("eyeLookOutLeft", &[("eyes_look_left_l", 1.0)]),
    ("eyeLookUpLeft", &[("eyes_look_up_l", 1.0)]),
    ("eyeSquintLeft", &[("lid_tightener_l", 1.5)]),
    ("eyeWideLeft", &[("upper_lid_raiser_l", 1.5), ("lid_tightener_l", -0.4)]),
    ("eyeBlinkRight", &[]),
    ("eyeLookDownRight", &[("eyes_look_down_r", 1.0)]),
    ("eyeLookInRight", &[("eyes_look_left_r", 1.0)]),
    ("eyeLookOutRight", &[("eyes_look_right_r", 1.0)]),
    ("eyeLookUpRight", &[("eyes_look_up_r", 1.0)]),
    ("eyeSquintRight", &[("lid_tightener_r", 1.5)]),
    ("eyeWideRight", &[("upper_lid_raiser_r", 1.5), ("lid_tightener_r", -0.4)]),
    ("jawForward", &[("jaw_thrust", 1.0)]),
    ("jawLeft", &[("jaw_sideways_left", 1.0)]),
    ("jawRight", &[("jaw_sideways_right", 1.0)]),
    ("jawOpen", &[("jaw_drop", 1.0), ("tongue_low", 1.0)]),
    ("mouthClose", &[("lips_toward", 1.0)]),
    ("mouthFunnel", &[("lip_funneler_lb", 1.0), ("lip_funneler_lt", 1.0), ("lip_funneler_rb", 1.0), ("lip_funneler_rt", 1.0)]),
    // GNM's parts the lips a little, which on some faces shows a line of teeth: a kiss has them shut.
    ("mouthPucker", &[("lip_pucker_l", 1.0), ("lip_pucker_r", 1.0), ("lips_toward", 0.1)]),
    ("mouthLeft", &[("mouth_left", 1.0)]),
    ("mouthRight", &[("mouth_right", 1.0)]),
    // Not the muscle alone, which bends a mouth to a hook: a whole smile of real people's.
    ("mouthSmileLeft", &[("smile_l", 1.0)]),
    ("mouthSmileRight", &[("smile_r", 1.0)]),
    ("mouthFrownLeft", &[("lip_corner_depressor_l", 1.0)]),
    ("mouthFrownRight", &[("lip_corner_depressor_r", 1.0)]),
    ("mouthDimpleLeft", &[("dimpler_l", 1.0)]),
    ("mouthDimpleRight", &[("dimpler_r", 1.0)]),
    ("mouthStretchLeft", &[("lip_stretcher_l", 1.0)]),
    ("mouthStretchRight", &[("lip_stretcher_r", 1.0)]),
    ("mouthRollLower", &[("lip_suck_lb", 1.0), ("lip_suck_rb", 1.0)]),
    ("mouthRollUpper", &[("lip_suck_lt", 1.0), ("lip_suck_rt", 1.0)]),
    ("mouthShrugLower", &[("chin_raiser_b", 1.0)]),
    ("mouthShrugUpper", &[("chin_raiser_t", 1.0)]),
    ("mouthPressLeft", &[("lip_pressor_l", 1.0)]),
    ("mouthPressRight", &[("lip_pressor_r", 1.0)]),
    ("mouthLowerDownLeft", &[("lower_lip_depressor_l", 1.0)]),
    ("mouthLowerDownRight", &[("lower_lip_depressor_r", 1.0)]),
    ("mouthUpperUpLeft", &[("upper_lip_raiser_l", 1.0)]),
    ("mouthUpperUpRight", &[("upper_lip_raiser_r", 1.0)]),
    // GNM's lowers both ends as much; a frown pulls the inner one down (`tools/face/shapes.py` goes by
    // these shares: change them there too).
    ("browDownLeft", &[("brow_lowerer_l", 1.0), ("inner_brow_raiser_l", -0.45), ("outer_brow_raiser_l", 0.35)]),
    ("browDownRight", &[("brow_lowerer_r", 1.0), ("inner_brow_raiser_r", -0.45), ("outer_brow_raiser_r", 0.35)]),
    ("browInnerUp", &[("inner_brow_raiser_l", 1.35), ("inner_brow_raiser_r", 1.35)]),
    ("browOuterUpLeft", &[("outer_brow_raiser_l", 1.45)]),
    ("browOuterUpRight", &[("outer_brow_raiser_r", 1.45)]),
    ("cheekPuff", &[("cheek_puff_l", 1.0), ("cheek_puff_r", 1.0)]),
    ("cheekSquintLeft", &[("cheek_raiser_l", 1.0)]),
    ("cheekSquintRight", &[("cheek_raiser_r", 1.0)]),
    ("noseSneerLeft", &[("nose_wrinkler_l", 1.0)]),
    ("noseSneerRight", &[("nose_wrinkler_r", 1.0)]),
    ("tongueOut", &[("tongue_out", 1.0)]),
];

#[derive(Deserialize)]
struct Header {
    places: usize,
    corners: usize,
    quads: usize,
    triangles: usize,
    rows: usize,
    shapes: Vec<Span>,
    mouth: Inner,
    jaw: HashMap<String, [f32; 7]>,
    hinge: [f32; 3],
}

#[derive(Deserialize)]
struct Inner {
    places: usize,
    corners: usize,
    triangles: usize,
    shapes: Vec<Span>,
    teeth: Vec<[f32; 6]>,
}

#[derive(Deserialize)]
struct Span {
    name: String,
    start: usize,
    len: usize,
}

/// The teeth, the gums and the tongue, behind the lips of the packed body.
pub(crate) struct Inside {
    pub places: Vec<Vec3>,
    /// What each place is: 1 the upper gum, 2 the lower, 3 the tongue; and 4 with it for a tooth, 8
    /// for one of the two in the middle.
    pub what: Vec<u8>,
    /// Which tooth it is of, from 1: the upper ones from its right to its left, then the lower.
    pub tooth: Vec<u8>,
    pub teeth: Vec<Tooth>,
    /// The corners' places, and where they are on the picture.
    pub verts: Vec<(usize, Vec2)>,
    pub tris: Vec<[u32; 3]>,
    shapes: HashMap<String, Rows>,
}

/// How the jaw goes in a shape: as one piece, whatever the face, it turns about its hinge and shifts.
struct Jaw {
    turn: Quat,
    by: Vec3,
    /// How much of that each place of the skin has, and how it goes besides; then those of the
    /// inside of the mouth.
    skin: Vec<Share>,
    inside: Vec<Share>,
}
type Share = (u16, f32, Vec3);

impl Jaw {
    /// How far something at `p` goes, with the hinge there, on a jaw `large` times the packed one.
    fn goes(&self, p: Vec3, hinge: Vec3, large: f32) -> Vec3 {
        self.turn * (p - hinge) + hinge + self.by * large - p
    }

    /// Each row as a share of that and what is left.
    fn parts(&self, rows: &Rows, at: &[Vec3], hinge: Vec3) -> Vec<Share> {
        rows.iter().map(|(v, d)| {
            let (d, whole) = (Vec3::from_array(d.map(f32::from)) * UNIT, self.goes(at[usize::from(*v)], hinge, 1.0));
            let k = (d.dot(whole) / whole.length_squared().max(1e-9)).clamp(0.0, 1.0);
            (*v, k, d - whole * k)
        }).collect()
    }
}

/// Where a tooth stands.
pub(crate) struct Tooth {
    /// Its middle at the gum.
    pub mid: Vec3,
    /// The way it faces, from straight ahead towards the face's left (radians).
    pub way: f32,
    /// How high it is, from its edge to the gum, and how wide.
    pub high: f32,
    pub wide: f32,
}

pub(crate) struct Face {
    /// Where each place of the skin is on the packed body: its own positions, then the further ones.
    pub base: Vec<Vec3>,
    /// The further places: three of the body's positions, and their shares.
    pub more: Vec<([usize; 3], Vec3)>,
    /// The place each corner of the drawn skin is at: the body's own, then the further ones.
    pub at: Vec<usize>,
    /// The further corners: three of the body's own, and their shares.
    split: Vec<([usize; 3], Vec3)>,
    /// The skin's triangles by corner, and the body's positions each is left out with.
    pub tris: Vec<[u32; 3]>,
    under: Vec<[u16; 4]>,
    /// Those of the head, by place.
    pub head: Vec<[usize; 3]>,
    shapes: HashMap<String, Rows>,
    jaws: HashMap<String, Jaw>,
    /// Where it turns as it opens, inside the cheeks.
    hinge: Vec3,
    pub inside: Inside,
}

fn mixed(p: &[Vec3], (on, k): &([usize; 3], Vec3)) -> Vec3 {
    p[on[0]] * k.x + p[on[1]] * k.y + p[on[2]] * k.z
}

impl Face {
    pub fn get() -> &'static Face {
        static READ: OnceLock<Face> = OnceLock::new();
        READ.get_or_init(Face::read)
    }

    fn read() -> Face {
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(FACE).read_to_end(&mut raw).expect("the packed face is whole");
        let mut at = 0;
        let mut take = |n: usize| {
            at += n;
            &raw[at - n..at]
        };
        let len = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
        let h: Header = serde_json::from_slice(take(len)).expect("the packed face's header");
        let two = |b: &[u8]| -> Vec<u16> { b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect() };
        let threes = |v: Vec<u16>| -> Vec<[usize; 3]> { v.as_chunks::<3>().0.iter().map(|t| t.map(usize::from)).collect() };
        let shares = |b: &[u8]| -> Vec<Vec3> { b.as_chunks::<3>().0.iter().map(|k| Vec3::from_array(k.map(f32::from)) / 8.0).collect() };

        let on = threes(two(take(h.places * 6)));
        let more: Vec<_> = on.into_iter().zip(shares(take(h.places * 3))).collect();
        let of = two(take(h.corners * 2));
        let on = threes(two(take(h.corners * 6)));
        let split: Vec<_> = on.into_iter().zip(shares(take(h.corners * 3))).collect();
        let quads = two(take(h.quads * 2));
        let many = take(h.quads).to_vec();
        let finer = two(take(h.triangles * 6));

        let body = Body::get();
        let skin = &body.parts[0];
        let run = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0;
        let own = run.iter().flatten().max().map_or(0, |m| *m as usize + 1);
        let mut base = body.base.clone();
        base.extend(more.iter().map(|m| mixed(&body.base, m)));
        let at_: Vec<usize> = body.verts[..own].iter().map(|v| *v as usize).chain(of.iter().map(|k| body.base.len() + *k as usize)).collect();
        let (mut tris, mut under) = (vec![], vec![]);
        let mut next = quads.iter().zip(&many).peekable();
        let mut finer = finer.as_chunks::<3>().0.iter();
        for (q, pair) in run.as_chunks::<2>().0.iter().enumerate() {
            let on = pair.map(|t| t.map(|i| body.verts[i as usize]));
            match next.next_if(|n| usize::from(*n.0) == q) {
                Some((_, n)) => {
                    let last = on[1].into_iter().find(|v| !on[0].contains(v)).unwrap_or(on[1][0]);
                    tris.extend(finer.by_ref().take(usize::from(*n)).map(|t| t.map(u32::from)));
                    under.resize(tris.len(), [on[0][0], on[0][1], on[0][2], last]);
                }
                None => {
                    tris.extend(pair);
                    under.extend(on.map(|[a, b, c]| [a, b, c, c]));
                }
            }
        }

        let m = &h.mouth;
        let places: Vec<Vec3> = two(take(m.places * 6)).as_chunks::<3>().0.iter().map(|p| Vec3::new(p[0] as f32 - 8192.0, p[1] as f32, p[2] as f32 - 8192.0) / 5000.0).collect();
        let (what, tooth) = (take(m.places).to_vec(), take(m.places).to_vec());
        let on = two(take(m.corners * 2));
        let verts = on.iter().zip(two(take(m.corners * 4)).as_chunks::<2>().0).map(|(v, uv)| (*v as usize, Vec2::from_array(uv.map(f32::from)) / 65535.0)).collect();
        let within = two(take(m.triangles * 6)).as_chunks::<3>().0.iter().map(|t| t.map(u32::from)).collect();

        let mut plane = || -> Vec<u16> {
            let (low, high) = take(h.rows * 2).split_at(h.rows);
            low.iter().zip(high).map(|(a, b)| u16::from_le_bytes([*a, *b])).collect()
        };
        let gaps = plane();
        let d = [plane(), plane(), plane()];
        let rows = |all: &[Span]| -> HashMap<String, Rows> {
            all.iter().map(|s| {
                let mut now = (0u16, [0u16; 3]);
                let rows = (s.start..s.start + s.len).map(|r| {
                    now.0 += gaps[r];
                    (0..3).for_each(|k| now.1[k] = now.1[k].wrapping_add(d[k][r]));
                    (now.0, now.1.map(|v| v as i16))
                }).collect();
                (s.name.clone(), rows)
            }).collect()
        };
        let (mut shapes, mut moved) = (rows(&h.shapes), rows(&m.shapes));
        let hinge = Vec3::from_array(h.hinge);
        let jaws = h.jaw.iter().map(|(name, [x, y, z, w, by @ ..])| {
            let mut jaw = Jaw { turn: Quat::from_xyzw(*x, *y, *z, *w).normalize(), by: Vec3::from_array(*by), skin: vec![], inside: vec![] };
            jaw.skin = jaw.parts(&shapes.remove(name).unwrap_or_default(), &base, hinge);
            jaw.inside = jaw.parts(&moved.remove(name).unwrap_or_default(), &places, hinge);
            // The lower teeth and their gum are on it.
            jaw.inside.extend((0..places.len()).filter(|v| what[*v] & 3 == 2).map(|v| (v as u16, 1.0, Vec3::ZERO)));
            (name.clone(), jaw)
        }).collect();
        let head = tris.iter().map(|t| t.map(|i| at_[i as usize])).filter(|t| t.iter().any(|v| base[*v].y > LOW)).collect();
        let teeth = h.mouth.teeth.iter().map(|t| Tooth { mid: Vec3::new(t[0], t[1], t[2]), way: t[3], high: t[4], wide: t[5] }).collect();
        Face { base, more, at: at_, split, tris, under, head, shapes, jaws, hinge, inside: Inside { places, what, tooth, teeth, verts, tris: within, shapes: moved } }
    }

    /// The skin's triangles but for those whose corners are all `hidden` (each of the body's positions).
    pub fn drawn(&self, hidden: &[bool]) -> Vec<u32> {
        self.tris.iter().zip(&self.under).filter(|(_, on)| !on.iter().all(|v| hidden[*v as usize])).flat_map(|(t, _)| *t).collect()
    }

    /// How many corners of the drawn skin are the body's own: the further ones come after them.
    pub fn own(&self) -> usize {
        self.at.len() - self.split.len()
    }

    /// The body's position a corner of the drawn skin is at, or for a further one that it is nearest to.
    #[cfg(test)]
    pub fn on_body(&self, corner: usize) -> usize {
        let at = self.at[corner];
        let Some((on, k)) = at.checked_sub(Body::get().base.len()).map(|i| &self.more[i]) else { return at };
        on[(0..3).max_by(|a, b| k[*a].total_cmp(&k[*b])).unwrap()]
    }

    /// Only the body's own corners are left of the drawn skin.
    pub fn bare(&self, prim: &mut wundur_render::gltf::Prim) {
        let own = self.own();
        prim.positions.truncate(own);
        prim.normals.iter_mut().for_each(|n| n.truncate(own));
        prim.uv0.iter_mut().for_each(|uv| uv.truncate(own));
        prim.joints.iter_mut().for_each(|b| b.truncate(own));
        prim.weights.iter_mut().for_each(|w| w.truncate(own));
    }

    /// The further corners are laid between the body's own, as those are.
    pub fn fill(&self, prim: &mut wundur_render::gltf::Prim) {
        self.bare(prim);
        let split = &self.split;
        let more: Vec<Vec3> = split.iter().map(|s| mixed(&prim.positions, s)).collect();
        prim.positions.extend(more);
        if let Some(n) = &mut prim.normals {
            let more: Vec<Vec3> = split.iter().map(|s| mixed(n, s).normalize_or(Vec3::Y)).collect();
            n.extend(more);
        }
        if let Some(uv) = &mut prim.uv0 {
            let more = self.between(uv);
            uv.extend(more);
        }
        if let (Some(bones), Some(weights)) = (&mut prim.joints, &mut prim.weights) {
            let more: Vec<_> = split.iter().map(|(on, k)| crate::wear::held_as(on.iter().zip(k.to_array()).map(|(v, k)| (bones[*v], weights[*v], k)))).collect();
            bones.extend(more.iter().map(|h| h.0));
            weights.extend(more.iter().map(|h| h.1));
        }
    }

    /// What the further corners have of something each of the body's own drawn corners has.
    pub fn between(&self, of: &[Vec2]) -> Vec<Vec2> {
        self.split.iter().map(|(on, k)| of[on[0]] * k.x + of[on[1]] * k.y + of[on[2]] * k.z).collect()
    }

    /// Where every place is when the body's positions are at `pos`.
    pub fn spread(&self, pos: &[Vec3]) -> Vec<Vec3> {
        pos.iter().copied().chain(self.more.iter().map(|m| mixed(pos, m))).collect()
    }
}

/// How the skin lies here and there on a face, for what it is on the packed one: what each
/// movement is turned and stretched by.
struct Patch {
    /// The body's positions round it, and how much each counts.
    near: Vec<(usize, f32)>,
    mid: Vec3,
    /// Two ways along it, and out of it.
    ways: [Vec3; 3],
    flat: Mat2,
    back: Mat3,
    /// Which way is out of the packed one, as [`Patch::stands`] has it, and how much that counts.
    out: Vec3,
    firm: f32,
}

impl Patch {
    /// How it lies on a face with the body's positions at `pos`: what each way along the packed one has
    /// become, and which way is out of it, as long as it is wide beside that.
    fn stands(&self, pos: &[Vec3]) -> (Mat3, Vec3) {
        let base = &Face::get().base;
        let mid = self.near.iter().map(|(v, k)| pos[*v] * *k).sum::<Vec3>();
        let (mut a, mut b, mut all) = (Vec3::ZERO, Vec3::ZERO, Mat3::ZERO);
        for (v, k) in &self.near {
            let (d, to) = (base[*v] - self.mid, (pos[*v] - mid) * *k);
            a += to * d.dot(self.ways[0]);
            b += to * d.dot(self.ways[1]);
            all += Mat3::from_cols(to * d.x, to * d.y, to * d.z);
        }
        let (a, b) = (a * self.flat.x_axis.x + b * self.flat.x_axis.y, a * self.flat.y_axis.x + b * self.flat.y_axis.y);
        let out = a.cross(b);
        (all, out.normalize_or(self.ways[2]) * out.length().sqrt())
    }
}

struct Plan {
    patches: Vec<Patch>,
    /// For each place, the patches it goes with.
    held: Vec<[(u16, f32); 5]>,
}

/// How far apart the patches are, how far each reaches, and how far they are blended (decimetres).
const APART: f32 = 0.14;
const REACH: f32 = 0.13;
const BLEND: f32 = 0.10;
/// How much a patch is held to stand out as it is wide.
const FIRM: f32 = 0.35;

impl Plan {
    fn get() -> &'static Plan {
        static MADE: OnceLock<Plan> = OnceLock::new();
        MADE.get_or_init(|| {
            let face = Face::get();
            let own = Body::get().base.len();
            let out = normals(&face.base, &face.head);
            let mut on = vec![false; own];
            face.head.iter().flatten().filter(|v| **v < own).for_each(|v| on[*v] = true);
            let skin: Vec<usize> = (0..own).filter(|v| on[*v]).collect();
            let mut moves = vec![false; face.base.len()];
            face.shapes.values().flatten().filter(|r| r.1.iter().any(|d| d.abs() > 10)).for_each(|r| moves[r.0 as usize] = true);
            face.jaws.values().flat_map(|j| &j.skin).for_each(|r| moves[r.0 as usize] = true);
            // Outside, not in the mouth or behind the eyes: seen from the head's middle it faces away.
            let outer = |v: usize| out[v].dot((face.base[v] - Vec3::new(0.0, 7.0, 0.2)).normalize()) > 0.35;
            let mut left: Vec<usize> = skin.iter().copied().filter(|v| moves[*v] && outer(*v) && face.base[*v].x > -0.01).collect();
            left.sort_by(|a, b| face.base[*b].z.total_cmp(&face.base[*a].z));
            let mut mids: Vec<(Vec3, Vec3)> = vec![];
            for v in left {
                let p = face.base[v] * Vec3::new(if face.base[v].x < 0.05 { 0.0 } else { 1.0 }, 1.0, 1.0);
                if mids.iter().all(|m| m.0.distance(p) >= APART) {
                    mids.push((p, out[v]));
                }
            }
            // The same on its other side.
            let other: Vec<_> = mids.iter().filter(|m| m.0.x > 0.0).map(|(p, n)| (*p * Vec3::new(-1.0, 1.0, 1.0), *n * Vec3::new(-1.0, 1.0, 1.0))).collect();
            mids.iter_mut().filter(|m| m.0.x == 0.0).for_each(|m| m.1 = Vec3::new(0.0, m.1.y, m.1.z).normalize());
            mids.extend(other);
            let patches = mids.iter().map(|(p, n)| {
                let mut near: Vec<(usize, f32)> = skin.iter().filter_map(|v| {
                    let d = face.base[*v].distance_squared(*p) / (REACH * REACH);
                    let k = (-d).exp() * out[*v].dot(*n).max(0.0).powi(2);
                    (k > 0.01).then_some((*v, k))
                }).collect();
                let all: f32 = near.iter().map(|n| n.1).sum();
                near.iter_mut().for_each(|n| n.1 /= all);
                let mid = near.iter().map(|(v, k)| face.base[*v] * *k).sum::<Vec3>();
                let side = n.cross(Vec3::Y).cross(*n).normalize_or(Vec3::Y);
                let ways = [side.cross(*n), side, *n];
                let ways = [ways[0].normalize(), ways[1], ways[2]];
                let (mut flat, mut wide) = (Mat2::ZERO, Mat3::ZERO);
                for (v, k) in &near {
                    let d = face.base[*v] - mid;
                    let a = Vec2::new(d.dot(ways[0]), d.dot(ways[1]));
                    flat += Mat2::from_cols(a * a.x, a * a.y) * *k;
                    wide += Mat3::from_cols(d * d.x, d * d.y, d * d.z) * *k;
                }
                let firm = FIRM * (flat.x_axis.x + flat.y_axis.y) * 0.5;
                let mut patch = Patch { near, mid, ways, flat: flat.inverse(), back: Mat3::IDENTITY, out: *n, firm };
                // Out of it as it will be told from its shape: on the packed face nothing changes.
                patch.out = patch.stands(&face.base).1;
                wide += Mat3::from_cols(patch.out * patch.out.x, patch.out * patch.out.y, patch.out * patch.out.z) * (firm / patch.out.length());
                patch.back = wide.inverse();
                patch
            }).collect();
            let held = face.base.iter().enumerate().map(|(v, p)| {
                if !moves[v] {
                    return [(0, 0.0); 5];
                }
                let mut by: Vec<(u16, f32)> = mids.iter().enumerate().map(|(i, m)| (i as u16, m.0.distance_squared(*p))).collect();
                by.sort_by(|a, b| a.1.total_cmp(&b.1));
                let first = by[0].1;
                let mut out: [(u16, f32); 5] = std::array::from_fn(|i| (by[i].0, (-(by[i].1 - first) / (BLEND * BLEND)).exp() - (-(by[5].1 - first) / (BLEND * BLEND)).exp()));
                let all: f32 = out.iter().map(|o| o.1).sum();
                out.iter_mut().for_each(|o| o.1 /= all.max(1e-9));
                out
            }).collect();
            Plan { patches, held }
        })
    }
}

/// How this face lies beside the packed one.
pub(crate) struct Like {
    ways: Vec<Mat3>,
    /// Every place on it.
    at: Vec<Vec3>,
    /// Where its jaw turns, and how large that is beside the packed one's.
    hinge: Vec3,
    large: f32,
}

impl Like {
    /// `pos`: the body's positions on it, in metres.
    pub fn of(pos: &[Vec3]) -> Like {
        let face = Face::get();
        let base = &face.base;
        // From before the ears to the corners of the mouth: the hinge lies beside that as it does on
        // the packed one.
        let ends = |p: &[Vec3]| [ears(), crate::mouth::marks(Body::get())[..2].try_into().unwrap()].map(|[a, b]: [usize; 2]| (p[a] + p[b]) * 0.5);
        let ([ear, lips], [was, to]) = (ends(pos), ends(base));
        let flat = |v: Vec3| Vec2::new(v.z, v.y);
        let (now, then, far) = (flat(lips - ear), flat(to - was), flat(face.hinge - was));
        let far = now * far.dot(then) / then.length_squared() + now.perp() * then.perp_dot(far) / then.length_squared();
        let (hinge, large) = (Vec3::new((ear.x + lips.x) * 0.5, ear.y + far.y, ear.z + far.x), now.length() / then.length());
        let ways = Plan::get().patches.iter().map(|p| {
            let (all, out) = p.stands(pos);
            let (out, n) = (out * p.firm, p.out.normalize());
            (all + Mat3::from_cols(out * n.x, out * n.y, out * n.z)) * p.back
        }).collect();
        Like { ways, at: face.spread(pos), hinge, large }
    }

    /// What a movement of a place is turned and stretched by, to metres.
    pub fn at(&self, place: usize) -> Mat3 {
        Plan::get().held[place].iter().filter(|h| h.1 > 0.0).fold(Mat3::ZERO, |m, (i, k)| m + self.ways[*i as usize] * *k)
    }
}

/// The body's positions before each ear, where the jaw hangs.
fn ears() -> [usize; 2] {
    static AT: OnceLock<[usize; 2]> = OnceLock::new();
    *AT.get_or_init(|| {
        let body = Body::get();
        let skin = &body.parts[0];
        let near = |p: Vec3| body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).min_by(|a, b| body.base[*a].distance_squared(p).total_cmp(&body.base[*b].distance_squared(p))).unwrap();
        [Vec3::new(0.61, 7.05, 0.2), Vec3::new(-0.61, 7.05, 0.2)].map(near)
    })
}

/// What a shape is made of.
fn made(name: &str) -> Option<&'static [(&'static str, f32)]> {
    ARKIT.iter().chain(&crate::mouth::VISEMES).find(|m| m.0 == name).map(|m| m.1)
}

/// The same down to what is packed. `parts`: what a ready face is made of.
fn packed(name: &str, parts: Option<&[Part]>) -> Vec<(&'static str, f32)> {
    let one = |name: &str| -> Option<Vec<(&'static str, f32)>> {
        Some(made(name)?.iter().flat_map(|(part, k)| match made(part) {
            Some(of) => of.iter().map(|(p, j)| (*p, j * k)).collect(),
            None => vec![(*part, *k)],
        }).collect())
    };
    match parts {
        Some(parts) => parts.iter().flat_map(|(part, k)| match one(part) {
            Some(of) => of.into_iter().map(|(p, j)| (p, j * k)).collect(),
            None => vec![(*part, *k)],
        }).collect(),
        None => one(name).unwrap_or_default(),
    }
}

/// The name of one of ARKit's shapes, as it is kept here.
pub(crate) fn own(name: &str) -> &'static str {
    ARKIT.iter().find(|m| m.0 == name).unwrap_or_else(|| panic!("{name} is no shape of a face")).0
}

/// Every shape a face has, in the order they are in a file.
pub fn names() -> impl Iterator<Item = &'static str> {
    [BLINK].into_iter().chain(ARKIT.iter().map(|m| m.0)).chain(crate::mouth::VISEMES.iter().map(|m| m.0)).chain(crate::moods::MOODS.iter().map(|m| m.0))
}

/// ARKit's, by name.
pub(crate) fn arkit() -> impl Iterator<Item = &'static str> {
    ARKIT.iter().map(|m| m.0)
}

/// The name of a shape as it is written here, however someone writes it.
pub fn named(name: &str) -> Option<&'static str> {
    let plain = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    let name = plain(name);
    names().find(|n| plain(n) == name || n.strip_prefix("viseme_").is_some_and(|n| plain(n) == name))
}

/// Whether a shape is one of the lids shutting.
pub(crate) fn shuts(name: &str) -> bool {
    matches!(name, BLINK | "eyeBlinkLeft" | "eyeBlinkRight")
}

/// How far each place goes in a shape, in metres, on a face that lies so. `parts`: what it is made of, if
/// it is a ready face.
pub(crate) fn moved(name: &str, parts: Option<&[Part]>, like: &Like) -> Vec<Vec3> {
    let face = Face::get();
    let (mut by, mut whole) = (vec![Vec3::ZERO; face.base.len()], vec![Vec3::ZERO; face.base.len()]);
    // A brow takes little of the lid under it along: each would else pull it off the eye. Nor does it
    // move the skin under the hair.
    let brow = |v: usize| from_the_lids(face.base[v]) * short_of_the_hair(face.base[v]);
    for (part, k) in packed(name, parts) {
        face.shapes.get(part).into_iter().flatten().for_each(|(v, d)| {
            let v = usize::from(*v);
            by[v] += Vec3::from_array(d.map(f32::from)) * UNIT * k * if part.contains("brow") { brow(v) } else { 1.0 };
        });
        let Some(jaw) = face.jaws.get(part) else { continue };
        for (v, share, d) in jaw.skin.iter().map(|(v, k, d)| (*v as usize, *k, *d)) {
            by[v] += d * k;
            whole[v] += jaw.goes(like.at[v], like.hinge, like.large) * share * k;
        }
    }
    by.iter_mut().enumerate().filter(|x| *x.1 != Vec3::ZERO).for_each(|(v, d)| *d = like.at(v) * *d);
    by.iter_mut().zip(whole).for_each(|(d, w)| *d += w);
    by
}

/// How much of a brow's movement a place takes: little at the lids' edges (on the packed body, in
/// decimetres), all of it from the brow on.
fn from_the_lids(p: Vec3) -> f32 {
    let q = Vec2::new(p.x.abs() - 0.315, p.y - 7.285);
    let out = (q / Vec2::new(0.125, 0.046)).length();
    0.3 + 0.7 * crate::hairdo::smooth(0.005, 0.06, q.length() * (1.0 - 1.0 / out.max(1.0)))
}

/// And what of it is left up the forehead: none at the hairline, where skin that is drawn forward would
/// come up through the hair.
fn short_of_the_hair(p: Vec3) -> f32 {
    let (az, el) = crate::hairdo::round(p);
    let line = crate::grown::first(az);
    crate::hairdo::smooth(line - 1.0, line - 14.0, el)
}

/// The same for the teeth, the gums and the tongue, which are at `at` in their mouth and lie there
/// as `frame` has them.
pub(crate) fn moved_inside(name: &str, parts: Option<&[Part]>, frame: &Mat3, at: &[Vec3], like: &Like) -> Vec<Vec3> {
    let face = Face::get();
    let mut by = vec![Vec3::ZERO; at.len()];
    for (part, k) in packed(name, parts) {
        face.inside.shapes.get(part).into_iter().flatten().for_each(|(v, d)| by[*v as usize] += *frame * (Vec3::from_array(d.map(f32::from)) * UNIT * k));
        let Some(jaw) = face.jaws.get(part) else { continue };
        for (v, share, d) in jaw.inside.iter().map(|(v, k, d)| (*v as usize, *k, *d)) {
            by[v] += (*frame * d + jaw.goes(at[v], like.hinge, like.large) * share) * k;
        }
    }
    by
}

/// `n` turned as `a` is turned to `b`.
fn turned(n: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let (c, d) = (a.cross(b), a.dot(b));
    n * d + c.cross(n) + c * (c.dot(n) / (1.0 + d).max(0.05))
}

/// What a mesh of places is at rest, to tell how the way its corners face changes.
pub(crate) struct Still<'a> {
    at: Vec<Vec3>,
    tris: &'a [[usize; 3]],
    was: Vec<Vec3>,
}

impl<'a> Still<'a> {
    pub fn new(at: Vec<Vec3>, tris: &'a [[usize; 3]]) -> Still<'a> {
        let was = normals(&at, tris);
        Still { at, tris, was }
    }

    /// A face's skin: `at` each place, `out` the way it faces there. The places between the body's
    /// own are put where a round face would have them, not a faceted one.
    pub fn skin(mut at: Vec<Vec3>, out: &[Vec3]) -> Still<'static> {
        const ROUND: f32 = 0.75;
        let face = Face::get();
        let own = Body::get().base.len();
        for (i, (on, k)) in face.more.iter().enumerate() {
            let p = at[own + i];
            let round = (0..3).map(|c| (p - out[on[c]] * (p - at[on[c]]).dot(out[on[c]])) * k[c]).sum::<Vec3>();
            at[own + i] = p.lerp(round, ROUND);
        }
        Still::new(at, &face.head)
    }

    /// How the way each corner faces changes when the places go `by`: `on` which place each is at,
    /// `rest` how it faces at rest.
    pub fn turned(&self, by: &[Vec3], on: impl Iterator<Item = usize>, rest: &[Vec3]) -> Vec<Vec3> {
        let to: Vec<Vec3> = self.at.iter().zip(by).map(|(p, d)| *p + *d).collect();
        let is = normals(&to, self.tris);
        on.zip(rest).map(|(v, n)| if self.was[v] == is[v] { Vec3::ZERO } else { turned(*n, self.was[v], is[v]).normalize_or(*n) - *n }).collect()
    }
}

/// How far the eyes turn when they look all the way up, down, and to a side.
const UP: f32 = 25.0f32.to_radians();
const DOWN: f32 = 30.0f32.to_radians();
const ASIDE: f32 = 32.0f32.to_radians();

/// Which eye (1 its left, -1 its right) a shape turns, and how.
pub(crate) fn looks(name: &str) -> Option<(f32, Quat)> {
    let way = name.strip_prefix("eyeLook")?;
    let (way, side) = way.strip_suffix("Left").map(|w| (w, 1.0)).or_else(|| way.strip_suffix("Right").map(|w| (w, -1.0)))?;
    Some((side, match way {
        "Up" => Quat::from_rotation_x(-UP),
        "Down" => Quat::from_rotation_x(DOWN),
        "In" => Quat::from_rotation_y(-ASIDE * side),
        "Out" => Quat::from_rotation_y(ASIDE * side),
        _ => return None,
    }))
}

/// An eyeball: its middle, and how far it reaches from there each way.
#[derive(Clone, Copy)]
pub(crate) struct Ball {
    pub mid: Vec3,
    pub wide: Vec3,
}

impl Ball {
    /// The one of `eyes`' corners on that side.
    pub fn of(eyes: &[Vec3], side: f32) -> Option<Ball> {
        let on = || eyes.iter().filter(|p| p.x * side > 0.0);
        let (lo, hi) = on().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        if lo.x > hi.x {
            return None;
        }
        let mut wide = (hi - lo) * 0.5;
        let mid = Vec3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, 0.0);
        let out = |p: &Vec3| ((p.truncate() - mid.truncate()) / wide.truncate()).length();
        // Some are open behind, and the iris stands out in front: how deep it is, and where its middle
        // is, is told from the white (a line through how far forward that is, by how round it is there).
        let edge = on().filter(|p| out(p) > 0.97).map(|p| p.z).fold(f32::MIN, f32::max);
        let white: Vec<(f32, f32)> = on().filter(|p| p.z > edge && (0.5..0.95).contains(&out(p))).map(|p| ((1.0 - out(p).powi(2)).sqrt(), p.z)).collect();
        let n = white.len().max(1) as f32;
        let (x, y) = white.iter().fold((0.0, 0.0), |(x, y), w| (x + w.0 / n, y + w.1 / n));
        let (up, across) = white.iter().fold((0.0, 0.0), |(u, a), w| (u + (w.0 - x) * (w.1 - y), a + (w.0 - x).powi(2)));
        let round = (wide.x + wide.y) * 0.5;
        wide.z = if across > 1e-3 { (up / across).clamp(0.4 * round, 1.6 * round) } else { round };
        let z = if white.is_empty() { hi.z - wide.z } else { y - wide.z * x };
        Some(Ball { mid: Vec3::new(mid.x, mid.y, z), wide })
    }

    /// Where something on it goes when it is turned: along its surface, though it is no ball.
    pub fn turned(&self, p: Vec3, by: Quat) -> Vec3 {
        self.mid + by * ((p - self.mid) / self.wide) * self.wide
    }

    /// How far out it goes that way, were it round all over: `tris` are its triangles, and the iris
    /// lies in a hollow.
    pub fn reach(&self, tris: &[Tri], way: Vec3) -> f32 {
        let (is, round) = (surface(tris, self.mid, way), 1.0 / (way / self.wide).length().max(1e-6));
        if is > 0.0 { is.max(round.min(is * 1.18)) } else { round }
    }
}

/// Lids that go `by` stay off the eyeballs: each place on them is, all the way, no nearer to one than it
/// is at rest, and also as the eyes shut from there. `at`: every place, `blink`: how far each goes in a
/// whole blink, and how much of that each eye's have in `by`, `eyes`: the eyeballs' triangles, their
/// left's and right's, `turn`: which of them turns meanwhile, and how.
pub(crate) fn off_the_eyes(at: &[Vec3], by: &mut [Vec3], (blink, shut): (&[Vec3], [f32; 2]), eyes: &[Vec<Tri>; 2], balls: &[Option<Ball>; 2], turn: Option<(f32, Quat)>) {
    /// How far off the eye skin stays (metres), if it is: several shapes at once may each take it nearer.
    const CLEAR: f32 = 0.0015;
    /// And with the lids shut on top of it, which lie close.
    const SHUT: f32 = 0.0008;
    const WAY: [f32; 4] = [0.25, 0.5, 0.75, 1.0];
    let base = &Face::get().base;
    // Where the iris lay in its hollow the white comes, which is rounder.
    let turns = turn.map(|(side, to)| {
        let k = usize::from(side < 0.0);
        (k, WAY.map(|t| balls[k].as_ref().map_or_else(|| eyes[k].clone(), |b| { let by = Quat::IDENTITY.slerp(to, t); eyes[k].iter().map(|x| x.map(|p| b.turned(p, by))).collect() })))
    });
    for (v, by) in by.iter_mut().enumerate().filter(|x| turns.is_some() || x.1.length_squared() > 1e-9) {
        let p = base[v];
        if p.y < 6.9 || p.y > 7.7 || p.z < 0.9 {
            continue;
        }
        let k = usize::from(at[v].x < 0.0);
        let Some(ball) = &balls[k] else { continue };
        let far = ((at[v] - ball.mid) / ball.wide).length();
        if at[v].z < ball.mid.z || far > 1.5 {
            continue;
        }
        let turned = turns.as_ref().filter(|t| t.0 == k).map(|t| &t.1);
        if turned.is_none() && by.length_squared() <= 1e-9 {
            continue;
        }
        let off = |q: Vec3, eye: &[Tri]| { let d = q - ball.mid; d.length() - surface(eye, ball.mid, d.normalize_or(Vec3::Z)) };
        // What is in it already, behind a lid's edge, goes no deeper.
        let was = off(at[v], &eyes[k]);
        let out = |q: Vec3| (q - ball.mid).normalize_or(Vec3::Z);
        let more = WAY.iter().enumerate().map(|(i, t)| (was.min(CLEAR) - off(at[v] + *by * *t, turned.map_or(&eyes[k], |x| &x[i]))) / t).fold(0.0, f32::max);
        *by += out(at[v] + *by) * more;
        // The lids go the rest of their way.
        let left = blink[v] * (1.0 - shut[k]).max(0.0);
        if left.length_squared() > 1e-9 {
            for t in [0.5, 1.0] {
                let to = at[v] + *by + left * t;
                *by += out(to) * (was.min(SHUT) - off(to, turned.map_or(&eyes[k], |x| &x[3]))).max(0.0);
            }
        }
    }
}

/// The place on a triangle nearest to `p`, as shares of its corners, and how far that is.
fn nearest(p: Vec3, [a, b, c]: Tri) -> (Vec3, f32) {
    let n = (b - a).cross(c - a);
    let area = n.length_squared().max(1e-18);
    let k = Vec3::new((b - p).cross(c - p).dot(n), (c - p).cross(a - p).dot(n), (a - p).cross(b - p).dot(n)) / area;
    if k.min_element() >= 0.0 {
        return (k, p.distance(a * k.x + b * k.y + c * k.z));
    }
    let side = |a: Vec3, b: Vec3| ((p - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
    let (x, y, z) = (side(a, b), side(b, c), side(c, a));
    [Vec3::new(1.0 - x, x, 0.0), Vec3::new(0.0, 1.0 - y, y), Vec3::new(z, 0.0, 1.0 - z)].map(|k| (k, p.distance(a * k.x + b * k.y + c * k.z))).into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

/// What each of some things on the packed face goes with: three places and their shares; nothing
/// for what is further than `far` from any skin that moves (decimetres).
pub(crate) fn beside(points: &[Vec3], far: f32) -> Vec<Option<([usize; 3], Vec3)>> {
    /// The triangles that move, by where they are.
    struct Near {
        tris: Vec<[usize; 3]>,
        cells: HashMap<[i32; 3], Vec<u32>>,
    }
    const CELL: f32 = 0.12;
    static NEAR: OnceLock<Near> = OnceLock::new();
    let face = Face::get();
    let cell = |p: Vec3| [p.x, p.y, p.z].map(|v| (v / CELL).floor() as i32);
    let near = NEAR.get_or_init(|| {
        let held = &Plan::get().held;
        let tris: Vec<[usize; 3]> = face.head.iter().filter(|t| t.iter().any(|v| held[*v][0].1 > 0.0)).copied().collect();
        let mut cells = HashMap::<_, Vec<u32>>::new();
        for (i, t) in tris.iter().enumerate() {
            let at = t.map(|v| face.base[v]);
            let (lo, hi) = (cell(at[0].min(at[1]).min(at[2])), cell(at[0].max(at[1]).max(at[2])));
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        cells.entry([x, y, z]).or_default().push(i as u32);
                    }
                }
            }
        }
        Near { tris, cells }
    });
    let one = |p: &Vec3| {
        let (c, wide) = (cell(*p), (far / CELL).ceil() as i32);
        let mut best = (far, None);
        for ring in 0..=wide {
            // Nothing further out is nearer than this.
            if best.1.is_some() && best.0 < (ring - 1) as f32 * CELL {
                break;
            }
            for x in -ring..=ring {
                for y in -ring..=ring {
                    for z in -ring..=ring {
                        if x.abs().max(y.abs()).max(z.abs()) != ring {
                            continue;
                        }
                        for i in near.cells.get(&[c[0] + x, c[1] + y, c[2] + z]).into_iter().flatten() {
                            let t = near.tris[*i as usize];
                            let (k, d) = nearest(*p, t.map(|v| face.base[v]));
                            if d < best.0 {
                                best = (d, Some((t, k)));
                            }
                        }
                    }
                }
            }
        }
        best.1
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = points.chunks(points.len().div_ceil(8).max(1)).map(|c| s.spawn(|| c.iter().map(one).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

/// The mouth has room for the teeth and the gums: its lining goes out round them. `pos`: the body's
/// positions in metres.
pub(crate) fn make_room(pos: &mut [Vec3]) {
    let like = Like::of(pos);
    for (v, d) in &Face::get().shapes["mouth_room"] {
        pos[*v as usize] += like.at(*v as usize) * Vec3::from_array(d.map(f32::from)) * UNIT;
    }
}

/// In how many places it is seen how far the lips are apart, from the middle of the mouth to a corner,
/// and how far those are from each other: a gap can be between any two of the lips' own.
const ACROSS: usize = 51;
const STEP: f32 = 0.02;

/// How far a mouth's lips are apart (metres) at each [`STEP`] on their left and on their right, as
/// seen from before it, from above and from below. `tris`: the skin round it, `ends`: its corners, `mid`:
/// where the lips meet in the middle.
fn apart(tris: &[Tri], ends: [Vec3; 2], mid: Vec3) -> [Vec<f32>; 2] {
    let wide = (ends[0].x - ends[1].x) * 0.5;
    ends.map(|end| {
        // Where the skin is in each column, from the side.
        let mut columns: Vec<Vec<[Vec2; 2]>> = vec![vec![]; ACROSS];
        for t in tris {
            let at = t.map(|p| (p.x - mid.x) * (end.x - mid.x).signum() / (wide * STEP));
            let (from, to) = (at.iter().copied().fold(f32::MAX, f32::min).max(0.0), at.iter().copied().fold(f32::MIN, f32::max));
            for (i, column) in columns.iter_mut().enumerate().skip(from.floor() as usize).take_while(|c| c.0 as f32 <= to) {
                let x = i as f32;
                let cut: Vec<Vec2> = (0..3).map(|k| (k, (k + 1) % 3)).filter(|(a, b)| (at[*a] < x) != (at[*b] < x)).map(|(a, b)| { let p = t[a].lerp(t[b], (x - at[a]) / (at[b] - at[a])); Vec2::new(p.z, p.y) }).collect();
                column.extend(<[Vec2; 2]>::try_from(cut));
            }
        }
        columns.iter().enumerate().map(|(i, cuts)| {
            let line = mid.y + (end.y - mid.y) * (i as f32 * STEP).powi(2);
            // Only the lips themselves, not what is behind them.
            let front = cuts.iter().flatten().filter(|p| (p.y - line).abs() < 0.25 * wide).map(|p| p.x).fold(f32::MIN, f32::max) - 0.35 * wide;
            [-0.3f32, 0.0, 0.3].map(|down| {
                let mut covered: Vec<(f32, f32)> = cuts.iter().filter_map(|[a, b]| {
                    let clip = |a: Vec2, b: Vec2| if a.x < front { a.lerp(b, (front - a.x) / (b.x - a.x)) } else { a };
                    (a.x.max(b.x) > front).then(|| [clip(*a, *b), clip(*b, *a)].map(|p| p.y - (p.x - front) * down)).map(|[a, b]| (a.min(b), a.max(b)))
                }).collect();
                covered.sort_by(|a, b| a.0.total_cmp(&b.0));
                // Above and below them are folds, which are no opening.
                let near = |y: f32| (y - line).abs() < 0.28 * wide;
                let mut to = covered.first().map_or(0.0, |c| c.1);
                covered.iter().map(|(lo, hi)| { let gap = if near(*lo) && near(to) { lo - to } else { 0.0 }; to = to.max(*hi); gap }).fold(0.0, f32::max)
            }).into_iter().fold(0.0, f32::max)
        }).collect()
    })
}

/// Lips that rest a little apart on this face come together: behind them teeth would show as a
/// line. `pos`: the body's positions in metres.
pub(crate) fn seal(pos: &mut [Vec3]) {
    /// How much of it the lower lip does.
    const LOWER: f32 = 0.6;
    /// As far across the mouth as two of a lip's own places are from each other: both have to do with
    /// a gap between them.
    const BESIDE: f32 = 0.1;
    struct Lips {
        tris: Vec<[usize; 3]>,
        /// The body's positions that move, and how much of what is missing there each goes: up for the
        /// lower lip.
        of: Vec<(usize, f32)>,
    }
    static LIPS: OnceLock<Lips> = OnceLock::new();
    let lips = LIPS.get_or_init(|| {
        let face = Face::get();
        let body = Body::get();
        let skin = &body.parts[0];
        let near = |v: &usize| { let p = body.base[*v]; p.x.abs() < 0.45 && (6.3..6.84).contains(&p.y) && p.z > 1.0 };
        let tris: Vec<[usize; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().any(near)).collect();
        // Packed as a thousand for all of the lower lip and minus a thousand for the upper one.
        let of = face.shapes["mouth_seal"].iter().map(|(v, d)| {
            let k = d[1] as f32 / 1000.0;
            (usize::from(*v), k * if k > 0.0 { LOWER } else { 1.0 - LOWER })
        }).collect();
        Lips { tris, of }
    });
    let [a, b, ..] = crate::mouth::marks(Body::get());
    for _ in 0..8 {
        let tris: Vec<Tri> = lips.tris.iter().map(|t| t.map(|v| pos[v])).collect();
        let (ends, mid) = ([pos[a], pos[b]], pos[493]);
        let wide = (ends[0].x - ends[1].x) * 0.5;
        let gaps = apart(&tris, ends, mid).map(|side| side.into_iter().map(|g| g.min(0.24 * wide)).collect::<Vec<_>>());
        if gaps.iter().flatten().all(|g| *g < 2e-5) {
            return;
        }
        for (v, k) in &lips.of {
            let across = (pos[*v].x - mid.x) / wide;
            let gap = gaps[usize::from(across < 0.0)].iter().enumerate().map(|(i, g)| g * (1.0 - (across.abs() - i as f32 * STEP).abs() / BESIDE)).fold(0.0, f32::max);
            pos[*v].y += (gap + if gap > 0.0 { 0.0001 } else { 0.0 }) * k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The finer skin is the same surface: as large, the same way round, and with no gaps.
    #[test]
    fn the_finer_skin_covers_the_same() {
        let (face, body) = (Face::get(), Body::get());
        let skin = &body.parts[0];
        let area = |t: [Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]);
        let coarse: Vec3 = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| area(t.map(|i| body.base[body.verts[i as usize] as usize]))).map(|n| Vec3::splat(n.length())).sum();
        let finer: Vec3 = face.tris.iter().map(|t| area(t.map(|i| face.base[face.at[i as usize]]))).map(|n| Vec3::splat(n.length())).sum();
        assert!(face.tris.len() > skin.len / 3 + 5000 && (coarse.x / finer.x - 1.0).abs() < 1e-3, "{} {coarse} {finer}", face.tris.len());
        // Every side of a triangle that isn't shared by another, on the finer and the body's own.
        let open = |tris: &[[usize; 3]]| {
            let mut sides = HashMap::<(usize, usize), i32>::new();
            tris.iter().for_each(|t| (0..3).for_each(|k| { let (a, b) = (t[k], t[(k + 1) % 3]); *sides.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 }; }));
            sides.values().filter(|n| **n != 0).count()
        };
        let own: Vec<[usize; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).collect();
        let all: Vec<[usize; 3]> = face.tris.iter().map(|t| t.map(|i| face.at[i as usize])).collect();
        assert!(open(&all) == open(&own), "{} {}", open(&all), open(&own));
    }

    /// Skin drawn forward under hair would come up through it.
    #[test]
    fn brows_leave_the_skin_under_the_hair() {
        let face = Face::get();
        let like = Like::of(&Body::get().base.iter().map(|p| *p * 0.1).collect::<Vec<_>>());
        let under = |p: Vec3| { let (az, el) = crate::hairdo::round(p); az.abs() < 90.0 && el > crate::grown::first(az) };
        for name in ["browDownLeft", "browDownRight", "browInnerUp", "browOuterUpLeft", "Angry"] {
            let by = moved(name, crate::moods::Faces::default().parts(name), &like);
            let most = by.iter().zip(&face.base).filter(|x| under(*x.1)).map(|x| x.0.length()).fold(0.0, f32::max);
            assert!(most < 1e-4, "{name}: {most}");
            assert!(by.iter().any(|d| d.length() > 0.002), "{name}");
        }
    }

    /// Every shape there is a name for moves something, and is found however it is written.
    #[test]
    fn every_name_has_a_shape() {
        let like = Like::of(&Body::get().base.iter().map(|p| *p * 0.1).collect::<Vec<_>>());
        let within: Vec<Vec3> = Face::get().inside.places.iter().map(|p| *p * 0.1).collect();
        let ready = crate::moods::Faces::default();
        for n in names().filter(|n| !shuts(n)) {
            let most = moved(n, ready.parts(n), &like).iter().map(|d| d.length()).fold(0.0, f32::max);
            let inside = moved_inside(n, ready.parts(n), &Mat3::from_diagonal(Vec3::splat(0.1)), &within, &like).iter().map(|d| d.length()).fold(0.0, f32::max);
            assert!((0.001..0.06).contains(&most) || inside > 0.01, "{n}: {most} {inside}");
        }
        assert!(named("mouth_smile_left") == Some("mouthSmileLeft") && named("AA") == Some("viseme_aa") && named("blink") == Some(BLINK) && named("grin") == Some("Grin") && named("frill").is_none());
        assert!(names().count() == 1 + 52 + 14 + crate::moods::MOODS.len());
    }

    /// On the face the shapes were made on a movement is as it was, and on one twice as large, twice
    /// that.
    #[test]
    fn movements_go_with_the_face() {
        let body = Body::get();
        for large in [0.1f32, 0.2] {
            let like = Like::of(&body.base.iter().map(|p| *p * large).collect::<Vec<_>>());
            for (v, _) in Face::get().shapes["smile_l"].iter().step_by(50) {
                let m = like.at(*v as usize);
                assert!((m.x_axis - Vec3::X * large).length() < 0.01 * large && (m.y_axis - Vec3::Y * large).length() < 0.01 * large, "{v} {m}");
            }
        }
    }
}
