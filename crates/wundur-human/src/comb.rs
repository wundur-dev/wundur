//! Styling by hand: strokes of a comb and of gel over the scalp, which hair that is grown strand by
//! strand is laid by. A stroke is where on the scalp it went, not what hair did, so it holds for
//! any length, colour and head.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use wundur_render::glam::Vec3;

use crate::hairdo::{MIDDLE, smooth};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    /// Hair goes the way it was drawn, and lies flatter.
    Comb,
    /// Hair stands up from its roots, and then goes over the way it was drawn: a swoop.
    Lift,
    /// It is pinched together into points that stand up, leaning the way it was drawn.
    Spike,
    /// It sticks together, stays as it was styled, and shines.
    Gel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub tool: Tool,
    /// How far to each side it reaches, in degrees round the head.
    pub size: f32,
    /// Where it went: degrees round the head (0 in front, their left above 0) and up.
    pub at: Vec<[f32; 2]>,
}

/// The most strokes a head keeps: the oldest go first.
pub const MOST: usize = 160;
/// How far apart a stroke's places are at least, in degrees.
pub const APART: f32 = 4.0;
/// How wide a tool may be, and is at first.
pub const SIZES: (f32, f32, f32) = (6.0, 45.0, 20.0);

/// Whether hair `id` is of a kind that can be combed at all.
pub fn could_hold(id: &str) -> bool {
    crate::grown::is_grown(id)
}

/// Whether it can be as it is drawn now: strand by strand.
pub fn holds(id: &str, s: &crate::Settings) -> bool {
    could_hold(id) && s.of("cut_real") > 0.0 && s.of("toon_hair") == 0.0
}

/// The way from the skull's middle.
pub fn way(at: [f32; 2]) -> Vec3 {
    let (a, e) = (at[0].to_radians(), at[1].to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos())
}

/// And back.
pub fn place(way: Vec3) -> [f32; 2] {
    [way.x.atan2(way.z).to_degrees(), way.y.atan2(way.x.hypot(way.z)).to_degrees()]
}

impl Stroke {
    /// As it may be: within its limits, and no more places than it needs.
    fn tidy(&self) -> Option<Stroke> {
        let mut at: Vec<[f32; 2]> = vec![];
        for p in self.at.iter().filter(|p| p.iter().all(|x| x.is_finite())) {
            let p = place(way([p[0], p[1].clamp(-89.9, 89.9)]));
            if at.last().is_none_or(|l| way(*l).angle_between(way(p)).to_degrees() >= APART * 0.5) {
                at.push(p.map(|x| (x * 10.0).round() / 10.0));
            }
        }
        at.truncate(200);
        let size = if self.size.is_finite() { self.size.clamp(SIZES.0, SIZES.1) } else { SIZES.2 };
        (at.len() > usize::from(self.tool == Tool::Comb)).then_some(Stroke { tool: self.tool, size, at })
    }

    /// The same on the other side of the head.
    pub fn mirrored(&self) -> Stroke {
        Stroke { at: self.at.iter().map(|p| [-p[0], p[1]]).collect(), ..self.clone() }
    }
}

struct Kept {
    strokes: Vec<Stroke>,
    /// Each one's places as ways from the skull's middle, with the way it went there.
    lines: Vec<Vec<(Vec3, Vec3)>>,
}

/// All the strokes on a head. As light as a number, so that settings can hold it: each different
/// set is kept once, for as long as the program runs.
#[derive(Clone, Copy, Default)]
pub struct Combed(Option<&'static Kept>);

impl PartialEq for Combed {
    fn eq(&self, o: &Combed) -> bool {
        match (self.0, o.0) {
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}

impl std::fmt::Debug for Combed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Combed({:?})", self.strokes())
    }
}

/// What was done to hair at a place.
#[derive(Clone, Copy, Default)]
pub(crate) struct Done {
    /// The way it was combed, and how thoroughly (0 to 1).
    pub way: Vec3,
    pub combed: f32,
    /// How far a comb laid it down, or fingers lifted it, and pinched it into spikes.
    pub laid: f32,
    pub up: f32,
    pub spiky: f32,
    pub gel: f32,
}

impl Combed {
    pub fn of(strokes: &[Stroke]) -> Combed {
        static ALL: Mutex<Vec<&'static Kept>> = Mutex::new(vec![]);
        let strokes: Vec<Stroke> = strokes[strokes.len().saturating_sub(MOST)..].iter().filter_map(Stroke::tidy).collect();
        if strokes.is_empty() {
            return Combed(None);
        }
        let mut all = ALL.lock().unwrap();
        if let Some(k) = all.iter().find(|k| k.strokes == strokes) {
            return Combed(Some(k));
        }
        let lines = strokes.iter().map(|s| {
            let at: Vec<Vec3> = s.at.iter().map(|p| way(*p)).collect();
            // A hand shakes: the way it goes is by those round about.
            (0..at.len()).map(|i| (at[i], (at[(i + 2).min(at.len() - 1)] - at[i.saturating_sub(2)]).normalize_or_zero())).collect()
        }).collect();
        let k: &'static Kept = Box::leak(Box::new(Kept { strokes, lines }));
        all.push(k);
        Combed(Some(k))
    }

    pub fn strokes(&self) -> &'static [Stroke] {
        self.0.map_or(&[], |k| &k.strokes)
    }

    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }

    /// With one more.
    pub fn and(&self, more: impl IntoIterator<Item = Stroke>) -> Combed {
        let mut all = self.strokes().to_vec();
        all.extend(more);
        Combed::of(&all)
    }

    /// What was done at `p` (on the packed body), each stroke over those before it.
    pub(crate) fn at(&self, p: Vec3) -> Done {
        let mut done = Done::default();
        let Some(k) = self.0 else { return done };
        let d = (p - MIDDLE).normalize_or(Vec3::Y);
        for (s, line) in k.strokes.iter().zip(&k.lines) {
            let far = 2.0 * (s.size.to_radians() * 0.5).sin();
            let mut near = (f32::MAX, Vec3::ZERO);
            let mut take = |at: Vec3, to: Vec3| {
                let x = at.distance_squared(d);
                if x < near.0 {
                    near = (x, to);
                }
            };
            if let [(a, to)] = line[..] {
                take(a, to);
            }
            for l in line.windows(2) {
                let ((a, u), (b, v)) = (l[0], l[1]);
                let t = ((d - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                take(a.lerp(b, t), u.lerp(v, t));
            }
            let much = smooth(far, 0.45 * far, near.0.sqrt());
            if much <= 0.0 {
                continue;
            }
            // Drawn another way, it all goes that way; one dab has none.
            if s.tool != Tool::Gel && line.len() > 1 {
                done.way = done.way * (1.0 - much) + near.1 * much;
                done.combed += (1.0 - done.combed) * much;
            }
            // Each undoes the others.
            let to = |x: &mut f32, on: bool| *x += (f32::from(on) - *x) * much;
            match s.tool {
                Tool::Gel => to(&mut done.gel, true),
                t => {
                    to(&mut done.laid, t == Tool::Comb);
                    to(&mut done.up, t == Tool::Lift);
                    to(&mut done.spiky, t == Tool::Spike);
                }
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_are_kept_once_and_tidied() {
        let s = Stroke { tool: Tool::Comb, size: 900.0, at: vec![[0.0, 30.0], [0.1, 30.0], [0.0, 60.0], [f32::NAN, 0.0]] };
        let a = Combed::of(std::slice::from_ref(&s));
        assert!(a == Combed::of(std::slice::from_ref(&s)) && a != Combed::default());
        assert_eq!(a.strokes(), [Stroke { tool: Tool::Comb, size: SIZES.1, at: vec![[0.0, 30.0], [0.0, 60.0]] }]);
        // One place is no way to comb, but a dab of gel.
        let dot = |tool| Combed::of(&[Stroke { tool, size: 20.0, at: vec![[0.0, 60.0]] }]);
        assert!(dot(Tool::Comb).is_none() && !dot(Tool::Gel).is_none());
        assert_eq!(a.and(vec![s; MOST + 9]).strokes().len(), MOST);
    }

    #[test]
    fn a_file_keeps_them() {
        let s = crate::Settings::default().comb(Combed::of(&[Stroke { tool: Tool::Gel, size: 12.0, at: vec![[10.0, 40.5]] }]));
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains(r#""combed":[{"tool":"gel","size":12.0,"at":[[10.0,40.5]]}]"#), "{text}");
        assert!(serde_json::from_str::<crate::Settings>(&text).unwrap() == s);
        assert!(!serde_json::to_string(&crate::Settings::default()).unwrap().contains("combed"));
    }

    #[test]
    fn a_stroke_turns_what_is_near_it_and_the_last_one_counts() {
        let line = |from: [f32; 2], to: [f32; 2]| Stroke { tool: Tool::Comb, size: 20.0, at: vec![from, to] };
        let back = Combed::of(&[line([0.0, 30.0], [0.0, 80.0])]);
        let top = MIDDLE + way([0.0, 55.0]);
        assert!(back.at(top).combed > 0.99 && back.at(top).way.z < -0.5);
        assert_eq!(back.at(MIDDLE + way([90.0, 20.0])).combed, 0.0);
        let then = back.and([line([0.0, 80.0], [0.0, 30.0])]);
        assert!(then.at(top).way.z > 0.5);
        // Over the back of the head, where degrees jump from 180 to -180.
        let round = Combed::of(&[line([170.0, 20.0], [-170.0, 20.0])]);
        assert!(round.at(MIDDLE + way([180.0, 20.0])).combed > 0.99);
    }
}
