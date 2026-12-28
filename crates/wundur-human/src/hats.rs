//! Hats Wundur makes. Each is worked out round the head as it is: a band that lies on it where a
//! hat is worn, a crown over that, and a brim, a peak or a turn-up. They go with the head bone.
//!
//! Hair is what the hat makes of it. What is above the hat's edge is in the hat and isn't drawn;
//! just under the edge hair is pressed to the head, as a band presses it, and below that it is as
//! it was cut. So any hair goes with any hat, and nothing comes through ([`Hat::press`]).
//!
//! Lengths are in metres, in the hat's own frame: from the middle of the skull, up as the hat is
//! tilted, its front ahead.

use std::f32::consts::{PI, TAU};

use wundur_render::glam::{Quat, Vec2, Vec3, Vec4};
use wundur_render::gltf::{Prim, Texture};

use crate::data::Body;
use crate::doc::{Color, Cut, Fabric, Finish, Pattern};
use crate::fabric::{self, cloudy, noise};
use crate::hairdo::smooth;

pub(crate) const SLOT: &str = "hat";

/// Those there are: id, name, and the colour each is unless another is chosen.
pub const KINDS: [(&str, &str, Color); 7] = [
    ("base_cap", "Baseball cap", Color([30, 37, 56])),
    ("base_beanie", "Beanie", Color([132, 58, 46])),
    ("base_fedora", "Fedora", Color([98, 84, 72])),
    ("base_cowboy", "Cowboy hat", Color([134, 98, 64])),
    ("base_bucket", "Bucket hat", Color([152, 146, 118])),
    ("base_beret", "Beret", Color([128, 32, 40])),
    ("base_top_hat", "Top hat", Color([30, 30, 34])),
];

pub fn is_hat(id: &str) -> bool {
    KINDS.iter().any(|k| k.0 == id)
}

/// The colour of one unless another is chosen.
pub fn usual_color(id: &str) -> Color {
    KINDS.iter().find(|k| k.0 == id).map_or(Color([90, 90, 90]), |k| k.2)
}

/// Where art goes on one, by the names tattoos have places by.
pub const PLACES: [&str; 6] = ["hat front", "hat back", "left hat side", "right hat side", "hat top", "hat brim"];

/// How the head is measured: ways round it, and heights from the middle of the skull.
const WAYS: usize = 48;
const LEVELS: usize = 34;
const LOW: f32 = -0.21;
const STEP: f32 = 0.01;
/// Columns of a hat's mesh.
const ROUND: usize = 72;

/// How far the head reaches at each height, every way round.
pub(crate) struct Form(Vec<f32>);

impl Form {
    /// From triangles in the hat's frame.
    pub fn of(tris: &[[Vec3; 3]], size: f32) -> Form {
        let rows: Vec<usize> = (0..LEVELS).collect();
        let far = crate::wear::over(&rows, |row| {
            let y = (LOW + *row as f32 * STEP) * size;
            let near: Vec<&[Vec3; 3]> = tris.iter().filter(|t| t.iter().any(|p| p.y >= y) && t.iter().any(|p| p.y <= y)).collect();
            let mut out = [0.0f32; WAYS];
            for (i, out) in out.iter_mut().enumerate() {
                let a = i as f32 / WAYS as f32 * TAU;
                let (way, side) = (Vec2::new(a.sin(), a.cos()), Vec2::new(a.cos(), -a.sin()));
                for t in &near {
                    // Where its sides cross this height, and that line this way.
                    let mut cross = [Vec2::ZERO; 3];
                    let mut n = 0;
                    for k in 0..3 {
                        let (p, q) = (t[k], t[(k + 1) % 3]);
                        if (p.y - y) * (q.y - y) <= 0.0 && p.y != q.y {
                            let at = p.lerp(q, (y - p.y) / (q.y - p.y));
                            cross[n] = Vec2::new(at.x, at.z);
                            n += 1;
                        }
                    }
                    for (p, q) in [(0, 1), (1, 2)].into_iter().filter(|x| x.1 < n).map(|(a, b)| (cross[a], cross[b])) {
                        let (a, b) = (p.dot(side), q.dot(side));
                        if a * b <= 0.0 && a != b {
                            *out = out.max(p.lerp(q, a / (a - b)).dot(way));
                        }
                    }
                }
            }
            // Where nothing is that way, as beside it.
            for i in 0..WAYS {
                if out[i] <= 0.0 {
                    let find = |by: usize| (1..WAYS / 2).map(|k| out[(i + k * by) % WAYS]).find(|r| *r > 0.0);
                    out[i] = match (find(1), find(WAYS - 1)) { (Some(a), Some(b)) => (a + b) * 0.5, (a, b) => a.or(b).unwrap_or(0.0) };
                }
            }
            out
        });
        Form(far.into_iter().flatten().collect())
    }

    pub fn at(&self, az: f32, y: f32, size: f32) -> f32 {
        let a = (az / TAU).rem_euclid(1.0) * WAYS as f32;
        let h = ((y / size - LOW) / STEP).clamp(0.0, LEVELS as f32 - 1.001);
        let (i, j) = (a as usize, h as usize);
        let get = |i: usize, j: usize| self.0[j * WAYS + i % WAYS];
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        mix(mix(get(i, j), get(i + 1, j), a.fract()), mix(get(i, j + 1), get(i + 1, j + 1), a.fract()), h.fract())
    }
}

/// What a part of a hat is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    /// Round the head and over it: the first of its rows that lie flat on top.
    Crown(usize),
    /// What stands out, from above and from below.
    Above,
    Below,
    /// What is turned up.
    Fold,
    /// The button of a cap, a beret's stalk, a bobble.
    Knob,
    /// Of what is worn on the face ([`crate::gear`]): cloth, a
    /// strap or a cord, and what is hard.
    Cloth,
    Strap,
    Frame,
}

/// A part's mesh: rows of places, and where it is on the picture.
pub(crate) struct Sheet {
    pub part: Part,
    pub cols: usize,
    pub at: Vec<Vec3>,
    /// Of each place: how far round it lies (radians), and where it is on the cloth it was cut
    /// from (metres).
    pub az: Vec<f32>,
    pub flat: Vec<Vec2>,
    /// Left, top, width and height, from 0 to 1.
    pub on: [f32; 4],
    /// Whether it closes round.
    pub closed: bool,
}

/// Where each part has room on the picture.
const CROWN: [f32; 4] = [0.0, 0.004, 1.0, 0.452];
const ABOVE: [f32; 4] = [0.0, 0.466, 1.0, 0.2];
const BELOW: [f32; 4] = [0.0, 0.676, 1.0, 0.2];
const FOLD: [f32; 4] = [0.0, 0.886, 0.8, 0.108];
const KNOB: [f32; 4] = [0.815, 0.886, 0.18, 0.108];

impl Sheet {
    pub fn new(part: Part, cols: usize, on: [f32; 4], closed: bool) -> Sheet {
        Sheet { part, cols, at: vec![], az: vec![], flat: vec![], on, closed }
    }

    pub fn rows(&self) -> usize {
        self.at.len() / (self.cols + 1)
    }

    pub fn row(&mut self, of: impl Fn(f32) -> (Vec3, f32)) {
        for c in 0..=self.cols {
            let (p, az) = of(c as f32 / self.cols as f32);
            self.at.push(p);
            self.az.push(az);
        }
    }

    /// The first of its rows that lie flat, seen from above.
    pub fn top(&self) -> usize {
        match self.part { Part::Crown(top) => top, Part::Above | Part::Below => 0, _ => usize::MAX }
    }

    /// Lay it out: along each row from its front, and from row to row.
    pub fn lay_out(&mut self) {
        let (row, front) = (self.cols + 1, self.cols / 2);
        self.flat = vec![Vec2::ZERO; self.at.len()];
        let mut high = vec![0.0f32; row];
        for r in 0..self.rows() {
            let at = |c: usize| self.at[r * row + c];
            if r > 0 {
                (0..row).for_each(|c| high[c] += at(c).distance(self.at[(r - 1) * row + c]));
            }
            let mut far = vec![0.0f32; row];
            (front + 1..row).for_each(|c| far[c] = far[c - 1] + at(c).distance(at(c - 1)));
            (0..front).rev().for_each(|c| far[c] = far[c + 1] - at(c).distance(at(c + 1)));
            for c in 0..row {
                self.flat[r * row + c] = Vec2::new(far[c], high[c]);
            }
        }
    }

    pub fn uv(&self) -> impl Iterator<Item = Vec2> + '_ {
        let ([x, y, w, h], rows, row) = (self.on, self.rows() as f32 - 1.0, self.cols + 1);
        // The picture's rows go down.
        (0..self.at.len()).map(move |i| Vec2::new(x + w * (i % row) as f32 / self.cols as f32, y + h * (1.0 - (i / row) as f32 / rows)))
    }

    pub fn tris(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        let row = self.cols + 1;
        (0..self.rows() - 1).flat_map(move |r| (0..self.cols).flat_map(move |c| {
            let a = r * row + c;
            [[a, a + 1, a + row], [a + 1, a + row + 1, a + row]].map(|t| t.map(|i| i as u32))
        })).filter(|t| { let [a, b, c] = t.map(|i| self.at[i as usize]); (b - a).cross(c - a).length() > 1e-10 })
    }

    pub fn normals(&self) -> Vec<Vec3> {
        let (row, rows) = (self.cols + 1, self.rows());
        let mut out = vec![Vec3::ZERO; self.at.len()];
        for t in self.tris() {
            let t = t.map(|i| i as usize);
            let n = (self.at[t[1]] - self.at[t[0]]).cross(self.at[t[2]] - self.at[t[0]]);
            t.iter().for_each(|i| out[*i] += n);
        }
        for r in 0..rows {
            if self.closed {
                let n = out[r * row] + out[r * row + row - 1];
                (out[r * row], out[r * row + row - 1]) = (n, n);
            }
            // Rows drawn together to one place face one way.
            let run = r * row..(r + 1) * row;
            if self.at[run.clone()].iter().all(|p| p.distance(self.at[run.start]) < 1e-5) {
                let n = out[run.clone()].iter().sum::<Vec3>();
                out[run].iter_mut().for_each(|o| *o = n);
            }
        }
        out.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
    }
}

/// The middle of the skull, and how large the head is beside the packed one.
pub(crate) fn skull(pos: &[Vec3]) -> (Vec3, f32) {
    static AT: std::sync::OnceLock<[usize; 4]> = std::sync::OnceLock::new();
    let base = &Body::get().base;
    let marks = AT.get_or_init(|| [Vec3::new(0.75, 7.6, 0.55), Vec3::new(-0.75, 7.6, 0.55), Vec3::new(0.0, 6.8, 1.55), Vec3::new(0.0, 8.5, 0.55)].map(crate::growths::nearest));
    let at = |i: usize| pos[marks[i]];
    let size = at(2).distance(at(3)) / (base[marks[2]].distance(base[marks[3]]) * 0.1);
    ((at(0) + at(1)) * 0.5 - Vec3::Y * 0.005 * size, size)
}

/// A hat on a head.
pub(crate) struct Hat {
    id: &'static str,
    cut: Cut,
    /// The middle of the skull, how the hat is turned from upright, and how large the head is beside the packed one.
    mid: Vec3,
    turn: Quat,
    size: f32,
    /// The head with its ears.
    whole: Form,
    /// How far the band is off the middle, each way round, and how high its edge is.
    band: Vec<f32>,
    edge: f32,
    sheets: Vec<Sheet>,
}

/// One within `half` of 0, falling to nothing at twice that.
pub(crate) fn bump(x: f32, half: f32) -> f32 {
    (-(x / half).powi(2)).exp()
}

/// The way from one direction to another, the short way round.
pub(crate) fn off(a: f32, b: f32) -> f32 {
    (a - b + PI).rem_euclid(TAU) - PI
}

impl Hat {
    /// `pos`: the body's positions, in metres.
    pub fn new(id: &str, c: &Cut, pos: &[Vec3]) -> Option<Hat> {
        let id = KINDS.iter().find(|k| k.0 == id)?.0;
        let body = Body::get();
        let (mid, size) = skull(pos);
        // Lower behind than in front, as hats are worn.
        let usual = if id == "base_beanie" { 0.25 } else { 0.21 };
        let turn = Quat::from_rotation_z(-c.lean * 0.3) * Quat::from_rotation_x(-(usual - 0.35 * c.tilt));
        let back = turn.inverse();
        let skin = &body.parts[0];
        let tris: Vec<([Vec3; 3], bool)> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().any(|v| body.base[*v].y > 5.2)).map(|t| {
            (t.map(|v| back * (pos[v] - mid)), t.iter().any(|v| crate::groom::in_ear(&body.base[*v])))
        }).collect();
        let whole = Form::of(&tris.iter().map(|t| t.0).collect::<Vec<_>>(), size);
        let bare = Form::of(&tris.iter().filter(|t| !t.1).map(|t| t.0).collect::<Vec<_>>(), size);

        let edge = (match id { "base_beanie" => -0.02, "base_bucket" => -0.002, "base_beret" => 0.006, _ => -0.012 } + 0.02 * c.rise) * size;
        let room = (0.0055 + 0.004 * c.fit + 0.004 * c.fit.max(0.0)) * size;
        // As round as a band is that is pulled tight, and nowhere in the head.
        let far: Vec<f32> = (0..ROUND).map(|i| { let a = i as f32 / ROUND as f32 * TAU; (0..5).map(|k| bare.at(a, edge + k as f32 * 0.008 * size, size)).fold(0.0, f32::max) }).collect();
        let mut band = vec![0.0f32; ROUND];
        for k in 0..5 {
            let (s, co) = (0..ROUND).map(|i| { let a = (i * k) as f32 / ROUND as f32 * TAU; (far[i] * a.sin(), far[i] * a.cos()) }).fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1));
            let n = if k == 0 { 1.0 } else { 2.0 } / ROUND as f32;
            band.iter_mut().enumerate().for_each(|(i, b)| { let a = (i * k) as f32 / ROUND as f32 * TAU; *b += n * (s * a.sin() + co * a.cos()) });
        }
        let short = far.iter().zip(&band).map(|(f, b)| f - b).fold(0.0, f32::max);
        band.iter_mut().for_each(|b| *b += short + room);

        let mut hat = Hat { id, cut: *c, mid, turn, size, whole, band, edge, sheets: vec![] };
        hat.make(&bare, room);
        hat.sheets.iter_mut().for_each(Sheet::lay_out);
        Some(hat)
    }

    /// How far the band is off the middle this way.
    fn band(&self, az: f32) -> f32 {
        let a = (az / TAU).rem_euclid(1.0) * ROUND as f32;
        let (i, k) = (a as usize % ROUND, a.fract());
        self.band[i] + (self.band[(i + 1) % ROUND] - self.band[i]) * k
    }

    /// The front of the hat is turned this far round the head.
    fn front(&self) -> f32 {
        self.cut.turn * PI
    }

    fn make(&mut self, bare: &Form, room: f32) {
        let (s, c, edge, id) = (self.size, self.cut, self.edge, self.id);
        let front = self.front();
        let place = |az: f32, far: f32, y: f32| Vec3::new(az.sin() * far, y, az.cos() * far);
        // Out of the head, the way from its middle.
        let clear = |p: Vec3, by: f32| {
            let long = p.length().max(1e-5);
            let way = p / long;
            let az = way.x.atan2(way.z);
            let flat = Vec2::new(way.x, way.z).length();
            let head = (0..=40).rev().map(|k| (0.07 + k as f32 * 0.002) * s).find(|r| flat * r < bare.at(az, way.y * r, s)).unwrap_or(0.0);
            if head > 0.0 && way.y > 0.05 && long < head + by { way * (head + by) } else { p }
        };
        // How high the skull is over the hat's edge.
        let skull = (0..LEVELS).rev().map(|k| (LOW + k as f32 * STEP) * s).find(|y| bare.at(0.0, *y, s) > 0.02).unwrap_or(0.09 * s) + 0.008 * s - edge;
        let col = |k: f32| (k - 0.5) * TAU;
        let dome = matches!(id, "base_cap" | "base_beanie");
        let mut crown = Sheet::new(Part::Crown(usize::MAX), ROUND, CROWN, true);
        // Turned in at its edge, onto the head.
        crown.row(|k| { let az = col(k) + front; (place(az, bare.at(az, edge, s) - 0.001, edge + 0.004 * s), col(k)) });
        crown.row(|k| { let az = col(k) + front; (place(az, self.band(az) - 0.0012, edge + 0.0004), col(k)) });
        match id {
            _ if dome => {
                let slouch = if id == "base_beanie" { (c.slouch + 1.0) * 0.5 } else { 0.0 };
                let tall = skull + room + (if id == "base_cap" { 0.001 + 0.02 * c.crown } else { 0.006 + 0.03 * c.crown.max(-0.4) + 0.05 * slouch }) * s;
                let rows = 26;
                for r in 0..=rows {
                    let t = r as f32 / rows as f32 * PI * 0.5;
                    crown.row(|k| {
                        let l = col(k);
                        let az = l + front;
                        let (out, up) = if id == "base_cap" { (t.cos().max(0.0).powf(0.72), t.sin().powf(0.97)) } else { (t.cos().max(0.0).powf(0.86), t.sin()) };
                        // The front panels of a cap stand up before they go back.
                        let stiff = if id == "base_cap" { bump(l, 0.85) * (0.3 + 0.25 * c.crown) } else { 0.0 };
                        let out = out + (t.cos().max(0.0).powf(0.42) - out) * stiff;
                        let mut p = place(az, self.band(az) * out, edge + tall * up);
                        if slouch > 0.0 {
                            // What is over falls back, in soft folds.
                            let over = smooth(0.45, 1.0, up) * slouch;
                            let behind = place(front, 1.0, 0.0);
                            p -= behind * over * 0.062 * s;
                            p.y -= over * 0.03 * s * smooth(-0.06, 0.08, -(p.dot(behind)) / s);
                            let wave = (up * 17.0 + 1.6 * (l * 2.0).sin()).sin() * bump(up - 0.62, 0.3) * smooth(0.2, 1.0, -l.cos() * 0.5 + 0.5);
                            p += Vec3::new(p.x, 0.0, p.z).normalize_or_zero() * wave * 0.004 * slouch * s;
                        }
                        (clear(p, room.max(0.0035)), l)
                    });
                }
            }
            "base_beret" => {
                let wide = (0.034 + 0.022 * c.size) * s;
                let soft = 0.5 + 0.5 * c.slouch;
                let rows = 28;
                let binding = 0.013 * s;
                crown.row(|k| { let az = col(k) + front; (place(az, self.band(az), edge + 0.001), col(k)) });
                crown.row(|k| { let az = col(k) + front; (place(az, self.band(az), edge + binding), col(k)) });
                for r in 1..=rows {
                    let t = r as f32 / rows as f32;
                    crown.row(|k| {
                        let l = col(k);
                        let az = l + front;
                        // It is drawn over to one side (their right), where it hangs.
                        let to = 0.5 + 0.5 * (l + PI * 0.5).cos();
                        let to = to * to * (3.0 - 2.0 * to);
                        let far = wide * (0.25 + 1.2 * to);
                        let hang = (0.036 - (0.034 + 0.022 * soft) * to) * s;
                        let b = self.band(az);
                        let p = if t < 0.3 {
                            // Out from the binding, and round.
                            let a = t / 0.3 * PI * 0.5;
                            place(az, b + far * a.sin(), edge + binding + hang * (1.0 - a.cos()) + 0.004 * s * a.sin())
                        } else {
                            let a = (t - 0.3) / 0.7;
                            let roll = 0.02 * s * (0.6 + 0.4 * to);
                            let low = edge + binding + hang + 0.004 * s;
                            let y = low + roll * (1.0 - (1.0 - (a / 0.22).min(1.0)).powi(2)).max(0.0).sqrt() + (skull + 0.012 * s - low - roll + edge) * smooth(0.0, 0.62, a);
                            place(az, (b + far) * (1.0 - a.powf(1.1)), y)
                        };
                        // Soft dents run in from its rim.
                        let dent = (l * 5.0 + 1.3 * (l * 2.0).sin()).sin() * 0.0022 * s * (0.4 + soft) * bump(t - 0.5, 0.2);
                        (clear(p + Vec3::Y * dent, 0.006 * s), l)
                    });
                }
            }
            _ => {
                let (high, narrow) = match id { "base_bucket" => (-0.006, 0.2), "base_top_hat" => (0.062, -0.02), "base_cowboy" => (0.02, 0.12), _ => (0.012, 0.13) };
                let tall = (skull + (0.008 + high + if id == "base_top_hat" { 0.045 } else { 0.03 } * c.crown) * s).max(skull - 0.002 * s);
                let narrow = narrow + 0.11 * c.taper;
                let hard = match id { "base_top_hat" => 0.004, "base_bucket" => 0.02, _ => 0.02 } * s;
                let ribbon = if c.band { self.ribbon() } else { 0.0 };
                let pinch = 0.5 + 0.5 * c.pinch;
                let shape = |l: f32, mut far: f32, mut y: f32, top: f32| {
                    let up = ((y - edge) / tall).clamp(0.0, 1.0);
                    if matches!(id, "base_fedora" | "base_cowboy") {
                        // Pinched at both sides of the front.
                        let grip = bump(l.abs() - 0.62, 0.3) * smooth(0.4, 1.0, up) * pinch;
                        far *= 1.0 - 0.2 * grip;
                        let (x, z) = (l.sin() * far / s, l.cos() * far / s);
                        let long = smooth(-0.085, -0.03, z) * (1.0 - 0.75 * smooth(0.03, 0.1, z));
                        let near = smooth(0.75, 1.0, up).max(top);
                        let mut dent = bump(x, if id == "base_cowboy" { 0.015 } else { 0.026 - 0.1 * z.max(0.0) }) * long;
                        if id == "base_cowboy" {
                            dent = dent * 0.75 + 1.1 * bump(x.abs() - 0.052, 0.02) * smooth(-0.075, -0.02, z) * (1.0 - 0.5 * smooth(0.02, 0.09, z));
                        }
                        y -= 0.03 * dent * near * pinch * s;
                        // Its front is the highest of it.
                        y += 0.012 * smooth(-0.08, 0.09, z) * near * pinch * s;
                    }
                    (far, y)
                };
                let side = |up: f32| {
                    let flare = if id == "base_top_hat" { 0.05 * smooth(0.35, 1.0, up) - 0.035 * (up * PI).sin() } else { 0.0 };
                    1.0 - narrow * up.powf(1.25) + flare
                };
                let mut ups: Vec<f32> = (0..=16).map(|k| k as f32 / 16.0 * (1.0 - hard / tall)).collect();
                if ribbon > 0.0 {
                    let end = ribbon / tall;
                    ups.retain(|u| (*u - end).abs() > 0.015);
                    ups.extend([end - 0.002, end + 0.002]);
                    ups.sort_by(f32::total_cmp);
                }
                for up in ups {
                    crown.row(|k| {
                        let l = col(k);
                        let over = if up * tall < ribbon { 0.0014 } else { 0.0 };
                        let (far, y) = shape(l, self.band(l + front) * side(up) + over, edge + 0.0005 + tall * up, 0.0);
                        (clear(place(l + front, far, y), 0.003), l)
                    });
                }
                let first = crown.rows();
                for r in 1..=5 {
                    let a = r as f32 / 5.0 * PI * 0.5;
                    crown.row(|k| {
                        let l = col(k);
                        let far = self.band(l + front) * side(1.0) - hard * (1.0 - a.cos());
                        let (far, y) = shape(l, far, edge + tall - hard + hard * a.sin(), 1.0);
                        (clear(place(l + front, far, y), 0.004), l)
                    });
                }
                for r in 1..=9 {
                    let left = 1.0 - r as f32 / 9.0;
                    crown.row(|k| {
                        let l = col(k);
                        let far = (self.band(l + front) * side(1.0) - hard) * left;
                        // A little higher in its middle.
                        let (far, y) = shape(l, far, edge + tall + 0.003 * s * (1.0 - left * left), 1.0);
                        (clear(place(l + front, far, y), 0.004), l)
                    });
                }
                crown.part = Part::Crown(first + 3);
            }
        }
        let mut sheets = vec![];
        let top = crown.at[crown.at.len() - 1];
        sheets.push(crown);

        // What stands out from it: how far, and how high it is there.
        let thick = match id { "base_cap" => 0.0032, "base_bucket" => 0.0022, _ => 0.0026 } * s;
        if id == "base_cap" {
            let long = (0.068 + 0.026 * c.brim) * s;
            let bow = (c.curl + 1.0) * 0.5;
            const HALF: f32 = 1.12;
            let at = |k: f32, r: f32, down: f32| {
                let x = (k - 0.5) * 2.0;
                let l = x * HALF;
                let from = place(l, self.band(l + front) - 0.0015, 0.0);
                let out = long * (1.0 - x.abs().powf(2.7)).max(0.0).powf(0.55);
                let way = Vec3::new(0.3 * l.sin(), 0.0, 1.0).normalize();
                let mut p = from + way * out * r;
                // Down ahead, and bent over from side to side.
                let bend = p.x * p.x / s * (0.6 + 6.0 * bow);
                let dip = (0.16 + 0.05 * bow) * out * r;
                p.y = edge + 0.0015 - dip - bend * r.powf(0.7) * smooth(0.0, 0.35, r) * (out / long).max(0.15) - down;
                (Quat::from_rotation_y(front) * p, l)
            };
            let mut above = Sheet::new(Part::Above, 40, ABOVE, false);
            // From its edge to the band.
            for (r, down) in [(0.997, thick), (1.006, thick * 0.55)].into_iter().chain((0..=10).map(|r| (1.0 - r as f32 / 10.0, 0.0))) {
                above.row(|k| at(k, r, down));
            }
            let mut below = Sheet::new(Part::Below, 40, BELOW, false);
            for r in 0..=10 {
                below.row(|k| at(k, r as f32 / 10.0 * 0.997, thick));
            }
            sheets.extend([above, below]);
        } else if matches!(id, "base_fedora" | "base_cowboy" | "base_bucket" | "base_top_hat") {
            let (long, lift, droop, slope) = match id {
                "base_cowboy" => (0.098 + 0.03 * c.brim, 0.62, 0.2, 0.0),
                "base_bucket" => (0.05 + 0.03 * c.brim, 0.0, 0.0, 0.52),
                "base_top_hat" => (0.048 + 0.02 * c.brim, 0.3, 0.12, 0.0),
                _ => (0.058 + 0.04 * c.brim, 0.16, 0.1, 0.0),
            };
            let long = long * s;
            let at = |k: f32, r: f32, down: f32| {
                let l = col(k);
                let az = l + front;
                let side = l.sin().powi(2);
                let up = (lift + 0.55 * c.curl) * side * r.powf(1.7) - (droop + 0.35 * c.dip) * l.cos().powi(2) * r.powf(1.3) * if id == "base_fedora" && l.cos() < 0.0 { -0.5 } else { 1.0 } - (slope - 0.3 * c.curl * if id == "base_bucket" { 1.0 } else { 0.0 }) * r;
                let up = if id == "base_bucket" { up + 0.05 * (l * 3.0 + 0.7).sin() * r } else { up };
                // As long however it is turned up.
                let out = long * r * (1.0 - 0.3 * (up / r.max(0.05)).abs().min(1.0).powi(2));
                (place(az, self.band(az) - 0.0015 + out, edge + 0.0008 + long * up - down), l)
            };
            let mut above = Sheet::new(Part::Above, ROUND, ABOVE, true);
            for (r, down) in [(0.998, thick), (1.006, thick * 0.5)].into_iter().chain((0..=10).map(|r| (1.0 - r as f32 / 10.0, 0.0))) {
                above.row(|k| at(k, r, down));
            }
            let mut below = Sheet::new(Part::Below, ROUND, BELOW, true);
            below.row(|k| { let l = col(k); let az = l + front; (place(az, bare.at(az, edge, s) - 0.002, edge + 0.003 * s), l) });
            for r in 0..=10 {
                below.row(|k| at(k, r as f32 / 10.0 * 0.998, thick));
            }
            sheets.extend([above, below]);
        }
        if id == "base_beanie" && c.cuff {
            let tall = (0.05 + 0.02 * c.brim) * s;
            let crown = &sheets[0];
            let mut fold = Sheet::new(Part::Fold, ROUND, FOLD, true);
            // Along the cap itself, a little off it: in at its edge, round, up, and in over its top.
            let on = |k: f32, y: f32, by: f32| {
                let c = (k * ROUND as f32).round() as usize;
                let col: Vec<Vec3> = (2..crown.rows()).map(|r| crown.at[r * (ROUND + 1) + c]).collect();
                let i = col.iter().position(|p| p.y > edge + y).unwrap_or(1).max(1);
                let (a, b) = (col[i - 1], col[i]);
                let p = a.lerp(b, ((edge + y - a.y) / (b.y - a.y).max(1e-5)).clamp(-1.0, 1.0));
                p + Vec3::new(p.x, 0.0, p.z).normalize_or_zero() * by
            };
            let puff = 0.0052 * s;
            fold.row(|k| { let az = col(k) + front; (place(az, bare.at(az, edge, s) - 0.001, edge + 0.002 * s), col(k)) });
            for (y, by) in [(-0.0032, 0.0), (-0.0045, 0.45), (-0.002, 0.85), (0.004, 1.0)] {
                fold.row(|k| (on(k, y * s, puff * by), col(k)));
            }
            for r in 1..=8 {
                fold.row(|k| (on(k, 0.004 * s + (tall - 0.006 * s) * r as f32 / 8.0, puff), col(k)));
            }
            for (y, by) in [(0.0008, 0.8), (0.0015, 0.3), (-0.002, -0.2)] {
                fold.row(|k| (on(k, tall + y * s, puff * by), col(k)));
            }
            sheets.push(fold);
        }
        // What is on top of it.
        let knob = match id { "base_cap" if c.button => Some((0.0068, 0.55)), "base_beret" => Some((0.0022, 3.2)), "base_beanie" if c.pom => Some((0.031, 1.0)), _ => None };
        if let Some((wide, high)) = knob {
            let mut ball = Sheet::new(Part::Knob, 24, KNOB, true);
            let pom = id == "base_beanie";
            for r in 0..=14 {
                let t = r as f32 / 14.0 * PI;
                ball.row(|k| {
                    let l = col(k);
                    let mut p = Vec3::new(l.sin() * t.sin(), -t.cos() * high, l.cos() * t.sin()) * wide * s;
                    if pom {
                        p *= 0.9 + 0.22 * noise(Vec3::new(p.x, p.y, p.z) / s * 190.0);
                    }
                    (top + Vec3::Y * if pom { wide * 0.72 * s } else { 0.0 } + p, l)
                });
            }
            sheets.push(ball);
        }
        self.sheets = sheets;
    }

    /// How high the ribbon round it is.
    fn ribbon(&self) -> f32 {
        self.size * match self.id { "base_cowboy" => 0.014, "base_top_hat" => 0.036, "base_bucket" => 0.0, _ => 0.03 }
    }

    fn world(&self, p: Vec3) -> Vec3 {
        self.mid + self.turn * p
    }

    /// Its corners' places on the picture and its triangles.
    pub fn mesh(&self) -> (Vec<Vec2>, Vec<u32>) {
        let (mut uv, mut tris) = (vec![], vec![]);
        for s in &self.sheets {
            let first = uv.len() as u32;
            uv.extend(s.uv());
            tris.extend(s.tris().flatten().map(|i| i + first));
        }
        (uv, tris)
    }

    /// Lay it on the head.
    pub fn lay(&self, prim: &mut Prim) {
        let head = Body::get().joint("mixamorig:Head").expect("a head") as u16;
        prim.positions = self.sheets.iter().flat_map(|s| &s.at).map(|p| self.world(*p)).collect();
        prim.normals = Some(self.sheets.iter().flat_map(Sheet::normals).map(|n| self.turn * n).collect());
        let n = prim.positions.len();
        (prim.joints, prim.weights) = (Some(vec![[head; 4]; n]), Some(vec![Vec4::X; n]));
        let (uv, tris) = self.mesh();
        (prim.uv0, prim.indices) = (Some(uv), tris);
    }

    /// A place in the hat's frame: which way it is, how far off its middle line and how high.
    fn round(&self, p: Vec3) -> (f32, f32, f32) {
        let q = self.turn.inverse() * (p - self.mid);
        (q.x.atan2(q.z), Vec2::new(q.x, q.z).length(), q.y)
    }

    fn back(&self, az: f32, far: f32, y: f32) -> Vec3 {
        self.world(Vec3::new(az.sin() * far, y, az.cos() * far))
    }

    /// How high the underside of its brim is, this way and that far out (past its edge, as at it).
    fn roof(&self, az: f32, far: f32) -> Option<f32> {
        let s = self.sheets.iter().find(|s| s.part == Part::Below && s.closed)?;
        let c = ((az - self.front()) / TAU + 0.5).rem_euclid(1.0) * s.cols as f32;
        let c = c.round() as usize;
        let of = |r: usize| { let p = s.at[r * (s.cols + 1) + c]; (Vec2::new(p.x, p.z).length(), p.y) };
        let mut was = of(1);
        for r in 2..s.rows() {
            let is = of(r);
            if far <= is.0 {
                return Some(was.1 + (is.1 - was.1) * ((far - was.0) / (is.0 - was.0).max(1e-6)).clamp(0.0, 1.0));
            }
            was = is;
        }
        Some(was.1)
    }

    /// Hair as it is under it: what is in the hat isn't drawn, what comes out from under its edge
    /// is pressed to the head there and goes with it, and the rest is as it was.
    pub fn press(&self, hair: &mut Prim) {
        /// Hair further up in the hat than this isn't there.
        const INTO: f32 = 0.0015;
        let s = self.size;
        let head = Body::get().joint("mixamorig:Head").expect("a head") as u16;
        let mut gone = vec![false; hair.positions.len()];
        let (mut joints, mut weights) = (hair.joints.take(), hair.weights.take());
        for (i, p) in hair.positions.iter_mut().enumerate() {
            let (az, far, y) = self.round(*p);
            let over = y - self.edge;
            gone[i] = over > INTO * s;
            // Far below it nothing changes.
            if over < -0.22 * s {
                continue;
            }
            let skin = self.whole.at(az, if over > 0.0 { self.edge } else { y }, s);
            let out = far - skin;
            // An ear is pressed in here (`press_ears`), and the hair over it with it.
            let skin = skin - (skin - (self.band(az) - 0.0036 * s)).max(0.0) * smooth(-0.03 * s, 0.0, over);
            let room = (self.band(az) - 0.0022 * s - skin).max(0.0012 * s);
            // The more of it there is the less room each has, and none passes another.
            let held = if out > 0.0 { room * out / (out + room) } else { out };
            let falls = (0.022 + 0.9 * (out - room).max(0.0) / s) * s;
            let k = 1.0 - smooth(0.0, falls, -over);
            // In it, it is close to the head: from there to hair that stands out below, a triangle
            // passes under the edge and not over it.
            let mut far = skin + out + (held - out) * k - (held.max(0.0) * 0.7) * smooth(0.0, 0.003 * s, over);
            // Nor does it come up through a brim that hangs.
            if over < 0.0 && self.roof(az, far).is_some_and(|roof| y > roof - 0.003 * s) {
                let (mut lo, mut hi) = (skin + held.min(out), far);
                for _ in 0..12 {
                    let mid = (lo + hi) * 0.5;
                    if self.roof(az, mid).is_some_and(|roof| y > roof - 0.003 * s) { hi = mid } else { lo = mid }
                }
                far = lo;
            }
            if k > 0.0 || far < self.round(*p).1 {
                *p = self.back(az, far, self.edge + over.min(0.0015 * s));
            }
            if let (Some(j), Some(w)) = (&mut joints, &mut weights) {
                let much = 1.0 - smooth(0.004 * s, 0.05 * s, -over);
                if much > 0.0 {
                    crate::body::lean(&mut j[i], &mut w[i], &[(head, 1.0)], much);
                }
            }
        }
        (hair.joints, hair.weights) = (joints, weights);
        hair.indices = hair.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|i| gone[*i as usize])).flatten().copied().collect();
    }

    /// What goes up into it isn't drawn there.
    pub fn hide(&self, thing: &mut Prim) {
        let gone: Vec<bool> = thing.positions.iter().map(|p| self.round(*p).2 > self.edge + 0.006 * self.size).collect();
        thing.indices = thing.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().all(|i| gone[*i as usize])).flatten().copied().collect();
    }

    /// Ears it lies over go in under it, folded down there if they are tall. Ones that go far out to the
    /// sides stand out through it, as they would.
    pub fn press_ears(&self, pos: &mut [Vec3]) {
        let (base, s) = (&Body::get().base, self.size);
        for (p, _) in pos.iter_mut().zip(base).filter(|x| x.1.y > 6.6 && x.1.x.abs() > 0.5) {
            let (az, far, y) = self.round(*p);
            let over = y - self.edge;
            let k = smooth(-0.03 * s, 0.0, over);
            // Further in than the hair that lies over them (`press`).
            let past = far - (self.band(az) - 0.0052 * s);
            if k > 0.0 && past > 0.0 && past < 0.03 * s {
                *p = self.back(az, far - past * k, y);
            }
            // The crown is narrower than the band further up.
            if over > 0.0 && past < 0.03 * s {
                let (az, far, _) = self.round(*p);
                *p = self.back(az, far, self.edge + over / (1.0 + over / (0.028 * s)));
            }
        }
    }
}

/// Where a drawing's middle is.
pub(crate) struct Spot {
    pub on: usize,
    pub above: bool,
    pub col: usize,
    pub at: Vec2,
}

/// Something drawn on a hat: where, and its colour (how much of it there is last) at a place that far
/// from its middle, right and up in metres, seen no finer than so much.
pub(crate) struct Drawn<'a> {
    pub place: &'a str,
    /// How far from the place, right and up.
    pub to: Vec2,
    pub reach: f32,
    pub at: Box<dyn Fn(Vec2, f32) -> [f32; 4] + Sync + 'a>,
    /// Whether it takes a light colour where the cloth is dark.
    pub plain: bool,
}

/// What Wundur makes that is worn on the head, in sheets, and paints.
pub(crate) trait Made: Sync {
    fn sheets(&self) -> &[Sheet];
    /// How wide its picture is.
    fn wide(&self) -> usize;
    /// What is sewn on a place, or how it is made there.
    fn sewn(&self, s: &Sheet, h: &Here, f: &Finish) -> Sewn;
    /// Where a place for art is.
    fn spot(&self, place: &str) -> Option<Spot>;
    /// Where something is as one sees it from above, standing before it.
    fn seen(&self, p: Vec3) -> Vec2;
    /// Whether a part is all in the trim's colour when one is chosen.
    fn is_trim(&self, s: &Sheet) -> bool;
    /// Where on its cloth's own pattern a place is, right and up.
    fn printed(&self, _: &Sheet, h: &Here) -> Vec2 {
        h.flat
    }
    /// How high a place is on it, from its edge up: 0 to 1.
    fn up(&self, h: &Here) -> f32;
    /// How much a place wears: what is handled and what stands out most.
    fn wears(&self, s: &Sheet, h: &Here) -> f32;
    /// How much grime gathers there.
    fn grime(&self, h: &Here) -> f32;
    /// How light its trim is beside it, unless a colour is chosen.
    fn edging(&self) -> f32 {
        0.42
    }
    /// Ribs of knitting round it.
    fn ribs(&self) -> f32;

    /// What its picture depends on beside its finish and what is drawn on it.
    fn laid(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        self.sheets().iter().flat_map(|s| &s.at).for_each(|p| p.to_array().map(f32::to_bits).hash(&mut h));
        h.finish()
    }
}

/// What is known of a place on a part.
#[derive(Clone, Copy, Default)]
pub(crate) struct Here {
    pub at: Vec3,
    pub az: f32,
    /// On the cloth, from its front and from its edge; or if it `lies`, as seen from above.
    pub flat: Vec2,
    pub lies: bool,
    /// Which row it is by, and how far to the next.
    pub row: (usize, f32),
    /// Metres to a texel, across and down.
    pub wide: Vec2,
}

impl Sheet {
    fn here(&self, x: f32, y: f32, n: usize) -> Here {
        let (row, rows) = (self.cols + 1, self.rows());
        let c = (x * self.cols as f32).clamp(0.0, self.cols as f32 - 1e-3);
        let r = ((1.0 - y) * (rows - 1) as f32).clamp(0.0, rows as f32 - 1.0 - 1e-3);
        let (i, j) = (c as usize, r as usize);
        let a = j * row + i;
        let (u, v) = (c.fract(), r.fract());
        let k = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
        let of = [a, a + 1, a + row, a + row + 1];
        let mix = |f: &dyn Fn(usize) -> Vec3| (0..4).map(|c| f(of[c]) * k[c]).sum::<Vec3>();
        let p = |c: usize| self.at[of[c]];
        let across = p(1).lerp(p(3), v).distance(p(0).lerp(p(2), v)) * self.cols as f32 / (self.on[2] * n as f32);
        let down = p(2).lerp(p(3), u).distance(p(0).lerp(p(1), u)) * (rows - 1) as f32 / (self.on[3] * n as f32);
        let flat = mix(&|i| self.flat[i].extend(0.0));
        Here { at: mix(&|i| self.at[i]), az: mix(&|i| Vec3::X * self.az[i]).x, flat: flat.truncate(), lies: j >= self.top(), row: (j, v), wide: Vec2::new(across.max(4e-5), down.max(4e-5)) }
    }
}

/// How much of a line there is this far from its middle, for a texel so wide.
pub(crate) fn line(off: f32, half: f32, texel: f32) -> f32 {
    ((half - off.abs()) / texel + 0.5).clamp(0.0, 1.0)
}

/// Stitches along a line, `along` it and so far `off` it: how much thread there is.
pub(crate) fn stitches(off: f32, along: f32, texel: f32) -> f32 {
    let long = 0.0034;
    line(off, 0.00042, texel) * line((along / long).rem_euclid(1.0) - 0.5, 0.36, texel / long)
}

/// What is sewn on a place: how much of the thread's colour, how much darker, of the trim's colour,
/// and how high it stands (metres).
#[derive(Clone, Copy, Default)]
pub(crate) struct Sewn {
    pub thread: f32,
    pub dark: f32,
    pub trim: f32,
    pub high: f32,
    pub metal: f32,
    /// Hard and smooth, of no cloth: 1 dull to 2 like a mirror's metal.
    pub hard: f32,
}

impl Made for Hat {
    fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }

    fn wide(&self) -> usize {
        2048
    }

    fn spot(&self, place: &str) -> Option<Spot> {
        let find = |part: fn(&Part) -> bool| self.sheets.iter().position(|s| part(&s.part));
        let side = |az: f32| {
            let fold = find(|p| *p == Part::Fold);
            let (on, share) = fold.map_or((0, match self.id { "base_cap" => 0.3, "base_beanie" => 0.25, "base_beret" => 0.62, _ => 0.5 }), |i| (i, 0.58));
            let s = &self.sheets[on];
            // Of what stands: over the ribbon, and on a turn-up of that.
            let last = if s.top() < s.rows() { s.top() - 3 } else { s.rows() - 1 };
            let low = if self.cut.band && fold.is_none() { self.ribbon() } else { 0.0 };
            let col = ((az / TAU + 0.5) * s.cols as f32).round() as usize;
            let high = s.flat[last * (s.cols + 1) + col].y;
            Some(Spot { on, above: false, col, at: Vec2::new(0.0, low + (high - low) * share) })
        };
        match place {
            "hat front" => side(0.0),
            "hat back" => side(PI * 0.999),
            "left hat side" => side(PI * 0.5),
            "right hat side" => side(-PI * 0.5),
            "hat top" => Some(Spot { on: 0, above: true, col: 0, at: Vec2::ZERO }),
            "hat brim" => {
                let on = find(|p| *p == Part::Above)?;
                let s = &self.sheets[on];
                // The middle of its front, from the edge to the band.
                let (row, c) = (s.cols + 1, s.cols / 2);
                Some(Spot { on, above: true, col: 0, at: (self.seen(s.at[2 * row + c]) + self.seen(s.at[(s.rows() - 1) * row + c])) * 0.5 })
            }
            _ => None,
        }
    }

    fn seen(&self, p: Vec3) -> Vec2 {
        let p = Quat::from_rotation_y(-self.front()) * p;
        Vec2::new(p.x, -p.z)
    }

    fn is_trim(&self, s: &Sheet) -> bool {
        match s.part { Part::Above | Part::Below => self.id == "base_cap", Part::Fold | Part::Knob => true, _ => false }
    }

    fn up(&self, h: &Here) -> f32 {
        ((h.at.y - self.edge) / (0.13 * self.size)).clamp(0.0, 1.0)
    }

    fn wears(&self, s: &Sheet, h: &Here) -> f32 {
        match s.part { Part::Above | Part::Below => bump(self.rim(s, h), 0.012), Part::Crown(_) => 0.35 + 0.65 * smooth(0.5, 1.0, (h.at.y - self.edge) / (0.12 * self.size)), _ => 0.5 }
    }

    fn grime(&self, h: &Here) -> f32 {
        bump((h.at.y - self.edge).max(0.0), 0.022)
    }

    fn ribs(&self) -> f32 {
        if self.id == "base_beanie" { 78.0 } else { 120.0 }
    }

    fn sewn(&self, s: &Sheet, h: &Here, f: &Finish) -> Sewn {
        let (id, k, c) = (self.id, self.size, &self.cut);
        let texel = h.wide.max_element();
        let mut o = Sewn::default();
        let seams = f.seams;
        // A seam that goes in, with stitches beside it.
        let seam = |o: &mut Sewn, off: f32, along: f32| {
            o.high -= 0.0009 * bump(off, 0.0011) * seams;
            o.dark += 0.4 * bump(off, 0.0008) * seams;
            o.thread = o.thread.max(stitches(off.abs() - 0.0032, along, texel) * seams);
        };
        let y = h.at.y - self.edge;
        let far = Vec2::new(h.at.x, h.at.z).length();
        match s.part {
            Part::Crown(top) => {
                let flat = h.lies;
                if id == "base_cap" {
                    for a in [0.87f32, 2.0, PI, -2.0, -0.87] {
                        seam(&mut o, off(h.az, a) * far, h.flat.y);
                    }
                    if c.button {
                        for a in [0.36f32, 1.43, 2.57, -2.57, -1.43, -0.36] {
                            let d = Vec2::new(off(h.az, a) * far, h.flat.y - 0.105 * k).length();
                            // A hole with thread wound round it.
                            o.thread = o.thread.max(line(d - 0.0036, 0.0012, texel));
                            o.high += 0.0008 * bump(d - 0.0036, 0.0011);
                            o.dark = o.dark.max(0.85 * line(d, 0.0023, texel));
                        }
                    }
                    o.thread = o.thread.max(stitches(h.flat.y - 0.012, h.flat.x, texel) * seams);
                }
                if id == "base_bucket" {
                    for a in [PI * 0.5, -PI * 0.5] {
                        if !flat {
                            seam(&mut o, off(h.az, a) * far, h.flat.y);
                        }
                    }
                    let tall = s.at[(top - 3) * (s.cols + 1)].y - self.edge;
                    seam(&mut o, if flat { 0.02 } else { y - tall + 0.003 }, h.flat.x);
                    o.thread = o.thread.max(stitches(y - 0.004, h.flat.x, texel) * seams);
                    if c.button && !flat {
                        for a in [1.2f32, 1.94, -1.2, -1.94] {
                            let d = Vec2::new(off(h.az, a) * far, y - 0.03 * k).length();
                            o.metal = o.metal.max(line(d - 0.0036, 0.0014, texel));
                            o.high += 0.0006 * bump(d - 0.0036, 0.0012);
                            o.dark = o.dark.max(0.85 * line(d, 0.0023, texel));
                        }
                    }
                }
                if id == "base_beret" {
                    let binding = 0.013 * k;
                    if y < binding && far > 0.05 * k {
                        o.trim = line(y - binding * 0.5, binding * 0.5, texel);
                    }
                    o.high -= 0.0008 * bump(y - binding, 0.0011);
                    o.dark += 0.4 * bump(y - binding, 0.0009);
                }
                let ribbon = self.ribbon();
                if c.band && ribbon > 0.0 && !flat && y < ribbon {
                    o.trim = 1.0;
                    // Corded silk, or a plaited cord on a cowboy's.
                    if id == "base_cowboy" {
                        let w = (h.flat.x / 0.011 + (y / ribbon - 0.5) * 1.2).rem_euclid(1.0) - 0.5;
                        o.high += 0.0011 * (1.0 - (2.0 * w).powi(2)) * (1.0 - (2.0 * y / ribbon - 1.0).powi(4));
                        o.dark += 0.4 * smooth(0.36, 0.5, w.abs());
                    } else {
                        o.high += 0.00008 * (y / 0.0011 * TAU).sin();
                        // A flat bow at their left.
                        let x = off(h.az, PI * 0.5) * far;
                        if id == "base_fedora" {
                            let v = y / ribbon - 0.5;
                            let wing = 0.021 * k;
                            let in_it = line(x.abs() - wing * 0.5, wing * 0.5 - 0.0004, texel);
                            o.high += in_it * (0.0016 - 0.0009 * (v * 3.1).powi(2) * smooth(wing, 0.0, x.abs()));
                            o.dark += 0.35 * bump(x.abs() - wing, 0.0011) + 0.25 * bump(x.abs() - 0.0052, 0.0011);
                            o.high += 0.0013 * line(x, 0.0048, texel);
                        }
                    }
                    o.dark += 0.35 * smooth(0.0016, 0.0, ribbon - y);
                }
            }
            Part::Above | Part::Below => {
                // How far in from its edge.
                let rim = self.rim(s, h);
                if id == "base_cap" {
                    for n in 0..6 {
                        o.thread = o.thread.max(stitches(rim - 0.0045 - n as f32 * 0.0078, h.flat.x + n as f32 * 0.001, texel) * seams);
                        o.high -= 0.00035 * bump(rim - 0.0045 - n as f32 * 0.0078, 0.0011) * seams;
                    }
                } else if id == "base_bucket" {
                    for n in 0..9 {
                        let at = rim - 0.004 - n as f32 * 0.0072;
                        o.thread = o.thread.max(stitches(at, h.az * far + n as f32 * 0.0013, texel) * seams);
                        o.high -= 0.0003 * bump(at, 0.0011) * seams;
                    }
                } else {
                    // Bound at its edge, or stitched.
                    let wide = 0.0055;
                    if id == "base_top_hat" || id == "base_fedora" && c.band {
                        o.trim = line(rim, wide, texel);
                        o.high += 0.0005 * o.trim;
                        o.dark += 0.3 * bump(rim - wide, 0.0008);
                    } else {
                        o.thread = stitches(rim - 0.006, h.az * far, texel) * seams;
                    }
                }
            }
            _ => {}
        }
        o
    }

}

impl Hat {
    /// How far in from the brim's edge a place is.
    fn rim(&self, s: &Sheet, h: &Here) -> f32 {
        let (row, rows) = (s.cols + 1, s.rows());
        let c = if s.closed { (h.az / TAU + 0.5) * s.cols as f32 } else { (h.az / 1.12 * 0.5 + 0.5) * s.cols as f32 }.clamp(0.0, s.cols as f32 - 1e-3);
        let r = if s.part == Part::Above { 1 } else { rows - 1 };
        let e = s.at[r * row + c as usize].lerp(s.at[r * row + c as usize + 1], c.fract());
        if s.closed { return e.distance(h.at); }
        // Of a peak: from the nearest of its edge.
        (0..s.cols).map(|c| { let (a, b) = (s.at[r * row + c], s.at[r * row + c + 1]); let k = ((h.at - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0); a.lerp(b, k).distance(h.at) }).fold(f32::MAX, f32::min)
    }
}

/// One of a picture's dots: its colour, how rough and how much metal, how high, and how it slopes with its size.
type Dot = ([u8; 4], [u8; 2], f32, [f32; 4]);

/// A thing's picture, its relief and how rough it is.
pub(crate) fn pictures(it: &dyn Made, f: &Finish, color: Color, art: &[Drawn], painted: f32) -> [Texture; 3] {
    let n = it.wide();
    let vec = |c: Color| Vec3::from(c.0.map(|c| c as f32));
    let first = vec(color);
    let other = vec(fabric::second(f, color));
    let trim = f.trim.map(vec);
    let grey = first.dot(Vec3::new(0.3, 0.59, 0.11));
    let thread = if grey > 90.0 { first * 0.72 } else { first.lerp(Vec3::splat(215.0), 0.35) };
    let weave = fabric::Weave::of(f.material);
    let shows = weave.shows * (1.0 + 0.8 * f.texture) * (1.0 - 0.85 * painted);
    let deep = weave.deep * (1.0 + 1.3 * f.texture);
    let size = 2f32.powf(f.scale * 1.4) * 0.6;
    let ribs = f.material == Fabric::Knit;
    // A bobble is wool whatever the hat is of.
    let ribs_on = it.ribs() == 78.0;
    let spots: Vec<(Spot, &Drawn)> = art.iter().filter_map(|a| Some((it.spot(a.place)?, a))).collect();
    let bar = |x: f32, every: f32, half: f32, texel: f32| line(x - (x / every).round() * every, half, texel);
    let mut px = vec![0u8; n * n * 4];
    let mut touch = vec![0u8; n * n * 4];
    let mut high = vec![0.0f32; n * n];
    let mut slope = vec![[0.0f32; 4]; n * n];
    // A few texels past each part, so that nothing else shows at its edge.
    const OVER: f32 = 4.0;
    let paint = |x: usize, y: usize| -> Option<Dot> {
        let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        let (i, s) = it.sheets().iter().enumerate().find(|(_, s)| {
            let [l, t, w, h] = s.on.map(|v| v * n as f32);
            q.x > l - OVER && q.x < l + w + OVER && q.y > t - OVER && q.y < t + h + OVER
        })?;
        let u = (q.x / n as f32 - s.on[0]) / s.on[2];
        let mut h = s.here(if s.closed { u.rem_euclid(1.0) } else { u }, (q.y / n as f32 - s.on[1]) / s.on[3], n);
        if h.lies {
            h.flat = it.seen(h.at);
        }
        let texel = h.wide.max_element();
        let o = it.sewn(s, &h, f);
        let small = matches!(s.part, Part::Knob);
        let two = f.pattern == Pattern::TwoTone;
        let on = it.printed(s, &h);
        let base = match f.pattern {
            _ if small => first,
            Pattern::Solid => first,
            Pattern::TwoTone => if matches!(s.part, Part::Crown(_)) { first } else { other },
            Pattern::Stripes => first.lerp(other, bar(on.y, 0.05 * size, 0.0105 * size, texel)),
            Pattern::Pinstripes => first.lerp(other, bar(on.x, 0.028 * size, 0.0011 * size.max(0.7), texel) * 0.85),
            Pattern::Plaid => {
                let every = 0.11 * size;
                let band = |x: f32| bar(x, every, every * 0.2, texel);
                let line = |x: f32| bar(x + every / 2.0, every, every * 0.022, texel).max(bar(x, every, every * 0.016, texel));
                let c = first.lerp(other, (band(on.x) + band(on.y)) * 0.42);
                c.lerp(other.lerp(Vec3::splat(255.0), 0.25), (line(on.x) + line(on.y)) * 0.4)
            }
            Pattern::Camo => {
                let p = h.at * Vec3::new(1.0, 1.5, 1.0) / (0.085 * size);
                let bent = p + Vec3::new(noise(p * 1.7 + 3.0), noise(p * 1.7 + 31.0), 0.0) * 0.9;
                let patch = |by: f32, more: f32| ((cloudy(bent + by) - more) * 0.085 * size / texel * 0.6 + 0.5).clamp(0.0, 1.0);
                let c = first.lerp(first * 0.62, patch(0.0, 0.53)).lerp(other, patch(50.0, 0.57));
                c.lerp(first.min(other) * 0.34, patch(90.0, 0.63))
            }
        };
        // The trim is in its own colour, or the pattern's other, or a shade off the hat's.
        let edging = trim.unwrap_or(if two { other } else if grey > 60.0 { first * it.edging() } else { first.lerp(Vec3::splat(120.0), 0.22) });
        let whole = trim.is_some() && it.is_trim(s);
        let mut c = if whole { edging } else { base.lerp(edging, o.trim) };
        // A fine weave on cloth; ribbons have their own.
        let t = weave.at(h.flat, h.lies.then_some(h.az));
        let shown = shows * (1.0 - o.trim) * (1.0 - o.hard.min(1.0));
        let mut rough = weave.rough + t[3] * 0.3 - 0.4 * f.shine - 0.3 * o.trim;
        let mut up = o.high;
        let pom = small && ribs_on;
        if pom {
            let fluff = noise(h.at * 1500.0) * 0.6 + noise(h.at * 620.0) * 0.4;
            c *= 0.62 + 0.62 * fluff;
            up += fluff * 0.0022;
        } else if ribs && o.hard == 0.0 {
            // Knitted in ribs, fewer as it narrows, each of stitches one in the next.
            let round = it.ribs();
            let across = h.az / TAU * round;
            let r = (across.rem_euclid(1.0) - 0.5).abs() * 2.0;
            let left = 1.0 - smooth(0.6, 1.0, it.up(&h) * 1.13) * 0.6;
            let row = h.flat.y / 0.0034 + (across.rem_euclid(1.0) - 0.5).abs() * 1.4;
            let knot = (row.fract() - 0.5).abs() * 2.0;
            up += (1.0 - r * r) * 0.0019 * left - 0.0005 * smooth(0.55, 1.0, knot);
            c *= 1.0 - 0.42 * smooth(0.55, 1.0, r) * left - 0.12 * smooth(0.5, 1.0, knot) * (1.0 - 0.7 * painted);
        }
        if f.worn > 0.0 {
            let p = h.at;
            let (broad, fine) = (cloudy(p * 22.0), noise(p * 420.0));
            let edge = it.wears(s, &h);
            let fade = (f.worn * (0.2 + 0.9 * edge) * (0.35 + 1.1 * broad) * (0.8 + 0.4 * fine) * weave.fades).min(0.85);
            let g = Vec3::splat(c.dot(Vec3::new(0.3, 0.59, 0.11)));
            c = c.lerp(c.lerp(g, 0.3).lerp(Vec3::new(214.0, 212.0, 206.0), 0.6), fade);
            // Sweat and grime at the band.
            let grime = f.worn * it.grime(&h) * ((broad - 0.28) * 2.4).clamp(0.0, 1.0) * 0.8;
            c *= Vec3::ONE.lerp(Vec3::new(0.52, 0.43, 0.34), grime);
        }
        c *= 1.0 + (t[0] * shown).clamp(-0.8, 0.8);
        if f.texture > 0.0 && o.hard == 0.0 {
            c *= 1.0 + f.texture * (0.24 * (cloudy(h.at * 13.0) - 0.5) + 0.14 * (noise(h.at * 95.0) - 0.5));
        }
        c = (c * (1.0 - o.dark.min(0.9))).lerp(thread, o.thread * 0.85);
        if o.hard > 0.0 {
            rough = 0.32 - 0.28 * f.shine + 0.3 * f.worn * noise(h.at * 240.0);
        }
        if o.metal > 0.0 {
            c = c.lerp(Vec3::splat(150.0), o.metal);
            rough += (0.35 - rough) * o.metal;
        }
        for (spot, a) in spots.iter().filter(|x| x.0.on == i) {
            let from = if spot.above {
                // The top is what is over the band, and nothing of its sides.
                if matches!(s.part, Part::Crown(_)) && !h.lies && it.up(&h) < 0.385 {
                    continue;
                }
                it.seen(h.at) - spot.at
            } else {
                if h.lies {
                    continue;
                }
                // Its middle line, which behind is where the cloth's two ends meet.
                let (row, (j, v)) = (s.cols + 1, h.row);
                let col = if spot.col < s.cols { spot.col } else if h.az < 0.0 { 0 } else { s.cols };
                let middle = |j: usize| s.flat[j * row + col].x;
                Vec2::new(h.flat.x - (middle(j) + (middle(j + 1) - middle(j)) * v), h.flat.y) - spot.at
            };
            let from = from - a.to;
            if from.length() > a.reach {
                continue;
            }
            let k = (a.at)(from, texel);
            if k[3] <= 0.004 {
                continue;
            }
            let own = if a.plain && grey < 105.0 { Vec3::new(232.0, 228.0, 216.0) } else { Vec3::new(k[0], k[1], k[2]) * 255.0 };
            // Printed or sewn on: some of the weave still shows.
            c = c.lerp(own * (1.0 + t[0] * shown * 0.35), k[3]);
            up += 0.00055 * k[3];
            rough += (0.6 - rough) * k[3] * 0.5;
        }
        if f.stain > 0.0 {
            let p = h.at + Vec3::new(3.1, 5.3, 4.7) * f.scatter + 11.0;
            let size = 0.09 * 2f32.powf(f.stain_size * 1.6);
            let much = f.stain * fabric::there(f.stain_place, it.up(&h));
            let least = 0.8 - 0.62 * much;
            let soak = |by: f32| ((cloudy(p / size) + 0.05 * (noise(p * 160.0) - 0.5) - least + by) / 0.07).clamp(0.0, 1.0);
            let pool = soak(0.0);
            let drops = ((noise(p * 105.0) * 0.65 + noise(p * 47.0 + 5.0) * 0.35 - 0.7) / 0.04).clamp(0.0, 1.0) * soak(0.09);
            let on = if much > 0.0 { pool.max(drops) } else { 0.0 };
            let rim = pool * (1.0 - soak(-0.07)) * (1.0 - f.stain_wet);
            c = c.lerp(vec(f.stain_color.unwrap_or(fabric::STAIN)) * (1.0 - 0.22 * rim) * (1.0 - 0.2 * f.stain_wet), on * (0.93 - 0.2 * (1.0 - f.stain_wet) * noise(p * 31.0)));
            rough += (0.97 - 0.72 * f.stain_wet - rough) * on;
        }
        // Less light gets in under a brim's root and into the crown.
        if matches!(s.part, Part::Below) {
            c *= 0.8;
        }
        let dull = painted * 0.45;
        let rough = rough.max(if f.shine > 0.0 { 0.12 } else { 0.3 }) * (1.0 - dull) + 0.95 * dull;
        let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        let own = if pom || o.trim > 0.5 { 0.15 } else if ribs { 0.3 } else { 1.0 };
        Some(([byte(c.x), byte(c.y), byte(c.z), 255], [byte(rough * 255.0), if o.hard > 1.0 { 255 } else { 0 }], up, [t[1] * deep * own * (1.0 - o.hard.min(1.0)), t[2] * deep * own * (1.0 - o.hard.min(1.0)), h.wide.x, h.wide.y]))
    };
    let rows = n.div_ceil(16);
    std::thread::scope(|sc| {
        for (part, (((px, touch), high), slope)) in px.chunks_mut(rows * n * 4).zip(touch.chunks_mut(rows * n * 4)).zip(high.chunks_mut(rows * n)).zip(slope.chunks_mut(rows * n)).enumerate() {
            let paint = &paint;
            sc.spawn(move || {
                for i in 0..high.len() {
                    let (p, t) = (&mut px[i * 4..i * 4 + 4], &mut touch[i * 4..i * 4 + 4]);
                    match paint(i % n, part * rows + i / n) {
                        Some((c, r, h, s)) => {
                            p.copy_from_slice(&c);
                            t.copy_from_slice(&[255, r[0], r[1], 255]);
                            (high[i], slope[i]) = (h, s);
                        }
                        None => {
                            p.copy_from_slice(&[color.0[0], color.0[1], color.0[2], 255]);
                            t.copy_from_slice(&[255, 230, 0, 255]);
                        }
                    }
                }
            });
        }
    });
    let mut relief = vec![0u8; n * n * 4];
    std::thread::scope(|sc| {
        for (part, px) in relief.chunks_mut(rows * n * 4).enumerate() {
            let (high, slope) = (&high, &slope);
            sc.spawn(move || {
                for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let i = part * rows * n + i;
                    let s = slope[i];
                    let mut v = Vec3::new(s[0], s[1], 1.0);
                    if s[2] > 0.0 {
                        let of = |j: usize| if slope[j.min(n * n - 1)][2] > 0.0 { high[j.min(n * n - 1)] } else { high[i] };
                        v.x -= ((of(i + 1) - of(i.saturating_sub(1))) / (2.0 * s[2])).clamp(-1.4, 1.4);
                        v.y += ((of(i + n) - of(i.saturating_sub(n))) / (2.0 * s[3])).clamp(-1.4, 1.4);
                    }
                    let v = v.normalize();
                    let byte = |c: f32| ((c * 0.5 + 0.5) * 255.0).round() as u8;
                    *p = [byte(v.x), byte(v.y), byte(v.z), 255];
                }
            });
        }
    });
    [px, relief, touch].map(|p| Texture::new(image::RgbaImage::from_raw(n as u32, n as u32, p).expect("a whole picture")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterDoc, Human, people, wear};

    fn dressed(d: &CharacterDoc) -> Human {
        let mut h = Human::new(d.settings);
        h.dress(&d.wear);
        h
    }

    fn at(h: &Human, slot: &str) -> usize {
        1 + h.slots().position(|s| s == slot).expect("it is worn")
    }

    /// Whatever the cut and the hat, no hair is outside a hat above its edge.
    #[test]
    fn hair_stays_under_a_hat() {
        for (person, cut) in [("Nora", None), ("Amara", Some("Afro")), ("Daniel", Some("Undercut")), ("Mei", Some("Bob with a fringe"))] {
            let mut d = people::person(person).unwrap().instead_of(&CharacterDoc::default());
            if let Some(c) = cut {
                d = people::haircut(c).unwrap().on(&d);
            }
            // Soles lift all of it.
            d.wear.put("shoes", None);
            for (id, ..) in KINDS {
                d.wear.put(SLOT, Some(id));
                let h = dressed(&d);
                let hair = &h.model.meshes[0].prims[at(&h, "hair")];
                let hat = h.hat.as_ref().unwrap();
                for i in &hair.indices {
                    let (az, far, y) = hat.round(hair.positions[*i as usize]);
                    assert!(y <= hat.edge + 0.002 * hat.size && (y < hat.edge || far < hat.band(az)), "{person} {cut:?} {id}: {} up, {} out", y - hat.edge, far - hat.band(az));
                }
            }
        }
    }

    /// Without one, nothing is other than it was; and taken off again.
    #[test]
    fn a_hat_comes_off() {
        let mut d = people::person("Nora").unwrap().instead_of(&CharacterDoc::default());
        let bare = dressed(&d);
        let mut h = dressed(&d);
        d.wear.put(SLOT, Some("base_beanie"));
        h.dress(&d.wear);
        d.wear.put(SLOT, None);
        h.dress(&d.wear);
        let i = at(&bare, "hair");
        assert!(bare.model.meshes[0].prims[i].positions == h.model.meshes[0].prims[i].positions && bare.model.meshes[0].prims[i].indices == h.model.meshes[0].prims[i].indices);
        assert!(bare.model.meshes[0].prims[0].positions == h.model.meshes[0].prims[0].positions);
    }

    /// Every slider and switch of what is worn on the head does something, at both its ends, and nothing is
    /// torn or lost at any.
    #[test]
    fn every_control_changes_it() {
        let made = |slot: &str, id: &str, set: &dyn Fn(&mut Cut)| {
            let mut w = crate::Wear::default().with(slot, id);
            let mut c = w.get(slot).unwrap().cut.unwrap();
            set(&mut c);
            w.recut(slot, c);
            assert_eq!(w.get(slot).unwrap().cut, Some(c), "{id}");
            let mut h = Human::new(Default::default());
            h.dress(&w);
            let mut p = h.model.meshes[0].prims[at(&h, slot)].positions.clone();
            if slot == crate::gear::EYEWEAR && crate::gear::has_lenses(id) {
                p.extend(&h.model.meshes[0].prims[at(&h, crate::gear::LENSES)].positions);
            }
            assert!(p.iter().all(|p| p.is_finite() && p.x.abs() < 0.35 && p.y > 1.1 && p.y < 2.1 && p.z.abs() < 0.4), "{id}");
            p
        };
        for i in wear::items().iter().filter(|i| crate::doc::is_on_head(&i.slot)) {
            let usual = made(&i.slot, &i.id, &|_| {});
            for (name, _) in Cut::controls(&i.id) {
                let ends = [-1.0, 1.0].map(|v| made(&i.slot, &i.id, &|c| { c.set(name, v); }));
                // How dark glass is is its material's.
                assert!(*name == "tint" || ends[0] != ends[1] && (ends[0] != usual || ends[1] != usual), "{} {name}", i.id);
            }
            for (name, _) in Cut::switches(&i.id).iter().filter(|s| !matches!(s.0, "metal" | "valve" | "swap" | "button" | "band")) {
                assert!(made(&i.slot, &i.id, &|c| { let on = !c.has(name); c.switch(name, on); }) != usual, "{} {name}", i.id);
            }
        }
    }

    /// Its colour, its trim, its cloth and art on it are all in its picture, and a picture's own white with it.
    #[test]
    fn it_is_coloured_and_drawn_on() {
        let dir = std::env::temp_dir().join(format!("wundur-hat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbImage::from_fn(200, 200, |x, y| { let r = Vec2::new(x as f32 - 100.0, y as f32 - 100.0).length(); image::Rgb(if (60.0..90.0).contains(&r) { [200, 30, 30] } else { [255; 3] }) }).save(dir.join("badge.png")).unwrap();
        let mut d = CharacterDoc::default();
        d.wear.put(SLOT, Some("base_cap"));
        d.wear.paint(SLOT, Some(Color([20, 40, 160])));
        let mut h = dressed(&d);
        let mut look = |d: &CharacterDoc| {
            h.dress(&d.wear);
            assert!(h.tattoo(&d.tattoos, &dir).is_empty());
            h.paint();
            let i = at(&h, SLOT);
            h.model.images[crate::body::PICTURES + 3 * (i - 1)].as_ref().unwrap().levels[0].2.clone()
        };
        let plain = look(&d);
        let (mut trimmed, mut felt, mut badge) = (d.clone(), d.clone(), d.clone());
        let finish = d.wear.get(SLOT).unwrap().finish.unwrap();
        trimmed.wear.refinish(SLOT, Finish { trim: Some(Color([220, 30, 30])), ..finish });
        felt.wear.refinish(SLOT, Finish { material: Fabric::Felt, ..finish });
        badge.tattoos = vec![serde_json::from_str(r#"{"image":"badge.png","place":"hat front","size":0.06}"#).unwrap()];
        let count = |px: &[u8], of: fn(&[u8; 4]) -> bool| px.as_chunks::<4>().0.iter().filter(|p| of(p)).count();
        let red: fn(&[u8; 4]) -> bool = |p| p[0] > 120 && p[2] < 80;
        let white: fn(&[u8; 4]) -> bool = |p| p[0] > 215 && p[1] > 215 && p[2] > 215;
        assert!(count(&plain, red) == 0 && count(&look(&trimmed), red) > 100_000);
        assert!(look(&felt) != plain);
        let on = look(&badge);
        assert!(count(&on, red) > 2_000 && count(&on, white) > count(&plain, white) + 2_000, "{} {}", count(&on, red), count(&on, white));
        assert!(look(&d) == plain);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Inked, a hat has lines at its edges and none where its cloth's ends meet behind.
    #[test]
    fn a_hat_has_no_hem_where_it_closes() {
        for (slot, id) in [(SLOT, "base_beanie"), (SLOT, "base_cowboy"), (crate::gear::MASK, "base_bandana")] {
            let mut h = Human::new(Default::default());
            h.dress(&crate::Wear::default().with(slot, id));
            let p = &h.model.meshes[0].prims[at(&h, slot)];
            let mut first = std::collections::HashMap::new();
            let one: Vec<usize> = p.positions.iter().enumerate().map(|(i, p)| *first.entry((*p * 2e4).round().as_ivec3()).or_insert(i)).collect();
            let apart = crate::paint::hems(&(0..one.len()).collect::<Vec<_>>(), &p.indices).len();
            // Only edges that go round are left, none that goes up it.
            let hems = crate::paint::hems(&one, &p.indices);
            assert!(hems.len() < apart && hems.iter().all(|e| (p.positions[e[0] as usize].y - p.positions[e[1] as usize].y).abs() < 0.012), "{id}: {} of {apart}", hems.len());
        }
    }

    /// All that is set on one is in the file and comes back.
    #[test]
    fn a_file_keeps_it() {
        let text = r##"{"format":"wundur-character","version":1,"wear":{"hat":{"id":"base_cap","color":"#102030","trim":"#aa2020","turn":1.0,"button":false},"mask":{"id":"base_mask","hang":true,"swap":true,"rise":-0.5},"eyewear":{"id":"base_goggles","tint":0.5,"metal":false,"rise":1.0}}}"##;
        let d: CharacterDoc = serde_json::from_str(text).unwrap();
        let w = |s: &str| d.wear.get(s).unwrap();
        assert!(w("hat").cut.unwrap().turn == 1.0 && !w("hat").cut.unwrap().button && w("hat").finish.unwrap().trim == Some(Color([170, 32, 32])));
        assert!(w("mask").cut.unwrap().hang && w("mask").cut.unwrap().swap && !w("eyewear").cut.unwrap().metal);
        let back = serde_json::to_value(&d).unwrap();
        assert_eq!(back["wear"], serde_json::from_str::<serde_json::Value>(text).unwrap()["wear"]);
    }
}
