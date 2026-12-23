//! Wounds and scars: put on the skin as a tattoo is ([`crate::tattoo`]), but with a depth the
//! light catches, and wet while they are fresh.
//!
//! A kind says only where the skin is broken and how it is round that; how it looks then, from
//! open to an old scar, is the same for all of them. Nothing is a picture: each spot of the skin
//! is worked out where it is, so one is as sharp as the skin's own picture at any size.

use wundur_render::glam::Vec2;

/// Every kind: id, name, how high it is for its width.
pub const KINDS: [(&str, &str, f32); 10] = [
    ("cut", "Cut", 0.25),
    ("gash", "Gash", 0.4),
    ("stitches", "Stitched cut", 0.3),
    ("scratches", "Scratches", 0.7),
    ("scrape", "Scrape", 0.65),
    ("hole", "Hole", 1.0),
    ("bite", "Bite", 0.85),
    ("burn", "Burn", 0.8),
    ("sores", "Sores", 0.9),
    ("bruise", "Bruise", 0.8),
];

/// A kind by its id or name.
pub fn kind(name: &str) -> Option<&'static str> {
    let want = name.trim();
    KINDS.iter().find(|k| k.0.eq_ignore_ascii_case(want) || k.1.eq_ignore_ascii_case(want)).map(|k| k.0)
}

/// How one is, besides where.
#[derive(Clone, Copy)]
pub(crate) struct How {
    pub size: f32,
    /// How strong it is all in all, how deep, how bloody, how sore round it (0 to 1; depth to 2).
    pub much: f32,
    pub depth: f32,
    pub blood: f32,
    pub sore: f32,
    /// From open to an old scar.
    pub healed: f32,
    pub seed: f32,
    /// The blood's colour, when it isn't red.
    pub color: Option<[f32; 3]>,
}

/// What a spot of the skin is like, of one kind.
#[derive(Clone, Copy, Default)]
struct Shape {
    /// The skin is broken here, how deep, and it is swollen beside that.
    core: f32,
    deep: f32,
    lip: f32,
    /// Sore round it.
    near: f32,
    thread: f32,
    bruise: f32,
    /// Uneven, as burnt skin is.
    uneven: f32,
}

/// What it does to a texel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub color: [f32; 3],
    /// Metres out of the skin.
    pub height: f32,
    /// How much of the skin's own shine is gone for `rough`, and how shut in it is.
    pub gloss: f32,
    pub rough: f32,
    pub shut: f32,
}

fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// From 0 to 1, the same every time.
fn chance(i: f32, seed: f32) -> f32 {
    let mut h = (i.to_bits()).wrapping_mul(0x9e37_79b1) ^ seed.to_bits().wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 13)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

/// Smooth noise, about 0 to 1.
fn noise(p: Vec2, seed: f32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let at = |x: f32, y: f32| chance((i.x + x) * 57.0 + (i.y + y) * 1131.0 + 0.5, seed);
    (at(0.0, 0.0) * (1.0 - f.x) + at(1.0, 0.0) * f.x) * (1.0 - f.y) + (at(0.0, 1.0) * (1.0 - f.x) + at(1.0, 1.0) * f.x) * f.y
}

fn rough(p: Vec2, seed: f32) -> f32 {
    noise(p, seed) * 0.6 + noise(p * 2.3, seed + 1.0) * 0.27 + noise(p * 5.1, seed + 2.0) * 0.13
}

impl Shape {
    /// Broken as far as `inside` (above zero: in it, by that much; all in shares of the size).
    fn broken(inside: f32, wide: f32, soft: f32, deep: f32) -> Shape {
        Shape {
            core: ramp(-soft, soft, inside),
            deep: deep * ramp(-soft, wide.max(soft * 1.5), inside),
            lip: ramp(-wide * 1.3 - soft * 2.0, -soft * 0.3, inside),
            near: ramp(-wide * 2.2 - 0.09, 0.0, inside),
            ..Default::default()
        }
    }

    fn with(self, o: Shape) -> Shape {
        Shape { core: self.core.max(o.core), deep: self.deep.max(o.deep), lip: self.lip.max(o.lip), near: self.near.max(o.near), thread: self.thread.max(o.thread), bruise: self.bruise.max(o.bruise), uneven: self.uneven.max(o.uneven) }
    }
}

/// How far inside a slash along x a spot is: pointed at its ends, and never quite straight.
fn slash(p: Vec2, half: f32, wide: f32, ragged: f32, seed: f32) -> f32 {
    let u = p.x / half;
    let sway = (noise(Vec2::new(u * 1.6 + 7.0, 0.5), seed) - 0.5) * half * 0.12 + (noise(Vec2::new(u * 7.0, 3.5), seed) - 0.5) * wide * ragged;
    let edge = 1.0 + (noise(Vec2::new(u * 8.0, if p.y > sway { 9.5 } else { 17.5 }), seed) - 0.5) * ragged;
    let here = wide * (1.0 - u * u).max(0.0).powf(0.6) * edge;
    here - (p.y - sway).abs() - (u.abs() - 1.0).max(0.0) * half
}

/// How far inside an uneven patch.
fn patch(p: Vec2, half: Vec2, ragged: f32, seed: f32) -> f32 {
    (1.0 - (p / half).length() + (rough(p * 7.0 + 20.0, seed) - 0.5) * ragged) * half.min_element()
}

/// The skin at `p`, in shares of the size from the middle; `soft`: half a texel or more.
fn shape(kind: &str, p: Vec2, soft: f32, seed: f32) -> Shape {
    match kind {
        "cut" => Shape::broken(slash(p, 0.48, 0.028, 0.5, seed), 0.028, soft, 0.028),
        "gash" => {
            let mut s = Shape::broken(slash(p, 0.48, 0.1, 0.4, seed), 0.07, soft, 0.07);
            s.uneven = s.core * 0.6;
            s
        }
        "stitches" => {
            let mut s = Shape::broken(slash(p, 0.46, 0.011, 0.5, seed), 0.02, soft, 0.012);
            let step = 0.105;
            let i = (p.x / step).round().clamp(-4.0, 4.0);
            let lean = (chance(i, seed + 4.0) - 0.5) * 0.35;
            let half = 0.06 + 0.02 * chance(i, seed + 5.0);
            let off = p.x - i * step - lean * p.y;
            let long = p.y.abs() - half;
            let thin = 0.0075f32.max(soft * 0.9);
            s.thread = ramp(thin + soft, thin - soft * 0.5, off.abs()) * ramp(soft, -soft, long);
            // Where it goes in and comes out.
            let end = Vec2::new(off, long).length();
            s.near = s.near.max(ramp(0.05, 0.005, end) * 0.9);
            s.lip = s.lip.max(ramp(0.03, 0.0, end));
            s
        }
        "scratches" => (0..4).fold(Shape::default(), |all, i| {
            let i = i as f32;
            let (a, b) = (chance(i, seed + 6.0), chance(i, seed + 7.0));
            let half = (0.36 + 0.12 * a) * if i == 0.0 || i == 3.0 { 0.85 } else { 1.0 };
            let q = Vec2::new(p.x - (b - 0.5) * 0.1, p.y - (i - 1.5) * 0.17 - (a - 0.5) * 0.04 - p.x * (b - 0.5) * 0.08);
            // Here and there it only grazed.
            let skip = ramp(0.2, 0.42, noise(Vec2::new(q.x * 9.0, i * 5.0 + 0.5), seed));
            let mut s = Shape::broken(slash(q, half, 0.017, 0.8, seed + i), 0.016, soft, 0.013);
            (s.core, s.deep) = (s.core * (0.25 + 0.75 * skip), s.deep * skip);
            all.with(s)
        }),
        "scrape" => {
            let inside = patch(p, Vec2::new(0.48, 0.3), 1.0, seed);
            let streaks = noise(Vec2::new(p.x * 5.0, p.y * 60.0), seed) * 0.6 + noise(Vec2::new(p.x * 14.0, p.y * 110.0), seed + 1.0) * 0.4;
            let much = ramp(-0.02, 0.12, inside);
            let core = ramp(0.62, 0.3, streaks + 0.35 * (1.0 - much)) * much;
            Shape { core: core * 0.85, deep: 0.006 * core, lip: 0.0, near: ramp(-0.1, 0.06, inside), uneven: 0.3 * core, ..Default::default() }
        }
        "hole" => {
            let r = 0.2 * (1.0 + (rough(p.normalize_or_zero() * 2.2 + 9.0, seed) - 0.5) * 0.3) + (rough(p * 16.0, seed + 1.0) - 0.5) * 0.09;
            let inside = r - p.length();
            // Round at its bottom, not a cone.
            let mut s = Shape::broken(inside, 0.2, soft, 0.13);
            s.uneven = s.core;
            s.bruise = ramp(-0.28, -0.04, inside) * 0.45;
            s
        }
        "bite" => {
            let mut all = Shape::default();
            for i in 0..14 {
                let (upper, k) = (i < 7, (i % 7) as f32 - 3.0);
                let turn = k * 0.36;
                let at = Vec2::new(turn.sin() * 0.4, turn.cos() * 0.33 + 0.03) * if upper { Vec2::ONE } else { Vec2::new(0.88, -1.0) };
                let off = Vec2::new(chance(i as f32, seed) - 0.5, chance(i as f32, seed + 1.0) - 0.5) * 0.03;
                let q = Vec2::from_angle(if upper { turn } else { -turn }).rotate(p - at - off);
                // The eye teeth go deepest.
                let far = if k.abs() == 2.0 { 1.35 } else { 0.8 + 0.3 * chance(i as f32, seed + 2.0) };
                let half = Vec2::new(0.042, 0.026) * far;
                let inside = (1.0 - (q / half).length() + (rough(q * 40.0, seed + i as f32) - 0.5) * 0.7) * half.y;
                all = all.with(Shape::broken(inside, 0.025, soft, 0.022 * far));
            }
            all.bruise = ramp(1.25, 0.6, (p / Vec2::new(0.45, 0.4)).length()) * (0.3 + 0.5 * rough(p * 6.0, seed));
            all
        }
        "burn" => {
            let inside = patch(p, Vec2::new(0.46, 0.36), 1.1, seed);
            let raw = ramp(0.02, 0.14, inside + (rough(p * 11.0, seed + 3.0) - 0.5) * 0.3);
            Shape { core: raw * 0.8, deep: 0.01 * raw, lip: ramp(-0.05, 0.01, inside) * 0.6, near: ramp(-0.09, 0.03, inside), uneven: ramp(-0.02, 0.05, inside), ..Default::default() }
        }
        "sores" => (0..9).fold(Shape::default(), |all, i| {
            let i = i as f32;
            // Spread evenly round the middle, not in rings.
            let (turn, far) = (i * 2.4 + chance(i, seed) * 0.9, (i / 9.0).sqrt() * 0.4);
            let r = 0.025 + 0.05 * chance(i, seed + 1.0).powi(2);
            let q = p - Vec2::from_angle(turn) * far * Vec2::new(1.0, 0.85);
            let inside = r * (1.0 + (rough(q * 14.0 + i * 3.0, seed) - 0.5) * 0.8) - q.length();
            let mut s = Shape::broken(inside, r * 0.6, soft, r * 0.3);
            s.uneven = s.core * 0.5;
            all.with(s)
        }),
        "bruise" => {
            let inside = patch(p, Vec2::new(0.48, 0.38), 0.9, seed);
            Shape { bruise: ramp(-0.12, 0.26, inside) * (0.5 + 0.6 * rough(p * 6.0, seed + 5.0)), ..Default::default() }
        }
        _ => Shape::default(),
    }
}

/// A wound ready to be looked at anywhere: where its blood runs from is found once.
pub(crate) struct Wound {
    kind: String,
    how: How,
    /// Where a run starts, as the skin lies flat, how long and how wide it is (metres).
    runs: Vec<(Vec2, f32, f32)>,
}

/// The longest blood runs, in metres.
const RUN: f32 = 0.12;

impl Wound {
    /// `lie`: from a place on the wound, in metres, to where that is on the skin laid flat.
    pub fn new(kind: &str, how: How, lie: impl Fn(Vec2) -> Vec2) -> Wound {
        let high = KINDS.iter().find(|k| k.0 == kind).map_or(1.0, |k| k.2);
        let want = if how.blood > 0.3 { ((how.blood - 0.3) * 10.0).ceil() as usize } else { 0 };
        let runs = (0..80)
            .map(|i| (i as f32, Vec2::new(chance(i as f32, how.seed + 11.0) - 0.5, (chance(i as f32, how.seed + 12.0) - 0.5) * high)))
            .filter(|(_, p)| shape(kind, *p, 0.004, how.seed).core > 0.5)
            .take(want)
            .map(|(i, p)| {
                let long = (0.25 + 0.75 * chance(i, how.seed + 13.0)) * (how.blood - 0.3) / 0.7 * (how.size * 1.6).min(RUN);
                (lie(p * how.size), long, 0.0007 + 0.0013 * chance(i, how.seed + 14.0))
            })
            .collect();
        Wound { kind: kind.into(), how, runs }
    }

    /// How far from its middle it can be seen.
    pub fn reach(kind: &str, how: &How) -> f32 {
        let high = KINDS.iter().find(|k| k.0 == kind).map_or(1.0, |k| k.2);
        how.size * Vec2::new(1.0, high).length() * 0.62 + how.size * 0.12 + if how.blood > 0.3 { (how.size * 1.6).min(RUN) } else { 0.0 } + 0.004
    }

    /// Blood at a place on the skin laid flat, over what is round the wound.
    fn run(&self, at: Vec2, texel: f32) -> f32 {
        self.runs.iter().map(|(from, long, wide)| {
            let down = from.y - at.y;
            let sway = (noise(Vec2::new(down * 90.0, 0.5), self.how.seed + from.x) - 0.5) * 0.005 * (down / 0.02).clamp(0.0, 1.0);
            // It thins as it goes, and ends in a drop.
            let k = (down / long.max(1e-4)).clamp(0.0, 1.0);
            let wide = wide * (1.0 - 0.45 * k + 0.7 * ramp(0.82, 0.96, k));
            let off = Vec2::new(at.x - from.x - sway, (down - long).max(0.0).max(-down)).length();
            // Finer than a texel it is fainter.
            ramp(wide.max(texel * 0.5) + texel * 0.5, wide.max(texel * 0.5) - texel * 0.5, off) * (wide / (texel * 0.5)).min(1.0)
        }).fold(0.0, f32::max)
    }

    /// What it does to skin of this colour. `p`: on the wound, `flat`: on the skin, in metres.
    pub fn at(&self, p: Vec2, flat: Vec2, texel: f32, skin: [f32; 3]) -> Option<Mark> {
        let h = &self.how;
        let soft = (texel * 0.6 / h.size).max(0.004);
        let q = p / h.size;
        let s = shape(&self.kind, q, soft, h.seed);
        let old = h.healed;
        // Open, then a scab, then a scar, first pink and pale in the end.
        let open = 1.0 - ramp(0.08, 0.3, old);
        let scar = ramp(0.4, 0.62, old);
        let scab = 1.0 - open - scar.min(1.0 - open);
        let pale = ramp(0.65, 1.0, old);
        let grain = rough(p * 900.0, h.seed + 3.0);
        let bloody = if s.core + s.lip + s.near > 0.0 || !self.runs.is_empty() {
            let smear = h.blood * 1.25 * s.near * (0.55 + 0.45 * s.lip) + (rough(q * 13.0, h.seed + 8.0) - 0.5) * 0.9;
            (ramp(0.5, 0.75, smear) * ramp(0.0, 0.2, h.blood) * 0.9).max(self.run(flat, texel)) * (1.0 - ramp(0.3, 0.5, old))
        } else {
            0.0
        };
        if s.core + s.lip + s.near + s.thread + s.bruise + s.uneven + bloody < 0.004 {
            return None;
        }

        let red = h.color.unwrap_or([0.44, 0.035, 0.035]);
        // How sore skin differs from the rest: by what blood under it lets through.
        let flush: [f32; 3] = match h.color {
            None => [1.0, 0.6, 0.58],
            Some(c) => c.map(|v| 1.0 - (1.0 - v) * 0.5),
        };
        let mut c = skin;
        let mut mix = |to: [f32; 3], k: f32| (0..3).for_each(|i| c[i] += (to[i] - c[i]) * k.clamp(0.0, 1.0));
        let by = |c: [f32; 3], k: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| c[i] * k[i]) };
        let much = h.much;
        // A bruise goes from purple over green to yellow, and is gone.
        let blue = match h.color { None => [0.48, 0.38, 0.5], Some(c) => c.map(|v| 0.35 + 0.4 * v) };
        let turned: [f32; 3] = std::array::from_fn(|i| blue[i] + ([0.86, 0.8, 0.5][i] - blue[i]) * ramp(0.15, 0.7, old));
        mix(by(skin, turned), s.bruise * much * (1.0 - ramp(0.6, 1.0, old)));
        mix(by(skin, flush), s.near * h.sore * much * (1.0 - ramp(0.35, 0.85, old)) * 0.95);
        mix(by(skin, flush), s.lip * (0.35 + 0.4 * h.sore) * much * (1.0 - pale));
        // A scar has none of the skin's own tone: pink while young, then light.
        let healed = (s.core.max(s.lip * 0.45) * (1.0 - 0.45 * s.uneven * grain)) * scar * much;
        let light: [f32; 3] = std::array::from_fn(|i| { let grey = skin.iter().sum::<f32>() / 3.0; let v = skin[i] * 0.8 + grey * 0.2; v + (1.0 - v) * 0.2 });
        let pink = by(skin, flush.map(|v| 0.25 + 0.75 * v));
        mix(std::array::from_fn(|i| pink[i] + (light[i] - pink[i]) * pale), healed * 0.85);
        // Open: raw at the edge and darker the deeper.
        let far = (s.deep / 0.07).min(1.0) * h.depth.min(1.4);
        let raw: [f32; 3] = std::array::from_fn(|i| { let edge = red[i] * 0.75 + skin[i] * 0.42; (edge + (red[i] * 0.42 - edge) * (0.25 + 0.75 * far).min(1.0)) * (0.8 + 0.4 * grain) });
        mix(raw, s.core * open * much);
        let crust: [f32; 3] = std::array::from_fn(|i| (red[i] * 0.3 + [0.13, 0.085, 0.055][i]) * (0.6 + 0.9 * grain));
        mix(crust, s.core * scab * much * 0.95);
        // Blood darkens as it dries.
        mix(red.map(|v| v * (0.95 - 0.5 * ramp(0.05, 0.3, old))), bloody * 0.93 * much);
        let sewn = s.thread * (1.0 - ramp(0.55, 0.6, old));
        mix([0.07, 0.07, 0.09], sewn);

        let size = h.size * h.depth * much;
        let swell = s.lip * (1.0 - s.core) * (0.011 * (1.0 - pale) + 0.004);
        let height = (-s.deep * open * 0.85 + swell + s.core * scab * (0.004 + 0.01 * grain) + s.core * scar * (0.009 - 0.005 * pale) + s.uneven * (rough(q * 26.0, h.seed + 9.0) - 0.5) * 0.03 * (0.4 + 0.6 * (1.0 - scab))) * size + sewn * 0.0007 + bloody * 0.0002;
        let wet = (s.core * open * 0.85).max(bloody * (1.0 - ramp(0.05, 0.3, old))) * much;
        let dry = s.core * scab * much;
        let shiny = healed * 0.6;
        let gloss = wet.max(dry).max(shiny).max(sewn);
        let rough = if sewn > 0.5 { 0.6 } else if wet >= dry && wet >= shiny { 0.2 + 0.25 * s.deep.min(0.1) / 0.1 * s.core } else if dry >= shiny { 0.85 } else { 0.42 };
        Some(Mark { color: c, height, gloss, rough, shut: s.core * open * far * 0.6 * much })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn how(healed: f32) -> How {
        How { size: 0.08, much: 1.0, depth: 1.0, blood: 0.0, sore: 0.5, healed, seed: 0.3, color: None }
    }

    fn over(kind: &str, how: How) -> Vec<(Vec2, Mark)> {
        let w = Wound::new(kind, how, |p| p);
        (0..100 * 100).filter_map(|i| { let p = Vec2::new((i % 100) as f32 - 49.5, (i / 100) as f32 - 49.5) * 0.001 * 2.0; Some((p, w.at(p, p, 0.0005, [0.8, 0.6, 0.5])?)) }).collect()
    }

    #[test]
    fn every_kind_marks_the_skin_within_its_reach() {
        for (id, label, _) in KINDS {
            assert_eq!((kind(label), kind(id)), (Some(id), Some(id)));
            for healed in [0.0, 0.35, 0.7] {
                let all = over(id, how(healed));
                assert!(all.len() > 20, "{id} {healed}: {}", all.len());
                for (p, m) in &all {
                    assert!(p.length() <= Wound::reach(id, &how(healed)), "{id} at {p}");
                    assert!(m.color.iter().chain([&m.gloss, &m.rough, &m.shut]).all(|v| (0.0..=1.0).contains(v)) && m.height.abs() < 0.03, "{id} {m:?}");
                }
            }
        }
        assert_eq!(kind("dragon"), None);
    }

    /// Open it goes into the skin and is wet; a scar stands out of it and is lighter.
    #[test]
    fn it_heals() {
        for id in ["cut", "gash", "scratches", "sores"] {
            let (open, scar) = (over(id, how(0.0)), over(id, how(1.0)));
            let low = open.iter().min_by(|a, b| a.1.height.total_cmp(&b.1.height)).unwrap().1;
            let high = scar.iter().max_by(|a, b| a.1.height.total_cmp(&b.1.height)).unwrap().1;
            assert!(low.height < -0.0005 && low.rough < 0.5 && low.color[1] < 0.3, "{id} {low:?}");
            assert!(high.height > 0.0001 && high.color[1] > 0.6, "{id} {high:?}");
        }
    }

    #[test]
    fn blood_runs_down_whichever_way_it_is_turned() {
        let bled = How { blood: 1.0, ..how(0.0) };
        let turned = Wound::new("cut", bled, |p| Vec2::new(p.y, -p.x));
        assert!(turned.runs.len() >= 4);
        let low = turned.runs.iter().map(|r| r.0.y - r.1).fold(0.0, f32::min);
        assert!(low < -0.05, "{low}");
        for (from, long, _) in &turned.runs {
            let at = *from - Vec2::Y * long * 0.5;
            assert!((-6..=6).any(|i| turned.run(at + Vec2::X * i as f32 * 0.0008, 0.0005) > 0.5));
        }
        assert!(Wound::new("bruise", bled, |p| p).runs.is_empty() && Wound::new("cut", how(0.0), |p| p).runs.is_empty());
    }
}
