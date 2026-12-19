//! `cargo run -p wundur-pose --example stances -- <figure.glb> <prop.glb> <out-dir>`: the preset
//! stances (Slung, Ready, Aiming) on a figure holding a prop, each drawn front and three-quarter,
//! and the pose file written beside them.

use wundur_pose::{Figure, PoseDoc, PropDoc};
use wundur_render::view::{FrameRenderer, FrameSpec, Orbit};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fig, prop, out) = (std::path::Path::new(&a[1]), std::path::Path::new(&a[2]), std::path::PathBuf::from(&a[3]));
    std::fs::create_dir_all(&out).unwrap();
    let model = wundur_render::gltf::load(fig).unwrap();
    let pm = wundur_render::gltf::load(prop).unwrap();
    let f = Figure::build(model, [("rifle", &pm, None)].into_iter()).unwrap();
    for l in &f.limbs {
        println!("limb {} {:?} right={} reach {:.3} hand {:?}", l.id, l.kind, l.right, l.reach(), l.b);
    }
    let p = &f.props[0];
    println!("prop {} axis {:?} side {:?} points {:?}", p.name, p.axis, p.side, p.points);
    let mut doc = PoseDoc::new(&fig.file_name().unwrap().to_string_lossy());
    doc.props.push(PropDoc { name: "rifle".into(), model: prop.file_name().unwrap().to_string_lossy().into(), node: None });
    f.default_holds(&mut doc, 0);
    doc.stances = f.presets(&doc, 0);
    let mut r = wundur_render::gpu::GpuRenderer::default();
    r.start();
    let (w, h) = (360, 480);
    let mut sheet = image::RgbaImage::new(w * 2, h * doc.stances.len() as u32);
    for (si, s) in doc.stances.iter().enumerate() {
        let posed = f.pose(&doc, s);
        for st in &posed.limbs {
            if let Some(t) = st.target {
                println!("{}: target {:?} hand {:?} reached {}", s.name, t, st.hand, st.reached);
            }
        }
        let scene = wundur_render::pose::pose_with(&f.model, None, &posed.set);
        for (vi, yaw) in [0.0f32, 35.0].iter().enumerate() {
            let cam = Orbit::fit(&scene, *yaw, 8.0, w as f32 / h as f32).camera();
            let img = r.render(&f.model, &scene, &cam, &FrameSpec { width: w, height: h, look: wundur_render::Look { dark: false, floor: true, ..Default::default() }, best: true });
            image::imageops::overlay(&mut sheet, &img, (vi as u32 * w) as i64, (si as u32 * h) as i64);
        }
    }
    sheet.save(out.join("stances.png")).unwrap();
    doc.write(&out.join("trooper.pose.json")).unwrap();
    println!("wrote {}", out.join("stances.png").display());
}
