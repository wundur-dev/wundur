//! Our skin's picture is in pieces, and GNM's skin isn't cut where they end: its triangles go on a little past their
//! edges, where the picture has nothing of use, and a line was seen there. So there it gets what our skin has at that
//! place, which is on the piece beside it.

use std::collections::HashMap;
use std::sync::OnceLock;

use wundur_human::data::Body;
use wundur_render::glam::{IVec3, Vec2, Vec3};

use crate::data::Gnm;
use crate::line::nearest;

/// How far the pictures go on past what is seen, as a share of how high they are: from further off, what is beside a
/// place shows in it.
const PAST: f32 = 0.006;

/// How far off our skin a place of GNM's may be (decimetres).
const OFF: f32 = 0.05;

/// The parts of a pixel that places on a picture are kept in.
const PARTS: f32 = 8.0;

/// A pixel beside our pieces: which it is, where on the picture it has its colour from, and how the ways of a relief
/// lie here that are right and up there (a turn: its cosine and its sine, of 127).
#[derive(Clone, Copy)]
struct Pixel {
    at: u32,
    from: [u16; 2],
    turn: [i8; 2],
}

/// Which way a triangle's picture goes to the right, and up, on what it is on.
pub(crate) fn ways(at: [Vec3; 3], faces: Vec3, uv: [Vec2; 3]) -> [Vec3; 2] {
    let ([p, q], [a, b]) = ([at[1] - at[0], at[2] - at[0]], [uv[1] - uv[0], uv[2] - uv[0]]);
    let det = a.perp_dot(b);
    let right = ((p * b.y - q * a.y) * det.signum()).reject_from(faces).normalize_or(Vec3::X);
    let down = (q * a.x - p * b.x) * det.signum();
    let up = faces.cross(right);
    [right, if up.dot(down) > 0.0 { -up } else { up }]
}

/// Each pixel of a picture so large whose middle is on a triangle or so far `past` its edges, and how much of each corner
/// is there.
fn each(p: [Vec2; 3], past: f32, [wide, high]: [usize; 2], mut to: impl FnMut(usize, Vec3)) {
    let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
    if area.abs() < 1e-6 {
        return;
    }
    let long = Vec3::from([p[1].distance(p[2]), p[2].distance(p[0]), p[0].distance(p[1])]);
    let (low, up) = ((p[0].min(p[1]).min(p[2]) - past).max(Vec2::ZERO), p[0].max(p[1]).max(p[2]) + past);
    for y in low.y as usize..=(up.y as usize).min(high - 1) {
        for x in low.x as usize..=(up.x as usize).min(wide - 1) {
            let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let k = Vec3::from([0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area));
            // (How far inside each side it is, in pixels.)
            if (k * area.abs() / long).min_element() >= -past {
                to(y * wide + x, k);
            }
        }
    }
}

/// Our skin, but for the inside of the mouth and what is behind the lids: by the cubes of space its triangles are in.
struct Ours {
    of: Vec<([Vec3; 3], [Vec2; 3])>,
    at: HashMap<IVec3, Vec<u32>>,
}

impl Ours {
    const WIDE: f32 = 0.2;

    fn new(of: Vec<([Vec3; 3], [Vec2; 3])>) -> Ours {
        let mut at: HashMap<IVec3, Vec<u32>> = HashMap::new();
        for (i, ([a, b, c], _)) in of.iter().enumerate() {
            Ours::cubes(a.min(*b).min(*c), a.max(*b).max(*c)).for_each(|x| at.entry(x).or_default().push(i as u32));
        }
        Ours { of, at }
    }

    fn cubes(low: Vec3, high: Vec3) -> impl Iterator<Item = IVec3> {
        let [low, high] = [low, high].map(|p| (p / Ours::WIDE).floor().as_ivec3());
        (low.x..=high.x).flat_map(move |x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| IVec3::new(x, y, z))))
    }

    /// The triangle nearest to a place, and how much of each of its corners is there.
    fn near(&self, p: Vec3) -> Option<(usize, Vec3)> {
        let far = |(i, k): &(usize, Vec3)| { let [a, b, c] = self.of[*i].0; (a * k.x + b * k.y + c * k.z).distance_squared(p) };
        let all = Ours::cubes(p - OFF, p + OFF).filter_map(|x| self.at.get(&x)).flatten().map(|i| *i as usize);
        all.map(|i| (i, nearest(p, self.of[i].0))).min_by(|a, b| far(a).total_cmp(&far(b))).filter(|n| far(n) < OFF * OFF)
    }
}

/// The pixels to fill, for pictures so high.
fn find(high: usize) -> Vec<Pixel> {
    let (gnm, body) = (Gnm::get(), Body::get());
    let (wide, size) = (2 * high, Vec2::new(2.0, 1.0) * high as f32);
    let faces = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a).normalize_or(Vec3::Y);

    let uv = wundur_human::skin_uv();
    let run = &body.parts[0];
    let ours: Vec<([Vec3; 3], [Vec2; 3])> = body.indices[run.start..run.start + run.len].as_chunks::<3>().0.iter()
        .map(|t| (t.map(|i| body.base[body.verts[i as usize] as usize]), t.map(|i| uv[i as usize] * size))).collect();
    // What is on a piece.
    let mut on = vec![false; wide * high];
    ours.iter().for_each(|(_, uv)| each(*uv, 0.0, [wide, high], |i, _| on[i] = true));
    // What is beside all of them: not the holes for the eyes and the mouth.
    let mut beside = vec![false; wide * high];
    let mut next = vec![wide * high - 1];
    while let Some(i) = next.pop() {
        if !on[i] && !std::mem::replace(&mut beside[i], true) {
            let (x, y) = (i % wide, i / wide);
            next.extend([(x > 0, i.wrapping_sub(1)), (x + 1 < wide, i + 1), (y > 0, i.wrapping_sub(wide)), (y + 1 < high, i + wide)].iter().filter(|n| n.0).map(|n| n.1));
        }
    }
    let inner = |uv: &[Vec2; 3]| uv.iter().all(|p| p.x > 0.5 * size.x && p.y > 0.89 * size.y);
    let ours = Ours::new(ours.into_iter().filter(|(_, uv)| !inner(uv)).collect());

    // Where all of the four pixels round a place are on a piece, as near to it as can be.
    let whole = |p: Vec2| {
        let good = |p: Vec2| { let q = (p - 0.5).max(Vec2::ZERO); [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|(x, y)| on[(q.y as usize + y).min(high - 1) * wide + (q.x as usize + x).min(wide - 1)]) };
        let round = (0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0));
        [0.0, 0.5, 1.0, 1.5, 2.0].into_iter().flat_map(|far| round.clone().map(move |way| p + way * far)).find(|p| good(*p)).unwrap_or(p)
    };
    // What GNM's skin has beside our pieces: for each pixel the triangle that it is on, or nearest to.
    let on_ours: Vec<Vec3> = gnm.on.iter().map(|(v, k)| v.iter().zip(k.to_array()).map(|(v, k)| body.base[*v as usize] * k).sum()).collect();
    let mut found: HashMap<usize, (f32, [Vec3; 3], [Vec2; 3], Vec3)> = HashMap::new();
    for t in gnm.triangles.as_chunks::<3>().0 {
        let v = t.map(|c| gnm.corners[c as usize] as usize);
        if v.iter().any(|v| gnm.is_inside(*v)) {
            continue;
        }
        let (at, uv) = (v.map(|v| on_ours[v]), t.map(|c| gnm.uv[c as usize] * size));
        each(uv, 1.5, [wide, high], |i, k| {
            if beside[i] && found.get(&i).is_none_or(|f| f.0 < k.min_element()) {
                found.insert(i, (k.min_element(), at, uv, at[0] * k.x + at[1] * k.y + at[2] * k.z));
            }
        });
    }
    let kept = |p: Vec2| (p * PARTS).round().to_array().map(|v| v as u16);
    let mut has: HashMap<usize, Pixel> = found.into_iter().filter_map(|(i, (_, at, uv, p))| {
        let (n, k) = ours.near(p)?;
        let (theirs, from) = &ours.of[n];
        let ([right, up], there) = (ways(at, faces(at), uv), ways(*theirs, faces(*theirs), *from)[0]);
        let turn = Vec2::new(there.dot(right), there.dot(up)).normalize_or(Vec2::X) * 127.0;
        Some((i, Pixel { at: i as u32, from: kept(whole(from[0] * k.x + from[1] * k.y + from[2] * k.z)), turn: [turn.x.round() as i8, turn.y.round() as i8] }))
    }).collect();

    // And round all of that, as what is next to it.
    let mut edge: Vec<usize> = has.keys().copied().chain((0..on.len()).filter(|i| on[*i])).collect();
    edge.sort_unstable();
    for _ in 0..(PAST * high as f32).ceil() as usize {
        let mut more = vec![];
        for i in edge {
            let of = has.get(&i).copied().unwrap_or_else(|| Pixel { at: i as u32, from: kept(whole(Vec2::new((i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5))), turn: [127, 0] });
            let (x, y) = (i % wide, i / wide);
            for (_, n) in [(x > 0, i.wrapping_sub(1)), (x + 1 < wide, i + 1), (y > 0, i.wrapping_sub(wide)), (y + 1 < high, i + wide)].into_iter().filter(|n| n.0) {
                if beside[n] && !has.contains_key(&n) {
                    has.insert(n, Pixel { at: n as u32, ..of });
                    more.push(n);
                }
            }
        }
        edge = more;
    }
    let mut all: Vec<Pixel> = has.into_values().collect();
    all.sort_unstable_by_key(|p| p.at);
    all
}

/// Have one of our skin's pictures, so `wide`, go on where GNM's skin does. In a `relief` colours are ways, which turn
/// from one piece to another.
pub fn close(wide: usize, px: &mut [u8], relief: bool) {
    static FOUND: [OnceLock<Vec<Pixel>>; 2] = [const { OnceLock::new() }; 2];
    let high = px.len() / 4 / wide;
    let all = FOUND[usize::from(high != 2048)].get_or_init(|| find(high));
    let filled: Vec<[u8; 4]> = all.iter().map(|p| {
        let q = (Vec2::new(p.from[0] as f32, p.from[1] as f32) / PARTS - 0.5).max(Vec2::ZERO);
        let ([x, y], k) = ([q.x as usize, q.y as usize], q.fract());
        let pixel = |x: usize, y: usize| { let i = (y.min(high - 1) * wide + x.min(wide - 1)) * 4; [0, 1, 2, 3].map(|c| f32::from(px[i + c])) };
        let four = [pixel(x, y), pixel(x + 1, y), pixel(x, y + 1), pixel(x + 1, y + 1)];
        let mut c: [f32; 4] = std::array::from_fn(|c| (four[0][c] * (1.0 - k.x) + four[1][c] * k.x) * (1.0 - k.y) + (four[2][c] * (1.0 - k.x) + four[3][c] * k.x) * k.y);
        if relief {
            let (x, y, [cos, sin]) = (c[0] - 128.0, c[1] - 128.0, p.turn.map(|t| f32::from(t) / 127.0));
            (c[0], c[1]) = (128.0 + x * cos - y * sin, 128.0 + x * sin + y * cos);
        }
        c.map(|c| c.round().clamp(0.0, 255.0) as u8)
    }).collect();
    all.iter().zip(filled).for_each(|(p, c)| px[p.at as usize * 4..][..4].copy_from_slice(&c));
}
