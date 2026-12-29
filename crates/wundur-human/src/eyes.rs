//! What is drawn on the eyes: a dark ring round the iris, light in its lower half, the shadow of
//! the upper lid and a catchlight, each by a slider and none of them at 0.

use wundur_render::glam::{Vec2, Vec3};

use crate::hairdo::smooth;

/// What a person can change about how the eyes are drawn: the "Eyes" sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Drawn {
    ring: f32,
    glow: f32,
    lid: f32,
    catch: f32,
    size: f32,
    side: f32,
    cloudy: f32,
    yellow: f32,
    blood: f32,
}

/// One eye as it is now, in metres: the middle of its iris, how large that is, and the edge of
/// the lid over it.
pub(crate) struct Eye {
    pub middle: Vec3,
    pub iris: f32,
    pub lid: Option<Lid>,
}

/// How high the upper lid's edge is at `EDGES` places across an eye, seen from the front.
pub(crate) struct Lid {
    from: f32,
    step: f32,
    high: Vec<f32>,
}

const EDGES: usize = 64;

impl Lid {
    /// Of the lids round the eye whose places are `ball`: up from under the iris, the first skin
    /// after the open eye.
    pub fn new(ball: &[Vec3], middle: Vec3, iris: f32, lids: &[[Vec3; 3]]) -> Lid {
        let (lo, hi) = ball.iter().fold((Vec3::MAX, Vec3::MIN), |r, p| (r.0.min(*p), r.1.max(*p)));
        let (c, r) = ((lo + hi) * 0.5, (hi.x - lo.x) * 0.5);
        let step = 2.0 * r / (EDGES - 1) as f32;
        let covered = |x: f32, y: f32| {
            let q = Vec2::new(x, y);
            let front = c.z + (r * r - q.distance_squared(c.truncate())).max(0.0).sqrt();
            lids.iter().any(|t| {
                let p = t.map(Vec3::truncate);
                let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
                let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
                area.abs() > 1e-12 && k.iter().all(|k| *k >= -1e-4) && t[0].z * k[0] + t[1].z * k[1] + t[2].z * k[2] > front - 1e-4
            })
        };
        const UP: f32 = 0.0002;
        let high: Vec<Option<f32>> = (0..EDGES)
            .map(|i| {
                let x = lo.x + step * i as f32;
                let mut open = false;
                (0..(iris * 3.5 / UP) as usize).map(|k| middle.y - iris * 1.5 + UP * k as f32).find(|y| {
                    let c = covered(x, *y);
                    open |= !c;
                    open && c
                })
            })
            .collect();
        // Where there is no edge, that of the nearest place with one; and smooth.
        let near = |i: usize| (0..EDGES).flat_map(|d| [i.checked_sub(d), Some(i + d)]).flatten().find_map(|j| *high.get(j)?).unwrap_or(f32::MAX);
        let known: Vec<f32> = (0..EDGES).map(near).collect();
        let high = (0..EDGES).map(|i| { let r = i.saturating_sub(2)..(i + 3).min(EDGES); known[r.clone()].iter().sum::<f32>() / r.len() as f32 }).collect();
        Lid { from: lo.x, step, high }
    }

    fn at(&self, x: f32) -> f32 {
        let x = ((x - self.from) / self.step).clamp(0.0, (EDGES - 1) as f32);
        let i = (x as usize).min(EDGES - 2);
        self.high[i] + (self.high[i + 1] - self.high[i]) * (x - i as f32)
    }
}

impl Drawn {
    pub fn of(s: &crate::Settings) -> Drawn {
        let mut d = Drawn { ring: s.of("eye_ring"), glow: s.of("iris_light"), lid: s.of("lid_shadow"), catch: s.of("eye_light"), cloudy: (s.of("eye_cloudy") + 0.2 * crate::aged::years(s)).min(1.0), yellow: (s.of("eye_yellow") + 0.16 * crate::aged::years(s)).min(1.0), blood: s.of("eye_bloodshot"), ..Drawn::default() };
        if crate::toon::reshaped(s) {
            // No life in a clouded eye: a cartoon's catchlight is what says so.
            d.catch *= 1.0 - 0.9 * d.cloudy;
        }
        if d.catch > 0.0 {
            (d.size, d.side) = (s.of("eye_light_size"), s.of("eye_light_side"));
        }
        d
    }

    /// Whether where the lids are matters.
    pub fn is_under_lid(&self) -> bool {
        self.lid > 0.0 || self.catch > 0.0
    }

    /// The colour of a place on the eye before the lids shade it: `out` from the middle of the
    /// iris, as a share of it.
    pub fn iris(&self, c: [f32; 3], at: Vec3, out: f32, eye: &Eye) -> [f32; 3] {
        let low = (eye.middle.y - at.y) / eye.iris;
        // A crescent under the pupil, inside the ring.
        let glow = self.glow * smooth(0.1, 0.75, low) * smooth(0.42, 0.58, out) * smooth(0.98, 0.84, out);
        let ring = self.ring * smooth(0.74, 0.92, out) * smooth(1.1, 1.0, out);
        let mut c = c.map(|c| (c * (1.0 + 1.3 * glow) + 16.0 * glow) * (1.0 - 0.85 * ring));
        if self.yellow > 0.0 {
            // Most in the corners.
            let k = self.yellow * smooth(0.94, 1.08, out) * (0.7 + 0.3 * smooth(1.2, 2.2, out));
            c = [0, 1, 2].map(|i| c[i] * (1.0 - k * [0.04, 0.17, 0.56][i]));
        }
        if self.blood > 0.0 {
            let k = self.blood * smooth(0.98, 1.12, out);
            let red = k * (0.16 + 0.34 * smooth(1.05, 2.0, out));
            let vein = 0.85 * k * veins((at - eye.middle).truncate() / eye.iris, out, eye.middle.x > 0.0);
            let red = red + (1.0 - red) * vein;
            c = [0, 1, 2].map(|i| c[i] * (1.0 - red * [0.16, 0.78, 0.76][i]));
        }
        if self.cloudy > 0.0 {
            // A veil: the pupil and the iris's pattern show through less and less.
            let k = self.cloudy * smooth(1.08, 0.86, out);
            c = [0, 1, 2].map(|i| c[i] + ([166.0, 176.0, 180.0][i] - c[i]) * 0.84 * k);
        }
        c
    }

    /// And after: the lid's shadow, then the catchlight over everything.
    pub fn over(&self, c: [f32; 3], at: Vec3, eye: &Eye) -> [f32; 3] {
        let mut c = c;
        if let Some(l) = eye.lid.as_ref().filter(|_| self.lid > 0.0) {
            let under = (l.at(at.x) - at.y) / eye.iris;
            let k = self.lid * smooth(0.62, 0.44, under);
            // Warm, as the lids' own shade is.
            c = [0, 1, 2].map(|i| c[i] * (1.0 - k * [0.58, 0.68, 0.66][i]));
        }
        if self.catch > 0.0 {
            let d = (at - eye.middle).truncate() / eye.iris;
            let r = 0.21 * (1.0 + 0.6 * self.size);
            let x = 0.42 * self.side;
            // It shows under a low lid, and its dark edge.
            let top = eye.lid.as_ref().map_or(1.0, |l| (l.at(eye.middle.x + x * eye.iris) - eye.middle.y) / eye.iris);
            let to = Vec2::new(x, (top - 1.3 * r).clamp(0.0, 0.36));
            let dot = |to: Vec2, r: f32| smooth(r + 0.04, r - 0.04, d.distance(to));
            // The small one across from it is what makes an eye look wet.
            let k = self.catch * dot(to, r).max(0.55 * dot(-to * 0.95, r * 0.42));
            c = [0, 1, 2].map(|i| c[i] + ([255.0, 252.0, 246.0][i] - c[i]) * k);
        }
        c
    }
}

/// How much of a vein is at a place on the white, `d` from the middle of the iris in its own
/// size: thin ones that wander in from the corners and stop short of it.
fn veins(d: Vec2, out: f32, left: bool) -> f32 {
    const MANY: usize = 44;
    let turn = d.y.atan2(d.x);
    let mut most = 0.0f32;
    for i in 0..MANY {
        // Uneven, and not the same in both eyes.
        let any = |k: usize| crate::skin::grain(i * 7 + k, 91 + left as usize) + 0.5;
        // Most lie near the level of the iris, where the eye is open.
        let side = if i % 2 == 0 { 0.0 } else { std::f32::consts::PI };
        let from = side + (any(0) - 0.5) * 1.9;
        let bend = (0.10 * (out * (4.0 + 3.0 * any(1)) + 6.0 * any(2)).sin() + 0.035 * (out * 17.0 + 6.0 * any(3)).sin()) / out.max(1.0);
        let end = 1.05 + 0.55 * any(4);
        // One forks on its way out.
        let fork = (0.16 * (out - end - 0.35).max(0.0)) * if any(5) > 0.5 { 1.0 } else { -1.0 };
        for (k, strong) in [(0.0, 1.0), (fork, 0.7)] {
            let mut a = turn - from - bend - k;
            a -= (a / std::f32::consts::TAU).round() * std::f32::consts::TAU;
            let wide = 0.017 + 0.03 * smooth(end, end + 1.0, out) * (0.4 + any(6));
            most = most.max(strong * smooth(wide * 1.6, wide * 0.3, a.abs() * out) * smooth(end, end + 0.3, out) * (0.6 + 0.4 * any(7)));
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use crate::{Human, Settings, Wear};

    /// A veil lies on the iris and leaves the white; yellow and blood are on the white alone.
    #[test]
    fn cloud_is_on_the_iris_and_yellow_and_blood_on_the_white() {
        let eyes = |s: Settings| {
            let mut h = Human::new(s);
            h.dress(&Wear::default().with("eyes", "brown"));
            h.paint();
            let i = h.slots().position(|s| s == "eyes").unwrap();
            let t = h.model.images[h.model.materials[1 + i].base_tex.as_ref().unwrap().image.unwrap()].as_ref().unwrap();
            (t.levels[0].1 as usize, t.levels[0].2.clone())
        };
        let d = Settings::default();
        let (n, was) = eyes(d);
        for (id, on_iris) in [("eye_cloudy", true), ("eye_yellow", false), ("eye_bloodshot", false)] {
            let (_, px) = eyes(d.with(id, 1.0));
            for eye in 0..2 {
                // How many texels changed on the iris, its soft edge with it, and off it.
                let mut changed = [0; 2];
                for (i, (a, b)) in px.as_chunks::<4>().0.iter().zip(was.as_chunks::<4>().0).enumerate() {
                    let (x, y) = (i % (2 * n), i / (2 * n));
                    if x / n == eye && a != b {
                        let out = ((x % n) as f32 + 0.5 - n as f32 / 2.0).hypot(y as f32 + 0.5 - n as f32 / 2.0) / n as f32;
                        changed[(out > 0.22) as usize] += 1;
                    }
                }
                let (there, not) = if on_iris { (changed[0], changed[1]) } else { (changed[1], changed[0]) };
                println!("{id} {eye}: {changed:?}");
                assert!(there > 1000 && (!on_iris || not == 0), "{id}: {changed:?}");
            }
        }
    }

    /// Each is drawn where it belongs, on both eyes, and at 0 the eyes are as they were.
    #[test]
    fn what_is_drawn_on_the_eyes_is_in_its_place() {
        let eyes = |s: Settings| {
            let mut h = Human::new(s);
            h.dress(&Wear::default().with("eyes", "brown"));
            h.paint();
            let i = h.slots().position(|s| s == "eyes").unwrap();
            let t = h.model.images[h.model.materials[1 + i].base_tex.as_ref().unwrap().image.unwrap()].as_ref().unwrap();
            t.levels[0].2.clone()
        };
        let d = Settings::default();
        let was = eyes(d);
        // Without a catchlight its size and side do nothing.
        assert!(eyes(d.with("eye_light_size", 1.0).with("eye_light_side", -1.0)) == was);
        let light = |px: &[u8], x: usize, y: usize| px[(y * 1024 + x) * 4..][..3].iter().map(|c| *c as i32).sum::<i32>();
        let sum = |px: &[u8], mid: usize, r: std::ops::Range<f32>| -> i32 {
            (0..512 * 512).map(|i| (i % 512, i / 512)).filter(|(x, y)| r.contains(&((*x as f32 - 255.5).hypot(*y as f32 - 255.5) / 102.4))).map(|(x, y)| light(px, mid + x, y)).sum()
        };
        let ring = eyes(d.with("eye_ring", 1.0));
        let lit = eyes(d.with("eye_light", 1.0));
        let low = eyes(d.with("lid_shadow", 1.0));
        let glow = eyes(d.with("iris_light", 1.0));
        for eye in [0, 512] {
            assert!(sum(&ring, eye, 0.9..1.0) < sum(&was, eye, 0.9..1.0) / 2);
            assert_eq!(sum(&ring, eye, 0.0..0.7), sum(&was, eye, 0.0..0.7));
            assert!(sum(&lit, eye, 0.0..0.9) > sum(&was, eye, 0.0..0.9) && sum(&lit, eye, 1.1..2.0) == sum(&was, eye, 1.1..2.0));
            assert!(sum(&glow, eye, 0.6..0.9) > sum(&was, eye, 0.6..0.9) && sum(&glow, eye, 0.0..0.4) == sum(&was, eye, 0.0..0.4));
            // The shadow is at the lid, and the lower half of the iris has none of it.
            assert!(sum(&low, eye, 0.0..2.0) < sum(&was, eye, 0.0..2.0));
            let changed = |x: usize, y: usize| light(&low, eye + x, y) != light(&was, eye + x, y);
            let (a, b) = ((0..512).filter(|i| changed(256, *i)).count(), 512);
            assert!(a > 0 && a < b / 2, "{a}");
        }
        assert!(low.iter().zip(&was).all(|(a, b)| a <= b));
    }
}
