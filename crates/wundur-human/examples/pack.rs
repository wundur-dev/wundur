//! `cargo run -p wundur-human --release --example pack -- <mpfb data dir> <skins dir> <out dir>`:
//! makes `body.bin`, the skins and `suit.png` from MakeHuman's CC0 files (as MPFB ships them). Only
//! needed when the targets or the suit change. The layout is in `src/data.rs`.

mod obj;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;

use serde_json::{Value, json};
use obj::read_obj;
use wundur_human::SLIDERS;
use wundur_human::body::sides;
use wundur_render::glam::{Vec2, Vec3};

/// 0 at `a` to 1 at `b` (either way round), eased.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a place is the lips, fading out over the cheeks and the chin round them.
fn lips(p: Vec3) -> f32 {
    smooth(6.27, 6.50, p.y) * smooth(0.95, 1.25, p.z) * (1.0 - smooth(0.16, 0.56, p.x.abs()))
}

/// The targets MakeHuman has none for: how far each moves a place on the head (decimetres).
/// Smooth all over, nothing at the eyes, the nose and the lips, and nothing behind the ears, so
/// that the profile stays as it was sculpted.
fn made(name: &str, p: Vec3) -> Vec3 {
    let (kind, way) = name.strip_prefix("face-").and_then(|n| n.rsplit_once('-')).unwrap_or_else(|| panic!("no such target {name}"));
    let way = if way == "incr" { 1.0 } else { -1.0 };
    let (x, front) = (p.x.abs(), smooth(-0.5, 0.2, p.z));
    let out = Vec3::X * p.x.signum() * way;
    match kind {
        "temple" => out * 0.10 * smooth(0.40, 0.72, x) * smooth(7.15, 7.6, p.y) * smooth(8.6, 8.0, p.y) * front,
        "cheek" => out * 0.10 * smooth(0.46, 0.76, x) * smooth(6.3, 6.85, p.y) * smooth(7.85, 7.35, p.y) * front,
        // To a V: in proportion to how far out it is, but for the lips.
        "taper" => {
            let keep = 1.0 - lips(p);
            -out * x * 0.26 * keep * smooth(7.15, 6.5, p.y) * smooth(5.85, 6.15, p.y) * smooth(0.25, 0.7, p.z)
        }
        "skull" => out * 0.13 * smooth(0.30, 0.70, x) * smooth(7.45, 7.95, p.y) * smooth(-0.9, -0.2, p.z),
        // The voice box, out from the front of the neck: from flat to a grown man's.
        "apple" => Vec3::new(0.0, 0.25, 1.0).normalize() * 0.1 * (-(p.x / 0.15).powi(2) - ((p.y - 5.64) / 0.17).powi(2)).exp() * smooth(0.2, 0.5, p.z),
        "jaw" => out * 0.10 * smooth(0.36, 0.62, x) * smooth(6.0, 6.35, p.y) * smooth(7.15, 6.8, p.y) * smooth(0.0, 0.35, p.z),
// The jaw line from its corners to the chin, in and up to a V, or out and down.
        "point" => {
            let line = smooth(6.78, 6.34, p.y) * smooth(5.85, 6.1, p.y) * smooth(0.45, 0.9, p.z) * (1.0 - lips(p));
            (-out * x * 0.28 + Vec3::Y * way * 0.07 * smooth(0.10, 0.34, x)) * line
        }
        // The mouth and all below it, down from the nose.
        "philtrum" => {
            let from = smooth(6.8 + 0.3 * x, 6.69 - 0.3 * x, p.y);
            -Vec3::Y * way * 0.1 * from * smooth(5.6, 6.1, p.y) * smooth(0.4, 1.1, p.z)
        }
        _ => panic!("no such target {name}"),
    }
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
    // The rig's right hand isn't its left one's mirror, though the mesh is: the markers its first
    // index and middle joints are placed by go half with the shoulder, so any posture pulls those
    // knuckles off the fingers. The right hand is weighted as the left is; and so are the ends
    // of the right arm's bones placed (`mirrored`).
    let key = |p: Vec3| (p * 1000.0).round().to_array().map(|x| x as i32);
    let places: HashMap<[i32; 3], usize> = (0..n).map(|v| (key(obj.pos[v]), v)).collect();
    let across = |v: usize| {
        let [x, y, z] = key(obj.pos[v]);
        // Rounding may go either way.
        const NEAR: [i32; 3] = [0, 1, -1];
        NEAR.iter().flat_map(|a| NEAR.iter().flat_map(move |b| NEAR.iter().map(move |c| [a - x, y + b, z + c]))).find_map(|k| places.get(&k).copied())
    };
    let other = |name: &str| if name.contains("Left") { name.replace("Left", "Right") } else { name.replace("Right", "Left") };
    let flipped: Vec<usize> = order.iter().map(|b| order.iter().position(|x| *x == other(b)).expect("a bone's mirror")).collect();
    let of_hand = |v: usize| by_vert[v].iter().any(|(b, _)| order[*b].contains("RightHand"));
    let hand: Vec<(usize, Vec<(usize, f32)>)> = (0..n)
        .filter(|&v| obj.pos[v].x < 0.0 && of_hand(v))
        .map(|v| (v, by_vert[across(v).expect("the hands are mirrored")].iter().map(|(b, w)| (flipped[*b], *w)).collect()))
        .collect();
    hand.into_iter().for_each(|(v, w)| by_vert[v] = w);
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
            let mirrored = matches!(name.as_str(), "mixamorig:RightShoulder" | "mixamorig:RightHand");
            let from = if mirrored { &bones[&other(name)] } else { b };
            let at = |e: &str| -> Vec<usize> {
                let v = end(&from[e]);
                if mirrored { v.into_iter().map(|v| across(v).expect("the arms are mirrored")).collect() } else { v }
            };
            json!({ "name": name, "parent": order.iter().position(|x| Some(x.as_str()) == b["parent"].as_str()), "head": at("head"), "tail": at("tail") })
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
            // The whole-body ones, a woman's and a man's.
            if let Some(stem) = name.strip_suffix(".target.gz")
                && stem.split('-').any(|w| w == "female" || w == "male")
                && !stem.contains("baby")
            {
                files.push((stem.to_string(), e.path()));
            }
        }
    }
    files.sort();
    files.dedup();
    let (mut targets, mut idx, mut d) = (vec![], Vec::<u16>::new(), [vec![], vec![], vec![]]);
    let skin: std::collections::BTreeSet<usize> = body.iter().flatten().map(|c| c.0).collect();
    for (name, path) in &files {
        let mut text = String::new();
        if name.starts_with("face-") {
            for v in &skin {
                let d = made(name, obj.pos[*v]);
                if d.length() > 5e-4 {
                    text += &format!("{v} {} {} {}\n", d.x, d.y, d.z);
                }
            }
        } else {
            flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap_or_else(|_| panic!("{}", path.display()))).read_to_string(&mut text).unwrap();
        }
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

    // Where the skins are left plain, whatever they have there: no detail is ever under clothes.
    let chest = tips[0].y;
    let crotch = body.iter().flatten().map(|c| obj.pos[c.0]).filter(|p| p.x.abs() < 0.04 && p.y > -3.0).map(|p| p.y).fold(f32::MAX, f32::min);
    println!("chest {chest}, crotch {crotch}, shoulder {shoulder}");
    let under = |p: Vec3| -> f32 {
        let q = p.x.abs();
        let band = (0.75 - (p.y - chest).abs()).min(shoulder.x - 0.1 - q);
        // The legs are cut a little higher at the sides.
        let shorts = (crotch + 1.15 - p.y).min(p.y - crotch + 0.25 - 0.25 * q).min(2.2 - q);
        band.max(shorts)
    };
    const WAIST: f32 = 0.9;

    // Each texel's place on the body says which it is.
    const N: usize = 2048;
    let mut depth = vec![None; N * N];
    let mut place = vec![([0usize; 3], [0f32; 3]); N * N];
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
                    if past <= 0.0 || (past < 4.0 && at.is_none()) {
                        let p: Vec3 = c.iter().zip(w).map(|(c, w)| obj.pos[c.0] * w).sum();
                        let whole = inside(p);
                        place[y * N + x] = (c.map(|c| c.0), w);
                        *at = Some([whole.min(p.y - WAIST), whole.min(WAIST - p.y), under(p), whole]);
                    }
                }
            }
        }
    }
    // Each position there takes the colour of the skin around it, evened out over the mesh, so
    // that no seam of the picture shows.
    let mut near: Vec<Vec<usize>> = vec![vec![]; obj.pos.len()];
    let mut at = vec![None; obj.pos.len()];
    for f in body {
        for i in 0..f.len() {
            let (a, b) = (f[i], f[(i + 1) % f.len()]);
            near[a.0].push(b.0);
            near[b.0].push(a.0);
            at[a.0] = Some(Vec2::new(obj.uv[a.1].x, 1.0 - obj.uv[a.1].y) * N as f32);
        }
    }
    let inner: Vec<usize> = (0..near.len()).filter(|v| at[*v].is_some() && under(obj.pos[*v]) > -0.03).collect();
    // On a man's the chest stays as it is.
    let plain = |img: &image::RgbImage, inner: &[usize]| -> Vec<Vec3> {
        let mut of: Vec<Vec3> = at
            .iter()
            .map(|t| {
                let Some(t) = t else { return Vec3::ZERO };
                let px = (0..81).map(|i| ((t.x as i32 + i % 9 - 4).clamp(0, N as i32 - 1), (t.y as i32 + i / 9 - 4).clamp(0, N as i32 - 1))).filter(|(x, y)| depth[*y as usize * N + *x as usize].is_some());
                let (sum, many) = px.fold((Vec3::ZERO, 0.0), |(s, n), (x, y)| (s + Vec3::from(img.get_pixel(x as u32, y as u32).0.map(|c| c as f32)), n + 1.0));
                sum / f32::max(many, 1.0)
            })
            .collect();
        let outer: Vec<bool> = { let mut o = vec![true; of.len()]; inner.iter().for_each(|v| o[*v] = false); o };
        let rim: Vec<Vec3> = inner.iter().flat_map(|v| &near[*v]).filter(|v| outer[**v]).map(|v| of[*v]).collect();
        let mean = rim.iter().sum::<Vec3>() / rim.len() as f32;
        inner.iter().for_each(|v| of[*v] = mean);
        for _ in 0..3000 {
            inner.iter().for_each(|&v| of[v] = near[v].iter().map(|n| of[*n]).sum::<Vec3>() / near[v].len() as f32);
        }
        of
    };
    // The faint unevenness any skin has: from -1 to 1.
    let uneven = |x: usize, y: usize, size: usize| -> f32 {
        let roll = |x: usize, y: usize| {
            let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
            h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
            ((h ^ (h >> 13)) & 0xffff) as f32 / 32767.5 - 1.0
        };
        let (cx, cy) = (x / size, y / size);
        let ease = |i: usize| { let t = (i % size) as f32 / size as f32; t * t * (3.0 - 2.0 * t) };
        let (a, b) = (ease(x), ease(y));
        (roll(cx, cy) * (1.0 - a) + roll(cx + 1, cy) * a) * (1.0 - b) + (roll(cx, cy + 1) * (1.0 - a) + roll(cx + 1, cy + 1) * a) * b
    };
    let below: Vec<usize> = inner.iter().copied().filter(|v| obj.pos[*v].y < WAIST + 1.0).collect();
    for (name, file) in [
        ("african-male", "young_african_male/young_darkskinned_male_diffuse.png"),
        ("asian-male", "young_asian_male/young_lightskinned_male_diffuse3.png"),
        ("caucasian-male", "young_caucasian_male/young_lightskinned_male_diffuse.png"),
        ("african", "young_african_female/young_darkskinned_female_diffuse.png"),
        ("asian", "young_asian_female/young_lightskinned_female_diffuse3.png"),
        ("caucasian", "young_caucasian_female/young_lightskinned_female_diffuse.png"),
    ] {
        let mut img = image::open(skins.join(file)).expect("skin").resize_exact(N as u32, N as u32, image::imageops::FilterType::Lanczos3).to_rgb8();
        let man = name.ends_with("-male");
        let of = plain(&img, if man { &below } else { &inner });
        for (i, (p, d)) in img.pixels_mut().zip(&depth).enumerate() {
            // (The second is how far under the waist it is.)
            let k = d.filter(|d| !man || d[1] > -0.9).map_or(0.0, |d| (d[2] / 0.12).clamp(0.0, 1.0));
            if k > 0.0 {
                let (v, w) = place[i];
                let (x, y) = (i % N, i / N);
                let c = (0..3).map(|k| of[v[k]] * w[k]).sum::<Vec3>() * (1.0 + 0.012 * uneven(x, y, 3) + 0.01 * uneven(x, y, 17));
                (0..3).for_each(|j| p[j] = (p[j] as f32 * (1.0 - k) + c[j] * k).round().clamp(0.0, 255.0) as u8);
            }
        }
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 86).encode_image(&img).unwrap();
        println!("{name} skin {} bytes", jpg.len());
        std::fs::write(out.join(format!("skin-{name}.jpg")), jpg).unwrap();
    }
    // How far inside each a texel is, from 0.02 outside to 0.235 in: above the waist, below
    // it, where the skins are plain, and the suit as one. Only the packing reads it.
    image::RgbaImage::from_fn(N as u32, N as u32, |x, y| image::Rgba(depth[y as usize * N + x as usize].map_or([0; 4], |d| d.map(|d| ((d + 0.02) * 1000.0).clamp(0.0, 255.0) as u8)))).save(out.join("suit.png")).unwrap();
}
