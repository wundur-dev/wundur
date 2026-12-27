//! What a garment is sewn of, drawn on its picture and in its relief: seams, hems and their
//! stitches, a waistband and fly, pockets. All of it is worked out from where a place is on the
//! garment, in metres, so it is as large on every body.

use wundur_render::glam::{Vec2, Vec3};

use crate::doc::Fabric;
use crate::tailor::{Marks, RIBS, Shoe};

/// A place on a garment.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    /// Out to the left, and up.
    pub at: Vec2,
    pub front: bool,
    /// Of a sleeve.
    pub sleeve: bool,
    /// How far from the nearest edge of the cloth, and from the nearest seam.
    pub edge: f32,
    pub seam: f32,
    /// How far from the outside of the leg.
    pub across: f32,
}

/// What is there: how much higher than the cloth, in metres, how much of it is thread, how much
/// darker it is, and how much a button or a zip.
#[derive(Clone, Copy, Default)]
pub(crate) struct Made {
    pub high: f32,
    pub thread: f32,
    pub dark: f32,
    pub metal: f32,
}

/// What it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kind<'a> {
    pub id: &'a str,
    pub fabric: Fabric,
    pub pockets: bool,
    pub cargo: bool,
    pub open: bool,
    pub ribbed: bool,
    pub cuff: bool,
    pub tucked: bool,
    /// 0 to 1.
    pub seams: f32,
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 1 within `half` of nothing, with an edge a texel wide.
fn line(d: f32, half: f32) -> f32 {
    ((half - d.abs()) / 0.001 + 0.5).clamp(0.0, 1.0)
}

/// Stitches along a line `d` away, `s` along it: threads of 3 mm.
fn stitch(d: f32, s: f32) -> f32 {
    line(d, 0.0006) * if (s / 0.0045).rem_euclid(1.0) < 0.68 { 1.0 } else { 0.0 }
}

/// How far outside a box a place is.
fn outside(p: Vec2, half: Vec2) -> f32 {
    let q = p.abs() - half;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

/// How far from the line from `a` to `b` (above it: more than 0), and how far along.
fn beside(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let way = (b - a).normalize_or(Vec2::X);
    let s = (p - a).dot(way);
    (way.perp_dot(p - a), s)
}

impl Made {
    fn sew(&mut self, d: f32, s: f32, much: f32) {
        let k = stitch(d, s) * much;
        self.thread = self.thread.max(k);
        // Thread draws the cloth in.
        self.high -= 0.0005 * (-(d / 0.0014).powi(2)).exp() * much;
        self.high += 0.0004 * k;
    }

    fn groove(&mut self, d: f32, much: f32) {
        let k = (-(d / 0.0011).powi(2)).exp() * much;
        self.high -= 0.0011 * k;
        self.dark = self.dark.max(0.5 * k);
    }

    /// Something flat sewn on: `out` is how far outside it a place is.
    fn patch(&mut self, out: f32, along: f32, thick: f32) {
        self.high += thick * (1.0 - smooth(-0.0015, 0.0012, out));
        self.dark = self.dark.max(0.42 * (-((out - 0.001) / 0.0022).powi(2)).exp());
        self.sew(out + 0.0035, along, 1.0);
    }

    /// Something that hangs over it from a seam: as a patch, with more of a shadow under it.
    fn flap(&mut self, p: Vec2, half: Vec2, thick: f32) {
        let out = outside(p, half);
        self.patch(out, p.x + p.y, thick);
        let under = if p.y < 0.0 { (-((out - 0.002) / 0.004).powi(2)).exp() * smooth(half.x + 0.003, half.x - 0.003, p.x.abs()) } else { 0.0 };
        self.dark = self.dark.max(0.6 * under * smooth(-0.001, 0.001, out));
    }

    fn button(&mut self, p: Vec2, wide: f32) {
        let d = p.length();
        self.metal = self.metal.max(((wide - d) / 0.001 + 0.5).clamp(0.0, 1.0));
        self.high += 0.0016 * (1.0 - smooth(wide - 0.002, wide + 0.0005, d));
        self.dark = self.dark.max(0.4 * (-((d - wide - 0.001) / 0.0015).powi(2)).exp());
    }
}

/// What is sewn there.
pub(crate) fn made(k: &Kind, m: &Marks, p: &Spot) -> Made {
    let mut p = *p;
    if k.id == "base_bottom" && p.across < 0.2 {
        let far = m.at_side(p.across, p.front, p.at.y);
        if p.across < 0.05 {
            p.seam = far.abs();
        }
        (p.across, p.front) = (far.abs(), far > 0.0);
    }
    let p = &p;
    let mut to = Made::default();
    let y = p.at.y;
    let two = k.fabric == Fabric::Denim || k.fabric == Fabric::Canvas;
    if k.seams > 0.0 {
        // Where two pieces meet, one lies over the other and is sewn down.
        let along = y + p.at.x * 0.6;
        to.groove(p.seam, k.seams);
        if k.fabric != Fabric::Knit {
            to.high += 0.0006 * k.seams * smooth(0.0085, 0.0065, p.seam);
            to.sew(p.seam - 0.0055, along, k.seams);
        }
    }
    if matches!(k.id, "base_bottom" | "base_skirt") {
        bottom(k, m, p, two, &mut to);
    } else {
        top(k, m, p, two, &mut to);
    }
    to
}

fn hem(k: &Kind, p: &Spot, deep: f32, along: f32, two: bool, to: &mut Made) {
    if k.seams > 0.0 {
        to.high += 0.0007 * k.seams * smooth(deep + 0.002, deep, p.edge);
        to.sew(p.edge - deep, along, k.seams);
        if two || matches!(k.fabric, Fabric::Cotton) {
            to.sew(p.edge - deep + 0.006, along + 0.002, k.seams);
        }
    }
}

fn bottom(k: &Kind, m: &Marks, p: &Spot, two: bool, to: &mut Made) {
    let (x, y) = (p.at.x, p.at.y);
    let down = m.high - y;
    let skirt = k.id == "base_skirt";
    if (if skirt { down > 0.12 } else { y < m.knee }) && !k.cuff {
        hem(k, p, if two { 0.014 } else { 0.026 }, p.across, two, to);
    }
    if k.seams > 0.0 && !k.tucked {
        // The waistband, with its button and the fly under it.
        const BAND: f32 = 0.036;
        to.high += 0.0011 * k.seams * smooth(BAND + 0.001, BAND - 0.001, down);
        to.groove(down - BAND - 0.001, k.seams);
        to.sew(down - BAND + 0.004, p.across, k.seams);
        to.sew(down - 0.004, p.across, k.seams);
        if skirt && !two {
            // Closed at the side, out of sight.
        } else if p.front {
            if down > BAND && down < BAND + 0.15 {
                let (tall, wide) = (BAND + 0.13, 0.034);
                // Straight down, and round to the middle.
                let q = Vec2::new(x, (tall - down).min(0.0));
                let d = if down < tall - wide { x - wide } else { Vec2::new(x, down - (tall - wide)).length() - wide };
                if x > 0.0 {
                    to.sew(d, down + q.y, k.seams);
                    if two { to.sew(d + 0.006, down, k.seams); }
                }
            }
            to.button(Vec2::new(x - 0.004, down - BAND * 0.5), 0.0075);
        } else if k.fabric == Fabric::Denim {
            let (d, s) = beside(Vec2::new(x.abs(), down), Vec2::new(0.0, 0.098), Vec2::new(0.17, 0.06));
            to.groove(d, k.seams);
            to.sew(d - 0.005, s, k.seams);
            to.sew(d - 0.011, s, k.seams);
        }
    }
    if k.pockets {
        if p.front {
            // Cut on a slant from the waistband to the side.
            let q = Vec2::new(p.across, down);
            let (a, b) = (Vec2::new(0.092, 0.036), Vec2::new(0.012, 0.185));
            let (d, s) = beside(q, a, b);
            // A little hollow.
            let d = d - 0.008 * (std::f32::consts::PI * (s / a.distance(b)).clamp(0.0, 1.0)).sin();
            if (0.0..a.distance(b)).contains(&s) {
                to.groove(d, 1.0);
                to.dark = to.dark.max(0.55 * (-((d - 0.0015) / 0.002).powi(2)).exp());
                to.high += 0.0012 * smooth(-0.012, -0.001, d) * smooth(0.001, -0.001, d);
                to.sew(d + 0.0055, s, 1.0);
                if two { to.sew(d + 0.0115, s, 1.0); }
            }
        } else {
            let q = Vec2::new(m.wide * 0.55 - x.abs(), 0.178 - down);
            let wide = (m.wide * 0.38).min(0.07);
            if two {
                // A patch, to a point.
                let tip = 0.018 * (1.0 - (q.x.abs() / wide).min(1.0));
                let out = outside(q + Vec2::new(0.0, tip * smooth(0.0, -0.07, q.y)), Vec2::new(wide - 0.006 * smooth(0.07, -0.07, q.y), 0.074));
                to.patch(out, q.x + q.y, 0.0014);
                if out < -0.004 { to.sew(q.y - 0.052, q.x, 1.0); }
            } else {
                // A welt.
                let q = Vec2::new(q.x, q.y - 0.055);
                to.patch(outside(q, Vec2::new(wide - 0.008, 0.006)), q.x, 0.001);
                if q.x.abs() < wide - 0.01 { to.groove(q.y, 1.0); }
            }
        }
    }
    if k.cargo {
        // Over the side seam, with a flap.
        let q = Vec2::new(p.across * if p.front { 1.0 } else { -1.0 }, y - m.cargo());
        cargo(q, to);
    }
}

/// How large a cargo pocket is, from its middle.
pub(crate) const CARGO: Vec2 = Vec2::new(0.082, 0.1);

fn cargo(q: Vec2, to: &mut Made) {
    if q.x.abs() > CARGO.x + 0.02 || q.y.abs() > CARGO.y + 0.03 {
        return;
    }
    let out = outside(q, CARGO);
    if out < 0.004 {
        // It covers the seam.
        (to.thread, to.dark, to.high) = (0.0, 0.0, to.high.max(0.0));
    }
    to.patch(out, q.x + q.y, 0.0026);
    // A pleat down it.
    if out < -0.004 && q.y < CARGO.y - 0.06 {
        [-0.016, 0.016].iter().for_each(|x| to.groove(q.x - x, 1.0));
        to.high += 0.001 * smooth(0.017, 0.013, q.x.abs());
    }
    let f = q - Vec2::new(0.0, CARGO.y - 0.022);
    let half = Vec2::new(CARGO.x + 0.004, 0.034);
    if outside(f, half) < 0.0 {
        to.thread = 0.0;
        to.dark = 0.0;
    }
    to.flap(f, half, 0.0024);
    [-0.05, 0.05].iter().for_each(|x| to.button(f - Vec2::new(*x, -0.018), 0.006));
}

fn top(k: &Kind, m: &Marks, p: &Spot, two: bool, to: &mut Made) {
    let (x, y) = (p.at.x, p.at.y);
    let low = y < m.low + 0.05;
    if p.sleeve && !k.cuff || low && !k.ribbed && !k.tucked {
        hem(k, p, if p.sleeve { 0.018 } else { 0.022 }, x + if p.sleeve { y } else { 0.0 }, two, to);
    } else if !p.sleeve && y > m.pit && k.seams > 0.0 && matches!(k.id, "base_top" | "base_dress") {
        // Round the neck.
        to.sew(p.edge - 0.0185, x + y, k.seams);
        to.groove(p.edge - 0.0145, k.seams);
    }
    if p.sleeve {
        return;
    }
    if k.id == "base_dress" && k.seams > 0.0 && m.waist > 0.0 {
        // Where the skirt is sewn to the rest.
        to.groove(y - m.waist, k.seams);
        to.sew(y - m.waist - 0.005, x, k.seams);
    }
    let outer = k.id != "base_top";
    if k.id == "base_overshirt" && k.seams > 0.0 {
        // A yoke.
        let d = y - (m.pit + if p.front { 0.075 } else { 0.05 });
        to.groove(d, k.seams);
        to.sew(d - 0.005, x, k.seams);
    }
    if !k.pockets || !p.front {
        return;
    }
    match k.id {
        "base_top" | "base_overshirt" => {
            // On the chest: one on a shirt, two with flaps on what goes over it.
            let q = Vec2::new(if outer { x.abs() } else { x } - m.wide * 0.52, y - (m.pit - 0.032));
            let half = Vec2::new(0.052, 0.058);
            let tip = 0.012 * (1.0 - (q.x.abs() / half.x).min(1.0));
            let out = outside(q + Vec2::new(0.0, tip * smooth(0.0, -half.y, q.y)), half);
            to.patch(out, q.x + q.y, 0.0013);
            if outer {
                let f = q - Vec2::new(0.0, half.y - 0.012);
                to.flap(f, Vec2::new(half.x + 0.003, 0.022), 0.0018);
                to.button(f - Vec2::new(0.0, -0.011), 0.0055);
            } else if out < -0.004 {
                to.sew(q.y - half.y + 0.018, q.x, 1.0);
            }
        }
        "base_hoodie" => {
            // One across the belly, or its two halves, open to the hands at a slant.
            let from = m.low + if k.ribbed { RIBS } else { 0.03 };
            let (q, tall) = (Vec2::new(x.abs(), y - from), 0.17);
            let side = m.wide * mixed(0.86, 0.5, ((q.y - 0.05) / (tall - 0.05)).clamp(0.0, 1.0));
            let out = (q.x - side).max(q.y - tall);
            if q.y > -0.004 {
                to.patch(out, q.x + q.y, 0.002);
                let hand = q.y > 0.05 && q.y < tall - 0.004;
                if hand { to.dark = to.dark.max(0.6 * (-((q.x - side - 0.001) / 0.003).powi(2)).exp()); }
            }
        }
        _ => {
            // A zip on a slant in each side.
            let from = m.low + if k.ribbed { RIBS } else { 0.03 };
            let (a, b) = (Vec2::new(m.wide * 0.8, from + 0.035), Vec2::new(m.wide * 0.62, from + 0.185));
            let (d, s) = beside(Vec2::new(x.abs(), y), a, b);
            let long = a.distance(b);
            let q = Vec2::new(d, s - long / 2.0);
            to.patch(outside(q, Vec2::new(0.0085, long / 2.0 + 0.004)), s, 0.0012);
            if s > 0.0 && s < long {
                to.dark = to.dark.max(0.75 * line(d, 0.0026));
                to.metal = to.metal.max(line(d, 0.0012) * if (s / 0.004).fract() < 0.5 { 0.8 } else { 0.0 });
            }
            to.button(Vec2::new(d, s - long + 0.004), 0.0035);
        }
    }
}

/// A laced shoe: its toe cap, the two flaps its laces run through with the tongue between them,
/// its heel, all sewn on, and the edge of its sole. `sole`: whether the place is on that.
pub(crate) fn shoe(of: &Shoe, p: Vec3, out: f32, sole: bool) -> Made {
    let mut to = Made::default();
    let way = (of.toe - of.heel).normalize_or(Vec2::Y);
    let long = of.heel.distance(of.toe);
    let from = Vec2::new(p.x, p.z) - of.heel;
    // Along it from the heel, across it from its middle, and up from its sole.
    let (s, w, y) = (from.dot(way), from.perp_dot(way) * out, p.y - of.floor);
    if sole {
        let mid = (of.floor + of.under) / 2.0;
        // A heel, and where its two layers meet.
        to.groove(p.y - mid - (of.floor - of.under) * 0.12, 0.8);
        if p.y < mid {
            to.groove(s - long * 0.3, 1.0);
        }
        return to;
    }
    // Where the upper is sewn to the sole.
    to.groove(y - 0.0015, 1.0);
    to.sew(y - 0.0055, s + w, 0.7);
    // The cap over the toes lies on the rest.
    let cap = long * 0.77 - 6.0 * w * w;
    let past = s - cap;
    to.high += 0.0007 * smooth(-0.0008, 0.0008, past);
    to.dark = to.dark.max(0.35 * (-((past + 0.0012) / 0.0018).powi(2)).exp());
    to.sew(past - 0.003, w, 1.0);
    to.sew(past - 0.0055, w + 0.002, 1.0);
    // Up the foot from where the laces begin, which it goes as it rises.
    let begin = long * 0.665;
    let up = (begin - s) * 0.8 + y.max(0.0) * 0.6 - 0.045 * 0.6;
    let front = smooth(long * 0.28, long * 0.36, s);
    // The two flaps, a little further apart at the top.
    let gap = 0.0065 + 0.05 * up.max(0.0);
    let flaps = (up + 0.012).min(0.031 - w.abs() + 0.06 * up.max(0.0));
    let open = smooth(-0.002, 0.002, up + 0.001) * front;
    let on = smooth(-0.0008, 0.0008, flaps) * front;
    to.high += 0.0008 * on * smooth(gap - 0.0008, gap + 0.0008, w.abs()).max(1.0 - open);
    to.dark = to.dark.max(0.35 * (-((flaps + 0.0012) / 0.0018).powi(2)).exp() * front);
    to.sew(flaps - 0.003, up + w, front);
    // The tongue is deeper in.
    let tongue = open * (1.0 - smooth(gap - 0.0008, gap + 0.0008, w.abs()));
    to.high -= 0.0006 * tongue;
    to.dark = to.dark.max(0.38 * tongue);
    // Eyelets and the laces across from one to the next.
    const EVERY: f32 = 0.0125;
    let row = (up / EVERY - 0.5).round().max(0.0);
    let at = up - (row + 0.5) * EVERY;
    let hole = gap + 0.0065;
    let near = Vec2::new(w.abs() - hole, at).length();
    let lace = |d: f32, end: f32| line(d, 0.0021) * smooth(end + 0.001, end - 0.001, w.abs()) * front * smooth(0.0, 0.002, up);
    // One runs straight across, and one slants to the next pair under it.
    let slant = (up / EVERY).rem_euclid(1.0) - 0.5 - 0.5 * (w / hole).clamp(-1.0, 1.0);
    let slant = (slant - slant.round()) * EVERY;
    let (over, below) = (lace(at, hole), lace(slant, hole));
    if up > 0.0 {
        to.metal = to.metal.max(line(near, 0.0024) * front * (1.0 - over));
        to.dark = to.dark.max(0.8 * line(near, 0.0011) * front);
    }
    let laced = over.max(below);
    to.high = to.high.max(-0.0002) + 0.0016 * laced * (1.0 - (if over > 0.0 { at } else { slant } / 0.0021).powi(2)).max(0.0).sqrt();
    to.thread = to.thread.max(laced * 1.15);
    to.dark = (to.dark + 0.25 * (-((at.abs() - 0.0028) / 0.001).powi(2)).exp() * smooth(hole + 0.001, hole - 0.001, w.abs()) * open) * (1.0 - laced);
    // Round the heel.
    let back = long * 0.3 - s - 0.9 * (y - 0.02).max(0.0) * 0.6 + 0.35 * (0.02 - y).max(0.0);
    to.high += 0.0007 * smooth(-0.0008, 0.0008, back);
    to.dark = to.dark.max(0.35 * (-((back + 0.0012) / 0.0018).powi(2)).exp());
    to.sew(back - 0.003, y, 1.0);
    to.sew(back - 0.0055, y + 0.002, 1.0);
    to
}

fn mixed(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each setting draws something of its own, on what it is for, and none of them nothing.
    #[test]
    fn seams_and_pockets_are_drawn_where_they_are() {
        let marks = Marks { low: 0.05, high: 1.0, pit: 1.3, knee: 0.5, hips: 0.95, waist: 0.0, wide: 0.17, side: vec![], feet: Default::default() };
        let none = Kind { id: "base_bottom", fabric: Fabric::Denim, pockets: false, cargo: false, open: false, ribbed: false, cuff: false, tucked: false, seams: 0.0 };
        let many = |k: Kind, marks: &Marks| {
            let mut n = 0;
            for front in [true, false] {
                for (x, y) in (0..180).flat_map(|x| (0..480).map(move |y| (x as f32 / 1000.0, marks.low + y as f32 / 500.0))) {
                    let m = made(&k, marks, &Spot { at: Vec2::new(x, y), front, sleeve: false, edge: y - marks.low, seam: 0.18 - x, across: 0.18 - x });
                    assert!([m.high, m.thread, m.dark, m.metal].iter().all(|v| v.is_finite()) && m.high.abs() < 0.012 && m.dark <= 1.0);
                    n += (m.high != 0.0 || m.thread > 0.0 || m.dark > 0.0) as usize;
                }
            }
            n
        };
        assert_eq!(many(none, &marks), 0);
        let [seams, pockets, cargo] = [Kind { seams: 1.0, ..none }, Kind { pockets: true, ..none }, Kind { cargo: true, ..none }].map(|k| many(k, &marks));
        assert!(seams > 1000 && pockets > 1000 && cargo > 1000, "{seams} {pockets} {cargo}");
        let tops = Marks { low: 0.9, high: 1.5, ..marks };
        for id in ["base_top", "base_jacket", "base_overshirt", "base_hoodie"] {
            assert_eq!(many(Kind { id, ..none }, &tops), 0);
            assert!(many(Kind { id, pockets: true, ..none }, &tops) > 500, "{id}");
        }
    }

    /// Laces are up the front of the foot, the same on both, and none on the toes or the heel.
    #[test]
    fn a_shoe_laces_up_the_front() {
        let shoe_at = Shoe { heel: Vec2::new(0.1, -0.08), toe: Vec2::new(0.12, 0.18), floor: 0.02, under: 0.0 };
        let on = |s: f32, w: f32, y: f32, out: f32| {
            let way = (shoe_at.toe - shoe_at.heel).normalize();
            let p = shoe_at.heel + way * s + way.perp() * w * out;
            shoe(&shoe_at, Vec3::new(p.x, shoe_at.floor + y, p.y), out, false)
        };
        let laced = |s: [f32; 2], y: f32| {
            let all = (0..400).map(|i| on(s[0] + (s[1] - s[0]) * i as f32 / 400.0, 0.004 - 0.008 * (i % 7) as f32 / 6.0, y, 1.0));
            all.filter(|m| m.thread > 0.9 && m.high > 0.0005).count()
        };
        assert!(laced([0.1, 0.15], 0.07) > 60 && laced([0.215, 0.255], 0.03) == 0, "{} {}", laced([0.1, 0.15], 0.07), laced([0.215, 0.255], 0.03));
        for (s, w, y) in [(0.12, 0.01, 0.06), (0.2, -0.02, 0.03), (0.03, 0.02, 0.05)] {
            let (a, b) = (on(s, w, y, 1.0), on(s, w, y, -1.0));
            assert!((a.high - b.high).abs() < 1e-5 && (a.dark - b.dark).abs() < 1e-3 && a.high.abs() < 0.004 && a.dark <= 1.0);
        }
        let sole = shoe(&shoe_at, Vec3::new(0.1, 0.004, -0.0), 1.0, true);
        assert!(sole.thread == 0.0);
    }
}
