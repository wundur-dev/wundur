//! `cargo run -p wundur-human --release --example pack -- <mpfb data dir> <skins dir> <out dir>`:
//! makes `body.bin`, the skins and `suit.png` from MakeHuman's CC0 files (as MPFB ships them). Only
//! needed when the targets or the suit change. The layout is in `src/data.rs`.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::Path;

use serde_json::{Value, json};
use wundur_human::SLIDERS;
use wundur_human::body::sides;
use wundur_render::glam::{Vec2, Vec3};

struct Obj {
    pos: Vec<Vec3>,
    uv: Vec<Vec2>,
    /// By group: its faces, each corner a (position, uv).
    groups: BTreeMap<String, Vec<Vec<(usize, usize)>>>,
}

fn read_obj(path: &Path) -> Obj {
    let text = std::fs::read_to_string(path).expect("base.obj");
    let mut o = Obj { pos: vec![], uv: vec![], groups: BTreeMap::new() };
    let mut group = String::new();
    for l in text.lines() {
        let mut w = l.split_whitespace();
        let nums = |w: std::str::SplitWhitespace| w.map(|x| x.parse::<f32>().unwrap()).collect::<Vec<_>>();
        match w.next() {
            Some("v") => o.pos.push(Vec3::from_slice(&nums(w))),
            Some("vt") => o.uv.push(Vec2::from_slice(&nums(w))),
            Some("g") => group = w.next().unwrap().to_string(),
            Some("f") => {
                let face = w
                    .map(|c| {
                        let mut p = c.split('/').map(|x| x.parse::<usize>().unwrap() - 1);
                        (p.next().unwrap(), p.next().unwrap())
                    })
                    .collect();
                o.groups.entry(group.clone()).or_default().push(face);
            }
            _ => {}
        }
    }
    o
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (data, skins, out) = (Path::new(&args[1]), Path::new(&args[2]), Path::new(&args[3]));
    let obj = read_obj(&data.join("3dobjs/base.obj"));
    let n = obj.pos.len();
    let json = |p: &str| -> Value { serde_json::from_slice(&std::fs::read(data.join(p)).unwrap()).unwrap() };

    // Weights, by vertex: the four strongest bones.
    let weights = json("rigs/standard/weights.mixamo.json");
    assert_eq!(weights["license"], "CC0");
    let rig = json("rigs/standard/rig.mixamo.json");
    let bones = rig["bones"].as_object().unwrap();
    // Parents before children.
    let mut order: Vec<String> = vec![];
    while order.len() < bones.len() {
        let before = order.len();
        for (name, b) in bones {
            let parent = b["parent"].as_str().unwrap_or("");
            if !order.contains(name) && (parent.is_empty() || order.iter().any(|x| x == parent)) {
                order.push(name.clone());
            }
        }
        assert!(order.len() > before, "a bone without its parent");
    }
    let mut by_vert: Vec<Vec<(usize, f32)>> = vec![vec![]; n];
    for (b, name) in order.iter().enumerate() {
        for e in weights["weights"][name].as_array().into_iter().flatten() {
            by_vert[e[0].as_u64().unwrap() as usize].push((b, e[1].as_f64().unwrap() as f32));
        }
    }
    let end = |e: &Value| -> Vec<usize> {
        match e["strategy"].as_str().unwrap() {
            "CUBE" => {
                let mut v: Vec<usize> = obj.groups[e["cube_name"].as_str().unwrap()].iter().flatten().map(|c| c.0).collect();
                v.sort();
                v.dedup();
                v
            }
            "MEAN" => e["vertex_indices"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect(),
            s => panic!("a bone end placed by {s}"),
        }
    };
    let joints: Vec<Value> = order
        .iter()
        .map(|name| {
            let b = &bones[name];
            json!({ "name": name, "parent": order.iter().position(|x| Some(x.as_str()) == b["parent"].as_str()), "head": end(&b["head"]), "tail": end(&b["tail"]) })
        })
        .collect();

    // The suit is painted on the body, so it can't clip: short sleeves, short legs, a round
    // neck. How far inside it a place on the unshaped body is (decimetres, negative outside).
    let middle = |name: &str| {
        let e = end(&bones[&format!("mixamorig:{name}")]["head"]);
        e.iter().map(|&i| obj.pos[i]).sum::<Vec3>() / e.len() as f32
    };
    let (neck, shoulder, elbow) = (middle("Neck"), middle("LeftArm"), middle("LeftForeArm"));
    let inside = |p: Vec3| -> f32 {
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let arm = elbow - shoulder;
        let sleeve = arm.length() * 0.42 - (q - shoulder).dot(arm.normalize());
        let hem = p.y + 2.9;
        // The neckline's plane leans forward: lower at the front.
        let collar = -(p - neck - Vec3::new(0.0, 0.05, 0.0)).dot(Vec3::new(0.0, 1.0, 0.45).normalize()) + (q.x - 0.7).max(0.0);
        // The sleeve's plane cuts only the arm, not the hips and thighs below it.
        let sleeve = if q.x > shoulder.x && (q.y > 2.0 || q.x > 2.4) { sleeve } else { f32::MAX };
        sleeve.min(hem).min(collar * 2.5)
    };
    let body = &obj.groups["body"];
    let mut suit: Vec<usize> = body.iter().flatten().map(|c| c.0).filter(|&v| inside(obj.pos[v]) > 0.25).collect();
    suit.sort();
    suit.dedup();
    // Round each breast's point, cloth lies flat.
    let mut point = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(data.join("targets/breast/breast-point-incr.target.gz")).unwrap()).read_to_string(&mut point).unwrap();
    let moved: Vec<(usize, f32)> = point
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let w: Vec<f32> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            (w[0] as usize, Vec3::new(w[1], w[2], w[3]).length())
        })
        .collect();
    let tips = [-1.0f32, 1.0].map(|side| obj.pos[moved.iter().filter(|m| obj.pos[m.0].x * side > 0.0).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0]);
    let flat: Vec<usize> = suit.iter().copied().filter(|&v| tips.iter().any(|t| t.distance(obj.pos[v]) < 0.3)).collect();
    println!("suit {} positions, {} laid flat round {tips:?}", suit.len(), flat.len());
    let eyes: Vec<_> = ["helper-l-eye", "helper-r-eye"].iter().flat_map(|g| obj.groups[*g].clone()).collect();

    // Corners become drawn vertices: one per (position, uv), per part.
    let (mut verts, mut tris, mut parts) = (vec![], vec![], vec![]);
    for (name, faces) in [("skin", body), ("eyes", &eyes)] {
        let mut seen: HashMap<(usize, usize), u32> = HashMap::new();
        let start = tris.len();
        for f in faces {
            let ids: Vec<u32> = f
                .iter()
                .map(|c| {
                    *seen.entry(*c).or_insert_with(|| {
                        verts.push(*c);
                        verts.len() as u32 - 1
                    })
                })
                .collect();
            for i in 1..ids.len() - 1 {
                tris.extend([ids[0], ids[i], ids[i + 1]]);
            }
        }
        parts.push(json!({ "name": name, "start": start, "len": tris.len() - start }));
    }

    // Targets.
    let mut files: Vec<(String, std::path::PathBuf)> = SLIDERS
        .iter()
        .flat_map(|s| s.pos.iter().chain(s.neg))
        .flat_map(|d| sides(d))
        .map(|d| (d.rsplit('/').next().unwrap().to_string(), data.join(format!("targets/{d}.target.gz"))))
        .collect();
    for dir in ["macrodetails", "macrodetails/height", "macrodetails/proportions", "breast"] {
        for e in std::fs::read_dir(data.join("targets").join(dir)).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            // The whole-body ones, for a woman (there is no slider for a man's body yet).
            if let Some(stem) = name.strip_suffix(".target.gz")
                && stem.split('-').any(|w| w == "female")
                && !stem.contains("baby")
            {
                files.push((stem.to_string(), e.path()));
            }
        }
    }
    files.sort();
    let (mut targets, mut idx, mut d) = (vec![], Vec::<u16>::new(), [vec![], vec![], vec![]]);
    for (name, path) in &files {
        let mut text = String::new();
        flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap_or_else(|_| panic!("{}", path.display()))).read_to_string(&mut text).unwrap();
        let mut rows: Vec<(u16, [i16; 3])> = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                let w: Vec<f32> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
                (w[0] as u16, [1, 2, 3].map(|i| (w[i] * 1000.0).round() as i16))
            })
            .filter(|r| r.1 != [0; 3])
            .collect();
        rows.sort();
        targets.push(json!({ "name": name, "start": idx.len(), "len": rows.len() }));
        let mut last = 0;
        for (i, v) in rows {
            // Gaps, not indices: they compress far better.
            idx.push(i - last);
            last = i;
            (0..3).for_each(|k| d[k].push(v[k]));
        }
    }

    let header = json!({ "positions": n, "verts": verts.len(), "indices": tris.len(), "rows": idx.len(), "parts": parts, "joints": joints, "suit": suit, "flat": flat, "targets": targets });
    let mut raw: Vec<u8> = vec![];
    let h = serde_json::to_vec(&header).unwrap();
    raw.extend((h.len() as u32).to_le_bytes());
    raw.extend(h);
    obj.pos.iter().for_each(|p| p.to_array().iter().for_each(|f| raw.extend(f.to_le_bytes())));
    for v in by_vert.iter_mut() {
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.resize(4, (0, 0.0));
        let total: f32 = v.iter().map(|w| w.1).sum::<f32>().max(1e-6);
        v.iter().for_each(|w| raw.push(w.0 as u8));
        v.iter().for_each(|w| raw.extend((w.1 / total).to_le_bytes()));
    }
    verts.iter().for_each(|c| raw.extend((c.0 as u16).to_le_bytes()));
    verts.iter().for_each(|c| [obj.uv[c.1].x, 1.0 - obj.uv[c.1].y].iter().for_each(|f| raw.extend(f.to_le_bytes())));
    tris.iter().for_each(|i| raw.extend(i.to_le_bytes()));
    // Low bytes, then high ones: the high ones are nearly all alike.
    let mut split = |v: Vec<[u8; 2]>| (0..2).for_each(|k| raw.extend(v.iter().map(|b| b[k])));
    split(idx.iter().map(|x| x.to_le_bytes()).collect());
    d.iter().for_each(|a: &Vec<i16>| split(a.iter().map(|x| x.to_le_bytes()).collect()));
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    z.write_all(&raw).unwrap();
    let z = z.finish().unwrap();
    println!("{} targets, {} rows; {} bytes, {} packed", files.len(), idx.len(), raw.len(), z.len());
    std::fs::create_dir_all(out).unwrap();
    std::fs::write(out.join("body.bin"), z).unwrap();

    // The skins with the suit painted on: each texel's place on the body says which it is.
    const N: usize = 2048;
    let mut depth = vec![f32::NAN; N * N];
    for f in body {
        for i in 1..f.len() - 1 {
            let c = [f[0], f[i], f[i + 1]];
            let t = c.map(|c| Vec2::new(obj.uv[c.1].x, 1.0 - obj.uv[c.1].y) * N as f32);
            let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
            let (lo, hi) = (t[0].min(t[1]).min(t[2]) - 4.0, t[0].max(t[1]).max(t[2]) + 4.0);
            if area.abs() < 1e-6 {
                continue;
            }
            for y in lo.y.max(0.0) as usize..=(hi.y as usize).min(N - 1) {
                for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(N - 1) {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w = [0, 1, 2].map(|k| (t[(k + 1) % 3] - p).perp_dot(t[(k + 2) % 3] - p) / area);
                    // A few texels past the edge too, for the smaller mip levels.
                    let past = (0..3).map(|k| -w[k] * area.abs() / (t[(k + 1) % 3] - t[(k + 2) % 3]).length().max(1e-3)).fold(0.0, f32::max);
                    let at = &mut depth[y * N + x];
                    if past <= 0.0 || (past < 4.0 && at.is_nan()) {
                        *at = inside(c.iter().zip(w).map(|(c, w)| obj.pos[c.0] * w).sum());
                    }
                }
            }
        }
    }
    // Half a millimetre of soft edge, and a darker hem.
    let cloth = |d: &f32| if d.is_nan() { 0.0 } else { (d / 0.02 + 0.5).clamp(0.0, 1.0) };
    for (name, file) in [
        ("african", "young_african_female/young_darkskinned_female_diffuse.png"),
        ("asian", "young_asian_female/young_lightskinned_female_diffuse3.png"),
        ("caucasian", "young_caucasian_female/young_lightskinned_female_diffuse.png"),
    ] {
        let mut img = image::open(skins.join(file)).expect("skin").resize_exact(N as u32, N as u32, image::imageops::FilterType::Lanczos3).to_rgb8();
        for (p, d) in img.pixels_mut().zip(&depth) {
            let (k, suit) = (cloth(d), if *d < 0.12 { [38.0, 44.0, 54.0] } else { [62.0, 72.0, 88.0] });
            (0..3).for_each(|c| p[c] = (p[c] as f32 * (1.0 - k) + suit[c] * k).round() as u8);
        }
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 86).encode_image(&img).unwrap();
        println!("{name} skin {} bytes", jpg.len());
        std::fs::write(out.join(format!("skin-{name}.jpg")), jpg).unwrap();
    }
    image::GrayImage::from_fn(N as u32, N as u32, |x, y| image::Luma([(cloth(&depth[y as usize * N + x as usize]) * 255.0) as u8])).save(out.join("suit.png")).unwrap();
}
