//! `cargo run -p wundur-human --release --example check -- <out dir> [clips.glb] [oracle.json]`:
//! times a frame, draws the body at its extremes and in clips, and compares the blended mesh
//! with one Blender and MPFB made from the same settings.

use std::path::{Path, PathBuf};
use std::time::Instant;

use wundur_human::body::{Macro, blend, macro_targets};
use wundur_human::data::Body;
use wundur_human::{Clips, Human, Settings};
use wundur_render::Look;
use wundur_render::glam::Vec3;
use wundur_render::gpu::GpuRenderer;
use wundur_render::pose::Scene;
use wundur_render::view::{FrameRenderer, FrameSpec, Orbit};

const CELL: (u32, u32) = (420, 560);

struct Sheet {
    r: GpuRenderer,
    cells: Vec<image::RgbaImage>,
}

impl Sheet {
    fn add(&mut self, h: &Human, s: &Scene, orbit: Orbit) {
        self.cells.push(self.r.render(&h.model, s, &orbit.camera(), &FrameSpec { width: CELL.0, height: CELL.1, look: Look { floor: true, ..Default::default() }, best: true }));
    }
    fn save(&mut self, cols: u32, path: PathBuf) {
        let rows = (self.cells.len() as u32).div_ceil(cols);
        let mut out = image::RgbaImage::new(cols * CELL.0, rows * CELL.1);
        for (i, c) in self.cells.drain(..).enumerate() {
            image::imageops::replace(&mut out, &c, (i as u32 % cols * CELL.0) as i64, (i as u32 / cols * CELL.1) as i64);
        }
        out.save(&path).unwrap();
        println!("{}", path.display());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = Path::new(&args[1]);
    let d = Settings::default();
    let t = Instant::now();
    let mut h = Human::new(d);
    println!("start: {:?}; {} triangles", t.elapsed(), h.triangles());
    let aspect = CELL.0 as f32 / CELL.1 as f32;
    let mut sheet = Sheet { r: GpuRenderer::default(), cells: vec![] };
    let body = |s: &Scene, yaw| Orbit::fit(s, yaw, 5.0, aspect);

    for yaw in [0.0, 35.0, 90.0, 180.0] {
        let s = h.pose(None);
        sheet.add(&h, &s, body(&s, yaw));
    }
    let face = h.pose(None);
    for yaw in [0.0, 40.0] {
        sheet.add(&h, &face, Orbit { yaw, pitch: 3.0, distance: 0.8, target: Vec3::new(0.0, face.max.y - 0.12, 0.03) });
    }
    sheet.save(6, out.join("base.png"));
    for s in [
        Settings { age: 90.0, ..d },
        Settings { weight: 0.0, ..d },
        Settings { weight: 1.0, ..d },
        Settings { muscle: 0.0, ..d },
        Settings { muscle: 1.0, ..d },
        Settings { waist: -1.0, ..d },
        Settings { waist: 1.0, ..d },
        Settings { head: -1.0, ..d },
        Settings { head: 1.0, ..d },
        Settings { weight: 0.0, muscle: 0.0, waist: -1.0, head: 1.0, ..d },
        Settings { weight: 1.0, muscle: 1.0, waist: 1.0, head: -1.0, ..d },
        Settings { weight: 0.0, muscle: 1.0, waist: -1.0, head: 1.0, age: 90.0 },
    ] {
        h.set(s);
        let s = h.pose(None);
        sheet.add(&h, &s, body(&s, 20.0));
    }
    sheet.save(6, out.join("extremes.png"));

    if let Some(path) = args.get(2) {
        h.set(d);
        let clips = Clips::load(Path::new(path)).expect("clips");
        let list = clips.list();
        for (n, gap) in clips.rest_gaps(&h).iter().filter(|g| !g.0.contains("Right")) {
            println!("rest gap {n}: {gap:.0} deg");
        }
        let find = |name: &str| list.iter().position(|c| c.0 == name).unwrap_or(0);
        let shapes = [d, Settings { weight: 1.0, age: 70.0, ..d }];
        for s in shapes {
            h.set(s);
            for (name, at) in [("Walk", 0.2), ("Walk", 0.7), ("Crouching", 0.5), ("Jab", 0.4), ("Hook", 0.5), ("SittingIdle", 0.5)] {
                let i = find(name);
                let p = h.pose(Some((&clips, i, list[i].1 * at)));
                sheet.add(&h, &p, body(&p, 40.0));
            }
        }
        sheet.save(6, out.join("clips.png"));
        h.set(d);
        for (name, at, joint, yaw) in [
            ("Jab", 0.1, "LeftForeArm", 60.0),
            ("Crouching", 0.5, "LeftForeArm", 60.0),
            ("Jab", 0.4, "LeftHand", 60.0),
            ("Texting", 0.5, "LeftHand", 30.0),
            ("SittingIdle", 0.5, "LeftUpLeg", 60.0),
            ("Crouching", 0.5, "LeftUpLeg", 60.0),
        ] {
            let i = find(name);
            let p = h.pose(Some((&clips, i, list[i].1 * at)));
            let j = h.joint(&format!("mixamorig:{joint}")).unwrap();
            sheet.add(&h, &p, Orbit { yaw, pitch: 10.0, distance: 0.9, target: p.world[j + 1].w_axis.truncate() });
        }
        sheet.save(6, out.join("joints.png"));
        // A slider dragged while a clip plays, at a Retina tab's size.
        let spec = FrameSpec { width: 1800, height: 1600, look: Look { floor: true, ..Default::default() }, best: false };
        let (i, mut t3, mut worst) = (find("Walk"), [0.0f64; 3], 0.0f64);
        let n = 200;
        for k in 0..n {
            let u = k as f32 / n as f32;
            let t = Instant::now();
            h.set(Settings { age: 18.0 + 70.0 * u, weight: u, muscle: 1.0 - u, waist: u - 0.5, head: 0.5 - u });
            let a = t.elapsed().as_secs_f64();
            let p = h.pose(Some((&clips, i, list[i].1 * u)));
            let b = t.elapsed().as_secs_f64();
            sheet.r.render(&h.model, &p, &Orbit { yaw: 30.0, pitch: 5.0, distance: 4.0, target: Vec3::Y }.camera(), &spec);
            let c = t.elapsed().as_secs_f64();
            if k > 0 {
                [a, b - a, c - b].iter().zip(&mut t3).for_each(|(x, t)| *t += x * 1000.0 / (n - 1) as f64);
                worst = worst.max(c * 1000.0);
            }
        }
        println!("per frame at 1800x1600: shape {:.2} ms, pose {:.2} ms, draw {:.2} ms; worst whole frame {worst:.2} ms ({})", t3[0], t3[1], t3[2], sheet.r.name());
    }
    if let Some(path) = args.get(3) {
        let cases: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        for c in cases.as_array().unwrap() {
            let f = |k: &str| c[k].as_f64().unwrap() as f32;
            let mut t = macro_targets(&Macro { gender: f("gender"), age: f("age"), muscle: f("muscle"), weight: f("weight") });
            t.extend(c["details"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap() as f32)));
            let ours = blend(Body::get(), &t);
            let theirs = c["pos"].as_array().unwrap();
            assert_eq!(ours.len(), theirs.len());
            let off: Vec<f32> = ours
                .iter()
                .zip(theirs)
                .map(|(a, b)| {
                    let b: Vec<f32> = b.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect();
                    (*a * 0.1 - Vec3::new(b[0], b[2], -b[1])).length() * 1000.0
                })
                .collect();
            println!("against Blender: mean {:.3} mm, worst {:.3} mm", off.iter().sum::<f32>() / off.len() as f32, off.iter().fold(0.0f32, |a, b| a.max(*b)));
        }
    }
}
