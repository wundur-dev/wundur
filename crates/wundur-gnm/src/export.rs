//! Somebody on Google's model as a file for a game: what [`wundur_human::export`] makes of our own people, with GNM's
//! skin, mouth and faces.
//!
//! No engine's own material looks at colours in a mesh's corners. Here those darken the skin just inside the lips and
//! behind the lids, and are all there is of the mouth. So a file has them in its pictures: the mouth gets one of its
//! own ([`mouth_picture`]), and those places of the skin get some of its picture that nothing else is on ([`strip`]).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::OnceLock;

use wundur_human::data::Body;
use wundur_human::export::{self, Exported, Options, Skin, Things, label};
use wundur_human::mouth::SOUNDS;
use wundur_human::{BLINK, CharacterDoc, Clips};
use wundur_render::glam::{Vec2, Vec3, Vec4Swizzles};
use wundur_render::gltf::{Material, Model, Prim, Shape, TexRef, Texture};

use crate::body::{Somebody, lit};
use crate::data::{Gnm, Part};
use crate::moves::{Does, Faces};

/// Whose they are, and the licences that have to be passed on with them.
const BODY_BY: [&str; 2] = [include_str!("../data/body-licence.txt"), include_str!("../data/GNM-LICENSE.txt")];

/// Where on the skin's picture the strip just inside the lips goes, and how much further than once round it is long.
const STRIP: [Vec2; 2] = [Vec2::new(0.716, 0.906), Vec2::new(0.990, 0.958)];
const ROUND: f32 = 1.08;
/// How many steps of triangles that is across.
const STEPS: f32 = 3.0;
/// The triangles between that dark and the lids go one by one into a row of small squares, two into each: where the row
/// starts, how large a square is, how many there are, and where in it their corners are, of [`SQUARE`].
const ROW: Vec2 = Vec2::new(0.713, 0.971);
const SQUARE: Vec2 = Vec2::new(24.0 / 4096.0, 24.0 / 2048.0);
const SQUARES: usize = 46;
const HALVES: [[Vec2; 3]; 2] = [[Vec2::splat(0.125), Vec2::new(0.66, 0.125), Vec2::new(0.125, 0.66)], [Vec2::splat(0.875), Vec2::new(0.34, 0.875), Vec2::new(0.875, 0.34)]];
/// And where what is behind the lids of each eye goes, their left and their right: around these, so far.
const SOCKETS: [Vec2; 2] = [Vec2::new(0.7035, 0.922), Vec2::new(0.7035, 0.968)];
const SOCKET: Vec2 = Vec2::new(0.0035, 0.014);

/// How far the pictures go on past the edge of a place on them, as a share of how high they are: seen from further off,
/// what is beside it shows in it.
const PAST: f32 = 0.006;

/// The mouth's picture: how wide and how high it is. From left to right there is more and more light, and from top to
/// bottom it goes over from teeth into gums and from those into the tongue.
const MOUTH: [u32; 2] = [256, 96];

/// The character as it stands, as a model of its own: what [`export::model`] makes, also of somebody who isn't on
/// Google's model.
pub fn model(doc: &CharacterDoc, who: &mut Somebody, clips: &Clips, o: &Options) -> Model {
    let motion = o.fit.then_some(&doc.motion);
    if !who.is_googles() {
        who.human.own_faces(&doc.faces);
        return export::model(&mut who.human, clips, motion, o);
    }
    let settings = *who.settings();
    if !o.helpers && settings.of("natural_joints") > 0.0 {
        return who.as_if(settings.with("natural_joints", 0.0), |who| model(doc, who, clips, o));
    }
    let mut things = gather(doc, who, o);
    things.lighten(&who.human, o);
    things.into_model(&who.human, clips, motion, o)
}

/// Write `doc`'s character to `to` (a `.glb`), and beside it whose it is, as [`export::write`] does.
pub fn write(doc: &CharacterDoc, who: &mut Somebody, clips: &Clips, to: &Path, o: &Options) -> Result<Exported, String> {
    if !who.is_googles() {
        who.human.own_faces(&doc.faces);
        return export::write(doc, &mut who.human, clips, to, o);
    }
    if o.capture {
        return Err("the shapes of face capture are only there for characters on Wundur's own model".into());
    }
    export::named(to)?;
    export::save(doc, &model(doc, who, clips, o), to, Some(&BODY_BY.concat()))
}

/// The shapes a file has, in their order, and what a face does for each.
fn shapes(faces: &Faces, o: &Options) -> Vec<(String, Does)> {
    let blink = (BLINK.to_string(), Does { shut: 1.0, ..Default::default() });
    let sounds = SOUNDS.iter().filter(|_| o.speech).map(|(n, ..)| (n.to_string(), Does { says: vec![(*n, 1.0)], ..Default::default() }));
    let asked = |n: &str| o.faces.as_ref().is_none_or(|f| f.iter().any(|f| faces.named(f) == Some(n)));
    let whole = faces.ready().into_iter().filter(|n| asked(n)).map(|n| (n.to_string(), Does { moves: faces.moves(n).unwrap_or_default().to_vec(), ..Default::default() }));
    [blink].into_iter().chain(sounds).chain(whole).collect()
}

/// What a file of them is made of.
fn gather(doc: &CharacterDoc, who: &mut Somebody, o: &Options) -> Things {
    let gnm = Gnm::get();
    let kinds = who.human.parts();
    let [teeth, cheeks] = who.mouth().expect("they are on Google's model");
    let of = |who: &Somebody, i: usize| -> (Vec<Vec3>, Vec<Vec3>) {
        let p = &who.human.model.meshes[0].prims[i];
        (p.positions.clone(), p.normals.clone().unwrap_or_default())
    };

    // How each shape has what a face moves, from how it rests.
    let was = who.does().clone();
    who.act(Does::default());
    let moved: Vec<usize> = (0..kinds.len()).filter(|i| matches!(kinds[*i], "" | "brows" | "lashes")).chain([teeth, cheeks]).collect();
    let rest: Vec<_> = moved.iter().map(|i| of(who, *i)).collect();
    let mut taken: HashMap<usize, Vec<Shape>> = HashMap::new();
    for (name, does) in shapes(&Faces::read(&doc.faces).0, o) {
        who.act(does);
        for (i, (at, faces)) in moved.iter().zip(&rest) {
            let now = of(who, *i);
            let by = |now: Vec<Vec3>, was: &[Vec3]| now.into_iter().zip(was).map(|(a, b)| a - *b).collect();
            taken.entry(*i).or_default().push(Shape { name: name.clone(), positions: by(now.0, at), normals: Some(by(now.1, faces)) });
        }
    }
    who.act(Does::default());

    let from = &who.human.model;
    let part = |i: usize| Prim { shapes: taken.get(&i).filter(|s| s.iter().any(|s| s.positions.iter().any(|d| d.length_squared() > 1e-9))).cloned().unwrap_or_default(), ..from.meshes[0].prims[i].clone() };
    let paint = |p: &Prim| from.materials[p.material.expect("it is painted")].clone();
    let mut images = from.images.clone();
    let (mut names, mut prims, mut materials) = (vec![], vec![], vec![]);
    for (i, kind) in kinds.iter().enumerate() {
        let p = part(i);
        let m = paint(&p);
        // Our own mouth is there and empty, and there may be water over their eyes that isn't to be seen.
        if p.indices.is_empty() || m.base.w <= 0.0 {
            continue;
        }
        names.push(if i == 0 { ("body", "Body") } else { (*kind, label(kind)) });
        prims.push(p);
        materials.push(m);
    }
    let skin = in_its_pictures(&mut prims[0], &materials[0], &mut images);
    if o.mouth() {
        names.push(("mouth", label("mouth")));
        prims.push(whole_mouth(part(teeth), part(cheeks)));
        images.push(Some(mouth_picture()));
        let picture = materials[0].base_tex.as_ref().map(|t| TexRef { image: Some(images.len() - 1), ..t.clone() });
        materials.push(Material { base_tex: picture, ..paint(&from.meshes[0].prims[teeth]) });
    }
    // Only pictures that something shows.
    let shows = |i: usize| materials.iter().any(|m| [&m.base_tex, &m.mr_tex, &m.normal_tex, &m.occlusion_tex, &m.emissive_tex].into_iter().flatten().any(|t| t.image == Some(i)));
    (0..images.len()).filter(|i| !shows(*i)).for_each(|i| images[i] = None);

    // What a corner of its skin is, is settled by the point it is at.
    let (base, unseen) = (&Body::get().base, who.human.unseen());
    let head: Vec<bool> = skin.iter().map(|c| gnm.uv[*c as usize].x > 0.5).collect();
    let point = |c: &u32| gnm.corners[*c as usize] as usize;
    let known = Skin {
        at: skin.iter().map(point).collect(),
        from: gnm.on.iter().map(|(v, k)| v.iter().zip(k.to_array()).map(|(v, k)| base[*v as usize] * k).sum()).collect(),
        hidden: skin.iter().zip(&head).map(|(c, head)| !head && gnm.on[point(c)].0.iter().all(|v| unseen[*v as usize])).collect(),
        head,
        finer: skin.len(),
    };
    let eyes = who.at_rest();
    let eyes = [eyes[eyes.len() - 2], eyes[eyes.len() - 1]];
    let things = Things::new(&who.human, names, prims, materials, images, known, Some(eyes));
    who.act(was);
    things
}

/// GNM's teeth, gums and tongue and the inside of the cheeks, as one mesh with a picture.
fn whole_mouth(teeth: Prim, cheeks: Prim) -> Prim {
    let gnm = Gnm::get();
    // Where on the picture each corner's colour is.
    let on = |p: &Prim, part: &dyn Fn(usize) -> Part| -> Vec<Vec2> {
        let red = |i: usize| p.colors.as_ref().map_or(1.0, |c| c[i].x);
        (0..p.positions.len()).map(|i| on_mouth_picture(part(i), red(i) / lit(part(i), 1.0).x)).collect()
    };
    let uv = [on(&teeth, &|i| gnm.parts[i]), on(&cheeks, &|_| Part::Gum)].concat();
    let n = teeth.positions.len() as u32;
    fn both<T: Clone>(a: Option<Vec<T>>, b: Option<Vec<T>>) -> Option<Vec<T>> {
        Some([a?, b?].concat())
    }
    let shapes = teeth.shapes.into_iter().zip(cheeks.shapes).map(|(a, b)| Shape { name: a.name, positions: [a.positions, b.positions].concat(), normals: both(a.normals, b.normals) }).collect();
    Prim {
        positions: [teeth.positions, cheeks.positions].concat(),
        normals: both(teeth.normals, cheeks.normals),
        uv0: Some(uv),
        uv1: None,
        colors: None,
        joints: both(teeth.joints, cheeks.joints),
        weights: both(teeth.weights, cheeks.weights),
        indices: teeth.indices.into_iter().chain(cheeks.indices.into_iter().map(|i| i + n)).collect(),
        material: None,
        shapes,
        told: vec![],
    }
}

/// The rows of the mouth's picture.
const ROWS: [Part; 3] = [Part::Tooth, Part::Gum, Part::Tongue];

/// Where on it a part is with so much light on it.
fn on_mouth_picture(part: Part, light: f32) -> Vec2 {
    let row = ROWS.iter().position(|r| *r == part).unwrap_or(0);
    let wide = MOUTH[0] as f32;
    Vec2::new((0.5 + light.clamp(0.0, 1.0) * (wide - 1.0)) / wide, (row as f32 + 0.5) / ROWS.len() as f32)
}

fn mouth_picture() -> Texture {
    Texture::new(image_of(MOUTH, |x, y| {
        let light = x as f32 / (MOUTH[0] - 1) as f32;
        let row = ((y as f32 + 0.5) / MOUTH[1] as f32 * ROWS.len() as f32 - 0.5).clamp(0.0, ROWS.len() as f32 - 1.0);
        let below = (row as usize + 1).min(ROWS.len() - 1);
        lit(ROWS[row as usize], light).lerp(lit(ROWS[below], light), row.fract())
    }))
}

fn image_of([w, h]: [u32; 2], color: impl Fn(u32, u32) -> Vec3) -> image::RgbaImage {
    image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(written(color(x, y))))
}

/// A picture's number for so much light, and back.
fn number(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn light(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn written(c: Vec3) -> [u8; 4] {
    let [r, g, b] = c.to_array().map(|c| (number(c) * 255.0).round() as u8);
    [r, g, b, 255]
}

/// What a picture has at a place, from 0 to 1: between the four pixels round it, each as `of` reads it.
fn at(t: &Texture, uv: Vec2, of: impl Fn(f32) -> f32) -> Vec3 {
    let (w, h, px) = &t.levels[0];
    let p = uv * Vec2::new(*w as f32, *h as f32) - 0.5;
    let (from, k) = (p.floor(), p - p.floor());
    let pixel = |x: f32, y: f32| {
        let i = ((from.y + y).clamp(0.0, *h as f32 - 1.0) as usize * *w as usize + (from.x + x).clamp(0.0, *w as f32 - 1.0) as usize) * 4;
        Vec3::from(std::array::from_fn(|c| of(f32::from(px[i + c]) / 255.0)))
    };
    pixel(0.0, 0.0).lerp(pixel(1.0, 0.0), k.x).lerp(pixel(0.0, 1.0).lerp(pixel(1.0, 1.0), k.x), k.y)
}

/// The skin just inside GNM's lips, laid flat: how far round the mouth each of its points is (0 to 1), and how many
/// steps from the inside. In our picture it shares its place with other skin.
fn strip() -> &'static HashMap<usize, Vec2> {
    static STRIP: OnceLock<HashMap<usize, Vec2>> = OnceLock::new();
    STRIP.get_or_init(|| {
        let gnm = Gnm::get();
        let lips = &gnm.points[gnm.skin..gnm.skin + gnm.parts.len()];
        let front = lips.iter().copied().reduce(|a, b| if b.z > a.z { b } else { a }).unwrap_or_default();
        let near = |v: usize| gnm.points[v].distance(front) < 0.045;
        let point = |c: &u32| gnm.corners[*c as usize] as usize;
        let of: Vec<[usize; 3]> = gnm.triangles.as_chunks::<3>().0.iter().map(|t| std::array::from_fn(|i| point(&t[i])))
            .filter(|t: &[usize; 3]| !t.iter().all(|v| gnm.is_inside(*v)) && t.iter().any(|v| gnm.from_inside[*v] < STEPS as u8 && near(*v)))
            .collect();
        // Which way it goes round is told with the mouth open.
        let mut open = gnm.points.clone();
        gnm.expression("jaw_drop").into_iter().flatten().for_each(|(i, d)| open[*i as usize] += *d);
        let (low, high) = of.iter().flatten().map(|v| open[*v]).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5);
        let turn = |v: usize| { let p = (open[v] - middle) / half; p.y.atan2(p.x) / std::f32::consts::TAU + 0.5 };
        let mut beside: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for t in &of {
            for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)].map(|(a, b)| (t[a], t[b])) {
                let all = beside.entry(a).or_default();
                if !all.contains(&b) { all.push(b) }
            }
        }
        let step = |v: usize| gnm.from_inside[v];
        let mut out: HashMap<usize, Vec2> = beside.keys().map(|v| (*v, Vec2::new(turn(*v), f32::from(step(*v))))).collect();
        // Its two edges, from one point to the next.
        for edge in [0, STEPS as u8] {
            let Some(first) = beside.keys().copied().filter(|v| step(*v) == edge).min_by(|a, b| turn(*a).total_cmp(&turn(*b))) else { continue };
            let mut round = vec![first];
            while let Some(next) = beside[&round[round.len() - 1]].iter().copied().find(|b| step(*b) == edge && !round.contains(b) && (round.len() > 1 || (turn(*b) - turn(first)).rem_euclid(1.0) < 0.5)) {
                round.push(next);
            }
            let n = round.len() as f32;
            round.iter().enumerate().for_each(|(i, v)| { out.insert(*v, Vec2::new((turn(first) + i as f32 / n).fract(), f32::from(edge))); });
        }
        // They stay. What is between them goes to the middle of what it is next to, again and again: then no triangle
        // lies on another, though the steps aren't all alike.
        for _ in 0..400 {
            for (v, beside) in beside.iter().filter(|b| (1..STEPS as u8).contains(&step(*b.0))) {
                let was = out[v];
                let by = beside.iter().map(|b| { let d = out[b] - was; Vec2::new(d.x - d.x.round(), d.y) }).sum::<Vec2>() / beside.len() as f32;
                out.insert(*v, Vec2::new((was.x + by.x).rem_euclid(1.0), was.y + by.y));
            }
        }
        out
    })
}

/// A triangle of the skin with a place of its own on the pictures: where its corners are, how each was coloured, and
/// where it was on the pictures and is now.
struct Moves {
    at: [Vec3; 3],
    faces: Vec3,
    colors: [Vec3; 3],
    was: [Vec2; 3],
    is: [Vec2; 3],
}

impl Moves {
    /// Which way its picture goes to the right, and up, on the skin.
    fn ways(&self, uv: &[Vec2; 3]) -> [Vec3; 2] {
        let ([p, q], [a, b]) = ([self.at[1] - self.at[0], self.at[2] - self.at[0]], [uv[1] - uv[0], uv[2] - uv[0]]);
        let det = a.perp_dot(b);
        let right = ((p * b.y - q * a.y) * det.signum()).reject_from(self.faces).normalize_or(Vec3::X);
        let down = (q * a.x - p * b.x) * det.signum();
        let up = self.faces.cross(right);
        [right, if up.dot(down) > 0.0 { -up } else { up }]
    }
}

/// Paint into the skin's pictures what the colours in its corners say, for they go: which of GNM's corners each of its
/// corners is now. The dark just inside the lips and behind the lids gets places of its own.
fn in_its_pictures(skin: &mut Prim, paint: &Material, images: &mut [Option<Texture>]) -> Vec<u32> {
    let gnm = Gnm::get();
    let mut corners: Vec<u32> = (0..skin.positions.len() as u32).collect();
    let (Some(colors), Some(mut uv)) = (skin.colors.take(), skin.uv0.take()) else { return corners };
    let point = |c: u32| gnm.corners[c as usize] as usize;
    let normals = skin.normals.clone().unwrap_or_default();
    let size = STRIP[1] - STRIP[0];
    let lay = |p: Vec2, once: f32| STRIP[0] + Vec2::new((p.x + once) / ROUND, p.y / STEPS) * size;
    let mut copies: HashMap<(usize, bool), u32> = HashMap::new();
    let (mut dark, mut alone, mut sockets) = (vec![], 0, [None; 2]);
    for t in skin.indices.as_chunks_mut::<3>().0 {
        let was = *t;
        if was.iter().all(|c| gnm.is_inside(point(*c))) {
            // All of it is one colour, from the skin below that eye.
            let eye = usize::from(gnm.points[point(was[0])].x < 0.0);
            sockets[eye].get_or_insert((uv[was[0] as usize], colors[was[0] as usize].xyz()));
            continue;
        }
        if was.iter().all(|c| colors[*c as usize].xyz() == Vec3::ONE) {
            continue;
        }
        let mut put = |c: u32, to: Vec2| {
            corners.push(c);
            uv.push(to);
            corners.len() as u32 - 1
        };
        if let [Some(a), Some(b), Some(c)] = was.map(|c| strip().get(&point(c)).copied()) {
            // Where it goes round past its beginning, there is a second one of those.
            let far = [a, b, c].iter().any(|p| p.x > 0.75);
            for (i, p) in [a, b, c].into_iter().enumerate() {
                let again = far && p.x < 0.25;
                t[i] = *copies.entry((point(was[i]), again)).or_insert_with(|| put(was[i], lay(p, if again { 1.0 } else { 0.0 })));
            }
        } else if alone / 2 < SQUARES {
            let from = ROW + Vec2::new((alone / 2) as f32, 0.0) * SQUARE;
            (0..3).for_each(|i| t[i] = put(was[i], from + HALVES[alone % 2][i] * SQUARE));
            alone += 1;
        } else {
            continue;
        }
        let at = was.map(|c| skin.positions[c as usize]);
        dark.push(Moves { at, faces: was.iter().map(|c| normals[*c as usize]).sum::<Vec3>().normalize_or(Vec3::Z), colors: was.map(|c| colors[c as usize].xyz()), was: was.map(|c| uv[c as usize]), is: t.map(|c| uv[c as usize]) });
    }
    for t in skin.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|c| gnm.is_inside(point(corners[*c as usize])))) {
        let eye = usize::from(gnm.points[point(t[0])].x < 0.0);
        t.iter().for_each(|c| uv[*c as usize] = SOCKETS[eye]);
    }
    fn pick<T: Copy>(v: &mut Vec<T>, more: &[u32]) {
        v.extend(more.iter().map(|c| v[*c as usize]).collect::<Vec<T>>());
    }
    let more = &corners[skin.positions.len()..];
    pick(&mut skin.positions, more);
    skin.normals.iter_mut().for_each(|v| pick(v, more));
    skin.joints.iter_mut().for_each(|v| pick(v, more));
    skin.weights.iter_mut().for_each(|v| pick(v, more));
    for s in &mut skin.shapes {
        pick(&mut s.positions, more);
        s.normals.iter_mut().for_each(|v| pick(v, more));
    }
    // Which of its triangles go in a lighter file is settled by the same.
    (skin.uv0, skin.uv1) = (Some(uv.clone()), Some(uv));

    let picture = |t: &Option<TexRef>| t.as_ref().and_then(|t| t.image);
    let (base, relief) = (picture(&paint.base_tex), picture(&paint.normal_tex));
    let mut all: Vec<usize> = [base, relief, picture(&paint.mr_tex), picture(&paint.occlusion_tex)].into_iter().flatten().collect();
    all.sort_unstable();
    all.dedup();
    for i in all {
        let Some(from) = images[i].take() else { continue };
        let there = from.clone();
        images[i] = Some(from.drawn_on(|wide, px| {
            let size = Vec2::new(wide as f32, (px.len() / 4 / wide) as f32);
            each_near(&dark, size, |pixel, m, k| {
                let uv = (0..3).map(|c| m.was[c] * k[c]).sum::<Vec2>();
                let to = if Some(i) == base {
                    written(at(&there, uv, light) * (0..3).map(|c| m.colors[c] * k[c]).sum::<Vec3>())
                } else if Some(i) == relief {
                    // The same way out of the skin, told by the ways this place of the picture goes on it.
                    let n = at(&there, uv, |c| c) * 2.0 - 1.0;
                    let ([right, up], to) = (m.ways(&m.was), m.ways(&m.is));
                    let way = right * n.x + up * n.y;
                    let n = Vec3::new(way.dot(to[0]), way.dot(to[1]), n.z);
                    plainly(n * 0.5 + 0.5)
                } else {
                    plainly(at(&there, uv, |c| c))
                };
                px[pixel * 4..pixel * 4 + 4].copy_from_slice(&to);
            });
            for (eye, (from, color)) in sockets.iter().enumerate().filter_map(|(i, s)| Some((i, (*s)?))) {
                let to = if Some(i) == base { written(at(&there, from, light) * color) } else if Some(i) == relief { [128, 128, 255, 255] } else { plainly(at(&there, from, |c| c)) };
                let (low, high) = ((SOCKETS[eye] - SOCKET) * size, (SOCKETS[eye] + SOCKET) * size);
                for (x, y) in (low.y as usize..=high.y as usize).flat_map(|y| (low.x as usize..=high.x as usize).map(move |x| (x, y))) {
                    px[(y * wide + x) * 4..][..4].copy_from_slice(&to);
                }
            }
        }));
    }
    corners
}

fn plainly(c: Vec3) -> [u8; 4] {
    let [r, g, b] = c.to_array().map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    [r, g, b, 255]
}

/// Every pixel of a picture so large that is on one of these, or not far [past](PAST) its edges: which it is, the one of them it is
/// on or nearest to, and how much of each of its corners is in it.
fn each_near(all: &[Moves], size: Vec2, mut to: impl FnMut(usize, &Moves, [f32; 3])) {
    let past = PAST * size.y;
    let mut best: HashMap<usize, (f32, usize, [f32; 3])> = HashMap::new();
    for (i, m) in all.iter().enumerate() {
        let [a, b, c] = m.is.map(|p| p * size);
        let area = (b - a).perp_dot(c - a);
        let (low, high) = (a.min(b).min(c) - past, (a.max(b).max(c) + past).min(size - 1.0));
        for y in low.y.max(0.0) as usize..=high.y as usize {
            for x in low.x.max(0.0) as usize..=high.x as usize {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let near = [(a, b), (b, c), (c, a)].map(|(u, v)| {
                    let along = ((p - u).dot(v - u) / (v - u).length_squared().max(1e-9)).clamp(0.0, 1.0);
                    u + (v - u) * along
                });
                let shares = |p: Vec2| [(b, c), (c, a), (a, b)].map(|(u, v)| (u - p).perp_dot(v - p) / area);
                let on = shares(p);
                let (off, on) = if on.iter().all(|k| *k >= 0.0) { (0.0, on) } else {
                    let q = near.into_iter().min_by(|u, v| u.distance_squared(p).total_cmp(&v.distance_squared(p))).unwrap_or(a);
                    (q.distance(p), shares(q).map(|k| k.clamp(0.0, 1.0)))
                };
                let pixel = y * size.x as usize + x;
                if off <= past && area.abs() > 1e-9 && best.get(&pixel).is_none_or(|b| off < b.0) {
                    best.insert(pixel, (off, i, on));
                }
            }
        }
    }
    best.into_iter().for_each(|(pixel, (_, i, on))| to(pixel, &all[i], on));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Else some of it would be painted over by other skin.
    #[test]
    fn the_skin_inside_the_lips_lies_flat_beside_itself() {
        let gnm = Gnm::get();
        let strip = strip();
        let mut ways = [0; 2];
        for t in gnm.triangles.as_chunks::<3>().0 {
            let t = t.map(|c| gnm.corners[c as usize] as usize);
            let [Some(a), Some(b), Some(c)] = t.map(|v| strip.get(&v).copied()) else { continue };
            // (Those between two points of its outer edge are beside it.)
            if [a, b, c].iter().all(|p| p.y >= STEPS) || t.iter().all(|v| gnm.is_inside(*v)) {
                continue;
            }
            let far = [a, b, c].iter().any(|p| p.x > 0.75);
            let [a, b, c] = [a, b, c].map(|p| if far && p.x < 0.25 { p + Vec2::X } else { p });
            assert!([a, b, c].iter().all(|p| p.x < ROUND), "{a} {b} {c}");
            let area = (b - a).perp_dot(c - a);
            assert!(area.abs() > 1e-4, "{a} {b} {c}");
            ways[usize::from(area > 0.0)] += 1;
        }
        assert!(ways.iter().sum::<i32>() == 354 && ways.contains(&0), "{ways:?}");
    }

    /// Nor may the new places lie where anything of our picture's is.
    #[test]
    fn its_places_on_the_picture_are_free() {
        // (It is twice as wide as it is high.)
        let past = Vec2::new(PAST / 2.0, PAST);
        let ends = [[STRIP[0] - past, STRIP[1] + past], [ROW, ROW + SQUARE * Vec2::new(SQUARES as f32, 1.0)], [SOCKETS[0] - SOCKET, SOCKETS[0] + SOCKET], [SOCKETS[1] - SOCKET, SOCKETS[1] + SOCKET]];
        for uv in wundur_human::skin_uv() {
            assert!(!ends.iter().any(|[low, high]| uv.cmpge(*low).all() && uv.cmple(*high).all()), "{uv}");
        }
        for (i, [low, high]) in ends.iter().enumerate() {
            assert!(ends.iter().enumerate().all(|(j, e)| i == j || low.cmpgt(e[1]).any() || high.cmplt(e[0]).any()) && high.max_element() < 1.0);
        }
    }

    #[test]
    fn relief_turned_with_its_picture_is_the_same_relief() {
        let of = |is: [Vec2; 3]| Moves { at: [Vec3::ZERO, Vec3::X, Vec3::Y], faces: Vec3::Z, colors: [Vec3::ONE; 3], was: [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::ZERO], is };
        // Upright, up is up; a quarter round, right is up; mirrored, right is left.
        for (is, right, up) in [([Vec2::Y, Vec2::ONE, Vec2::ZERO], Vec3::X, Vec3::Y), ([Vec2::ZERO, Vec2::Y, Vec2::X], Vec3::Y, Vec3::NEG_X), ([Vec2::ONE, Vec2::Y, Vec2::X], Vec3::NEG_X, Vec3::Y)] {
            let m = of(is);
            assert!(m.ways(&m.was)[0].distance(Vec3::X) < 1e-6 && m.ways(&m.was)[1].distance(Vec3::Y) < 1e-6);
            assert!(m.ways(&m.is)[0].distance(right) < 1e-6 && m.ways(&m.is)[1].distance(up) < 1e-6, "{:?} for {is:?}", m.ways(&m.is));
        }
    }
}
