//! Long hair on somebody: the spine of each lock falls, bends as it grew, and comes to rest on the
//! skin and the clothes that are there, whatever their shape. In metres.

use wundur_render::glam::Vec3;
use wundur_render::gltf::Prim;

use crate::hairdo::{hash, smooth};
use crate::wear::Under;

/// A lock on a mesh: `rows` pairs of its places, one after the other, from `first`; or `rows` rings
/// of `round` places, where it is a solid one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lock {
    pub first: usize,
    pub rows: usize,
    pub round: usize,
    /// It is part of a sheet: its two edges are other locks' too, and go by themselves.
    pub sheet: bool,
}

/// What kind of hair it is that falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fibre {
    /// How much it falls by, and how well it keeps its shape (1: as usual).
    pub heft: f32,
    pub stiff: f32,
    /// How far off what it lies on the outermost of it is, in metres.
    pub thick: f32,
}

/// So many points a spine falls by.
const POINTS: usize = 18;
const STEPS: usize = 44;
/// How far it falls in a step.
const FALLS: f32 = 0.0022;

/// `n` places evenly along `p`; and how far along each of `p` is, 0 to 1.
fn evenly(p: &[Vec3], n: usize) -> (Vec<Vec3>, Vec<f32>) {
    let mut far = vec![0.0f32];
    p.windows(2).for_each(|w| far.push(far.last().unwrap() + w[0].distance(w[1])));
    let all = far.last().unwrap().max(1e-6);
    let at: Vec<f32> = far.iter().map(|f| f / all).collect();
    ((0..n).map(|i| along(p, &at, i as f32 / (n - 1) as f32)).collect(), at)
}

/// The place `t` along `p`, whose own are at `at`.
fn along(p: &[Vec3], at: &[f32], t: f32) -> Vec3 {
    let i = at.iter().rposition(|a| *a <= t).unwrap_or(0).min(p.len() - 2);
    p[i].lerp(p[i + 1], ((t - at[i]) / (at[i + 1] - at[i]).max(1e-6)).clamp(0.0, 1.0))
}

/// Out of what is under it, `off` from it.
fn clear(on: &Under, p: Vec3, off: f32) -> Option<(Vec3, Vec3)> {
    on.nearest(p).filter(|n| n.2 < off && n.2 > -0.035).map(|(_, n, there)| (p + n * (off - there), n))
}

/// How far off what is under it a place is kept: by the head it only is not in it, as it was
/// combed there; further down it lies as thick as it is.
fn off_at(held: (f32, f32), y: f32, off: f32) -> f32 {
    0.003 + (off - 0.003).max(0.0) * smooth(held.1, held.1 - 0.1, y)
}

/// Where a spine comes to rest. `held`: above the first height it is as it was, below the second
/// it hangs freely.
fn fall(rest: &[Vec3], on: &Under, held: (f32, f32), back: f32, off: f32, kind: Fibre) -> Vec<Vec3> {
    let n = rest.len();
    let part = rest[0].distance(rest[1]);
    let keep: Vec<f32> = rest.iter().map(|p| smooth(held.1, held.0, p.y)).collect();
    // It bends as it did where it lay, a little.
    let bend = |i: usize| rest[i] - (rest[i - 1] + rest[(i + 1).min(n - 1)]) * 0.5;
    // What came down behind the shoulders stays there, and what came before them.
    let end = rest[n - 1];
    let over = |p: Vec3| if end.y > held.1 - 0.04 || p.y > held.1 { 0.0 } else if end.z < back { -0.0009 * smooth(back - 0.05, back, p.z) } else { 0.0005 * smooth(back + 0.05, back, p.z) };
    let (mut p, mut was) = (rest.to_vec(), rest.to_vec());
    for step in 0..STEPS {
        let slow = 0.88 * (1.0 - step as f32 / STEPS as f32).powf(0.3);
        let before = p.clone();
        for i in 1..n {
            p[i] += (before[i] - was[i]) * slow + Vec3::NEG_Y * FALLS * kind.heft + Vec3::Z * if keep[i] < 1.0 { over(before[i]) } else { 0.0 };
            p[i] = p[i].lerp(rest[i], keep[i] * 0.9);
        }
        for i in 1..n - 1 {
            let to = (p[i - 1] + p[i + 1]) * 0.5 + bend(i);
            p[i] = p[i].lerp(to, (0.22 * kind.stiff).min(0.7) * (1.0 - keep[i]));
        }
        for i in 1..n {
            if keep[i] < 0.99 && let Some((q, _)) = clear(on, p[i], off_at(held, p[i].y, off)) {
                // It rubs on it.
                p[i] = q.lerp(before[i], 0.18);
            }
            let to = p[i] - p[i - 1];
            p[i] = p[i - 1] + to.normalize_or(Vec3::NEG_Y) * part;
        }
        was = before;
    }
    for (q, k) in p.iter_mut().zip(&keep) {
        if *k < 0.99 && let Some((to, _)) = clear(on, *q, off_at(held, q.y, off)) {
            *q = to;
        }
    }
    p
}

/// Every lock of `hair` laid on what is `on` it. `held`: see [`fall`]; `middle`: the head's.
pub(crate) fn settle(hair: &mut Prim, locks: &[Lock], on: &Under, held: (f32, f32), middle: Vec3, kind: Fibre) {
    let at = &hair.positions;
    let laid = crate::wear::over(locks, |l| -> Vec<Vec3> {
        if l.round > 2 {
            let ring = |r: usize| &at[l.first + r * l.round..l.first + (r + 1) * l.round];
            let mid: Vec<Vec3> = (0..l.rows).map(|r| ring(r)[..l.round - 1].iter().sum::<Vec3>() / (l.round - 1) as f32).collect();
            let now = if mid.iter().all(|p| p.y > held.0) { mid.clone() } else {
                let (rest, t) = evenly(&mid, POINTS);
                let (_, even) = evenly(&rest, POINTS);
                let now = fall(&rest, on, held, middle.z - 0.03, 0.012 + kind.thick * hash(l.first as u32, 171), kind);
                t.iter().map(|t| along(&now, &even, *t)).collect()
            };
            return (0..l.rows).flat_map(|r| ring(r).iter().map(|p| *p + now[r] - mid[r]).collect::<Vec<_>>()).map(|p| {
                let free = smooth(held.0, held.1, p.y);
                if free > 0.0 { clear(on, p, 0.003).map_or(p, |c| p.lerp(c.0, free)) } else { p }
            }).collect();
        }
        let side = |s: usize| (0..l.rows).map(|r| at[l.first + r * 2 + s]).collect::<Vec<_>>();
        let (a, b) = (side(0), side(1));
        if a.iter().chain(&b).all(|p| p.y > held.0) || l.rows < 2 {
            return (0..l.rows).flat_map(|r| [a[r], b[r]]).collect();
        }
        let laid = |p: &[Vec3], off: f32| {
            let (rest, t) = evenly(p, POINTS);
            let (_, even) = evenly(&rest, POINTS);
            let now = fall(&rest, on, held, middle.z - 0.03, off, kind);
            t.iter().map(|t| along(&now, &even, *t)).collect::<Vec<_>>()
        };
        if l.sheet {
            let (a, b) = (laid(&a, 0.004), laid(&b, 0.004));
            return (0..l.rows).flat_map(|r| [a[r], b[r]]).collect();
        }
        let mid: Vec<Vec3> = a.iter().zip(&b).map(|(a, b)| (*a + *b) * 0.5).collect();
        // Some lie over others.
        let off = 0.006 + kind.thick * hash(l.first as u32, 171);
        let now = laid(&mid, off);
        (0..l.rows).flat_map(|r| {
            let mut half = (b[r] - a[r]) * 0.5;
            // Flat on what it lies on.
            let free = smooth(held.0, held.1, now[r].y);
            let off = off_at(held, now[r].y, off);
            if let Some((_, n, there)) = on.nearest(now[r]).filter(|n| n.2 < off + 0.015) {
                let flat = (half - n * half.dot(n)).normalize_or(half.normalize_or_zero()) * half.length();
                half = half.lerp(flat, free * smooth(off + 0.015, off, there));
            }
            [now[r] - half, now[r] + half].map(|p| if free > 0.0 { clear(on, p, off * 0.6).map_or(p, |c| p.lerp(c.0, free)) } else { p })
        }).collect()
    });
    for (l, now) in locks.iter().zip(laid) {
        hair.positions[l.first..l.first + now.len()].copy_from_slice(&now);
    }
    // Lit as one mass, the locks showing a little.
    let Some(normals) = hair.normals.as_mut() else { return };
    let mut own = vec![Vec3::ZERO; normals.len()];
    for t in hair.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| i as usize);
        let n = (hair.positions[b] - hair.positions[a]).cross(hair.positions[c] - hair.positions[a]);
        [a, b, c].iter().for_each(|v| own[*v] += n);
    }
    for i in locks.iter().filter(|l| l.round == 2).flat_map(|l| l.first..l.first + l.rows * 2) {
        let p = hair.positions[i];
        let free = smooth(held.0, held.1, p.y);
        let out = Vec3::new(p.x - middle.x, 0.0, p.z - middle.z).normalize_or(Vec3::Z);
        let n = own[i].normalize_or(out);
        let n = if n.dot(out) < 0.0 { -n } else { n };
        normals[i] = normals[i].lerp(n * 0.45 + out * 0.55 + Vec3::Y * 0.15, free).normalize_or(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings, Wear};

    /// Before the shoulders or behind them, on a slight body or a full one, long hair lies on what
    /// is there: not in it, and not off it in the air.
    #[test]
    fn long_hair_lies_on_whatever_body_it_is_on() {
        for (bust, weight, before) in [(0.2, 0.4, 1.0), (0.9, 0.7, 1.0), (0.5, 0.5, 0.0)] {
            let mut h = Human::new(Settings::default().with("masculine", 0.0).with("bust", bust).with("weight", weight).with("cut_real", 1.0).with("cut_before", before));
            h.dress(&Wear::default().with("hair", "base_waves").with("top", "base_top"));
            let at = |slot: &str| 1 + h.slots().position(|s| s == slot).unwrap();
            let (hair, top) = (&h.model.meshes[0].prims[at("hair")], &h.model.meshes[0].prims[at("top")]);
            let mut on = Under::default();
            let n = top.normals.as_ref().unwrap();
            on.add(top.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).map(|t| (t.map(|i| top.positions[i]), t.map(|i| n[i]))));
            let high = top.positions.iter().map(|p| p.y).fold(0.0, f32::max);
            // Well below the shoulders.
            let low: Vec<Vec3> = hair.positions.iter().copied().filter(|p| p.y < high - 0.12).collect();
            assert!(low.len() > 60, "{}", low.len());
            let inside = low.iter().filter(|p| on.nearest(**p).is_some_and(|x| x.2 < -0.004)).count();
            assert!(inside * 50 < low.len(), "bust {bust}, before {before}: {inside} of {} are in the shirt", low.len());
            let off = low.iter().filter(|p| (0..5).all(|i| on.nearest(**p - Vec3::Z * p.z.signum() * 0.012 * i as f32).is_none())).count();
            assert!(off * 6 < low.len(), "bust {bust}, before {before}: {off} of {} hang in the air", low.len());
            if before == 0.0 {
                let front = low.iter().filter(|p| p.z > 0.06).count();
                assert!(front * 30 < low.len(), "{front} of {} came forward", low.len());
            }
        }
    }
}
