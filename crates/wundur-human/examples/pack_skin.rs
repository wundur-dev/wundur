//! `cargo run -p wundur-human --release --example pack_skin -- <skins dir> <out dir>`: makes
//! `skin-lines.jpg`, `skin-flush.png` and `skin-spots.bin` (read by `src/skin.rs`) from
//! MakeHuman's CC0 skins and the packed body.

use std::path::Path;

use image::imageops::{FilterType, resize};
use wundur_human::data::Body;
use wundur_render::glam::{Vec2, Vec3};

const N: usize = 2048;

/// A fixed sequence, so packing twice gives the same file.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A soft round patch: one at `c`, fading over `size`.
fn patch(p: Vec3, c: Vec3, size: Vec3) -> f32 {
    (-((p - c) / size).length_squared()).exp()
}

fn open(dir: &Path, name: &str) -> image::RgbImage {
    let path = dir.join(name);
    let about = path.parent().unwrap();
    let says = std::fs::read_dir(about).unwrap().flatten().find(|f| f.path().extension().is_some_and(|e| e == "mhmat")).expect("its .mhmat");
    assert!(std::fs::read_to_string(says.path()).unwrap().contains("explicitly released as CC0"), "{name}");
    image::open(&path).expect("skin").resize_exact(N as u32, N as u32, FilterType::Lanczos3).to_rgb8()
}

/// How much darker or lighter each texel is than the skin around it (a logarithm).
fn detail(img: &image::RgbImage) -> Vec<f32> {
    let log = image::ImageBuffer::<image::Luma<f32>, Vec<f32>>::from_fn(N as u32, N as u32, |x, y| {
        let p = img.get_pixel(x, y).0.map(|c| c as f32);
        image::Luma([(0.3 * p[0] + 0.6 * p[1] + 0.1 * p[2]).max(4.0).ln()])
    });
    let n = N as u32;
    let around = resize(&resize(&log, n / 24, n / 24, FilterType::Triangle), n, n, FilterType::CatmullRom);
    log.iter().zip(around.iter()).map(|(a, b)| a - b).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (skins, out) = (Path::new(&args[1]), Path::new(&args[2]));
    let body = Body::get();
    let part = |i: usize| &body.indices[body.parts[i].start..body.parts[i].start + body.parts[i].len];
    let at = |v: u32| body.base[body.verts[v as usize] as usize];
    // The left eye's middle: the face is measured from it. Decimetres.
    let eyes: Vec<Vec3> = part(1).iter().map(|v| at(*v)).filter(|p| p.x > 0.0).collect();
    let eye = eyes.iter().sum::<Vec3>() / eyes.len() as f32;
    println!("eye at {eye}");

    // Where each texel is on the body.
    let mut places: Vec<Option<Vec3>> = vec![None; N * N];
    let mut tris: Vec<([Vec3; 3], [Vec2; 3], Vec3)> = vec![];
    for t in part(0).as_chunks::<3>().0 {
        let (p, uv) = (t.map(at), t.map(|v| body.uv[v as usize] * N as f32));
        let face = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        tris.push((p, uv, face));
        let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let (lo, hi) = (uv[0].min(uv[1]).min(uv[2]).max(Vec2::ZERO), uv[0].max(uv[1]).max(uv[2]));
        for y in lo.y as usize..=(hi.y as usize).min(N - 1) {
            for x in lo.x as usize..=(hi.x as usize).min(N - 1) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w = [0, 1, 2].map(|k| (uv[(k + 1) % 3] - q).perp_dot(uv[(k + 2) % 3] - q) / area);
                if w.iter().all(|w| *w > -0.02) {
                    places[y * N + x] = Some(p[0] * w[0] + p[1] * w[1] + p[2] * w[2]);
                }
            }
        }
    }

    // What the old skins have that the young ones of the same face don't: lines.
    let pairs = [
        ("young_asian_female/young_lightskinned_female_diffuse3.png", "old_asian_female/old_lightskinned_female_diffuse2.png"),
        ("young_caucasian_female/young_lightskinned_female_diffuse.png", "old_caucasian_female/old_lightskinned_female_diffuse.png"),
    ];
    let mut lines = vec![0f32; N * N];
    for (young, old) in pairs {
        let (young, old) = (detail(&open(skins, young)), detail(&open(skins, old)));
        lines.iter_mut().zip(old.iter().zip(&young)).for_each(|(l, (o, y))| *l += (o - y) / pairs.len() as f32);
    }
    let grey = image::GrayImage::from_fn(N as u32, N as u32, |x, y| {
        let i = y as usize * N + x as usize;
        let keep = places[i].map_or(0.0, |p| {
            // Not the stubble on the scalp, which the old skins have more of.
            let scalp = (p.y > eye.y - 0.7) as u8 as f32 * smooth(eye.y + 0.5, eye.y + 0.75, p.y).max(1.0 - smooth(eye.z - 1.0, eye.z - 0.75, p.z));
            1.0 - scalp
        });
        image::Luma([(128.0 + (lines[i] * keep).clamp(-0.6, 0.12) * 200.0).round() as u8])
    });
    let mut jpg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 86).encode_image(&grey).unwrap();
    println!("lines: {} bytes", jpg.len());
    std::fs::write(out.join("skin-lines.jpg"), jpg).unwrap();

    // Red: where the cheeks flush. Green: where eyes look tired.
    let small = N / 4;
    let flush = image::RgbImage::from_fn(small as u32, small as u32, |x, y| {
        let found = (0..16).find_map(|k| places[(y as usize * 4 + k / 4) * N + x as usize * 4 + k % 4]);
        let Some(p) = found.filter(|p| p.y > eye.y - 1.5 && p.z > eye.z - 0.9) else { return image::Rgb([0; 3]) };
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let cheek = patch(q, eye + Vec3::new(0.12, -0.36, 0.0), Vec3::new(0.29, 0.23, 0.6));
        let nose = patch(q, Vec3::new(0.0, eye.y - 0.38, eye.z + 0.35), Vec3::new(0.12, 0.12, 0.25));
        let under = patch(q, eye + Vec3::new(-0.03, -0.135, 0.1), Vec3::new(0.17, 0.07, 0.4));
        let lid = patch(q, eye + Vec3::new(0.0, 0.07, 0.1), Vec3::new(0.18, 0.08, 0.4));
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        image::Rgb([byte(cheek + 0.35 * nose), byte(under + 0.45 * lid), 0])
    });
    flush.save(out.join("skin-flush.png")).unwrap();

    // Spots, each with a rank: a slider shows those ranked under it, so moving it adds to
    // what is there. Kind, x, y (texels), radius (32nds of a texel), rank, shade.
    let plain = open(skins, pairs[1].0);
    let suit = image::open(out.join("suit.png")).expect("suit.png").to_rgba8();
    let mut dice = Dice(0x02f6_e2b1);
    let mut spots: Vec<(u8, Vec2, f32, f32, f32)> = vec![];
    // Per square centimetre with the slider at its end.
    let freckled = |p: Vec3, out: Vec3| -> f32 {
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        if p.y > eye.y - 1.3 && p.z > eye.z - 1.3 && p.y < eye.y + 0.75 {
            let front = smooth(-0.1, 0.5, out.z);
            let cheeks = patch(q, eye + Vec3::new(0.0, -0.3, 0.0), Vec3::new(0.33, 0.2, 0.7)).max(patch(q, Vec3::new(0.0, eye.y - 0.22, eye.z + 0.3), Vec3::new(0.2, 0.22, 0.6)));
            let brow = patch(q, Vec3::new(0.0, eye.y + 0.45, eye.z), Vec3::new(0.5, 0.25, 0.9));
            front * (20.0 * cheeks + 4.0 * brow + 0.8)
        } else if p.y > eye.y - 1.3 {
            0.0
        } else if p.x.abs() > 1.8 {
            // The arms: their tops, not the palms.
            2.2 * smooth(-0.3, 0.6, out.y)
        } else {
            // The shoulders and what shows above a neckline.
            0.4 + 2.0 * smooth(0.2, 0.8, out.y) * smooth(3.5, 4.5, p.y)
        }
    };
    let clear = |t: Vec2| {
        let (x, y) = ((t.x as u32).min(N as u32 - 1), (t.y as u32).min(N as u32 - 1));
        let [r, g, _] = plain.get_pixel(x, y).0.map(|c| c as i32);
        // Lips and the inside of the mouth are red, lashes and nostrils dark.
        suit.get_pixel(x, y)[2] == 0 && r - g < 62 && r > 150
    };
    for (p, uv, face) in &tris {
        let cm2 = (p[1] - p[0]).cross(p[2] - p[0]).length() / 2.0 * 100.0;
        let scale = ((uv[1] - uv[0]).perp_dot(uv[2] - uv[0]).abs() / 2.0 / (cm2 / 100.0).max(1e-9)).sqrt() / 100.0;
        let mut put = |kind: u8, per_cm2: f32, mm: (f32, f32), dice: &mut Dice| {
            let want = per_cm2 * cm2;
            for _ in 0..want as usize + (dice.roll() < want.fract()) as usize {
                let (mut a, mut b) = (dice.roll(), dice.roll());
                if a + b > 1.0 {
                    (a, b) = (1.0 - a, 1.0 - b);
                }
                let at = p[0] + (p[1] - p[0]) * a + (p[2] - p[0]) * b;
                let t = uv[0] + (uv[1] - uv[0]) * a + (uv[2] - uv[0]) * b;
                let (size, shade, rank) = (dice.roll(), dice.roll(), dice.roll());
                let near_eye = Vec2::new(at.x.abs() - eye.x, at.y - eye.y).length() < 0.15 && at.z > 0.0;
                if clear(t) && !near_eye && per_cm2 > 0.0 {
                    spots.push((kind, t, (mm.0 + (mm.1 - mm.0) * size * size * size) * scale, rank, 0.3 + 0.7 * shade));
                }
            }
        };
        let mid = (p[0] + p[1] + p[2]) / 3.0;
        put(0, freckled(mid, *face), (0.2, 0.8), &mut dice);
        let head = mid.y > eye.y - 1.3;
        let moles = if head && (mid.z < eye.z - 0.9 || mid.y > eye.y + 0.6) { 0.0 } else if head { 0.03 } else { 0.006 };
        put(1, moles, (0.6, 1.5), &mut dice);
    }
    let mut raw = vec![];
    for (kind, at, r, rank, shade) in &spots {
        raw.push(*kind);
        raw.extend(((at.x * 16.0) as u16).to_le_bytes());
        raw.extend(((at.y * 16.0) as u16).to_le_bytes());
        raw.extend([(r * 32.0).clamp(1.0, 255.0) as u8, (rank * 255.0) as u8, (shade * 255.0) as u8]);
    }
    println!("{} freckles, {} moles", spots.iter().filter(|s| s.0 == 0).count(), spots.iter().filter(|s| s.0 == 1).count());
    std::fs::write(out.join("skin-spots.bin"), raw).unwrap();
}
