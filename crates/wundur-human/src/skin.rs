//! The skin: MakeHuman's three (one per heritage) mixed by the settings' shares and made
//! lighter or darker. They share one layout, and have the same suit painted on, which the
//! tone leaves alone.

use wundur_render::gltf::Texture;

/// In the settings' order.
static SKINS: [&[u8]; 3] = [include_bytes!("../data/skin-african.jpg"), include_bytes!("../data/skin-asian.jpg"), include_bytes!("../data/skin-caucasian.jpg")];
/// White where the suit is.
static SUIT: &[u8] = include_bytes!("../data/suit.png");

type Levels = Vec<(u32, u32, Vec<u8>)>;

pub struct Skins {
    /// Each skin at every size, RGBA (nothing in A).
    skins: [Levels; 3],
    suit: Levels,
}

impl Skins {
    pub fn read() -> Skins {
        let read = |b: &'static [u8]| Texture::new(image::load_from_memory(b).expect("a packed skin").to_rgba8()).levels;
        std::thread::scope(|s| {
            let suit = s.spawn(|| read(SUIT));
            let skins = SKINS.map(|b| s.spawn(move || read(b)));
            Skins { skins: skins.map(|t| t.join().unwrap()), suit: suit.join().unwrap() }
        })
    }

    /// The skin for these shares, darker for a `tone` under one and lighter over it.
    pub fn mix(&self, shares: [f32; 3], tone: f32) -> Texture {
        let k = shares.map(|x| (x * 256.0).round() as u32);
        let toned: [u8; 256] = std::array::from_fn(|i| {
            let x = i as f32 / 255.0;
            let y = if tone < 1.0 { x * tone } else { 1.0 - (1.0 - x).powf(1.0 + (tone - 1.0) * 2.5) };
            (y * 255.0).round() as u8
        });
        let levels = (0..self.suit.len())
            .map(|l| {
                let (w, h, suit) = &self.suit[l];
                let from = [0, 1, 2].map(|i| &self.skins[i][l].2);
                let mut out = vec![255u8; suit.len()];
                let run = (out.len() / 8 / 4 * 4).max(4096);
                std::thread::scope(|s| {
                    for (n, out) in out.chunks_mut(run).enumerate() {
                        let at = n * run..n * run + out.len();
                        let ([a, b, c], suit) = (from.map(|f| &f[at.clone()]), &suit[at.clone()]);
                        let mut work = move || {
                            for (i, o) in out.iter_mut().enumerate().filter(|(i, _)| i % 4 != 3) {
                                let x = ((a[i] as u32 * k[0] + b[i] as u32 * k[1] + c[i] as u32 * k[2] + 128) >> 8).min(255);
                                let (t, cloth) = (toned[x as usize] as u32, suit[i] as u32);
                                *o = ((t * (255 - cloth) + x * cloth + 127) / 255) as u8;
                            }
                        };
                        if *w < 256 { work() } else { s.spawn(work); }
                    }
                });
                (*w, *h, out)
            })
            .collect();
        Texture::of(levels)
    }
}
