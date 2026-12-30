//! Somebody on Google's model from their settings to a model to draw.

use std::collections::HashMap;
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
    assert_eq!(s.human.model.materials[0].roughness, only.model.materials[0].roughness);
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
    use wundur_render::gltf::Lit;
    let gnm = Gnm::get();
    let mut doc = newcomer();
    assert!(doc.settings.set("outline", 0.5));
    let mut s = of(&doc);
    let was = s.at_rest().as_ptr();
    // How far behind itself the border is drawn at each point: the further, the less of it is inside a face.
    let behind = |s: &Somebody| -> Vec<f32> {
        let m = &s.human.model;
        let line = m.meshes[0].prims.iter().find(|p| p.positions.len() == gnm.corners.len() && p.material.is_some_and(|i| m.materials[i].lit == Lit::Shell)).unwrap();
        let mut at = vec![0.0; gnm.skin];
        gnm.corners.iter().zip(line.colors.as_ref().unwrap()).for_each(|(p, c)| at[*p as usize] = c.w);
        at
    };
    let usual = behind(&s);
    s.set(doc.settings.with("gnm_line", 1.0).with("gnm_smile", 1.0), &doc.wear, &[], Path::new(""));
    assert_eq!(s.at_rest().as_ptr(), was);
    // Of the chin's edge at the front it is drawn nearly where it is, and of the nose and the brows as before.
    let (now, lips) = (behind(&s), Vec3::new(0.0, 1.5335, 0.145));
    let chin = (0..gnm.skin).filter(|i| !gnm.is_inside(*i) && gnm.points[*i].x.abs() < 0.02 && gnm.points[*i].z > 0.1).filter(|i| usual[*i] > 4.0 * now[*i]).count();
    assert!(chin > 20, "{chin} points of the chin have a line");
    assert!((0..gnm.skin).filter(|i| gnm.points[*i].y > lips.y).all(|i| (usual[i] - now[i]).abs() < 0.6 * usual[i] || gnm.points[i].x.abs() > 0.03), "there are lines inside the face");
    s.set(doc.settings, &doc.wear, &[], Path::new(""));
    assert!(s.at_rest().as_ptr() == was && behind(&s) == usual);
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

/// Between the corners of the mouth, on GNM's skin and not only on our own body under it.
#[test]
fn lips_are_as_full_as_they_are_asked_to_be() {
    let gnm = Gnm::get();
    let mut doc = drawn();
    for (id, v) in [("african", 0.75), ("caucasian", 0.4), ("asian", 0.1), ("mouth_forward", -0.4), ("chin_length", -0.5), ("gnm_face", 1.0), ("gnm_jaw", 0.0), ("gnm_smile", 0.0)] {
        assert!(doc.settings.set(id, v), "{id}");
    }
    let s = of(&doc);
    let wanted = wundur_human::body::places_of(&doc.settings);
    let up = s.human.places()[0].y - wanted[0].y;
    let between = Vec3::new(0.0, 1.5335, 0.145);
    let off = |steps: std::ops::RangeInclusive<u8>| -> f32 {
        let of: Vec<f32> = (0..gnm.skin).filter(|i| steps.contains(&gnm.from_inside[*i]) && gnm.points[*i].distance(between) < 0.045 && gnm.points[*i].x.abs() < 0.016).map(|i| {
            let (v, k) = gnm.on[i];
            let want: Vec3 = (0..3).map(|c| wanted[v[c] as usize] * k[c]).sum::<Vec3>() + Vec3::Y * up;
            s.at_rest()[i].distance(want) * 1000.0
        }).collect();
        assert!(of.len() > 25);
        of.iter().sum::<f32>() / of.len() as f32
    };
    let (skin, lips, edge) = (off(5..=8), off(2..=4), off(1..=1));
    assert!(skin < 1.1 && lips < 1.0 && edge < 1.6, "mm off on average: the lips {lips:.1}, their edge {edge:.1}, the skin round them {skin:.1}");
}

/// How far the front teeth of each jaw are behind the lips' edge, and the upper ones' edge below it: of the points of
/// a skin and of a mouth, in mm.
fn front_teeth(skin: &[Vec3], mouth: &[Vec3]) -> [f32; 3] {
    let gnm = Gnm::get();
    let edge: Vec<Vec3> = (0..gnm.skin).filter(|i| gnm.from_inside[*i] == 1 && gnm.points[*i].x.abs() < 0.008 && gnm.points[*i].distance(Vec3::new(0.0, 1.5335, 0.145)) < 0.012).map(|i| skin[i]).collect();
    let lips = edge.iter().sum::<Vec3>() / edge.len() as f32;
    let [low, high] = gnm.jaws().map(|jaw| {
        let of: Vec<Vec3> = jaw.filter(|i| gnm.parts[*i] == Part::Tooth && gnm.points[gnm.skin + i].x.abs() < 0.008).map(|i| mouth[i]).collect();
        let front = of.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        (front, of.iter().filter(|p| p.z > front - 0.006).map(|p| p.y).fold(f32::MAX, f32::min))
    });
    [lips.z - high.0, lips.z - low.0, lips.y - high.1].map(|x| x * 1000.0)
}

#[test]
fn front_teeth_stand_behind_the_lips_as_a_persons_do() {
    let gnm = Gnm::get();
    for face in [0.0, 0.5, 1.0] {
        let mut doc = drawn();
        for (id, v) in [("gnm_face", face), ("gnm_jaw", 0.0), ("gnm_smile", 0.0)] {
            assert!(doc.settings.set(id, v), "{id}");
        }
        let person = gnm.person(&wundur_gnm::near::nearest(&wundur_human::body::places_of(&doc.settings)));
        let theirs = front_teeth(&person[..gnm.skin], &person[gnm.skin..]);
        let (skin, mouth) = points(&of(&doc));
        let own = front_teeth(&skin, &mouth);
        assert!(own.iter().zip(&theirs).all(|(a, b)| (a - b).abs() < 1.5), "with {face} of the face kept the upper and lower front teeth are {own:.1?} mm behind the lips and below them, and {theirs:.1?} in the nearest person");
    }
}

#[test]
fn teeth_are_as_small_and_show_as_much_as_they_are_asked_to() {
    let gnm = Gnm::get();
    // The two in the middle of the upper row: how wide and tall they are, and where their edge is.
    let two = |doc: &CharacterDoc| -> (Vec3, f32) {
        let (_, mouth) = points(&of(doc));
        let [_, high] = gnm.jaws();
        let (low, top) = high.filter(|i| gnm.parts[*i] == Part::Tooth && gnm.points[gnm.skin + i].x.abs() < 0.0085).map(|i| mouth[i]).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        (top - low, low.y)
    };
    let with = |id: &str, v: f32| { let mut doc = drawn(); assert!(doc.settings.set(id, v)); doc };
    let (usual, edge) = two(&drawn());
    let ((small, edge_small), (large, _)) = (two(&with("teeth_size", -1.0)), two(&with("teeth_size", 1.0)));
    assert!((small.y / usual.y - 0.75).abs() < 0.03 && (small.x / usual.x - 0.75).abs() < 0.05, "small ones are {small:?}, and usual ones {usual:?}");
    assert!((large.y / usual.y - 1.25).abs() < 0.03, "large ones are {large:?}, and usual ones {usual:?}");
    // They get smaller from their gums on: the edge is where it was.
    assert!((edge - edge_small).abs() < 0.0005, "the edge went {:.1} mm", (edge - edge_small) * 1000.0);
    let less = two(&with("teeth_upper", -1.0)).1 - edge;
    assert!((0.001..0.004).contains(&less), "less of them shows by {:.1} mm", less * 1000.0);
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
    // Long and painted in one piece, with their ends over the corners of the eyes.
    let mut painted = drawn();
    painted.wear.put("brows", Some("base_brows"));
    for (id, v) in [("gnm_face", 1.0), ("brow_lift", 0.85), ("brow_outer", 0.59), ("brow_thick", 0.65), ("brow_long", -0.34), ("brow_apart", -0.34), ("brow_taper", 0.5)] {
        assert!(painted.settings.set(id, v), "{id}");
    }
    for (name, doc) in [("drawn", drawn()), ("new", newcomer()), ("with painted brows", painted)] {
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

#[test]
fn angry_brows_slant_down_to_the_nose() {
    let mut s = of(&newcomer());
    let at = s.human.parts().iter().position(|p| *p == "brows").unwrap();
    let brow = |s: &Somebody| s.human.model.meshes[0].prims[at].positions.clone();
    let rest = brow(&s);
    let (from, to) = rest.iter().map(|p| p.x).filter(|x| *x > 0.0).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    for face in ["Glaring", "Angry"] {
        s.act(wears(face));
        let now = brow(&s);
        let down = |a: f32, b: f32| {
            let on: Vec<f32> = rest.iter().zip(&now).filter(|(p, _)| p.x > from + (to - from) * a && p.x < from + (to - from) * b).map(|(p, q)| p.y - q.y).collect();
            on.iter().sum::<f32>() / on.len() as f32 * 1000.0
        };
        let (inner, middle, outer) = (down(-0.01, 0.12), down(0.4, 0.6), down(0.85, 1.01));
        assert!(inner > 5.0 && inner > middle + 0.8 && inner > outer + 5.0, "{face}: {inner:.1} mm down at the nose, {middle:.1} in the middle, {outer:.1} at the end");
    }
}

/// How much the skin bends from each triangle to the next (degrees), of those with all three points `on`.
fn bends(at: &[Vec3], on: impl Fn(usize) -> bool) -> Vec<f32> {
    let gnm = Gnm::get();
    let mut sides: HashMap<(usize, usize), Vec<Vec3>> = HashMap::new();
    for t in gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)).filter(|t| t.iter().all(|v| on(*v))) {
        let way = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]).normalize();
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            sides.entry((a.min(b), a.max(b))).or_default().push(way);
        }
    }
    let bent: Vec<f32> = sides.values().filter(|w| w.len() == 2).map(|w| w[0].dot(w[1]).clamp(-1.0, 1.0).acos().to_degrees()).collect();
    assert!(bent.len() > 100, "{} sides", bent.len());
    bent
}

/// Where a point of the usual person is from the middle of the eye on its side.
fn from_eye(v: usize) -> Vec3 {
    let (gnm, n) = (Gnm::get(), Gnm::get().points.len());
    gnm.points[v] - gnm.points[n - 2 + usize::from(gnm.points[v].x < 0.0)]
}

#[test]
fn no_face_folds_the_skin_over_the_nose() {
    let gnm = Gnm::get();
    let between = |v: usize| gnm.points[v].x.abs() < 0.012 && from_eye(v).y.abs() < 0.02 && from_eye(v).z > 0.0 && gnm.from_inside[v] > 2;
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let mut s = of(&doc);
        for (face, _) in FACES {
            s.act(wears(face));
            let most = bends(&points(&s).0, between).into_iter().fold(0.0, f32::max);
            assert!(most < 60.0, "{name}, {face}: the skin between the eyes bends by {most:.0} degrees");
        }
    }
}

#[test]
fn it_can_be_flat_under_the_eyes() {
    let gnm = Gnm::get();
    // How far the skin faces down where the roll under a lower lid ends, in the hollow, which is dark (degrees).
    let down = |at: &[Vec3]| {
        let on: Vec<Vec3> = gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)).filter(|t| {
            t.iter().all(|v| { let d = from_eye(*v); d.z > 0.0 && gnm.from_inside[*v] > 2 && d.x.abs() < 0.012 && d.y < -0.011 && d.y > -0.018 })
        }).map(|t| (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]])).collect();
        assert!(on.len() > 20, "{}", on.len());
        let all = on.iter().sum::<Vec3>();
        (-all.y).atan2(all.z).to_degrees()
    };
    let mut doc = drawn();
    for (id, v) in [("gnm_face", 1.0), ("eye_open", 0.2), ("eye_tilt", -0.5), ("cheekbones", 0.3)] {
        assert!(doc.settings.set(id, v), "{id}");
    }
    let [was, half, flat] = [0.0, -0.5, -1.0].map(|k| { doc.settings.set("eye_bags", k); down(&points(&of(&doc)).0) });
    assert!(flat < was * 0.6 && half < was * 0.85 && half > flat, "it faces down by {was:.1} degrees, half flat by {half:.1}, flat by {flat:.1}");
}

#[test]
fn soft_light_on_a_drawn_face_leaves_its_shape() {
    let gnm = Gnm::get();
    let lit = |soft: f32, real: f32| {
        let mut doc = drawn();
        doc.settings.set("soft_face", soft);
        doc.settings.set("gnm_real", real);
        let p = of(&doc).human.model.meshes[0].prims[0].clone();
        let mut out = vec![Vec3::ZERO; gnm.skin];
        gnm.corners.iter().zip(p.normals.as_ref().unwrap()).for_each(|(v, n)| out[*v as usize] = *n);
        (p.positions, out)
    };
    let (was, soft) = (lit(0.0, 0.0), lit(1.0, 0.0));
    assert_eq!(was.0, soft.0);
    // Turned on the cheeks and under the eyes, and not on the lids, the nose and the lips.
    let teeth = gnm.points[gnm.skin..gnm.skin + gnm.parts.len()].iter().sum::<Vec3>() / gnm.parts.len() as f32;
    let turned = |on: &dyn Fn(Vec3, Vec3) -> bool| {
        let by: Vec<f32> = (0..gnm.skin).filter(|v| !gnm.is_inside(*v) && gnm.points[*v].z > teeth.z - 0.02 && on(gnm.points[*v], from_eye(*v))).map(|v| was.1[v].dot(soft.1[v]).clamp(-1.0, 1.0).acos().to_degrees()).collect();
        assert!(by.len() > 20, "{}", by.len());
        (by.iter().sum::<f32>() / by.len() as f32, by.iter().copied().fold(0.0, f32::max))
    };
    let (under, _) = turned(&|_, d| d.x.abs() < 0.014 && d.y < -0.014 && d.y > -0.024);
    let (cheek, _) = turned(&|p, d| p.x.abs() > 0.036 && d.y < -0.03 && d.y > -0.05);
    assert!(under > 3.0 && cheek > 1.0, "turned by {under:.1} degrees under the eyes, {cheek:.1} on the cheeks");
    let (_, nose) = turned(&|p, _| p.x.abs() < 0.016 && p.y > teeth.y + 0.014 && p.y < teeth.y + 0.04);
    let (_, lips) = turned(&|p, _| p.x.abs() < 0.02 && (p.y - teeth.y).abs() < 0.008);
    let (_, lids) = turned(&|_, d| d.x.abs() < 0.014 && d.y.abs() < 0.004);
    assert!(nose.max(lips).max(lids) < 0.2, "turned by up to {nose:.2} degrees on the nose, {lips:.2} on the lips, {lids:.2} on the lids");
    // Somebody real has all of theirs.
    assert_eq!(lit(0.0, 1.0).1, lit(1.0, 1.0).1);
}

/// What of the skin's picture is on a triangle of it, at five places: how light it is, 0 to 1.
fn light(s: &Somebody, t: [u32; 3]) -> Vec<f32> {
    let m = &s.human.model;
    let skin = &m.meshes[0].prims[0];
    let image = m.materials[skin.material.unwrap()].base_tex.as_ref().unwrap().image.unwrap();
    let (w, h, px) = &m.images[image].as_ref().unwrap().levels[0];
    let uv = t.map(|c| skin.uv0.as_ref().unwrap()[c as usize]);
    [[0.34, 0.33, 0.33], [0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6], [0.44, 0.44, 0.12]].iter().map(|k: &[f32; 3]| {
        let at = uv[0] * k[0] + uv[1] * k[1] + uv[2] * k[2];
        let i = ((at.y * *h as f32) as usize * *w as usize + (at.x * *w as f32) as usize) * 4;
        px[i..i + 3].iter().map(|c| *c as f32).sum::<f32>() / 765.0
    }).collect()
}

#[test]
fn the_dark_between_the_lips_leaves_no_stain_beside_a_mouth() {
    let gnm = Gnm::get();
    let mut doc = newcomer();
    doc.settings.set("moles", 0.0);
    let s = of(&doc);
    let teeth = gnm.points[gnm.skin..gnm.skin + gnm.parts.len()].iter().sum::<Vec3>() / gnm.parts.len() as f32;
    for side in [-1.0f32, 1.0] {
        let corner = (0..gnm.skin).filter(|v| gnm.from_inside[*v] == 1 && (gnm.points[*v].y - teeth.y).abs() < 0.03 && gnm.points[*v].distance(teeth) < 0.07).max_by(|a, b| (gnm.points[*a].x * side).total_cmp(&(gnm.points[*b].x * side))).unwrap();
        let by = |near: f32, far: f32, rings: std::ops::Range<u8>| -> Vec<f32> {
            gnm.triangles.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|c| {
                let v = gnm.corners[*c as usize] as usize;
                let from = gnm.points[v] - gnm.points[corner];
                rings.contains(&gnm.from_inside[v]) && from.length() < far && from.x * side > near
            })).flat_map(|t| light(&s, *t)).collect()
        };
        let cheek = by(0.004, 0.012, 5..10);
        let beside = by(-0.0004, 0.004, 2..10);
        let usual = cheek.iter().sum::<f32>() / cheek.len() as f32;
        let darkest = beside.iter().copied().fold(f32::MAX, f32::min);
        assert!(beside.len() > 30 && darkest > usual * 0.6, "{side}: {} places beside it, the darkest {darkest:.2} where a cheek is {usual:.2}", beside.len());
    }
}

#[test]
fn what_shows_behind_the_lids_is_skin_in_the_dark_and_no_gum() {
    let gnm = Gnm::get();
    let s = of(&drawn());
    let m = &s.human.model;
    let eyes = s.human.pupils();
    let by_eyes = |p: Vec3| eyes.iter().any(|e| e.distance(p) < 0.035);
    let cheeks = m.meshes[0].prims.iter().find(|p| p.material.is_some_and(|i| m.materials[i].name == "cheeks")).unwrap();
    assert!(!cheeks.indices.is_empty() && !cheeks.indices.iter().any(|i| by_eyes(cheeks.positions[*i as usize])), "gum behind the lids");
    let skin = &m.meshes[0].prims[0];
    let (colors, uv) = (skin.colors.as_ref().unwrap(), skin.uv0.as_ref().unwrap());
    let sockets: Vec<usize> = skin.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|c| gnm.is_inside(gnm.corners[*c as usize] as usize))).flatten().map(|c| *c as usize).collect();
    assert!(sockets.len() > 300, "{} corners", sockets.len());
    for c in sockets {
        assert!(by_eyes(skin.positions[c]) && colors[c].truncate().max_element() < 0.5, "{:?}", skin.positions[c]);
        assert!(uv[c].y < 0.89, "it is painted as the inside of a mouth");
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
