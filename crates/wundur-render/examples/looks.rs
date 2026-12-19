//! `cargo run -p wundur-render --release --example looks -- <model.glb> [out.png]`: one sheet
//! of a model under every shading (top row, studio light) and every light (bottom row,
//! material shading), to tune the model viewer's looks.

use image::RgbaImage;
use wundur_render::view::{CpuRenderer, FrameRenderer, FrameSpec, Orbit};
use wundur_render::{Look, Rig, Shading};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model = wundur_render::gltf::load(std::path::Path::new(&args[1])).expect("model");
    let out = args.get(2).map(String::as_str).unwrap_or("/tmp/wundur-looks.png");
    let scene = wundur_render::pose::pose(&model, None);
    let (w, h) = (360u32, 420u32);
    let cam = Orbit::fit(&scene, 35.0, 12.0, w as f32 / h as f32).camera();
    let rows: [Vec<Look>; 2] = [
        Shading::ALL.into_iter().map(|shading| Look { floor: true, shading, ..Default::default() }).collect(),
        Rig::ALL.into_iter().map(|light| Look { floor: true, dark: light == Rig::Night, light, ..Default::default() }).collect(),
    ];
    let mut sheet = RgbaImage::new(w * 4, h * 2);
    for (r, row) in rows.iter().enumerate() {
        for (c, look) in row.iter().enumerate() {
            let img = CpuRenderer.render(&model, &scene, &cam, &FrameSpec { width: w, height: h, look: *look, best: true });
            image::imageops::overlay(&mut sheet, &img, (c as u32 * w) as i64, (r as u32 * h) as i64);
        }
    }
    sheet.save(out).unwrap();
    println!("{out}");
}
