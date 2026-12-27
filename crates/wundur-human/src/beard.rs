//! Beards and body hair painted on the skin: from a shadow over stubble to short hair, wherever
//! the sliders let it grow. Where each hair is depends on the place on the body alone, so more of
//! it adds to what is there. Longer beards would be hair of their own, over this.

use std::sync::OnceLock;

use wundur_render::glam::{Vec2, Vec3};

use crate::data::Body;
use crate::doc::Settings;
use crate::hairdo::{dotted, hash, smooth};
use crate::sheet::{self, N};

/// What is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beard {
    color: [u8; 3],
    pub(crate) much: f32,
    /// How far it hangs, from short to down on the chest.
    pub(crate) long: f32,
    moustache: f32,
    chin: f32,
    sides: f32,
    neck: f32,
    line: f32,
    edge: f32,
    dots: f32,
    flat: f32,
    chest: f32,
    limbs: f32,
    /// Its hairs grow out of the skin ([`crate::groom`]): only the shadow under them is painted.
    real: bool,
    shade: f32,
}

impl Beard {
    /// The settings', in the colour of their hair. None when they have none.
    pub fn of(s: &Settings, hair: [u8; 3]) -> Option<Beard> {
        let of = |id: &str| s.of(id);
        let shade = of("beard_shade");
        let color = hair.map(|c| {
            let c = c as f32;
            (if shade < 0.0 { c * (1.0 + 0.8 * shade) } else { c + (215.0 - c).max(0.0) * 0.6 * shade }) as u8
        });
        let b = Beard { color, much: of("beard"), long: of("beard_length"), moustache: of("beard_moustache"), chin: of("beard_chin"), sides: of("beard_sides"), neck: of("beard_neck"), line: of("beard_line"), edge: of("beard_edge"), dots: of("beard_dots"), flat: of("toon_stubble"), chest: of("chest_hair"), limbs: of("limb_hair"), real: of("cut_real") > 0.0 && of("toon_hair") == 0.0, shade };
        let face = b.much > 0.0 && b.moustache.max(b.chin).max(b.sides) > 0.0;
        // What none of it has makes no difference.
        (face || b.chest > 0.0 || b.limbs > 0.0).then_some(if face { b } else { Beard { much: 0.0, long: 0.0, moustache: 0.0, chin: 0.0, sides: 0.0, neck: 0.0, line: 0.0, edge: 0.0, dots: 0.0, flat: 0.0, ..b } })
    }

    /// Where its hairs grow out at a place on the packed body: how many of all there could be, how
    /// long they are, and which way they lie.
    pub(crate) fn hairs(&self, p: Vec3) -> (f32, f32, Vec3) {
        if p.y > 5.2 {
            let g = if self.much > 0.0 { self.grows(p) } else { 0.0 };
            let lip = smooth(6.5, 6.75, p.y) * smooth(0.6, 0.3, p.x.abs()) * smooth(1.0, 1.2, p.z);
            let to = Vec3::new(p.x * 0.7, -1.0, 0.0).lerp(Vec3::new(0.4 * (p.x / 0.1).clamp(-1.0, 1.0) + 2.0 * p.x, -0.8, 0.0), lip);
            let patchy = 0.55 + 0.45 * smooth(0.25, 0.6, noise(Vec2::new(p.x.atan2(p.z) * 9.0, p.y * 9.0), 5));
            return (g * (0.35 + 0.65 * self.much) * patchy, 0.028 + 0.2 * self.much * self.much, to);
        }
        let g = (Self::on_chest(p) * self.chest).max(Self::on_limbs(p) * self.limbs);
        let arm = p.x.abs() > 1.75 && p.y > 0.8;
        // Along the arm and round it, and down the legs.
        let to = if arm { Vec3::new(p.x.signum(), -0.7, -0.4) } else if p.y > 0.8 { Vec3::new(-p.x * 0.8, -0.6, 0.0) } else { Vec3::NEG_Y };
        (if g > 0.03 { g * 0.8 } else { 0.0 }, 0.13 + 0.07 * g, to)
    }

    /// Whether it is long enough to stand off the skin, as tufts.
    pub(crate) fn stands(&self) -> bool {
        self.much > 0.35
    }

    /// Only what its hairs on the face are drawn by: not their colour, nor how far they hang.
    pub(crate) fn on_face(self) -> Beard {
        Beard { color: [0; 3], shade: 0.0, long: 0.0, chest: 0.0, limbs: 0.0, ..self }
    }

    /// Nor on the skin, the body's with them.
    pub(crate) fn uncolored(self) -> Beard {
        Beard { color: [0; 3], shade: 0.0, long: 0.0, ..self }
    }

    /// What is painted on the skin is the same however long it hangs.
    pub(crate) fn on_skin(self) -> Beard {
        Beard { long: 0.0, ..self }
    }

    /// How light its hairs are to the head's.
    pub(crate) fn lighter(&self) -> f32 {
        1.0 + 0.8 * self.shade
    }

    /// How much beard grows at a place on the packed body, 0 to 1.
    fn grows(&self, p: Vec3) -> f32 {
        let x = p.x.abs();
        if !(5.3..7.45).contains(&p.y) || p.z < 0.1 {
            return 0.0;
        }
        // Its edge: soft as it grows, sharp where it is trimmed.
        let soft = 0.13 - 0.1 * self.edge;
        let over = |d: f32| smooth(-soft, soft, d);
        // Round the head from the middle of the face, in degrees: the corners of the mouth are at
        // 11, the front of the ears at 62.
        let az = x.atan2(p.z).to_degrees();
        // Not the lips, nor in between them.
        let u = (x / 0.27).min(1.0);
        let (above, under) = (6.735 - 0.115 * u * u, 6.47 + 0.135 * u * u);
        // Hairs of their own keep further off them, and off the corners.
        let (off, side) = if self.real { (0.035, 0.3) } else { (0.0, 0.268) };
        let lips = if x < 0.36 && p.z > 1.15 { smooth(0.0, 0.03, (p.y - above).max(under - off - p.y).max(x - side)) } else { 1.0 };
        // Over the lip, and down past the corners of the mouth.
        let nose = smooth(6.9, 6.83, p.y + 0.12 * (x / 0.3).powi(2));
        let wing = smooth(0.44, 0.33, x);
        // Thin in the groove under the nose.
        let groove = 1.0 - 0.2 * smooth(0.05, 0.0, x);
        let lip = nose * wing * smooth(6.38, 6.5, p.y) * smooth(1.0, 1.15, p.z) * groove * if p.y < 6.6 { smooth(0.18, 0.26, x) } else { 1.0 };
        // How low it goes: over the jaw's edge, and down the neck.
        let jaw = 6.16 + 0.5 * smooth(1.25, 0.2, p.z);
        let low = over(p.y - (jaw - 0.1 - 0.75 * self.neck)) * if p.y < jaw - 0.1 { 0.72 } else { 1.0 };
        // The chin, with the bare places either side under the lip.
        let bare = 1.0 - 0.4 * (-((x - 0.17) / 0.07).powi(2) - ((p.y - 6.45) / 0.05).powi(2)).exp();
        let chin = smooth(0.52, 0.36, x) * smooth(6.6, 6.5, p.y) * smooth(0.3, 0.6, p.z) * bare * if self.real { smooth(40.0, 27.0, az) } else { 1.0 };
        // The sides under the cheek's line, up to the ears.
        const LINE: [(f32, f32); 6] = [(0.0, 6.5), (13.0, 6.53), (22.0, 6.6), (32.0, 6.7), (39.0, 6.9), (45.0, 7.42)];
        let i = LINE.iter().position(|l| l.0 > az).unwrap_or(LINE.len() - 1).max(1);
        let (a, b) = (LINE[i - 1], LINE[i]);
        let top = a.1 + (b.1 - a.1) * ((az - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) + self.line * 0.22 * smooth(10.0, 24.0, az) * smooth(47.0, 36.0, az)
            // Hairs of their own close the notch beside the moustache's end.
            + if self.real { 0.1 * smooth(9.0, 14.0, az) * smooth(36.0, 22.0, az) * self.moustache } else { 0.0 };
        // Up in front of the ear, and under it no further back than the jaw.
        let back = 0.62 + (if self.real { 0.5 } else { 0.25 }) * smooth(6.4, 5.95, p.y);
        let ear = smooth(back - 0.06, back + 0.05, p.z) * smooth(7.42, 7.3, p.y);
        let sides = over(top - p.y) * if self.real { smooth(0.26, 0.4, x) } else { smooth(0.34, 0.5, x) } * ear;
        (lip * self.moustache).max((chin * self.chin).max(sides * self.sides) * low) * lips
    }

    /// Chest hair: over the breastbone and out over the muscles, and a line down to the navel.
    fn on_chest(p: Vec3) -> f32 {
        let (x, front) = (p.x.abs(), smooth(0.6, 1.1, p.z));
        let chest = (-((x - 0.25).max(0.0) / 0.75).powi(2) - ((p.y - 4.0) / 0.62).powi(2)).exp();
        let line = 0.7 * smooth(0.16, 0.05, x) * smooth(1.1, 1.5, p.y) * smooth(4.0, 3.4, p.y);
        front * chest.max(line)
    }

    /// Forearms most, upper arms and thighs less, shins again; none on hands and feet.
    fn on_limbs(p: Vec3) -> f32 {
        let x = p.x.abs();
        if x > 1.75 && p.y > 0.8 {
            let along = smooth(2.4, 3.6, x);
            return (0.35 + 0.65 * along) * smooth(1.9, 2.5, x) * smooth(5.1, 4.75, x);
        }
        smooth(-0.6, -1.6, p.y) * smooth(-7.2, -6.8, p.y) * (0.6 + 0.4 * smooth(-3.2, -4.2, p.y))
    }

    /// Paint it on the skin's whole picture. `bare`: how much of a texel isn't under cloth.
    pub fn paint(&self, px: &mut [u8], bare: impl Fn(usize) -> f32) {
        let px = px.as_chunks_mut::<4>().0;
        let mut lay = |i: usize, k: f32, shade: f32| {
            let p = &mut px[i];
            (0..3).for_each(|c| p[c] = (p[c] as f32 + (self.color[c] as f32 * shade - p[c] as f32) * k).clamp(0.0, 255.0) as u8);
        };
        let run = |at: &'static [(u32, Vec3)], one: &(dyn Fn(Vec2, Vec3) -> (f32, f32) + Sync)| -> Vec<(u32, f32, f32)> {
            std::thread::scope(|s| {
                let all: Vec<_> = at.chunks(at.len().div_ceil(8).max(1)).map(|part| s.spawn(move || {
                    part.iter().filter_map(|(i, p)| {
                        let (k, shade) = one(Vec2::new((*i as usize % (2 * N)) as f32, (*i as usize / (2 * N)) as f32), *p);
                        (k > 0.004).then_some((*i, k, shade))
                    }).collect::<Vec<_>>()
                })).collect();
                all.into_iter().flat_map(|t| t.join().unwrap()).collect()
            })
        };
        if self.much > 0.0 {
            // The neck is on the body's half, whose texels are larger.
            let of = |at: Vec2, p: Vec3| {
                let g = self.grows(p);
                if g <= 0.0 { return (0.0, 1.0) }
                let wide = if at.x < N as f32 { 1.4 } else { 1.0 };
                let (k, shade) = grown(p, g, self.much, wide);
                let (k, shade) = if self.dots > 0.0 { (k + (dotted(at * wide * wide / N as f32, g, 0.3 + 0.7 * self.much, N, false) - k) * self.dots, shade + (1.0 - shade) * self.dots) } else { (k, shade) };
                if self.real {
                    // A soft shadow, and the hairs too short to stand.
                    let soft = g * (0.07 + 0.42 * self.much) + 0.08 * k;
                    // Under one that stands out, all but the hair's own colour, so that none is seen bare.
                    // Only well inside it: at its edges the hairs lie away from there, and paint shows.
                    let mut full = smooth(0.35, 0.6, self.much) * smooth(0.6, 0.9, g);
                    for d in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
                        if full > 0.0 {
                            full = full.min(smooth(0.35, 0.65, self.grows(p + d * 0.14)));
                        }
                    }
                    return (soft + (0.85 - soft) * full, 1.0 - 0.3 * full);
                }
                if self.flat <= 0.0 { return (k, shade) }
                // One shape with an edge, of one shade: the darker the more has grown. It ends in
                // a line under the jaw.
                let under = 6.0 + 0.8 * smooth(1.2, 0.25, p.z) - 0.22 * self.neck;
                let g = g * smooth(under - 0.03, under + 0.03, p.y);
                let patch = smooth(0.27, 0.35, g) * (0.12 + 0.55 * smooth(0.0, 0.75, self.much) + 0.27 * smooth(0.5, 1.0, self.much));
                (k + (patch - k) * self.flat, shade + (1.0 - shade) * self.flat)
            };
            run(face(), &of).into_iter().for_each(|(i, k, shade)| lay(i as usize, k, shade));
        }
        if self.real {
            for (i, k) in crate::groom::on_picture(self).iter() {
                let i = *i as usize;
                lay(i, k * 0.86 * if i % (2 * N) < N { bare(i) } else { 1.0 }, 0.8);
            }
        }
        if self.chest.max(self.limbs) > 0.0 {
            let of = |at: Vec2, p: Vec3| {
                let g = (Self::on_chest(p) * self.chest).max(Self::on_limbs(p) * self.limbs);
                (if g <= 0.02 { 0.0 } else if self.real { 0.06 * g } else { strands(at, g) }, 1.0)
            };
            run(body(), &of).into_iter().for_each(|(i, k, shade)| lay(i as usize, k * bare(i as usize), shade));
        }
    }
}

/// Short hair at a texel: a shadow under the skin, and hairs that lie down and outward on it, more
/// and longer the more has grown.
fn grown(p: Vec3, g: f32, much: f32, wide: f32) -> (f32, f32) {
    // Round the head and down it (under the chin, back), in quarters of a millimetre: the same on
    // both halves of the picture.
    let at = Vec2::new(p.x.atan2(p.z) * 0.95, -p.y - p.z) * 400.0;
    // Where it is thin some places have none.
    let patchy = noise(at / (22.0 * wide), 3) * 0.6 + noise(at / (7.0 * wide), 4) * 0.4;
    let g = (g + (patchy - 0.5) * 0.7 * g * (1.0 - g) * 2.0).clamp(0.0, 1.0);
    // They lean away from the middle of the face.
    let lean = (p.x * 1.4).clamp(-0.7, 0.7);
    let q = Vec2::new(at.x - 260.0 * ((at.y + 3000.0) / 260.0).tanh() * lean, at.y) / wide;
    let long = 4.0 + 16.0 * much;
    let hair = |w: f32, seed: u32| noise(Vec2::new(q.x / w, q.y / long + hash((q.x / w) as i32 as u32, seed) * 7.0), seed);
    let many = 0.25 + 0.55 * much;
    let fine = smooth(1.0 - many * g - 0.16, 1.0 - many * g + 0.16, hair(1.9, 7));
    let more = smooth(1.0 - many * g - 0.14, 1.0 - many * g + 0.14, hair(3.1, 19));
    let shadow = g * (0.16 + 0.3 * much * much + 0.12 * much);
    let k = shadow + (1.0 - shadow) * fine.max(more * 0.85) * (0.32 + 0.6 * much) * g.sqrt();
    // One hair is lighter, the next darker: what is left to see of them when all is covered.
    let sheen = (hair(2.6, 53) - 0.5) * 1.1 + (hair(1.6, 61) - 0.5) * 0.7;
    (k.min(0.96), 1.0 + sheen * smooth(0.25, 0.9, much) * g)
}

/// Single hairs a texel wide on the body.
fn strands(at: Vec2, g: f32) -> f32 {
    let bend = noise(at / 60.0, 31) * 12.0;
    let q = Vec2::new(at.x + bend + at.y * 0.25, at.y);
    let hair = |w: f32, seed: u32| noise(Vec2::new(q.x / w, q.y / 9.0 + hash((q.x / w) as i32 as u32, seed) * 7.0), seed);
    let many = 0.42 * g;
    0.07 * g + 0.42 * smooth(1.0 - many - 0.1, 1.0 - many + 0.1, hair(1.15, 41)) * g.sqrt()
}

/// Smooth noise, 0 to 1, about as wide as one is.
fn noise(at: Vec2, seed: u32) -> f32 {
    let (c, f) = (at.floor(), at - at.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let h = |x: i32, y: i32| hash((c.x as i32 + x) as u32 ^ seed.wrapping_mul(0x9e37), (c.y as i32 + y) as u32);
    let (a, b) = (h(0, 0) + (h(1, 0) - h(0, 0)) * f.x, h(0, 1) + (h(1, 1) - h(0, 1)) * f.x);
    a + (b - a) * f.y
}

/// The texels of the whole picture where `there` holds for one of a triangle's corners, and where
/// on the packed body each is.
fn places(there: fn(Vec3) -> bool) -> Vec<(u32, Vec3)> {
    let body = Body::get();
    let skin = &body.parts[0];
    let at = |i: u32| body.base[body.verts[i as usize] as usize];
    std::thread::scope(|s| {
        let halves = [false, true].map(|head| s.spawn(move || {
            let tris: Vec<u32> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().filter(|t| sheet::on_head(t[0] as usize) == head && t.iter().any(|i| there(at(*i)))).flatten().copied().collect();
            if tris.is_empty() {
                return vec![];
            }
            // Zero is no place, so each is laid with one added.
            let of = |k: usize| crate::paint::spread(if head { sheet::head() } else { &body.uv }, &tris, &body.verts.iter().map(|v| body.base[*v as usize][k] + 20.0).collect::<Vec<_>>(), N);
            let (x, y, z) = (of(0), of(1), of(2));
            (0..N * N).filter(|i| y[*i] > 5.0).map(|i| ((if head { sheet::texel(i) } else { i + N * (i / N) }) as u32, Vec3::new(x[i], y[i], z[i]) - 20.0)).collect::<Vec<_>>()
        }));
        halves.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// Where a beard may grow: not in the mouth.
fn face() -> &'static [(u32, Vec3)] {
    static AT: OnceLock<Vec<(u32, Vec3)>> = OnceLock::new();
    AT.get_or_init(|| places(|p| (5.2..7.5).contains(&p.y) && p.z > 0.0 && p.x.abs() < 0.95))
}

/// All below the neck.
fn body() -> &'static [(u32, Vec3)] {
    static AT: OnceLock<Vec<(u32, Vec3)>> = OnceLock::new();
    AT.get_or_init(|| places(|p| p.y < 5.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However it is set it stays off the lips, the nose, the eyes, the ears and the back of the
    /// neck, and is on the chin, the lip and the jaw.
    #[test]
    fn a_beard_stays_where_beards_are() {
        let of = |line: f32, edge: f32, neck: f32| Beard::of(&["beard", "beard_neck"].iter().zip([1.0, neck]).fold(Settings::default(), |s, (id, v)| s.with(id, v)).with("beard_line", line).with("beard_edge", edge), [0; 3]).unwrap();
        for b in [of(0.0, 0.3, 0.15), of(1.0, 0.0, 1.0), of(-1.0, 1.0, 0.0)] {
            let at = |x: f32, y: f32| {
                // On the skin there, in front.
                let body = Body::get();
                let p = body.base[..].iter().filter(|p| Vec2::new(p.x - x, p.y - y).length() < 0.12).max_by(|a, b| a.z.total_cmp(&b.z)).unwrap();
                b.grows(Vec3::new(x, y, p.z))
            };
            for (x, y) in [(0.0, 6.6), (0.15, 6.6), (0.0, 7.0), (0.35, 7.3), (0.3, 7.6)] {
                assert!(at(x, y) < 0.02, "{x} {y}: {}", at(x, y));
                assert_eq!(at(x, y), at(-x, y));
            }
            assert!(at(0.0, 6.3) > 0.5 && at(0.12, 6.79) > 0.4, "{} {}", at(0.0, 6.3), at(0.12, 6.79));
            // The ears, and behind them.
            assert!((0..20).all(|i| b.grows(Vec3::new(0.85, 6.0 + i as f32 * 0.08, 0.3)) < 0.02));
        }
        assert!(Beard::of(&Settings::default(), [0; 3]).is_none());
    }
}
