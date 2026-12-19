//! `cargo run -p wundur-render --features gpu --release --example gpu_compare -- <model.glb> [out-dir]`:
//! draws a model on the GPU and the CPU at a tab's size, times both, and saves the two frames.

use wundur_render::view::{CpuRenderer, FrameRenderer, FrameSpec, Orbit};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = std::path::PathBuf::from(&args[1]);
    let out = std::path::PathBuf::from(args.get(2).map(String::as_str).unwrap_or("/tmp"));
    let model = wundur_render::gltf::load(&path).expect("model");
    let scene = wundur_render::pose::pose(&model, None);
    let (w, h) = (1200, 900);
    let cam = Orbit::fit(&scene, 35.0, 12.0, w as f32 / h as f32).camera();
    let spec = FrameSpec { width: w, height: h, look: wundur_render::Look { dark: false, floor: true, ..Default::default() }, best: false };
    let mut gpu = wundur_render::gpu::GpuRenderer::default();
    println!("renderer: {}", if gpu.start() { "GPU" } else { "no GPU (CPU fallback)" });
    let t = std::time::Instant::now();
    let first = gpu.render(&model, &scene, &cam, &spec);
    println!("GPU first frame (uploads textures): {:?}", t.elapsed());
    let n = 30;
    let t = std::time::Instant::now();
    for _ in 0..n {
        gpu.render(&model, &scene, &cam, &spec);
    }
    println!("GPU frame: {:?} ({} triangles, {}x{})", t.elapsed() / n, scene.tris.len(), w, h);
    let t = std::time::Instant::now();
    let cpu = CpuRenderer.render(&model, &scene, &cam, &spec);
    println!("CPU frame: {:?}", t.elapsed());
    first.save(out.join("gpu.png")).unwrap();
    cpu.save(out.join("cpu.png")).unwrap();
    println!("saved {} and {}", out.join("gpu.png").display(), out.join("cpu.png").display());
}
