//! Brows: where they sit and how they are shaped, whichever are worn, and the ones Wundur draws
//! itself, one solid stroke each. A brow is laid out on the packed body's face as a middle line
//! and how far each place is from it, moved as the sliders say, and put back on the skin: it
//! then follows any face as the skin under it does.

use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::data::Body;
use crate::hairdo::{MIDDLE, Made, round, smooth};

/// What a person can change about the brows: the "Brows" sliders. All zero: as they were made.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Shape {
    lift: f32,
    apart: f32,
    thick: f32,
    long: f32,
    inner: f32,
    outer: f32,
    arch: f32,
    /// How far their inner ends are drawn out thin and fade into the skin.
    pub soft: f32,
    /// How thin both ends are drawn out.
    taper: f32,
    /// How much they are drawn as hairs and not one stroke.
    pub hairs: f32,
    /// How much further they stand off the skin.
    off: f32,
}

impl Shape {
    pub fn of(s: &crate::Settings) -> Shape {
        // A cartoon's go on top of how they are, whatever that is.
        let toon = s.of("toon_brows");
        // Lifted, but for those that hang.
        let up = 0.6 * toon * (1.0 - s.of("lid_heavy").max(-s.of("brow_lift")).clamp(0.0, 1.0));
        Shape { lift: s.of("brow_lift") + up, apart: s.of("brow_apart"), thick: s.of("brow_thick") + 0.7 * toon, long: s.of("brow_long"), inner: s.of("brow_inner") + 0.1 * toon, outer: s.of("brow_outer"), arch: s.of("brow_arch") + 0.4 * toon, soft: s.of("brow_soft"), taper: s.of("brow_taper"), hairs: s.of("brow_hairs"), off: 0.018 * toon }
    }
}

/// How finely a brow's middle is known along it.
const STEPS: usize = 24;

/// A brow's middle line, in degrees from the skull's middle: where it starts and ends beside
/// the nose, and its height from the inner end to the outer.
struct Line {
    from: f32,
    to: f32,
    high: [f32; STEPS + 1],
}

impl Line {
    /// Through the middle of these places, on their left or right alike.
    fn of(at: &[(f32, f32)]) -> Line {
        let (from, to) = at.iter().fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p.0), r.1.max(p.0)));
        let near = |t: f32| {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for (_, el) in at.iter().filter(|p| ((p.0 - from) / (to - from) - t).abs() < 0.06) {
                (lo, hi) = (lo.min(*el), hi.max(*el));
            }
            (lo <= hi).then_some((lo + hi) * 0.5)
        };
        let mut high: [Option<f32>; STEPS + 1] = std::array::from_fn(|i| near(i as f32 / STEPS as f32));
        for i in 1..=STEPS {
            high[i] = high[i].or(high[i - 1]);
        }
        let known = high.map(|h| h.or(high[STEPS]).unwrap_or(0.0));
        // Smooth: the ends of a brow's mesh are ragged.
        let high = std::array::from_fn(|i| { let r = i.saturating_sub(2)..=(i + 2).min(STEPS); known[r.clone()].iter().sum::<f32>() / r.count() as f32 });
        Line { from, to, high }
    }

    fn at(&self, t: f32) -> f32 {
        let x = t.clamp(0.0, 1.0) * STEPS as f32;
        let i = (x as usize).min(STEPS - 1);
        self.high[i] + (self.high[i + 1] - self.high[i]) * (x - i as f32)
    }

    /// Where a place on it goes.
    fn lay(&self, (az, el): (f32, f32), s: &Shape) -> (f32, f32) {
        let long = self.to - self.from;
        let t = (az - self.from) / long;
        // The straight line between its ends, and how far it bows over that.
        let straight = self.high[0] + (self.high[STEPS] - self.high[0]) * t;
        let bow = self.at(t) - straight;
        let off = el - straight - bow;
        // From flat, through as it was, to twice as high; a brow without a bow gets one too.
        let bow = bow * (1.0 + s.arch) + if s.arch > 0.0 { s.arch * 5.0 * t * (1.0 - t) } else { 0.0 };
        let thick = if s.thick < 0.0 { 1.0 + 0.6 * s.thick } else { 1.0 + 1.1 * s.thick };
        let thick = thick * (1.0 - 0.72 * s.soft * smooth(0.42, 0.0, t));
        let thick = thick * (1.0 - 0.6 * s.taper * smooth(0.3, 0.0, t)) * (1.0 - 0.75 * s.taper * smooth(0.4, 1.0, t));
        let to = self.from + 4.0 * s.apart + t * long * (1.0 + 0.35 * s.long);
        let end = |t: f32| t.clamp(0.0, 1.0).powf(1.5);
        (to, straight + bow + off * thick + s.lift * 7.0 + s.inner * 8.0 * end(1.0 - t) - s.outer * 8.0 * end(t))
    }
}

/// Places of a brow made for the packed body, shaped, and as far off its skin as they were.
pub(crate) fn lay(places: &[Vec3], shape: Shape) -> Vec<Vec3> {
    let at: Vec<(f32, f32)> = places.iter().map(|p| round(*p)).map(|(az, el)| (az.abs(), el)).collect();
    let line = Line::of(&at);
    (places.iter().zip(&at))
        .map(|(p, from)| {
            let (az, el) = line.lay(*from, &shape);
            // It never crosses the nose to the other.
            let (was, to) = (on_skin(from.0, from.1), on_skin(az.max(1.0), el));
            let to = to + way(az, el) * ((*p - MIDDLE).length() - (was - MIDDLE).length() + shape.off);
            Vec3::new(to.x * p.x.signum(), to.y, to.z)
        })
        .collect()
}

/// How much of a brow is left at each of its places as its inner end fades out: all, or less.
pub(crate) fn fades(places: &[Vec3], soft: f32) -> Vec<f32> {
    let at: Vec<(f32, f32)> = places.iter().map(|p| round(*p)).map(|(az, el)| (az.abs(), el)).collect();
    let line = Line::of(&at);
    // Dark over light, what is mixed in looks lighter than it is: as much less is let through.
    at.iter().map(|p| 1.0 - (soft * (1.0 - smooth(-0.08, 0.42, (p.0 - line.from) / (line.to - line.from)))).powf(1.5)).collect()
}

fn way(az: f32, el: f32) -> Vec3 {
    let (a, e) = (az.to_radians(), el.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos())
}

/// A patch of the face: the body's places at its corners, and where those are.
type Patch = ([usize; 3], [Vec3; 3]);

/// The packed body's skin that way from the skull's middle, on the left of the face: how far,
/// the patch it is in, and how much of its second and third corner.
fn hit(az: f32, el: f32) -> Option<(f32, [usize; 3], f32, f32)> {
    static FACE: OnceLock<Vec<Patch>> = OnceLock::new();
    let face = FACE.get_or_init(|| {
        let near = |p: Vec3| { let (az, el) = round(p); (-8.0..85.0).contains(&az) && (-32.0..45.0).contains(&el) && p.y > 5.2 };
        let body = Body::get();
        let skin = &body.parts[0];
        body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).map(|t| (t, t.map(|v| body.base[v]))).filter(|t| t.1.iter().any(|p| near(*p))).collect()
    });
    let d = way(az, el);
    (face.iter())
        .filter_map(|(t, [a, b, c])| {
            let (e1, e2) = (*b - *a, *c - *a);
            let p = d.cross(e2);
            let det = e1.dot(p);
            let s = MIDDLE - *a;
            let q = s.cross(e1);
            let (u, v) = (s.dot(p) / det, d.dot(q) / det);
            (det.abs() > 1e-9 && u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002).then(|| (e2.dot(q) / det, *t, u, v))
        })
        .filter(|h| h.0 > 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

fn on_skin(az: f32, el: f32) -> Vec3 {
    MIDDLE + way(az, el) * hit(az, el).map_or(0.95, |h| h.0)
}

/// Brows as they are worn: where their middle line is, on any face.
pub(crate) struct Worn(Line);

impl Worn {
    pub fn new(id: &str) -> Worn {
        let places = crate::wear::item("brows", id).map_or_else(|| drawn().at.clone(), crate::wear::brow_places);
        Worn(Line::of(&places.iter().map(|p| round(*p)).map(|(az, el)| (az.abs(), el)).collect::<Vec<_>>()))
    }

    /// Along the left one, from its inner end (0) to its outer (1): where it is on the head's half
    /// of the skin's picture.
    pub fn on_face(&self, s: &crate::Settings) -> Vec<(Vec2, f32)> {
        static LAID: OnceLock<Vec<Vec2>> = OnceLock::new();
        let laid = LAID.get_or_init(|| {
            let mut laid = vec![Vec2::ZERO; Body::get().base.len()];
            Body::get().verts.iter().zip(crate::sheet::head()).filter(|x| x.1.x > 0.0).for_each(|(v, uv)| laid[*v as usize] = *uv);
            laid
        });
        let (line, shape) = (&self.0, Shape::of(s));
        (0..=8).filter_map(|i| {
            let t = 0.02 + 0.96 * i as f32 / 8.0;
            let (az, el) = line.lay((line.from + (line.to - line.from) * t, line.at(t)), &shape);
            let (_, [a, b, c], u, v) = hit(az.max(1.0), el)?;
            Some((laid[a] * (1.0 - u - v) + laid[b] * u + laid[c] * v, t))
        }).collect()
    }

    /// The left one's inner end, middle and outer end, on a mesh blended as `s` says.
    pub fn points(&self, s: &crate::Settings, pos: &[Vec3]) -> [Vec3; 3] {
        let (line, shape) = (&self.0, Shape::of(s));
        [0.02, 0.5, 0.98].map(|t| {
            let (az, el) = line.lay((line.from + (line.to - line.from) * t, line.at(t)), &shape);
            match hit(az.max(1.0), el) {
                Some((_, [a, b, c], u, v)) => pos[a] * (1.0 - u - v) + pos[b] * u + pos[c] * v,
                None => MIDDLE,
            }
        })
    }
}

/// Places along a drawn brow, and across it.
const ALONG: usize = 26;
const ACROSS: usize = 5;

/// The brows Wundur draws: thick at the inner end, blunt there, and drawn out to a point.
pub(crate) fn drawn() -> &'static Made {
    static MADE: OnceLock<Made> = OnceLock::new();
    MADE.get_or_init(|| {
        const FROM: f32 = 7.0;
        const TO: f32 = 43.0;
        let mut m = Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] };
        for side in [1.0f32, -1.0] {
            let first = m.at.len() as u32;
            for i in 0..ALONG {
                // Closer together at the ends, which are round.
                let t = 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / (ALONG - 1) as f32).cos();
                let (az, el) = (FROM + (TO - FROM) * t, -8.5 - 1.0 * t + 6.0 * t * (1.0 - t));
                let blunt = (1.0 - (1.0 - (t / 0.05).min(1.0)).powi(2)).sqrt();
                let wide = 1.35 * (0.35 + 0.65 * blunt) * (1.0 - 0.94 * smooth(0.45, 1.0, t));
                for j in 0..ACROSS {
                    let s = j as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0;
                    // A little fuller in the middle, its edges down on the skin.
                    let p = on_skin(az, el + s * wide) + way(az, el) * (0.012 + 0.012 * (1.0 - s * s));
                    m.at.push(Vec3::new(p.x * side, p.y, p.z));
                    m.uv.push(Vec2::new(t, 0.5 + 0.5 * s));
                }
            }
            for i in 0..ALONG as u32 - 1 {
                for j in 0..ACROSS as u32 - 1 {
                    let at = |i: u32, j: u32| first + i * ACROSS as u32 + j;
                    let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                    m.indices.extend(if side > 0.0 { [a, b, c, a, c, d] } else { [a, c, b, a, d, c] });
                }
            }
        }
        m.verts = (0..m.at.len()).collect();
        m
    })
}

/// Their picture: the colour chosen as it is, one flat stroke of it `n` wide, or drawn as hairs.
pub(crate) fn picture(n: u32, hairs: f32) -> image::RgbaImage {
    let l = 255.0 / crate::wear::LIGHTEST;
    if hairs <= 0.0 {
        return image::RgbaImage::from_pixel(n, n, image::Rgba([l as u8, l as u8, l as u8, 255]));
    }
    static STROKES: OnceLock<Vec<[f32; 2]>> = OnceLock::new();
    let drawn = STROKES.get_or_init(strokes);
    image::RgbaImage::from_fn(HAIRS, HAIRS, |x, y| {
        let [there, light] = drawn[(y * HAIRS + x) as usize];
        let c = (l * (1.0 - hairs * (1.0 - light))) as u8;
        image::Rgba([c, c, c, (255.0 * (1.0 - hairs * (1.0 - there))) as u8])
    })
}

/// How large the picture of the hairs is.
const HAIRS: u32 = 1024;

/// A brow drawn with a pointed brush, along it and across: how much of it is there, and how light.
/// At its inner end the hairs stand up, then lean outwards, and at its outer end lie along it.
fn strokes() -> Vec<[f32; 2]> {
    // As it lies on the face, in millimetres: how long it is, and from its middle to its edge.
    const LONG: f32 = 58.0;
    const WIDE: f32 = 3.6;
    let n = HAIRS as f32;
    let chance = |i: usize, k: u32| { let x = ((i as f32 + 1.0) * 12.9898 + k as f32 * 78.233).sin() * 43758.547; x - x.floor() };
    let wide = |t: f32| WIDE * (1.0 - 0.94 * smooth(0.45, 1.0, t));
    // What is under the hairs: thin at the edges, solid where the brow is too narrow for hairs.
    let mut px: Vec<[f32; 2]> = (0..HAIRS * HAIRS)
        .map(|i| {
            let (t, s) = ((i % HAIRS) as f32 / n, ((i / HAIRS) as f32 / n * 2.0 - 1.0).abs());
            let thin = smooth(0.72, 0.9, t);
            let low = smooth(0.0, 0.1, t);
            [(smooth(0.62, 0.34, s) * 0.8 * low).max(thin), 0.72 + 0.28 * thin]
        })
        .collect();
    const MANY: usize = 208;
    for i in 0..MANY {
        let t = (i as f32 + chance(i, 1)) / MANY as f32 * 0.93 + 0.01;
        let w = wide(t);
        // In four rows, those of the lowest first.
        let from = [-0.92, -0.45, 0.0, 0.4][i % 4] + 0.25 * (chance(i, 2) - 0.5);
        // Which way it goes: up, to along the brow; the upper ones bend down to it.
        let up = 78.0 - 58.0 * smooth(0.0, 0.4, t) - [0.0, 8.0, 20.0, 28.0][i % 4] * smooth(0.12, 0.45, t) + 14.0 * (chance(i, 3) - 0.5);
        let way = Vec2::from_angle(up.to_radians());
        let root = Vec2::new(t * LONG, from.max(-0.95) * w);
        // It ends inside the brow's own edge.
        let far = if way.y > 0.0 { (0.97 * w - root.y) / way.y } else { (0.97 * w + root.y) / -way.y };
        let long = (5.2 + 2.6 * chance(i, 4)).min(far.max(1.2)).min((LONG * 0.995 - root.x) / way.x.max(0.1));
        let thick = 0.3 + 0.16 * chance(i, 5);
        let light = 0.8 + 0.2 * chance(i, 6);
        let tip = root + way * long;
        let (x0, x1) = ((root.x - 1.0) / LONG * n, (tip.x + 1.0) / LONG * n);
        for x in x0.max(0.0) as u32..(x1.max(0.0) as u32).min(HAIRS) {
            let at = (x as f32 + 0.5) / n;
            for y in 0..HAIRS {
                let p = Vec2::new(at * LONG, ((y as f32 + 0.5) / n * 2.0 - 1.0) * wide(at));
                let along = ((p - root).dot(way) / long).clamp(0.0, 1.0);
                // Thickest near its root, and drawn out to a point.
                let r = thick * smooth(-0.25, 0.2, along) * (1.0 - along).powf(0.7);
                let k = smooth(r + 0.05, (r - 0.05).max(0.0), p.distance(root + way * (along * long)));
                if k > 0.0 {
                    let c = &mut px[(y * HAIRS + x) as usize];
                    *c = [c[0].max(k), c[1] + (light - c[1]) * k];
                }
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Human, Settings, Wear};

    /// Soft, the inner ends are thinner and fade out; the rest is as it was.
    #[test]
    fn inner_ends_taper_and_fade() {
        let at = &drawn().at;
        let soft = lay(at, Shape { soft: 1.0, ..Shape::default() });
        let plain = lay(at, Shape::default());
        let tall = |at: &[Vec3], i: usize| at[i * ACROSS].distance(at[i * ACROSS + ACROSS - 1]);
        assert!(tall(&soft, 3) < tall(&plain, 3) * 0.6);
        assert!((tall(&soft, ALONG / 2) - tall(&plain, ALONG / 2)).abs() < 0.01);
        let left = fades(at, 1.0);
        assert!(left[0] < 0.2 && left[(ALONG - 2) * ACROSS] == 1.0);
        assert!(fades(at, 0.0).iter().all(|k| *k == 1.0));
    }

    /// Each brow's own middle and extent, on their left: inner x, outer x, inner and outer
    /// height, thickness halfway.
    fn seen(set: &[(&str, f32)], id: &str) -> [f32; 5] {
        let mut s = Settings::default();
        set.iter().for_each(|(k, v)| { s.set(k, *v); });
        let mut h = Human::new(s);
        h.dress(&Wear::default().with("brows", id));
        let at = 1 + h.slots().position(|s| s == "brows").unwrap();
        let left: Vec<Vec3> = h.model.meshes[0].prims[at].positions.iter().filter(|p| p.x > 0.0).copied().collect();
        let (lo, hi) = left.iter().fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p.x), r.1.max(p.x)));
        // (Of a packed one's mesh, across a short run: it is a bent card.)
        let between = |a: f32, b: f32| left.iter().filter(move |p| (lo + (hi - lo) * a..=lo + (hi - lo) * b).contains(&p.x)).map(|p| p.y);
        let mean = |a: f32, b: f32| between(a, b).sum::<f32>() / between(a, b).count() as f32;
        let tall = between(0.3, 0.55).fold(f32::MIN, f32::max) - between(0.3, 0.55).fold(f32::MAX, f32::min);
        [lo, hi, mean(0.0, 0.15), mean(0.85, 1.0), tall]
    }

    #[test]
    fn each_brow_slider_does_what_it_says_to_drawn_and_packed_brows() {
        for id in ["base_brows", "eyebrow001"] {
            let was = seen(&[], id);
            let up = seen(&[("brow_lift", 1.0)], id);
            assert!(up[2] > was[2] + 0.004 && up[3] > was[3] + 0.004, "{id} {was:?} {up:?}");
            let apart = seen(&[("brow_apart", 1.0)], id);
            assert!(apart[0] > was[0] + 0.003, "{id} {was:?} {apart:?}");
            let long = seen(&[("brow_long", 1.0)], id);
            assert!(long[1] > was[1] + 0.003 && (long[0] - was[0]).abs() < 0.001, "{id} {was:?} {long:?}");
            let thick = seen(&[("brow_thick", 1.0), ("brow_arch", -1.0)], id);
            let flat = seen(&[("brow_arch", -1.0)], id);
            assert!(thick[4] > flat[4] * 1.4, "{id} {flat:?} {thick:?}");
            let sad = seen(&[("brow_inner", 1.0), ("brow_outer", 1.0)], id);
            assert!(sad[2] > was[2] + 0.005 && sad[3] < was[3] - 0.004, "{id} {was:?} {sad:?}");
        }
    }

    /// Thinner, both ends are and the middle is not; as hairs, the drawn ones have gaps at the
    /// edge and none along the middle.
    #[test]
    fn ends_thin_and_hairs_are_drawn() {
        let at = &drawn().at;
        let (thin, plain) = (lay(at, Shape { taper: 1.0, ..Shape::default() }), lay(at, Shape::default()));
        let tall = |at: &[Vec3], i: usize| at[i * ACROSS].distance(at[i * ACROSS + ACROSS - 1]);
        assert!(tall(&thin, 3) < tall(&plain, 3) * 0.6 && tall(&thin, ALONG - 5) < tall(&plain, ALONG - 5) * 0.5);
        assert!(tall(&thin, ALONG / 2) > tall(&plain, ALONG / 2) * 0.85);
        assert!(picture(16, 0.0).pixels().all(|p| p[3] == 255));
        let hairs = picture(16, 1.0);
        let there = |y: u32| (200..600).map(|x| hairs.get_pixel(x, y)[3] as u32).sum::<u32>() / 400;
        assert!(there(512) > 190 && there(60) < 235 && there(960) < 200, "{} {} {}", there(512), there(60), there(960));
        assert!([60, 960].iter().all(|y| (200..600).any(|x| hairs.get_pixel(x, *y)[3] < 40)));
    }
}
