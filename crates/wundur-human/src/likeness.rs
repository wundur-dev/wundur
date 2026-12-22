//! Making a face like the one in a picture: marks on the picture (the pupils, the corners of
//! the mouth, the outline of the jaw), and the sliders worked out that put the same places of
//! the face there. What no slider reaches is left to the handles ([`crate::handles`]), a little.
//!
//! A picture shows only the front. What it says nothing about (how far the nose, the lips and
//! the chin stand out) is left as it is set. A face here is the same on both sides, so a picture's
//! two sides are taken together.
//!
//! Lengths are shares of the distance between the pupils; heights are from their line, up.

use std::collections::{BTreeMap, BTreeSet};

use wundur_render::glam::{Vec2, Vec3};

use crate::body::{asked, blend, limited};
use crate::data::Body;
use crate::{HANDLES, Settings, Wear, handles};

/// Something seen on a face from the front.
pub struct Mark {
    pub id: &'static str,
    pub label: &'static str,
    /// On both sides: in a picture, `left <id>` and `right <id>`, theirs.
    pub paired: bool,
    /// How much it counts.
    weight: f32,
    /// The handle that moves it, for what the sliders leave.
    handle: Option<&'static str>,
}

const fn mark(id: &'static str, label: &'static str, paired: bool, weight: f32, handle: Option<&'static str>) -> Mark {
    Mark { id, label, paired, weight, handle }
}

#[rustfmt::skip]
pub const MARKS: [Mark; 24] = [
    mark("pupil", "Pupil", true, 0.0, None),
    mark("eye_inner", "Inner eye corner", true, 0.7, Some("eye_inner")),
    mark("eye_outer", "Outer eye corner", true, 0.8, Some("eye_outer")),
    mark("lid_top", "Upper lid", true, 0.6, Some("lid_top")),
    mark("lid_bottom", "Lower lid", true, 0.6, Some("lid_bottom")),
    mark("brow_inner", "Brow, inner end", true, 1.0, None),
    mark("brow_middle", "Brow, middle", true, 1.0, None),
    mark("brow_outer", "Brow, outer end", true, 1.0, None),
    mark("nose_side", "Side of the nose", true, 1.0, Some("nose_side")),
    mark("nose_base", "Under the nose", false, 1.0, Some("nose_base")),
    mark("lip_top", "Top of the lips", false, 1.0, Some("lip_top")),
    mark("mouth_line", "Between the lips", false, 1.0, Some("mouth_line")),
    mark("lip_bottom", "Bottom of the lips", false, 1.0, Some("lip_bottom")),
    mark("mouth_corner", "Mouth corner", true, 1.0, Some("mouth_corner")),
    mark("chin", "Chin", false, 1.0, Some("chin")),
    // The outline: how wide the face is at that height, wherever along it the mark is put.
    mark("face_eyes", "Outline by the eyes", true, 1.0, Some("cheek")),
    mark("face_nose", "Outline by the nose", true, 1.0, Some("cheek_low")),
    mark("face_mouth", "Outline by the mouth", true, 1.0, Some("jaw")),
    mark("face_jaw", "Outline of the jaw", true, 1.0, Some("jaw_low")),
    mark("face_chin", "Outline by the chin", true, 1.0, Some("chin_side")),
    mark("ear_top", "Top of the ear", true, 0.4, Some("ear_top")),
    mark("ear_side", "Edge of the ear", true, 0.4, Some("ear_side")),
    mark("ear_bottom", "Ear lobe", true, 0.4, Some("ear_bottom")),
    mark("skull", "Outline above the ear", true, 0.4, Some("skull")),
];

/// Whether what counts of a mark is only how wide the face is there.
fn is_outline(id: &str) -> bool {
    id.starts_with("face_") || id == "skull"
}

/// Whether only how far out it is counts: where along the nose or the ear it was put says little.
fn is_across(id: &str) -> bool {
    is_outline(id) || matches!(id, "nose_side" | "ear_side")
}

/// Marks on a picture, in its pixels from the top left: `chin`, `left pupil`, `right pupil`.
pub type Marks = BTreeMap<String, [f32; 2]>;

/// Every mark's name on a picture.
pub fn names() -> impl Iterator<Item = (String, &'static Mark)> {
    MARKS.iter().flat_map(|m| {
        let of = if m.paired { vec![format!("left {}", m.id), format!("right {}", m.id)] } else { vec![m.id.to_string()] };
        of.into_iter().map(move |n| (n, m))
    })
}

/// How much further out than it draws them a finder's marks are (shares of the distance between
/// the pupils), as measured on faces whose marks are known: across at the corners of the eyes, up
/// and down at the lids, and across at the nose and the outline by the eyes and by the mouth.
const CORNER: f32 = 0.048;
const LIDS: [f32; 2] = [0.042, 0.023];
const NOSE: f32 = 0.02;
const OUTLINE: [f32; 2] = [0.05, 0.03];

/// What a face finder draws on a picture, each part as points in pixels from the top left.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// From one ear round the chin to the other.
    pub outline: Vec<[f32; 2]>,
    pub eyes: [Vec<[f32; 2]>; 2],
    pub brows: [Vec<[f32; 2]>; 2],
    pub pupils: [[f32; 2]; 2],
    pub nose: Vec<[f32; 2]>,
    pub lips: Vec<[f32; 2]>,
    pub between_lips: Vec<[f32; 2]>,
}

impl Found {
    /// The marks in it. (A finder knows nothing of the ears, nor of the head above them.)
    pub fn marks(&self) -> Marks {
        let mut out = Marks::new();
        let mean = |p: &[Vec2]| p.iter().sum::<Vec2>() / p.len().max(1) as f32;
        let all = |p: &[[f32; 2]]| -> Vec<Vec2> { p.iter().map(|p| Vec2::from(*p)).collect() };
        // Theirs: their left is on the picture's right.
        let mut pupils = self.pupils.map(Vec2::from);
        pupils.sort_by(|a, b| b.x.total_cmp(&a.x));
        let [l, r] = pupils;
        if (l - r).length() < 2.0 {
            return out;
        }
        let (middle, across) = ((l + r) * 0.5, (l - r).normalize());
        let down = Vec2::new(-across.y, across.x);
        let unit = (l - r).length();
        // On the picture turned level: across, and down, from the pupils' middle.
        let to = |p: Vec2| Vec2::new((p - middle).dot(across), (p - middle).dot(down));
        let back = |p: Vec2| (middle + across * p.x + down * p.y).to_array();
        let level = |p: &[[f32; 2]]| -> Vec<Vec2> { all(p).into_iter().map(to).collect() };
        let mut put = |id: &str, p: Vec2| { out.insert(id.to_string(), back(p)); };
        for (side, p) in [("left", l), ("right", r)] {
            put(&format!("{side} pupil"), to(p));
        }
        for (parts, eye) in [(&self.eyes, true), (&self.brows, false)] {
            for part in parts.iter().map(|p| level(p)).filter(|p| p.len() >= 4) {
                let (side, way) = if mean(&part).x > 0.0 { ("left", 1.0) } else { ("right", -1.0) };
                let mut p = part;
                p.sort_by(|a, b| (a.x * way).total_cmp(&(b.x * way)));
                let n = p.len();
                if eye {
                    put(&format!("{side} eye_inner"), p[0] - Vec2::X * way * CORNER * unit);
                    put(&format!("{side} eye_outer"), p[n - 1] + Vec2::X * way * CORNER * unit);
                    let mut lids = p[1..n - 1].to_vec();
                    lids.sort_by(|a, b| a.y.total_cmp(&b.y));
                    let half = lids.len() / 2;
                    put(&format!("{side} lid_top"), mean(&lids[..half]) - Vec2::Y * LIDS[0] * unit);
                    put(&format!("{side} lid_bottom"), mean(&lids[lids.len() - half..]) + Vec2::Y * LIDS[1] * unit);
                } else {
                    put(&format!("{side} brow_inner"), mean(&p[..2]));
                    put(&format!("{side} brow_middle"), mean(&p[n / 2 - 1..=n / 2]));
                    put(&format!("{side} brow_outer"), mean(&p[n - 2..]));
                }
            }
        }
        let ends = |p: &[Vec2]| (p.iter().copied().min_by(|a, b| a.x.total_cmp(&b.x)), p.iter().copied().max_by(|a, b| a.x.total_cmp(&b.x)));
        let nose = level(&self.nose);
        if let (Some(a), Some(b)) = ends(&nose) {
            let mid = (a.x + b.x) * 0.5;
            put("right nose_side", a - Vec2::X * NOSE * unit);
            put("left nose_side", b + Vec2::X * NOSE * unit);
            put("nose_base", Vec2::new(mid, nose.iter().map(|p| p.y).fold(f32::MIN, f32::max)));
        }
        let lips = level(&self.lips);
        if let (Some(a), Some(b)) = ends(&lips) {
            let mid = (a.x + b.x) * 0.5;
            // The nearest its middle, above and below the corners.
            let by = |above: bool| lips.iter().filter(|p| (p.y < (a.y + b.y) * 0.5) == above && **p != a && **p != b).min_by(|p, q| (p.x - mid).abs().total_cmp(&(q.x - mid).abs())).copied();
            let line = level(&self.between_lips).iter().min_by(|p, q| (p.x - mid).abs().total_cmp(&(q.x - mid).abs())).copied();
            put("right mouth_corner", a);
            put("left mouth_corner", b);
            for (id, p) in [("lip_top", by(true)), ("lip_bottom", by(false)), ("mouth_line", line)] {
                if let Some(p) = p {
                    put(id, p);
                }
            }
            let outline = level(&self.outline);
            if let Some(chin) = outline.iter().copied().max_by(|p, q| p.y.total_cmp(&q.y)) {
                put("chin", chin);
                let mouth = line.map_or((a.y + b.y) * 0.5, |l| l.y);
                let nose = nose.iter().map(|p| p.y).fold(0.0, f32::max);
                for (id, y, out) in [("face_eyes", 0.03 * unit, OUTLINE[0]), ("face_nose", nose * 0.85, OUTLINE[0]), ("face_mouth", mouth, OUTLINE[1]), ("face_jaw", (mouth + chin.y) * 0.5, 0.0), ("face_chin", mouth * 0.2 + chin.y * 0.8, 0.0)] {
                    let cross: Vec<f32> = outline.windows(2).filter(|w| (w[0].y - y) * (w[1].y - y) <= 0.0 && w[0].y != w[1].y).map(|w| w[0].x + (w[1].x - w[0].x) * (y - w[0].y) / (w[1].y - w[0].y)).collect();
                    for (side, x) in [("right", cross.iter().copied().fold(f32::MAX, f32::min)), ("left", cross.iter().copied().fold(f32::MIN, f32::max))] {
                        if x.abs() < 1e6 && (x > 0.0) == (side == "left") {
                            put(&format!("{side} {id}"), Vec2::new(x + out * unit * x.signum(), y));
                        }
                    }
                }
            }
        }
        out
    }
}

/// The pupils' middle and the way from their right to their left, as long as that is.
fn level(marks: &Marks) -> Result<(Vec2, Vec2), String> {
    let at = |n: &str| marks.get(n).map(|p| Vec2::from(*p)).ok_or(format!("the {n} isn't marked: a picture is measured by its pupils"));
    let (l, r) = (at("left pupil")?, at("right pupil")?);
    if (l - r).x < 4.0 {
        return Err("the left pupil has to be to the right of the right one: they are the character's own left and right".into());
    }
    Ok(((l + r) * 0.5, l - r))
}

/// What a picture says of each mark: how far out, and up. Both sides', taken together.
fn wanted(marks: &Marks) -> Result<Vec<(usize, Vec2)>, String> {
    let (middle, across) = level(marks)?;
    let (out, up) = (across / across.length_squared(), Vec2::new(across.y, -across.x) / across.length_squared());
    let to = |p: &[f32; 2]| { let d = Vec2::from(*p) - middle; Vec2::new(d.dot(out), d.dot(up)) };
    Ok((MARKS.iter().enumerate())
        .filter(|(_, m)| m.weight > 0.0)
        .filter_map(|(i, m)| {
            if !m.paired {
                return marks.get(m.id).map(|p| (i, Vec2::new(0.0, to(p).y)));
            }
            let l = marks.get(&format!("left {}", m.id)).map(to);
            let r = marks.get(&format!("right {}", m.id)).map(to).map(|p| Vec2::new(-p.x, p.y));
            match (l, r) {
                (Some(l), Some(r)) => Some((i, (l + r) * 0.5)),
                (l, r) => l.or(r).map(|p| (i, p)),
            }
        })
        .collect())
}

/// The body's places the marks are at, and those its outline is among.
struct Places {
    pupils: [[usize; 4]; 2],
    /// The outline's patches: the face without the neck, and without the ears.
    face: Vec<[usize; 3]>,
    /// The middle of the chin.
    chin: Vec<usize>,
}

const PUPILS: [[usize; 4]; 2] = [[14616, 14607, 14625, 14598], [14688, 14679, 14697, 14670]];

impl Places {
    fn get() -> &'static Places {
        static AT: std::sync::OnceLock<Places> = std::sync::OnceLock::new();
        AT.get_or_init(|| {
            let body = Body::get();
            let base = &body.base;
            let mut ear = BTreeSet::new();
            for name in ["l-ear-scale-incr", "r-ear-scale-incr"] {
                ear.extend(body.targets[name].iter().filter(|(_, d)| Vec3::from(d.map(|x| x as f32 * 0.001)).length() > 0.02).map(|r| r.0 as usize).filter(|v| base[*v].x.abs() > 0.70 && base[*v].z < 0.62));
            }
            let skin = &body.parts[0];
            let face = (body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter())
                .map(|t| t.map(|i| body.verts[i as usize] as usize))
                .filter(|t| {
                    let c = t.iter().map(|v| base[*v]).sum::<Vec3>() / 3.0;
                    let n = (base[t[1]] - base[t[0]]).cross(base[t[2]] - base[t[0]]).normalize_or_zero();
                    // Above the line of the jaw, which goes down to the chin, and not under it;
                    // as far back as is seen from the front beside the ears.
                    let back = if c.y < 7.1 { 0.7 } else if c.y < 7.45 { 0.82 } else { 0.2 };
                    c.y > 5.9 && c.y > 6.59 - 0.45 * (c.z - 0.3) && (n.y > -0.55 || c.y > 6.9) && c.z > back && t.iter().filter(|v| ear.contains(v)).count() < 2
                })
                .collect();
            let chin = body.indices[skin.start..skin.start + skin.len].iter().map(|i| body.verts[*i as usize] as usize).filter(|v| { let p = base[*v]; p.x.abs() < 1e-3 && p.z > 1.2 && (5.9..6.4).contains(&p.y) }).collect();
            Places { pupils: PUPILS, face, chin }
        })
    }
}

/// Where a face's marks are, for a blended mesh.
struct Seen<'a> {
    pos: &'a [Vec3],
    middle: Vec2,
    unit: f32,
}

impl<'a> Seen<'a> {
    fn new(pos: &'a [Vec3]) -> Seen<'a> {
        let [l, r] = pupils(pos, 1.0);
        Seen { pos, middle: ((l + r) * 0.5).truncate(), unit: l.x - r.x }
    }

    fn to(&self, p: Vec3) -> Vec2 {
        (p.truncate() - self.middle) / self.unit
    }

    /// How far out the face goes at this height.
    fn wide(&self, up: f32) -> f32 {
        let y = self.middle.y + up * self.unit;
        let mut far = 0f32;
        for t in &Places::get().face {
            let t = t.map(|v| self.pos[v]);
            for i in 0..3 {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                if (a.y - y) * (b.y - y) < 0.0 {
                    far = far.max((a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)) - self.middle.x);
                }
            }
        }
        far / self.unit
    }

    /// A mark: where it is; for the outline, how wide it is at the height asked.
    fn mark(&self, m: &Mark, up: f32, brows: &[Vec3; 3]) -> Vec2 {
        if is_outline(m.id) {
            return Vec2::new(self.wide(up), up);
        }
        let across = |p: Vec2| if is_across(m.id) { Vec2::new(p.x, up) } else { p };
        match m.id {
            "brow_inner" => self.to(brows[0]),
            "brow_middle" => self.to(brows[1]),
            "brow_outer" => self.to(brows[2]),
            "nose_base" => self.to((self.pos[312] + self.pos[317]) * 0.5),
            "chin" => {
                // The lowest of its middle.
                let low = Places::get().chin.iter().map(|v| self.pos[*v].y).fold(f32::MAX, f32::min);
                self.to(Vec3::new(self.middle.x, low, 0.0))
            }
            id => {
                let h = m.handle.and_then(handles::find).unwrap_or_else(|| panic!("no place for {id}"));
                across(self.to(self.pos[handles::places()[h][0]]))
            }
        }
    }
}

/// The front of each eye's middle, left and right, for a mesh so many times decimetres.
pub(crate) fn pupils(pos: &[Vec3], scale: f32) -> [Vec3; 2] {
    let of = |v: &[usize; 4], side: f32| v.iter().map(|v| pos[*v]).sum::<Vec3>() / 4.0 + Vec3::new(side * 1e-3, -0.018, 0.0) * scale;
    let at = &Places::get().pupils;
    [of(&at[0], 1.0), of(&at[1], -1.0)]
}

/// The brows worn: which, to find where they are for any sliders.
fn brow_id(wear: &Wear) -> Option<String> {
    wear.get("brows").map(|w| w.id).filter(|id| crate::wear::item("brows", id).is_some())
}

/// The face's mesh (decimetres) as it is drawn: what is held back of the settings is left out.
fn drawn(s: &Settings) -> Vec<Vec3> {
    let used = limited(s).settings;
    let mut pos = blend(Body::get(), &asked(&used));
    handles::push(&mut pos, &used);
    pos
}

/// Where the character's own marks are, on a picture whose pupils are where `on` has them: to
/// start from, for what wasn't found.
pub fn own_marks(s: &Settings, wear: &Wear, on: [[f32; 2]; 2]) -> Marks {
    let (l, r) = (Vec2::from(on[0]), Vec2::from(on[1]));
    let (middle, out) = ((l + r) * 0.5, l - r);
    let up = Vec2::new(out.y, -out.x);
    let pos = drawn(s);
    let seen = Seen::new(&pos);
    let brows = brow_id(wear).map(|id| crate::brows::Worn::new(&id)).unwrap_or_else(|| crate::brows::Worn::new("base_brows")).points(s, &pos);
    let mut all = Marks::new();
    for m in &MARKS {
        let at = match m.id {
            "pupil" => Vec2::new(0.5, 0.0),
            "face_eyes" => seen.mark(m, 0.0, &brows),
            "face_nose" => seen.mark(m, -0.60, &brows),
            "face_mouth" => seen.mark(m, seen.to(pos[493]).y, &brows),
            "face_jaw" => seen.mark(m, seen.to(pos[493]).y * 0.5 + seen.mark(&MARKS[14], 0.0, &brows).y * 0.5, &brows),
            "face_chin" => seen.mark(m, seen.to(pos[493]).y * 0.2 + seen.mark(&MARKS[14], 0.0, &brows).y * 0.8, &brows),
            "skull" => seen.mark(m, 0.7, &brows),
            "nose_side" | "ear_side" => seen.to(pos[handles::places()[m.handle.and_then(handles::find).unwrap()][0]]),
            _ => seen.mark(m, 0.0, &brows),
        };
        let put = |x: f32| (middle + out * x + up * at.y).to_array();
        if m.paired {
            all.insert(format!("left {}", m.id), put(at.x));
            all.insert(format!("right {}", m.id), put(-at.x));
        } else {
            all.insert(m.id.into(), put(0.0));
        }
    }
    all
}

/// One thing measured on both: in the picture, and on the face as it is now.
#[derive(Clone, Debug)]
pub struct Measure {
    pub label: String,
    pub picture: f32,
    pub face: f32,
}

impl Measure {
    pub fn off(&self) -> f32 {
        self.face - self.picture
    }
}

/// The measures of what is marked: how far above or below the line of the pupils (never less
/// than nothing on a face), and widths.
pub fn compare(s: &Settings, wear: &Wear, marks: &Marks) -> Result<Vec<Measure>, String> {
    let want = wanted(marks)?;
    let used = limited(s).settings;
    let pos = drawn(s);
    let seen = Seen::new(&pos);
    let worn = brow_id(wear).map(|id| crate::brows::Worn::new(&id));
    let brows = worn.as_ref().map(|w| w.points(&used, &pos));
    let at: BTreeMap<&str, (Vec2, Vec2)> = (want.iter())
        .filter(|(i, _)| brows.is_some() || !MARKS[*i].id.starts_with("brow_"))
        .map(|(i, w)| (MARKS[*i].id, (*w, seen.mark(&MARKS[*i], w.y, brows.as_ref().unwrap_or(&[Vec3::ZERO; 3])))))
        .collect();
    let mut out = vec![];
    let mut add = |label: &str, of: Option<(f32, f32)>| {
        if let Some((picture, face)) = of {
            out.push(Measure { label: label.into(), picture, face });
        }
    };
    let high = |id: &str| at.get(id).map(|(w, f)| (w.y, f.y));
    let low = |id: &str| at.get(id).map(|(w, f)| (-w.y, -f.y));
    let wide = |id: &str| at.get(id).map(|(w, f)| (w.x * 2.0, f.x * 2.0));
    let brow = ["brow_inner", "brow_middle", "brow_outer"].map(|id| at.get(id).copied());
    add("Brow, inner end", brow[0].map(|(w, f)| (w.y, f.y)));
    add("Brow, middle", brow[1].map(|(w, f)| (w.y, f.y)));
    add("Brow, outer end", brow[2].map(|(w, f)| (w.y, f.y)));
    add("Upper lid", high("lid_top"));
    add("Lower lid", low("lid_bottom"));
    add("Eye width", at.get("eye_outer").zip(at.get("eye_inner")).map(|(o, i)| (o.0.x - i.0.x, o.1.x - i.1.x)));
    add("Under the nose", low("nose_base"));
    add("Nose width", wide("nose_side"));
    add("Top of the lips", low("lip_top"));
    add("Between the lips", low("mouth_line"));
    add("Bottom of the lips", low("lip_bottom"));
    add("Mouth width", wide("mouth_corner"));
    add("Chin", low("chin"));
    add("Width by the eyes", wide("face_eyes"));
    add("Width by the nose", wide("face_nose"));
    add("Width by the mouth", wide("face_mouth"));
    add("Width at the jaw", wide("face_jaw"));
    add("Width by the chin", wide("face_chin"));
    add("Top of the ears", high("ear_top"));
    add("Ear lobes", low("ear_bottom"));
    add("Width over the ears", wide("ear_side"));
    add("Width above the ears", wide("skull"));
    Ok(out)
}

/// The sliders a front picture says something about, and how loath to move each is: those that
/// change the look of a face for little are moved last.
const MOVED: [(&str, f32); 34] = [
    ("eye_spacing", 0.035), ("eye_size", 0.035), ("eye_width", 0.035), ("eye_height", 0.035), ("eye_open", 0.06), ("eye_tilt", 0.035), ("eye_inner", 0.05),
    ("cheek_width", 0.035), ("temple_width", 0.06), ("skull_width", 0.05), ("head_width", 0.08),
    ("jaw_taper", 0.035), ("jaw_width", 0.035), ("jaw", 0.08), ("jaw_drop", 0.06), ("chin_point", 0.035), ("chin_width", 0.035), ("chin_length", 0.035), ("cheeks", 0.12),
    ("nose_width", 0.035), ("nose_length", 0.06), ("nose_height", 0.05), ("nose_mouth", 0.05), ("nostrils", 0.10),
    ("mouth_height", 0.04), ("mouth_width", 0.035), ("mouth_corners", 0.05), ("upper_lip", 0.08), ("lower_lip", 0.08), ("upper_lip_height", 0.04), ("lower_lip_height", 0.04),
    ("ear_size", 0.05), ("ear_height", 0.05), ("ear_out", 0.05),
];

const BROWS: [(&str, f32); 6] = [("brow_lift", 0.01), ("brow_apart", 0.02), ("brow_long", 0.02), ("brow_inner", 0.015), ("brow_outer", 0.015), ("brow_arch", 0.02)];

/// The settings, changed so that the face is as marked on the picture; then what is left is put
/// right by hand, as far as `by_hand` (millimetres; 0 for sliders alone).
pub fn fit(s: &Settings, wear: &Wear, marks: &Marks, by_hand: f32) -> Result<Settings, String> {
    let want = wanted(marks)?;
    let of_face: Vec<(usize, Vec2)> = want.iter().copied().filter(|(i, _)| !MARKS[*i].id.starts_with("brow_")).collect();
    let mut out = s.unshaped();
    if of_face.len() >= 4 {
        // Only what a mark says something about is moved.
        let has = |ids: &[&str]| of_face.iter().any(|(i, _)| ids.iter().any(|id| MARKS[*i].id.starts_with(id)));
        let moved: Vec<(&str, f32)> = (MOVED.iter().copied())
            .filter(|(id, _)| match *id {
                id if id.starts_with("ear_") => has(&["ear_"]),
                "skull_width" | "head_width" | "temple_width" => has(&["skull"]),
                id if id.starts_with("eye_") => has(&["eye_", "lid_"]),
                id if id.starts_with("nose_") || id == "nostrils" => has(&["nose_"]),
                id if id.contains("mouth") || id.contains("lip") => has(&["mouth_", "lip_"]),
                id if id.contains("jaw") || id.contains("cheek") => has(&["face_"]),
                _ => has(&["chin", "face_chin"]),
            })
            .collect();
        for (id, _) in &moved {
            out.set(id, 0.0);
        }
        // Slopes of the sliders one at a time, on the mesh itself: what they do adds up.
        let plain = drawn(&out);
        let ways: Vec<[Vec<(usize, Vec3)>; 2]> = moved.iter().map(|(id, _)| [1.0, -1.0].map(|v| crate::whole::of_slider(id, v))).collect();
        let build = |x: &[f32]| {
            let mut pos = plain.clone();
            for (x, w) in x.iter().zip(&ways) {
                w[usize::from(*x < 0.0)].iter().for_each(|(v, d)| pos[*v] += *d * x.abs());
            }
            pos
        };
        let said = |x: &[f32]| -> Vec<f32> {
            let pos = build(x);
            off_by(&pos, &of_face)
        };
        let best = solve(&moved.iter().map(|m| m.1).collect::<Vec<_>>(), 9, 0.75, &said);
        for ((id, _), x) in moved.iter().zip(&best) {
            out.set(id, (x * 100.0).round() / 100.0);
        }
        out = limited_face(&out);
        if by_hand > 0.0 {
            finish(&mut out, &of_face, by_hand);
        }
    }
    if let Some(worn) = brow_id(wear).map(|id| crate::brows::Worn::new(&id)) {
        fit_brows(&mut out, &worn, &want);
    }
    Ok(out)
}

/// As the face's sliders are used, so that what is worked out next is on what is drawn.
fn limited_face(s: &Settings) -> Settings {
    crate::whole::whole(s)
}

/// What the sliders leave, by the handles, all worked out together: each moves the pupils, by
/// which all is measured, and the outline too.
fn finish(s: &mut Settings, want: &[(usize, Vec2)], most: f32) {
    let from = drawn(s);
    // Each handle marked, out and up; along the outline, out alone.
    type Way = (usize, usize, Vec<(usize, Vec3)>);
    let ways: Vec<Way> = (want.iter())
        .filter_map(|(i, _)| Some((MARKS[*i].handle.and_then(handles::find)?, is_across(MARKS[*i].id), MARKS[*i].paired)))
        .flat_map(|(h, across, paired)| [(h, 0, paired), (h, 1, !across)])
        .filter(|w| w.2)
        .map(|(h, axis, _)| {
            let mut by = [0.0; 3];
            by[axis] = most;
            let mut one = Settings::default();
            one.put(HANDLES[h].id, by);
            let mut pos = vec![Vec3::ZERO; from.len()];
            handles::push(&mut pos, &one);
            (h, axis, pos.into_iter().enumerate().filter(|p| p.1 != Vec3::ZERO).collect())
        })
        .collect();
    let said = |x: &[f32]| {
        let mut pos = from.clone();
        for (x, w) in x.iter().zip(&ways) {
            w.2.iter().for_each(|(v, d)| pos[*v] += *d * *x);
        }
        off_by(&pos, want)
    };
    let best = solve(&vec![0.02; ways.len()], 6, 0.9, &said);
    let mut shape = [[0f32; 3]; handles::COUNT];
    for ((h, axis, _), x) in ways.iter().zip(best) {
        shape[*h][*axis] = (x * most * 10.0).round() / 10.0;
    }
    for (h, by) in HANDLES.iter().zip(shape) {
        s.put(h.id, by);
    }
    *s = limited_face(s);
}

/// Under the nose and at the edge of the lip, on the middle line, and the least there has to be
/// between them (a share of the distance between the pupils): less, and the lip folds up under
/// the nose, however well the marks fit.
const UNDER_NOSE: [usize; 2] = [5072, 455];
const LIP_ROOM: f32 = 0.075;

/// How far a face's marks are from those asked, each as much as it counts; and last, how much
/// too little there is between the nose and the lip.
fn off_by(pos: &[Vec3], want: &[(usize, Vec2)]) -> Vec<f32> {
    let seen = Seen::new(pos);
    let mut off: Vec<f32> = want.iter().flat_map(|(i, w)| { let m = &MARKS[*i]; let d = (seen.mark(m, w.y, &[Vec3::ZERO; 3]) - *w) * m.weight; if m.paired { [d.x, d.y] } else { [0.0, d.y] } }).collect();
    let [nose, lip] = UNDER_NOSE.map(|v| pos[v].y / seen.unit);
    off.push((LIP_ROOM - (nose - lip)).max(0.0) * 1.5);
    off
}

/// What to set, each from -1 to 1, for the least of what is `said` to be off: the best there was
/// of a few steps, so never worse than leaving all at nothing.
fn solve(loath: &[f32], steps: usize, stride: f32, said: &(impl Fn(&[f32]) -> Vec<f32> + Sync)) -> Vec<f32> {
    let mut x = vec![0.0f32; loath.len()];
    let mut best = (f32::MAX, x.clone());
    for step in 0..=steps {
        let off = said(&x);
        let cost = off.iter().map(|o| o * o).sum::<f32>() + x.iter().zip(loath).map(|(x, l)| (x * l).powi(2)).sum::<f32>();
        if cost < best.0 {
            best = (cost, x.clone());
        }
        if step == steps || x.is_empty() {
            break;
        }
        let slopes: Vec<Vec<f32>> = std::thread::scope(|t| {
            let (x, off) = (&x, &off);
            let each = x.len().div_ceil(8);
            let all: Vec<_> = (0..x.len()).step_by(each).map(|from| t.spawn(move || (from..(from + each).min(x.len())).map(|i| {
                let h = if x[i] <= 0.8 { 0.15 } else { -0.15 };
                let mut to = x.clone();
                to[i] += h;
                said(&to).iter().zip(off).map(|(a, b)| (a - b) / h).collect::<Vec<f32>>()
            }).collect::<Vec<_>>())).collect();
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let to = least(&slopes, &off, &x, loath);
        x.iter_mut().zip(to).for_each(|(x, t)| *x += (t - *x) * stride);
    }
    best.1
}

fn fit_brows(s: &mut Settings, worn: &crate::brows::Worn, want: &[(usize, Vec2)]) {
    let ends = ["brow_inner", "brow_middle", "brow_outer"];
    let want: Vec<(usize, Vec2)> = want.iter().filter_map(|(i, w)| ends.iter().position(|e| *e == MARKS[*i].id).map(|e| (e, *w))).collect();
    if want.len() < 2 {
        return;
    }
    let pos = drawn(s);
    let seen = Seen::new(&pos);
    let base = *s;
    let set = |x: &[f32]| BROWS.iter().zip(x).fold(base, |s, (b, x)| s.with(b.0, *x));
    let said = |x: &[f32]| -> Vec<f32> {
        let at = worn.points(&set(x), &pos);
        want.iter().flat_map(|(e, w)| (seen.to(at[*e]) - *w).to_array()).collect()
    };
    let mut x = vec![0.0f32; BROWS.len()];
    for _ in 0..8 {
        let off = said(&x);
        let slopes: Vec<Vec<f32>> = (0..x.len()).map(|i| {
            let h = if x[i] <= 0.8 { 0.1 } else { -0.1 };
            let mut to = x.clone();
            to[i] += h;
            said(&to).iter().zip(&off).map(|(a, b)| (a - b) / h).collect()
        }).collect();
        let to = least(&slopes, &off, &x, &BROWS.map(|b| b.1));
        x.iter_mut().zip(to).for_each(|(x, t)| *x += (t - *x) * 0.8);
    }
    *s = set(&x.iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>());
}

/// The least squares of where the sliders (from `x`, each with its slopes) take what is `off`,
/// each held to between -1 and 1, and back to nothing as much as it is `loath` to move.
fn least(slopes: &[Vec<f32>], off: &[f32], x: &[f32], loath: &[f32]) -> Vec<f32> {
    let n = x.len();
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let mut a: Vec<Vec<f32>> = (0..n).map(|i| (0..n).map(|j| dot(&slopes[i], &slopes[j])).collect()).collect();
    let from: Vec<f32> = (0..off.len()).map(|r| (0..n).map(|i| slopes[i][r] * x[i]).sum::<f32>() - off[r]).collect();
    let b: Vec<f32> = (0..n).map(|i| dot(&slopes[i], &from)).collect();
    (0..n).for_each(|i| a[i][i] += loath[i] * loath[i]);
    // One at a time, over and over: simple, and it keeps the ends.
    let mut to = x.to_vec();
    for _ in 0..4000 {
        let mut most = 0f32;
        for i in 0..n {
            let rest: f32 = (0..n).filter(|j| *j != i).map(|j| a[i][j] * to[j]).sum();
            let v = ((b[i] - rest) / a[i][i]).clamp(-1.0, 1.0);
            most = most.max((v - to[i]).abs());
            to[i] = v;
        }
        if most < 1e-5 {
            break;
        }
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SLIDERS;

    #[test]
    fn a_face_is_found_again_from_its_own_picture() {
        let wear = Wear::default().with("brows", "base_brows");
        let made = ([("eye_spacing", 0.5), ("jaw_taper", 0.6), ("chin_length", -0.4), ("mouth_width", 0.4), ("nose_width", -0.4), ("brow_inner", 0.4), ("brow_lift", 0.3)].iter()).fold(Settings::default(), |s, (id, v)| s.with(id, *v));
        // Tilted, and of any size.
        let marks = own_marks(&made, &wear, [[520.0, 310.0], [300.0, 290.0]]);
        let before = compare(&Settings::default(), &wear, &marks).unwrap();
        assert!(before.iter().any(|m| m.off().abs() > 0.08));
        let found = fit(&Settings::default(), &wear, &marks, 0.0).unwrap();
        for m in compare(&found, &wear, &marks).unwrap() {
            assert!(m.off().abs() < 0.05, "{m:?}");
        }
        // By hand, closer; and a slider moved afterwards still does what it does.
        let by_hand = fit(&Settings::default(), &wear, &marks, 6.0).unwrap();
        let worst = |s: &Settings| compare(s, &wear, &marks).unwrap().iter().map(|m| m.off().abs()).fold(0.0, f32::max);
        assert!(worst(&by_hand) <= worst(&found) + 0.005, "{} {}", worst(&by_hand), worst(&found));
        let wider = by_hand.with("cheek_width", 1.0);
        let at = |s: &Settings| compare(s, &wear, &marks).unwrap().into_iter().find(|m| m.label == "Width by the eyes").unwrap().face;
        assert!(at(&wider) > at(&by_hand) + 0.05);
    }

    /// A man's face too, from a man's; and he stays one.
    #[test]
    fn a_mans_face_is_found_again() {
        let (wear, man) = (Wear::default().with("brows", "base_brows"), Settings::default().with("masculine", 1.0).with("age", 45.0));
        let made = ([("eye_spacing", 0.4), ("jaw_width", 0.5), ("chin_length", 0.4), ("mouth_width", 0.4), ("nose_width", 0.4)].iter()).fold(man, |s, (id, v)| s.with(id, *v));
        let marks = own_marks(&made, &wear, [[520.0, 310.0], [300.0, 290.0]]);
        let found = fit(&man, &wear, &marks, 0.0).unwrap();
        assert_eq!(found.of("masculine"), 1.0);
        for m in compare(&found, &wear, &marks).unwrap() {
            assert!(m.off().abs() < 0.05, "{m:?}");
        }
    }

    #[test]
    fn a_picture_needs_its_pupils_the_right_way_round() {
        let marks = own_marks(&Settings::default(), &Wear::default(), [[520.0, 300.0], [300.0, 300.0]]);
        let mut none = marks.clone();
        none.remove("left pupil");
        assert!(fit(&Settings::default(), &Wear::default(), &none, 0.0).unwrap_err().contains("left pupil"));
        let mut turned = marks;
        turned.insert("left pupil".into(), [100.0, 300.0]);
        assert!(compare(&Settings::default(), &Wear::default(), &turned).unwrap_err().contains("own left"));
        assert!(SLIDERS.iter().filter(|s| MOVED.iter().chain(&BROWS).any(|m| m.0 == s.id)).count() == MOVED.len() + BROWS.len());
    }
}
