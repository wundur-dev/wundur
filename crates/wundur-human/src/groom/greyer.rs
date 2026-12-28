//! Hair that is greyer in some places than others. Many strips share each place on the picture, so
//! some of those are kept for the grey ones, and what grows where it is grey is moved there: grey at
//! the temples is not grey all over the head.

use wundur_render::glam::Vec2;

use super::fine::{CLOSE, EACH, LONG, ONE, WISP, WISPS, corner};
use super::*;

/// Places on the picture that look alike: for what is not grey, half grey and all grey at the sides,
/// and in the streak.
struct Alike {
    of: [&'static [usize]; 4],
    at: fn(usize) -> Vec2,
}

fn broad(k: usize) -> Vec2 { Vec2::new((k * WIDE) as f32, 0.0) }
fn wisp(k: usize) -> Vec2 { Vec2::new((FINE_FROM * WIDE + k / 3 * WIDE + k % 3 * WISP) as f32, 0.0) }
fn one(k: usize) -> Vec2 { let (x, y) = corner(k); Vec2::new(x as f32, (TALL + y) as f32) }

const FEW: Alike = Alike { of: [&[0, 1], &[], &[3], &[2]], at: broad };
const ALL: Alike = Alike { of: [&[0, 1, 2, 3], &[4], &[5], &[6, 7]], at: broad };
static TRESS_CLOSE: Alike = Alike { of: [&[0], &[], &[2], &[1]], at: broad };
const TRESS: Alike = Alike { of: [&[3, 4], &[6], &[7], &[5]], at: broad };
static WISP_CLOSE: Alike = Alike { of: [&[0, 1], &[3], &[4], &[2]], at: wisp };
const LOOSE: Alike = Alike { of: [&[5, 6, 7], &[8], &[9, 10], &[11]], at: wisp };
const SINGLE: Alike = Alike { of: [&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19], &[20, 21, 22, 23], &[24, 25, 26, 27], &[28, 29, 30, 31]], at: one };
const _: () = assert!(CLOSE == 5 && WISPS == 12 && DENSE == 8 && FINE_FROM == 4 && EACH * 4 == 32);

/// Which place on the picture a strip in that box is, if it is one of several alike.
fn place(cut: &Cut, lo: Vec2, hi: Vec2) -> Option<(usize, &'static Alike)> {
    let mid = (lo + hi) * 0.5;
    let (x, y) = (mid.x as usize, mid.y as usize);
    if y >= TALL {
        let far = CAP - LONG;
        let (c, r) = (usize::from(x >= far), usize::from(y - TALL >= far));
        let (x, y) = (x.checked_sub(c * far)?, (y - TALL).checked_sub(r * far)?);
        return (hi.x - lo.x <= ONE as f32 && x < LONG && y < LONG).then(|| ((r * 2 + c) * EACH + x / ONE, &SINGLE));
    }
    let k = x / WIDE;
    if k >= DENSE || hi.x - lo.x > WIDE as f32 {
        return None;
    }
    Some(match () {
        _ if cut.is_combed() => (k, if k < 3 { &TRESS_CLOSE } else { &TRESS }),
        _ if cut.fine > 0.0 && k >= FINE_FROM => {
            let k = (k - FINE_FROM) * 3 + (x % WIDE / WISP).min(2);
            (k, if k < CLOSE { &WISP_CLOSE } else { &LOOSE })
        }
        _ if cut.fine > 0.0 => (k, &FEW),
        _ => (k, &ALL),
    })
}

/// Where each vertex is on the picture then, and how grey it is there. `parts`: what hangs together.
/// `few`: how many of the rest are grey by themselves, of all.
pub(crate) fn apart(cut: &Cut, uv: &[Vec2], parts: impl Iterator<Item = Vec<usize>>, mut much: Vec<Vec2>, few: f32) -> (Vec<Vec2>, Vec<Vec2>) {
    let mut to = uv.to_vec();
    let any = much.iter().fold(Vec2::ZERO, |a, m| a.max(*m)).cmpgt(Vec2::splat(0.004));
    for (n, part) in parts.enumerate() {
        let (lo, hi) = part.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), i| (a.min(uv[*i] * N as f32), b.max(uv[*i] * N as f32)));
        if hi.x - lo.x > WIDE as f32 * 1.5 {
            // The cap has a place of its own. It is what is seen between the strands: darker.
            part.iter().for_each(|i| much[*i].x *= 0.5);
            continue;
        }
        let mean = part.iter().map(|i| much[*i]).sum::<Vec2>() / part.len() as f32;
        let lot = |s: u32| hash(n as u32, 940 + s);
        let Some((k, alike)) = place(cut, lo, hi) else {
            part.iter().for_each(|i| much[*i] = Vec2::ZERO);
            continue;
        };
        // Some before others, so that it has no edge.
        let beside = mean.x + 0.35 * (lot(0) - 0.5) * smooth(0.0, 0.2, mean.x);
        // (Not close ones, which would be flat and pale all over.)
        let close = std::ptr::eq(alike, &WISP_CLOSE) || std::ptr::eq(alike, &TRESS_CLOSE);
        let beside = if lot(3) < few && !close { beside.max(0.3 + 0.7 * lot(4)) } else { beside };
        let class = if any.y && mean.y > 0.3 + 0.4 * lot(1) { 3 } else if !any.x || beside < 0.25 { 0 } else if beside < 0.62 && !alike.of[1].is_empty() { 1 } else if beside < 0.5 { 0 } else { 2 };
        let ours = |c: usize| c == class || class == 0 && (c == 3 && !any.y || (c == 1 || c == 2) && !any.x);
        if !(0..4).any(|c| ours(c) && alike.of[c].contains(&k)) {
            let of = alike.of[class];
            let by = ((alike.at)(of[(lot(2) * of.len() as f32) as usize % of.len()]) - (alike.at)(k)) / N as f32;
            part.iter().for_each(|i| to[*i] += by);
        }
        let grey = [Vec2::ZERO, Vec2::new(0.55, 0.0), Vec2::new(if close { 0.72 } else { 1.0 }, 0.0), Vec2::Y][class];
        part.iter().for_each(|i| much[*i] = grey);
    }
    (to, much)
}
