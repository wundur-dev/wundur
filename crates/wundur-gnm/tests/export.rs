//! Somebody on Google's model as a file for a game: what is in it is what the maker's tab shows.

use std::path::Path;

use wundur_gnm::{Does, FACES, Gnm, Somebody, export, moves, newcomer};
use wundur_human::export::{EYES, Options, SKELETON};
use wundur_human::mouth::SOUNDS;
use wundur_human::{BLINK, CharacterDoc, Clips, Human};
use wundur_render::glam::{Vec2, Vec3, Vec4, Vec4Swizzles};
use wundur_render::gltf::{Model, Prim, Texture};
use wundur_render::pose;

fn of(doc: &CharacterDoc) -> Somebody {
    let mut s = Somebody::new(doc.settings);
    s.set(doc.settings, &doc.wear, &doc.tattoos, Path::new(""));
    assert!(s.is_googles());
    s
}

/// Somebody with all that is drawn: a border, a line along the jaw and one between the lips.
fn drawn() -> CharacterDoc {
    let mut doc = newcomer();
    for (id, v) in [("masculine", 0.0), ("outline", 0.5), ("gnm_line", 1.0), ("paint_lip_line", 1.0), ("eye_light", 0.8), ("gnm_smile", 0.15), ("natural_joints", 0.0)] {
        assert!(doc.settings.set(id, v), "{id}");
    }
    for (slot, id) in [("lashes", "eyelashes01"), ("top", "base_top"), ("bottom", "base_bottom"), ("shoes", "base_boots"), ("outer", "base_jacket")] {
        doc.wear.put(slot, Some(id));
    }
    doc
}

/// All there is of them, with no animation.
fn whole() -> Options {
    Options { helpers: false, ..Options::default() }
}

fn file(doc: &CharacterDoc, s: &mut Somebody, o: &Options) -> Model {
    export::model(doc, s, &Clips::built_in(), o)
}

/// What a file is made of, by the names of its meshes.
fn parts(m: &Model) -> Vec<&str> {
    m.nodes.iter().filter(|n| n.mesh.is_some()).map(|n| n.name.as_str()).collect()
}

fn part<'a>(m: &'a Model, name: &str) -> &'a Prim {
    let node = m.node(name).unwrap_or_else(|| panic!("there is no {name}"));
    &m.meshes[m.nodes[node].mesh.unwrap()].prims[0]
}

/// The skin the tab draws.
fn skin(s: &Somebody) -> &Prim {
    &s.human.model.meshes[0].prims[0]
}

/// Another part of what it draws, by its material's name.
fn shown<'a>(s: &'a Somebody, material: &str) -> &'a Prim {
    let m = &s.human.model;
    m.meshes[0].prims.iter().find(|p| p.material.is_some_and(|i| m.materials[i].name == material)).unwrap_or_else(|| panic!("the tab draws no {material}"))
}

fn triangles(p: &Prim) -> &[[u32; 3]] {
    p.indices.as_chunks::<3>().0
}

/// A picture's colour at a place, in linear light: between the four texels round it.
fn color(t: &Texture, uv: Vec2) -> Vec3 {
    let (w, h, px) = &t.levels[0];
    let at = uv * Vec2::new(*w as f32, *h as f32) - 0.5;
    let (from, k) = (at.floor(), at - at.floor());
    let texel = |x: f32, y: f32| {
        let i = ((from.y + y).clamp(0.0, *h as f32 - 1.0) as usize * *w as usize + (from.x + x).clamp(0.0, *w as f32 - 1.0) as usize) * 4;
        Vec3::from(std::array::from_fn(|c| linear(f32::from(px[i + c]) / 255.0)))
    };
    texel(0.0, 0.0).lerp(texel(1.0, 0.0), k.x).lerp(texel(0.0, 1.0).lerp(texel(1.0, 1.0), k.x), k.y)
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// How far two colours are from each other as one sees them, 255 being black from white.
fn unlike(a: Vec3, b: Vec3) -> f32 {
    let seen = |c: f32| if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 } * 255.0;
    (0..3).map(|c| (seen(a[c]) - seen(b[c])).abs()).fold(0.0, f32::max)
}

/// The middle of what a triangle's corners have.
fn middle<T: Copy + std::iter::Sum<T> + std::ops::Div<f32, Output = T>>(of: &[T], t: [u32; 3]) -> T {
    t.iter().map(|c| of[*c as usize]).sum::<T>() / 3.0
}

fn picture<'a>(m: &'a Model, p: &Prim) -> &'a Texture {
    let t = m.materials[p.material.unwrap()].base_tex.as_ref().expect("it has a picture");
    m.images[t.image.unwrap()].as_ref().unwrap()
}

#[test]
fn a_file_has_the_parts_one_of_ours_has_and_only_what_an_engine_can_draw() {
    let doc = drawn();
    let mut s = of(&doc);
    let m = file(&doc, &mut s, &whole());
    let ours = CharacterDoc { settings: doc.settings.with("gnm", 0.0), ..doc.clone() };
    let mut human = Human::new(ours.settings);
    human.dress(&ours.wear);
    let same = wundur_human::export::model(&mut human, &Clips::built_in(), None, &whole());
    // (The light in their eyes is painted: the water that would glint over it isn't to be seen.)
    assert_eq!(parts(&m), parts(&same).into_iter().filter(|p| *p != "Eye water").collect::<Vec<_>>());
    for (p, name) in parts(&m).into_iter().map(|n| (part(&m, n), n)) {
        assert!(!p.indices.is_empty() && p.uv0.is_some() && p.normals.is_some() && p.joints.is_some(), "{name}");
        assert!(p.colors.is_none(), "{name}: no engine's own material looks at colours in corners");
        assert_eq!(m.materials[p.material.unwrap()].name, name);
    }
    // No picture lies in it that nothing shows.
    for i in (0..m.images.len()).filter(|i| m.images[*i].is_some()) {
        assert!(m.materials.iter().any(|m| [&m.base_tex, &m.mr_tex, &m.normal_tex, &m.occlusion_tex, &m.emissive_tex].into_iter().flatten().any(|t| t.image == Some(i))), "picture {i}");
    }
}

#[test]
fn it_rests_in_a_t_on_the_floor_and_its_eyes_turn_in_their_sockets() {
    let doc = drawn();
    let mut s = of(&doc);
    let m = file(&doc, &mut s, &whole());
    assert!(m.roots.len() == 1 && m.nodes[m.roots[0]].name == SKELETON);
    let rest = pose::world_at(&m, usize::MAX, 0.0);
    let at = |n: &str| rest[m.node(n).unwrap_or_else(|| panic!("no {n}"))].w_axis.truncate();
    for (a, b, to) in [("LeftArm", "LeftHand", Vec3::X), ("RightArm", "RightHand", Vec3::NEG_X), ("LeftUpLeg", "LeftFoot", Vec3::NEG_Y)] {
        let way = (at(&format!("mixamorig:{b}")) - at(&format!("mixamorig:{a}"))).normalize();
        assert!(way.dot(to) > 0.97, "{a}: {way}");
    }
    let low = parts(&m).iter().flat_map(|n| &part(&m, n).positions).map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(low.abs() < 1e-3, "{low}");
    // Each eye's bone is in the middle of that eye, where Google's model has it.
    let up = part(&m, "Body").positions.iter().map(|p| p.y).fold(f32::MIN, f32::max) - skin(&s).positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    for (name, middle) in EYES.iter().zip(&s.at_rest()[s.at_rest().len() - 2..]) {
        assert!(at(name).distance(*middle + Vec3::Y * up) < 1e-3, "{name}: {} and {middle}", at(name));
        let i = m.node(name).unwrap();
        assert!(m.skins[0].joints.contains(&i) && m.nodes[m.node("mixamorig:Head").unwrap()].children.contains(&i));
    }
    let eyes = part(&m, "Eyes");
    let on: std::collections::BTreeSet<u16> = eyes.joints.as_ref().unwrap().iter().map(|j| j[0]).collect();
    assert_eq!(on.len(), 2, "each turns with a bone of its own");
}

#[test]
fn it_moves_in_a_clip_as_in_the_tab() {
    let doc = drawn();
    let mut s = of(&doc);
    let clips = Clips::built_in();
    let walk = clips.list().iter().position(|c| c.0 == "Walk").unwrap();
    let m = export::model(&doc, &mut s, &clips, &Options { clips: vec![walk], ..Options::default() });
    let there = pose::pose(&m, Some((0, 0.5)));
    let fitted = s.human.fit_clip(&clips, walk, None);
    let here = s.human.pose_fitted(&clips, walk, 0.5, &fitted);
    let off = |p: &Vec3| here.pos.iter().map(|q| q.distance_squared(*p)).fold(f32::MAX, f32::min).sqrt();
    let worst = there.pos.iter().step_by(60).map(off).fold(0.0, f32::max);
    assert!(worst < 0.02, "{worst}");
}

/// The shapes a file has, in their order, and what each has a face do.
fn all_shapes() -> Vec<(&'static str, Does)> {
    let sounds = SOUNDS.iter().map(|(n, ..)| (*n, Does { says: vec![(*n, 1.0)], ..Default::default() }));
    let faces = FACES.iter().filter(|f| !f.1.is_empty()).map(|(n, of)| (*n, Does { moves: of.to_vec(), ..Default::default() }));
    [(BLINK, Does { shut: 1.0, ..Default::default() })].into_iter().chain(sounds).chain(faces).collect()
}

#[test]
fn a_face_does_in_the_file_what_it_does_in_the_tab() {
    let doc = drawn();
    let mut s = of(&doc);
    let m = file(&doc, &mut s, &whole());
    let all = all_shapes();
    let names: Vec<&str> = all.iter().map(|a| a.0).collect();
    for n in ["Body", "Brows", "Lashes", "Mouth"] {
        assert_eq!(part(&m, n).shapes.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), names, "{n}");
    }
    assert!(["Eyes", "Hair", "Top"].iter().all(|n| part(&m, n).shapes.is_empty()));
    // It was moved up or down to stand on the floor in its T, and its head by nothing else.
    let rest: Vec<Vec3> = skin(&s).positions.clone();
    let top = |all: &[Vec3]| all.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let up = Vec3::Y * (top(&part(&m, "Body").positions) - top(&rest));
    for (name, does) in &all {
        s.act(does.clone());
        for (of, tab) in [("Body", vec![skin(&s)]), ("Mouth", vec![shown(&s, "mouth"), shown(&s, "cheeks")])] {
            let p = part(&m, of);
            let shape = p.shapes.iter().find(|s| s.name == *name).unwrap();
            let head: Vec<Vec3> = tab.iter().flat_map(|p| &p.positions).map(|p| *p + up).filter(|p| p.y > 1.45).collect();
            let far = |i: usize| head.iter().map(|q| q.distance_squared(p.positions[i] + shape.positions[i])).fold(f32::MAX, f32::min).sqrt();
            let worst = (0..p.positions.len()).filter(|i| p.positions[*i].y > 1.52).step_by(23).map(far).fold(0.0, f32::max);
            assert!(worst < 3e-4, "{of}, {name}: {worst}");
            assert!(*name == BLINK && of == "Mouth" || shape.positions.iter().any(|d| d.length() > 0.001), "{of} doesn't move for {name}");
        }
    }
    // With no shape on it is their face at rest: the small smile they have.
    s.act(Does::default());
    assert!(skin(&s).positions == rest);
}

#[test]
fn a_file_has_the_faces_that_are_asked_for() {
    let doc = drawn();
    let mut s = of(&doc);
    let names = |m: &Model, n: &str| part(m, n).shapes.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    let some = file(&doc, &mut s, &Options { speech: false, faces: Some(vec!["shocked".into(), "Glaring".into()]), ..whole() });
    assert_eq!(names(&some, "Body"), [BLINK, "Glaring", "Shocked"]);
    // Where nothing opens a mouth, there is nothing behind the lips.
    let quiet = file(&doc, &mut s, &Options { speech: false, faces: Some(vec![]), ..whole() });
    assert!(names(&quiet, "Body") == [BLINK] && quiet.node("Mouth").is_none());
}

/// Colours in its corners darken Google's skin just inside the lips and behind the lids, and are all there is
/// of the mouth. No engine's own material looks at them, so a file has them in its pictures.
#[test]
fn its_pictures_have_the_colours_the_tab_draws() {
    let doc = drawn();
    let mut s = of(&doc);
    let m = file(&doc, &mut s, &whole());
    let (body, tab) = (part(&m, "Body"), skin(&s));
    let (uv, was) = (body.uv0.as_ref().unwrap(), tab.uv0.as_ref().unwrap());
    let (there, here) = (picture(&m, body), picture(&s.human.model, tab));
    let colors = tab.colors.as_ref().unwrap();
    assert_eq!(triangles(body).len(), triangles(tab).len());
    let (mut dark, mut plain) = (vec![], vec![]);
    for (t, was_t) in triangles(body).iter().zip(triangles(tab)) {
        let by = middle(colors, *was_t).xyz();
        let to = color(here, middle(was, *was_t)) * by;
        let off = unlike(color(there, middle(uv, *t)), to);
        if by.min_element() < 0.999 { dark.push(off) } else { plain.push(off) }
    }
    let worst = |all: &[f32]| all.iter().copied().fold(0.0, f32::max);
    let usual = |all: &[f32]| all.iter().sum::<f32>() / all.len() as f32;
    assert!(dark.len() > 1000, "{}", dark.len());
    // (A few at the corners of the mouth reach across half the picture: no two pixels there are alike.)
    let far = dark.iter().filter(|off| **off > 15.0).count();
    assert!(usual(&dark) < 1.5 && far < 6, "dark ones are off by {:.1}, {far} of them far", usual(&dark));
    assert!(worst(&plain) < 1.5, "others are off by {:.1}", worst(&plain));

    // The mouth: its teeth, gums and tongue, then the inside of the cheeks.
    let mouth = part(&m, "Mouth");
    let (uv, there) = (mouth.uv0.as_ref().unwrap(), picture(&m, mouth));
    let of: Vec<(&Prim, [u32; 3])> = ["mouth", "cheeks"].iter().flat_map(|n| { let p = shown(&s, n); triangles(p).iter().map(move |t| (p, *t)) }).collect();
    assert_eq!(triangles(mouth).len(), of.len());
    let mut off = vec![];
    for (t, (p, was)) in triangles(mouth).iter().zip(of) {
        let colors: Vec<Vec4> = was.iter().map(|c| p.colors.as_ref().unwrap()[*c as usize]).collect();
        for (at, k) in [(Vec3::splat(1.0 / 3.0), 1.0f32), (Vec3::X, 1.0), (Vec3::new(0.5, 0.5, 0.0), 1.0)] {
            let to = (0..3).map(|c| colors[c].xyz() * at[c]).sum::<Vec3>() * k;
            let on = (0..3).map(|c| uv[t[c] as usize] * at[c]).sum::<Vec2>();
            off.push(unlike(color(there, on), to));
        }
    }
    assert!(usual(&off) < 3.0 && worst(&off) < 16.0, "the mouth is off by {:.1}, at worst {:.1}", usual(&off), worst(&off));
}

/// Which part is in front, from a side of them, each three millimetres: with this shape on, if any.
fn seen_from(m: &Model, yaw: f32, below: f32, shape: Option<&str>) -> Vec<usize> {
    const CELL: f32 = 0.003;
    let (wide, high) = (640usize, 640usize);
    let (sin, cos) = yaw.to_radians().sin_cos();
    let (mut depth, mut on) = (vec![f32::MIN; wide * high], vec![usize::MAX; wide * high]);
    for (k, name) in parts(m).iter().enumerate() {
        let p = part(m, name);
        let by = p.shapes.iter().find(|s| Some(s.name.as_str()) == shape);
        let place = |i: usize| p.positions[i] + by.map_or(Vec3::ZERO, |s| s.positions[i]);
        let at: Vec<Vec3> = (0..p.positions.len()).map(place).map(|p| Vec3::new((p.x * cos - p.z * sin) / CELL + wide as f32 / 2.0, p.y / CELL, p.x * sin + p.z * cos)).collect();
        for t in triangles(p) {
            let [a, b, c] = t.map(|i| at[i as usize]);
            let area = (b - a).truncate().perp_dot((c - a).truncate());
            if area <= 1e-6 {
                continue;
            }
            let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
            for y in lo.y.max(0.0) as usize..=(hi.y as usize).min(high - 1) {
                for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(wide - 1) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let k3 = [(b, c), (c, a), (a, b)].map(|(u, v)| (u.truncate() - q).perp_dot(v.truncate() - q) / area);
                    let z = a.z * k3[0] + b.z * k3[1] + c.z * k3[2];
                    if k3.iter().all(|k| *k >= 0.0) && z > depth[y * wide + x] && q.y * CELL < below {
                        (depth[y * wide + x], on[y * wide + x]) = (z, k);
                    }
                }
            }
        }
    }
    on
}

#[test]
fn a_light_file_is_as_light_as_asked_and_nothing_comes_through() {
    let doc = drawn();
    let mut s = of(&doc);
    let full = file(&doc, &mut s, &whole());
    let all = |m: &Model| m.meshes.iter().map(|m| m.prims[0].indices.len() / 3).sum::<usize>();
    let body = |m: &Model| parts(m).iter().position(|n| *n == "Body").unwrap();
    for most in [50_000, 25_000, 18_000] {
        let light = file(&doc, &mut s, &Options { triangles: Some(most), ..whole() });
        assert_eq!(parts(&light), parts(&full));
        assert!((most * 9 / 10..most * 51 / 50).contains(&all(&light)), "{} of {most}", all(&light));
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            let (was, is) = (seen_from(&full, yaw, 1.35, None), seen_from(&light, yaw, 1.35, None));
            let through = was.iter().zip(&is).filter(|(was, is)| **is == body(&light) && **was != body(&full) && **was != usize::MAX).count();
            let cloth = was.iter().filter(|w| **w != body(&full) && **w != usize::MAX).count();
            assert!(through * 500 < cloth, "{most}, from {yaw}: skin through {through} of {cloth} places of cloth");
        }
        // The lids shut over the eyes, from in front.
        let eyes = |m: &Model, shape| seen_from(m, 0.0, 2.0, shape).into_iter().filter(|k| parts(m).get(*k) == Some(&"Eyes")).count();
        let (was, open, shut) = (eyes(&full, None), eyes(&light, None), eyes(&light, Some(BLINK)));
        assert!(was > 20 && open * 10 > was * 8 && shut == 0, "{most}: {open} of {was} open, {shut} shut");
    }
}

#[test]
fn without_the_bones_that_help_the_others_hold_its_skin() {
    let mut doc = drawn();
    assert!(doc.settings.set("natural_joints", 1.0));
    let mut s = of(&doc);
    let was = skin(&s).joints.clone();
    let with = file(&doc, &mut s, &Options { speech: false, faces: Some(vec![]), helpers: true, ..Options::default() });
    let without = file(&doc, &mut s, &Options { speech: false, faces: Some(vec![]), ..whole() });
    let helps = |m: &Model| m.nodes.iter().filter(|n| n.name.starts_with("Helper_")).count();
    assert!(helps(&with) > 10 && helps(&without) == 0, "{} {}", helps(&with), helps(&without));
    assert!(part(&without, "Body").joints.as_ref().unwrap().iter().flatten().all(|j| (*j as usize) < without.skins[0].joints.len()));
    // Whoever is shown in the tab is still who they were.
    assert!(s.settings().of("natural_joints") == 1.0 && skin(&s).joints == was);
}

#[test]
fn what_is_written_says_whose_it_is_and_who_they_are() {
    let dir = std::env::temp_dir().join(format!("wundur-gnm-export-{}", std::process::id()));
    let doc = drawn();
    let mut s = of(&doc);
    let to = dir.join("Ada.glb");
    // Nothing in it speaks or has a face: the body itself is Google's.
    let o = Options { triangles: Some(25_000), texture: 256, speech: false, faces: Some(vec![]), ..whole() };
    let done = export::write(&doc, &mut s, &Clips::built_in(), &to, &o).unwrap();
    assert!(done.files[0] == to && wundur_human::export::ours(&to) && done.meshes.iter().any(|m| m.0 == "Body"));
    let said = std::fs::read_to_string(&done.files[1]).unwrap();
    assert!(["Copyright 2026 Google LLC", "TERMS AND CONDITIONS FOR USE", "Copyright (c) 2022 Salvador Medina", "body"].iter().all(|x| said.contains(x)), "{said}");
    let bytes = std::fs::read(&to).unwrap();
    let long = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + long]).unwrap();
    let who: CharacterDoc = serde_json::from_value(json["asset"]["extras"]["character"].clone()).unwrap();
    assert!(who == doc && json["materials"].as_array().unwrap().iter().any(|m| m["name"] == "Body"));
    // What isn't there for them is said, and nothing written.
    let no = dir.join("Bo.glb");
    let why = export::write(&doc, &mut s, &Clips::built_in(), &no, &Options { capture: true, ..o }).unwrap_err();
    assert!(why.contains("face capture") && !no.exists(), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_of_ours_is_written_as_ever() {
    let mut doc = wundur_human::people::person("Nora").unwrap().instead_of(&CharacterDoc::default());
    doc.faces.insert("Sly".into(), [("browDown".to_string(), 0.4)].into());
    let o = Options { triangles: Some(9_000), texture: 64, ..Options::default() };
    let mut human = Human::new(doc.settings);
    human.own_faces(&doc.faces);
    human.dress(&doc.wear);
    let same = wundur_human::export::model(&mut human, &Clips::built_in(), Some(&doc.motion), &o);
    let mut s = Somebody::new(doc.settings);
    s.set(doc.settings, &doc.wear, &doc.tattoos, Path::new(""));
    let m = file(&doc, &mut s, &o);
    let bytes = |m: &Model| wundur_render::glb::write(m, "", serde_json::json!({})).unwrap();
    assert!(bytes(&m) == bytes(&same));
}

/// Somebody's own faces are made of the moves Google's model has, or of its whole faces.
#[test]
fn faces_of_ones_own_are_shapes_of_a_file() {
    let mut doc = drawn();
    doc.faces.insert("Mood_Happy".into(), [("Smile".to_string(), 0.7), ("Cheeks raised".to_string(), 0.3)].into());
    doc.faces.insert("Mood_Angry".into(), [("Glaring".to_string(), 1.0)].into());
    let mut s = of(&doc);
    let m = file(&doc, &mut s, &Options { speech: false, faces: Some(vec!["Mood_Happy".into(), "Mood_Angry".into()]), ..whole() });
    let body = part(&m, "Body");
    assert_eq!(body.shapes.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), [BLINK, "Mood_Angry", "Mood_Happy"]);
    let same = file(&doc, &mut s, &Options { speech: false, faces: Some(vec!["Glaring".into()]), ..whole() });
    assert!(body.shapes[1].positions == part(&same, "Body").shapes[1].positions);
    let gnm = Gnm::get();
    assert!(gnm.skin > 0 && moves::face("Glaring").is_some());
}
