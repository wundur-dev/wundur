//! The skin: MakeHuman's three (one per heritage) mixed by the settings' shares and made
//! lighter or darker, with lines, a flush, shadows under the eyes, freckles and moles laid on.
//! They share one layout. The suit goes over it all; where clothes are worn it gives way to a
//! band and shorts.

use wundur_render::gltf::Texture;

use crate::doc::Settings;

/// In the settings' order.
static SKINS: [&[u8]; 3] = [include_bytes!("../data/skin-african.jpg"), include_bytes!("../data/skin-asian.jpg"), include_bytes!("../data/skin-caucasian.jpg")];
/// How far inside the suit each texel is, in thousandths of a decimetre from 20 outside it: in
/// R its part above the waist, in G below, in A as one; in B the band and shorts painted into
/// the skins, which are there under any clothes.
static SUIT: &[u8] = include_bytes!("../data/suit.png");
/// What old skin has that young skin hasn't, as 200ths of a logarithm around 128.
static LINES: &[u8] = include_bytes!("../data/skin-lines.jpg");
/// Red: where the cheeks flush. Green: where eyes look tired.
static FLUSH: &[u8] = include_bytes!("../data/skin-flush.png");
/// Freckles and moles, 8 bytes each (see `examples/pack_skin.rs`).
static SPOTS: &[u8] = include_bytes!("../data/skin-spots.bin");

/// What the skin is painted from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    shares: [f32; 3],
    tone: f32,
    lined: f32,
    blush: f32,
    tired: f32,
    /// How many, and how dark.
    freckles: (f32, f32),
    moles: f32,
    /// Whether clothes take the suit's place above the waist, and below.
    dressed: [bool; 2],
}

impl Look {
    pub fn of(s: &Settings, dressed: [bool; 2]) -> Look {
        let freckles = s.of("freckles");
        // How dark none are makes no difference.
        let shade = if freckles > 0.0 { s.of("freckle_shade") } else { 0.0 };
        Look { shares: s.heritage(), tone: s.of("tone"), lined: s.lined(), blush: s.of("blush"), tired: s.of("tired"), freckles: (freckles, shade), moles: s.of("moles"), dressed }
    }

    /// How far inside what is left of the suit a texel is.
    fn depth(&self, at: &[u8; 4]) -> u8 {
        match self.dressed {
            [false, false] => at[3],
            [true, false] => at[1],
            [false, true] => at[0],
            [true, true] => 0,
        }
    }
}

/// The lines are drawn deeper than the old skins have them, which are lit from all sides.
const DEEP: f32 = 2.0;

type Levels = Vec<(u32, u32, Vec<u8>)>;

pub struct Skins {
    /// Each skin at every size, RGBA (nothing in A).
    skins: [Levels; 3],
    suit: Levels,
    /// Lines, flush and tiredness in R, G and B.
    details: Levels,
}

impl Skins {
    pub fn read() -> Skins {
        let read = |b: &'static [u8]| Texture::new(image::load_from_memory(b).expect("a packed skin").to_rgba8()).levels;
        std::thread::scope(|s| {
            let suit = s.spawn(|| read(SUIT));
            let details = s.spawn(|| {
                let lines = image::load_from_memory(LINES).expect("the packed lines").into_luma8();
                let flush = image::load_from_memory(FLUSH).expect("the packed flush").into_rgb8();
                let flush = image::imageops::resize(&flush, lines.width(), lines.height(), image::imageops::FilterType::Triangle);
                let px = lines.pixels().zip(flush.pixels()).flat_map(|(l, f)| [l[0], f[0], f[1], 255]).collect();
                Texture::new(image::RgbaImage::from_raw(lines.width(), lines.height(), px).unwrap()).levels
            });
            let skins = SKINS.map(|b| s.spawn(move || read(b)));
            Skins { skins: skins.map(|t| t.join().unwrap()), suit: suit.join().unwrap(), details: details.join().unwrap() }
        })
    }

    /// The skin for this look, darker for a `tone` under one and lighter over it.
    pub fn mix(&self, look: &Look) -> Texture {
        let (shares, tone) = (look.shares, look.tone);
        let k = shares.map(|x| (x * 256.0).round() as u32);
        let toned: [u8; 256] = std::array::from_fn(|i| {
            let x = i as f32 / 255.0;
            let y = if tone < 1.0 { x * tone } else { 1.0 - (1.0 - x).powf(1.0 + (tone - 1.0) * 2.5) };
            (y * 255.0).round() as u8
        });
        // What each detail leaves of red, green and blue, in 4096ths.
        let table = |k: f32, left: [f32; 3]| -> Vec<[u32; 3]> { (0..256).map(|i| left.map(|l| ((1.0 - k * (1.0 - l) * i as f32 / 255.0) * 4096.0) as u32)).collect() };
        let (flush, tired) = (table(look.blush, [0.98, 0.74, 0.75]), table(look.tired, [0.72, 0.62, 0.67]));
        let lines: Vec<u32> = (0..256).map(|i| (((i as f32 - 128.0) / 200.0 * look.lined * DEEP).exp() * 4096.0) as u32).collect();
        let detailed = look.lined > 0.0 || look.blush > 0.0 || look.tired > 0.0;
        // The suit by how far inside it a texel is: how much of it shows, and its colour.
        let suit: Vec<[u32; 4]> = (0..256)
            .map(|i| {
                let d = i as f32 / 1000.0 - 0.02;
                let (shows, hem) = ((d / 0.02 + 0.5).clamp(0.0, 1.0), (d / 0.02 - 5.5).clamp(0.0, 1.0));
                let c = [0, 1, 2].map(|c| ([38.0, 44.0, 54.0][c] * (1.0 - hem) + [62.0, 72.0, 88.0][c] * hem) as u32);
                [c[0], c[1], c[2], (shows * 256.0) as u32]
            })
            .collect();
        let levels = (0..self.suit.len())
            .map(|l| {
                let (w, h, depth) = &self.suit[l];
                let details = &self.details[l].2;
                let from = [0, 1, 2].map(|i| &self.skins[i][l].2);
                let mut out = vec![255u8; depth.len()];
                let run = (out.len() / 8 / 4 * 4).max(4096);
                std::thread::scope(|s| {
                    for (n, out) in out.chunks_mut(run).enumerate() {
                        let at = n * run..n * run + out.len();
                        let [a, b, c] = from.map(|f| f[at.clone()].as_chunks::<4>().0);
                        let (depth, details) = (depth[at.clone()].as_chunks::<4>().0, details[at].as_chunks::<4>().0);
                        let (flush, tired, lines, suit, toned) = (&flush, &tired, &lines, &suit, &toned);
                        let mut work = move || {
                            for (i, o) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                                let cloth = suit[look.depth(&depth[i]) as usize];
                                // The band and shorts are in the skins, and stay as they are.
                                let kept = suit[depth[i][2] as usize][3];
                                let d = &details[i];
                                for c3 in 0..3 {
                                    let x = ((a[i][c3] as u32 * k[0] + b[i][c3] as u32 * k[1] + c[i][c3] as u32 * k[2] + 128) >> 8).min(255);
                                    let mut t = toned[x as usize] as u32;
                                    if detailed {
                                        let left = (((lines[d[0] as usize] * flush[d[1] as usize][c3]) >> 12) * tired[d[2] as usize][c3]) >> 12;
                                        t = ((t * left) >> 12).min(255);
                                    }
                                    let t = t * (256 - kept) + x * kept;
                                    o[c3] = (((t >> 8) * (256 - cloth[3]) + cloth[c3] * cloth[3]) >> 8) as u8;
                                }
                            }
                        };
                        if *w < 256 { work() } else { s.spawn(work); }
                    }
                });
                spot(&mut out, *w, look, depth.as_chunks::<4>().0);
                (*w, *h, out)
            })
            .collect();
        Texture::of(levels)
    }
}

/// Lay the freckles and moles on a level of the skin, `w` texels wide.
fn spot(px: &mut [u8], w: u32, look: &Look, depth: &[[u8; 4]]) {
    if (look.freckles.0 <= 0.0 && look.moles <= 0.0) || w < 64 {
        return;
    }
    let k = w as f32 / 2048.0;
    for s in SPOTS.as_chunks::<8>().0 {
        let short = |i: usize| u16::from_le_bytes([s[i], s[i + 1]]) as f32 / 16.0 * k;
        let (x, y, r, rank, shade) = (short(1), short(3), s[5] as f32 / 32.0 * k, s[6] as f32 / 255.0, s[7] as f32 / 255.0);
        let (many, dark, left) = if s[0] == 0 { (look.freckles.0, 0.4 + 0.6 * look.freckles.1, [0.66, 0.47, 0.33]) } else { (look.moles, 1.0, [0.38, 0.26, 0.22]) };
        // It comes in softly as the slider passes it.
        let here = ((many * 1.1 - rank) / 0.1).clamp(0.0, 1.0) * shade * dark;
        if here <= 0.0 {
            continue;
        }
        // Under a texel wide, it is fainter instead of smaller.
        let (wide, faint) = (r.max(0.6), (r / 0.6).min(1.0).powi(2));
        let reach = wide + 0.7;
        for ty in (y - reach).max(0.0) as u32..=((y + reach) as u32).min(w - 1) {
            for tx in (x - reach).max(0.0) as u32..=((x + reach) as u32).min(w - 1) {
                let far = ((tx as f32 + 0.5 - x).powi(2) + (ty as f32 + 0.5 - y).powi(2)).sqrt();
                let a = ((wide + 0.7 - far) / 1.4).clamp(0.0, 1.0) * here * faint;
                let at = (ty * w + tx) as usize;
                if look.depth(&depth[at]).max(depth[at][2]) > 8 {
                    continue;
                }
                let at = at * 4;
                for c in 0..3 {
                    px[at + c] = (px[at + c] as f32 * (1.0 - a * (1.0 - left[c]))) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every detail only darkens skin, more of it darkens more places, and the suit stays.
    #[test]
    fn details_are_laid_on_the_skin_and_never_on_the_suit() {
        let skins = Skins::read();
        let d = Settings::default();
        let of = |s: Settings| skins.mix(&Look::of(&s, [false; 2])).levels[0].2.clone();
        let plain = of(d);
        let suit = &skins.suit[0].2;
        let mut before = 0;
        for at in [0.3, 0.6, 1.0] {
            let px = of(d.with("freckles", at));
            assert!(px.iter().zip(&plain).all(|(a, b)| a <= b));
            let n = px.iter().zip(&plain).filter(|(a, b)| a < b).count();
            assert!(n > before + 1000, "{at}: {n} after {before}");
            before = n;
        }
        for (id, at) in [("wrinkles", 1.0), ("freckles", 1.0), ("moles", 1.0), ("blush", 1.0), ("tired", 1.0)] {
            let px = of(d.with(id, at));
            assert!(px != plain, "{id}");
            let on_suit = px.iter().zip(&plain).enumerate().map(|(i, p)| (p, &suit.as_chunks::<4>().0[i / 4])).filter(|((a, b), s)| s[3] > 40 && a.abs_diff(**b) > 0).count();
            assert_eq!(on_suit, 0, "{id}");
        }
    }

    #[test]
    fn lines_come_with_age_and_the_slider_moves_them() {
        let at = |age: f32, w: f32| Settings::default().with("age", age).with("wrinkles", w).lined();
        assert_eq!((at(25.0, 0.0), at(80.0, 0.0), at(25.0, 1.0), at(90.0, -1.0)), (0.0, 1.0, 1.0, 0.0));
        assert!(at(50.0, 0.0) > 0.2 && at(50.0, 0.0) < at(65.0, 0.0));
    }
}
