//! `cargo run -p wundur-human --release --example pack_fabric -- <textures dir> <out dir>`: makes
//! `fabric-*.jpg` (read by `src/fabric.rs`) from Poly Haven's scans of cloth. All of Poly Haven is
//! CC0 (https://polyhaven.com/license). In the directory, the 1K JPGs of each scan below:
//! `<name>_diff_1k.jpg`, `<name>_nor_gl_1k.jpg` and `<name>_rough_1k.jpg` (the leather's colour is
//! its `coll2`).
//!
//! Each is four grey pictures one under the other, all of which tile: how much lighter it is than
//! the cloth around it, its normals across and up, and how much rougher it is than the whole.

use std::path::Path;

use image::imageops::{FilterType, blur, resize};

const N: u32 = 1024;
/// What we call it, and the scan.
const FROM: [(&str, &str); 6] = [("cotton", "cotton_jersey"), ("denim", "denim_fabric_03"), ("knit", "knitted_fleece"), ("leather", "leather_red_02"), ("canvas", "rough_linen"), ("shell", "terlenka")];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, from, to] = &a[..] else { panic!("pack_fabric <textures dir> <out dir>") };
    for (id, scan) in FROM {
        let open = |map: &str| image::open(Path::new(from).join(format!("{scan}_{map}_1k.jpg"))).expect("a scan").resize_exact(N, N, FilterType::Lanczos3);
        let mut out = image::GrayImage::new(N, N * 4);
        // Its own light and dark patches would be seen again and again: only the weave is kept.
        let weave = |img: image::GrayImage| -> Vec<f32> {
            // Round the edges, so that it still tiles.
            let wide = image::GrayImage::from_fn(N * 2, N * 2, |x, y| *img.get_pixel((x + N / 2) % N, (y + N / 2) % N));
            let small = resize(&wide, N / 8, N / 8, FilterType::Triangle);
            let around = resize(&blur(&small, 2.5), N * 2, N * 2, FilterType::CatmullRom);
            (0..N * N).map(|i| { let (x, y) = (i % N, i / N); (img.get_pixel(x, y)[0] as f32).max(1.0) / (around.get_pixel(x + N / 2, y + N / 2)[0] as f32).max(1.0) - 1.0 }).collect()
        };
        let byte = |v: f32| (128.0 + v * 127.0).round().clamp(0.0, 255.0) as u8;
        let normal = open("nor_gl").into_rgb8();
        let mean = |c: usize| normal.pixels().map(|p| p[c] as f32).sum::<f32>() / (N * N) as f32;
        let (mx, my) = (mean(0), mean(1));
        let light = weave(open("diff").into_luma8());
        let rough = weave(open("rough").into_luma8());
        let sd = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        println!("{id}: light {:.3}, rough {:.3}, normal {:.3}", sd(&light), sd(&rough), sd(&normal.pixels().map(|p| (p[0] as f32 - mx) / 127.5).collect::<Vec<_>>()));
        for i in 0..N * N {
            let (x, y) = (i % N, i / N);
            let n = normal.get_pixel(x, y);
            out.put_pixel(x, y, image::Luma([byte(light[i as usize])]));
            out.put_pixel(x, y + N, image::Luma([byte((n[0] as f32 - mx) / 127.5)]));
            out.put_pixel(x, y + 2 * N, image::Luma([byte((n[1] as f32 - my) / 127.5)]));
            out.put_pixel(x, y + 3 * N, image::Luma([byte(rough[i as usize])]));
        }
        let path = Path::new(to).join(format!("fabric-{id}.jpg"));
        let file = std::fs::File::create(&path).expect("to write there");
        image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 82).encode_image(&out).unwrap();
        println!("  {} KB", std::fs::metadata(&path).unwrap().len() / 1024);
    }
}
