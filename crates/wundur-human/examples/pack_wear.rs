//! `cargo run -p wundur-human --release --example pack_wear -- <mpfb user data dir> <out dir>`:
//! makes `wear.bin` from MakeHuman's CC0 hair, brows and lashes. Only needed when the list
//! changes. The layout is in `src/wear.rs`.

mod obj;

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use obj::read_obj;
use serde_json::json;
use wundur_human::data::Body;

/// Slot, its folder, file, name.
fn list() -> Vec<(&'static str, &'static str, String, String)> {
    let hair = [
        ("short01", "Cropped"),
        ("short02", "Short, swept"),
        ("short03", "Short, parted"),
        ("short04", "Short, combed back"),
        ("bob01", "Bob, parted"),
        ("bob02", "Bob, straight"),
        ("afro01", "Afro"),
        ("ponytail01", "Ponytail"),
        ("braid01", "Braid"),
        ("long01", "Long"),
    ];
    let mut out: Vec<_> = hair.iter().map(|(f, n)| ("hair", "hair", f.to_string(), n.to_string())).collect();
    out.extend((1..=12).map(|i| ("brows", "eyebrows", format!("eyebrow{i:03}"), format!("Brows {i}"))));
    out.extend((1..=4).map(|i| ("lashes", "eyelashes", format!("eyelashes{i:02}"), format!("Lashes {i}"))));
    out
}

/// Texels nothing shows through take the shade round them, so no edge is darkened.
fn bleed(shade: &mut [f32], alpha: &[f32], n: usize) {
    if n < 2 {
        return;
    }
    let half = n / 2;
    let (mut s, mut a) = (vec![0.0; half * half], vec![0.0f32; half * half]);
    for y in 0..n {
        for x in 0..n {
            let (i, j) = (y * n + x, y / 2 * half + x / 2);
            s[j] += shade[i] * alpha[i];
            a[j] += alpha[i];
        }
    }
    for (s, a) in s.iter_mut().zip(&mut a) {
        if *a > 0.0 {
            *s /= *a;
        }
        *a = a.min(1.0);
    }
    bleed(&mut s, &a, half);
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let k = (alpha[i] * 8.0).min(1.0);
            shade[i] = shade[i] * k + s[y / 2 * half + x / 2] * (1.0 - k);
        }
    }
}

/// The strands without the broad light and dark patches behind them, which any other colour
/// would make blotches of.
fn even(shade: &[f32], alpha: &[f32], n: usize) -> Vec<f32> {
    use image::imageops::{FilterType, resize};
    let pic = |f: &dyn Fn(usize) -> f32| image::ImageBuffer::<image::Luma<f32>, Vec<f32>>::from_fn(n as u32, n as u32, |x, y| image::Luma([f(y as usize * n + x as usize)]));
    let broad = |p| resize(&resize(&p, 48, 48, FilterType::Triangle), n as u32, n as u32, FilterType::CatmullRom).into_raw();
    let (sum, share) = (broad(pic(&|i| shade[i] * (alpha[i] + 1e-3))), broad(pic(&|i| alpha[i] + 1e-3)));
    let strand: Vec<f32> = (0..n * n).map(|i| (shade[i] / (sum[i] / share[i].max(1e-4)).max(0.02)).clamp(0.1, 6.0).ln()).collect();
    // A picture made for black hair has far more contrast than any lighter hair could.
    let solid: f32 = alpha.iter().sum();
    let mean = strand.iter().zip(alpha).map(|(s, a)| s * a).sum::<f32>() / solid;
    let spread = (strand.iter().zip(alpha).map(|(s, a)| (s - mean).powi(2) * a).sum::<f32>() / solid).sqrt();
    let k = (0.2 / spread).min(1.0);
    strand.iter().map(|s| ((s - mean) * k).clamp(-0.7, 0.5).exp()).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (data, out) = (Path::new(&args[1]), Path::new(&args[2]));
    let body = Body::get();
    let (mut items, mut blobs) = (vec![], vec![]);
    for (slot, folder, id, label) in list() {
        let dir = data.join(folder).join(&id);
        let text = std::fs::read_to_string(dir.join(format!("{id}.mhclo"))).unwrap();
        let material = std::fs::read_to_string(dir.join(format!("{id}.mhmat"))).unwrap();
        let obj = read_obj(&dir.join(format!("{id}.obj")));
        for (what, t) in [("mhclo", &text), ("mhmat", &material)] {
            assert!(t.contains("explicitly released as CC0"), "{id}.{what} doesn't say it is CC0");
        }
        // Each vertex: three of the body's positions with shares, and how far off them.
        let (mut scale, mut rows, mut listing) = (HashMap::new(), vec![], false);
        for l in text.lines().filter(|l| !l.starts_with('#')) {
            let w: Vec<&str> = l.split_whitespace().collect();
            match w.first() {
                Some(k) if k.ends_with("_scale") => {
                    scale.insert(k.to_string(), (w[1].parse::<u32>().unwrap(), w[2].parse::<u32>().unwrap(), w[3].parse::<f32>().unwrap()));
                }
                Some(&"verts") => listing = true,
                Some(k) if listing && k.parse::<u16>().is_ok() => {
                    let n: Vec<f32> = w.iter().map(|x| x.parse().unwrap()).collect();
                    rows.push(if n.len() == 1 { ([n[0] as u16; 3], [1.0, 0.0, 0.0], [0.0; 3]) } else { ([n[0] as u16, n[1] as u16, n[2] as u16], [n[3], n[4], n[5]], [n[6], n[7], n[8]]) });
                }
                Some(&"delete_verts") => listing = false,
                _ => {}
            }
        }
        assert_eq!(rows.len(), obj.pos.len(), "{id}");
        assert!(rows.iter().flat_map(|r| r.0).all(|v| (v as usize) < body.base.len() && body.weights[v as usize].element_sum() > 0.99), "{id}");
        let (mut seen, mut corners, mut tris) = (HashMap::new(), vec![], vec![]);
        for f in obj.groups.values().flatten() {
            let ids: Vec<u16> = f
                .iter()
                .map(|c| {
                    *seen.entry(*c).or_insert_with(|| {
                        corners.push(*c);
                        corners.len() as u16 - 1
                    })
                })
                .collect();
            (1..ids.len() - 1).for_each(|i| tris.extend([ids[0], ids[i], ids[i + 1]]));
        }
        let mut raw: Vec<u8> = vec![];
        for (v, w, d) in &rows {
            v.iter().for_each(|x| raw.extend(x.to_le_bytes()));
            w.iter().chain(d).for_each(|x| raw.extend(x.to_le_bytes()));
        }
        for c in &corners {
            raw.extend((c.0 as u16).to_le_bytes());
            [obj.uv[c.1].x, 1.0 - obj.uv[c.1].y].iter().for_each(|x| raw.extend(x.to_le_bytes()));
        }
        tris.iter().for_each(|x| raw.extend(x.to_le_bytes()));
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
        z.write_all(&raw).unwrap();
        let mesh = z.finish().unwrap();

        // The picture without its colour, so it can be given any: how light each texel is
        // beside the lighter ones, and under that how solid.
        let png = material.lines().find_map(|l| l.strip_prefix("diffuseTexture ")).unwrap().trim();
        let n = if slot == "hair" { 1024 } else { 512 };
        let img = image::open(dir.join(png)).unwrap().to_rgba32f();
        let img = if img.width() as usize == n { img } else { image::imageops::resize(&img, n as u32, n as u32, image::imageops::FilterType::Triangle) };
        let alpha: Vec<f32> = img.pixels().map(|p| p[3]).collect();
        let mut shade: Vec<f32> = img.pixels().map(|p| (p[0] + p[1] + p[2]) / 3.0).collect();
        bleed(&mut shade, &alpha, n);
        let shade = even(&shade, &alpha, n);
        let mut solid: Vec<f32> = shade.iter().zip(&alpha).filter(|x| *x.1 > 0.5).map(|x| *x.0).collect();
        solid.sort_by(f32::total_cmp);
        let light = solid[solid.len() * 9 / 10].max(1e-3);
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let px: Vec<u8> = shade.iter().map(|s| byte(s / light / wundur_human::wear::LIGHTEST)).chain(alpha.iter().map(|a| byte(*a))).collect();
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88).encode(&px, n as u32, n as u32 * 2, image::ExtendedColorType::L8).unwrap();
        println!("{slot} {id}: {} triangles, mesh {} bytes, picture {} bytes", tris.len() / 3, mesh.len(), jpg.len());
        let s = |k: &str| scale[k];
        items.push(json!({ "slot": slot, "id": id, "name": label, "scale": [s("x_scale"), s("y_scale"), s("z_scale")],
            "places": rows.len(), "verts": corners.len(), "indices": tris.len(), "mesh": mesh.len(), "picture": jpg.len() }));
        blobs.extend(mesh);
        blobs.extend(jpg);
    }
    let h = serde_json::to_vec(&items).unwrap();
    let mut all = (h.len() as u32).to_le_bytes().to_vec();
    all.extend(h);
    all.extend(blobs);
    println!("{} items, {} bytes", items.len(), all.len());
    std::fs::write(out.join("wear.bin"), all).unwrap();
}
