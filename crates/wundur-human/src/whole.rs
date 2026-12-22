//! How far the face's sliders can go: until the face breaks, and no less. A face made to look
//! like one person has many of them far out at once, so they aren't eased off together; only
//! those that push the skin through itself (a patch turned inside out, a lid past the other, a
//! lip through the other) are held, where they do, and no more than it takes.

use std::sync::{Mutex, OnceLock};

use wundur_render::glam::Vec3;

use crate::body::{blend, sides};
use crate::data::{Body, TARGET_UNIT};
use crate::doc::SLIDERS;
use crate::{HANDLES, Settings, Slider};

/// The groups of sliders held only by this.
pub(crate) fn of_face(s: &Slider) -> bool {
    matches!(s.group, "Head and face" | "Face proportions") && !s.pos.is_empty()
}

/// Where these targets together move which places.
fn all_of(names: &[&str]) -> Vec<(usize, Vec3)> {
    let mut sum = std::collections::BTreeMap::<usize, Vec3>::new();
    for name in names.iter().flat_map(|n| sides(n)) {
        for (i, d) in &Body::get().targets[name.rsplit('/').next().unwrap()] {
            *sum.entry(*i as usize).or_default() += Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32) * TARGET_UNIT;
        }
    }
    sum.into_iter().collect()
}

/// What a face slider moves, all the way up, or down for a `v` below zero.
pub(crate) fn of_slider(id: &str, v: f32) -> Vec<(usize, Vec3)> {
    let s = crate::doc::slider(id).unwrap();
    all_of(if v < 0.0 { s.neg } else { s.pos })
}

/// A slider, and what it moves above and below zero.
type Moves = (&'static str, [Vec<(usize, Vec3)>; 2]);

/// What of the head is looked at, worked out once.
struct Face {
    /// The skin that is seen: not in the mouth, behind the lids or up the nose.
    tris: Vec<[usize; 3]>,
    /// An upper lid's or lip's edge, what is under it on the lower one's, and how far past it
    /// one slider alone takes it.
    pairs: Vec<([usize; 2], f32)>,
    /// What each face slider moves, above and below zero: only places of those.
    moves: Vec<Moves>,
}

impl Face {
    fn get() -> &'static Face {
        static FACE: OnceLock<Face> = OnceLock::new();
        FACE.get_or_init(|| {
            let body = Body::get();
            let base = &body.base;
            let skin = &body.parts[0];
            let all: Vec<[usize; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().all(|v| base[*v].y > 5.9 && base[*v].z > 0.2)).collect();
            let normal = |t: &[usize; 3]| (base[t[1]] - base[t[0]]).cross(base[t[2]] - base[t[0]]);
            // Seen from the front, or from a side.
            let ways = [Vec3::Z, Vec3::new(0.7, 0.0, 0.7), Vec3::new(-0.7, 0.0, 0.7)].map(|d| d.normalize());
            let seen = |t: &[usize; 3]| {
                let (n, c) = (normal(t).normalize_or_zero(), t.iter().map(|v| base[*v]).sum::<Vec3>() / 3.0);
                ways.iter().filter(|d| n.dot(**d) > 0.15).any(|d| {
                    !all.iter().any(|o| {
                        let [a, b, e] = o.map(|v| base[v]);
                        let (e1, e2, s) = (b - a, e - a, c + *d * 0.004 - a);
                        let p = d.cross(e2);
                        let det = e1.dot(p);
                        let q = s.cross(e1);
                        let (u, v) = (s.dot(p) / det, d.dot(q) / det);
                        o != t && det.abs() > 1e-9 && u > 0.0 && v > 0.0 && u + v < 1.0 && e2.dot(q) / det > 0.0
                    })
                })
            };
            let tris: Vec<[usize; 3]> = std::thread::scope(|s| {
                let seen = &seen;
                let parts: Vec<_> = all.chunks(all.len().div_ceil(16).max(1)).map(|part| s.spawn(move || part.iter().filter(|t| seen(t)).copied().collect::<Vec<_>>())).collect();
                parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
            });
            // The seen skin's own edge, round each eye and along the mouth.
            let mut edges = std::collections::HashMap::<[usize; 2], u32>::new();
            for t in &tris {
                (0..3).for_each(|i| { let (a, b) = (t[i], t[(i + 1) % 3]); *edges.entry([a.min(b), a.max(b)]).or_default() += 1; });
            }
            let rim: std::collections::BTreeSet<usize> = edges.iter().filter(|e| *e.1 == 1).flat_map(|e| *e.0).collect();
            let shown: std::collections::BTreeSet<usize> = tris.iter().flatten().copied().collect();
            let mut pairs = vec![];
            // The middles of the openings, how wide and how high round them to look.
            for (mid, wide, high, of) in [(Vec3::new(0.31, 7.285, 1.38), 0.10, 0.12, &rim), (Vec3::new(-0.31, 7.285, 1.38), 0.10, 0.12, &rim), (Vec3::new(0.0, 6.6, 1.53), 0.16, 0.03, &shown)] {
                let near: Vec<usize> = of.iter().copied().filter(|v| { let d = base[*v] - mid; d.x.abs() < wide && d.y.abs() < high && d.z.abs() < 0.12 }).collect();
                for v in near.iter().filter(|v| base[**v].y > mid.y) {
                    let under = near.iter().filter(|u| base[**u].y < mid.y).min_by(|a, b| (base[**a].x - base[*v].x).abs().total_cmp(&(base[**b].x - base[*v].x).abs()));
                    if let Some(u) = under.filter(|u| (base[**u].x - base[*v].x).abs() < 0.03) {
                        pairs.push(([*v, *u], 0.0));
                    }
                }
            }
            let used: std::collections::HashSet<usize> = tris.iter().flatten().chain(pairs.iter().flat_map(|p| &p.0)).copied().collect();
            let moves: Vec<Moves> = SLIDERS.iter().filter(|s| of_face(s)).map(|s| {
                (s.id, [s.pos, s.neg].map(|names| {
                    all_of(names).into_iter().filter(|m| used.contains(&m.0)).collect()
                }))
            }).collect();
            // Alone, each has its whole range: a fold that turns over then may.
            let mut face = Face { tris, pairs, moves };
            let mut may = std::collections::HashSet::new();
            for from in [base.clone(), blend(body, &crate::body::asked(&Settings::default()))] {
                for d in face.moves.iter().flat_map(|m| &m.1) {
                    let mut to = from.clone();
                    d.iter().for_each(|(i, d)| to[*i] += *d);
                    may.extend((0..face.tris.len()).filter(|i| turned(&from, &to, &face.tris[*i])));
                    let past: Vec<f32> = face.pairs.iter().map(|p| past(&from, &to, &p.0)).collect();
                    face.pairs.iter_mut().zip(past).for_each(|(p, d)| p.1 = p.1.max(d));
                }
            }
            let mut i = 0;
            face.tris.retain(|_| { i += 1; !may.contains(&(i - 1)) });
            face
        })
    }

    fn of(&self, id: &str, v: f32) -> &[(usize, Vec3)] {
        &self.moves.iter().find(|m| m.0 == id).unwrap().1[(v < 0.0) as usize]
    }

    /// The places where `to` is broken though `was` is not. (Of a patch, its corners.)
    fn broken(&self, was: &[Vec3], to: &[Vec3]) -> Vec<usize> {
        let turned = self.tris.iter().filter(|t| turned(was, to, t)).flatten();
        let past = self.pairs.iter().filter(|p| past(was, to, &p.0) > p.1 + 0.01).flat_map(|p| &p.0);
        turned.chain(past).copied().collect()
    }
}

/// Whether a patch faces the other way from how it did.
fn turned(was: &[Vec3], to: &[Vec3], t: &[usize; 3]) -> bool {
    let normal = |p: &[Vec3]| (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]);
    normal(was).dot(normal(to)) < 0.0
}

/// How far an upper edge went down past the lower one, further than it was.
fn past(was: &[Vec3], to: &[Vec3], [a, b]: &[usize; 2]) -> f32 {
    ((was[*a].y - was[*b].y).min(0.0) - (to[*a].y - to[*b].y)).max(0.0)
}

/// The settings with those of the face's sliders that break it brought back to where it holds.
pub(crate) fn whole(s: &Settings) -> Settings {
    static LAST: Mutex<Option<(Settings, Settings)>> = Mutex::new(None);
    if let Some((from, to)) = &*LAST.lock().unwrap()
        && from == s
    {
        return *to;
    }
    let out = hold(s);
    *LAST.lock().unwrap() = Some((*s, out));
    out
}

fn hold(s: &Settings) -> Settings {
    let set: Vec<&Slider> = SLIDERS.iter().filter(|x| of_face(x) && s.of(x.id).abs() > 1e-4).collect();
    if set.is_empty() && *s == s.unshaped() {
        return *s;
    }
    let face = Face::get();
    let mut plain = s.unshaped();
    set.iter().for_each(|x| { plain.set(x.id, 0.0); });
    let was = blend(Body::get(), &crate::body::asked(&plain));
    let mut out = *s;
    let mut at = was.clone();
    // What was shaped by hand first: that alone is to hold.
    crate::handles::push(&mut at, s);
    let by_hand: Vec<Vec3> = at.iter().zip(&was).map(|(a, w)| *a - *w).collect();
    let mut k = 1.0;
    while k > 0.05 && !face.broken(&was, &at).is_empty() {
        k *= 0.9;
        at.iter_mut().zip(was.iter().zip(&by_hand)).for_each(|(p, (w, d))| *p = *w + *d * k);
    }
    if k < 1.0 {
        HANDLES.iter().zip(s.shape()).for_each(|(h, d)| { out.put(h.id, d.map(|x| x * k)); });
    }
    let push = |at: &mut [Vec3], id: &str, v: f32, k: f32| face.of(id, v).iter().for_each(|(i, d)| at[*i] += *d * k);
    set.iter().for_each(|x| push(&mut at, x.id, s.of(x.id), s.of(x.id).abs()));
    // One at a time, the one that moves the broken places most: back until they hold, or if
    // they don't without it either, to where it can do no harm, and then the next.
    for _ in 0..24 {
        let broken = face.broken(&was, &at);
        if broken.is_empty() {
            break;
        }
        let there: std::collections::HashSet<usize> = broken.iter().copied().collect();
        let pull = |id: &str| {
            let v = out.of(id);
            // How it moves them against each other, not all of them together.
            let d: Vec<Vec3> = face.of(id, v).iter().filter(|m| there.contains(&m.0)).map(|m| m.1).collect();
            let mean = d.iter().sum::<Vec3>() / there.len() as f32;
            (d.iter().map(|d| d.distance(mean)).sum::<f32>() + (there.len() - d.len()) as f32 * mean.length()) * v.abs()
        };
        let Some((most, x)) = set.iter().map(|x| (pull(x.id), x)).max_by(|a, b| a.0.total_cmp(&b.0)) else { break };
        if most <= 1e-6 {
            break;
        }
        let v = out.of(x.id);
        let trial = |k: f32| {
            let mut to = at.clone();
            push(&mut to, x.id, v, v.abs() * (k - 1.0));
            face.broken(&was, &to).iter().any(|i| there.contains(i))
        };
        let k = if trial(0.0) { 0.5 } else {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..7 {
                let mid = (lo + hi) * 0.5;
                if trial(mid) { hi = mid } else { lo = mid }
            }
            lo
        };
        push(&mut at, x.id, v, v.abs() * (k - 1.0));
        out.set(x.id, v * k);
    }
    // Still, for what is far past anyone: all of them a little less until it is.
    while !face.broken(&was, &at).is_empty() {
        at.iter_mut().zip(&was).for_each(|(p, w)| *p = w.lerp(*p, 0.9));
        set.iter().for_each(|x| { out.set(x.id, out.of(x.id) * 0.9); });
        HANDLES.iter().zip(*out.shape()).for_each(|(h, d)| { out.put(h.id, d.map(|x| x * 0.9)); });
    }
    out
}

/// Where the top of the throat folds over itself as the neck is brought upright under a level
/// face: each place there, those next to it, and how far it goes to their middle.
fn throat() -> &'static [(usize, Vec<usize>, f32)] {
    static OF: std::sync::OnceLock<Vec<(usize, Vec<usize>, f32)>> = std::sync::OnceLock::new();
    OF.get_or_init(|| {
        let body = Body::get();
        let mut pos = blend(body, &crate::body::asked(&Settings::default()));
        crate::body::stand(body, &Settings::default(), &mut pos);
        let skin = &body.parts[0];
        let tris: Vec<[usize; 3]> = (body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter())
            .map(|t| t.map(|i| body.verts[i as usize] as usize))
            .filter(|t| t.iter().all(|v| { let p = body.base[*v]; (5.2..6.8).contains(&p.y) && p.x.abs() < 0.6 && p.z > 0.3 && p.z < 1.25 }))
            .collect();
        let way = |t: &[usize; 3]| (pos[t[1]] - pos[t[0]]).cross(pos[t[2]] - pos[t[0]]);
        let mut normals = std::collections::BTreeMap::<usize, Vec3>::new();
        let mut next = std::collections::BTreeMap::<usize, std::collections::BTreeSet<usize>>::new();
        for t in &tris {
            for v in t {
                *normals.entry(*v).or_default() += way(t);
                next.entry(*v).or_default().extend(t.iter().filter(|o| *o != v));
            }
        }
        let over = tris.iter().filter(|t| way(t).normalize_or_zero().dot(t.iter().map(|v| normals[v].normalize_or_zero()).sum::<Vec3>().normalize_or_zero()) < 0.2);
        let mut of: std::collections::BTreeMap<usize, f32> = over.flatten().map(|v| (*v, 1.0)).collect();
        for share in [1.0, 0.6, 0.3] {
            let ring: Vec<usize> = of.keys().flat_map(|v| next[v].iter().copied()).filter(|v| !of.contains_key(v)).collect();
            of.extend(ring.into_iter().map(|v| (v, share)));
        }
        of.into_iter().map(|(v, share)| (v, next[&v].iter().copied().collect(), share)).collect()
    })
}

/// Lay the top of the throat smooth again, once the body stands.
pub(crate) fn unfold(pos: &mut [Vec3]) {
    for _ in 0..12 {
        let to: Vec<Vec3> = throat().iter().map(|(v, next, share)| pos[*v].lerp(next.iter().map(|n| pos[*n]).sum::<Vec3>() / next.len() as f32, share * 0.6)).collect();
        throat().iter().zip(to).for_each(|(t, p)| pos[t.0] = p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far(k: f32, seed: u32) -> Settings {
        let mut s = Settings::default();
        let mut r = seed;
        for x in SLIDERS.iter().filter(|x| of_face(x)) {
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            s.set(x.id, ((r >> 16) as f32 / 32768.0 - 1.0) * k);
        }
        s
    }

    #[test]
    fn the_lids_and_lips_are_found() {
        let f = Face::get();
        let base = &Body::get().base;
        let n = |lo: f32, hi: f32| f.pairs.iter().filter(|p| (lo..hi).contains(&base[p.0[0]].x)).count();
        assert!(n(0.2, 0.42) >= 5 && n(-0.42, -0.2) >= 5 && n(-0.17, 0.17) >= 5, "{} {} {}", n(0.2, 0.42), n(-0.42, -0.2), n(-0.17, 0.17));
        assert!(f.tris.len() > 1000, "{}", f.tris.len());
    }

    #[test]
    fn many_sliders_out_at_once_keep_what_they_say() {
        // Moderate everywhere, as a face matched to a picture is: nothing is touched.
        for seed in 1..6 {
            let s = far(0.45, seed);
            let held: Vec<_> = SLIDERS.iter().filter(|x| (s.of(x.id) - whole(&s).of(x.id)).abs() > 0.02).map(|x| (x.id, s.of(x.id), whole(&s).of(x.id))).collect();
            assert!(held.len() <= 2, "{held:?}");
        }
    }

    #[test]
    fn whatever_is_asked_the_face_never_goes_through_itself() {
        let f = Face::get();
        for seed in 1..12 {
            let s = far(1.0, seed);
            let to = whole(&s);
            let mut plain = s;
            SLIDERS.iter().filter(|x| of_face(x)).for_each(|x| { plain.set(x.id, 0.0); });
            let [was, now] = [&plain, &to].map(|s| blend(Body::get(), &crate::body::asked(s)));
            let left = f.broken(&was, &now);
            assert!(left.is_empty(), "seed {seed}: {} places", left.len());
        }
    }

    #[test]
    fn the_throat_lies_smooth_on_every_body() {
        let body = Body::get();
        let skin = &body.parts[0];
        let near: std::collections::BTreeSet<usize> = throat().iter().map(|t| t.0).collect();
        assert!((10..200).contains(&near.len()), "{}", near.len());
        let tris: Vec<[usize; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| body.verts[i as usize] as usize)).filter(|t| t.iter().all(|v| near.contains(v))).collect();
        for s in [Settings::default(), Settings::default().with("age", 18.0).with("neck_angle", 0.45), Settings::default().with("neck_length", -1.0), Settings::default().with("neck_length", 1.0), Settings::default().with("weight", 0.9), Settings::default().with("masculine", 1.0), Settings::default().with("masculine", 1.0).with("muscle", 1.0).with("adams_apple", 1.0), Settings::default().with("masculine", 1.0).with("weight", 0.9)] {
            let mut pos = blend(body, &crate::body::asked(&s));
            crate::body::stand(body, &s, &mut pos);
            let turned = |pos: &[Vec3]| tris.iter().filter(|t| (pos[t[1]] - pos[t[0]]).cross(pos[t[2]] - pos[t[0]]).normalize_or_zero().z < -0.3).count();
            let was = turned(&pos);
            unfold(&mut pos);
            assert_eq!(turned(&pos), 0, "of {was}");
        }
    }
}
