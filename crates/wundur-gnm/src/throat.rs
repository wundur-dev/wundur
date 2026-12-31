//! The skin between somebody's jaw and their neck: how firm or full it is, and how it goes along with their head.

use std::sync::OnceLock;

use wundur_render::glam::{Vec3, Vec4};

use crate::body::{Hold, together};
use crate::data::Gnm;
use crate::jaw::{Jaw, differing};
use crate::light::ease;

/// How firm the skin under a chin can be, at most: one in some hundreds has such a one.
pub const FIRM: f32 = 3.0;

/// How those of GNM's people differ from the rest who have the least under their chins, while their faces, the edges of
/// their jaws and their necks are where they were: how far each point goes, for as little of it as one in six has.
pub fn firm() -> &'static [(u16, Vec3)] {
    static MADE: OnceLock<Vec<(u16, Vec3)>> = OnceLock::new();
    MADE.get_or_init(|| {
        let gnm = Gnm::get();
        let far = Jaw::find(&gnm.points).measure(&gnm.points);
        let n = gnm.points.len();
        let mouth = &gnm.points[gnm.skin..n - 2];
        let teeth = mouth.iter().sum::<Vec3>() / mouth.len() as f32;
        let front = mouth.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        // Inside the edge of the jaw, and in front of the neck.
        let under = |i: usize| {
            let p = gnm.points[i];
            gnm.from_inside[i] > 3 && (-0.05..-0.006).contains(&far[i]) && (front - 0.085..front - 0.012).contains(&p.z) && p.y > teeth.y - 0.085 && p.x.abs() < 0.05
        };
        let on: Vec<usize> = (0..gnm.skin).filter(|i| under(*i)).collect();
        let mut pull = vec![Vec3::ZERO; n];
        on.iter().for_each(|i| pull[*i] = Vec3::Y / on.len() as f32);
        let stays = |i: usize| {
            let p = gnm.points[i];
            let face = (teeth.y - 0.045..teeth.y + 0.13).contains(&p.y) && p.z > front - 0.1 && far[i] > -0.002;
            let neck = (teeth.y - 0.17..teeth.y - 0.095).contains(&p.y) && p.x.abs() < 0.08;
            let behind = (teeth.y - 0.17..teeth.y + 0.06).contains(&p.y) && p.z < front - 0.13 && p.x.abs() < 0.08;
            face || neck || behind
        };
        // Of their faces and the backs of their necks not even the little that is left.
        let there = |i: usize| ease(far[i], 0.008, -0.004) * ease(gnm.points[i].z, front - 0.12, front - 0.095);
        let all = differing(&pull, stays, 10.0, teeth.y - 0.17).into_iter().filter(|x| usize::from(x.0) < gnm.skin);
        all.map(|(i, d)| (i, d * there(i.into()))).filter(|x| x.1 != Vec3::ZERO).collect()
    })
}

/// Have the skin from the edge of the jaw to the middle of the throat go with the head less and less, the further it is
/// from the one and the nearer to the other. Our own body has steps there, which are hidden in its few large triangles.
pub(crate) fn evenly(held: &mut [Hold], head: u16, neck: u16) {
    /// How far a place is taken towards what is between those round it, each time: past it, which is much quicker.
    const PAST: f32 = 1.8;
    type Among = (usize, Vec<(usize, f32)>);
    static SKIN: OnceLock<Vec<Among>> = OnceLock::new();
    let skin = SKIN.get_or_init(|| {
        let gnm = Gnm::get();
        let far = Jaw::find(&gnm.points).measure(&gnm.points);
        let mouth = &gnm.points[gnm.skin..gnm.points.len() - 2];
        let teeth = mouth.iter().sum::<Vec3>() / mouth.len() as f32;
        let front = mouth.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        (0..gnm.skin).filter(|i| {
            let p = gnm.points[*i];
            gnm.from_inside[*i] > 3 && far[*i] < -0.003 && p.y > teeth.y - 0.095 && p.z > front - 0.1
        }).map(|i| {
            let near: Vec<(usize, f32)> = gnm.beside[i].iter().map(|b| (*b as usize, 1.0 / gnm.points[*b as usize].distance(gnm.points[i]).max(0.0005))).collect();
            let all = near.iter().map(|x| x.1).sum::<f32>();
            (i, near.into_iter().map(|(b, k)| (b, k / all)).collect())
        }).collect()
    });
    let mut much: Vec<f32> = held.iter().map(|(bones, k)| (0..4).filter(|b| bones[*b] == head).map(|b| k[b]).sum()).collect();
    for _ in 0..60 {
        for (i, near) in skin {
            let even = near.iter().map(|(b, k)| much[*b] * k).sum::<f32>();
            much[*i] = (much[*i] + (even - much[*i]) * PAST).clamp(0.0, 1.0);
        }
    }
    for (i, _) in skin {
        let (bones, weights) = held[*i];
        let mut rest: Hold = (bones, Vec4::from_array(std::array::from_fn(|b| if bones[b] == head { 0.0 } else { weights[b] })));
        let sum = rest.1.element_sum();
        rest = if sum > 1e-3 { (rest.0, rest.1 / sum) } else { ([neck, 0, 0, 0], Vec4::X) };
        held[*i] = together([(rest, 1.0 - much[*i]), (([head, 0, 0, 0], Vec4::X), much[*i])].into_iter());
    }
}
