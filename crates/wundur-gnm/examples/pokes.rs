//! How far skin comes out through clothes: `cargo run --release -p wundur-gnm --example pokes -- <x.character.json>...`.
use wundur_gnm::{Gnm, Somebody, under};
use wundur_human::CharacterDoc;

fn main() {
    let gnm = Gnm::get();
    for path in std::env::args().skip(1) {
        let doc = CharacterDoc::read(path.as_ref()).unwrap();
        let doc = if doc.settings.is_googles() { doc } else { wundur_gnm::taken_in(&doc) };
        let mut s = Somebody::new(doc.settings);
        s.set(doc.settings, &doc.wear, &doc.tattoos, std::path::Path::new(&path).parent().unwrap());
        let cloth = s.human.cloth();
        let t = std::time::Instant::now();
        // What is drawn: a point with a triangle of its own.
        let mut shown = vec![false; gnm.skin];
        s.human.model.meshes[0].prims[0].indices.iter().for_each(|c| shown[gnm.corners[*c as usize] as usize] = true);
        let out = under::out_by(s.at_rest(), &cloth, &shown) * 1000.0;
        println!("{path}: {out:.1} mm out through {} triangles of cloth ({:.0} ms)", cloth.len(), t.elapsed().as_secs_f32() * 1000.0);
    }
}
