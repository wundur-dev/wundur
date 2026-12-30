//! Somebody on Google's model from their settings to a model to draw.

use std::path::Path;

use wundur_gnm::data::Part;
use wundur_gnm::{Does, FACES, Gnm, Somebody, moves, newcomer, taken_in, under};
use wundur_human::mouth::SOUNDS;
use wundur_human::{CharacterDoc, Human, Settings};
use wundur_render::glam::Vec3;

fn far(a: &[Vec3], b: &[Vec3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max)
}

fn of(doc: &CharacterDoc) -> Somebody {
    let mut s = Somebody::new(doc.settings);
    s.set(doc.settings, &doc.wear, &doc.tattoos, Path::new(""));
    assert!(s.is_googles());
    s
}

/// A drawn character of ours, whose slim jaw and small mouth no teeth of GNM's were made for.
fn drawn() -> CharacterDoc {
    let mut doc = newcomer();
    for (id, v) in [("masculine", 0.0), ("head", 0.4), ("eye_size", 0.8), ("jaw_taper", 0.7), ("chin_width", -0.6), ("mouth_width", -0.3), ("lower_lip", 0.5), ("upper_lip", 0.3), ("mouth_height", 0.3), ("gnm_face", 0.45), ("gnm_jaw", 1.0)] {
        assert!(doc.settings.set(id, v), "{id}");
    }
    doc
}

fn wears(face: &str) -> Does {
    Does { moves: moves::face(face).unwrap().to_vec(), ..Default::default() }
}

/// Every face there is, and every sound.
fn everything() -> Vec<(&'static str, Does)> {
    let sounds = SOUNDS.iter().map(|(name, ..)| (*name, Does { says: vec![(*name, 1.0)], ..Default::default() }));
    FACES.iter().map(|(name, _)| (*name, wears(name))).chain(sounds).chain([("shut", Does { shut: 1.0, ..Default::default() })]).collect()
}

fn skin(s: &Somebody) -> &[Vec3] {
    &s.human.model.meshes[0].prims[0].positions
}

/// Where GNM's points are drawn: the skin's, and the mouth's.
fn points(s: &Somebody) -> (Vec<Vec3>, Vec<Vec3>) {
    let gnm = Gnm::get();
    let mut at = vec![Vec3::ZERO; gnm.skin];
    gnm.corners.iter().zip(skin(s)).for_each(|(p, to)| at[*p as usize] = *to);
    (at, s.human.model.meshes[0].prims.iter().find(|p| p.positions.len() == gnm.parts.len()).unwrap().positions.clone())
}

/// What is met first from `p` along an axis (0 to 2, `up` or down it): how far off, whether from inside, and
/// whether it is the skin outside, not that in the mouth and behind the eyes.
fn met(skin: &[Vec3], p: Vec3, axis: usize, up: bool) -> Option<(f32, bool, bool)> {
    let gnm = Gnm::get();
    let turned = |v: Vec3| { let v = v - p; let v = [v.x, v.y, v.z]; Vec3::new(v[(axis + 1) % 3], v[(axis + 2) % 3], if up { v[axis] } else { -v[axis] }) };
    let mut first: Option<(f32, bool, bool)> = None;
    for t in gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)) {
        if skin[t[0]].distance_squared(p) > 0.01 {
            continue;
        }
        let [a, b, c] = t.map(|v| turned(skin[v]));
        let (u, v, w) = (b.x * c.y - b.y * c.x, c.x * a.y - c.y * a.x, a.x * b.y - a.y * b.x);
        let all = u + v + w;
        if all == 0.0 || (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
            continue;
        }
        let z = (a.z * u + b.z * v + c.z * w) / all;
        if z > 0.0 && first.is_none_or(|f| z < f.0) {
            first = Some((z, (all > 0.0) == up, !t.iter().all(|v| gnm.is_inside(*v))));
        }
    }
    first
}

#[test]
fn somebody_new_and_a_copy_of_ours_can_be_drawn_and_go_back_to_ours() {
    let mut s = of(&newcomer());
    let ours = CharacterDoc::default();
    s.set(ours.settings, &ours.wear, &ours.tattoos, Path::new(""));
    assert!(!s.is_googles() && s.at_rest().is_empty());
    let mut only = Human::new(ours.settings);
    only.dress(&ours.wear);
    only.paint();
    assert!(far(skin(&s), &only.model.meshes[0].prims[0].positions) < 1e-6);
    assert!(s.human.model.materials[0].drawn.is_none() && s.human.model.materials[0].roughness == only.model.materials[0].roughness);
    assert_eq!(s.human.model.meshes[0].prims.len(), only.model.meshes[0].prims.len());
}

#[test]
fn a_draft_is_like_what_is_made_and_leaves_nothing_behind() {
    let doc = newcomer();
    let mut s = of(&doc);
    let was = skin(&s).to_vec();
    let other = doc.settings.with("jaw_width", 0.8).with("waist", -0.5);
    assert!(s.draft(other, &doc.wear));
    let drafted = skin(&s).to_vec();
    assert!(far(&drafted, &was) > 0.002);
    s.set(other, &doc.wear, &[], Path::new(""));
    assert!(far(&drafted, skin(&s)) < 0.01, "{}", far(&drafted, skin(&s)));
    // What is only painted isn't drafted.
    assert!(!s.draft(other.with("tone", 0.9), &doc.wear));
    assert!(s.draft(doc.settings, &doc.wear));
    s.set(doc.settings, &doc.wear, &[], Path::new(""));
    assert!(far(skin(&s), &was) < 1e-4, "{}", far(skin(&s), &was));
}

#[test]
fn a_face_moves_and_goes_back_and_is_no_part_of_who_they_are() {
    let doc = newcomer();
    let mut s = of(&doc);
    let was = skin(&s).to_vec();
    s.act(wears("Happy"));
    assert!(far(skin(&s), &was) > 0.005);
    s.set(doc.settings.with("tone", 0.9), &doc.wear, &[], Path::new(""));
    assert!(far(skin(&s), &was) > 0.005);
    s.act(Does::default());
    s.set(doc.settings, &doc.wear, &[], Path::new(""));
    assert_eq!(skin(&s), was);
}

#[test]
fn a_line_along_the_jaw_and_a_smile_make_nobody_anew() {
    let doc = newcomer();
    let mut s = of(&doc);
    let was = s.at_rest().as_ptr();
    s.set(doc.settings.with("gnm_line", 0.5).with("gnm_smile", 1.0), &doc.wear, &[], Path::new(""));
    assert!(s.human.model.materials[0].drawn.is_some() && s.at_rest().as_ptr() == was);
    s.set(doc.settings, &doc.wear, &[], Path::new(""));
    assert!(s.human.model.materials[0].drawn.is_none() && s.at_rest().as_ptr() == was);
}

#[test]
fn a_character_of_ours_keeps_their_shape_when_asked_to() {
    let theirs = Settings::default().with("jaw_width", 0.8).with("weight", 0.7).with("nose_length", 0.5);
    let mut copy = taken_in(&CharacterDoc { settings: theirs, ..Default::default() });
    for (id, v) in [("gnm_face", 1.0), ("gnm_body", 1.0), ("gnm_jaw", 0.0)] {
        copy.settings.set(id, v);
    }
    let much = far(of(&copy).human.places(), Human::new(theirs).places());
    assert!(much < 1e-3, "{much}");
}

#[test]
fn a_defined_jaw_stands_out_and_leaves_the_face_as_it_is() {
    let doc = newcomer();
    let with = |k: f32| points(&of(&CharacterDoc { settings: doc.settings.with("gnm_jaw", k), ..doc.clone() })).0;
    let (soft, defined) = (with(0.0), with(1.0));
    let gnm = Gnm::get();
    let eyes = gnm.points[gnm.points.len() - 1].y;
    let (mut face, mut jaw) = (0.0f32, 0.0f32);
    for (i, (a, b)) in soft.iter().zip(&defined).enumerate().filter(|x| gnm.from_inside[x.0] > 2) {
        let (at, by) = (gnm.points[i], a.distance(*b));
        if at.y > eyes - 0.045 && at.y < eyes + 0.06 && at.z > 0.08 { face = face.max(by) }
        if at.y < eyes - 0.07 && at.y > eyes - 0.14 { jaw = jaw.max(by) }
    }
    assert!(jaw > 0.004 && face < 0.004, "jaw {jaw}, face {face}");
}

#[test]
fn teeth_stay_behind_the_lips_and_all_of_a_mouth_in_the_jaw_in_every_face() {
    let gnm = Gnm::get();
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let mut s = of(&doc);
        for (face, does) in everything() {
            s.act(does);
            let (skin, mouth) = points(&s);
            let hard = || mouth.iter().zip(&gnm.parts).filter(|p| *p.1 != Part::Tongue).step_by(3);
            // In front of the lips: nothing is before it, and right behind it they are.
            let out = hard().filter(|p| met(&skin, *p.0, 2, true).is_none()).filter_map(|p| met(&skin, *p.0, 2, false)).filter(|m| !m.1 && m.2 && m.0 < 0.012).map(|m| m.0).fold(0.0, f32::max) * 1000.0;
            assert!(out < 0.7, "{name}, {face}: {out:.1} mm out of the lips");
            // Through a cheek or the jaw: to its side there is no more skin. Beside front teeth there is none when
            // a mouth is open.
            let front = mouth.iter().map(|p| p.z).fold(f32::MIN, f32::max);
            let through = hard().filter(|p| p.0.z < front - 0.016 && met(&skin, *p.0, 0, p.0.x > 0.0).is_none()).filter(|p| met(&skin, *p.0, 0, p.0.x < 0.0).is_some_and(|m| !m.1 && m.2)).count();
            assert_eq!(through, 0, "{name}, {face}: points of the mouth through the skin");
        }
    }
}

#[test]
fn a_drawn_characters_teeth_and_lips_are_whole() {
    let gnm = Gnm::get();
    let doc = drawn();
    let plain = CharacterDoc { settings: doc.settings.with("gnm_face", 0.0).with("gnm_jaw", 0.0), ..doc.clone() };
    let ((skin, mouth), (skin_was, mouth_was)) = (points(&of(&doc)), points(&of(&plain)));
    // How much longer or shorter what joins two points is than on the person of GNM's nearest to them.
    let much = |now: &[Vec3], was: &[Vec3], a: usize, b: usize| now[a].distance(now[b]) / was[a].distance(was[b]).max(3e-4);
    let teeth: Vec<f32> = gnm.mouth.iter().map(|t| t.map(|v| v as usize - gnm.skin)).filter(|t| t.iter().all(|v| gnm.parts[*v] == Part::Tooth)).flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)]).map(|(a, b)| much(&mouth, &mouth_was, a, b)).collect();
    let (least, most) = (teeth.iter().copied().fold(f32::MAX, f32::min), teeth.iter().copied().fold(0.0, f32::max));
    let front = mouth_was.iter().fold(Vec3::splat(f32::MIN), |a, b| a.max(*b));
    let middle = Vec3::new(0.0, mouth_was.iter().map(|p| p.y).sum::<f32>() / mouth_was.len() as f32, front.z);
    let lips = (0..gnm.skin).filter(|v| gnm.from_inside[*v] <= 4 && skin_was[*v].distance(middle) < 0.05).flat_map(|v| gnm.beside[v].iter().map(move |b| (v, *b as usize))).map(|(a, b)| much(&skin, &skin_was, a, b)).fold(0.0, f32::max);
    assert!(least > 0.55 && most < 1.2, "teeth from {least:.2} to {most:.2} times as large");
    assert!(lips < 2.5, "lips torn {lips:.2} times as far");
}

#[test]
fn shut_eyes_are_covered_and_brows_stay_over_the_skin() {
    let gnm = Gnm::get();
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let mut s = of(&doc);
        // How much of what is before the irises is open: nothing of the skin is met on the way out.
        let open = |s: &Somebody| {
            let (skin, _) = points(s);
            let [left, right] = s.human.pupils();
            let at = [left, right].into_iter().flat_map(|p| (-5..=5).flat_map(move |x| (-4..=4).map(move |y| p + Vec3::new(x as f32, y as f32, 0.0) * 0.001 - Vec3::Z * 0.004)));
            at.filter(|p| met(&skin, *p, 2, true).is_none()).count()
        };
        assert!(open(&s) > 60, "{name}: {} open", open(&s));
        let (ours, tris) = {
            let mut only = Human::new(doc.settings.with("gnm", 0.0));
            only.dress(&doc.wear);
            let p = &only.model.meshes[0].prims[only.parts().iter().position(|p| *p == "brows").unwrap()];
            (p.positions.clone(), p.indices.as_chunks::<3>().0.to_vec())
        };
        for (face, does) in everything() {
            s.act(does.clone());
            if does.shut == 1.0 {
                assert_eq!(open(&s), 0, "{name}: open when shut");
            }
            let (skin, _) = points(&s);
            let at = s.human.parts().iter().position(|p| *p == "brows").unwrap();
            let brows = &s.human.model.meshes[0].prims[at].positions;
            let mut out = vec![Vec3::Z; gnm.skin];
            gnm.corners.iter().zip(s.human.model.meshes[0].prims[0].normals.as_ref().unwrap()).for_each(|(p, n)| out[*p as usize] = *n);
            // How deep in the skin, straight in.
            let deep = |p: &Vec3| { let i = (0..skin.len()).filter(|i| !gnm.is_inside(*i)).min_by(|a, b| skin[*a].distance_squared(*p).total_cmp(&skin[*b].distance_squared(*p))).unwrap(); (skin[i] - *p).dot(out[i]) * 1000.0 };
            let deepest = brows.iter().step_by(3).map(deep).fold(f32::MIN, f32::max);
            assert!(deepest < 0.3, "{name}, {face}: brows {deepest:.1} mm under the skin");
            // Nor are they pulled out of shape: how much further apart two places beside each other are than on our own body.
            let longer = tris.iter().flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)]).map(|(a, b)| (brows[*a as usize].distance(brows[*b as usize]) - ours[*a as usize].distance(ours[*b as usize])) * 1000.0).fold(0.0, f32::max);
            assert!(longer < 4.5, "{name}, {face}: brows pulled {longer:.1} mm longer");
        }
    }
}

/// On our own lids it is part of the water, and goes with them: GNM's are elsewhere, and go their own way.
#[test]
fn the_lids_shade_wet_eyes_as_they_do_dry_ones() {
    let picture = |wet: f32| {
        let mut doc = newcomer();
        assert!(doc.settings.set("gnm_real", 0.0) && doc.settings.set("eye_wet", wet));
        let s = of(&doc);
        let model = &s.human.model;
        let part = |slot: &str| s.human.parts().iter().position(|p| *p == slot).map(|i| &model.meshes[0].prims[i]);
        assert_eq!(part("eye_water").is_some(), wet > 0.0);
        if let Some(water) = part("eye_water") {
            let off = |p: Vec3| s.human.pupils().map(|m| (p - m).truncate().length()).into_iter().fold(f32::MAX, f32::min);
            let most = water.indices.iter().map(|c| off(water.positions[*c as usize])).fold(0.0, f32::max) * 1000.0;
            assert!((4.0..7.0).contains(&most), "water up to {most:.1} mm from the pupils, not only on the irises");
        }
        let image = model.materials[part("eyes").unwrap().material.unwrap()].base_tex.as_ref().unwrap().image.unwrap();
        model.images[image].as_ref().unwrap().levels[0].2.clone()
    };
    let (dry, wet) = (picture(0.0), picture(1.0));
    let off = dry.iter().zip(&wet).filter(|(a, b)| a.abs_diff(**b) > 2).count();
    assert!(off == 0, "{off} of {} differ", dry.len());
}

#[test]
fn no_skin_comes_through_clothes() {
    let gnm = Gnm::get();
    for (weight, muscle) in [(0.35, 0.5), (0.8, 0.5)] {
        let mut doc = newcomer();
        doc.settings = doc.settings.with("weight", weight).with("muscle", muscle);
        for (slot, id) in [("top", "base_top"), ("bottom", "base_bottom"), ("outer", "base_jacket"), ("shoes", "base_boots")] {
            doc.wear.put(slot, Some(id));
        }
        let s = of(&doc);
        let mut shown = vec![false; gnm.skin];
        s.human.model.meshes[0].prims[0].indices.iter().for_each(|c| shown[gnm.corners[*c as usize] as usize] = true);
        let out = under::out_by(s.at_rest(), &s.human.cloth(), &shown) * 1000.0;
        assert!(out < 0.8, "weight {weight}: skin {out:.1} mm out through clothes");
    }
}
