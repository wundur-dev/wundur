//! `cargo run -p wundur-human --release --example pack_mouth -- <mpfb user data dir> <packs dir>
//! <out dir>`: makes `mouth.bin` and its two pictures from MakeHuman's CC0 teeth and tongue, and the
//! shapes a mouth has as it speaks: the asset packs visemes02 and faceunits01 (by Mika Suominen,
//! CC0, each unpacked in a folder of `<packs dir>`, from
//! https://static.makehumancommunity.org/assets/assetpacks.html). Only needed when those change.
//! The layout is in `src/mouth.rs`.

mod obj;

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use obj::read_obj;
use serde_json::{Value, json};
use wundur_human::data::Body;
use wundur_render::glam::{Vec2, Vec3};
use wundur_render::{glb, gltf::Prim};

/// The names lip-sync tools know: Meta's fifteen without the silent one, which is the face at
/// rest, and ARKit's open jaw.
const SHAPES: [&str; 15] = ["jawOpen", "viseme_PP", "viseme_FF", "viseme_TH", "viseme_DD", "viseme_kk", "viseme_CH", "viseme_SS", "viseme_nn", "viseme_RR", "viseme_aa", "viseme_E", "viseme_I", "viseme_O", "viseme_U"];
/// All the teeth and gums have this many triangles between them.
const TEETH: usize = 1500;

/// Each picture's half of the one made.
const N: u32 = 512;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [data, packs, out] = a.as_slice() else { panic!("<mpfb user data dir> <packs dir> <out dir>") };
    let (data, packs, out) = (Path::new(data), Path::new(packs), Path::new(out));
    let (mut places, mut verts, mut indices, mut scale) = (vec![], vec![], vec![], Value::Null);
    for (half, dir) in ["teeth/teeth_base", "tongue/tongue01"].into_iter().enumerate() {
        let id = dir.rsplit('/').next().unwrap();
        let o = read_obj(&data.join(dir).join(format!("{id}.obj")));
        let clo = std::fs::read_to_string(data.join(dir).join(format!("{id}.mhclo"))).unwrap();
        assert!(clo.contains("explicitly released as CC0"), "{id} doesn't say it is CC0");
        let on: Vec<Vec<f32>> = clo.lines().skip_while(|l| !l.starts_with("verts")).skip(1).map_while(|l| l.split_whitespace().map(|w| w.parse().ok()).collect::<Option<Vec<f32>>>()).filter(|w| !w.is_empty()).collect();
        assert_eq!(on.len(), o.pos.len());
        if half == 0 {
            scale = json!(["x_scale", "y_scale", "z_scale"].map(|k| {
                let w: Vec<f32> = clo.lines().find_map(|l| l.strip_prefix(k)).unwrap().split_whitespace().map(|w| w.parse().unwrap()).collect();
                (w[0] as usize, w[1] as usize, w[2])
            }));
        }
        let mut seen: HashMap<(usize, usize), u32> = HashMap::new();
        let mut of = vec![];
        let mut tris: Vec<u32> = vec![];
        for f in o.groups.values().flatten() {
            let ids: Vec<u32> = f.iter().map(|c| *seen.entry(*c).or_insert_with(|| { of.push(*c); of.len() as u32 - 1 })).collect();
            (1..ids.len() - 1).for_each(|i| tris.extend([ids[0], ids[i], ids[i + 1]]));
        }
        let mut nrm = vec![Vec3::ZERO; o.pos.len()];
        for t in tris.as_chunks::<3>().0 {
            let t = t.map(|i| of[i as usize].0);
            let x = (o.pos[t[1]] - o.pos[t[0]]).cross(o.pos[t[2]] - o.pos[t[0]]);
            t.iter().for_each(|v| nrm[*v] += x);
        }
        let mut p = Prim { positions: of.iter().map(|c| o.pos[c.0]).collect(), normals: Some(of.iter().map(|c| nrm[c.0].normalize_or(Vec3::Y)).collect()), uv0: Some(of.iter().map(|c| o.uv[c.1]).collect()), uv1: None, colors: None, joints: None, weights: None, indices: tris, material: None, shapes: vec![], told: vec![] };
        if half == 0 {
            glb::simplify(&mut p, TEETH, true, &[]);
        }
        println!("{id}: {} triangles", p.indices.len() / 3);
        // Only the corners that are left, and their places.
        let (mut to, mut at) = (HashMap::new(), HashMap::new());
        for i in &p.indices {
            let c = of[*i as usize];
            let next = verts.len();
            let v = *to.entry(*i).or_insert_with(|| {
                let place = *at.entry(c.0).or_insert_with(|| {
                    let w = &on[c.0];
                    places.push(if w.len() == 1 { ([w[0] as u16; 3], [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]) } else { ([w[0] as u16, w[1] as u16, w[2] as u16], [w[3], w[4], w[5], w[6], w[7], w[8]]) });
                    places.len() - 1
                });
                verts.push((place as u16, Vec2::new((o.uv[c.1].x + half as f32) / 2.0, 1.0 - o.uv[c.1].y)));
                next
            });
            indices.push(v as u16);
        }
    }

    let (mut shapes, mut rows) = (vec![], Vec::<(u16, [i16; 3])>::new());
    for name in SHAPES {
        let (pack, folder) = if name == "jawOpen" { ("faceunits01", "faceunits") } else { ("visemes02", "visemes") };
        let about: Value = serde_json::from_slice(&std::fs::read(packs.join(pack).join(format!("packs/{pack}.json"))).unwrap()).unwrap();
        assert_eq!(about[name]["license"], "CC0", "{name}");
        let text = std::fs::read_to_string(packs.join(pack).join(format!("targets/{folder}/{name}.target"))).unwrap();
        let mut of: Vec<(u16, [i16; 3])> = (text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')))
            .map(|l| {
                let w: Vec<f32> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
                (w[0] as u16, [1, 2, 3].map(|i| (w[i] * 1000.0).round() as i16))
            })
            .filter(|r| r.1 != [0; 3])
            .collect();
        of.sort();
        shapes.push(json!({ "name": name, "start": rows.len(), "len": of.len() }));
        rows.extend(of);
    }

    let header = serde_json::to_vec(&json!({ "places": places.len(), "verts": verts.len(), "indices": indices.len(), "rows": rows.len(), "scale": scale, "shapes": shapes })).unwrap();
    let mut raw = (header.len() as u32).to_le_bytes().to_vec();
    raw.extend(header);
    for (on, f) in &places {
        on.iter().for_each(|v| raw.extend(v.to_le_bytes()));
        f.iter().for_each(|v| raw.extend(v.to_le_bytes()));
    }
    for (p, uv) in &verts {
        raw.extend(p.to_le_bytes());
        uv.to_array().iter().for_each(|v| raw.extend(v.to_le_bytes()));
    }
    indices.iter().for_each(|i| raw.extend(i.to_le_bytes()));
    for (i, d) in &rows {
        raw.extend(i.to_le_bytes());
        d.iter().for_each(|v| raw.extend(v.to_le_bytes()));
    }
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    z.write_all(&raw).unwrap();
    let z = z.finish().unwrap();
    println!("{} bytes, {} packed", raw.len(), z.len());
    std::fs::write(out.join("mouth.bin"), z).unwrap();

    let mut img = image::RgbImage::new(N * 2, N);
    for (half, file) in ["teeth/teeth_base/teeth.png", "tongue/tongue01/tongue01_diffuse.png"].into_iter().enumerate() {
        let from = image::open(data.join(file)).unwrap().resize_exact(N, N, image::imageops::FilterType::Triangle).to_rgb8();
        image::imageops::replace(&mut img, &from, (half as u32 * N) as i64, 0);
    }
    // The black between the pieces takes the colour beside it, so none shows at their edges.
    for _ in 0..24 {
        let was = img.clone();
        let black = |x: i64, y: i64| x < 0 || y < 0 || x >= 2 * N as i64 || y >= N as i64 || was.get_pixel(x as u32, y as u32).0.iter().all(|c| *c < 24);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let (x, y) = (x as i64, y as i64);
            if black(x, y) {
                let near: Vec<_> = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().map(|(a, b)| (x + a, y + b)).filter(|(a, b)| !black(*a, *b)).map(|(a, b)| was.get_pixel(a as u32, b as u32).0).collect();
                if !near.is_empty() {
                    p.0 = [0, 1, 2].map(|c| (near.iter().map(|n| n[c] as usize).sum::<usize>() / near.len()) as u8);
                }
            }
        }
    }
    // It is dark further in: nothing in a game shades the inside of a mouth.
    let base = &Body::get().base;
    let deep: Vec<f32> = verts.iter().map(|v| {
        let (on, f) = &places[v.0 as usize];
        (0..3).map(|k| base[on[k] as usize].z * f[k]).sum::<f32>() + f[5]
    }).collect();
    let (mut dark, mut near) = (vec![0.0f32; (2 * N * N) as usize], vec![f32::MAX; (2 * N * N) as usize]);
    for t in indices.as_chunks::<3>().0 {
        let p = t.map(|i| verts[i as usize].1 * Vec2::new(2.0 * N as f32, N as f32));
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        // And some texels past its edge, for the smaller mip levels.
        let (lo, hi) = (p[0].min(p[1]).min(p[2]) - 6.0, p[0].max(p[1]).max(p[2]) + 6.0);
        for y in lo.y.max(0.0) as u32..=(hi.y as u32).min(N - 1) {
            for x in lo.x.max(0.0) as u32..=(hi.x as u32).min(2 * N - 1) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let k = [0, 1, 2].map(|k| (p[(k + 1) % 3] - q).perp_dot(p[(k + 2) % 3] - q) / area);
                let past = k.iter().fold(0.0f32, |a, b| a.max(-b)) * area.abs().sqrt();
                let i = (y * 2 * N + x) as usize;
                if past < near[i] && past < 6.0 {
                    near[i] = past;
                    let inside = k.map(|k| k.clamp(0.0, 1.0));
                    dark[i] = (0..3).map(|j| deep[t[j] as usize] * inside[j]).sum::<f32>() / inside.iter().sum::<f32>();
                }
            }
        }
    }
    let mut open = image::GrayImage::new(2 * N, N);
    for ((p, o), z) in img.pixels_mut().zip(open.pixels_mut()).zip(dark) {
        let t = ((z - 1.0) / 0.42).clamp(0.0, 1.0);
        let left = 0.06 + 0.94 * t * t * (3.0 - 2.0 * t);
        o.0 = [(left * 255.0) as u8];
        // What light is left in there is red.
        p.0 = [0, 1, 2].map(|c| (p[c] as f32 * left.powf([0.85, 1.1, 1.1][c])) as u8);
    }
    let mut jpg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88).encode_image(&img).unwrap();
    println!("picture {} bytes", jpg.len());
    let mut shade = vec![];
    let open = image::imageops::resize(&open, N / 2, N / 4, image::imageops::FilterType::Triangle);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut shade, 88).encode_image(&open).unwrap();
    std::fs::write(out.join("mouth-open.jpg"), shade).unwrap();
    std::fs::write(out.join("mouth.jpg"), jpg).unwrap();
}
