//! What is worn on the face: masks over the nose, under the chin or hanging from an ear, a bandana,
//! glasses, goggles and an eyepatch. Each is worked out for the face as it is, so it lies on any.
//!
//! Lengths are shares of the head's size, in metres on the packed one: from the middle of the
//! skull, up, and their left to +x.

use std::f32::consts::{PI, TAU};

use wundur_render::glam::{Quat, Vec2, Vec3, Vec4};
use wundur_render::gltf::{Alpha, Lit, Material, Prim};

use crate::data::Body;
use crate::doc::{Color, Cut, Finish};
use crate::hairdo::smooth;
use crate::hats::{Form, Here, Made, Part, Sewn, Sheet, Spot, bump, line, stitches};

pub(crate) const MASK: &str = "mask";
pub(crate) const EYEWEAR: &str = "eyewear";
/// The lenses are a mesh of their own, so that one sees through them in a file too.
pub(crate) const LENSES: &str = "lenses";
pub(crate) const LABEL: &str = "Lenses";

/// Those there are: slot, id, name, and the colour each is unless another is chosen.
pub const KINDS: [(&str, &str, &str, Color); 7] = [
    (MASK, "base_mask", "Pleated mask", Color([150, 186, 204])),
    (MASK, "base_cup_mask", "Moulded mask", Color([212, 212, 208])),
    (MASK, "base_bandana", "Bandana", Color([142, 34, 36])),
    (EYEWEAR, "base_glasses", "Glasses", Color([28, 26, 26])),
    (EYEWEAR, "base_sunglasses", "Sunglasses", Color([22, 21, 22])),
    (EYEWEAR, "base_goggles", "Goggles", Color([66, 48, 36])),
    (EYEWEAR, "base_eyepatch", "Eyepatch", Color([26, 24, 24])),
];

pub fn is_gear(id: &str) -> bool {
    KINDS.iter().any(|k| k.1 == id)
}

pub(crate) fn has_lenses(id: &str) -> bool {
    matches!(id, "base_glasses" | "base_sunglasses" | "base_goggles")
}

/// The colour of one unless another is chosen.
pub fn usual_color(id: &str) -> Color {
    KINDS.iter().find(|k| k.1 == id).map_or(Color([60, 60, 60]), |k| k.3)
}

/// Where art goes on them, by the names tattoos have places by.
pub const PLACES: [&str; 4] = ["mask front", "left mask side", "right mask side", "eyepatch"];

/// Where a place on the face is: how far round from its front, how high (an angle, or for what hangs
/// a height) and how far out.
#[derive(Clone, Copy)]
struct Round {
    from: Vec3,
    level: bool,
}

impl Round {
    fn of(&self, p: Vec3) -> (f32, f32, f32) {
        let d = p - self.from;
        let flat = Vec2::new(d.x, d.z).length();
        if self.level { (d.x.atan2(d.z), d.y, flat) } else { (d.x.atan2(d.z), d.y.atan2(flat), d.length()) }
    }

    fn at(&self, az: f32, up: f32, far: f32) -> Vec3 {
        self.from + if self.level { Vec3::new(az.sin() * far, up, az.cos() * far) } else { way(az, up) * far }
    }
}

fn way(az: f32, up: f32) -> Vec3 {
    Vec3::new(az.sin() * up.cos(), up.sin(), az.cos() * up.cos())
}

/// Where the ray from `o` along `d` goes through a triangle, how far along, and whether it leaves by it.
fn through(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<(f32, bool)> {
    let (e, f) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(f);
    let det = e.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let s = o - t[0];
    let u = s.dot(p) / det;
    let q = s.cross(e);
    let v = d.dot(q) / det;
    (u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002).then(|| (f.dot(q) / det, e.cross(f).dot(d) > 0.0))
}

/// How far the face reaches from the middle of the mouth, every way.
struct Ball {
    from: Vec3,
    far: Vec<f32>,
}

impl Ball {
    const WAYS: usize = 72;
    const UPS: usize = 44;
    const LOW: f32 = -1.5;
    const STEP: f32 = 0.065;
    const STEEP: usize = 4;

    fn new(from: Vec3, tris: &[[Vec3; 3]]) -> Ball {
        let rows: Vec<usize> = (0..Self::UPS).collect();
        let rows = crate::wear::over(&rows, |row| {
            let up = Self::LOW + *row as f32 * Self::STEP;
            (0..Self::WAYS).map(|i| {
                let d = way(i as f32 / Self::WAYS as f32 * TAU, up);
                let hits = tris.iter().filter_map(|t| through(from, d, t)).filter(|h| h.1 && h.0 > 0.03);
                // Down past the jaw the ray goes on into the neck: there it is the first way out.
                if up < -0.6 { hits.map(|h| h.0).reduce(f32::min) } else { hits.map(|h| h.0).filter(|r| *r < 0.2).reduce(f32::max) }.unwrap_or(0.0)
            }).collect::<Vec<_>>()
        });
        let mut far: Vec<f32> = rows.into_iter().flatten().collect();
        // Straight down the ways out, if there are any, are of the throat, far below the chin. What is under a chin goes
        // back to the neck instead: only a little further there than where it is less steep.
        for i in (0..Self::STEEP * Self::WAYS).rev() {
            let most = far[i + Self::WAYS] * 1.03;
            if far[i] <= 0.0 || far[i] > most {
                far[i] = most;
            }
        }
        // Where there is no way out, as beside it.
        for i in 0..far.len() {
            if far[i] <= 0.0 {
                far[i] = if i >= Self::WAYS { far[i - Self::WAYS] } else { 0.06 };
            }
        }
        Ball { from, far }
    }

    fn at(&self, az: f32, up: f32) -> f32 {
        let a = (az / TAU).rem_euclid(1.0) * Self::WAYS as f32;
        let h = ((up - Self::LOW) / Self::STEP).clamp(0.0, Self::UPS as f32 - 1.001);
        let (i, j) = (a as usize, h as usize);
        let get = |i: usize, j: usize| self.far[j * Self::WAYS + i % Self::WAYS];
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        mix(mix(get(i, j), get(i + 1, j), a.fract()), mix(get(i, j + 1), get(i + 1, j + 1), a.fract()), h.fract())
    }

    /// `p`, out of the face by `off` at least.
    fn clear(&self, p: Vec3, off: f32) -> Vec3 {
        let r = Round { from: self.from, level: false };
        let (az, up, far) = r.of(p);
        r.at(az, up, far.max(self.at(az, up) + off))
    }
}

/// Cloth drawn tight over points: how far out it is each way from `from`.
struct Taut {
    from: Vec3,
    held: Vec<(Vec3, f32)>,
}

impl Taut {
    fn new(from: Vec3, over: &[Vec3], flat: bool) -> Taut {
        const N: usize = 900;
        let ways = (0..if flat { 180 } else { N }).map(|i| {
            if flat {
                return way(i as f32 / 180.0 * TAU, 0.0);
            }
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / N as f32;
            let a = i as f32 * 2.399_963_2;
            Vec3::new(a.sin() * (1.0 - y * y).sqrt(), y, a.cos() * (1.0 - y * y).sqrt())
        });
        Taut { from, held: ways.map(|d| (d, over.iter().map(|p| (*p - from).dot(d)).fold(0.0, f32::max))).collect() }
    }

    fn at(&self, d: Vec3) -> f32 {
        self.held.iter().filter_map(|(n, h)| { let k = n.dot(d); (k > 0.15).then(|| h / k) }).fold(f32::MAX, f32::min)
    }

    fn of(&self, p: Vec3) -> f32 {
        self.at((p - self.from).normalize_or(Vec3::Z))
    }
}

/// The head it is put on, in shares of its size.
struct Head {
    /// The skin without the ears; and with what is worn on the head, and on the trunk.
    skin: Vec<[Vec3; 3]>,
    hat: Vec<[Vec3; 3]>,
    /// Hair under what is pushed up on the head.
    hair: Vec<[Vec3; 3]>,
    cloth: Vec<[Vec3; 3]>,
    /// Behind each ear, from the front of its top round to under the lobe: their left's, their right's.
    ears: [[Vec3; 5]; 2],
    /// The middle and the front of each eye.
    eyes: [(Vec3, f32); 2],
}

/// Where hair goes round it.
enum Cover {
    /// Cloth over the face: a grid of how far out it is, from its low edge to its high one, `wide` round
    /// to each side.
    Cloth { round: Round, wide: f32, cols: usize, low: Vec<f32>, high: Vec<f32>, far: Vec<f32> },
    /// A strap round the head: how high and how far out it is each way, and half its width.
    Strap { up: Vec<f32>, far: Vec<f32>, half: f32 },
    /// Cloth hanging at one side: what is behind it from `lo` to `hi` (from front to back and up) is no further
    /// out than it is.
    Side { side: f32, lo: Vec2, hi: Vec2, far: f32 },
    /// An arm of glasses along one side: hair there that lies near it is under it.
    Arm { side: f32, path: Vec<Vec3>, half: f32 },
    /// Lenses: from the head to where each lies in front of them, their middles, and how large they are.
    Lenses { turn: Quat, from: Vec3, at: [Vec3; 2], half: Vec2, deep: f32 },
}

/// Something on a face.
pub(crate) struct Gear {
    id: &'static str,
    cut: Cut,
    mid: Vec3,
    size: f32,
    sheets: Vec<Sheet>,
    lenses: Option<(Vec<Vec3>, Vec<Vec3>)>,
    covers: Vec<Cover>,
    /// Whether what is lower goes with the neck and the chest, and from where to where down.
    loose: Option<(f32, f32, f32)>,
}

/// Round each lens and out from its middle.
const ROUND: usize = 48;
const OUT: usize = 2;

/// The lenses' triangles and places on a picture they don't have.
pub(crate) fn lens_mesh() -> (Vec<Vec2>, Vec<u32>) {
    let each = 1 + ROUND * OUT;
    let mut tris = vec![];
    for eye in 0..2 {
        let at = |ring: usize, k: usize| (eye * each + 1 + ring * ROUND + k % ROUND) as u32;
        for k in 0..ROUND {
            tris.extend([(eye * each) as u32, at(0, k), at(0, k + 1)]);
            for ring in 0..OUT - 1 {
                tris.extend([at(ring, k), at(ring + 1, k), at(ring + 1, k + 1), at(ring, k), at(ring + 1, k + 1), at(ring, k + 1)]);
            }
        }
    }
    (vec![Vec2::ZERO; 2 * each], tris)
}

/// Glass of this colour, clear to dark.
pub(crate) fn glass(cut: &Cut, color: Option<Color>) -> Material {
    let dark = (cut.tint + 1.0) * 0.5;
    let of = |c: u8| (c as f32 / 255.0).powf(2.2);
    let c = color.map_or(Vec3::splat(0.012), |c| Vec3::from(c.0.map(of)) * (1.0 - 0.35 * dark));
    Material { name: LENSES.into(), lit: Lit::Glass, base: c.extend(0.08 + 0.88 * dark.powf(0.8)), roughness: 0.05, alpha: Alpha::Soft(0.995), double_sided: true, ..Default::default() }
}

/// A cord or a band along a path: `wide` across and `thick`, its flat side out from `from`.
fn cord(path: &[Vec3], wide: f32, thick: f32, from: Vec3) -> Sheet {
    let mut s = Sheet::new(Part::Strap, 8, [0.0; 4], true);
    for (i, p) in path.iter().enumerate() {
        let along = (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let out = (*p - from).reject_from(along).normalize_or(Vec3::X);
        let side = along.cross(out);
        s.row(|k| {
            let a = k * TAU;
            let round = |v: f32| v.signum() * v.abs().powf(0.6);
            (*p + out * round(a.cos()) * thick * 0.5 + side * round(a.sin()) * wide * 0.5, a - PI)
        });
    }
    s
}

/// A smooth line through these.
fn curve(p: &[Vec3], each: usize) -> Vec<Vec3> {
    let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
    let mut out = vec![];
    for i in 0..p.len() as isize - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..each {
            let t = k as f32 / each as f32;
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    out.push(p[p.len() - 1]);
    out
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

impl Head {
    fn new(pos: &[Vec3], mid: Vec3, size: f32, hat: Option<&Prim>, hair: Option<&Prim>, cloth: &[&Prim]) -> Head {
        let body = Body::get();
        static AT: std::sync::OnceLock<[[usize; 5]; 2]> = std::sync::OnceLock::new();
        let ears = AT.get_or_init(|| [1.0, -1.0].map(|s| [Vec3::new(0.69, 7.41, 0.53), Vec3::new(0.67, 7.33, 0.22), Vec3::new(0.61, 7.17, 0.23), Vec3::new(0.56, 7.04, 0.32), Vec3::new(0.58, 6.95, 0.46)].map(|p| crate::growths::nearest(p * Vec3::new(s, 1.0, 1.0)))));
        let to = |p: Vec3| (p - mid) / size;
        let part = |k: usize| body.indices[body.parts[k].start..body.parts[k].start + body.parts[k].len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize));
        let skin = part(0).filter(|t| t.iter().any(|v| body.base[*v].y > 5.0) && !t.iter().any(|v| crate::groom::in_ear(&body.base[*v]))).map(|t| t.map(|v| to(pos[v]))).collect();
        let of = |p: &Prim| p.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| to(p.positions[i as usize]))).filter(|t| t.iter().any(|p| p.y > -0.4)).collect::<Vec<_>>();
        let eyes = [1.0f32, -1.0].map(|s| {
            let (lo, hi) = part(1).flatten().filter(|v| body.base[*v].x * s > 0.0).map(|v| to(pos[v])).fold((Vec3::MAX, Vec3::MIN), |r, p| (r.0.min(p), r.1.max(p)));
            ((lo + hi) * 0.5, hi.z)
        });
        let hair = hair.map(of).unwrap_or_default().into_iter().filter(|t| t.iter().all(|p| p.y > 0.03 && p.z > -0.02)).collect();
        Head { skin, hair, hat: hat.map(of).unwrap_or_default(), cloth: cloth.iter().flat_map(|p| of(p)).collect(), ears: ears.map(|e| e.map(|v| to(pos[v]))), eyes }
    }

    /// How far forward it reaches at `q`, seen from its front once turned so.
    fn front(&self, turn: Quat, from: Vec3, q: Vec2) -> Option<f32> {
        let d = turn * Vec3::Z;
        let o = from + turn * q.extend(0.0);
        self.skin.iter().chain(&self.hat).filter_map(|t| through(o, d, t)).filter(|h| h.1).map(|h| h.0).reduce(f32::max)
    }
}

impl Gear {
    /// `pos`: the body's positions, in metres; `hat`, `hair` and `cloth`: what else there is near it.
    pub fn new(id: &str, c: &Cut, pos: &[Vec3], hat: Option<&Prim>, hair: Option<&Prim>, cloth: &[&Prim]) -> Option<Gear> {
        let id = KINDS.iter().find(|k| k.1 == id)?.1;
        let (mid, size) = crate::hats::skull(pos);
        // An eyepatch is put on before the hat: its band goes under it.
        let hat = hat.filter(|_| id != "base_eyepatch");
        // Only glasses up on the head lie on hair, and a hat has it under it.
        let head = Head::new(pos, mid, size, hat, hair.filter(|_| hat.is_none() && c.rise > 0.3 && !matches!(id, "base_mask" | "base_cup_mask" | "base_bandana" | "base_eyepatch")), cloth);
        let mut g = Gear { id, cut: *c, mid, size, sheets: vec![], lenses: None, covers: vec![], loose: None };
        match id {
            "base_bandana" => g.bandana(&head),
            "base_mask" | "base_cup_mask" if c.hang => g.hung(&head),
            "base_mask" | "base_cup_mask" => g.mask(&head),
            "base_eyepatch" => g.patch(&head),
            _ => g.glasses(&head),
        }
        g.sheets.iter_mut().for_each(Sheet::lay_out);
        // Each has a strip of the picture; the first, if it is cloth, most of it.
        let cloth = g.sheets.first().is_some_and(|s| s.part == Part::Cloth);
        let (n, gap) = (g.sheets.len(), 0.012);
        let most = if cloth { 0.72 } else { 0.0 };
        let each = (1.0 - most) / (n - usize::from(cloth)).max(1) as f32;
        for (i, s) in g.sheets.iter_mut().enumerate() {
            let (top, high) = if cloth && i == 0 { (0.0, most) } else { (most + each * (i - usize::from(cloth)) as f32, each) };
            s.on = [0.006, top + gap * 0.5, 0.988, high - gap];
        }
        // From shares of the head to metres.
        g.sheets.iter_mut().for_each(|s| { s.at.iter_mut().for_each(|p| *p *= size); s.flat.iter_mut().for_each(|p| *p *= size) });
        Some(g)
    }

    fn mask(&mut self, head: &Head) {
        let c = self.cut;
        let cup = self.id == "base_cup_mask";
        let from = Vec3::new(0.0, (head.eyes[0].0.y + head.eyes[1].0.y) * 0.5 - 0.045, 0.02);
        let ball = Ball::new(from, &head.skin);
        let round = Round { from, level: false };
        // Pulled down it goes from over the nose to under the chin, and folds together.
        let (down, up) = ((-c.rise).max(0.0), c.rise.max(0.0));
        let deg = PI / 180.0;
        let wide = (64.0 + 5.0 * c.size - 3.0 * down) * deg;
        let bend = |u: f32| if cup { u.abs().powf(1.35) } else { u * u };
        let high = |u: f32| (mix(25.0 + 7.0 * up + 3.0 * c.size - 15.0 * bend(u), -17.0 - 4.0 * bend(u), down) + 7.0 * c.lean * u) * deg;
        let low = |u: f32| (mix(-60.0 - 5.0 * c.size + if cup { 36.0 } else { 30.0 } * bend(u), -82.0 + 42.0 * bend(u), down) + 7.0 * c.lean * u) * deg;
        let (cols, rows) = (44, 30);
        let at = |i: usize, j: usize| { let (u, v) = (i as f32 / cols as f32 * 2.0 - 1.0, j as f32 / rows as f32); (u, v, u * wide, mix(low(u), high(u), v)) };
        let over: Vec<Vec3> = (0..=rows).flat_map(|j| (0..=cols).map(move |i| (i, j))).map(|(i, j)| { let (_, _, az, el) = at(i, j); round.at(az, el, ball.at(az, el)) }).collect();
        let taut = Taut::new(from, &over, false);
        let loose = 0.0025 + 0.0022 * (c.fit + 0.4).max(0.0) + 0.002 * down;
        let mut far = vec![0.0f32; (cols + 1) * (rows + 1)];
        for j in 0..=rows {
            for i in 0..=cols {
                let (u, v, az, el) = at(i, j);
                // Also over what stands out just beside, as a nose does.
                let skin = [(0.0, 0.0), (0.05, 0.0), (-0.05, 0.0), (0.0, 0.05), (0.0, -0.05)].iter().map(|(a, b)| ball.at(az + a, el + b)).fold(0.0, f32::max);
                // Its edges are held to the face: by a wire over the nose, under the chin, at its sides.
                let edge = smooth(0.8, 1.0, v).max(smooth(0.18, 0.0, v)).max(smooth(0.86, 1.0, u.abs()));
                let mut r = mix(taut.at(way(az, el)), skin, 0.6 * edge) + loose * (1.0 - edge);
                if cup {
                    // Folded in the middle, and stiff: it stands off the mouth.
                    r += (0.012 + 0.008 * c.crown) * (1.0 - u.abs()).powf(1.15) * (PI * v).sin().max(0.0).powf(0.7) * (1.0 - 0.5 * down);
                } else {
                    // Three pleats, opened in the middle.
                    let p = (v * 4.0).rem_euclid(1.0);
                    r += 0.0011 * p * (1.0 - edge) * (0.5 + 0.5 * u * u);
                }
                r += down * 0.0032 * (v * 3.0 * PI + 0.8 * u).sin() * (1.0 - edge);
                far[j * (cols + 1) + i] = r.max(skin + 0.0013);
            }
        }
        // As even as cloth is.
        for _ in 0..2 {
            let was = far.clone();
            for j in 1..rows { for i in 1..cols { let k = j * (cols + 1) + i; far[k] = (was[k] * 2.0 + was[k - 1] + was[k + 1] + (was[k - cols - 1] + was[k + cols + 1]) * 0.5) / 5.0; let (_, _, az, el) = at(i, j); far[k] = far[k].max(ball.at(az, el) + 0.0013); } }
        }
        let mut sheet = Sheet::new(Part::Cloth, cols, [0.0; 4], false);
        for j in 0..=rows {
            sheet.row(|k| { let i = (k * cols as f32).round() as usize; let (u, _, az, el) = at(i, j); (round.at(az, el, far[j * (cols + 1) + i]), u) });
        }
        self.sheets.push(sheet);
        for (k, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let i = if s > 0.0 { cols } else { 0 };
            let corner = |j: usize| { let (_, _, az, el) = at(i, j); round.at(az - s * 0.015, el, far[j * (cols + 1) + i] + 0.0006) };
            let ear = head.ears[k].map(|p| p + Vec3::new(s * 0.0012, 0.0, -0.0014));
            let path = curve(&[corner(rows - 2), ear[0] + Vec3::Y * 0.0015, ear[1], ear[2], ear[3], ear[4] - Vec3::Y * 0.001, corner(2)], 7);
            let path: Vec<Vec3> = path.into_iter().map(|p| ball.clear(p, 0.0014)).collect();
            self.sheets.push(cord(&path, 0.0032, 0.0016, Vec3::new(0.0, from.y, 0.0)));
        }
        let edge = |of: &dyn Fn(f32) -> f32| (0..=cols).map(|i| of(i as f32 / cols as f32 * 2.0 - 1.0)).collect::<Vec<_>>();
        self.covers.push(Cover::Cloth { round, wide, cols, low: edge(&low), high: edge(&high), far });
        if down > 0.0 {
            self.loose = Some((-0.1, -0.2, 0.35 * down));
        }
    }

    /// Hanging from one ear by one of its cords.
    fn hung(&mut self, head: &Head) {
        let c = self.cut;
        let (k, s) = if c.swap { (1, -1.0f32) } else { (0, 1.0) };
        let ear = head.ears[k];
        // How far out to that side all is, at a height and a place from front to back.
        let out = |y: f32, z: f32| {
            let o = Vec3::new(0.0, y, z);
            head.skin.iter().chain(&head.cloth).filter_map(|t| through(o, Vec3::X * s, t)).map(|h| h.0).fold(0.0, f32::max)
        };
        let middle = (ear[0].z + ear[4].z) * 0.5 + 0.012;
        let top = ear[4].y - 0.02;
        let side = ear[0].x.abs() + 0.011;
        // It ends over the shoulder.
        let mut long = 0.118 + 0.012 * c.size;
        while long > 0.05 && (-1..=1).any(|w| out(top - long, middle + w as f32 * 0.03) > side + 0.02) {
            long -= 0.006;
        }
        let half = 0.039 + 0.005 * c.size;
        let (cols, rows) = (30, 16);
        let cup = self.id == "base_cup_mask";
        let place = |u: f32, v: f32| {
            // `u` from its lower end up, `v` across it.
            let w = v * 2.0 - 1.0;
            let y = top - long * (1.0 - u) - 0.008 * w * w * smooth(0.6, 1.0, u);
            let narrow = 1.0 - 0.36 * smooth(0.6, 1.0, u) - if cup { 0.5 * smooth(0.35, 0.0, u) } else { 0.14 * smooth(0.25, 0.0, u) };
            let z = middle + 0.004 * (u * 5.0).sin() + w * half * narrow * s;
            let belly = (PI * u).sin().max(0.0) * if cup { 0.02 * (1.0 - w.abs()).powf(0.8) } else { 0.007 * (1.0 - w * w) };
            let pleat = if cup { 0.0 } else { 0.0014 * (v * 4.0).rem_euclid(1.0) };
            let x = (side - 0.012 * (1.0 - u) + belly + pleat).max(out(y, z) + 0.003);
            Vec3::new(s * x, y, z)
        };
        let mut sheet = Sheet::new(Part::Cloth, cols, [0.0; 4], false);
        for j in 0..=rows {
            sheet.row(|k| (place(k, j as f32 / rows as f32), k * 2.0 - 1.0));
        }
        let corners = [place(0.99, 0.95), place(0.99, 0.05)];
        let ends = [place(0.01, 0.95), place(0.01, 0.05)];
        self.sheets.push(sheet);
        let (fore, back) = if s > 0.0 { (0, 1) } else { (1, 0) };
        let off = Vec3::new(s * 0.0014, 0.0, -0.0014);
        let path = curve(&[corners[fore], Vec3::new(s * (out(ear[4].y, ear[0].z + 0.012) + 0.002), ear[4].y, ear[0].z + 0.014), ear[0] + Vec3::new(s * 0.0014, 0.002, 0.001), ear[1] + off, ear[2] + off, ear[3] + off, corners[back]], 7);
        self.sheets.push(cord(&path, 0.0032, 0.0016, Vec3::new(0.0, top, middle)));
        let low = (ends[0] + ends[1]) * 0.5;
        let hang = |by: f32, z: f32| { let p = Vec3::new(low.x, low.y - by, low.z + z); p.with_x(s * p.x.abs().max(out(p.y, p.z) + 0.002)) };
        let path = curve(&[ends[0], hang(0.012, (ends[0].z - low.z) * 0.7), hang(0.021, 0.0), hang(0.012, (ends[1].z - low.z) * 0.7), ends[1]], 7);
        self.sheets.push(cord(&path, 0.0032, 0.0016, Vec3::new(0.0, low.y, low.z)));
        self.covers.push(Cover::Side { side: s, lo: Vec2::new(middle - half, top - long), hi: Vec2::new(middle + half, top + 0.05), far: side - 0.014 });
        self.loose = Some((top, top - 0.13, 0.4));
    }

    fn bandana(&mut self, head: &Head) {
        let c = self.cut;
        const COLS: usize = 72;
        let round = Round { from: Vec3::ZERO, level: true };
        let mut tris = head.skin.clone();
        tris.extend(head.cloth.iter().filter(|t| t.iter().all(|p| p.z > 0.015)));
        let form = Form::of(&tris, 1.0);
        let (down, up) = ((-c.rise).max(0.0), c.rise.max(0.0));
        let nose = (head.eyes[0].0.y + head.eyes[1].0.y) * 0.5 - 0.013 + 0.008 * up;
        let lobe = (head.ears[0][4].y + head.ears[1][4].y) * 0.5 - 0.004;
        // The nose and the lips are narrower than it is measured by: over what stands out beside too.
        let form = |az: f32, y: f32| if az.abs() < 0.9 { (-2..=2).flat_map(|i| (-1..=1).map(move |j| (i, j))).map(|(i, j)| form.at(az + i as f32 * 0.065, y + j as f32 * 0.006, 1.0)).fold(0.0, f32::max) + 0.001 } else { form.at(az, y, 1.0) };
        let col = |k: f32| (k - 0.5) * TAU;
        let high = |az: f32| {
            let a = az.abs();
            let on = mix(nose, lobe, smooth(0.35, 1.5, a)) - 0.012 * smooth(1.7, PI, a);
            let neck = mix(-0.142, -0.105, smooth(0.4, 2.4, a));
            mix(on, neck, down)
        };
        let tip = 0.155 + 0.035 * c.length;
        let low = |az: f32| {
            let a = az.abs();
            let long = mix(tip, 0.03, smooth(0.0, 1.45, a).powf(0.72));
            let long = mix(long, mix(0.075 + 0.02 * c.length, 0.035, smooth(0.0, 1.5, a)), down);
            (high(az) - long).max(-0.208)
        };
        let rows = 26;
        // From its top down: over what is there, drawn tight between, and from there it hangs.
        let mut far = vec![0.0f32; (COLS + 1) * (rows + 1)];
        let loose = 0.0016 + 0.0018 * (c.fit + 0.5).max(0.0) + 0.007 * down;
        for j in (0..=rows).rev() {
            let v = j as f32 / rows as f32;
            let y = |az: f32| mix(low(az), high(az), v);
            let ring: Vec<Vec3> = (0..COLS).map(|i| { let az = col(i as f32 / COLS as f32); way(az, 0.0) * form(az, y(az)) }).collect();
            let taut = Taut::new(Vec3::ZERO, &ring, true);
            for i in 0..=COLS {
                let az = col(i as f32 / COLS as f32);
                let skin = form(az, y(az));
                let tight = mix(skin, taut.of(way(az, 0.0)), mix(0.85, 0.25, smooth(1.1, 1.8, az.abs())));
                let mut r = tight + loose * smooth(1.02, 0.7, v);
                if j < rows {
                    let above = far[(j + 1) * (COLS + 1) + i];
                    let fall = (high(az) - low(az)) / rows as f32;
                    r = r.max(above - fall * mix(0.32, 0.9, smooth(1.0, 1.7, az.abs())));
                }
                far[j * (COLS + 1) + i] = r.max(skin + 0.0014);
            }
        }
        let wave = |az: f32, y: f32, v: f32| {
            let free = smooth(-0.085, -0.17, y).max(down * smooth(1.0, 0.5, v)) * smooth(1.7, 0.9, az.abs());
            0.0032 * free * (az * 8.5 + 1.2 * (az * 3.0 + 0.6).sin()).sin() + 0.0026 * down * (v * 11.0 + 2.0 * (az * 2.0).sin()).sin() * smooth(1.0, 0.8, v) + 0.002 * free
        };
        let mut sheet = Sheet::new(Part::Cloth, COLS, [0.0; 4], true);
        for j in 0..=rows {
            let v = j as f32 / rows as f32;
            for i in 0..=COLS {
                let az = col(i as f32 / COLS as f32);
                let y = mix(low(az), high(az), v);
                let k = j * (COLS + 1) + i;
                far[k] = (far[k] + wave(az, y, v)).max(form(az, y) + 0.0014);
            }
            sheet.row(|k| { let i = (k * COLS as f32).round() as usize; let az = col(k); (round.at(az, mix(low(az), high(az), v), far[j * (COLS + 1) + i]), az) });
        }
        self.sheets.push(sheet);
        // Its knot, and the two ends of it.
        let behind = (high(PI) + low(PI)) * 0.5;
        let back = Vec3::new(0.0, behind, -(far[rows / 2 * (COLS + 1)] + 0.003));
        let mut knot = Sheet::new(Part::Fold, 16, [0.0; 4], true);
        for r in 0..=8 {
            let t = r as f32 / 8.0 * PI;
            knot.row(|k| { let a = (k - 0.5) * TAU; (back + Vec3::new(a.sin() * t.sin() * 0.011, -t.cos() * 0.01, a.cos() * t.sin() * 0.0085) * (1.0 + 0.12 * (a * 3.0 + t * 4.0).sin()), a) });
        }
        self.sheets.push(knot);
        for s in [1.0f32, -1.0] {
            let mut end = Sheet::new(Part::Fold, 6, [0.0; 4], false);
            for r in 0..=8 {
                let t = r as f32 / 8.0;
                let mid = back + Vec3::new(s * (0.006 + 0.022 * t), -0.004 - 0.05 * t * (0.6 + 0.4 * t), -0.004 - 0.005 * (t * PI).sin());
                let wide = 0.005 + 0.012 * (t * 1.25).min(1.0) * (1.0 - smooth(0.75, 1.0, t) * 0.8);
                let az = mid.x.atan2(mid.z);
                // Seen from behind, their right is to the right.
                end.row(|k| { let w = k * 2.0 - 1.0; let p = mid + Vec3::new(-w * wide, w * wide * 0.35 * s, -0.0022 * (w * 4.0 + t * 3.0).sin()); let near = form(az, p.y) + 0.002; (if -p.z < near { p.with_z(-near) } else { p }, w) });
            }
            self.sheets.push(end);
        }
        self.covers.push(Cover::Cloth { round, wide: PI, cols: COLS, low: (0..=COLS).map(|i| low(col(i as f32 / COLS as f32))).collect(), high: (0..=COLS).map(|i| high(col(i as f32 / COLS as f32))).collect(), far });
        self.loose = Some((-0.1, -0.21, 0.55));
    }

    /// A strap round the head, `up` high each way round, from `from` to its end.
    fn strap(&mut self, head: &Head, up: &dyn Fn(f32) -> f32, from: (f32, f32), wide: f32, ends: Option<[Vec3; 2]>) {
        const N: usize = 72;
        let mut tris = head.skin.clone();
        tris.extend(&head.hat);
        let form = Form::of(&tris, 1.0);
        let all: Vec<f32> = (0..N).map(|i| i as f32 / N as f32 * TAU).collect();
        // Off the head by as much as hair takes that it presses down, but not where it is bare.
        let room = |az: f32| 0.0022 + 0.0022 * smooth(0.6, 1.3, az.abs());
        let ring: Vec<Vec3> = all.iter().map(|az| { let a = crate::hats::off(*az, 0.0); let y = up(a); way(a, 0.0) * ((-1..=1).map(|k| form.at(a, y + k as f32 * wide * 0.5, 1.0)).fold(0.0, f32::max) + room(a)) }).collect();
        let taut = Taut::new(Vec3::ZERO, &ring, true);
        let far: Vec<f32> = all.iter().map(|az| taut.of(way(*az, 0.0))).collect();
        let at = |az: f32| { let x = (az / TAU).rem_euclid(1.0) * N as f32; let i = x as usize; mix(far[i % N], far[(i + 1) % N], x.fract()) };
        let mut path: Vec<Vec3> = (0..=64).map(|i| { let az = mix(from.0, from.1, i as f32 / 64.0); let a = crate::hats::off(az, 0.0); way(az, 0.0) * at(az) + Vec3::Y * up(a) }).collect();
        if let Some([a, b]) = ends {
            path.insert(0, a);
            path.push(b);
        }
        let mut s = Sheet::new(Part::Strap, 8, [0.0; 4], true);
        let n = path.len();
        for (i, p) in path.iter().enumerate() {
            let along = (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::X);
            let out = p.with_y(0.0).reject_from(along).normalize_or(Vec3::Z);
            let side = along.cross(out);
            s.row(|k| { let a = k * TAU; let r = |v: f32| v.signum() * v.abs().powf(0.45); (*p + out * r(a.cos()) * 0.0011 + side * r(a.sin()) * wide * 0.5, a - PI) });
        }
        self.sheets.push(s);
        self.covers.push(Cover::Strap { up: all.iter().map(|a| up(crate::hats::off(*a, 0.0))).collect(), far, half: wide * 0.5 });
    }

    fn patch(&mut self, head: &Head) {
        let c = self.cut;
        let (k, s) = if c.swap { (0, 1.0f32) } else { (1, -1.0) };
        let (eye, front) = head.eyes[k];
        let from = Vec3::new(0.0, eye.y, 0.0);
        let round = Round { from, level: false };
        let ball = Ball::new(from, &head.skin);
        let (az, el, _) = round.of(eye.with_z(front));
        // Lifted, it lies on the brow.
        let lift = c.rise.max(0.0) * 0.52;
        let half = Vec2::new(0.0265, 0.0225) * (1.0 + 0.16 * c.size);
        let base = ball.at(az, el).max(0.05);
        let (cols, rows) = (40, 9);
        let mut sheet = Sheet::new(Part::Cloth, cols, [0.0; 4], true);
        let sharp = mix(2.8, 2.0, (c.round + 1.0) * 0.5);
        for j in 0..=rows {
            // From its edge to its middle.
            let r = 1.0 - j as f32 / rows as f32;
            sheet.row(|k| {
                let a = (k - 0.5) * TAU;
                let (x, y) = (a.sin(), a.cos());
                let to = 1.0 / (x.abs().powf(sharp) + y.abs().powf(sharp)).powf(1.0 / sharp);
                // Straight above, drawn together below.
                let low = 1.0 - 0.3 * smooth(0.1, -1.0, y);
                let q = Vec2::new(x * to * low * if x * s < 0.0 { 0.72 } else { 1.0 }, if y > 0.0 { y * to * 0.72 } else { y * to * 1.15 }) * half * r;
                let (u, v) = (az + q.x / base / el.cos().max(0.5), el + lift + q.y / base + 0.02);
                let near = ball.at(u, v);
                let p = round.at(u, v, near + 0.0016 + 0.0035 * (1.0 - r * r));
                // Off the eye and its lashes.
                let stand = if lift < 0.2 { (front + 0.0125 - p.z).max(0.0) * smooth(1.0, 0.5, r) * smooth(-1.0, -0.4, q.x * s / half.x) } else { 0.0 };
                (p + Vec3::Z * stand, a)
            });
        }
        let top = |x: f32| { let row = &sheet.at[..=cols]; row.iter().copied().max_by(|a, b| (a.y + a.x * x).total_cmp(&(b.y + b.x * x))).unwrap() };
        let (inner, outer) = (top(-s * 0.9), top(s * 0.9));
        self.sheets.push(sheet);
        // Over the other side of the brow, down behind over the ear beside it.
        let (a, b) = (inner.x.atan2(inner.z), outer.x.atan2(outer.z));
        let up = move |az: f32| {
            let past = ((az - a) * -s).rem_euclid(TAU) / (TAU - (b - a).abs());
            let k = past.clamp(0.0, 1.0);
            mix(inner.y, outer.y, k) + 0.052 * (k * PI).sin().max(0.0).powf(0.8) * (1.0 - 0.45 * k) + 0.03 * smooth(0.6, 0.85, k) * smooth(1.0, 0.85, k)
        };
        let end = a - s * (TAU - (b - a).abs());
        self.strap(head, &up, (a, end), 0.0075, None);
    }

    fn glasses(&mut self, head: &Head) {
        let c = self.cut;
        let goggles = self.id == "base_goggles";
        let apart = (head.eyes[0].0.x - head.eyes[1].0.x).abs() * 0.5;
        let big = apart / 0.032 * (1.0 + 0.17 * c.size) * if goggles { 1.06 } else { 1.0 };
        let around = (c.round + 1.0) * 0.5;
        let half = Vec2::new(mix(0.0265, 0.0245, around), mix(0.0185, 0.0235, around)) * big;
        let sharp = mix(5.5, 2.0, around);
        let rim = mix(0.0011, 0.0052, (c.thick + 1.0) * 0.5) * if goggles { 1.5 } else { 1.0 };
        // The eyes' own middles, a little out, with room over the nose between.
        let middle = apart.max(half.x + 0.0085 * big) + 0.0006;
        let eye = (head.eyes[0].0.y + head.eyes[1].0.y) * 0.5;
        // It turns about the ears as it is pushed up on the head.
        let ears = (head.ears[0][0] + head.ears[1][0]) * 0.5 + Vec3::Y * 0.004;
        let (lift, slid) = (c.rise.max(0.0), (-c.rise).max(0.0));
        let turn = Quat::from_rotation_x(-lift * 1.02);
        let from = ears;
        let level = eye - ears.y + 0.001 - 0.014 * slid;
        // An outline: which way from a lens's middle (`s`: whose), out to its edge.
        let edge = |s: f32, a: f32| {
            let (x, y) = (a.cos(), a.sin());
            let to = 1.0 / (x.abs().powf(sharp) + y.abs().powf(sharp)).powf(1.0 / sharp);
            let (x, y) = (x * to, y * to);
            let drop = c.taper * smooth(0.6, -1.0, y);
            let out = x * s;
            Vec2::new((x * (1.0 - 0.2 * drop) + s * 0.08 * drop) * half.x, (y * (1.0 + 0.14 * c.taper.max(0.0) * smooth(0.0, -1.0, y)) + 0.28 * c.lean * smooth(0.1, 1.0, out) * smooth(-0.4, 0.8, y)) * half.y)
        };
        let wrap = |x: f32| if goggles { 5.2 } else { 2.2 } * x * x;
        // Far enough ahead that nothing touches the face or the lashes.
        let mut ahead = f32::MIN;
        for s in [1.0f32, -1.0] {
            for i in 0..20 {
                for r in [0.6, 1.0] {
                    let q = edge(s, i as f32 / 20.0 * TAU) * r + Vec2::new(s * middle, level);
                    if let Some(z) = head.front(turn, from, q) {
                        ahead = ahead.max(z + wrap(q.x) + if goggles { 0.004 } else { 0.0025 });
                    }
                }
            }
        }
        if !head.hair.is_empty() {
            // On the hair, which gives some way: over most of it, not over what stands up.
            let d = turn * Vec3::Z;
            let mut most: Vec<f32> = [1.0f32, -1.0].iter().flat_map(|s| (0..8).map(move |i| (*s, i))).filter_map(|(s, i)| {
                let q = edge(s, i as f32 / 8.0 * TAU) + Vec2::new(s * middle, level);
                let o = from + turn * q.extend(0.0);
                let skin = head.front(turn, from, q)?;
                let hair = head.hair.iter().filter_map(|t| through(o, d, t)).map(|h| h.0).filter(|z| *z < skin + 0.06).reduce(f32::max)?;
                Some(skin + (hair - skin).max(0.0) * 0.8 + wrap(q.x))
            }).collect();
            most.sort_by(f32::total_cmp);
            if let Some(z) = most.get(most.len() * 3 / 4) {
                ahead = ahead.max(*z);
            }
        }
        if lift < 0.15 {
            let front = head.eyes[0].1.max(head.eyes[1].1) - from.z;
            ahead = ahead.max(front + 0.0115 + wrap(middle));
        }
        let place = |q: Vec2, z: f32| from + turn * Vec3::new(q.x, q.y, ahead - wrap(q.x) + z);
        let deep = if goggles { 0.007 } else { 0.0028 + 0.2 * rim };
        for s in [1.0f32, -1.0] {
            let mid = Vec2::new(s * middle, level);
            let mut ring = Sheet::new(Part::Frame, ROUND, [0.0; 4], true);
            // Round its section, from behind outside over the front to the inside.
            for (o, z) in [(0.55, -1.0), (0.9, -0.85), (1.0, -0.5), (1.0, 0.2), (0.85, 0.42), (0.5, 0.5), (0.15, 0.42), (0.0, 0.2), (0.0, -0.8), (0.55, -1.0)] {
                ring.row(|k| {
                    let a = k * TAU;
                    let e = edge(s, a);
                    let next = edge(s, a + 0.01) - edge(s, a - 0.01);
                    let out = Vec2::new(next.y, -next.x).normalize_or(Vec2::X);
                    (place(mid + e + out * rim * o, z * deep), a)
                });
            }
            self.sheets.push(ring);
            if goggles {
                // A soft cup back to the face.
                let mut cup = Sheet::new(Part::Strap, ROUND, [0.0; 4], true);
                for r in 0..=4 {
                    let t = r as f32 / 4.0;
                    cup.row(|k| {
                        let a = k * TAU;
                        let q = mid + edge(s, a) * (1.02 + 0.13 * t) + Vec2::Y * 0.0;
                        let front = place(q, -deep * 0.7);
                        let back = head.front(turn, from, q).map_or(front, |z| from + turn * q.extend(z.max(ahead - wrap(q.x) - 0.024) + 0.0004));
                        (front.lerp(back, t), a)
                    });
                }
                // It was laid from the front back: seen from outside that is the other way round.
                let n = cup.cols + 1;
                let rows: Vec<Vec<Vec3>> = cup.at.chunks(n).rev().map(<[Vec3]>::to_vec).collect();
                cup.at = rows.concat();
                self.sheets.push(cup);
            }
        }
        // Over the nose.
        let inner = |s: f32| edge(s, if s > 0.0 { PI - 0.42 } else { 0.42 }) + Vec2::new(s * middle, level);
        let (a, b) = (inner(1.0) - Vec2::X * rim * 0.4, inner(-1.0) + Vec2::X * rim * 0.4);
        let mut path: Vec<Vec3> = (0..=10).map(|i| { let t = i as f32 / 10.0; let q = a.lerp(b, t) + Vec2::Y * 0.0045 * (t * PI).sin(); let z = head.front(turn, from, q).map_or(0.0, |z| (z + 0.0025 - (ahead - wrap(q.x))).max(0.0)); place(q, z) }).collect();
        let bow = path.iter().zip(0..).map(|(p, i)| { let t = i as f32 / 10.0; ((turn.inverse() * (*p - from)).z - (ahead - wrap(a.x))) / (t * PI).sin().max(0.25) }).fold(0.0, f32::max);
        path.iter_mut().enumerate().for_each(|(i, p)| { let t = i as f32 / 10.0; let q = a.lerp(b, t) + Vec2::Y * 0.0045 * (t * PI).sin(); *p = place(q, bow * (t * PI).sin()) });
        let mut bridge = cord(&path, if goggles { 0.006 } else { 0.0022 + rim * 0.75 }, 0.0024 + rim * 0.3, from + turn * Vec3::new(0.0, level, -0.1));
        bridge.part = Part::Frame;
        self.sheets.push(bridge);
        let hinge = |s: f32| edge(s, if s > 0.0 { 0.45 } else { PI - 0.45 }) + Vec2::new(s * middle, level);
        if goggles {
            let [l, r] = [1.0f32, -1.0].map(|s| { let q = edge(s, if s > 0.0 { 0.0 } else { PI }) + Vec2::new(s * (middle + rim), level); place(q, -deep * 0.4) });
            let (a, b) = (l.x.atan2(l.z), r.x.atan2(r.z));
            let over = head.ears[0][0].y.max(head.ears[1][0].y) + 0.012;
            let high = (l.y + r.y) * 0.5;
            // Over the ears and lower behind; with them on the head, across the back of it.
            let up = move |az: f32| { let k = ((az.abs() - a) / (PI - a)).clamp(0.0, 1.0); let near = mix(high, mix(over, high - 0.012, lift), smooth(0.0, 0.4, k)); mix(near, mix(over - 0.012, high - 0.05, lift), smooth(0.45, 1.0, k)) };
            self.strap(head, &up, (a + 0.14, TAU + b - 0.14), 0.021, Some([l, r]));
        } else {
            for (k, s) in [1.0f32, -1.0].into_iter().enumerate() {
                let ear = head.ears[k];
                let q = hinge(s) + Vec2::X * s * rim * 0.6;
                let start = place(q, -deep * 0.2);
                let corner = place(q + Vec2::X * s * 0.003, -deep * 1.6 - 0.003);
                let out = Vec3::X * s;
                // Straight back to the ear, but round what is wider.
                let top = ear[0] + out * 0.0026 + Vec3::Y * 0.0028;
                let mut path = vec![start, corner];
                let hits: Vec<Vec3> = (1..8).map(|i| corner.lerp(top, i as f32 / 8.0)).map(|p| { let wide = head.skin.iter().filter_map(|t| through(p.with_x(0.0), out, t)).map(|h| h.0).fold(0.0, f32::max); p.with_x(s * p.x.abs().max(wide + 0.0022)) }).collect();
                path.extend(hits);
                path.extend([top, ear[1] + Vec3::new(s * 0.002, 0.001, -0.0035), ear[2] + Vec3::new(s * 0.0018, 0.004, -0.005)]);
                self.covers.push(Cover::Arm { side: s, path: path[..path.len() - 2].to_vec(), half: 0.0008 + rim * 0.13 });
                let mut arm = cord(&curve(&path, 3), 0.0022 + rim * 0.95, 0.0016 + rim * 0.25, Vec3::new(0.0, top.y, from.z));
                arm.part = Part::Frame;
                self.sheets.push(arm);
            }
            // What it rests on the nose by.
            if lift < 0.1 {
                for s in [1.0f32, -1.0] {
                    let e = edge(s, if s > 0.0 { PI + 0.12 } else { -0.12 }) + Vec2::new(s * middle, level);
                    let q = e - Vec2::X * s * 0.0022;
                    let z = head.front(turn, from, q).map_or(-0.006, |z| (z - (ahead - wrap(q.x))).clamp(-0.014, -0.001));
                    let (a, b) = (place(e, -deep * 0.6), place(q, z + 0.0012));
                    let mut pad = cord(&[a, a.lerp(b, 0.6) + Vec3::Y * 0.0012, b + Vec3::Y * 0.004, b - Vec3::Y * 0.0045], 0.0026, 0.0014, a - Vec3::X * s * 0.02);
                    pad.part = Part::Frame;
                    self.sheets.push(pad);
                }
            }
        }
        // The glass.
        let (mut at, mut out) = (vec![], vec![]);
        for s in [1.0f32, -1.0] {
            let mid = Vec2::new(s * middle, level);
            let face = |q: Vec2| turn * Vec3::new((q.x - mid.x) * 9.0 + 4.0 * q.x, (q.y - mid.y) * 9.0, 1.0).normalize();
            let dome = |q: Vec2| 0.0012 * (1.0 - ((q - mid) / half).length_squared()).max(0.0);
            at.push(place(mid, dome(mid)));
            out.push(face(mid));
            for r in 1..=OUT {
                for k in 0..ROUND {
                    let q = mid + edge(s, k as f32 / ROUND as f32 * TAU) * r as f32 / OUT as f32 * 1.01;
                    at.push(place(q, dome(q)));
                    out.push(face(q));
                }
            }
        }
        self.lenses = Some((at, out));
        self.covers.push(Cover::Lenses { turn, from, at: [1.0f32, -1.0].map(|s| { let q = Vec2::new(s * middle, level); q.extend(ahead - wrap(q.x)) }), half: half + rim, deep: if lift > 0.3 { 0.06 } else { 0.03 } });
    }

    fn world(&self, p: Vec3) -> Vec3 {
        self.mid + p * self.size
    }

    /// What holds a place: the head, and lower down what hangs lies on the neck and the chest.
    fn held(&self, p: Vec3) -> ([u16; 4], Vec4) {
        let body = Body::get();
        static ON: std::sync::OnceLock<[u16; 3]> = std::sync::OnceLock::new();
        let [head, neck, chest] = *ON.get_or_init(|| ["Head", "Neck", "Spine2"].map(|n| body.joint(&format!("mixamorig:{n}")).expect("a joint of the body") as u16));
        let (mut bones, mut w) = ([head; 4], Vec4::X);
        if let Some((top, end, much)) = self.loose {
            let k = smooth(top, end, p.y) * much;
            if k > 0.0 {
                crate::body::lean(&mut bones, &mut w, &[(neck, 0.6), (chest, 0.4)], k);
            }
        }
        (bones, w)
    }

    fn put(&self, prim: &mut Prim, at: impl Iterator<Item = Vec3>) {
        prim.positions = vec![];
        let mut held = (vec![], vec![]);
        for p in at {
            prim.positions.push(self.world(p));
            let (j, w) = self.held(p);
            held.0.push(j);
            held.1.push(w);
        }
        (prim.joints, prim.weights) = (Some(held.0), Some(held.1));
    }

    /// Lay it on the face.
    pub fn lay(&self, prim: &mut Prim) {
        self.put(prim, self.sheets.iter().flat_map(|s| &s.at).map(|p| *p / self.size));
        prim.normals = Some(self.sheets.iter().flat_map(Sheet::normals).collect());
        let (mut uv, mut tris) = (vec![], vec![]);
        for s in &self.sheets {
            let first = uv.len() as u32;
            uv.extend(s.uv());
            tris.extend(s.tris().flatten().map(|i| i + first));
        }
        (prim.uv0, prim.indices) = (Some(uv), tris);
    }

    /// Its glass.
    pub fn glaze(&self, prim: &mut Prim) {
        let Some((at, out)) = &self.lenses else { return };
        self.put(prim, at.iter().copied());
        prim.normals = Some(out.clone());
    }

    /// Which of the body's positions nobody sees for it: those well in from its edges. As someone
    /// speaks under a mask, their lips don't come through.
    pub fn covers(&self, pos: &[Vec3]) -> Vec<usize> {
        let base = &Body::get().base;
        let mut out = vec![];
        for cover in &self.covers {
            let Cover::Cloth { round, wide, .. } = cover else { continue };
            for (v, p) in pos.iter().enumerate().filter(|x| base[x.0].y > 6.0 && base[x.0].z > 0.5) {
                let q = (*p - self.mid) / self.size;
                let (az, _, far) = round.of(q);
                let Some((v_, r, u)) = cover.cloth(q) else { continue };
                if u.abs() < 0.8 && az.abs() < (0.8 * wide).min(1.1) && (0.14..0.9).contains(&v_) && far < r + 0.004 && far > r - 0.03 {
                    out.push(v);
                }
            }
        }
        out
    }

    /// Hair round it: what grows on the face (`beard`) is under a mask or comes out below it, what
    /// falls over the face lies over a mask, and a strap presses what it goes over.
    pub fn press(&self, hair: &mut Prim, beard: &dyn Fn(usize) -> bool) {
        let mut gone = vec![false; hair.positions.len()];
        for (i, p) in hair.positions.iter_mut().enumerate() {
            let mut q = (*p - self.mid) / self.size;
            let was = q;
            for cover in &self.covers {
                match cover {
                    Cover::Cloth { round, .. } => {
                        let Some((v, r, u)) = cover.cloth(q) else { continue };
                        let (az, up, far) = round.of(q);
                        if beard(i) {
                            let side = smooth(1.06, 0.98, u.abs());
                            let k = smooth(-0.4, 0.0, v) * smooth(1.05, 0.98, v) * side;
                            if far > r - 0.0022 {
                                q = round.at(az, up, mix(far, r - 0.0022, k));
                            }
                            gone[i] = u.abs() < 0.94 && (0.05..0.95).contains(&v);
                        } else if (-0.03..1.03).contains(&v) && u.abs() < 1.03 && az.abs() < 1.35 && far < r + 0.002 && far > r - 0.03 {
                            q = round.at(az, up, mix(r + 0.002, far, smooth(1.15, 1.35, az.abs())));
                        }
                    }
                    Cover::Strap { up, far, half } => {
                        if beard(i) {
                            continue;
                        }
                        let round = Round { from: Vec3::ZERO, level: true };
                        let (az, y, r) = round.of(q);
                        let x = (az / TAU).rem_euclid(1.0) * up.len() as f32;
                        let (a, b) = (x as usize % up.len(), (x as usize + 1) % up.len());
                        let (y0, most) = (mix(up[a], up[b], x.fract()), mix(far[a], far[b], x.fract()) - 0.0018);
                        let k = smooth(0.028, 0.002, (y - y0).abs() - half);
                        if r > most && k > 0.0 {
                            q = round.at(az, y, mix(r, most, k));
                        }
                    }
                    Cover::Side { side, lo, hi, far } => {
                        let at = Vec2::new(q.z, q.y);
                        let past = (*lo - at).max(at - *hi).max_element();
                        let k = smooth(0.02, 0.0, past);
                        if !beard(i) && q.x * side > *far && k > 0.0 {
                            q.x = side * mix(q.x * side, *far - 0.002, k);
                        }
                    }
                    Cover::Arm { side, path, half } => {
                        if beard(i) || q.x * side <= 0.0 {
                            continue;
                        }
                        let at = q.with_x(0.0);
                        let (near, x) = path.windows(2).map(|w| {
                            let (a, b) = (w[0].with_x(0.0), w[1].with_x(0.0));
                            let t = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
                            (a.lerp(b, t).distance(at), mix(w[0].x, w[1].x, t) * side)
                        }).fold((f32::MAX, 0.0), |m, x| if x.0 < m.0 { x } else { m });
                        // Hair that hangs over it stays there.
                        let past = q.x * side - (x - half - 0.0012);
                        let k = smooth(0.014, 0.002, near - half) * smooth(0.028, 0.018, past);
                        if past > 0.0 && k > 0.0 {
                            q.x -= side * past * k;
                        }
                    }
                    Cover::Lenses { turn, from, at, half, deep } => {
                        let l = turn.inverse() * (q - *from);
                        for m in at {
                            let d = ((l.truncate() - m.truncate()) / *half).abs().max_element();
                            let past = l.z - (m.z - 0.005);
                            if d < 1.25 && past > 0.0 && past < *deep {
                                q = *from + *turn * (l - Vec3::Z * past * smooth(1.25, 1.05, d));
                                break;
                            }
                        }
                    }
                }
            }
            if q != was {
                *p = self.world(q);
            }
        }
        if gone.contains(&true) {
            hair.indices = hair.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|i| gone[*i as usize])).flatten().copied().collect();
        }
    }
}

impl Cover {
    /// How high up on the cloth a place is (0 at its edge below, 1 above), how far out the cloth is
    /// there, and how far to its side.
    fn cloth(&self, q: Vec3) -> Option<(f32, f32, f32)> {
        let Cover::Cloth { round, wide, cols, low, high, far } = self else { return None };
        let (az, up, _) = round.of(q);
        let u = az / wide;
        if u.abs() > 1.2 {
            return None;
        }
        let x = ((u + 1.0) * 0.5 * *cols as f32).clamp(0.0, *cols as f32 - 1e-3);
        let (i, k) = (x as usize, x.fract());
        let (lo, hi) = (mix(low[i], low[i + 1], k), mix(high[i], high[i + 1], k));
        let v = (up - lo) / (hi - lo);
        let rows = far.len() / (cols + 1) - 1;
        let y = (v * rows as f32).clamp(0.0, rows as f32 - 1e-3);
        let (j, h) = (y as usize, y.fract());
        let get = |i: usize, j: usize| far[j * (cols + 1) + i];
        Some((v, mix(mix(get(i, j), get(i + 1, j), k), mix(get(i, j + 1), get(i + 1, j + 1), k), h), u))
    }
}

impl Made for Gear {
    fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }

    fn wide(&self) -> usize {
        match self.id {
            // It goes all round.
            "base_bandana" => 2048,
            _ if self.sheets.first().is_some_and(|s| s.part == Part::Cloth) => 1024,
            _ => 512,
        }
    }

    fn sewn(&self, s: &Sheet, h: &Here, f: &Finish) -> Sewn {
        let texel = h.wide.max_element();
        let mut o = Sewn::default();
        let v = (h.row.0 as f32 + h.row.1) / (s.rows() - 1) as f32;
        let size = self.size;
        // How long the cloth is from its edge to the other, so far across it.
        let tall = |x: f32| { let c = (x * s.cols as f32).clamp(0.0, s.cols as f32 - 1e-3); let of = |c: usize| s.flat[(s.rows() - 1) * (s.cols + 1) + c].y; mix(of(c as usize), of(c as usize + 1), c.fract()) };
        match s.part {
            Part::Frame => o.hard = if self.cut.metal { 2.0 } else { 1.0 },
            Part::Strap if matches!(self.id, "base_goggles" | "base_eyepatch") && s.cols == 8 => {
                // Stitched along both its edges.
                let off = (h.az.abs() - PI * 0.5).abs();
                o.dark = 0.25 * smooth(0.3, 0.0, off);
            }
            Part::Cloth => {
                let u = h.az;
                match self.id {
                    "base_mask" => {
                        // Bound at its edges, with a wire in the one above, and folded three times.
                        let (row, rows) = (s.cols + 1, s.rows());
                        let tall = tall((u + 1.0) * 0.5);
                        let side = (1.0 - u.abs()) * s.flat[rows / 2 * row + s.cols].x;
                        let edge = h.flat.y.min(tall - h.flat.y).min(side);
                        let bound = 0.0052 * size;
                        o.trim = line(edge, bound, texel);
                        o.high += 0.0006 * o.trim - 0.0004 * bump(edge - bound, 0.0006);
                        o.dark += 0.18 * bump(edge - bound, 0.0006);
                        // Welded, in small dots.
                        o.dark += 0.12 * line((edge / 0.0017).rem_euclid(1.0) - 0.5, 0.2, texel / 0.0017) * line((h.flat.dot(Vec2::new(1.0, 1.0)) / 0.0017).rem_euclid(1.0) - 0.5, 0.2, texel / 0.0017) * o.trim;
                        let wire = tall - h.flat.y - 0.0032 * size;
                        o.high += 0.0009 * bump(wire, 0.0013) * line(h.flat.x, 0.044 * size, texel);
                        if o.trim < 0.5 {
                            let p = (v * 4.0).rem_euclid(1.0);
                            let down = p * tall * 0.25;
                            o.dark += 0.42 * smooth(0.0032, 0.0, down) * smooth(0.02, 0.06, v);
                            o.high += 0.0007 * p;
                        }
                    }
                    "base_cup_mask" => {
                        let off = h.flat.x;
                        o.high += 0.0008 * bump(off, 0.0016);
                        for x in [0.0045, 0.0062] {
                            o.dark += 0.16 * line(off.abs() - x, 0.0003, texel) * line((h.flat.y / 0.0022).rem_euclid(1.0) - 0.5, 0.32, texel / 0.0022);
                        }
                        let (row, rows) = (s.cols + 1, s.rows());
                        let tall = tall((u + 1.0) * 0.5);
                        let edge = h.flat.y.min(tall - h.flat.y).min((1.0 - u.abs()) * s.flat[rows / 2 * row + s.cols].x);
                        for x in [0.0035, 0.0052] {
                            o.dark += 0.2 * line(edge - x, 0.0003, texel) * line((h.flat.x / 0.0022).rem_euclid(1.0) - 0.5, 0.32, texel / 0.0022);
                            o.high -= 0.0003 * bump(edge - x, 0.0006);
                        }
                        if self.cut.valve {
                            // A round valve on their right cheek, with slots across it.
                            let d = Vec2::new(h.flat.x + 0.034 * size, h.flat.y - tall * 0.42);
                            let r = d.length();
                            let on = line(r, 0.0125 * size, texel);
                            o.trim = o.trim.max(on);
                            o.high += 0.0032 * smooth(0.0132 * size, 0.0108 * size, r) - 0.0011 * on * line((d.y / 0.0042).rem_euclid(1.0) - 0.5, 0.2, texel / 0.0042) * line(r, 0.0092 * size, texel);
                            o.dark += on * (0.5 * line((d.y / 0.0042).rem_euclid(1.0) - 0.5, 0.2, texel / 0.0042) * line(r, 0.0092 * size, texel) + 0.3 * bump(r - 0.0125 * size, 0.0007));
                        }
                    }
                    "base_bandana" => {
                        let tall = tall(h.az / TAU + 0.5);
                        for at in [h.flat.y - 0.005, tall - h.flat.y - 0.005] {
                            o.thread = o.thread.max(stitches(at, h.flat.x, texel) * f.seams * 0.7);
                            o.high -= 0.0004 * bump(at + 0.0012, 0.0008);
                        }
                        o.dark += 0.12 * bump(tall - h.flat.y, 0.004);
                    }
                    _ => {
                        // Of the patch: stitched round, and bound.
                        let edge = h.flat.y;
                        o.trim = line(edge, 0.0021 * size, texel);
                        o.high += 0.0007 * o.trim;
                        o.dark += 0.3 * bump(edge - 0.0021 * size, 0.0006);
                        o.thread = o.thread.max(stitches(edge - 0.0042 * size, h.az * 0.02, texel) * f.seams);
                    }
                }
            }
            _ => {}
        }
        o
    }

    fn spot(&self, place: &str) -> Option<Spot> {
        let s = self.sheets.first().filter(|s| s.part == Part::Cloth)?;
        if (place == "eyepatch") != (self.id == "base_eyepatch") {
            return None;
        }
        if self.id == "base_eyepatch" {
            // Seen from before it.
            return Some(Spot { on: 0, above: true, col: 0, at: self.seen(s.at[(s.rows() - 1) * (s.cols + 1)]) });
        }
        let (row, mid) = (s.cols + 1, s.rows() / 2);
        let to = if self.id == "base_bandana" { 0.17 } else if self.cut.hang { 0.0 } else { 0.27 };
        let (col, share) = match place { "mask front" => (s.cols / 2, 0.5), "left mask side" => (s.cols / 2 + (to * s.cols as f32) as usize, 0.6), "right mask side" => (s.cols / 2 - (to * s.cols as f32) as usize, 0.6), _ => return None };
        let share = if self.id == "base_bandana" { share + 0.12 } else { share };
        Some(Spot { on: 0, above: false, col, at: Vec2::new(0.0, s.flat[(s.rows() - 1) * row + col].y * share).max(Vec2::new(0.0, s.flat[mid * row + col].y * 0.5)) })
    }

    fn seen(&self, p: Vec3) -> Vec2 {
        Vec2::new(p.x, p.y)
    }

    fn is_trim(&self, s: &Sheet) -> bool {
        // Glasses' lenses take the second colour, and goggles' strap keeps the first.
        s.part == Part::Strap && self.sheets.first().is_some_and(|s| s.part == Part::Cloth)
    }

    fn printed(&self, s: &Sheet, h: &Here) -> Vec2 {
        // Level, whichever way the edges go: measured from those it would turn at the middle of the face.
        match self.id {
            _ if s.part != Part::Cloth => h.flat,
            "base_bandana" => Vec2::new(h.az * 0.088 * self.size, h.at.y),
            _ => Vec2::new(h.flat.x, h.at.y),
        }
    }

    fn up(&self, h: &Here) -> f32 {
        (h.at.y / self.size / 0.2 + 1.0).clamp(0.0, 1.0)
    }

    fn wears(&self, s: &Sheet, h: &Here) -> f32 {
        if s.part == Part::Cloth { smooth(0.012, 0.0, h.flat.y).max(0.3) } else { 0.6 }
    }

    fn grime(&self, h: &Here) -> f32 {
        bump(h.at.y / self.size + 0.08, 0.02) * 0.6
    }

    fn edging(&self) -> f32 {
        if self.id == "base_eyepatch" { 0.42 } else { 0.86 }
    }

    fn ribs(&self) -> f32 {
        120.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterDoc, Human, export, people};

    fn wearing(person: &str, slot: &str, id: &str, set: &[(&str, f32)]) -> Human {
        let mut d = people::person(person).unwrap().instead_of(&CharacterDoc::default());
        // Soles lift all of it.
        d.wear.put("shoes", None);
        d.wear.put(slot, Some(id));
        let mut c = d.wear.get(slot).unwrap().cut.unwrap();
        set.iter().for_each(|(n, v)| assert!(c.set(n, *v)));
        d.wear.recut(slot, c);
        let mut h = Human::new(d.settings);
        h.dress(&d.wear);
        h
    }

    /// Pulled down, a mask ends under the chin in one even edge: it goes neither down the throat nor up into the neck.
    #[test]
    fn a_mask_ends_evenly_under_a_chin() {
        for person in ["Daniel", "Omar", "Mei", "Priya", "Walter"] {
            for (id, rise) in [("base_mask", -0.5), ("base_mask", -1.0), ("base_cup_mask", -1.0)] {
                let h = wearing(person, MASK, id, &[("rise", rise)]);
                let g = &h.gear[0].1;
                // Its first row is the lowest. From the middle it goes up a little to both sides.
                let low: Vec<f32> = g.sheets[0].at[14..31].iter().map(|p| p.y * 1000.0).collect();
                for (i, w) in low.windows(2).enumerate() {
                    let up = (w[1] - w[0]) * if i < 8 { -1.0 } else { 1.0 };
                    assert!((-0.6..4.0).contains(&up), "{person} {id} {rise}: from {:.1} to {:.1} mm", w[0], w[1]);
                }
            }
        }
    }

    /// The face is under a mask, up or down: no skin that is drawn, and no beard, is out through it.
    #[test]
    fn nothing_comes_through_a_mask() {
        for person in ["Daniel", "Omar", "Mei", "Walter"] {
            for (id, rise) in [("base_mask", 0.0), ("base_mask", -0.5), ("base_mask", -1.0), ("base_cup_mask", 0.0), ("base_bandana", 0.0)] {
                let h = wearing(person, MASK, id, &[("rise", rise)]);
                let g = &h.gear[0].1;
                // Right under the chin the throat is before its lowest edge.
                let low = if rise == -1.0 { 0.2 } else { 0.06 };
                let prims = &h.model.meshes[0].prims;
                let hair = 1 + h.slots().position(|s| s == "hair").unwrap();
                for (what, p) in [("skin", &prims[0]), ("hair", &prims[hair])] {
                    let out = p.indices.iter().filter(|i| {
                        let q = (p.positions[**i as usize] - g.mid) / g.size;
                        g.covers.iter().any(|c| {
                            let Cover::Cloth { round, .. } = c else { return false };
                            let (az, _, far) = round.of(q);
                            c.cloth(q).is_some_and(|(v, r, u)| (low..0.94).contains(&v) && u.abs() < 0.9 && az.abs() < 1.0 && far > r + 0.0004 && far < r + if what == "skin" { 0.02 } else { 0.0 })
                        })
                    }).count();
                    assert!(out == 0, "{person} {id} {rise}: {out} of the {what}");
                }
            }
        }
    }

    /// Glasses keep off the eyes, the lashes and the skin of any face.
    #[test]
    fn glasses_stand_off_the_face() {
        for person in ["Daniel", "Kofi", "Mei", "Nora"] {
            for id in ["base_glasses", "base_sunglasses", "base_goggles"] {
                let h = wearing(person, EYEWEAR, id, &[]);
                let of = |slot: &str| &h.model.meshes[0].prims[1 + h.slots().position(|s| s == slot).unwrap()];
                let glass = of(LENSES);
                // What is straight behind each place of the glass.
                for p in &glass.positions {
                    for q in of("lashes").positions.iter().chain(&of("eyes").positions).filter(|q| (**q - *p).truncate().length() < 0.003) {
                        assert!(p.z > q.z + 0.001, "{person} {id}: {p} {q}");
                    }
                }
                assert!(glass.indices.iter().all(|i| (*i as usize) < glass.positions.len()));
            }
        }
    }

    /// An eyepatch's band is under a hat, and nowhere out through it.
    #[test]
    fn a_band_goes_under_a_hat() {
        let mut d = people::person("Lucia").unwrap().instead_of(&CharacterDoc::default());
        d.wear.put("shoes", None);
        d.wear.put(EYEWEAR, Some("base_eyepatch"));
        for (hat, ..) in crate::hats::KINDS {
            d.wear.put("hat", Some(hat));
            let mut h = Human::new(d.settings);
            h.dress(&d.wear);
            let p = &h.model.meshes[0].prims[1 + h.slots().position(|s| s == EYEWEAR).unwrap()];
            let top = h.model.meshes[0].prims[1 + h.slots().position(|s| s == "hat").unwrap()].positions.iter().map(|p| p.y).fold(0.0, f32::max);
            assert!(p.indices.len() > 300 && p.indices.iter().all(|i| p.positions[*i as usize].y < top - 0.05 && p.positions[*i as usize].z > 0.0), "{hat}");
        }
    }

    /// A file has each as a mesh of its own, the glass see-through, and it stays so with fewer triangles.
    #[test]
    fn a_file_has_them() {
        let mut d = people::person("Mei").unwrap().instead_of(&CharacterDoc::default());
        for (slot, id) in [("hat", "base_fedora"), (MASK, "base_mask"), (EYEWEAR, "base_sunglasses")] {
            d.wear.put(slot, Some(id));
        }
        let mut h = Human::new(d.settings);
        h.dress(&d.wear);
        h.paint();
        for most in [None, Some(15_000)] {
            let m = export::model(&mut h, &crate::Clips::built_in(), None, &export::Options { triangles: most, texture: 256, clips: vec![], fit: false, speech: false, faces: Some(vec![]), capture: false, hair: false, helpers: true });
            for name in ["Hat", "Mask", "Eyewear", LABEL] {
                let i = m.nodes.iter().position(|n| n.name == name).unwrap_or_else(|| panic!("no {name}"));
                let p = &m.meshes[m.nodes[i].mesh.unwrap()].prims[0];
                assert!(p.indices.len() / 3 > 30, "{name}");
                assert!(m.materials[p.material.unwrap()].alpha == if name == LABEL { Alpha::Blend } else { Alpha::Opaque }, "{name}");
            }
        }
    }
}
