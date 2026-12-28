//! Tattoos: a drawing, letters or a picture inked on the skin.
//!
//! One is put at a place on the body and moved from there over the skin. It is unrolled from its
//! middle by how far each spot is along the surface, so it goes round an arm as it would on
//! paper wrapped there, and isn't smeared as a picture thrown at the body would be. It is worked
//! out on the body people usually have and painted into the skin's picture: it goes along with
//! any shape and any movement, clothes cover it, and an export has it with nothing more to do.
//!
//! Wounds and scars ([`crate::wound`]) are put on in the same way, and also have a depth.

use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use wundur_render::glam::{Quat, Vec2, Vec3};
use wundur_render::gltf::Texture;
use wundur_render::pose::Scene;

use crate::data::Body;
use crate::doc::Color;
use crate::sheet;
use crate::wound::{self, How, Wound};

/// What is inked.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Art {
    /// One of [`DESIGNS`].
    Design(String),
    /// Letters, in the tattoo's lettering.
    Text(String),
    /// A picture's file, from the character file's folder or in full.
    Image(String),
    /// Not ink at all: one of [`wound::KINDS`].
    Wound(String),
}

/// How letters are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lettering {
    #[default]
    Script,
    Blackletter,
    Typewriter,
    Block,
}

impl Lettering {
    pub const ALL: [(&'static str, &'static str, Lettering); 4] =
        [("script", "Script", Lettering::Script), ("blackletter", "Blackletter", Lettering::Blackletter), ("typewriter", "Typewriter", Lettering::Typewriter), ("block", "Block", Lettering::Block)];

    pub fn parse(name: &str) -> Option<Lettering> {
        Self::ALL.iter().find(|l| l.0.eq_ignore_ascii_case(name.trim())).map(|l| l.2)
    }

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|l| l.2 == self).map_or("", |l| l.0)
    }

    fn font(self) -> &'static [u8] {
        match self {
            Lettering::Script => include_bytes!("../data/tattoos/GreatVibes-Regular.ttf"),
            Lettering::Blackletter => include_bytes!("../data/tattoos/PirataOne-Regular.ttf"),
            Lettering::Typewriter => include_bytes!("../data/tattoos/CutiveMono-Regular.ttf"),
            Lettering::Block => include_bytes!("../data/tattoos/BebasNeue-Regular.ttf"),
        }
    }
}

macro_rules! designs {
    ($($id:literal $label:literal),* $(,)?) => {
        /// The drawings that come with Wundur: id, name, and the drawing.
        pub const DESIGNS: &[(&str, &str, &str)] = &[$(($id, $label, include_str!(concat!("../data/tattoos/", $id, ".svg")))),*];
    };
}
designs!("mandala" "Mandala", "lotus" "Lotus", "moons" "Moon phases", "sun" "Sun", "compass" "Compass", "dagger" "Dagger", "snake" "Snake", "waves" "Waves", "mountains" "Mountains", "heart" "Burning heart", "circuit" "Circuit", "soundwave" "Sound wave", "arrow" "Arrow");

/// The most of them someone has, and the most letters in one.
pub const MOST: usize = 40;
pub const LETTERS: usize = 80;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tattoo {
    #[serde(flatten)]
    pub art: Art,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub lettering: Lettering,
    /// One of [`PLACES`], and how far from it over the skin, seen from outside (metres).
    pub place: String,
    #[serde(default)]
    pub right: f32,
    #[serde(default)]
    pub up: f32,
    /// Its longer side, in metres.
    #[serde(default = "usual_size")]
    pub size: f32,
    /// Degrees, clockwise as it is seen.
    #[serde(default)]
    pub turn: f32,
    /// How far it arches: 1 is half a circle, below zero it sags.
    #[serde(default)]
    pub bend: f32,
    /// How much ink there is.
    #[serde(default = "usual_strength")]
    pub strength: f32,
    /// From fresh to old: soft, pale and bluish.
    #[serde(default)]
    pub age: f32,
    /// All of it in one ink.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
    /// Of a wound: how deep, how much blood there is, how sore it is round it, and which of all
    /// that look like that it is.
    #[serde(default = "usual_depth", skip_serializing_if = "is_usual_depth")]
    pub depth: f32,
    #[serde(default = "usual_blood", skip_serializing_if = "is_usual_blood")]
    pub blood: f32,
    #[serde(default = "usual_sore", skip_serializing_if = "is_usual_sore")]
    pub sore: f32,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub vary: f32,
}

fn is_usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

fn usual_size() -> f32 {
    0.1
}

fn usual_strength() -> f32 {
    0.85
}

fn usual_depth() -> f32 {
    1.0
}

fn usual_blood() -> f32 {
    0.25
}

fn usual_sore() -> f32 {
    0.5
}

fn is_usual_depth(v: &f32) -> bool {
    *v == usual_depth()
}

fn is_usual_blood(v: &f32) -> bool {
    *v == usual_blood()
}

fn is_usual_sore(v: &f32) -> bool {
    *v == usual_sore()
}

/// A number of a tattoo's: its id, name, limits and usual value.
pub struct Number {
    pub id: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub usual: f32,
}

const fn number(id: &'static str, label: &'static str, min: f32, max: f32, usual: f32) -> Number {
    Number { id, label, min, max, usual }
}

impl Number {
    /// Whether only wounds have it.
    pub fn is_wounds(&self) -> bool {
        matches!(self.id, "depth" | "blood" | "sore" | "vary")
    }

    /// What it is called for a wound.
    pub fn of_wound(&self) -> &'static str {
        match self.id {
            "strength" => "How strong",
            "age" => "Healed",
            _ => self.label,
        }
    }
}

pub const NUMBERS: [Number; 11] = [
    number("size", "Size (cm)", 0.01, 0.5, 0.1),
    number("turn", "Turn", -180.0, 180.0, 0.0),
    number("right", "Across (cm)", -0.2, 0.2, 0.0),
    number("up", "Up (cm)", -0.2, 0.2, 0.0),
    number("bend", "Bend", -1.0, 1.0, 0.0),
    number("strength", "Ink", 0.0, 1.0, 0.85),
    number("age", "Faded with age", 0.0, 1.0, 0.0),
    number("depth", "Depth", 0.0, 2.0, 1.0),
    number("blood", "Blood", 0.0, 1.0, 0.25),
    number("sore", "Sore round it", 0.0, 1.0, 0.5),
    number("vary", "Another like it", 0.0, 1.0, 0.0),
];

impl Tattoo {
    pub fn new(art: Art, place: &str) -> Tattoo {
        Tattoo { art, lettering: Lettering::default(), place: place.into(), right: 0.0, up: 0.0, size: usual_size(), turn: 0.0, bend: 0.0, strength: usual_strength(), age: 0.0, color: None, flip: false, depth: usual_depth(), blood: usual_blood(), sore: usual_sore(), vary: 0.0 }
    }

    pub fn get(&self, name: &str) -> Option<f32> {
        Some(match name {
            "size" => self.size,
            "turn" => self.turn,
            "right" => self.right,
            "up" => self.up,
            "bend" => self.bend,
            "strength" => self.strength,
            "age" => self.age,
            "depth" => self.depth,
            "blood" => self.blood,
            "sore" => self.sore,
            "vary" => self.vary,
            _ => return None,
        })
    }

    /// Set a number, within its limits; whether there is one of that name.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        let Some(n) = NUMBERS.iter().find(|n| n.id == name) else { return false };
        let v = if value.is_finite() { value.clamp(n.min, n.max) } else { n.usual };
        *match name {
            "size" => &mut self.size,
            "turn" => &mut self.turn,
            "right" => &mut self.right,
            "up" => &mut self.up,
            "bend" => &mut self.bend,
            "strength" => &mut self.strength,
            "depth" => &mut self.depth,
            "blood" => &mut self.blood,
            "sore" => &mut self.sore,
            "vary" => &mut self.vary,
            _ => &mut self.age,
        } = v;
        true
    }

    pub fn is_wound(&self) -> bool {
        matches!(self.art, Art::Wound(_))
    }

    /// The numbers one of its kind has.
    pub fn numbers(&self) -> impl Iterator<Item = &'static Number> {
        let all = self.is_wound();
        NUMBERS.iter().filter(move |n| all || !n.is_wounds())
    }

    fn how(&self) -> How {
        // As strong as usual is all of it.
        How { size: self.size, much: (self.strength / usual_strength()).min(1.0), depth: self.depth, blood: self.blood, sore: self.sore, healed: self.age, seed: (self.vary * 100.0).round(), color: self.color.map(|c| c.0.map(|v| v as f32 / 255.0)) }
    }

    /// What it is read for: letters, however they are written, and a picture for a hat or for skin.
    fn key(&self) -> (Art, Lettering, bool) {
        (self.art.clone(), if matches!(self.art, Art::Text(_)) { self.lettering } else { Lettering::default() }, matches!(self.art, Art::Image(_)) && on_worn(&self.place))
    }

    /// What it is, in a few words.
    pub fn name(&self) -> String {
        match &self.art {
            Art::Design(id) => DESIGNS.iter().find(|d| d.0 == id).map_or(id.clone(), |d| d.1.into()),
            Art::Wound(id) => wound::KINDS.iter().find(|k| k.0 == id).map_or(id.clone(), |k| k.1.into()),
            Art::Text(t) => format!("“{}”", t.replace('\n', " ")),
            Art::Image(f) => Path::new(f).file_name().map_or(f.clone(), |n| n.to_string_lossy().into()),
        }
    }

    /// With every number within its limits: a file may say anything.
    fn held(&self) -> Tattoo {
        let mut t = self.clone();
        for n in &NUMBERS {
            let v = t.get(n.id).unwrap_or(n.usual);
            t.set(n.id, v);
        }
        t
    }
}

// ---------------------------------------------------------------------- what is inked

/// A drawing ready to ink: its colours already multiplied by how much ink there is, at every
/// size, and nothing round it.
struct Ready {
    levels: Vec<(u32, u32, Vec<u8>)>,
}

/// The longer side of a drawing, in pixels.
const FINE: u32 = 1024;

fn svg(text: &[u8]) -> Result<image::RgbaImage, String> {
    use resvg::{tiny_skia, usvg};
    // Only what is drawn in it: not other files it names.
    let o = usvg::Options { image_href_resolver: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _| None), resolve_string: Box::new(|_, _| None) }, ..Default::default() };
    let tree = usvg::Tree::from_data(text, &o).map_err(|e| format!("it isn't an SVG drawing: {e}"))?;
    let k = FINE as f32 / tree.size().width().max(tree.size().height());
    let (w, h) = (((tree.size().width() * k) as u32).max(1), ((tree.size().height() * k) as u32).max(1));
    let mut to = tiny_skia::Pixmap::new(w, h).ok_or("it has no size")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut to.as_mut());
    let px = to.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    image::RgbaImage::from_raw(w, h, px).ok_or_else(|| "it has no size".into())
}

/// The letters' outlines as a drawing.
fn letters(text: &str, how: Lettering) -> Result<image::RgbaImage, String> {
    use std::fmt::Write;
    struct Path(String, f32, f32);
    impl ttf_parser::OutlineBuilder for Path {
        fn move_to(&mut self, x: f32, y: f32) {
            let _ = write!(self.0, "M{} {}", x + self.1, self.2 - y);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            let _ = write!(self.0, "L{} {}", x + self.1, self.2 - y);
        }
        fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
            let _ = write!(self.0, "Q{} {} {} {}", a + self.1, self.2 - b, x + self.1, self.2 - y);
        }
        fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
            let _ = write!(self.0, "C{} {} {} {} {} {}", a + self.1, self.2 - b, c + self.1, self.2 - d, x + self.1, self.2 - y);
        }
        fn close(&mut self) {
            self.0.push('Z');
        }
    }
    let font = ttf_parser::Face::parse(how.font(), 0).map_err(|e| e.to_string())?;
    let em = font.units_per_em() as f32;
    let text: String = text.trim().chars().take(LETTERS).collect();
    if text.is_empty() {
        return Err("there are no letters in it".into());
    }
    let mut path = Path(String::new(), 0.0, 0.0);
    let (mut wide, mut lines) = (0.0f32, vec![]);
    for line in text.lines() {
        let glyphs = line.chars().map(|c| font.glyph_index(c).ok_or_else(|| format!("the {} lettering has no “{c}”", how.name()))).collect::<Result<Vec<_>, _>>()?;
        let w: f32 = glyphs.iter().map(|g| font.glyph_hor_advance(*g).unwrap_or(0) as f32).sum();
        wide = wide.max(w);
        lines.push((glyphs, w));
    }
    let deep = lines.len() as f32 * em * 1.1;
    for (i, (glyphs, w)) in lines.iter().enumerate() {
        // Room round it for what hangs over: a swash goes far past its letter.
        (path.1, path.2) = (em + (wide - w) * 0.5, em * (1.6 + 1.1 * i as f32));
        for g in glyphs {
            font.outline_glyph(*g, &mut path);
            path.1 += font.glyph_hor_advance(*g).unwrap_or(0) as f32;
        }
    }
    // Letters that run into each other are one line, not holes.
    let drawn = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}"><path fill-rule="nonzero" d="{}"/></svg>"#, wide + em * 2.0, deep + em * 1.5, path.0);
    svg(drawn.as_bytes())
}

/// What is on white paper alone: how much ink each colour takes, and white none.
fn off_paper(img: &mut image::RgbaImage, paper: [f32; 3]) {
    for p in img.pixels_mut() {
        let a = p[3] as f32 / 255.0;
        // Laid on the paper first.
        let c: [f32; 3] = std::array::from_fn(|i| ((p[i] as f32 * a / paper[i].max(1.0)) + (1.0 - a)).min(1.0));
        let ink = 1.0 - c[0].min(c[1]).min(c[2]);
        // A little of paper that isn't quite even.
        let kept = ((ink - 0.06) / 0.94).max(0.0);
        (0..3).for_each(|i| p[i] = if ink > 0.0 { ((c[i] - (1.0 - ink)) / ink * 255.0) as u8 } else { 0 });
        p[3] = (kept * 255.0) as u8;
    }
}

/// The paper round a picture taken away, and none in it: what is white in a badge is meant.
fn off_edges(img: &mut image::RgbaImage, paper: [f32; 3]) {
    let (w, h) = img.dimensions();
    let is = |p: &image::Rgba<u8>| (0..3).all(|i| (p[i] as f32 - paper[i]).abs() < 26.0);
    let mut clear = vec![false; (w * h) as usize];
    let mut next: Vec<(u32, u32)> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).collect();
    while let Some((x, y)) = next.pop() {
        let i = (y * w + x) as usize;
        if clear[i] || !is(img.get_pixel(x, y)) {
            continue;
        }
        clear[i] = true;
        next.extend([(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)].into_iter().filter(|(x, y)| *x < w && *y < h));
    }
    // What is mixed with the paper at its edge is let go of that.
    let mut bare = img.clone();
    off_paper(&mut bare, paper);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let near = |r: u32| (y.saturating_sub(r)..=(y + r).min(h - 1)).any(|b| (x.saturating_sub(r)..=(x + r).min(w - 1)).any(|a| clear[(b * w + a) as usize]));
        if clear[(y * w + x) as usize] {
            *p = image::Rgba([0; 4]);
        } else if near(1) {
            *p = *bare.get_pixel(x, y);
        }
    }
}

/// `whole`: a picture is printed as it is, white and all, and not inked.
fn read(art: &Art, how: Lettering, dir: &Path, whole: bool) -> Result<Ready, String> {
    let mut img = match art {
        Art::Design(id) => {
            let d = DESIGNS.iter().find(|d| d.0 == id).ok_or_else(|| format!("there is no design \"{id}\""))?;
            let mut img = svg(d.2.as_bytes())?;
            off_paper(&mut img, [255.0; 3]);
            img
        }
        Art::Text(t) => letters(t, how)?,
        // Those are worked out where they are.
        Art::Wound(id) => return if wound::kind(id).is_some_and(|k| k == id) { Ok(Ready { levels: vec![] }) } else { Err(format!("there is no wound \"{id}\"")) },
        Art::Image(f) => {
            let file = dir.join(f);
            let raw = std::fs::read(&file).map_err(|e| e.to_string())?;
            let mut img = if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) { svg(&raw)? } else { image::load_from_memory(&raw).map_err(|e| e.to_string())?.into_rgba8() };
            // With nothing see-through in it, light corners are the paper it is drawn on.
            let (w, h) = img.dimensions();
            let corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].map(|(x, y)| img.get_pixel(x, y).0);
            if img.pixels().all(|p| p[3] > 250) && corners.iter().all(|c| c[..3].iter().all(|v| *v > 185)) {
                let paper = std::array::from_fn(|i| corners.iter().map(|c| c[i] as f32).fold(255.0, f32::min));
                if whole { off_edges(&mut img, paper) } else { off_paper(&mut img, paper) }
            }
            img
        }
    };
    // Only what there is of it, so its size is the size seen.
    let (mut lo, mut hi) = ([u32::MAX; 2], [0u32; 2]);
    for (x, y, _) in img.enumerate_pixels().filter(|p| p.2[3] > 10) {
        (lo, hi) = ([lo[0].min(x), lo[1].min(y)], [hi[0].max(x), hi[1].max(y)]);
    }
    if lo[0] > hi[0] {
        return Err("there is nothing drawn in it".into());
    }
    img = image::imageops::crop_imm(&img, lo[0], lo[1], hi[0] - lo[0] + 1, hi[1] - lo[1] + 1).to_image();
    let long = img.width().max(img.height());
    img.pixels_mut().for_each(|p| (0..3).for_each(|i| p[i] = (p[i] as u32 * p[3] as u32 / 255) as u8));
    if long > FINE {
        let to = |v: u32| (v * FINE / long).max(1);
        img = image::imageops::resize(&img, to(img.width()), to(img.height()), image::imageops::FilterType::Triangle);
    }
    // Clear round it, so nothing smears out from its edge.
    let mut out = image::RgbaImage::new(img.width() + 4, img.height() + 4);
    image::imageops::replace(&mut out, &img, 2, 2);
    Ok(Ready { levels: Texture::new(out).levels })
}

impl Ready {
    /// How wide and high it is for its longer side to be `size`.
    fn extent(&self, size: f32) -> Vec2 {
        let (w, h, _) = self.levels[0];
        Vec2::new(w as f32, h as f32) * size / w.max(h) as f32
    }

    /// Ink at a place in it, each way 0 to 1 from its top left, `lod` sizes down.
    fn at(&self, uv: Vec2, lod: f32) -> [f32; 4] {
        let top = self.levels.len() as f32 - 1.0;
        let lod = lod.clamp(0.0, top);
        let one = |l: usize| -> [f32; 4] {
            let (w, h, px) = &self.levels[l];
            let q = uv * Vec2::new(*w as f32, *h as f32) - 0.5;
            let (i, f) = (q.floor(), q - q.floor());
            let get = |x: i32, y: i32, c: usize| if x < 0 || y < 0 || x >= *w as i32 || y >= *h as i32 { 0.0 } else { px[(y as usize * *w as usize + x as usize) * 4 + c] as f32 / 255.0 };
            let (x, y) = (i.x as i32, i.y as i32);
            std::array::from_fn(|c| (get(x, y, c) * (1.0 - f.x) + get(x + 1, y, c) * f.x) * (1.0 - f.y) + (get(x, y + 1, c) * (1.0 - f.x) + get(x + 1, y + 1, c) * f.x) * f.y)
        };
        let (l, k) = (lod as usize, lod.fract());
        let a = one(l);
        if k < 0.01 { a } else { let b = one((l + 1).min(top as usize)); std::array::from_fn(|c| a[c] * (1.0 - k) + b[c] * k) }
    }
}

// ---------------------------------------------------------------------- where on the body

/// The usual body's skin, in metres as it stands.
struct Ground {
    at: Vec<Vec3>,
    nrm: Vec<Vec3>,
    /// Which way a tattoo there stands up: along a limb towards the body, else to the head.
    up: Vec<Vec3>,
    /// By position, and the drawn corners of each.
    tris: Vec<[usize; 3]>,
    corners: Vec<[usize; 3]>,
    /// The triangles at each position.
    round: Vec<Vec<usize>>,
}

fn ground() -> &'static Ground {
    static AT: OnceLock<Ground> = OnceLock::new();
    AT.get_or_init(|| {
        let body = Body::get();
        let at: Vec<Vec3> = crate::body::usual().iter().map(|p| *p * 0.1).collect();
        let skin = &body.parts[0];
        let corners: Vec<[usize; 3]> = body.indices[skin.start..skin.start + skin.len].as_chunks::<3>().0.iter().map(|t| t.map(|i| i as usize)).collect();
        let tris: Vec<[usize; 3]> = corners.iter().map(|t| t.map(|i| body.verts[i] as usize)).collect();
        let (mut nrm, mut round) = (vec![Vec3::ZERO; at.len()], vec![vec![]; at.len()]);
        for (i, t) in tris.iter().enumerate() {
            let x = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]);
            t.iter().for_each(|v| {
                nrm[*v] += x;
                round[*v].push(i);
            });
        }
        nrm.iter_mut().for_each(|n| *n = n.normalize_or_zero());
        let human = crate::Human::new(crate::Settings::default());
        let ways: Vec<Vec3> = body.joints.iter().zip(human.rest()).map(|(j, r)| {
            let n = j.name.trim_start_matches("mixamorig:");
            if ["Arm", "Hand", "Leg", "Foot", "Toe"].iter().any(|w| n.contains(w)) { -r.dir } else { Vec3::Y }
        }).collect();
        let up = body.bones.iter().zip(&body.weights).map(|(b, w)| (0..4).map(|i| ways[b[i] as usize] * w[i]).sum::<Vec3>()).collect();
        Ground { at, nrm, up, tris, corners, round }
    })
}

/// A spot on the skin: a triangle of the body's, and how near each corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    tri: usize,
    part: Vec3,
}

impl Spot {
    fn mix(&self, v: &[Vec3]) -> Vec3 {
        let t = ground().tris[self.tri];
        (0..3).map(|i| v[t[i]] * self.part[i]).sum()
    }

    fn at(&self) -> Vec3 {
        self.mix(&ground().at)
    }

    fn out(&self) -> Vec3 {
        self.mix(&ground().nrm).normalize_or(Vec3::Z)
    }

    /// Where it is on a body as it is drawn in a pose.
    pub fn posed(&self, scene: &Scene) -> Vec3 {
        let c = ground().corners[self.tri];
        (0..3).map(|i| scene.pos[c[i]] * self.part[i]).sum()
    }
}

impl Spot {
    /// About where it is on someone this tall, standing (metres).
    pub fn standing(&self, height: f32) -> Vec3 {
        static USUAL: OnceLock<(f32, f32)> = OnceLock::new();
        let (low, tall) = USUAL.get_or_init(|| {
            let h = crate::Human::new(crate::Settings::default());
            (h.bare[0].y - ground().at[0].y, h.height())
        });
        (self.at() + Vec3::Y * *low) * (height / tall)
    }

    /// From where to look at it on someone standing: see [`angles`].
    pub fn seen_from(&self) -> (f32, f32) {
        angles(self.out())
    }

    /// Which way the skin faces there, on a body as it is drawn in a pose.
    pub fn facing(&self, scene: &Scene) -> Vec3 {
        let c = ground().corners[self.tri];
        (0..3).map(|i| scene.nrm[c[i]] * self.part[i]).sum::<Vec3>().normalize_or(Vec3::Z)
    }
}

/// From where to look at skin that faces this way: degrees round the body from its front, and up.
pub fn angles(out: Vec3) -> (f32, f32) {
    (out.x.atan2(out.z).to_degrees(), out.y.clamp(-1.0, 1.0).asin().to_degrees().clamp(-20.0, 60.0))
}

/// The nearest triangle a ray meets that faces it (`from` outside), or that it leaves through.
fn meet(pos: impl Fn(usize) -> [Vec3; 3], from: Vec3, dir: Vec3, leaving: bool) -> Option<Spot> {
    let mut best: Option<(f32, Spot)> = None;
    for tri in 0..ground().tris.len() {
        let [a, b, c] = pos(tri);
        let (ab, ac) = (b - a, c - a);
        let p = dir.cross(ac);
        let det = ab.dot(p);
        // Above zero: it faces where the ray comes from.
        if if leaving { det > -1e-12 } else { det < 1e-12 } {
            continue;
        }
        let s = (from - a) / det;
        let u = s.dot(p);
        let q = s.cross(ab);
        let (v, t) = (dir.dot(q), ac.dot(q));
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && best.is_none_or(|x| t < x.0) {
            best = Some((t, Spot { tri, part: Vec3::new(1.0 - u - v, u, v) }));
        }
    }
    best.map(|b| b.1)
}

/// The skin under a pointer: the first a ray meets on a body as it is drawn.
pub fn under(scene: &Scene, eye: Vec3, dir: Vec3) -> Option<Spot> {
    meet(|t| ground().corners[t].map(|c| scene.pos[c]), eye, dir, false)
}

/// Places to put one, on the left, right or middle: between which two joints, how far along, and
/// which way out of there (on the left side: out from the body, up, forward).
type Way = (&'static str, bool, &'static str, &'static str, f32, [f32; 3]);
const WAYS: [Way; 28] = [
    ("chest", false, "Spine2", "Neck", 0.42, [0.0, 0.0, 1.0]),
    ("stomach", false, "Spine", "Spine1", 0.4, [0.0, 0.0, 1.0]),
    ("throat", false, "Neck", "Head", 0.45, [0.0, 0.0, 1.0]),
    ("nape", false, "Neck", "Head", 0.35, [0.0, 0.0, -1.0]),
    ("upper back", false, "Spine2", "Neck", 0.45, [0.0, 0.0, -1.0]),
    ("middle back", false, "Spine1", "Spine2", 0.5, [0.0, 0.0, -1.0]),
    ("lower back", false, "Hips", "Spine", 0.7, [0.0, 0.0, -1.0]),
    ("forehead", false, "Head", "HeadTop", 0.62, [0.0, 0.0, 1.0]),
    ("cheek", true, "Head", "HeadTop", 0.28, [0.55, 0.0, 1.0]),
    ("side of neck", true, "Neck", "Head", 0.45, [1.0, 0.0, 0.1]),
    ("collarbone", true, "Shoulder", "Arm", 0.12, [0.0, 0.0, 1.0]),
    ("shoulder blade", true, "Shoulder", "Arm", 0.3, [0.0, -0.45, -1.0]),
    ("ribs", true, "Spine1", "Spine2", 0.6, [1.0, 0.0, 0.25]),
    ("hip", true, "Hips", "UpLeg", 0.6, [1.0, 0.25, 0.5]),
    ("shoulder", true, "Arm", "ForeArm", 0.2, [1.0, 0.5, 0.0]),
    ("upper arm", true, "Arm", "ForeArm", 0.52, [1.0, 0.5, 0.0]),
    ("inner upper arm", true, "Arm", "ForeArm", 0.62, [-1.0, -0.5, 0.35]),
    ("outer forearm", true, "ForeArm", "Hand", 0.45, [1.0, 0.5, -0.1]),
    ("inner forearm", true, "ForeArm", "Hand", 0.45, [-1.0, -0.5, 0.5]),
    ("wrist", true, "ForeArm", "Hand", 0.9, [-1.0, -0.5, 0.3]),
    ("back of hand", true, "Hand", "HandMiddle1", 0.6, [1.0, 0.5, 0.0]),
    ("front of thigh", true, "UpLeg", "Leg", 0.45, [0.0, 0.0, 1.0]),
    ("outer thigh", true, "UpLeg", "Leg", 0.45, [1.0, 0.0, 0.0]),
    ("back of thigh", true, "UpLeg", "Leg", 0.6, [0.0, 0.0, -1.0]),
    ("shin", true, "Leg", "Foot", 0.45, [0.3, 0.0, 1.0]),
    ("calf", true, "Leg", "Foot", 0.32, [0.2, 0.0, -1.0]),
    ("ankle", true, "Leg", "Foot", 0.88, [1.0, 0.0, 0.0]),
    ("top of foot", true, "Foot", "ToeBase", 0.6, [0.1, 1.0, 0.2]),
];

struct Place {
    name: String,
    spot: Spot,
    flow: OnceLock<Flow>,
}

fn all() -> &'static [Place] {
    static AT: OnceLock<Vec<Place>> = OnceLock::new();
    AT.get_or_init(|| {
        let human = crate::Human::new(crate::Settings::default());
        // From the ground up to where the usual body is measured from.
        let low = human.bare[0] - ground().at[0];
        let of = |side: &str, n: &str| {
            if n == "HeadTop" {
                let head = human.rest()[human.joint("mixamorig:Head").unwrap()];
                return Vec3::new(head.at.x, human.height(), head.at.z);
            }
            let own = matches!(n, "Hips" | "Spine" | "Spine1" | "Spine2" | "Neck" | "Head");
            human.rest()[human.joint(&format!("mixamorig:{}{n}", if own { "" } else { side })).expect("a joint of the body")].at
        };
        let mut out = vec![];
        for (name, sided, a, b, along, way) in WAYS {
            for (side, x) in [("Left", 1.0), ("Right", -1.0)].into_iter().take(if sided { 2 } else { 1 }) {
                let from = of(side, a).lerp(of(side, b), along) - low;
                let dir = Vec3::new(way[0] * x, way[1], way[2]).normalize();
                let g = ground();
                let tri = |t: usize| g.tris[t].map(|v| g.at[v]);
                // The head has a mouth in it, which a way out would end in: from outside, there.
                let spot = if a == "Head" { meet(tri, from + dir, -dir, false) } else { meet(tri, from, dir, true) };
                let spot = spot.expect("a bone is in the body");
                out.push(Place { name: if sided { format!("{} {name}", side.to_lowercase()) } else { name.into() }, spot, flow: OnceLock::new() });
            }
        }
        out
    })
}

/// Every place one can be put.
pub fn places() -> impl Iterator<Item = &'static str> {
    all().iter().map(|p| p.name.as_str()).chain(crate::hats::PLACES).chain(crate::gear::PLACES)
}

/// Whether a place is on a hat, a mask or an eyepatch: what is there is drawn on that, and nobody sees it
/// without one.
pub fn on_worn(place: &str) -> bool {
    crate::hats::PLACES.contains(&place) || crate::gear::PLACES.contains(&place)
}

/// From where to look at art on what is worn on the head (degrees round and up), and how far below the top of
/// the head it is, in metres.
pub fn on_head(place: &str) -> Option<(f32, f32, f32)> {
    let round = if place.starts_with("left ") { 90.0 } else if place.starts_with("right ") { -90.0 } else if place == "hat back" { 180.0 } else { 0.0 };
    if place.contains("mask") {
        return Some((round * 0.5, 0.0, 0.17));
    }
    Some(match place {
        "eyepatch" => (0.0, 3.0, 0.12),
        "hat top" => (0.0, 60.0, 0.0),
        "hat brim" => (0.0, 35.0, 0.03),
        p if on_worn(p) => (round, 5.0, 0.02),
        _ => return None,
    })
}

/// A place by its name, however it is written.
pub fn place(name: &str) -> Option<&'static str> {
    let want = name.trim().to_lowercase().replace(['_', '-'], " ");
    places().find(|p| *p == want)
}

impl Place {
    fn flow(&self) -> &Flow {
        self.flow.get_or_init(|| Flow::from(self.spot, 0.32))
    }
}

/// The skin round a spot laid flat: for each position near enough, how far right and up from it.
struct Flow {
    flat: HashMap<usize, Vec2>,
    /// The triangles that lie flat without being torn, nearest first.
    tris: Vec<usize>,
}

/// Up over the skin where it faces `n`: `up`, or where that is nearly straight out of the skin,
/// away from whoever stands before it.
fn upright(n: Vec3, up: Vec3) -> Vec3 {
    let flat = |v: Vec3| v - n * v.dot(n);
    let along = n.dot(up.normalize_or(Vec3::Y));
    let k = ((along.abs() - 0.75) / 0.2).clamp(0.0, 1.0);
    flat(up.lerp(Vec3::NEG_Z * along.signum(), k)).normalize_or(Vec3::X)
}

#[derive(PartialEq)]
struct Next(f32, usize);
impl Eq for Next {}
impl PartialOrd for Next {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Next {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

impl Flow {
    /// Go out from a spot over the skin, `far` metres, each position laid down from those before
    /// it: the edge between them turned into the flat, its length kept.
    fn from(spot: Spot, far: f32) -> Flow {
        let g = ground();
        let (mid, n) = (spot.at(), spot.out());
        let right = upright(n, spot.mix(&g.up)).cross(n);
        // Where one is, and which way right is there.
        let step = |from: (Vec3, Vec3, Vec3, Vec2), to: Vec3| -> Vec2 {
            let (at, n, right, flat) = from;
            let d = to - at;
            let on = d - n * d.dot(n);
            let on = on.normalize_or_zero() * d.length();
            flat + Vec2::new(on.dot(right), on.dot(n.cross(right)))
        };
        let carry = |from: Vec3, to: Vec3, right: Vec3| {
            let r = Quat::from_rotation_arc(from, to) * right;
            (r - to * r.dot(to)).normalize_or(right)
        };
        let start = (mid, n, right, Vec2::ZERO);
        let mut laid: HashMap<usize, (f32, Vec2, Vec3)> = HashMap::new();
        let (mut done, mut heap) = (HashMap::<usize, (Vec2, Vec3)>::new(), BinaryHeap::new());
        for v in g.tris[spot.tri] {
            let flat = step(start, g.at[v]);
            laid.insert(v, (flat.length(), flat, carry(n, g.nrm[v], right)));
            heap.push(Next(flat.length(), v));
        }
        while let Some(Next(d, v)) = heap.pop() {
            if done.contains_key(&v) || d > laid[&v].0 + 1e-6 {
                continue;
            }
            let (_, flat, right) = laid[&v];
            done.insert(v, (flat, right));
            if d > far {
                continue;
            }
            for w in g.round[v].iter().flat_map(|t| g.tris[*t]).filter(|w| !done.contains_key(w)).collect::<std::collections::BTreeSet<_>>() {
                let long = g.at[w].distance(g.at[v]);
                if laid.get(&w).is_some_and(|l| l.0 <= d + long) {
                    continue;
                }
                // From all its neighbours that lie already, the nearer the more; not from those
                // that came round the other side.
                let main = step((g.at[v], g.nrm[v], right, flat), g.at[w]);
                let (mut sum, mut all) = (Vec2::ZERO, 0.0);
                for u in g.round[w].iter().flat_map(|t| g.tris[*t]).collect::<std::collections::BTreeSet<_>>() {
                    let Some((f, r)) = done.get(&u) else { continue };
                    let to = step((g.at[u], g.nrm[u], *r, *f), g.at[w]);
                    if to.distance(main) < long {
                        let k = 1.0 / g.at[u].distance(g.at[w]).max(1e-5);
                        (sum, all) = (sum + to * k, all + k);
                    }
                }
                let to = if all > 0.0 { sum / all } else { main };
                laid.insert(w, (d + long, to, carry(g.nrm[v], g.nrm[w], right)));
                heap.push(Next(d + long, w));
            }
        }
        let flat: HashMap<usize, Vec2> = done.into_iter().map(|(v, f)| (v, f.0)).collect();
        let mut tris: Vec<(f32, usize)> = flat
            .keys()
            .flat_map(|v| g.round[*v].iter().copied())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter_map(|t| {
                let v = g.tris[t];
                let p = [flat.get(&v[0])?, flat.get(&v[1])?, flat.get(&v[2])?];
                // Round the far side of an arm the two ways round meet: nothing is across that.
                let whole = (0..3).all(|i| p[i].distance(*p[(i + 1) % 3]) < g.at[v[i]].distance(g.at[v[(i + 1) % 3]]) * 1.7 + 1e-4);
                (whole && (*p[1] - *p[0]).perp_dot(*p[2] - *p[0]) > 0.0).then(|| ((*p[0] + *p[1] + *p[2]).length() / 3.0, t))
            })
            .collect();
        tris.sort_by(|a, b| a.0.total_cmp(&b.0));
        Flow { flat, tris: tris.into_iter().map(|t| t.1).collect() }
    }

    fn of(&self, tri: usize) -> [Vec2; 3] {
        ground().tris[tri].map(|v| self.flat[&v])
    }

    /// The spot that lies there; the nearest there is, past the edge of it.
    fn find(&self, to: Vec2) -> Option<Spot> {
        let near = |tri: &usize| {
            let [a, b, c] = self.of(*tri);
            let area = (b - a).perp_dot(c - a);
            let part = Vec3::new((b - to).perp_dot(c - to), (c - to).perp_dot(a - to), (a - to).perp_dot(b - to)) / area;
            (part.min_element() >= -1e-4).then_some(Spot { tri: *tri, part })
        };
        self.tris.iter().find_map(near).or_else(|| {
            let tri = *self.tris.iter().min_by(|a, b| { let d = |t: &usize| self.of(*t).iter().sum::<Vec2>().distance_squared(to * 3.0); d(a).total_cmp(&d(b)) })?;
            Some(Spot { tri, part: Vec3::splat(1.0 / 3.0) })
        })
    }

    fn lie(&self, spot: &Spot) -> Option<Vec2> {
        self.tris.contains(&spot.tri).then(|| { let p = self.of(spot.tri); p[0] * spot.part.x + p[1] * spot.part.y + p[2] * spot.part.z })
    }
}

impl Tattoo {
    /// Its middle on the skin (None: at a place there isn't).
    pub fn spot(&self) -> Option<Spot> {
        let p = all().iter().find(|p| p.name == self.place)?;
        if self.right == 0.0 && self.up == 0.0 { Some(p.spot) } else { p.flow().find(Vec2::new(self.right, self.up)) }
    }

    /// Put its middle on a spot, told from the place nearest it.
    pub fn move_to(&mut self, spot: Spot) {
        // What is on a hat isn't dragged over the skin.
        if on_worn(&self.place) {
            return;
        }
        let (at, out) = (spot.at(), spot.out());
        let mut near: Vec<(f32, &Place)> = all().iter().map(|p| (p.spot.at().distance(at) * if p.spot.out().dot(out) < 0.0 { 2.0 } else { 1.0 }, p)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, p) in near.into_iter().take(6) {
            let Some(to) = p.flow().lie(&spot).filter(|to| to.abs().max_element() <= 0.2) else { continue };
            // Tenths of a millimetre are plenty.
            let round = |v: f32| (v * 1e4).round() / 1e4;
            (self.place, self.right, self.up) = (p.name.clone(), round(to.x), round(to.y));
            return;
        }
    }
}

// ---------------------------------------------------------------------- inking it

/// A tattoo worked out: each texel of the skin's picture it is on, and where that is on it, each
/// way from its middle in metres; and how large a texel is there.
struct Laid {
    texels: Vec<(u32, Vec2, f32)>,
}

/// How far past an edge of the skin's pieces ink goes, in texels, so no seam shows.
const OVER: f32 = 2.0;

fn lay(spot: Spot, far: f32) -> Laid {
    let (g, flow, uv) = (ground(), Flow::from(spot, far + 0.03), sheet::uv());
    let (w, h) = (sheet::N * 2, sheet::N);
    let size = Vec2::new(w as f32, h as f32);
    let mut on: HashMap<u32, (f32, Vec2, f32)> = HashMap::new();
    for &t in &flow.tris {
        let flat = flow.of(t);
        if flat.iter().map(|p| p.length()).fold(f32::MAX, f32::min) > far + 0.03 {
            continue;
        }
        let p = g.corners[t].map(|c| uv[c] * size);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.abs() < 1e-4 {
            continue;
        }
        let real = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]).abs();
        let texel = (real / area.abs()).sqrt();
        // How fast each corner's share falls off a texel past the side across from it.
        let high: [f32; 3] = std::array::from_fn(|i| p[(i + 1) % 3].distance(p[(i + 2) % 3]) / area.abs());
        let lo = (p[0].min(p[1]).min(p[2]) - OVER).floor().max(Vec2::ZERO);
        let hi = (p[0].max(p[1]).max(p[2]) + OVER).ceil().min(size - 1.0);
        for y in lo.y as usize..=hi.y as usize {
            for x in lo.x as usize..=hi.x as usize {
                let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let part = [(p[1] - at).perp_dot(p[2] - at), (p[2] - at).perp_dot(p[0] - at), (p[0] - at).perp_dot(p[1] - at)].map(|v| v / area);
                let past = (0..3).map(|i| -part[i] / high[i]).fold(0.0, f32::max);
                if past > OVER {
                    continue;
                }
                let to = flat[0] * part[0] + flat[1] * part[1] + flat[2] * part[2];
                let was = on.entry((y * w + x) as u32).or_insert((f32::MAX, to, texel));
                if past < was.0 {
                    *was = (past, to, texel);
                }
            }
        }
    }
    let mut texels: Vec<(u32, Vec2, f32)> = on.into_iter().filter(|(_, v)| v.1.length() <= far).map(|(i, v)| (i, v.1, v.2)).collect();
    texels.sort_unstable_by_key(|t| t.0);
    Laid { texels }
}

/// From a flat place (metres from the middle, up is up) to where that is on a drawing `wide`
/// across: turned back, and unbent.
fn on_drawing(t: &Tattoo, wide: f32, p: Vec2) -> Vec2 {
    let mut p = Vec2::from_angle(t.turn.to_radians()).rotate(p);
    if t.bend.abs() > 0.01 {
        // Its middle line is an arc of that much of a circle.
        let r = wide / (t.bend.abs() * std::f32::consts::PI);
        let s = t.bend.signum();
        let q = Vec2::new(p.x, p.y * s + r);
        // Halfway down the arc, so it stays where it was put.
        let q = q - Vec2::new(0.0, r * (1.0 - (t.bend.abs() * std::f32::consts::FRAC_PI_2).cos()) * 0.5);
        p = Vec2::new(q.x.atan2(q.y) * r, (q.length() - r) * s);
    }
    if t.flip {
        p.x = -p.x;
    }
    p
}

/// And back: from a place on the drawing to the flat.
fn off_drawing(t: &Tattoo, wide: f32, mut p: Vec2) -> Vec2 {
    if t.flip {
        p.x = -p.x;
    }
    if t.bend.abs() > 0.01 {
        let r = wide / (t.bend.abs() * std::f32::consts::PI);
        let s = t.bend.signum();
        let q = Vec2::from_angle(p.x / r).perp() * (r + p.y * s);
        let q = Vec2::new(-q.x, q.y) + Vec2::new(0.0, r * (1.0 - (t.bend.abs() * std::f32::consts::FRAC_PI_2).cos()) * 0.5);
        p = Vec2::new(q.x, (q.y - r) * s);
    }
    Vec2::from_angle(-t.turn.to_radians()).rotate(p)
}

/// How far from its middle there can be ink of it.
fn reach(t: &Tattoo, extent: Vec2) -> f32 {
    extent.length() * if t.bend == 0.0 { 0.5 } else { 0.62 } + 0.002
}

fn ink(px: &mut [u8], t: &Tattoo, art: &Ready, laid: &Laid, bare: &dyn Fn(usize) -> f32) {
    let extent = art.extent(t.size);
    let fine = art.levels[0].0.max(art.levels[0].1) as f32 / t.size;
    let tint = t.color.map(|c| c.0.map(|v| v as f32 / 255.0));
    // Black ink under skin is a blue grey, and turns to green with the years.
    let dark = [0.085, 0.095, 0.115].iter().zip([0.2, 0.29, 0.31]).map(|(a, b)| a + (b - a) * t.age).collect::<Vec<f32>>();
    let much = t.strength * (1.0 - 0.35 * t.age);
    let px = px.as_chunks_mut::<4>().0;
    for (i, flat, texel) in &laid.texels {
        let p = on_drawing(t, extent.x, *flat);
        let uv = Vec2::new(p.x / extent.x + 0.5, 0.5 - p.y / extent.y);
        // Old ink has spread: up to a millimetre and a half.
        let lod = (fine * (texel * 0.85).max(0.0015 * t.age)).max(1.0).log2();
        let edge = 0.1;
        if uv.cmplt(Vec2::splat(-edge)).any() || uv.cmpgt(Vec2::splat(1.0 + edge)).any() {
            continue;
        }
        let c = art.at(uv, lod);
        let a = c[3] * much * bare(*i as usize);
        if a < 0.004 {
            continue;
        }
        let p = &mut px[*i as usize];
        let skin: [f32; 3] = std::array::from_fn(|k| p[k] as f32 / 255.0);
        let light = skin[0] * 0.3 + skin[1] * 0.59 + skin[2] * 0.11;
        let own: [f32; 3] = std::array::from_fn(|k| tint.map_or(c[k] / c[3], |t| t[k]).clamp(0.0, 1.0));
        let grey = own[0] * 0.3 + own[1] * 0.59 + own[2] * 0.11;
        for k in 0..3 {
            let own = own[k] + (grey - own[k]) * 0.45 * t.age;
            let own = dark[k] + own * (1.0 - dark[k]);
            // Seen through the skin: some of the skin's own colour, and as light as that lets it.
            let to = own * (0.35 + 0.65 * light) * 0.65 + own * skin[k] * 0.35;
            p[k] = ((skin[k] + (to - skin[k]) * a) * 255.0 + 0.5) as u8;
        }
    }
}

/// How a wound changes the way light falls on a texel: how steep it is there, right and up on the
/// picture, and what its shine is.
struct Pressed {
    at: u32,
    slope: Vec2,
    gloss: f32,
    rough: f32,
    shut: f32,
}

/// Draw a wound on the skin's picture, and what it is to the touch.
fn hurt(px: &mut [u8], t: &Tattoo, id: &str, laid: &Laid, bare: &(dyn Fn(usize) -> f32 + Sync), felt: &mut Vec<Pressed>) {
    let how = t.how();
    let wound = Wound::new(id, how, |p| off_drawing(t, t.size, p));
    let px = px.as_chunks_mut::<4>().0;
    let skin = |i: u32| px[i as usize].map(|v| v as f32 / 255.0);
    // Each spot is worked out on its own: on as many threads as help.
    let run = laid.texels.len().div_ceil(8).max(4096);
    let marks: Vec<(u32, [u8; 3], wound::Mark)> = std::thread::scope(|s| {
        let (wound, skin) = (&wound, &skin);
        let parts: Vec<_> = laid.texels.chunks(run).map(|part| s.spawn(move || {
            part.iter().filter_map(|(i, flat, texel)| {
                let k = bare(*i as usize);
                let [r, g, b, _] = skin(*i);
                let skin = [r, g, b];
                let mut m = if k < 0.01 { None } else { wound.at(on_drawing(t, t.size, *flat), *flat, *texel, skin) }?;
                // In texels, as steep as it is.
                m.height *= k / texel.max(1e-5);
                (m.gloss, m.shut) = (m.gloss * k, m.shut * k);
                Some((*i, std::array::from_fn(|c| ((skin[c] + (m.color[c] - skin[c]) * k) * 255.0 + 0.5) as u8), m))
            }).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().expect("a wound is drawn")).collect()
    });
    for (i, c, _) in &marks {
        px[*i as usize][..3].copy_from_slice(c);
    }
    let high: HashMap<u32, f32> = marks.iter().map(|m| (m.0, m.2.height)).collect();
    let w = sheet::N as u32 * 2;
    for (at, _, m) in &marks {
        let near = |to: Option<u32>| to.and_then(|i| high.get(&i)).copied().unwrap_or(0.0);
        let slope = Vec2::new(near(Some(at + 1)) - near(at.checked_sub(1)), near(at.checked_sub(w)) - near(Some(at + w))) * 0.5;
        felt.push(Pressed { at: *at, slope, gloss: m.gloss, rough: m.rough, shut: m.shut });
    }
}

type Known = (Option<SystemTime>, Result<Arc<Ready>, String>);

/// What a character has on the skin, and what was worked out for it.
#[derive(Default)]
pub(crate) struct Inks {
    all: Vec<Tattoo>,
    dir: PathBuf,
    arts: HashMap<(Art, Lettering, bool), Known>,
    laid: Vec<(Spot, f32, Arc<Laid>)>,
    /// What the wounds that were painted last are to the light.
    felt: Vec<Pressed>,
}

impl Inks {
    /// Have these; whether the skin looks different for it, and what is wrong with any.
    pub fn set(&mut self, all: &[Tattoo], dir: &Path) -> (bool, Vec<String>) {
        let all: Vec<Tattoo> = all.iter().take(MOST).map(Tattoo::held).collect();
        let mut changed = all != self.all || (dir != self.dir && !all.is_empty());
        if dir != self.dir {
            self.arts.retain(|k, _| !matches!(k.0, Art::Image(_)));
            self.dir = dir.into();
        }
        let mut wrong = vec![];
        for t in &all {
            // A picture may be drawn over while it is here.
            let when = if let Art::Image(f) = &t.art { std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok() } else { None };
            let k = t.key();
            if self.arts.get(&k).is_none_or(|a| a.0 != when) {
                self.arts.insert(k.clone(), (when, read(&t.art, t.lettering, dir, k.2).map(Arc::new)));
                changed = true;
            }
            if let Err(e) = &self.arts[&k].1 {
                wrong.push(format!("The tattoo {} isn't drawn: {e}.", t.name()));
            }
            if t.is_wound() && on_worn(&t.place) {
                wrong.push(format!("{} isn't drawn: a hat or a mask has no wounds.", t.name()));
            }
            if place(&t.place).is_none() {
                wrong.push(format!("The tattoo {} isn't drawn: there is no place \"{}\".", t.name(), t.place));
            }
        }
        self.arts.retain(|k, _| all.iter().any(|t| t.key() == *k));
        self.all = all;
        (changed, wrong)
    }

    /// Ink them all on the skin's picture (`bare`: how much a texel isn't under painted cloth).
    pub fn paint(&mut self, px: &mut [u8], bare: &(dyn Fn(usize) -> f32 + Sync)) {
        let mut kept = vec![];
        self.felt.clear();
        for t in &self.all {
            let k = t.key();
            let (Some((_, Ok(art))), Some(spot)) = (self.arts.get(&k), t.spot()) else { continue };
            let far = if let Art::Wound(id) = &t.art { Wound::reach(id, &t.how()) * if t.bend == 0.0 { 1.0 } else { 1.2 } } else { reach(t, art.extent(t.size)) };
            let had = self.laid.iter().find(|l| l.0 == spot && l.1 >= far && l.1 < far * 1.5 + 0.02).cloned();
            let had = had.unwrap_or_else(|| (spot, far * 1.15, Arc::new(lay(spot, far * 1.15))));
            match &t.art {
                Art::Wound(id) => hurt(px, t, id, &had.2, bare, &mut self.felt),
                _ => ink(px, t, art, &had.2, bare),
            }
            kept.push(had);
        }
        self.laid = kept;
    }

    pub fn all(&self) -> &[Tattoo] {
        &self.all
    }

    /// What of them is drawn on a hat or a mask.
    pub fn for_worn(&self) -> Vec<crate::hats::Drawn<'_>> {
        self.all.iter().filter(|t| on_worn(&t.place)).filter_map(|t| {
            let k = t.key();
            let Some((_, Ok(art))) = self.arts.get(&k) else { return None };
            if t.is_wound() {
                return None;
            }
            let extent = art.extent(t.size);
            let fine = art.levels[0].0.max(art.levels[0].1) as f32 / t.size;
            let tint = t.color.map(|c| c.0.map(|v| v as f32 / 255.0));
            // As strong as usual is all of it: it is printed, not inked under a skin.
            let much = (t.strength / usual_strength()).min(1.0) * (1.0 - 0.45 * t.age);
            let to = Vec2::new(t.right, t.up);
            let at = move |p: Vec2, texel: f32| {
                let p = on_drawing(t, extent.x, p);
                let c = art.at(Vec2::new(p.x / extent.x + 0.5, 0.5 - p.y / extent.y), (fine * texel).max(1.0).log2());
                let own: [f32; 3] = std::array::from_fn(|k| tint.map_or(c[k] / c[3].max(1e-4), |t| t[k]).clamp(0.0, 1.0));
                [own[0], own[1], own[2], c[3] * much]
            };
            Some(crate::hats::Drawn { place: &t.place, to, reach: reach(t, extent), at: Box::new(at), plain: tint.is_none() && !matches!(t.art, Art::Image(_)) })
        }).collect()
    }

    /// What of it that depends on, as a number: another when anything there is other.
    pub fn on_worn(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        for t in self.all.iter().filter(|t| on_worn(&t.place)) {
            format!("{t:?}").hash(&mut h);
            self.arts.iter().filter(|a| a.0.0 == t.art).for_each(|a| (a.1.0, a.1.1.is_ok()).hash(&mut h));
        }
        h.finish()
    }

    /// Whether the light falls otherwise on the skin for what was painted.
    pub fn is_felt(&self) -> bool {
        !self.felt.is_empty()
    }

    /// Press the wounds into the skin's relief.
    pub fn press(&self, relief: &mut [u8]) {
        let px = relief.as_chunks_mut::<4>().0;
        for f in &self.felt {
            let p = &mut px[f.at as usize];
            let n = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 127.5 - 1.0;
            let z = n.z.max(0.1);
            // No steeper than skin can be lit well.
            let s = (Vec2::new(n.x, n.y) / z - f.slope).clamp_length_max(2.5);
            let n = Vec3::new(s.x, s.y, 1.0).normalize() * 0.5 + 0.5;
            (p[0], p[1], p[2]) = ((n.x * 255.0).round() as u8, (n.y * 255.0).round() as u8, (n.z * 255.0).round() as u8);
        }
    }

    /// Wet or dry, on the picture of the skin's shine, `w` texels wide.
    pub fn shine(&self, touch: &mut [u8], w: usize) {
        let k = sheet::N * 2 / w;
        let mut sum: HashMap<usize, [f32; 3]> = HashMap::new();
        for f in &self.felt {
            let (x, y) = (f.at as usize % (sheet::N * 2), f.at as usize / (sheet::N * 2));
            let s = sum.entry(y / k * w + x / k).or_default();
            (s[0], s[1], s[2]) = (s[0] + f.gloss, s[1] + f.gloss * f.rough, s[2] + f.shut);
        }
        let px = touch.as_chunks_mut::<4>().0;
        for (i, [gloss, rough, shut]) in sum.into_iter().filter(|s| s.1[0] > 0.0 || s.1[2] > 0.0) {
            let (p, all) = (&mut px[i], (k * k) as f32);
            p[0] = (p[0] as f32 * (1.0 - (shut / all).min(1.0))) as u8;
            if gloss > 0.0 {
                p[1] = (p[1] as f32 + (rough / gloss * 255.0 - p[1] as f32) * (gloss / all).min(1.0)) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterDoc, Human, Settings};

    fn design(id: &str, place: &str) -> Tattoo {
        Tattoo::new(Art::Design(id.into()), place)
    }

    #[test]
    fn a_file_keeps_them_and_holds_its_numbers() {
        let text = r##"{"format":"wundur-character","version":1,"tattoos":[{"design":"sun","place":"nape"},{"text":"Forever","lettering":"blackletter","place":"left outer forearm","size":9,"turn":90,"color":"#204060","flip":true},{"image":"art/crow.png","place":"chest"}]}"##;
        let doc = CharacterDoc::parse(text).unwrap();
        assert_eq!((doc.tattoos.len(), doc.tattoos[0].size, doc.tattoos[1].lettering), (3, 0.1, Lettering::Blackletter));
        assert_eq!(doc.tattoos[1].held().size, 0.5);
        assert_eq!(CharacterDoc::parse(&serde_json::to_string(&doc).unwrap()).unwrap(), doc);
        assert!(!serde_json::to_string(&CharacterDoc::default()).unwrap().contains("tattoos"));
        for n in &NUMBERS {
            let mut t = design("sun", "nape");
            assert_eq!(t.get(n.id), Some(n.usual), "{}", n.id);
            assert!(t.is_wound() || n.is_wounds() || t.numbers().any(|m| m.id == n.id));
            assert!(t.set(n.id, 1e9) && t.get(n.id) == Some(n.max) && t.set(n.id, f32::NAN) && t.get(n.id) == Some(n.usual));
        }
    }

    #[test]
    fn every_place_is_on_the_skin_seen_from_outside_and_both_sides_mirror() {
        // And six on hats, four on what is over a face.
        assert_eq!(places().count(), 28 + 20 + 10);
        for p in all() {
            let mut t = design("sun", &p.name);
            let (at, out) = (p.spot.at(), p.spot.out());
            // Nothing of the head's or a limb's is just outside it, as there is of a cheek in the mouth.
            let g = ground();
            assert!(meet(|t| g.tris[t].map(|v| g.at[v]), at + out * 0.03, -out, false).is_some_and(|s| s.at().distance(at) < 0.012), "{}", p.name);
            if let Some(other) = p.name.strip_prefix("left ") {
                let o = all().iter().find(|q| q.name == format!("right {other}")).unwrap().spot.at();
                assert!((o * Vec3::new(-1.0, 1.0, 1.0)).distance(at) < 0.02, "{} {at} {o}", p.name);
            }
            // Moved, and found again where it went.
            t.set("right", 0.02);
            t.set("up", -0.015);
            let to = t.spot().unwrap();
            assert!((to.at().distance(at) - 0.025).abs() < 0.008, "{}: {}", p.name, to.at().distance(at));
            let mut back = design("sun", "chest");
            back.move_to(to);
            assert!(back.spot().unwrap().at().distance(to.at()) < 5e-4, "{} → {back:?}", p.name);
        }
        assert_eq!((place("Left_Outer-Forearm"), place("tail")), (Some("left outer forearm"), None));
    }

    /// Laid flat, what is a length on the skin is that length on the drawing.
    #[test]
    fn it_goes_round_without_being_smeared() {
        for name in ["left outer forearm", "left upper arm", "stomach", "right shin", "upper back"] {
            let p = all().iter().find(|p| p.name == name).unwrap();
            let (g, flow) = (ground(), p.flow());
            let mut off: Vec<f32> = flow.tris.iter().filter(|t| flow.of(**t).iter().all(|v| v.length() < 0.06)).flat_map(|t| {
                let (v, f) = (g.tris[*t], flow.of(*t));
                (0..3).map(move |i| (f[i].distance(f[(i + 1) % 3]) / g.at[v[i]].distance(g.at[v[(i + 1) % 3]]) - 1.0).abs())
            }).collect();
            off.sort_by(f32::total_cmp);
            assert!(off.len() > 40 && off[off.len() * 9 / 10] < 0.2, "{name}: {} of {}", off[off.len() * 9 / 10], off.len());
        }
        // Along the arm, up is towards the shoulder.
        let mut t = design("sun", "left outer forearm");
        let low = t.spot().unwrap().at();
        t.set("up", 0.06);
        let d = (t.spot().unwrap().at() - low).normalize();
        assert!(d.x < -0.3 && d.y > 0.3, "{d}");
    }

    #[test]
    fn everything_there_is_can_be_drawn_and_what_cannot_is_said() {
        let dir = std::env::temp_dir().join(format!("wundur-tattoo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (id, ..) in DESIGNS {
            let r = read(&Art::Design((*id).into()), Lettering::default(), &dir, false).unwrap();
            // Bare skin round the lines, and none left at its edges.
            let (w, h, px) = &r.levels[0];
            let ink = px.as_chunks::<4>().0.iter().filter(|p| p[3] > 128).count() as f32 / (w * h) as f32;
            assert!((0.02..0.7).contains(&ink), "{id}: {ink}");
        }
        for (_, _, l) in Lettering::ALL {
            assert!(read(&Art::Text("Ångström & Co. 42".into()), l, &dir, false).is_ok(), "{l:?}");
        }
        // Black on paper is ink, the paper isn't; what is see-through is kept as it is.
        let mut paper = image::RgbImage::from_pixel(80, 80, image::Rgb([244, 240, 232]));
        (20..60).for_each(|i| (30..50).for_each(|j| paper.put_pixel(i, j, image::Rgb([10, 10, 10]))));
        paper.save(dir.join("paper.png")).unwrap();
        let r = read(&Art::Image("paper.png".into()), Lettering::default(), &dir, false).unwrap();
        assert_eq!((r.levels[0].0, r.levels[0].1), (44, 24));
        std::fs::write(dir.join("sly.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><image href="paper.png" width="9" height="9"/></svg>"#).unwrap();
        let mut h = Human::new(Settings::default());
        let img = |f: &str| Tattoo::new(Art::Image(f.into()), "chest");
        let said = h.tattoo(&[img("none.png"), img("sly.svg"), Tattoo::new(Art::Text("漢".into()), "chest"), design("dragon", "chest"), design("sun", "tail"), img("paper.png")], &dir);
        assert_eq!(said.len(), 5, "{said:?}");
        h.paint();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn it_is_painted_on_bare_skin_alone_and_leaves_nothing_behind() {
        let mut h = Human::new(Settings::default());
        let px = |h: &mut Human| { h.paint(); h.model.images[0].as_ref().unwrap().levels[0].2.clone() };
        let bare = px(&mut h);
        let changed = |a: &[u8]| a.as_chunks::<4>().0.iter().zip(bare.as_chunks::<4>().0).filter(|(a, b)| a != b).count();
        let dir = Path::new("/");
        assert!(h.tattoo(&[design("mandala", "left outer forearm")], dir).is_empty());
        let arm = px(&mut h);
        assert!(changed(&arm) > 2000, "{}", changed(&arm));
        // Where the plain cover is, nothing.
        let mut t = design("sun", "middle back");
        t.size = 0.05;
        h.tattoo(std::slice::from_ref(&t), dir);
        assert_eq!(changed(&px(&mut h)), 0);
        // On the neck it crosses from the body's half of the picture to the head's.
        let mut n = design("sun", "nape");
        (n.size, n.up) = (0.12, -0.02);
        h.tattoo(&[n], dir);
        let neck = px(&mut h);
        let half = |head: bool| neck.as_chunks::<4>().0.iter().zip(bare.as_chunks::<4>().0).enumerate().filter(|(i, (a, b))| (i % (sheet::N * 2) >= sheet::N) == head && a != b).count();
        assert!(half(true) > 200 && half(false) > 200, "{} {}", half(true), half(false));
        h.tattoo(&[], dir);
        assert_eq!(changed(&px(&mut h)), 0);
    }

    /// A wound is felt, and taken off it leaves the skin as it was; a tattoo isn't.
    #[test]
    fn a_wound_changes_how_light_falls_and_leaves_nothing_behind() {
        let mut h = Human::new(Settings::default());
        let px = |h: &mut Human| { h.paint(); [0, 1, 2].map(|i| h.model.images[i].as_ref().unwrap().levels[0].2.clone()) };
        let bare = px(&mut h);
        let differ = |a: &[Vec<u8>; 3]| [0, 1, 2].map(|i| a[i].as_chunks::<4>().0.iter().zip(bare[i].as_chunks::<4>().0).filter(|(a, b)| a != b).count());
        let dir = Path::new("/");
        let mut cut = Tattoo::new(Art::Wound("gash".into()), "left outer forearm");
        assert!(h.tattoo(std::slice::from_ref(&cut), dir).is_empty());
        let open = px(&mut h);
        assert!(differ(&open).iter().all(|n| *n > 100), "{:?}", differ(&open));
        // Again and again it is no deeper than once.
        (cut.right, cut.turn) = (0.02, 30.0);
        h.tattoo(std::slice::from_ref(&cut), dir);
        px(&mut h);
        (cut.right, cut.turn) = (0.0, 0.0);
        h.tattoo(std::slice::from_ref(&cut), dir);
        assert!(px(&mut h) == open);
        // Another slider of the skin's, and back.
        h.set(Settings::default().with("pores", 0.5));
        assert!(px(&mut h)[1] != open[1]);
        h.set(Settings::default());
        assert!(px(&mut h) == open);
        h.tattoo(&[design("sun", "chest")], dir);
        assert_eq!(differ(&px(&mut h))[1..], [0, 0]);
        h.tattoo(&[], dir);
        assert_eq!(differ(&px(&mut h)), [0; 3]);
        assert_eq!(h.tattoo(&[Tattoo::new(Art::Wound("dragon".into()), "chest")], dir).len(), 1);
        // Bent and turned, a place on it is found again.
        (cut.turn, cut.bend, cut.flip) = (40.0, 0.6, true);
        for p in [Vec2::new(0.03, 0.01), Vec2::new(-0.02, -0.004)] {
            assert!(on_drawing(&cut, 0.1, off_drawing(&cut, 0.1, p)).distance(p) < 1e-5);
        }
    }

    #[test]
    fn a_pointer_finds_the_skin_it_is_over() {
        let h = Human::new(Settings::default());
        let s = h.pose(None);
        let t = design("sun", "chest");
        let at = t.spot().unwrap().posed(&s);
        let hit = under(&s, at + Vec3::Z * 2.0, Vec3::NEG_Z).unwrap();
        assert!(hit.posed(&s).distance(at) < 1e-3);
        assert!(t.spot().unwrap().standing(h.height()).distance(at) < 0.02);
        assert!(under(&s, Vec3::new(3.0, 1.0, 2.0), Vec3::NEG_Z).is_none());
    }
}
