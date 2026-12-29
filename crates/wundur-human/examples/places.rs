//! `cargo run -p wundur-human --release --example places -- <out dir>`: the body as it stands at
//! rest, as raw numbers, for `crates/wundur-gnm/tools` to lay on another mesh.

use std::path::Path;

use wundur_human::{Human, Settings, data::Body};

fn main() {
    let out = std::env::args().nth(1).expect("where to");
    let (out, body) = (Path::new(&out), Body::get());
    let h = Human::new(Settings::default());
    let bytes = |v: Vec<f32>| v.into_iter().flat_map(f32::to_le_bytes).collect::<Vec<u8>>();
    let whole = |v: Vec<u32>| v.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<u8>>();
    let save = |name: &str, b: Vec<u8>| std::fs::write(out.join(name), b).expect("written");
    save("places.f32", bytes(h.places().iter().flat_map(|p| p.to_array()).collect()));
    save("base.f32", bytes(body.base.iter().flat_map(|p| p.to_array()).collect()));
    save("verts.u32", whole(body.verts.iter().map(|v| *v as u32).collect()));
    save("indices.u32", whole(body.indices.clone()));
    // Each joint: its name, its parent, the positions its head is the middle of.
    let joints: Vec<_> = body.joints.iter().map(|j| serde_json::json!({ "name": j.name, "parent": j.parent, "head": j.head, "tail": j.tail })).collect();
    save("joints.json", serde_json::to_vec(&joints).unwrap());
    save("uv.f32", bytes(wundur_human::skin_uv().iter().flat_map(|p| p.to_array()).collect()));
    println!("{} positions, skin {} corners", body.base.len(), body.parts[0].len);
}
