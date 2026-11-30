//! `cargo run -p wundur-voxel --example build -- <ops.json> <out.glb> [palette]`: build a
//! model from a JSON file `{ "name", "voxel_size", "size", "ops": [...] }` the way an agent's
//! voxel_edit would, and export it (block sheets, or the palette mode).

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(src), Some(out)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: build <ops.json> <out.glb> [palette]");
        std::process::exit(2);
    };
    let spec: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(src).expect("read")).expect("json");
    let size: Vec<u32> = spec["size"].as_array().expect("size").iter().map(|v| v.as_u64().unwrap() as u32).collect();
    let mut m = wundur_voxel::Model::new(spec["name"].as_str().unwrap_or("model"), spec["voxel_size"].as_f64().unwrap_or(0.0625) as f32, [size[0], size[1], size[2]]).expect("model");
    if let Some(p) = spec.get("palette").and_then(|p| p.as_array()) {
        for e in p {
            let color = wundur_voxel::model::parse_color(e["color"].as_str().unwrap()).unwrap();
            let kind = match e["kind"].as_str() {
                Some("emissive") => wundur_voxel::Kind::Emissive { strength: 1.0 },
                Some("glass") => wundur_voxel::Kind::Glass,
                _ => wundur_voxel::Kind::Solid,
            };
            m.add_colour(wundur_voxel::Material { name: e["name"].as_str().unwrap().into(), color, kind, roughness: 0.8 }).unwrap();
        }
    }
    let ops = spec["ops"].as_array().expect("ops").clone();
    let t = std::time::Instant::now();
    let done = wundur_voxel::edit::apply(&mut m, &ops).unwrap_or_else(|e| panic!("{e}"));
    let edits = t.elapsed();
    let mode = if args.get(3).map(String::as_str) == Some("palette") { wundur_voxel::Mode::Palette } else { wundur_voxel::Mode::Sheets };
    let t = std::time::Instant::now();
    let x = wundur_voxel::glb::export(&m, mode, 1, wundur_voxel::Seams::Closed).expect("export");
    std::fs::write(out, &x.bytes).expect("write");
    println!("{}", wundur_voxel::edit::summary(&m));
    println!("{} voxels changed in {:?}; export {:?}: {} triangles, {} quads, atlas {}x{}, {} KB", done.changed, edits, t.elapsed(), x.triangles, x.quads, x.atlas.0, x.atlas.1, x.bytes.len() / 1024);
}
