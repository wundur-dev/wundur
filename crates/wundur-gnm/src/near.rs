//! The person of GNM's nearest to a body of ours, in GNM's numbers. What of it is the same for
//! everybody is worked out once, so a body is found in some 20 ms, while a slider is dragged.

use std::sync::OnceLock;

use wundur_human::data::Body;
use wundur_render::glam::{Mat3, Vec3};

use crate::data::Gnm;

/// How much a place counts that is right on the skin, but beside where it should be.
const BESIDE: f32 = 0.5;
/// How much numbers further from the average cost: the body's, and the face's.
const STIFF: [f64; 2] = [0.001, 0.0005];

/// A place of our body's that is seen.
struct Place {
    at: usize,
    front: bool,
    /// Out of the skin there.
    out: Vec3,
    much: f32,
}

impl Place {
    /// What counts of a way it is off.
    fn counts(&self, d: Vec3) -> Vec3 {
        (d * BESIDE + self.out * (self.out.dot(d) * (1.0 - BESIDE))) * self.much
    }
}

/// Some of the numbers, and the places they are found by.
struct Group {
    numbers: Vec<usize>,
    on: Vec<usize>,
    /// What each number does there (x, y and z of each place after the other), and what of it counts.
    does: Vec<Vec<f32>>,
    counts: Vec<Vec<f32>>,
    /// The triangle that solves for them.
    low: Vec<f64>,
}

struct Fit {
    places: Vec<Place>,
    usual: Vec<Vec3>,
    body: Group,
    face: Group,
    /// What the body's numbers do to the head, whose places the face is found by.
    under: Vec<Vec<f32>>,
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (a, b) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let mut sum = [0.0f32; 8];
    for (x, y) in a.0.iter().zip(b.0) {
        (0..8).for_each(|i| sum[i] += x[i] * y[i]);
    }
    sum.iter().sum::<f32>() + a.1.iter().zip(b.1).map(|(x, y)| x * y).sum::<f32>()
}

/// Add so much of each of these.
fn add(to: &mut [f32], of: &[Vec<f32>], much: impl Iterator<Item = f32>) {
    of.iter().zip(much).filter(|x| x.1 != 0.0).for_each(|(d, k)| to.iter_mut().zip(d).for_each(|(t, d)| *t += d * k));
}

fn flat(v: impl Iterator<Item = Vec3>) -> Vec<f32> {
    v.flat_map(|p| p.to_array()).collect()
}

fn triangle(mut a: Vec<f64>, n: usize) -> Vec<f64> {
    for i in 0..n {
        for j in 0..=i {
            let s = a[i * n + j] - (0..j).map(|k| a[i * n + k] * a[j * n + k]).sum::<f64>();
            a[i * n + j] = if i == j { s.max(1e-12).sqrt() } else { s / a[j * n + j] };
        }
    }
    a
}

/// `b` for which that triangle of `a` (see [`triangle`]) gives it.
fn undone(low: &[f64], mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        b[i] = (b[i] - (0..i).map(|k| low[i * n + k] * b[k]).sum::<f64>()) / low[i * n + i];
    }
    for i in (0..n).rev() {
        b[i] = (b[i] - (i + 1..n).map(|k| low[k * n + i] * b[k]).sum::<f64>()) / low[i * n + i];
    }
    b
}

/// What `a` (the same across its diagonal, row after row) makes `b` of.
pub(crate) fn solved(a: Vec<f64>, b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    undone(&triangle(a, n), b)
}

impl Group {
    fn new(gnm: &Gnm, places: &[Place], all: &[Vec<Vec3>], face: bool) -> Group {
        let numbers: Vec<usize> = (0..gnm.numbers()).filter(|i| gnm.is_face(*i) == face).collect();
        let body = Body::get();
        let bone = body.joint("mixamorig:Head").expect("a head");
        let on: Vec<usize> = (0..places.len()).filter(|v| !face || body.bones[places[*v].at].iter().zip(body.weights[places[*v].at].to_array()).any(|(b, w)| *b as usize == bone && w > 0.9)).collect();
        // Where all of it stands is free.
        let ways: Vec<Vec<f32>> = numbers.iter().map(|i| flat(on.iter().map(|v| all[*i][*v]))).chain(Vec3::AXES.map(|a| flat(on.iter().map(|_| a)))).collect();
        let counts: Vec<Vec<f32>> = ways.iter().map(|d| flat(on.iter().zip(d.as_chunks::<3>().0).map(|(v, d)| places[*v].counts(places[*v].counts(Vec3::from_array(*d)))))).collect();
        let n = ways.len();
        let mut a = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..=i {
                a[i * n + j] = dot(&counts[i], &ways[j]) as f64;
            }
            if i < numbers.len() {
                a[i * n + i] += STIFF[usize::from(face)].powi(2) * on.len() as f64;
            }
        }
        Group { numbers, on, does: ways, counts, low: triangle(a, n) }
    }

    /// These numbers, so that the places go most nearly so far.
    fn solve(&self, far: &[f32]) -> Vec<f32> {
        let b = undone(&self.low, self.counts.iter().map(|c| dot(c, far) as f64).collect());
        b[..self.numbers.len()].iter().map(|x| *x as f32).collect()
    }
}

impl Fit {
    fn get() -> &'static Fit {
        static FIT: OnceLock<Fit> = OnceLock::new();
        FIT.get_or_init(Fit::new)
    }

    fn new() -> Fit {
        let (gnm, body) = (Gnm::get(), Body::get());
        let n = gnm.numbers();
        let base = gnm.ours(&gnm.points);
        let bone = body.joint("mixamorig:Head").expect("a head");
        let joint = body.joints[bone].head.iter().map(|v| base[*v]).sum::<Vec3>() / body.joints[bone].head.len() as f32;
        let part = &body.parts[0];
        let mut out = vec![Vec3::ZERO; base.len()];
        for t in body.indices[part.start..part.start + part.len].as_chunks::<3>().0 {
            let t = t.map(|i| body.verts[i as usize] as usize);
            let n = (base[t[1]] - base[t[0]]).cross(base[t[2]] - base[t[0]]);
            t.iter().for_each(|v| out[*v] += n);
        }
        let on_head = |v: usize| body.bones[v].iter().zip(body.weights[v].to_array()).any(|(b, w)| *b as usize == bone && w > 0.9);
        // Inside the mouth and behind the eyes, nothing of ours is on its skin.
        let seen: Vec<usize> = (0..base.len()).filter(|v| out[*v] != Vec3::ZERO && gnm.lies_on_it(*v)).collect();
        let front = seen.iter().filter(|v| on_head(**v)).map(|v| base[*v].z).fold(f32::MIN, f32::max);
        let places: Vec<Place> = seen.iter().map(|&at| {
            let front = on_head(at) && base[at].z > (front + joint.z) * 0.5;
            Place { at, front, out: out[at].normalize_or_zero(), much: if on_head(at) && !front { 0.3 } else { 1.0 } }
        }).collect();
        let shape = |who: &[f32]| -> Vec<Vec3> {
            let there = gnm.ours(&gnm.person(who));
            places.iter().map(|p| there[p.at]).collect()
        };
        let usual = shape(&vec![0.0; n]);
        let does: Vec<Vec<Vec3>> = (0..n).map(|i| {
            let mut one = vec![0.0; n];
            one[i] = 1.0;
            shape(&one).iter().zip(&usual).map(|(a, b)| *a - *b).collect()
        }).collect();
        let (body, face) = (Group::new(gnm, &places, &does, false), Group::new(gnm, &places, &does, true));
        let under = body.numbers.iter().map(|i| flat(face.on.iter().map(|v| does[*i][*v]))).collect();
        Fit { places, usual, body, face, under }
    }
}

/// How `from` is turned and moved to lie on `to` as well as it can: Horn's way, by turning a little
/// at a time.
fn laid(from: &[Vec3], to: &[Vec3]) -> (Mat3, Vec3) {
    let middle = |v: &[Vec3]| v.iter().sum::<Vec3>() / v.len() as f32;
    let (a, b) = (middle(from), middle(to));
    let mut turn = Mat3::IDENTITY;
    for _ in 0..30 {
        // The small turn that takes away most of what is left.
        let (mut m, mut t) = (Mat3::ZERO, Vec3::ZERO);
        for (f, g) in from.iter().zip(to) {
            let (p, q) = (turn * (*f - a), *g - b);
            t += p.cross(q);
            m += Mat3::from_diagonal(Vec3::splat(p.dot(q))) - Mat3::from_cols(q * p.x, q * p.y, q * p.z);
        }
        let w = m.inverse() * t;
        if !w.is_finite() || w.length() < 1e-7 {
            break;
        }
        turn = Mat3::from_axis_angle(w.normalize(), w.length()) * turn;
    }
    (turn, b - turn * a)
}

/// GNM's numbers of the person nearest to a body of ours, given where its positions are.
pub fn nearest(target: &[Vec3]) -> Vec<f32> {
    let fit = Fit::get();
    let want: Vec<Vec3> = fit.places.iter().map(|p| target[p.at]).collect();
    let usual = flat(fit.usual.iter().copied());
    let head: Vec<Vec3> = fit.face.on.iter().map(|v| fit.usual[*v]).collect();
    let front: Vec<usize> = (0..head.len()).filter(|i| fit.places[fit.face.on[*i]].front).collect();
    let theirs: Vec<Vec3> = front.iter().map(|i| want[fit.face.on[*i]]).collect();
    let (mut body, mut face) = (vec![0.0; fit.body.numbers.len()], vec![0.0; fit.face.numbers.len()]);
    // The body, then the face as it is held there, and again with the other known.
    for _ in 0..2 {
        let mut so = usual.clone();
        // (The face's numbers do nothing below it, and little to the rest of the head.)
        if face.iter().any(|x| *x != 0.0) {
            let mut on = vec![0.0; fit.face.on.len() * 3];
            add(&mut on, &fit.face.does, face.iter().copied());
            fit.face.on.iter().zip(on.as_chunks::<3>().0).for_each(|(v, d)| (0..3).for_each(|c| so[v * 3 + c] += d[c]));
        }
        let far: Vec<f32> = flat(want.iter().copied()).iter().zip(&so).map(|(w, s)| w - s).collect();
        body = fit.body.solve(&far);
        let mut bare = flat(head.iter().copied());
        add(&mut bare, &fit.under, body.iter().copied());
        for _ in 0..4 {
            let mut now = bare.clone();
            add(&mut now, &fit.face.does, face.iter().copied());
            let its: Vec<Vec3> = front.iter().map(|i| Vec3::from_slice(&now[i * 3..i * 3 + 3])).collect();
            // Theirs as it lies on somebody of GNM's.
            let (turn, by) = laid(&theirs, &its);
            let far: Vec<f32> = flat(fit.face.on.iter().map(|v| turn * want[*v] + by)).iter().zip(&bare).map(|(w, b)| w - b).collect();
            face = fit.face.solve(&far);
        }
    }
    let mut who = vec![0.0; Gnm::get().numbers()];
    fit.body.numbers.iter().zip(body).chain(fit.face.numbers.iter().zip(face)).for_each(|(i, x)| who[*i] = x);
    who
}
