//! `cargo run -p wundur-voxel --example stats -- [--ops ops.json] <model.vox.json>...`: what
//! each model exports to: quads, and triangles with seams closed and open. With `--ops`, a list
//! of ops (a colour pass, say) is run on each model first, timed, and the result written as a
//! GLB beside it.

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let ops: Vec<serde_json::Value> = match args.iter().position(|a| a == "--ops") {
        Some(i) => {
            let path = args.remove(i + 1);
            args.remove(i);
            serde_json::from_str(&std::fs::read_to_string(path).expect("ops")).expect("ops json")
        }
        None => Vec::new(),
    };
    for path in args {
        let mut m = wundur_voxel::Model::load(std::path::Path::new(&path)).expect("model");
        if !ops.is_empty() {
            let t = std::time::Instant::now();
            let done = wundur_voxel::edit::apply(&mut m, &ops).unwrap_or_else(|e| panic!("{e}"));
            println!("{path}: {} ops in {:?}, {} voxels changed, palette now {}", ops.len(), t.elapsed(), done.changed, m.palette.len());
            for l in &done.lines {
                println!("  {l}");
            }
        }
        let closed = wundur_voxel::glb::export(&m, wundur_voxel::Mode::Sheets, 1, wundur_voxel::Seams::Closed).expect("export");
        if !ops.is_empty() {
            let glb = format!("{}.glb", path.trim_end_matches(".vox.json"));
            std::fs::write(&glb, &closed.bytes).expect("write");
            println!("wrote {glb}");
        }
        let open = wundur_voxel::glb::export(&m, wundur_voxel::Mode::Sheets, 1, wundur_voxel::Seams::Open).expect("export");
        println!("{path}: {} quads; closed {} triangles ({} close seams); open {}", closed.quads, closed.triangles, closed.seam_triangles, open.triangles);
    }
}
