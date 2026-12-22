//! Hair that is grown: lines from places on the scalp, combed and hanging, and a lock along
//! each. A trial: how it is comes from the file named by `GROWN`.

use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::data::Body;
use crate::hairdo::{MIDDLE, Made, Skull, hash, round, smooth};
use crate::wear::Under;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Style {
    /// How many locks, how many steps along each and how many over it.
    pub locks: usize,
    pub along: usize,
    pub over: usize,
    /// Where it is parted (tenths of a metre to their left), and whether it is.
    pub part: f32,
    pub parted: bool,
    /// The way it is combed on top: to the side it falls to, and forward; and the sides, back.
    pub across: f32,
    pub forward: f32,
    pub back: f32,
    /// How long it is on top, in front, at the sides and behind, in tenths of a metre.
    pub top: f32,
    pub fringe: f32,
    pub sides: f32,
    pub behind: f32,
    /// How far it stands off the head on top and at the sides, and how stiff it is.
    pub volume: f32,
    pub full: f32,
    pub lift: f32,
    pub stiff: f32,
    /// How wide and thick a lock is, to what covers the head, and how much of it is its point.
    pub wide: f32,
    pub thick: f32,
    pub point: f32,
    /// Waves: how deep and how long.
    pub wave: f32,
    pub length: f32,
    pub flick: f32,
    pub mess: f32,
    /// Cut to one height, so far below the middle of the skull (0: each as long as it says).
    pub level: f32,
    /// How far off the shoulders it lies, in metres.
    pub clear: f32,
    /// How much shorter it is towards the neck and over the ears.
    pub fade: f32,
    /// How dark a lock is at its edges, for each to show.
    pub shade: f32,
    /// How uneven the ends are.
    pub layers: f32,
}

impl Default for Style {
    fn default() -> Style {
        Style { locks: 90, along: 14, over: 4, part: 0.0, parted: true, across: 1.0, forward: 0.0, back: 0.2, top: 2.0, fringe: 2.0, sides: 2.0, behind: 2.0, volume: 0.12, full: 0.1, lift: 0.5, stiff: 0.5, wide: 1.0, thick: 0.4, point: 0.4, wave: 0.0, length: 1.2, flick: 0.0, mess: 0.15, level: 0.0, fade: 0.0, clear: 0.022, shade: 0.4, layers: 0.1 }
    }
}

pub(crate) fn style() -> Option<&'static Style> {
    static STYLE: OnceLock<Option<Style>> = OnceLock::new();
    STYLE.get_or_init(|| std::env::var("GROWN").ok().map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())).as_ref()
}

/// How low hair grows, each way round the head, in degrees up from the skull's middle.
const LINE: [(f32, f32); 11] = [(0.0, 37.0), (22.0, 38.0), (40.0, 35.0), (54.0, 22.0), (66.0, 12.0), (78.0, -6.0), (88.0, 2.0), (102.0, 6.0), (118.0, -12.0), (140.0, -36.0), (181.0, -40.0)];

fn grows(az: f32) -> f32 {
    let a = az.abs();
    let i = LINE.iter().position(|l| l.0 > a).unwrap_or(LINE.len() - 1).max(1);
    let (p, q) = (LINE[i - 1], LINE[i]);
    p.1 + (q.1 - p.1) * smooth(p.0, q.0, a)
}

/// How dark the scalp is there.
pub(crate) fn covered(p: Vec3) -> f32 {
    let (az, el) = round(p);
    smooth(-5.0, 2.0, el - grows(az))
}

fn on_skull(az: f32, el: f32) -> Vec3 {
    let (a, e) = (az.to_radians(), el.to_radians());
    let way = Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos());
    let mut p = MIDDLE + way;
    for _ in 0..6 {
        p -= way * Skull::get().off(p);
    }
    p
}

fn body() -> &'static Under {
    static BODY: OnceLock<Under> = OnceLock::new();
    BODY.get_or_init(|| {
        let b = Body::get();
        let skin = &b.parts[0];
        let mut n = vec![Vec3::ZERO; b.base.len()];
        let tris: Vec<[usize; 3]> = b.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| b.verts[i as usize] as usize)).collect();
        for t in &tris {
            let x = (b.base[t[1]] - b.base[t[0]]).cross(b.base[t[2]] - b.base[t[0]]);
            t.iter().for_each(|v| n[*v] += x);
        }
        let mut u = Under::default();
        u.add(tris.iter().filter(|t| t.iter().all(|v| b.base[*v].y > 1.5 && b.base[*v].x.abs() < 2.2)).map(|t| (t.map(|v| b.base[v] * 0.1), t.map(|v| n[v].normalize_or_zero()))));
        u
    })
}

fn out(p: Vec3) -> Vec3 {
    (p - Skull::from(p)).normalize_or(Vec3::Y)
}

/// Where a lock grows, and which side of the parting.
struct Root {
    at: Vec3,
    side: f32,
}

fn roots(s: &Style) -> Vec<Root> {
    // Even all over a ball; as many of those as leaves the number asked for where hair grows.
    let ball = |n: usize| {
        (0..n).filter_map(move |i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let az = (i as f32 * 137.507_77).rem_euclid(360.0) - 180.0;
            let el = y.asin().to_degrees();
            (el > grows(az) + 5.0).then_some((az, el))
        })
    };
    // One row along the hairline, for an even edge.
    let edge = (s.locks as f32 * 0.24) as usize;
    let mut n = s.locks;
    while ball(n).count() < s.locks - edge {
        n += 1;
    }
    let line = (0..edge).map(|i| { let az = (i as f32 + 0.5) / edge as f32 * 360.0 - 180.0; (az, grows(az) + 1.5) });
    ball(n).chain(line).map(|(az, el)| {
        let mut at = on_skull(az, el);
        let d = at - MIDDLE;
        let part = if s.parted { s.part * smooth(-0.5, 0.1, d.z) } else { 0.0 };
        let side = if d.x >= part { 1.0 } else { -1.0 };
        if s.parted && (d.x - part).abs() < 0.035 && d.z > -0.3 {
            let (a, e) = round(at + Vec3::X * (part + side * 0.035 - d.x));
            at = on_skull(a, e);
        }
        Root { at, side }
    }).collect()
}

fn combed(s: &Style, p: Vec3, side: f32) -> Vec3 {
    let d = p - MIDDLE;
    let el = round(p).1;
    let front = smooth(-0.5, 0.0, d.z);
    let top = Vec3::new(side * s.across, 0.0, s.forward);
    // Behind the crown it goes out from it.
    let from = Vec3::new(d.x, 0.0, d.z + 0.45);
    let behind = from.normalize_or(Vec3::NEG_Z) + Vec3::NEG_Y * 0.4;
    let on_top = behind.lerp(top, front);
    let down = Vec3::new(0.0, -1.0, -s.back * smooth(150.0, 80.0, round(p).0.abs()));
    let way = on_top.lerp(down, smooth(48.0, 18.0, el));
    let o = out(p);
    (way - o * way.dot(o)).normalize_or(Vec3::NEG_Y)
}

const FINE: usize = 60;

fn line(s: &Style, r: &Root, k: usize) -> Vec<Vec3> {
    let rand = |n: u32| hash(k as u32 * 17 + n, 991);
    let (az, el) = round(r.at);
    let up = smooth(28.0, 52.0, el);
    let rear = smooth(95.0, 135.0, az.abs());
    let front = smooth(48.0, 24.0, az.abs()) * smooth(64.0, 46.0, el);
    let mut long = s.sides + (s.behind - s.sides) * rear;
    long += (s.top - long) * up * (1.0 - rear * 0.6);
    long *= 1.0 - s.fade * smooth(38.0, 0.0, el - grows(az)) * (1.0 - front);
    long += (s.fringe - long) * front;
    long *= 1.0 + (rand(1) - 0.6) * 2.0 * s.layers;
    let level = MIDDLE.y - s.level * (1.0 + (rand(1) - 0.5) * s.layers);
    if s.level > 0.0 {
        long = 3.0 + s.level;
    }
    let skull = Skull::get();
    let step = long / FINE as f32;
    let mut p = r.at;
    let o = out(p);
    let jitter = Vec3::new(rand(2) - 0.5, rand(3) - 0.5, rand(4) - 0.5) * s.mess * 2.0;
    let mut dir = (combed(s, p, r.side) + o * s.lift * smooth(0.0, 0.5, (r.at.x - MIDDLE.x - s.part).abs() + if s.parted { 0.0 } else { 1.0 }) + jitter).normalize();
    let mut at = vec![p];
    for i in 1..=FINE {
        let gone = i as f32 * step;
        // Held by the comb near where it grows, then by its weight.
        let hangs = smooth(MIDDLE.y + 0.1, MIDDLE.y - 0.5, p.y);
        let comb = combed(s, p, r.side) + jitter * 0.6;
        let to = comb * (1.0 - hangs) + Vec3::NEG_Y * (hangs + smooth(0.3, 1.6, gone) * 0.35 * (1.0 - s.stiff));
        dir = dir.lerp(to.normalize_or(dir), (step * (5.0 - 3.6 * s.stiff)).min(0.6)).normalize();
        p += dir * step;
        // Those that grow higher lie over those that grow lower.
        let below = (el - round(p).1).max(0.0);
        let vol = s.full + (s.volume - s.full) * smooth(30.0, 60.0, round(p).1);
        let want = 0.03 + (vol + 0.13 * smooth(0.0, 70.0, below)) * smooth(0.0, 0.6, gone) + 0.03 * rand(5);
        let off = skull.off(p);
        if p.y > MIDDLE.y - 1.55 && off < want {
            p += out(p) * (want - off);
        } else if off > want && hangs < 1.0 {
            p -= out(p) * (off - want) * 0.25 * (1.0 - hangs) * (1.0 - 0.6 * s.stiff);
        }
        if p.y < MIDDLE.y - 0.7 && let Some(d) = body().push_close(p * 0.1, s.clear + 0.008 * rand(6), 0.07) {
            p += d * 10.0;
        }
        at.push(p);
        if s.level > 0.0 && p.y < level {
            break;
        }
    }
    if at.len() <= FINE {
        // Cut: the same number of steps again, over what is left.
        let was = at.clone();
        let last = was.len() - 1;
        at = (0..=FINE).map(|i| { let x = i as f32 / FINE as f32 * last as f32; let k = (x as usize).min(last - 1); was[k].lerp(was[k + 1], x - k as f32) }).collect();
        long = last as f32 * step;
    }
    // Pushed out and pulled in, it is smooth.
    for _ in 0..6 {
        let was = at.clone();
        (2..FINE).for_each(|i| at[i] = was[i] * 0.5 + (was[i - 1] + was[i + 1]) * 0.25);
    }
    let was = at.clone();
    for i in 1..=FINE {
        let t = i as f32 / FINE as f32;
        let along = (was[(i + 1).min(FINE)] - was[i - 1]).normalize_or(Vec3::NEG_Y);
        let o = out(was[i]);
        let side = along.cross(o).normalize_or_zero();
        let gone = t * long;
        // Those side by side wave together.
        let turn = ((MIDDLE.y - was[i].y) / s.length + 0.16 * (round(was[i]).0.to_radians() * 2.0).sin() + (rand(7) - 0.5) * s.mess) * std::f32::consts::TAU;
        let much = s.wave * smooth(0.3, 1.4, gone);
        at[i] += side * turn.sin() * much + o * ((turn + 1.3).sin() * 0.45 + 0.45) * much;
        let end = smooth(0.62, 1.0, t).powf(1.5);
        at[i] += (o.with_y(0.0) * 0.4 * s.flick + Vec3::Y * 0.12 * s.flick.abs()) * end * (0.7 + 0.6 * rand(8));
    }
    // Evenly along it.
    let mut far = vec![0.0];
    at.windows(2).for_each(|w| far.push(far.last().unwrap() + w[0].distance(w[1])));
    let all = far[FINE];
    (0..s.along).map(|i| {
        let x = all * i as f32 / (s.along - 1) as f32;
        let k = far.partition_point(|f| *f < x).clamp(1, FINE);
        at[k - 1].lerp(at[k], (x - far[k - 1]) / (far[k] - far[k - 1]).max(1e-6))
    }).collect()
}

pub(crate) fn made(s: &Style) -> Made {
    let mut m = Made { at: vec![], verts: vec![], uv: vec![], indices: vec![] };
    let roots = roots(s);
    // As wide as covers the head: about 5 square decimetres of it.
    let w0 = (5.0 / s.locks as f32).sqrt() * 0.72 * s.wide;
    let (n, a) = (s.along, s.over + 1);
    let mut first_vert = 0u32;
    for (k, r) in roots.iter().enumerate() {
        let p = line(s, r, k);
        let own = 0.8 + 0.4 * hash(k as u32, 55);
        let first = m.at.len();
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32;
            let along = (p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
            let o = out(p[i]);
            let side = along.cross(o).normalize_or(Vec3::X);
            let up = side.cross(along);
            let full = (0.6 + 0.4 * smooth(0.0, 0.2, t)) * (1.0 - smooth(1.0 - s.point, 1.0, t).powf(1.4) * 0.97);
            let w = w0 * own * full;
            let h = w0 * own * s.thick * full.powf(0.7);
            for j in 0..a {
                let x = j as f32 / (a - 1) as f32 * 2.0 - 1.0;
                m.at.push(p[i] + side * x * w + up * h * (1.0 - x * x));
            }
            for j in 0..a {
                m.verts.push(first + i * a + j);
                m.uv.push(on_picture(s.locks, k, t, j as f32 / s.over as f32));
            }
        }
        for i in 0..n as u32 - 1 {
            for j in 0..s.over as u32 {
                let at = |i: u32, j: u32| first_vert + i * a as u32 + j;
                let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                m.indices.extend([a, d, b, b, d, c]);
            }
        }
        first_vert += (n * a) as u32;
    }
    if std::env::var("GROWN_SAY").is_ok() {
        eprintln!("{} locks, {} triangles", roots.len(), m.indices.len() / 3);
    }
    m
}

const N: usize = 1024;
const ACROSS: usize = 4;

fn part(locks: usize) -> Vec2 {
    Vec2::new((N / ACROSS) as f32, N as f32 / locks.div_ceil(ACROSS) as f32)
}

fn on_picture(locks: usize, k: usize, t: f32, over: f32) -> Vec2 {
    let size = part(locks);
    (Vec2::new((k % ACROSS) as f32, (k / ACROSS) as f32) * size + 1.5 + Vec2::new(t, over) * (size - 3.0)) / N as f32
}

fn lock_at(i: usize, locks: usize) -> (usize, f32, f32) {
    let size = part(locks);
    let q = Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5) / size;
    let f = ((q.fract() * size - 1.5) / (size - 3.0)).clamp(Vec2::ZERO, Vec2::ONE);
    ((q.y as usize * ACROSS + q.x as usize).min(locks - 1), f.x, f.y)
}

/// How open to the light each place is.
fn open(m: &Made, s: &Style) -> Vec<f32> {
    let each = (s.along) * (s.over + 1);
    let mut n = vec![Vec3::ZERO; m.at.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let t = t.map(|i| m.verts[i as usize]);
        let x = (m.at[t[1]] - m.at[t[0]]).cross(m.at[t[2]] - m.at[t[0]]);
        t.iter().for_each(|v| n[*v] += x);
    }
    let all: Vec<usize> = (0..m.at.len()).collect();
    // As much hair as a lock usually has, however finely it is made.
    let share = 60.0 * 90.0 / m.at.len() as f32;
    let of = |i: usize| {
        let (p, n) = (m.at[i], n[i].normalize_or_zero());
        let over: f32 = m.at.iter().enumerate().filter(|q| q.0 / each != i / each).map(|(_, q)| {
            let d = *q - p;
            let far = d.length();
            if far >= 0.3 || far < 1e-4 { 0.0 } else { (d.dot(n) / far + 0.1).max(0.0) * (1.0 - far / 0.3) }
        }).sum();
        1.0 / (1.0 + over * share * 0.14)
    };
    let open: Vec<f32> = std::thread::scope(|t| {
        let parts: Vec<_> = all.chunks(all.len().div_ceil(8)).map(|c| t.spawn(|| c.iter().map(|i| of(*i)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    crate::paint::spread(&m.uv, &m.indices, &m.verts.iter().map(|v| open[*v]).collect::<Vec<_>>(), N)
}

pub(crate) fn picture(s: &Style) -> image::RgbaImage {
    let open = open(&made(s), s);
    let lightest = 255.0 / crate::wear::LIGHTEST;
    image::RgbaImage::from_fn(N as u32, N as u32, |x, y| {
        let i = y as usize * N + x as usize;
        let (k, t, over) = lock_at(i, s.locks);
        let x = over * 2.0 - 1.0;
        let mut l = 1.04 - s.shade * x * x;
        l *= 0.55 + 0.45 * smooth(0.0, 0.22, t);
        l *= 0.93 + 0.14 * hash(k as u32, 7);
        l *= 0.25 + 0.85 * open[i].clamp(0.0, 1.0);
        let l = (l * lightest).min(255.0) as u8;
        image::Rgba([l, l, l, 255])
    })
}

pub(crate) fn strands(s: &Style) -> Vec<(f32, f32)> {
    (0..N * N).map(|i| {
        let (k, t, over) = lock_at(i, s.locks);
        (over * 11.0 + k as f32 * 37.3, t * 3.0 + k as f32 * 1.7)
    }).collect()
}
