//! Somebody on Google's model from their settings to a model to draw.

use std::collections::HashMap;
use std::path::Path;

use wundur_gnm::data::Part;
use wundur_gnm::{Does, FACES, Gnm, MOVES, Somebody, moves, newcomer, taken_in, under};
use wundur_human::mouth::SOUNDS;
use wundur_human::{CharacterDoc, Human, Settings, Wear};
use wundur_render::glam::{Quat, Vec2, Vec3};
use wundur_render::pose::{Trs, pose_with};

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

/// A face of somebody's own for a game that shows half to three quarters of it: more than any of everyone's.
fn furious() -> Does {
    let of = [("Glaring", 1.2), ("Brows down", 0.5), ("Inner brows up", -1.0), ("Outer brows up", 0.1), ("Eyes wide", 0.3), ("Mouth corners down", -0.3), ("Mouth, sulking", -0.3), ("Lips pressed", 0.3)];
    let own = [("Furious".to_string(), of.map(|(part, k)| (part.to_string(), k)).into_iter().collect())];
    let (faces, wrong) = moves::Faces::read(&own.into_iter().collect());
    assert!(wrong.is_empty(), "{wrong:?}");
    Does { moves: faces.moves("Furious").unwrap().to_vec(), ..Default::default() }
}

/// Every face there is, and every sound.
fn everything() -> Vec<(&'static str, Does)> {
    let sounds = SOUNDS.iter().map(|(name, ..)| (*name, Does { says: vec![(*name, 1.0)], ..Default::default() }));
    FACES.iter().map(|(name, _)| (*name, wears(name))).chain([("furious", furious())]).chain(sounds).chain([("shut", Does { shut: 1.0, ..Default::default() })]).collect()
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
    let mut new = newcomer();
    for (id, v) in [("outline", 0.5), ("gnm_line", 1.0), ("eye_light", 0.8), ("eye_wet", 1.0)] {
        assert!(new.settings.set(id, v), "{id}");
    }
    let mut s = of(&new);
    // The same person on our own model, and somebody else.
    for ours in [CharacterDoc { settings: new.settings.with("gnm", 0.0), ..new.clone() }, CharacterDoc::default()] {
        s.set(new.settings, &new.wear, &new.tattoos, Path::new(""));
        assert!(s.is_googles());
        s.set(ours.settings, &ours.wear, &ours.tattoos, Path::new(""));
        assert!(!s.is_googles() && s.at_rest().is_empty());
        let mut only = Human::new(ours.settings);
        only.dress(&ours.wear);
        only.paint();
        assert!(far(skin(&s), &only.model.meshes[0].prims[0].positions) < 1e-6);
        let materials = |h: &Human| h.parts().into_iter().zip(&h.model.materials).map(|(p, m)| (p, m.lit, m.base, m.roughness)).collect::<Vec<_>>();
        assert_eq!(materials(&s.human), materials(&only));
        assert_eq!(s.human.model.meshes[0].prims.len(), only.model.meshes[0].prims.len());
        for i in 0..3 {
            let of = |h: &Human| h.model.images[i].as_ref().unwrap().levels[0].2.clone();
            assert!(of(&s.human) == of(&only), "what was drawn on their skin is still there, in picture {i}");
        }
    }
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
    let mut doc = newcomer();
    assert!(doc.settings.set("outline", 0.5));
    let mut s = of(&doc);
    let was = s.at_rest().as_ptr();
    s.set(doc.settings.with("gnm_line", 1.0).with("gnm_smile", 1.0), &doc.wear, &[], Path::new(""));
    assert!(s.at_rest().as_ptr() == was && jaw_line(&s).unwrap().1[60] > 0.0);
}

/// How far behind itself the border round somebody is drawn at each point of their skin (metres): what is further
/// behind that place has it before it.
fn behind(s: &Somebody) -> Vec<f32> {
    let (_, far) = border(s);
    let mut at = vec![0.0; far.len()];
    Gnm::get().corners.iter().zip(&far).for_each(|(p, d)| at[*p as usize] = *d);
    at
}

/// The border round their skin: where each of its corners is, and how far behind itself that is drawn.
fn border(s: &Somebody) -> (&[Vec3], Vec<f32>) {
    use wundur_render::gltf::Lit;
    let (gnm, m) = (Gnm::get(), &s.human.model);
    let (border, of) = m.meshes[0].prims.iter().find_map(|p| Some((p, &m.materials[p.material.filter(|_| p.positions.len() == gnm.corners.len())?])).filter(|x| x.1.lit == Lit::Shell)).unwrap();
    (&border.positions, border.colors.as_ref().unwrap().iter().map(|c| c.w * of.metallic).collect())
}

/// Seen from the front, the edge of a face is one line: the border goes on in front of the neck down to where the line
/// along the jaw comes from behind it, and gets thinner as that takes over. Under the chin and on the neck there is no
/// second one.
#[test]
fn the_border_goes_on_to_the_line_along_a_jaw() {
    use wundur_render::glam::Quat;
    let gnm = Gnm::get();
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let (plain, s) = (lined(&doc, 0.5, 0.0), lined(&doc, 0.5, 1.0));
        let ((usual, now), (skin, _), line) = ((behind(&plain), behind(&s)), points(&s), jaw_line(&s).unwrap().0);
        // Which of the points are near it, how far over it, and beside which place of it.
        let near: Vec<(usize, f32, usize)> = (0..gnm.skin).filter(|v| gnm.from_inside[*v] > 5).filter_map(|v| {
            let (i, on) = line.iter().enumerate().min_by(|a, b| a.1.distance_squared(skin[v]).total_cmp(&b.1.distance_squared(skin[v]))).unwrap();
            (on.distance(skin[v]) < 0.04).then_some((v, skin[v].y - on.y, i))
        }).collect();
        let chin = line.len() / 2;
        // How far round it is, from the chin (0) to a lobe (1).
        let round = |i: usize| i.abs_diff(chin) as f32 / chin as f32;
        let under = near.iter().filter(|(v, over, i)| *over < 0.0 && (!(0.1..0.6).contains(&round(*i)) || line[*i].distance(skin[*v]) > 0.01)).map(|(v, ..)| (usual[*v] - now[*v]).abs()).fold(0.0, f32::max);
        assert!(under < 0.001, "{name}: under it the border is drawn {:.0} mm less far behind", under * 1000.0);
        // Beside the chin, where that takes over from it, it goes on just under it too, or they would hardly touch.
        let meet = near.iter().filter(|(_, over, i)| (0.32..0.42).contains(&round(*i)) && (-0.003..0.0).contains(over)).map(|(v, ..)| now[*v]).collect::<Vec<_>>();
        assert!(!meet.is_empty() && meet.iter().all(|far| *far < 0.0), "{name}: where they meet it is drawn so far behind: {meet:.3?}");
        let mut seen = 0;
        for turned in [-12.0f32, 0.0, 12.0] {
            let by = Quat::from_rotation_y(turned.to_radians());
            let at: Vec<Vec3> = skin.iter().map(|p| by * *p).collect();
            for (side, high) in [-1.0f32, 1.0].into_iter().flat_map(|s| (0..20).map(move |h| (s, h as f32 * 0.0015))) {
                // The edge of the face at that height over the chin (and under the ears), and what is behind the place beside it.
                let level = line[chin].y + 0.012 + high;
                let Some((v, ..)) = near.iter().filter(|(v, over, _)| *over > 0.004 && (at[*v].y - level).abs() < 0.0015).max_by(|a, b| (at[a.0].x * side).total_cmp(&(at[b.0].x * side))) else { continue };
                let Some((far, ..)) = met(&at, at[*v] + Vec3::new(side * 0.0015, 0.0, 0.002), 2, false) else { continue };
                seen += 1;
                assert!(now[*v] < far, "{name}, turned by {turned}: {:.0} mm over the chin the neck is {:.0} mm behind, and the border {:.0}", (level - line[chin].y) * 1000.0, far * 1000.0, now[*v] * 1000.0);
            }
        }
        assert!(seen > 30, "{name}: only {seen} places have the neck behind them");
        // How far off the skin it is on both sides of where it gives way: all of its thickness on a cheek, none at the chin.
        let off = |s: &Somebody| border(s).0.iter().zip(&gnm.corners).fold(vec![0.0f32; gnm.skin], |mut all, (p, v)| { all[*v as usize] = p.distance(skin[*v as usize]); all });
        let (plain, off) = (off(&plain), off(&s));
        let least = |on: &dyn Fn(usize, f32) -> bool| near.iter().filter(|(_, over, i)| on(i.abs_diff(chin), *over)).map(|(v, ..)| off[*v] / plain[*v]).fold(f32::MAX, f32::min);
        assert!(least(&|i, over| i * 10 > chin * 7 || over > 0.016) > 0.9 && least(&|i, over| i * 10 < chin * 3 && over.abs() < 0.001) < 0.05, "{name}: it is as thick everywhere");
    }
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

/// How far the skin goes in at the deepest folds between triangles of points `on` (degrees), the deepest first.
fn folds(at: &[Vec3], on: impl Fn(usize) -> bool) -> Vec<f32> {
    let gnm = Gnm::get();
    let mut sides: HashMap<(usize, usize), Vec<(Vec3, usize)>> = HashMap::new();
    for t in gnm.triangles.as_chunks::<3>().0.iter().map(|t| t.map(|c| gnm.corners[c as usize] as usize)).filter(|t| t.iter().all(|v| on(*v))) {
        let way = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]).normalize();
        for (a, b, c) in [(t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])] {
            sides.entry((a.min(b), a.max(b))).or_default().push((way, c));
        }
    }
    let mut by: Vec<f32> = sides.iter().filter(|s| s.1.len() == 2 && (at[s.1[1].1] - at[s.0.0]).dot(s.1[0].0) > 0.0).map(|(_, s)| s[0].0.dot(s[1].0).clamp(-1.0, 1.0).acos().to_degrees()).collect();
    assert!(by.len() > 100, "{} folds", by.len());
    by.sort_by(|a, b| b.total_cmp(a));
    by
}

/// Under a slim and clear jaw a neck starts evenly: a hollow with an edge there looks like the fold of an old one.
#[test]
fn a_defined_jaw_has_no_folds_under_it() {
    let gnm = Gnm::get();
    let under = |v: usize| { let p = gnm.points[v]; gnm.from_inside[v] > 4 && (0.018..0.064).contains(&p.x.abs()) && (1.478..1.53).contains(&p.y) && (0.05..0.125).contains(&p.z) };
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let with = |jaw: f32| folds(&points(&of(&CharacterDoc { settings: doc.settings.with("gnm_jaw", jaw), ..doc.clone() })).0, under);
        let (soft, defined) = (with(0.0), with(1.0));
        assert!(defined[0] < soft[0] + 8.0 && defined[20] < soft[20] + 5.0, "{name}: folds of {:.0} and {:.0} degrees, where a soft jaw has {:.0} and {:.0}", defined[0], defined[20], soft[0], soft[20]);
    }
}

/// Which of GNM's points are the skin under a chin: inside the edge of the jaw, and in front of the neck.
fn under_chin(v: usize) -> bool {
    let p = Gnm::get().points[v];
    Gnm::get().from_inside[v] > 4 && p.x.abs() < 0.034 && (1.474..1.496).contains(&p.y) && (0.072..0.13).contains(&p.z)
}

#[test]
fn the_skin_under_a_chin_is_as_firm_or_as_full_as_asked() {
    let gnm = Gnm::get();
    let eyes = gnm.points[gnm.points.len() - 1].y;
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let with = |k: f32| points(&of(&CharacterDoc { settings: doc.settings.with("under_chin", k), ..doc.clone() })).0;
        let usual = with(0.0);
        for (k, least) in [(-1.0, 0.006), (1.0, 0.005)] {
            let now = with(k);
            let up = |v: usize| now[v].y - usual[v].y;
            let under: Vec<usize> = (0..gnm.skin).filter(|v| under_chin(*v)).collect();
            let lifted = under.iter().map(|v| up(*v)).sum::<f32>() / under.len() as f32 * -k;
            // The face, the chin and the edge of the jaw under it, and a neck from behind.
            let most = |on: &dyn Fn(Vec3) -> bool| (0..gnm.skin).filter(|v| gnm.from_inside[*v] > 2 && on(gnm.points[*v])).map(|v| now[v].distance(usual[v])).fold(0.0, f32::max);
            let face = most(&|p| p.y > eyes - 0.09 && p.y < eyes + 0.06 && p.z > 0.09);
            let edge = most(&|p| p.y > eyes - 0.108 && p.y < eyes + 0.06 && p.z > 0.13);
            let behind = most(&|p| p.y > eyes - 0.17 && p.y < eyes + 0.02 && p.z < -0.01 && p.x.abs() < 0.08);
            assert!(lifted > least && face < 0.0013 && edge < 0.0025 && behind < 0.002, "{name} at {k}: {:.1} mm under the chin, {:.1} in the face, {:.1} at the chin, {:.1} behind", lifted * 1000.0, face * 1000.0, edge * 1000.0, behind * 1000.0);
        }
    }
}

/// These people with their neck bent forward and their head raised again, so far (degrees): as one stands and looks
/// ahead.
fn looking_up(s: &Somebody, by: f32) -> Vec<Vec3> {
    let m = &s.human.model;
    let mut set: Vec<Option<Trs>> = vec![None; m.nodes.len()];
    for (name, turn) in [("mixamorig:Neck", by), ("mixamorig:Head", -by)] {
        let i = m.nodes.iter().position(|n| n.name == name).unwrap();
        let n = &m.nodes[i];
        // (Their bones all stand as the world does.)
        set[i] = Some((n.translation, Quat::from_rotation_x(turn.to_radians()) * n.rotation, n.scale));
    }
    let gnm = Gnm::get();
    let mut at = vec![Vec3::ZERO; gnm.skin];
    gnm.corners.iter().zip(&pose_with(m, None, &set).pos).for_each(|(p, to)| at[*p as usize] = *to);
    at
}

/// The skin between a jaw and a neck goes with the head less and less, from one to the other. Where that went in steps,
/// a raised head left a bag hanging under its chin.
#[test]
fn a_raised_head_leaves_no_bag_under_its_chin() {
    let gnm = Gnm::get();
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let s = of(&doc);
        let (rest, up) = (points(&s).0, looking_up(&s, 20.0));
        // How much further down one place goes than another some 8 mm from it.
        let under: Vec<usize> = (0..gnm.skin).filter(|v| under_chin(*v)).collect();
        let steps = under.iter().flat_map(|a| under.iter().map(move |b| (*a, *b))).filter(|(a, b)| (0.006..0.01).contains(&rest[*a].distance(rest[*b])));
        let most = steps.map(|(a, b)| ((up[a] - rest[a]) - (up[b] - rest[b])).y / rest[a].distance(rest[b])).fold(0.0, f32::max);
        assert!((0.1..0.75).contains(&most), "{name}: of two places one goes {most:.2} mm further down for each that is between them");
    }
}

/// Where the lips of a mouth meet, what is made of them goes evenly from place to place: a lip that stood out from
/// the other there left a dark hole at each end.
#[test]
fn a_mouth_of_ones_own_has_no_hollows_at_its_corners() {
    let gnm = Gnm::get();
    let on: Vec<usize> = (0..gnm.skin).filter(|v| { let p = gnm.points[*v]; !gnm.is_inside(*v) && (1..=4).contains(&gnm.from_inside[*v]) && (0.018..0.026).contains(&p.x.abs()) && (1.515..1.55).contains(&p.y) && p.z > 0.12 }).collect();
    assert!(on.len() > 40, "{}", on.len());
    for (name, mut doc) in [("drawn", drawn()), ("new", newcomer())] {
        for (id, v) in [("mouth_forward", -0.6), ("mouth_corners", 0.3), ("mouth_width", -0.1), ("lower_lip_height", -0.3)] {
            assert!(doc.settings.set(id, v), "{id}");
        }
        let with = |own: f32| points(&of(&CharacterDoc { settings: doc.settings.with("gnm_face", own), ..doc.clone() })).0;
        let (googles, own) = (with(0.0), with(1.0));
        let goes = |v: usize| own[v] - googles[v];
        let uneven: Vec<f32> = on.iter().map(|v| { let round: Vec<Vec3> = gnm.beside[*v].iter().map(|b| *b as usize).filter(|b| !gnm.is_inside(*b)).map(goes).collect(); goes(*v).distance(round.iter().sum::<Vec3>() / round.len() as f32) * 1000.0 }).collect();
        let (mean, most) = (uneven.iter().sum::<f32>() / uneven.len() as f32, uneven.iter().copied().fold(0.0, f32::max));
        assert!(mean < 0.08 && most < 0.3, "{name}: {mean:.3} mm on the whole, {most:.2} mm at most");
    }
}

/// The skin's picture: how wide and how high it is, and its pixels.
fn picture(s: &Somebody) -> &(u32, u32, Vec<u8>) {
    &s.human.model.images[0].as_ref().unwrap().levels[0]
}

/// The thin edge that stands out of the skin in the middle of the line along a jaw: the middle of each place of it, how
/// thick it is there, and how far behind itself it is drawn.
fn jaw_line(s: &Somebody) -> Option<(Vec<Vec3>, Vec<f32>, f32)> {
    const ROUND: usize = 8;
    let m = &s.human.model;
    let line = m.meshes[0].prims.iter().find(|p| p.material.is_some_and(|i| m.materials[i].name == "jaw_line"))?;
    let rings = line.positions.as_chunks::<ROUND>().0;
    let middles: Vec<Vec3> = rings.iter().map(|r| r.iter().sum::<Vec3>() / ROUND as f32).collect();
    let thick = rings.iter().zip(&middles).map(|(r, m)| r[0].distance(*m)).collect();
    Some((middles, thick, m.materials[line.material.unwrap()].metallic))
}

/// A place of the skin where its picture isn't as it was: how far round the jaw (-1 at the lobe of their right ear, 0
/// at the chin, 1 at the lobe of their left), how far from the line's middle and whether over it (millimetres), how much
/// is left of the skin's red, green and blue, and how much skin it stands for (square millimetres).
struct Mark {
    at: Vec3,
    side: f32,
    off: f32,
    left: Vec3,
    large: f32,
}

/// What is drawn on somebody's head that isn't in `plain`, their skin's picture without it.
fn marks(s: &Somebody, plain: &[u8]) -> Vec<Mark> {
    let gnm = Gnm::get();
    let ((wide, high, px), at, line) = (picture(s), skin(s), jaw_line(s).unwrap().0);
    let mut found = vec![];
    let seen = |c: &u32| { let v = gnm.corners[*c as usize] as usize; gnm.points[v].y > 1.4 && !gnm.is_inside(v) };
    for t in gnm.triangles.as_chunks::<3>().0.iter().filter(|t| t.iter().all(seen)) {
        let ([a, b, c], uv) = (t.map(|c| at[c as usize]), t.map(|c| gnm.uv[c as usize] * Vec2::new(*wide as f32, *high as f32)));
        let area = (b - a).cross(c - a).length() * 0.5e6;
        let n = (area.sqrt() / 0.25).ceil() as usize;
        // The middles of n times n smaller ones.
        for (i, j, k) in (0..n).flat_map(|i| (0..n - i).flat_map(move |j| [(i, j, 1.0f32), (i, j, 2.0)])).filter(|x| x.2 < 2.0 || x.0 + x.1 + 1 < n) {
            let (y, z) = ((i as f32 + k / 3.0) / n as f32, (j as f32 + k / 3.0) / n as f32);
            let p = uv[0] * (1.0 - y - z) + uv[1] * y + uv[2] * z;
            let i = (p.y as usize * *wide as usize + p.x as usize) * 4;
            if px[i..i + 3] == plain[i..i + 3] {
                continue;
            }
            let at = a * (1.0 - y - z) + b * y + c * z;
            let near = (0..line.len()).min_by(|a, b| line[*a].distance_squared(at).total_cmp(&line[*b].distance_squared(at))).unwrap();
            let off = line[near].distance(at) * 1000.0;
            let left = Vec3::from(std::array::from_fn(|c| (px[i + c] as f32 + 1.0) / (plain[i + c] as f32 + 1.0)));
            found.push(Mark { at, side: near as f32 / (line.len() - 1) as f32 * 2.0 - 1.0, off: if at.y > line[near].y { off } else { -off }, left, large: area / (n * n) as f32 });
        }
    }
    found
}

/// So much of the skin's light ink leaves, at most.
const INK: f32 = 0.45;

/// Somebody drawn with so thick a border and so much of a line along the jaw.
fn lined(doc: &CharacterDoc, outline: f32, line: f32) -> Somebody {
    of(&CharacterDoc { settings: doc.settings.with("outline", outline).with("gnm_line", line), ..doc.clone() })
}

/// How wide a stroke of these marks is on the skin (millimetres), between these parts of the way round a jaw, on both sides.
fn wide(s: &Somebody, marks: &[Mark], from: f32, to: f32, which: impl Fn(&Mark) -> bool) -> f32 {
    let line = jaw_line(s).unwrap().0;
    let side = |i: usize| (i as f32 / (line.len() - 1) as f32 * 2.0 - 1.0).abs();
    let long = (1..line.len()).filter(|i| (from..to).contains(&side(*i))).map(|i| line[i].distance(line[i - 1]) * 1000.0).sum::<f32>();
    marks.iter().filter(|m| (from..to).contains(&m.side.abs()) && which(m)).map(|m| m.large).sum::<f32>() / long
}

/// The colour of the skin's picture at a place on it, 0 to 255.
fn color(s: &Somebody, uv: Vec2) -> Vec3 {
    let (w, h, px) = picture(s);
    let p = (uv * Vec2::new(*w as f32, *h as f32) - 0.5).max(Vec2::ZERO);
    let at = |x: f32, y: f32| { let i = ((p.y + y) as u32).min(h - 1) * w + ((p.x + x) as u32).min(w - 1); Vec3::from(std::array::from_fn(|c| f32::from(px[i as usize * 4 + c]))) };
    at(0.0, 0.0).lerp(at(1.0, 0.0), p.x.fract()).lerp(at(0.0, 1.0).lerp(at(1.0, 1.0), p.x.fract()), p.y.fract())
}

/// Our skin's picture is in pieces, and GNM's skin isn't cut where they end.
#[test]
fn no_line_is_seen_where_two_pieces_of_the_skins_picture_meet() {
    let gnm = Gnm::get();
    let point = |c: u32| gnm.corners[c as usize] as usize;
    let mut sides: HashMap<[usize; 2], Vec<[u32; 2]>> = HashMap::new();
    for t in gnm.triangles.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let [a, b] = if point(a) < point(b) { [a, b] } else { [b, a] };
            sides.entry([point(a), point(b)]).or_default().push([a, b]);
        }
    }
    // Where two of its triangles beside each other have their colours from different pieces. (Toes and fingers have nails,
    // which end there too.)
    let seen = |v: usize| gnm.from_inside[v] > 3 && gnm.points[v].y > 0.05 && gnm.points[v].x.abs() < 0.48;
    let seams: Vec<_> = sides.iter().filter(|(v, s)| s.len() == 2 && gnm.uv[s[0][0] as usize].distance(gnm.uv[s[1][0] as usize]) > 0.03 && v.iter().all(|v| seen(*v))).map(|s| s.1).collect();
    assert!(seams.len() > 300, "{}", seams.len());
    let s = of(&newcomer());
    let at = |[a, b]: [u32; 2], k: f32| color(&s, gnm.uv[a as usize].lerp(gnm.uv[b as usize], k));
    let mut off: Vec<f32> = seams.iter().flat_map(|s| [0.1, 0.3, 0.5, 0.7, 0.9].map(|k| (at(s[0], k) - at(s[1], k)).abs().max_element())).collect();
    off.sort_by(f32::total_cmp);
    let of = |k: f32| off[(k * (off.len() - 1) as f32) as usize];
    println!("{} seams: half within {}, 90 % within {}, 99 % within {}, all within {}", seams.len(), of(0.5), of(0.9), of(0.99), of(1.0));
    assert!(of(0.99) < 6.0, "{}", of(0.99));
}

#[test]
fn a_jaw_has_a_line_painted_along_it_if_there_is_a_border_and_as_thick_as_asked() {
    let doc = drawn();
    let same = |a: &Somebody, b: &Somebody| picture(a).2 == picture(b).2;
    let bare = lined(&doc, 0.0, 1.0);
    assert!(same(&bare, &lined(&doc, 0.0, 0.0)) && jaw_line(&bare).is_none(), "a line where nothing else has one");
    let ink = |outline: f32, line: f32| { let s = lined(&doc, outline, line); let m = marks(&s, &picture(&lined(&doc, outline, 0.0)).2); wide(&s, &m, 0.0, 1.0, |m| m.left.x < INK) };
    let full = ink(0.5, 1.0);
    assert!((0.6..3.0).contains(&full), "{full} mm");
    assert!((ink(1.0, 1.0) / full - 2.0).abs() < 0.4, "it is as thick as the border: {} mm", ink(1.0, 1.0));
    assert!((ink(0.5, 0.5) / full - 0.5).abs() < 0.12, "{} mm at half", ink(0.5, 0.5));
    // Dragged, it changes at once and leaves nothing behind; and it stays when their skin is painted anew.
    let mut s = lined(&doc, 0.5, 1.0);
    for much in [0.5, 0.0, 1.0] {
        s.set(s.settings().with("gnm_line", much), &doc.wear, &[], Path::new(""));
        assert!(same(&s, &lined(&doc, 0.5, much)), "dragged to {much} it isn't as if made so");
    }
    s.set(s.settings().with("tone", 0.9), &doc.wear, &[], Path::new(""));
    assert!(same(&s, &lined(&CharacterDoc { settings: doc.settings.with("tone", 0.9), ..doc.clone() }, 0.5, 1.0)));
    // The edge in it ends in points at the ears, and is no more of a model than the border is.
    let (_, thick, _) = jaw_line(&s).unwrap();
    let most = thick.iter().copied().fold(0.0, f32::max);
    assert!((0.0003..0.0009).contains(&most) && thick[0] < most * 0.2 && *thick.last().unwrap() < most * 0.2, "{} mm", most * 1000.0);
    assert_eq!(s.triangles(), lined(&doc, 0.0, 1.0).triangles());
}

/// One stroke of a brush: from under one ear round the chin to under the other, thin there and heavy at the chin.
#[test]
fn the_line_along_a_jaw_goes_from_lobe_to_lobe_and_is_heaviest_at_the_chin() {
    let gnm = Gnm::get();
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let s = lined(&doc, 0.5, 1.0);
        let all = marks(&s, &picture(&lined(&doc, 0.5, 0.0)).2);
        let ink: Vec<&Mark> = all.iter().filter(|m| m.left.x < INK).collect();
        for x in [0.0688f32, -0.0688] {
            let lobe = Vec3::new(x, 1.5449, 0.0513);
            let lobe = s.at_rest()[(0..gnm.skin).min_by(|a, b| gnm.points[*a].distance_squared(lobe).total_cmp(&gnm.points[*b].distance_squared(lobe))).unwrap()];
            let far = ink.iter().map(|m| m.at.distance(lobe)).fold(f32::MAX, f32::min) * 1000.0;
            assert!(far < 9.0, "{name}: it starts {far:.1} mm from a lobe");
        }
        let [chin, half, ear] = [(0.0, 0.2), (0.45, 0.6), (0.85, 0.95)].map(|(a, b)| wide(&s, &all, a, b, |m| m.left.x < INK));
        assert!(chin > 1.3 * half && half > 1.4 * ear && ear > 0.15, "{name}: {chin:.2} mm at the chin, {half:.2} on its way and {ear:.2} at an ear");
        // It has no holes: there is ink at every place of it.
        let n = jaw_line(&s).unwrap().0.len();
        let holes: Vec<usize> = (2..n - 2).filter(|i| !ink.iter().any(|m| ((m.side + 1.0) * 0.5 * (n - 1) as f32).round() as usize == *i)).collect();
        assert!(holes.is_empty(), "{name}: none at {holes:?}");
        // And nothing else is drawn on.
        let far = all.iter().max_by(|a, b| a.off.abs().total_cmp(&b.off.abs())).unwrap();
        assert!(far.off.abs() < 9.0, "{name}: something is drawn {:.1} mm from it, at {:.3}", far.off, far.at);
    }
}

/// A beard and a mask are over the edge of a jaw, and nothing is drawn through them.
#[test]
fn the_line_along_a_jaw_stays_under_a_beard_and_a_mask() {
    let mut man = newcomer();
    man.settings.set("masculine", 1.0);
    man.wear.put("hair", Some("base_crop"));
    let bearded = CharacterDoc { settings: man.settings.with("beard", 1.0).with("beard_length", 0.3), ..man.clone() };
    let mut masked = man.clone();
    masked.wear.put("mask", Some("base_mask"));
    let mut under = masked.clone();
    let mut cut = under.wear.get("mask").unwrap().cut.unwrap();
    assert!(cut.set("rise", -1.0));
    under.wear.recut("mask", cut);
    for (what, doc) in [("a beard", &bearded), ("a mask", &masked), ("a mask under a chin", &under)] {
        let s = lined(doc, 0.5, 1.0);
        let over: Vec<Vec3> = if what != "a beard" { let i = s.human.parts().iter().position(|p| *p == "mask").unwrap(); s.human.model.meshes[0].prims[i].positions.clone() } else { s.human.beard() };
        let covered = |p: Vec3| over.iter().any(|o| o.distance(p) < 0.006);
        let (at, thick, _) = jaw_line(&s).unwrap();
        let under: Vec<f32> = at.iter().zip(&thick).filter(|x| covered(*x.0)).map(|x| x.1 * 1000.0).collect();
        assert!(under.len() > 30, "{what} is over {} places", under.len());
        assert!(under.iter().all(|t| *t < 0.01), "{what}: {:.2} mm thick", under.iter().copied().fold(0.0, f32::max));
        // What is left of it beside that is a line, or nothing: no scratch on a cheek.
        let mut long = 0.0;
        for i in 1..=at.len() {
            if i < at.len() && thick[i] > 1e-5 {
                long += at[i].distance(at[i - 1]) * 1000.0;
            } else {
                assert!(long == 0.0 || long > 60.0, "beside {what} is {long:.0} mm of it");
                long = 0.0;
            }
        }
        let plain = lined(doc, 0.5, 0.0);
        let ink = marks(&s, &picture(&plain).2).iter().filter(|m| m.left.max_element() < INK && covered(m.at)).map(|m| m.large).sum::<f32>();
        assert!(ink < 2.0, "{ink:.1} mm\u{b2} of ink under {what}");
    }
    // Stubble is only painted, and a moustache ends over it: they hide none of it.
    let with = |set: &[(&str, f32)]| {
        let settings = set.iter().fold(man.settings, |s, (k, v)| s.with(k, *v));
        let s = lined(&CharacterDoc { settings, ..man.clone() }, 0.5, 1.0);
        (jaw_line(&s).unwrap().1, s.human.beard())
    };
    let same = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    let shaved = with(&[("beard", 0.0)]).0;
    assert!(same(&shaved, &with(&[("beard", 0.35)]).0));
    let (thick, hairs) = with(&[("beard", 0.6), ("beard_length", 0.2), ("beard_chin", 0.0), ("beard_sides", 0.0), ("weight", 0.8)]);
    assert!(!hairs.is_empty() && same(&shaved, &thick));
    assert!(shaved.iter().filter(|t| **t > 1e-4).count() > 80);
}

/// Skin ends a little way in under a collar. Nothing of it is creased there, however fine its mesh is: a crease comes
/// through as cloth moves, and in a light file cloth is laid over it.
#[test]
fn skin_under_a_collar_is_not_creased() {
    let wears = |of: &[(&str, &str)]| of.iter().fold(Wear::none(), |mut wear, (slot, id)| { wear.put(slot, Some(id)); wear });
    let way = |s: &Somebody, t: &[u32; 3]| { let [a, b, c] = t.map(|c| skin(s)[c as usize]); (b - a).cross(c - a) };
    for (who, sex, weight) in [("a man", 1.0, 0.45), ("a woman", 0.0, 0.5), ("a heavy man", 1.0, 0.8)] {
        let mut doc = newcomer();
        doc.settings = doc.settings.with("masculine", sex).with("weight", weight).with("natural_joints", 1.0);
        let bare = of(&CharacterDoc { wear: Wear::none(), ..doc.clone() });
        for outer in ["base_hoodie", "base_jacket"] {
            doc.wear = wears(&[("top", "base_top"), ("bottom", "base_bottom"), ("outer", outer)]);
            let s = of(&doc);
            let over = s.human.model.meshes[0].prims[0].indices.as_chunks::<3>().0.iter().filter(|t| way(&s, t).dot(way(&bare, t)) < 0.0).count();
            assert!(over == 0, "{who}, {outer}: {over} triangles of skin are turned over");
        }
    }
}

/// A mask pulled down under a chin ends there in one even edge, and doesn't go on down the throat.
#[test]
fn a_mask_under_a_chin_has_an_even_edge() {
    let one = |set: &[(&str, f32)]| {
        let mut doc = newcomer();
        set.iter().for_each(|(k, v)| assert!(doc.settings.set(k, *v)));
        doc.wear.put("mask", Some("base_mask"));
        let mut cut = doc.wear.get("mask").unwrap().cut.unwrap();
        assert!(cut.set("rise", -1.0));
        doc.wear.recut("mask", cut);
        doc
    };
    let man = one(&[("masculine", 1.0), ("age", 54.0), ("weight", 0.27), ("neck_length", 0.3), ("neck_width", -0.1), ("chin_length", 0.3), ("jaw_width", 0.1)]);
    let woman = one(&[("masculine", 0.0), ("age", 72.0), ("weight", 0.66), ("neck_length", 0.1), ("neck_width", -0.05), ("under_chin", 0.3)]);
    for (who, doc) in [("a man", &man), ("a woman", &woman), ("somebody", &one(&[]))] {
        let s = of(doc);
        let cloth = &s.human.model.meshes[0].prims[s.human.parts().iter().position(|p| *p == "mask").unwrap()];
        let mut sides: HashMap<[u32; 2], usize> = HashMap::new();
        for t in cloth.indices.as_chunks::<3>().0 {
            [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]].into_iter().for_each(|[a, b]| *sides.entry([a.min(b), a.max(b)]).or_default() += 1);
        }
        // Its lower edge, in the middle.
        let middle = cloth.positions.iter().map(|p| p.y).sum::<f32>() / cloth.positions.len() as f32;
        let edge: Vec<f32> = sides.iter().filter(|e| *e.1 == 1).flat_map(|e| e.0).map(|v| cloth.positions[*v as usize]).filter(|p| p.x.abs() < 0.01 && p.y < middle).map(|p| p.y * 1000.0).collect();
        let (low, high) = edge.iter().fold((f32::MAX, f32::MIN), |r, y| (r.0.min(*y), r.1.max(*y)));
        assert!(edge.len() > 20, "{who}: {} places", edge.len());
        assert!(high - low < 8.0, "{who}: the edge of the mask goes {:.1} mm up and down under the chin", high - low);
    }
}

/// Not one black line: over the ink is a brown shade, wide at the chin and gone before the ears, and under it a little
/// of the jaw's shadow on the neck.
#[test]
fn the_line_along_a_jaw_has_more_than_one_shade() {
    for (name, doc) in [("drawn", drawn()), ("new", newcomer())] {
        let s = lined(&doc, 0.5, 1.0);
        let all = marks(&s, &picture(&lined(&doc, 0.5, 0.0)).2);
        let brown = |m: &Mark| m.off > 0.0 && (0.5..0.85).contains(&m.left.x) && m.left.x > m.left.z + 0.05;
        let [ink, over, ear] = [wide(&s, &all, 0.0, 0.3, |m| m.left.x < INK), wide(&s, &all, 0.0, 0.3, brown), wide(&s, &all, 0.8, 1.0, brown)];
        assert!(over > 0.5 * ink && ear < 0.2 * over, "{name}: {over:.2} mm of brown over {ink:.2} mm of ink at the chin, {ear:.2} at the ears");
        let under = wide(&s, &all, 0.0, 0.5, |m| m.off < 0.0 && (0.85..0.995).contains(&m.left.x) && m.left.x > m.left.z);
        assert!(under > 1.0, "{name}: {under:.2} mm of shadow under it");
    }
}

/// The edge moves as the skin under it does, also between that one's points: held as the nearest of them is, it was a saw
/// where a head turns on its neck.
#[test]
fn the_line_along_a_jaw_bends_evenly_as_a_head_turns() {
    let s = lined(&drawn(), 0.5, 1.0);
    let m = &s.human.model;
    let line = m.meshes[0].prims.iter().find(|p| p.material.is_some_and(|i| m.materials[i].name == "jaw_line")).unwrap();
    let held: Vec<HashMap<u16, f32>> = line.joints.as_ref().unwrap().iter().zip(line.weights.as_ref().unwrap()).step_by(8).map(|(j, w)| {
        let mut by = HashMap::new();
        j.iter().zip(w.to_array()).for_each(|(j, w)| *by.entry(*j).or_default() += w);
        by
    }).collect();
    let off = |a: &HashMap<u16, f32>, b: &HashMap<u16, f32>| a.keys().chain(b.keys()).collect::<std::collections::HashSet<_>>().into_iter().map(|j| (a.get(j).unwrap_or(&0.0) - b.get(j).unwrap_or(&0.0)).abs()).sum::<f32>();
    // From place to place: how much further it goes than half way between its neighbours.
    let half = |a: &HashMap<u16, f32>, b: &HashMap<u16, f32>| { let mut m: HashMap<u16, f32> = a.iter().map(|(j, w)| (*j, w * 0.5)).collect(); b.iter().for_each(|(j, w)| *m.entry(*j).or_default() += w * 0.5); m };
    let most = held.windows(3).map(|w| off(&w[1], &half(&w[0], &w[2]))).fold(0.0, f32::max);
    assert!(most < 0.06, "{most:.2} of a place is held otherwise than those beside it");
}

#[test]
fn the_line_along_a_jaw_is_one_even_line_in_every_face() {
    for (name, mut doc) in [("drawn", drawn()), ("new", newcomer())] {
        assert!(doc.settings.set("outline", 0.5) && doc.settings.set("gnm_line", 1.0));
        let mut s = of(&doc);
        for (face, does) in everything() {
            s.act(does);
            let (at, ..) = jaw_line(&s).unwrap();
            let (skin, _) = points(&s);
            let long: Vec<f32> = at.windows(2).map(|w| w[0].distance(w[1])).collect();
            let usual = long.iter().sum::<f32>() / long.len() as f32;
            assert!(long.iter().all(|l| (0.4..1.9).contains(&(l / usual))), "{name}, {face}: places {:.1} to {:.1} mm apart", long.iter().copied().fold(f32::MAX, f32::min) * 1000.0, long.iter().copied().fold(0.0, f32::max) * 1000.0);
            // Over a centimetre it turns no corner.
            let kink = at.windows(9).map(|w| (w[4] - w[0]).angle_between(w[8] - w[4]).to_degrees()).fold(0.0, f32::max);
            assert!(kink < 32.0, "{name}, {face}: it turns by {kink:.0} degrees at once");
            let off = at.iter().map(|p| skin.iter().map(|q| q.distance_squared(*p)).fold(f32::MAX, f32::min).sqrt()).fold(0.0, f32::max) * 1000.0;
            assert!(off < 5.0, "{name}, {face}: {off:.1} mm from the skin");
        }
    }
}

/// What is behind a pixel of a picture of somebody's head.
#[derive(Clone, Copy, PartialEq)]
enum Seen { Nothing, Skin, Border, Line }

/// Their skin with the border and the line along the jaw as they are drawn, seen from so far round them (degrees), and
/// how large a pixel is on it (millimetres).
fn seen_from(s: &mut Somebody, yaw: f32) -> (Vec<Seen>, usize, f32) {
    use wundur_render::gltf::Lit;
    use wundur_render::glam::Vec4;
    use wundur_render::view::{CpuRenderer, FrameRenderer, FrameSpec, Orbit};
    const WIDE: usize = 900;
    let m = &mut s.human.model;
    for (i, p) in m.meshes[0].prims.iter_mut().enumerate() {
        let Some(of) = p.material.map(|i| &mut m.materials[i]) else { continue };
        match (i, of.lit, of.name.as_str()) {
            (0, ..) => (of.base, of.base_tex) = (Vec4::ONE, None),
            (_, Lit::Shell, "jaw_line") => of.base = Vec4::new(0.0, 1.0, 0.0, 1.0),
            (_, Lit::Shell, _) if p.positions.len() == Gnm::get().corners.len() => of.base = Vec4::new(1.0, 0.0, 0.0, 1.0),
            _ => { p.indices.clear(); continue }
        }
        of.unlit = true;
    }
    let [l, r] = s.human.pupils();
    let (target, distance) = ((l + r) * 0.5 - Vec3::Y * 0.06, 0.42);
    let cam = Orbit { yaw, pitch: 0.0, distance, target }.camera();
    let picture = CpuRenderer.render(&s.human.model, &s.human.pose(None), &cam, &FrameSpec { width: WIDE as u32, height: WIDE as u32, look: Default::default(), best: false });
    let seen = picture.pixels().map(|p| match p.0 { [255, 255, 255, _] => Seen::Skin, [255, 0, 0, _] => Seen::Border, [0, 255, 0, _] => Seen::Line, _ => Seen::Nothing }).collect();
    (seen, WIDE, (cam.fov * 0.5).tan() * (distance - 0.08) * 2000.0 / WIDE as f32)
}

/// When a head turns, the corner of its jaw comes in front of the neck, and there the line along it is seen: the border
/// isn't drawn right beside that as well, and still goes on to where it starts. (What is firm under its chin has its
/// edge there soonest.)
#[test]
fn a_jaw_has_no_second_line_beside_the_one_along_it() {
    let firm = CharacterDoc { settings: drawn().settings.with("under_chin", -0.8), ..drawn() };
    for (name, doc) in [("drawn", drawn()), ("firm", firm), ("new", newcomer())] {
        let mut s = lined(&doc, 0.5, 1.0);
        for yaw in [5.0f32, 0.0, -5.0, -10.0, -15.0, -20.0] {
            let (seen, wide, mm) = seen_from(&mut s, yaw);
            let at = |x: i32, y: i32| seen[y as usize * wide + x as usize];
            let border: Vec<(i32, i32)> = (0..seen.len()).filter(|i| seen[*i] == Seen::Border).map(|i| ((i % wide) as i32, (i / wide) as i32)).collect();
            // The middle of the line in each column of the picture, from where it starts at that side to the chin.
            let line: Vec<(f32, f32)> = (0..wide as i32 / 2).filter_map(|x| {
                let on: Vec<i32> = (0..wide as i32).filter(|y| at(x, *y) == Seen::Line).collect();
                (!on.is_empty()).then(|| (x as f32, on.iter().sum::<i32>() as f32 / on.len() as f32))
            }).collect();
            let off = |(x, y): (i32, i32), q: &(f32, f32)| (q.0 - x as f32).hypot(q.1 - y as f32) * mm;
            let start = border.iter().map(|p| off(*p, &line[0])).fold(f32::MAX, f32::min);
            assert!(start < 1.5, "{name}, seen from {yaw}: the line starts {start:.1} mm from the border");
            // Beside it and not where it starts, and no edge of the neck: that has nothing behind it.
            let edge = (2.4 / mm) as i32;
            let inside = |(x, y): (i32, i32)| !(-edge..=edge).flat_map(|j| (-edge..=edge).map(move |i| (i, j))).filter(|(i, j)| i * i + j * j <= edge * edge).any(|(i, j)| at(x + i, y + j) == Seen::Nothing);
            let second = border.iter().filter(|p| p.0 > edge && p.0 < wide as i32 / 2 && p.1 > edge && p.1 < wide as i32 - edge).filter(|p| {
                let (i, off) = line.iter().map(|q| off(**p, q)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                i > 3 && (0.8..6.0).contains(&off) && inside(**p)
            }).count() as f32 * mm * mm;
            assert!(second < 1.0, "{name}, seen from {yaw}: {second:.1} square millimetres of a second one");
        }
    }
}

/// What a comic has: from wherever a head is seen its jaw is one line, from the chin to under the ear on that side.
#[test]
fn the_line_along_a_jaw_is_seen_whole_however_a_head_is_turned() {
    use wundur_render::glam::Quat;
    for (name, mut doc) in [("drawn", drawn()), ("new", newcomer())] {
        assert!(doc.settings.set("outline", 0.5) && doc.settings.set("gnm_line", 1.0));
        let s = of(&doc);
        let ((at, _, behind), (skin, _)) = (jaw_line(&s).unwrap(), points(&s));
        assert!(behind < 0.0, "it is drawn {behind} behind itself");
        let n = at.len() as f32 - 1.0;
        for turned in [0.0f32, 22.0, 35.0, 60.0, 90.0] {
            let by = Quat::from_rotation_y(turned.to_radians());
            let now: Vec<Vec3> = skin.iter().map(|p| by * *p).collect();
            // Their right side comes to the front (it is where the line starts); of the other, what is not round the chin.
            let (from, to) = (if turned < 60.0 { -0.55 } else { -0.7 }, if turned < 10.0 { 0.55 } else { 0.0 });
            let hidden = at.iter().enumerate().map(|(i, p)| (i as f32 / n * 2.0 - 1.0, by * *p)).filter(|(side, _)| (from..=to).contains(side)).filter(|(_, p)| met(&now, *p - Vec3::Z * behind, 2, true).is_some()).map(|x| x.0).collect::<Vec<_>>();
            assert!(hidden.is_empty(), "{name}, turned by {turned}: not to be seen at {hidden:.2?}");
        }
    }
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

/// How far the lips are from each other in the middle of the mouth, below 0 where they are pressed together (metres).
fn between_lips(s: &Somebody) -> f32 {
    let gnm = Gnm::get();
    let (at, _) = points(s);
    // The lower lip goes down with the jaw.
    let mut down = vec![0.0; gnm.points.len()];
    gnm.expression("jaw_drop").unwrap().iter().for_each(|(p, d)| down[*p as usize] = d.y);
    let front = gnm.points[gnm.skin..].iter().map(|p| p.z).fold(f32::MIN, f32::max);
    let red = (0..gnm.skin).filter(|p| (1..=4).contains(&gnm.from_inside[*p]) && gnm.points[*p].x.abs() < 0.003 && gnm.points[*p].z > front - 0.01 && gnm.points[*p].y < 1.545);
    let (lower, upper): (Vec<usize>, Vec<usize>) = red.partition(|p| down[*p] < -0.01);
    assert!(lower.len() > 3 && upper.len() > 3);
    upper.iter().map(|p| at[*p].y).fold(f32::MAX, f32::min) - lower.iter().map(|p| at[*p].y).fold(f32::MIN, f32::max)
}

#[test]
fn it_is_known_which_faces_keep_the_lips_from_closing() {
    let mut s = of(&newcomer());
    let all = MOVES.iter().map(|m| (m.0, vec![(m.0, 1.0)])).chain(FACES.iter().map(|f| (f.0, f.1.to_vec())));
    let mut kept = vec![];
    for (name, of) in all.chain([("half a gasp", vec![("Gasp", 0.4)]), ("two halves", vec![("Lips parted", 0.6), ("Upper lip raised", 0.6)])]) {
        s.act(Does { moves: of.clone(), says: vec![("viseme_PP", 1.0)], ..Default::default() });
        let far = between_lips(&s);
        // Nearly closed is as good as closed, or as open.
        assert!(moves::parts_the_lips(&of) == (far > 0.0) || far.abs() < 0.0015, "{name}: {:.1} mm", far * 1e3);
        if moves::parts_the_lips(&of) {
            kept.push(name);
        }
    }
    assert!(["Happy", "Angry", "Shocked", "Mouth open", "two halves"].iter().all(|n| kept.contains(n)) && !["Sad", "Glaring", "Smile", "Brows down", "half a gasp"].iter().any(|n| kept.contains(n)), "{kept:?}");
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

/// How far down brows are (millimetres): at the nose, in the middle and at the end.
fn brows_down(rest: &[Vec3], now: &[Vec3]) -> [f32; 3] {
    let (from, to) = rest.iter().map(|p| p.x).filter(|x| *x > 0.0).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    [(-0.01, 0.12), (0.4, 0.6), (0.85, 1.01)].map(|(a, b)| {
        let on: Vec<f32> = rest.iter().zip(now).filter(|(p, _)| p.x > from + (to - from) * a && p.x < from + (to - from) * b).map(|(p, q)| p.y - q.y).collect();
        on.iter().sum::<f32>() / on.len() as f32 * 1000.0
    })
}

#[test]
fn angry_brows_slant_down_to_the_nose() {
    let mut s = of(&newcomer());
    let at = s.human.parts().iter().position(|p| *p == "brows").unwrap();
    let brow = |s: &Somebody| s.human.model.meshes[0].prims[at].positions.clone();
    let rest = brow(&s);
    for face in ["Glaring", "Angry"] {
        s.act(wears(face));
        let [inner, middle, outer] = brows_down(&rest, &brow(&s));
        assert!(inner > 5.0 && inner > middle + 0.8 && inner > outer + 5.0, "{face}: {inner:.1} mm down at the nose, {middle:.1} in the middle, {outer:.1} at the end");
    }
    // Right down to the eyes, and as straight as they are at rest.
    s.act(furious());
    let [inner, middle, outer] = brows_down(&rest, &brow(&s));
    assert!(inner > 10.5 && (5.0..9.0).contains(&middle) && outer.abs() < 3.0, "furious: {inner:.1} mm down at the nose, {middle:.1} in the middle, {outer:.1} at the end");
}

/// How far their eyes are open round the pupils (millimetres): where nothing of the skin is before them.
fn eyes_open(s: &Somebody) -> f32 {
    let (skin, _) = points(s);
    let at = s.human.pupils().into_iter().flat_map(|p| (-2..=2).flat_map(move |x| (-24..=24).map(move |y| p + Vec3::new(x as f32 * 1.5, y as f32 * 0.5, -4.0) * 0.001)));
    at.filter(|p| met(&skin, *p, 2, true).is_none()).count() as f32 * 0.5 / 10.0
}

/// Nearly shut, they would look sleepy.
#[test]
fn angry_eyes_are_narrower_and_look_out_all_the_same() {
    let mut small = newcomer();
    for (id, v) in [("eye_size", 0.1), ("eye_width", 0.1), ("eye_tilt", 0.9), ("eye_inner", -1.0)] {
        assert!(small.settings.set(id, v), "{id}");
    }
    for (name, doc) in [("new", newcomer()), ("drawn", drawn()), ("with their outer corners down", small)] {
        let mut s = of(&doc);
        let rest = eyes_open(&s);
        for face in ["Glaring", "Angry"] {
            s.act(wears(face));
            let now = eyes_open(&s);
            assert!((0.65..0.88).contains(&(now / rest)), "{name}, {face}: {now:.1} of {rest:.1} mm open");
        }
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
        for (face, does) in FACES.map(|f| (f.0, wears(f.0))).into_iter().chain([("furious", furious())]) {
            s.act(does);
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

/// Lips are red up to where they bend into the skin round them: if less of them is, the rest is a swollen edge.
/// Towards the corners of a mouth the red gets narrower, or it has square ends.
#[test]
fn lips_are_red_as_far_as_they_go_and_come_to_a_point_at_the_corners() {
    let gnm = Gnm::get();
    let mut doc = newcomer();
    for (id, v) in [("moles", 0.0), ("freckles", 0.0), ("gnm_real", 1.0)] {
        assert!(doc.settings.set(id, v), "{id}");
    }
    let s = of(&doc);
    let m = &s.human.model;
    let skin = &m.meshes[0].prims[0];
    let image = m.materials[skin.material.unwrap()].base_tex.as_ref().unwrap().image.unwrap();
    let (w, h, px) = &m.images[image].as_ref().unwrap().levels[0];
    // How much more red than green there is round a corner of the skin.
    let red = |c: usize| {
        let at = skin.uv0.as_ref().unwrap()[c];
        let (x, y) = ((at.x * *w as f32) as usize, (at.y * *h as f32) as usize);
        let sum = (y - 3..=y + 3).flat_map(|y| (x - 3..=x + 3).map(move |x| (y * *w as usize + x) * 4)).fold([0.0f32; 2], |[r, g], i| [r + f32::from(px[i]), g + f32::from(px[i + 1])]);
        sum[0] / sum[1]
    };
    let between = Vec3::new(0.0, 1.5335, 0.145);
    for upper in [true, false] {
        // So many steps from the mouth's inside, and so far to the side.
        let on = |steps: u8, side: std::ops::Range<f32>| {
            let of: Vec<f32> = (0..gnm.corners.len()).filter(|c| { let v = gnm.corners[*c] as usize; let p = gnm.points[v]; gnm.from_inside[v] == steps && p.distance(between) < 0.04 && side.contains(&p.x.abs()) && (p.y > between.y - p.x.abs() * 0.12) == upper }).map(red).collect();
            assert!(of.len() > 3, "{} corners {steps} steps from the inside, {side:?}", of.len());
            of.iter().sum::<f32>() / of.len() as f32
        };
        // They bend between the fourth and the fifth.
        let (middle, end) = (0.0..0.013, 0.018..0.024);
        let (lip, cheek) = (on(2, middle.clone()), on(8, middle.clone()));
        let much = |steps: u8, side: &std::ops::Range<f32>| (on(steps, side.clone()) - cheek) / (lip - cheek);
        let (edge, past, corner) = (much(4, &middle), much(6, &middle), much(4, &end));
        let lip = if upper { "upper" } else { "lower" };
        assert!(edge > 0.45 && past < 0.2, "{lip} lip: {edge:.2} as red at its edge, {past:.2} past it");
        assert!(corner < edge * 0.5, "{lip} lip: {corner:.2} as red near its ends, {edge:.2} in the middle");
    }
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

/// A photograph shows the light in an eye as a drawing does. Without it nobody looks alive.
#[test]
fn eyes_have_a_light_in_them_however_real_they_are() {
    let doc = newcomer();
    // How much of the eyes' picture is nearly white.
    let light = |real: f32, light: f32| {
        let s = of(&CharacterDoc { settings: doc.settings.with("gnm_real", real).with("eye_light", light), ..doc.clone() });
        let (m, i) = (&s.human.model, s.human.parts().iter().position(|p| *p == "eyes").unwrap());
        let of = &m.materials[m.meshes[0].prims[i].material.unwrap()];
        let t = m.images[of.base_tex.as_ref().unwrap().image.unwrap()].as_ref().unwrap();
        t.levels[0].2.as_chunks::<4>().0.iter().filter(|c| c[..3].iter().all(|c| *c > 225)).count()
    };
    let drawn = light(0.0, 1.0);
    assert!(drawn > 100 + light(0.0, 0.0), "{drawn}");
    for real in [0.67, 1.0] {
        let now = light(real, 1.0);
        assert!(now * 10 > drawn * 8, "at {real} there is {now}, and {drawn} on a drawn one");
    }
}

/// What is wet on an eye glints as well, and elsewhere once a head turns.
#[test]
fn an_eye_with_a_light_in_it_has_no_second_one() {
    let doc = newcomer();
    for (light, much) in [(0.0, 1.0), (0.25, 0.5), (0.5, 0.0), (0.8, 0.0)] {
        let s = of(&CharacterDoc { settings: doc.settings.with("gnm_real", 1.0).with("eye_light", light), ..doc.clone() });
        let (m, i) = (&s.human.model, s.human.parts().iter().position(|p| *p == "eye_water").unwrap());
        let water = &m.meshes[0].prims[i];
        assert!(water.indices.len() > 300);
        // It glints as far as it is there.
        let there = m.materials[water.material.unwrap()].base.w;
        assert!((there - much).abs() < 1e-3, "with a light of {light} it glints by {there}");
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
