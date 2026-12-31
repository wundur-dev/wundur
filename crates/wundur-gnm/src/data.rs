//! Reading the packed GNM body (`data/gnm.bin`, made by `tools/pack.py`).
//!
//! zlib over: a JSON header (u32 length first); where its points are, standing as Wundur's own body
//! does (3 f32, metres): the skin's, then the teeth, gums and tongue, then the middle of each eye;
//! the drawn skin's corners (point u16) and their places in our skin's picture (2 u16); its
//! triangles (u32); the mouth's triangles (points, u16) and what each point there is (u8); for each
//! of the skin's points which three of our body's positions it lies between (u16) and their shares
//! (u16); how many of its points each of our positions follows (u8), which (u16), how far (f32), and
//! what is left over (3 f32); then the shapes' rows as byte planes: index gaps (u16) and x, y, z
//! (i16, hundredths of a millimetre), each as it differs from the row before.

use std::collections::HashMap;
use std::io::Read;
use std::ops::Range;
use std::sync::OnceLock;

use serde::Deserialize;
use wundur_render::glam::{Vec2, Vec3};

use crate::light::ease;

static GNM: &[u8] = include_bytes!("../data/gnm.bin");

/// The shapes' unit in metres.
const UNIT: f32 = 1e-5;
/// How many of the numbers that say who somebody is are their bones'.
pub const BONES: usize = 61;

/// Between the lips of the usual person, at the front (metres).
const BETWEEN_LIPS: Vec3 = Vec3::new(0.0, 1.5335, 0.145);

/// The red of our picture's lips ends before GNM's lips do, which bend into the skin round them a step further out. By
/// how many steps it is from a mouth's inside, how much of what is a step further in each place shows.
const REDDER: [f32; 9] = [0.0, 0.0, 0.0, 0.6, 0.95, 0.85, 0.6, 0.35, 0.15];

#[derive(Deserialize)]
struct Header {
    points: usize,
    skin: usize,
    corners: usize,
    triangles: usize,
    mouth: usize,
    ours: usize,
    shares: usize,
    rows: usize,
    shapes: Vec<Span>,
    order: Vec<String>,
    mix: Vec<f32>,
}

#[derive(Deserialize)]
struct Span {
    name: String,
    start: usize,
    len: usize,
}

/// What a point in the mouth is.
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Tooth,
    Gum,
    Tongue,
}

type Row = (u16, Vec3);

pub struct Gnm {
    pub points: Vec<Vec3>,
    /// How many of them are the skin's: the first.
    pub skin: usize,
    /// The skin's drawn corners: a point, and where in the picture.
    pub corners: Vec<u16>,
    pub uv: Vec<Vec2>,
    pub triangles: Vec<u32>,
    pub mouth: Vec<[u16; 3]>,
    pub parts: Vec<Part>,
    /// Where on our body each of the skin's points is.
    pub on: Vec<([u16; 3], Vec3)>,
    /// Which points each of our positions follows, and what is left over.
    follows: Vec<(Range<usize>, Vec3)>,
    shares: Vec<(u16, f32)>,
    shapes: HashMap<String, Vec<Row>>,
    /// The shapes after the bones', in the order of a person's numbers.
    pub order: Vec<String>,
    bones: Vec<String>,
    mix: Vec<f32>,
    inside: Vec<bool>,
    /// Which points of the skin are next to which.
    pub beside: Vec<Vec<u16>>,
    /// How many steps each point of the skin is from what is inside, up to 9.
    pub from_inside: Vec<u8>,
}

/// Lay the picture on the lips as far out as those go ([`REDDER`]). `of` says of a corner where it is, and how many
/// steps from a mouth's inside.
fn redden_lips(uv: &mut [Vec2], triangles: &[u32], of: impl Fn(usize) -> (Vec3, u8)) {
    let mut further_in: HashMap<usize, (Vec2, f32)> = HashMap::new();
    for t in triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| c as usize)) {
        for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)].map(|(a, b)| (t[a], t[b])) {
            let ((at, steps), (_, other)) = (of(a), of(b));
            if other + 1 == steps && REDDER.get(steps as usize).is_some_and(|k| *k > 0.0) && at.distance(BETWEEN_LIPS) < 0.045 {
                let sum = further_in.entry(a).or_default();
                *sum = (sum.0 + uv[b], sum.1 + 1.0);
            }
        }
    }
    for (c, (sum, n)) in further_in {
        let (at, steps) = of(c);
        // Less and less of it towards the corners: there the red comes to a point.
        uv[c] = uv[c].lerp(sum / n, REDDER[steps as usize] * ease(at.x.abs(), 0.02, 0.008));
    }
}

impl Gnm {
    /// Read once.
    pub fn get() -> &'static Gnm {
        static READ: OnceLock<Gnm> = OnceLock::new();
        READ.get_or_init(Gnm::read)
    }

    fn read() -> Gnm {
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(GNM).read_to_end(&mut raw).expect("the packed body is whole");
        let mut at = 0;
        let mut take = |n: usize| {
            at += n;
            &raw[at - n..at]
        };
        let len = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
        let h: Header = serde_json::from_slice(take(len)).expect("the packed body's header");
        let floats = |b: &[u8]| -> Vec<f32> { b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect() };
        let shorts = |b: &[u8]| -> Vec<u16> { b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect() };
        let threes = |v: Vec<f32>| -> Vec<Vec3> { v.as_chunks::<3>().0.iter().map(|p| Vec3::from_array(*p)).collect() };
        let points = threes(floats(take(h.points * 12)));
        let corners = shorts(take(h.corners * 2));
        let uv: Vec<Vec2> = shorts(take(h.corners * 4)).as_chunks::<2>().0.iter().map(|p| Vec2::new(p[0] as f32, p[1] as f32) / 65535.0).collect();
        let triangles: Vec<u32> = take(h.triangles * 12).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        let mouth = shorts(take(h.mouth * 6)).as_chunks::<3>().0.to_vec();
        let parts = take(h.points - h.skin - 2).iter().map(|k| [Part::Tooth, Part::Gum, Part::Tongue][*k as usize]).collect();
        let near = shorts(take(h.skin * 6));
        let shares = shorts(take(h.skin * 6));
        let on = near.as_chunks::<3>().0.iter().zip(shares.as_chunks::<3>().0).map(|(v, s)| (*v, Vec3::from_array(s.map(|s| s as f32 / 65535.0)))).collect();
        let many = take(h.ours).to_vec();
        let which = shorts(take(h.shares * 2));
        let far = floats(take(h.shares * 4));
        let left = threes(floats(take(h.ours * 12)));
        let mut from = 0;
        let follows = many.iter().zip(left).map(|(n, left)| {
            from += *n as usize;
            (from - *n as usize..from, left)
        }).collect();
        let mut plane = || -> Vec<[u8; 2]> {
            let (low, high) = take(h.rows * 2).split_at(h.rows);
            low.iter().zip(high).map(|(a, b)| [*a, *b]).collect()
        };
        let gaps = plane();
        let d = [plane(), plane(), plane()];
        let read = |s: &Span| -> Vec<Row> {
            let (mut i, mut v) = (0u16, [0i16; 3]);
            (s.start..s.start + s.len)
                .map(|r| {
                    i += u16::from_le_bytes(gaps[r]);
                    v = [0, 1, 2].map(|k| v[k].wrapping_add(i16::from_le_bytes(d[k][r])));
                    (i, Vec3::from_array(v.map(f32::from)) * UNIT)
                })
                .collect()
        };
        let bones = h.shapes[..BONES].iter().map(|s| s.name.clone()).collect();
        let shapes = h.shapes.iter().map(|s| (s.name.clone(), read(s))).collect();
        let mut inside = vec![false; h.skin];
        // Where our picture's head half keeps the mouth's inside and the sockets (`wundur-human`'s `sheet`).
        corners.iter().zip(&uv).filter(|(_, uv)| uv.x > 0.5 && uv.y > 0.89).for_each(|(p, _)| inside[*p as usize] = true);
        let mut beside = vec![vec![]; h.skin];
        for t in triangles.as_chunks::<3>().0 {
            let t = t.map(|c| corners[c as usize]);
            for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)] {
                let of: &mut Vec<u16> = &mut beside[t[a] as usize];
                if !of.contains(&t[b]) {
                    of.push(t[b]);
                }
            }
        }
        let mut from_inside: Vec<u8> = inside.iter().map(|i| if *i { 0 } else { 9 }).collect();
        for step in 1..9 {
            for i in 0..h.skin {
                if from_inside[i] == 9 && beside[i].iter().any(|b| from_inside[*b as usize] == step - 1) {
                    from_inside[i] = step;
                }
            }
        }
        let mut uv = uv;
        redden_lips(&mut uv, &triangles, |c| (points[corners[c] as usize], from_inside[corners[c] as usize]));
        Gnm { inside, beside, from_inside, points, skin: h.skin, corners, uv, triangles, mouth, parts, on, follows, shares: which.into_iter().zip(far).collect(), shapes, order: h.order, bones, mix: h.mix }
    }

    /// How many numbers say who somebody is: each 0 for the average, and 1 for one in six.
    pub fn numbers(&self) -> usize {
        BONES + self.order.len()
    }

    /// Whether this number is the face's own.
    pub fn is_face(&self, number: usize) -> bool {
        number.checked_sub(BONES).is_some_and(|i| self.order[i].starts_with("face"))
    }

    /// How far one of the numbers after the bones' moves which points.
    pub fn number(&self, number: usize) -> &[Row] {
        &self.shapes[&self.order[number - BONES]]
    }

    /// Where the points of somebody with these numbers are.
    pub fn person(&self, who: &[f32]) -> Vec<Vec3> {
        // The lengths of bones go together: each of the first numbers changes many.
        let length = |b: usize| (0..BONES).map(|k| who[k] * self.mix[k * BONES + b]).sum::<f32>();
        let mut all: Vec<(&[Row], f32)> = (0..BONES).map(|b| (&self.shapes[&self.bones[b]][..], length(b))).collect();
        all.extend(self.order.iter().zip(&who[BONES..]).map(|(n, w)| (&self.shapes[n][..], *w)));
        all.retain(|x| x.1.abs() > 1e-5);
        let mut out = self.points.clone();
        // A few at a time on each core, then all of them together.
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
        let parts: Vec<Vec<Vec3>> = std::thread::scope(|s| {
            let runs: Vec<_> = all.chunks(all.len().div_ceil(cores).max(1)).map(|run| s.spawn(move || {
                let mut sum = vec![Vec3::ZERO; self.points.len()];
                for (rows, w) in run {
                    rows.iter().for_each(|(i, d)| sum[*i as usize] += *d * *w);
                }
                sum
            })).collect();
            runs.into_iter().map(|t| t.join().unwrap()).collect()
        });
        parts.iter().for_each(|p| out.iter_mut().zip(p).for_each(|(o, d)| *o += *d));
        out
    }

    /// How far a named expression moves which points.
    pub fn expression(&self, name: &str) -> Option<&[Row]> {
        self.shapes.get(&format!("x_{name}")).map(|r| &r[..])
    }

    /// Whether one of our positions is on its skin, and not somewhere inside.
    pub fn lies_on_it(&self, ours: usize) -> bool {
        self.follows[ours].0.len() <= 3
    }

    /// Which of the mouth's points are the lower jaw's (its teeth, their gum and the tongue), and
    /// which the upper's.
    pub fn jaws(&self) -> [Range<usize>; 2] {
        // The tongue lies between them.
        let upper = self.parts.iter().rposition(|p| *p == Part::Tongue).map_or(0, |i| i + 1);
        [0..upper, upper..self.parts.len()]
    }

    /// Where the lips meet in the middle: a point of the upper one, and one of the lower, which goes down with the jaw.
    pub fn lips(&self) -> [usize; 2] {
        let falls = |p: usize| self.expression("jaw_drop").into_iter().flatten().any(|(i, by)| usize::from(*i) == p && by.y < -0.01);
        let from = |p: &usize| self.points[*p].distance(BETWEEN_LIPS);
        [false, true].map(|lower| (0..self.skin).filter(|p| self.from_inside[*p] == 1 && from(p) < 0.01 && falls(*p) == lower).min_by(|a, b| from(a).total_cmp(&from(b))).expect("it has two lips"))
    }

    /// Whether a point of the skin is in the mouth, or behind the eyes: in the red of the picture.
    pub fn is_inside(&self, point: usize) -> bool {
        self.inside[point]
    }

    /// Our own body's positions as the points of somebody have them.
    pub fn ours(&self, points: &[Vec3]) -> Vec<Vec3> {
        self.follows.iter().map(|(r, left)| self.shares[r.clone()].iter().map(|(i, k)| points[*i as usize] * *k).sum::<Vec3>() + *left).collect()
    }
}
