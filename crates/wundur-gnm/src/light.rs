//! The light on a drawn face, taken as if its small dents weren't there: the slider "Light on the face soft", as our
//! own body has it. Only which way the skin faces is changed, not its shape: cheeks have no folds of shadow then, and
//! there are none under the eyes. What makes a face stays as it is: lids and sockets, the nose, the lips, the chin,
//! the ears, and the jaw's edge.

use std::collections::HashMap;
use std::sync::OnceLock;

use wundur_human::body::ear;
use wundur_human::data::Body;
use wundur_render::glam::Vec3;

use crate::data::Gnm;
use crate::jaw::Jaw;

/// How far round itself each point looks, along the skin (metres), and how often.
const FAR: f32 = 0.011;
const TIMES: usize = 3;

/// A point that changes: which, how much, and those round it with how much each of them counts.
struct Even {
    at: usize,
    share: f32,
    near: Vec<(u32, f32)>,
}

/// 0 before `from`, 1 after `to`, and smoothly between.
pub(crate) fn ease(x: f32, from: f32, to: f32) -> f32 {
    let k = ((x - from) / (to - from)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// How much the light is evened at each point of the skin.
fn shares() -> Vec<f32> {
    let (gnm, body) = (Gnm::get(), Body::get());
    let n = gnm.points.len();
    let eyes = [gnm.points[n - 2], gnm.points[n - 1]];
    let teeth = gnm.points[gnm.skin..n - 2].iter().sum::<Vec3>() / (n - 2 - gnm.skin) as f32;
    let from_jaw = Jaw::find(&gnm.points).measure(&gnm.points);
    (0..gnm.skin).map(|i| {
        let p = gnm.points[i];
        let (v, k) = &gnm.on[i];
        let ear = v.iter().zip(k.to_array()).map(|(v, k)| ear(body.base[*v as usize]) * k).sum::<f32>();
        let eye = p - eyes[usize::from(p.x < 0.0)];
        let (side, out, front) = (p.x.abs(), eye.x * p.x.signum(), ease(p.z, teeth.z - 0.05, teeth.z - 0.03));
        // The lids, and the sockets up to the brows.
        let lids = ease(out, -0.034, -0.026) * ease(out, 0.04, 0.03) * ease(eye.y, -0.012, -0.006) * ease(eye.y, 0.04, 0.03);
        let nose = ease(side, 0.026, 0.02) * ease(p.y, teeth.y + 0.004, teeth.y + 0.012) * ease(p.y, eyes[0].y + 0.035, eyes[0].y + 0.02);
        let lips = ease(Vec3::new((side - 0.018).max(0.0), p.y - teeth.y, 0.0).length(), 0.022, 0.012);
        let chin = ease(side, 0.03, 0.018) * ease(p.y, teeth.y, teeth.y - 0.01);
        let edge = ease(from_jaw[i].abs(), 0.004, 0.012);
        ease(gnm.from_inside[i] as f32, 1.0, 4.0) * (1.0 - ear) * (1.0 - front * lids.max(nose).max(lips).max(chin)) * edge * ease(p.y, 1.36, 1.42)
    }).collect()
}

fn evened() -> &'static [Even] {
    static ALL: OnceLock<Vec<Even>> = OnceLock::new();
    ALL.get_or_init(|| {
        let (gnm, share) = (Gnm::get(), shares());
        (0..gnm.skin).filter(|i| share[*i] > 0.0).map(|i| {
            // Along the skin, and not across what stays as it is.
            let mut far = HashMap::from([(i, 0.0f32)]);
            let mut next = vec![i];
            while let Some(a) = next.pop() {
                for b in gnm.beside[a].iter().map(|b| *b as usize).filter(|b| share[*b] > 0.0) {
                    let d = far[&a] + gnm.points[a].distance(gnm.points[b]);
                    if d < FAR && far.get(&b).is_none_or(|was| d < was - 1e-6) {
                        far.insert(b, d);
                        next.push(b);
                    }
                }
            }
            let mut near: Vec<(u32, f32)> = far.into_iter().map(|(b, d)| (b as u32, share[b] * (-(d / (0.6 * FAR)).powi(2)).exp())).collect();
            near.sort_by_key(|n| n.0);
            Even { at: i, share: share[i], near }
        }).collect()
    })
}

/// The ways out of the skin as they are lit, `much` evened.
pub fn soft(out: &[Vec3], much: f32) -> Vec<Vec3> {
    let mut lit = out.to_vec();
    if much <= 0.0 {
        return lit;
    }
    for _ in 0..TIMES {
        let to: Vec<Vec3> = evened().iter().map(|e| e.near.iter().map(|(b, k)| lit[*b as usize] * *k).sum::<Vec3>().normalize_or(lit[e.at])).collect();
        evened().iter().zip(to).for_each(|(e, to)| lit[e.at] = to);
    }
    evened().iter().for_each(|e| lit[e.at] = out[e.at].lerp(lit[e.at], much * e.share).normalize_or(out[e.at]));
    lit
}
