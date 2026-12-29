//! Pictures of a character, one for each face: `cargo run --release -p wundur-gnm --example look --
//! <x.character.json, or new> <out.png> [px=900] [high=900] [view=yaw/far/down/pitch] [light=front] [clip=Idle@1.5]
//! [head=side/up/lean] [slider=value] [slot.key=value] [face ...]`. `view`'s `far` and `down` are metres: from what is
//! looked at, and how far under the eyes that is. A face is one of `FACES`, a sound (`viseme_O`), `blink:0.5`, or
//! several of `MOVES` (`Smile:0.3+Eyes wide:0.2`).

use wundur_gnm::{Does, MOVES, Somebody, moves, newcomer};
use wundur_human::{CharacterDoc, Clips};
use wundur_render::glam::Vec3;
use wundur_render::gpu::GpuRenderer;
use wundur_render::view::{FrameRenderer, FrameSpec, Orbit};
use wundur_render::{Look, Rig};

fn numbers(s: &str) -> Vec<f32> {
    s.split('/').map(|x| x.parse().unwrap_or_else(|_| panic!("{x} is no number"))).collect()
}

fn does(says: &str) -> Does {
    if let Some(of) = moves::face(&says.replace('_', " ")) {
        return Does { moves: of.to_vec(), ..Default::default() };
    }
    if let Some((name, _)) = wundur_human::mouth::SOUNDS.iter().find(|s| s.0 == says) {
        return Does { says: vec![(name, 1.0)], ..Default::default() };
    }
    if let Some(k) = says.strip_prefix("blink:") {
        return Does { shut: k.parse().unwrap(), ..Default::default() };
    }
    let one = |m: &str| -> (&'static str, f32) {
        let (name, k) = m.split_once(':').unwrap_or((m, "1"));
        (MOVES.iter().find(|x| x.0.eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("no face or move {name}")).0, k.parse().unwrap())
    };
    Does { moves: says.split('+').map(one).collect(), ..Default::default() }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut doc = if args[0] == "new" { newcomer() } else { CharacterDoc::read(args[0].as_ref()).unwrap() };
    let (mut px, mut high, mut view, mut light, mut clip, mut head, mut faces) = (900u32, 900u32, vec![0.0, 0.62, 0.03, 2.0], Rig::Front, None, vec![0.0; 3], vec![]);
    for a in &args[2..] {
        let Some((k, v)) = a.split_once('=') else { faces.push(a.as_str()); continue };
        match k {
            "px" => px = v.parse().unwrap(),
            "high" => high = v.parse().unwrap(),
            "view" => view = numbers(v),
            "light" => light = Rig::from_id(v).unwrap_or_else(|| panic!("no light {v}")),
            "clip" => clip = v.split_once('@').map(|(n, t)| (n.to_string(), t.parse::<f32>().unwrap())),
            "head" => head = numbers(v),
            _ if k.contains('.') => {
                let (slot, key) = k.split_once('.').unwrap();
                let mut j = serde_json::to_value(&doc.wear).unwrap();
                j[slot][key] = serde_json::from_str(v).unwrap_or_else(|_| v.into());
                doc.wear = serde_json::from_value(j).unwrap();
            }
            _ => assert!(doc.settings.set(k, v.parse().unwrap()), "no slider {k}"),
        }
    }
    if faces.is_empty() {
        faces.push("At rest");
    }
    let dir = std::path::Path::new(&args[0]).parent().unwrap().to_path_buf();
    let mut s = Somebody::new(doc.settings);
    s.set(doc.settings, &doc.wear, &doc.tattoos, &dir).iter().for_each(|w| println!("{w}"));
    let clips = Clips::built_in();
    let clip = clip.map(|(n, t)| (&clips, clips.list().iter().position(|c| c.0 == n).unwrap_or_else(|| panic!("{:?}", clips.list())), t));
    let (mut gpu, mut sheet) = (GpuRenderer::default(), image::RgbaImage::new(px * faces.len() as u32, high));
    for (i, f) in faces.iter().enumerate() {
        s.act(does(f));
        let o = Orbit { yaw: view[0], pitch: view.get(3).copied().unwrap_or(2.0), distance: view[1], target: s.face_at() - Vec3::Y * view[2] };
        let scene = match clip {
            Some(c) => s.pose_looking(c, [head[0], head[1], head[2]].map(f32::to_radians)),
            None => s.human.pose(None),
        };
        let p = gpu.render(&s.human.model, &scene, &o.camera(), &FrameSpec { width: px, height: high, look: Look { light, ..Default::default() }, best: true });
        image::imageops::replace(&mut sheet, &p, i64::from(i as u32 * px), 0);
    }
    sheet.save(&args[1]).unwrap();
}
