//! `cargo run -p wundur-human --release --example check -- <out dir> [clips.glb] [oracle.json]`:
//! times a frame, draws the body at its extremes and in clips, and compares the blended mesh
//! with one Blender and MPFB made from the same settings. `<out dir> clothes <clips.glb>` draws
//! only the clothes: each from the front and back, on a heavy body, and walking.

use std::path::{Path, PathBuf};
use std::time::Instant;

use wundur_human::body::{asked, blend, limited};
use wundur_human::data::Body;
use wundur_human::wear::items;
use wundur_human::{Color, Clips, Human, SLIDERS, Settings, Wear};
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
    fn add(&mut self, h: &mut Human, s: &Scene, orbit: Orbit) {
        h.paint();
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

fn clothes(out: &Path, clips: &Clips) {
    let d = Settings::default();
    let (w, h) = (240, 320);
    let (mut r, mut human) = (GpuRenderer::default(), Human::new(d));
    let walk = clips.list().iter().position(|c| c.0 == "Walk").unwrap_or(0);
    for slot in ["top", "bottom", "whole", "shoes"] {
        let all: Vec<_> = items().iter().filter(|i| i.slot == slot).collect();
        for (n, some) in all.chunks(8).enumerate() {
            let mut sheet = image::RgbaImage::new(w * 8, h * 4);
            for (k, i) in some.iter().enumerate() {
                human.dress(&Wear::default().with(slot, &i.id));
                for (c, (set, yaw, clip)) in [(d, 20.0, None), (d, 200.0, None), (d.with("weight", 1.0), 30.0, None), (d, 40.0, Some((clips, walk, 0.25)))].into_iter().enumerate() {
                    human.set(set);
                    human.paint();
                    let s = human.pose(clip);
                    let o = Orbit::fit(&s, yaw, 5.0, w as f32 / h as f32);
                    let o = match slot {
                        "shoes" => Orbit { distance: 1.6, pitch: 12.0, target: Vec3::Y * 0.28, ..o },
                        "top" => Orbit { distance: 2.2, target: Vec3::new(o.target.x, s.max.y * 0.72, o.target.z), ..o },
                        _ => o,
                    };
                    let img = r.render(&human.model, &s, &o.camera(), &FrameSpec { width: w, height: h, look: Look { floor: true, ..Default::default() }, best: true });
                    image::imageops::replace(&mut sheet, &img, ((k as u32 % 2 * 4 + c as u32) * w) as i64, (k as u32 / 2 * h) as i64);
                }
            }
            let path = out.join(format!("{slot}-{n}.png"));
            sheet.save(&path).unwrap();
            println!("{}: {}", path.display(), some.iter().map(|i| i.id.as_str()).collect::<Vec<_>>().join(", "));
        }
    }
}

/// Tops with bottoms with shoes, every one of them at least once.
fn outfits(out: &Path, clips: &Clips) {
    let (w, h, d) = (240, 320, Settings::default());
    let (mut r, mut human) = (GpuRenderer::default(), Human::new(d));
    let walk = clips.list().iter().position(|c| c.0 == "Walk").unwrap_or(0);
    let of = |slot: &str| items().iter().filter(|i| i.slot == slot).map(|i| i.id.as_str()).collect::<Vec<_>>();
    let (tops, bottoms, shoes) = (of("top"), of("bottom"), of("shoes"));
    let mut sheet = image::RgbaImage::new(w * 8, h * 4);
    for k in 0..32 {
        let wear = Wear::default().with("top", tops[k * 5 % tops.len()]).with("bottom", bottoms[k % bottoms.len()]).with("shoes", shoes[k * 11 % shoes.len()]);
        human.dress(&wear);
        human.set(if k % 3 == 1 { d.with("weight", 0.95) } else { d });
        human.paint();
        let s = human.pose((k % 2 == 1).then_some((clips, walk, 0.25)));
        let img = r.render(&human.model, &s, &Orbit::fit(&s, 25.0, 5.0, w as f32 / h as f32).camera(), &FrameSpec { width: w, height: h, look: Look { floor: true, ..Default::default() }, best: true });
        image::imageops::replace(&mut sheet, &img, (k as u32 % 8 * w) as i64, (k as u32 / 8 * h) as i64);
    }
    sheet.save(out.join("outfits.png")).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = Path::new(&args[1]);
    if args.get(2).is_some_and(|a| a == "clothes") {
        let clips = Clips::load(Path::new(&args[3])).expect("clips");
        outfits(out, &clips);
        return clothes(out, &clips);
    }
    let d = Settings::default();
    let t = Instant::now();
    let mut h = Human::new(d);
    println!("start: {:?}; {} triangles", t.elapsed(), h.triangles());
    let aspect = CELL.0 as f32 / CELL.1 as f32;
    let mut sheet = Sheet { r: GpuRenderer::default(), cells: vec![] };
    let body = |s: &Scene, yaw| Orbit::fit(s, yaw, 5.0, aspect);

    for yaw in [0.0, 35.0, 90.0, 180.0] {
        let s = h.pose(None);
        sheet.add(&mut h, &s, body(&s, yaw));
    }
    let close = |s: &Scene, yaw| Orbit { yaw, pitch: 3.0, distance: 0.8, target: Vec3::new(0.0, s.max.y - 0.12, 0.03) };
    let face = h.pose(None);
    for yaw in [0.0, 40.0] {
        sheet.add(&mut h, &face, close(&face, yaw));
    }
    sheet.save(6, out.join("base.png"));
    // Everything there is to wear, on an average head.
    for (slot, name, color) in [("hair", "hair.png", None), ("hair", "hair-blond.png", Some("#c8a064")), ("brows", "brows.png", None), ("lashes", "lashes.png", None)] {
        for i in items().iter().filter(|i| i.slot == slot) {
            let mut wear = Wear::default().with(slot, &i.id);
            if let Some(c) = color.and_then(Color::parse) {
                wear.paint(slot, Some(c));
            }
            h.dress(&wear);
            let s = h.pose(None);
            for yaw in if slot == "hair" { [30.0, 160.0] } else { [0.0, 35.0] } {
                let o = close(&face, yaw);
                sheet.add(&mut h, &s, if slot == "hair" { o } else { Orbit { distance: 0.4, target: o.target + Vec3::Y * 0.01, ..o } });
            }
        }
        sheet.save(if slot == "hair" { 10 } else { 8 }, out.join(name));
    }
    h.dress(&Wear::default());
    // Skin details, close up: ages and heritages across, what is laid on down.
    let only = |id: &str| ["african", "asian", "caucasian"].iter().fold(d, |s, x| s.with(x, if *x == id { 1.0 } else { 0.0 }));
    let looks: [&[(&str, f32)]; 4] = [&[], &[("wrinkles", 1.0)], &[("freckles", 0.6), ("moles", 0.5)], &[("freckles", 1.0), ("freckle_shade", 1.0), ("blush", 1.0), ("tired", 1.0), ("moles", 1.0)]];
    for look in looks {
        for (base, age) in [("caucasian", 25.0), ("asian", 25.0), ("african", 25.0), ("caucasian", 60.0), ("caucasian", 85.0), ("african", 85.0)] {
            h.set(look.iter().fold(only(base).with("age", age), |s, (id, v)| s.with(id, *v)));
            let s = h.pose(None);
            let o = close(&s, 20.0);
            sheet.add(&mut h, &s, Orbit { distance: 0.5, ..o });
        }
    }
    sheet.save(6, out.join("skin.png"));
    h.set(d);
    // Each slider at its ends, by group: the body, or the face.
    let mut groups: Vec<&str> = SLIDERS.iter().map(|s| s.group).collect();
    groups.dedup();
    for (n, g) in groups.iter().enumerate() {
        for sl in SLIDERS.iter().filter(|s| s.group == *g) {
            for at in [sl.min, sl.max] {
                h.set(d.with(sl.id, at));
                let s = h.pose(None);
                let o = if n < 2 { body(&s, 30.0) } else { close(&s, 25.0) };
                sheet.add(&mut h, &s, o);
            }
        }
        sheet.save(8, out.join(format!("sliders-{n}.png")));
    }
    // Everything at once: sliders far from the middle together, body and face.
    let mut x = 88172645u32;
    for k in 0..12 {
        let s = SLIDERS.iter().fold(d, |s, sl| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let u = (x >> 8) as f32 / (u32::MAX >> 8) as f32;
            // Half of them moderate, half as far as they go.
            let u = if k < 6 { 0.5 + (u - 0.5) * 0.6 } else { u.round() };
            s.with(sl.id, sl.min + u * (sl.max - sl.min))
        });
        h.set(s);
        let p = h.pose(None);
        sheet.add(&mut h, &p, body(&p, 25.0));
        sheet.add(&mut h, &p, close(&p, 25.0));
    }
    sheet.save(8, out.join("mixed.png"));

    if let Some(path) = args.get(2) {
        h.set(d);
        let clips = Clips::load(Path::new(path)).expect("clips");
        let list = clips.list();
        for (n, gap) in clips.rest_gaps(&h).iter().filter(|g| !g.0.contains("Right")) {
            println!("rest gap {n}: {gap:.0} deg");
        }
        let find = |name: &str| list.iter().position(|c| c.0 == name).unwrap_or(0);
        let shapes = [d, d.with("weight", 1.0).with("age", 70.0)];
        for s in shapes {
            h.set(s);
            for (name, at) in [("Walk", 0.2), ("Walk", 0.7), ("Crouching", 0.5), ("Jab", 0.4), ("Hook", 0.5), ("SittingIdle", 0.5)] {
                let i = find(name);
                let p = h.pose(Some((&clips, i, list[i].1 * at)));
                sheet.add(&mut h, &p, body(&p, 40.0));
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
            sheet.add(&mut h, &p, Orbit { yaw, pitch: 10.0, distance: 0.9, target: p.world[j + 1].w_axis.truncate() });
        }
        sheet.save(6, out.join("joints.png"));
        // A slider dragged while a clip plays, at a Retina tab's size.
        let spec = FrameSpec { width: 1800, height: 1600, look: Look { floor: true, ..Default::default() }, best: false };
        let (i, mut t3, mut worst) = (find("Walk"), [0.0f64; 3], 0.0f64);
        let n = 200;
        for k in 0..n {
            let u = k as f32 / n as f32;
            let t = Instant::now();
            // Every one of them, so every target is blended and the skin is mixed again.
            h.set(SLIDERS.iter().enumerate().fold(d, |s, (i, sl)| s.with(sl.id, sl.min + (sl.max - sl.min) * (u + i as f32 * 0.13).fract())));
            h.paint();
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
            let set: Settings = serde_json::from_value(c["settings"].clone()).unwrap();
            let t = asked(&set);
            h.set(set);
            let p = h.pose(None);
            sheet.add(&mut h, &p, body(&p, 0.0));
            sheet.add(&mut h, &p, body(&p, 90.0));
            sheet.add(&mut h, &p, close(&p, 0.0));
            println!("{}: held back {:?}", c["name"], limited(&set).held);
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
            // What is worn, beside Blender's, from the feet up on both.
            let floor = theirs.iter().map(|p| p[2].as_f64().unwrap() as f32).take(13380).fold(f32::MAX, f32::min);
            for (what, theirs) in c["worn"].as_object().unwrap() {
                let (slot, id) = what.split_once('/').unwrap();
                h.dress(&Wear::none().with(slot, id));
                let ours = &h.model.meshes[0].prims[2].positions;
                // The other way round to theirs: ours are by corner.
                let far: Vec<f32> = theirs
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|b| {
                        let b = Vec3::new(b[0].as_f64().unwrap() as f32, b[2].as_f64().unwrap() as f32 - floor, -b[1].as_f64().unwrap() as f32);
                        ours.iter().map(|a| a.distance(b)).fold(f32::MAX, f32::min) * 1000.0
                    })
                    .collect();
                println!("  {what}: mean {:.2} mm, worst {:.2} mm", far.iter().sum::<f32>() / far.len() as f32, far.iter().fold(0.0f32, |a, b| a.max(*b)));
            }
        }
        sheet.save(6, out.join("compared.png"));
    }
}
